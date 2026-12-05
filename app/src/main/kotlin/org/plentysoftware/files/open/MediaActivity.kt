package org.plentysoftware.files.open

import android.content.Intent
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Color
import android.graphics.ImageDecoder
import android.graphics.drawable.AnimatedImageDrawable
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import androidx.core.content.FileProvider
import androidx.media3.common.MediaItem
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.ui.PlayerView
import com.alexvasilkov.gestures.views.GestureImageView
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.security.Inbound
import org.plentysoftware.files.ui.FilesBars
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import java.io.File
import java.util.UUID

/**
 * A quick look at a picture, song or video without leaving Plenty Files: pictures zoom and pan (animated GIFs
 * and WebPs move), songs and videos play with the usual controls. To edit a photo or keep listening, More hands
 * it to Plenty Gallery or Plenty Music (or any app you like).
 */
class MediaActivity : FilesBaseActivity() {
    companion object {
        const val EXTRA_PATH = "path"
    }

    private var file: File? = null
    private var uri: Uri? = null
    private var name = ""
    private var mime = ""
    private var viewer = Kinds.Viewer.IMAGE
    private var player: ExoPlayer? = null
    private lateinit var actions: FilesBars.ActionBar

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(null, scrolling = false)
        column.setPadding(0, 0, 0, 0)
        val path = try {
            intent.getStringExtra(EXTRA_PATH)
        } catch (_: Exception) {
            null
        }
        val data = intent.data
        if (!Inbound.allowedPath(this, intent, path) || !Inbound.allowed(this, intent, data)) {
            toast(R.string.f_private_refused)
            return finish()
        }
        when {
            path != null -> file = File(path)
            data?.scheme == "file" -> file = File(data.path ?: "")
            data != null -> uri = data
            else -> return finish()
        }
        name = file?.name ?: uri?.let { u ->
            try {
                contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
            } catch (_: Exception) {
                null
            }
        } ?: ""
        val ext = name.substringAfterLast('.', "").lowercase()
        mime = intent.type ?: uri?.let { contentResolver.getType(it) } ?: android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: ""
        viewer = Kinds.viewer(ext, mime).takeIf { it == Kinds.Viewer.IMAGE || it == Kinds.Viewer.AUDIO || it == Kinds.Viewer.VIDEO } ?: Kinds.Viewer.IMAGE
        top.setTitle(name.ifEmpty { getString(R.string.k_unknown_plain) })
        top.setSubtitle(Kinds.describe(this, ext))
        when (viewer) {
            Kinds.Viewer.IMAGE -> showPicture()
            else -> showPlayer()
        }
        actions = FilesBars.ActionBar(this)
        addBottomBar(actions)
        val list = arrayListOf(
            FilesBars.Action("share", R.drawable.f_ic_share, getString(R.string.f_tab_share)) { share() },
            FilesBars.Action("info", R.drawable.f_ic_info, getString(R.string.c_file_info)) { FileInfo.show(this, file, uri, name, file?.length() ?: 0L) },
        )
        Handoff.plentyFor(this, viewer)?.let { (label, pkg) ->
            list.add(1, FilesBars.Action("plenty", R.drawable.f_ic_external, label) { Handoff.openIn(this, pkg, contentUri(), mime) })
        }
        list.add(FilesBars.Action("open", R.drawable.f_ic_open_with, getString(R.string.mv_open_with)) { openWith() })
        actions.set(list)
    }

    private fun source(): Uri = file?.let { Uri.fromFile(it) } ?: uri!!

    /** An address another app can read: our own file shared through the file provider, or what we were given. */
    private fun contentUri(): Uri = file?.let {
        try {
            FileProvider.getUriForFile(this, "$packageName.provider", it)
        } catch (_: Exception) {
            // outside the folders the provider covers (an SD card): hand over a private copy
            val copy = File(File(cacheDir, "media-share/" + UUID.randomUUID()).apply { mkdirs() }, it.name)
            it.copyTo(copy, overwrite = true)
            FileProvider.getUriForFile(this, "$packageName.provider", copy)
        }
    } ?: uri!!

    private fun showPicture() {
        val view = GestureImageView(this).apply { setBackgroundColor(Color.BLACK) }
        view.controller.settings.setMaxZoom(8f).setDoubleTapZoom(3f)
        column.addView(view, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        ensureBackgroundThread {
            val maxSide = (resources.displayMetrics.widthPixels.coerceAtLeast(resources.displayMetrics.heightPixels) * 2).coerceAtMost(4096)
            val drawable = try {
                if (Build.VERSION.SDK_INT >= 28) {
                    val src = file?.let { ImageDecoder.createSource(it) } ?: ImageDecoder.createSource(contentResolver, uri!!)
                    ImageDecoder.decodeDrawable(src) { decoder, info, _ ->
                        val big = maxOf(info.size.width, info.size.height)
                        if (big > maxSide) decoder.setTargetSize(info.size.width * maxSide / big, info.size.height * maxSide / big)
                        decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
                    }
                } else {
                    val opts = BitmapFactory.Options().apply { inJustDecodeBounds = true }
                    openStream()?.use { BitmapFactory.decodeStream(it, null, opts) }
                    var sample = 1
                    while (maxOf(opts.outWidth, opts.outHeight) / sample > maxSide) sample *= 2
                    openStream()?.use { BitmapFactory.decodeStream(it, null, BitmapFactory.Options().apply { inSampleSize = sample }) }?.let { android.graphics.drawable.BitmapDrawable(resources, it) }
                }
            } catch (_: Throwable) {
                null
            }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                if (drawable == null) return@runOnUiThread failed()
                view.setImageDrawable(drawable)
                if (Build.VERSION.SDK_INT >= 28 && drawable is AnimatedImageDrawable) drawable.start()
            }
        }
    }

    private fun openStream() = file?.inputStream() ?: uri?.let { contentResolver.openInputStream(it) }

    private fun failed() {
        column.removeAllViews()
        column.addView(PlentyUi.text(this, getString(R.string.mv_cant_show), 1.1f, bold = true).apply { gravity = Gravity.CENTER; setPadding(dp(24), dp(80), dp(24), dp(8)) })
        column.addView(PlentyUi.text(this, getString(R.string.dv_try_other), 0.9f, FilesUi.muted(this)).apply { gravity = Gravity.CENTER; setPadding(dp(24), 0, dp(24), 0) })
    }

    private fun showPlayer() {
        val frame = FrameLayout(this).apply { setBackgroundColor(if (viewer == Kinds.Viewer.VIDEO) Color.BLACK else PlentyTheme.mix(PlentyTheme.shownBarColor(this@MediaActivity), Color.BLACK, 0.55f)) }
        val pv = PlayerView(this).apply {
            useController = true
            controllerShowTimeoutMs = if (viewer == Kinds.Viewer.AUDIO) 0 else 3000
            controllerHideOnTouch = viewer == Kinds.Viewer.VIDEO
            setShowNextButton(false)
            setShowPreviousButton(false)
        }
        frame.addView(pv, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        if (viewer == Kinds.Viewer.AUDIO) {
            // the song's cover (or a note) and its title and artist, above the controls
            val card = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(dp(24), dp(40), dp(24), dp(24))
            }
            val art = ImageView(this).apply {
                scaleType = ImageView.ScaleType.CENTER_CROP
                background = PlentyUi.rounded(this@MediaActivity, 0x33FFFFFF, 24)
                clipToOutline = true
                setImageResource(R.drawable.f_ic_audio)
                imageTintList = android.content.res.ColorStateList.valueOf(Color.WHITE)
                setPadding(dp(60), dp(60), dp(60), dp(60))
            }
            card.addView(art, LinearLayout.LayoutParams(dp(220), dp(220)))
            val title = PlentyUi.text(this, name.substringBeforeLast('.'), 1.3f, Color.WHITE, bold = true).apply { gravity = Gravity.CENTER; setPadding(0, dp(18), 0, dp(4)) }
            val artist = PlentyUi.text(this, "", 0.95f, 0xCCFFFFFF.toInt()).apply { gravity = Gravity.CENTER }
            card.addView(title)
            card.addView(artist)
            frame.addView(card, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP))
            ensureBackgroundThread {
                val r = MediaMetadataRetriever()
                try {
                    if (file != null) r.setDataSource(file!!.absolutePath) else r.setDataSource(this, uri!!)
                    val t = r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_TITLE)
                    val a = listOfNotNull(r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ARTIST), r.extractMetadata(MediaMetadataRetriever.METADATA_KEY_ALBUM)).joinToString(" · ")
                    val pic: Bitmap? = r.embeddedPicture?.let { b -> BitmapFactory.decodeByteArray(b, 0, b.size) }
                    runOnUiThread {
                        if (!t.isNullOrBlank()) title.text = t
                        artist.text = a
                        if (pic != null) {
                            art.imageTintList = null
                            art.setPadding(0, 0, 0, 0)
                            art.setImageBitmap(pic)
                        }
                    }
                } catch (_: Exception) {
                } finally {
                    try {
                        r.release()
                    } catch (_: Exception) {
                    }
                }
            }
        }
        column.addView(frame, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        val p = ExoPlayer.Builder(this).build()
        player = p
        pv.player = p
        p.addListener(object : androidx.media3.common.Player.Listener {
            override fun onPlayerError(error: androidx.media3.common.PlaybackException) {
                toast(R.string.mv_cant_play)
            }
        })
        p.setMediaItem(MediaItem.fromUri(source()))
        p.prepare()
        p.playWhenReady = true
    }

    private fun share() = startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType(mime.ifEmpty { "*/*" })
        .putExtra(Intent.EXTRA_STREAM, contentUri()).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), name))

    private fun openWith() {
        try {
            startActivity(Intent.createChooser(Intent(Intent.ACTION_VIEW).setDataAndType(contentUri(), mime.ifEmpty { "*/*" })
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), getString(R.string.pdf_open_with)))
        } catch (_: Exception) {
            toast(R.string.dv_no_app)
        }
    }

    override fun onPause() {
        super.onPause()
        player?.pause()
    }

    override fun onDestroy() {
        super.onDestroy()
        player?.release()
        player = null
    }
}
