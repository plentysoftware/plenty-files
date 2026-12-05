package org.plentysoftware.files.open

import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfDocument
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.View
import androidx.core.content.FileProvider
import org.fossify.commons.extensions.toast
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import java.io.File
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/**
 * Make Plenty Files your default. Android doesn't let an app make itself the default for anything, so this page
 * shows, for each kind of file, what opens it now and the one step that changes it:
 * - nothing set yet ("asks each time"): Set opens a tiny sample file, Android asks which app, you pick Plenty Files
 *   and Always;
 * - another app is the default: Set opens that app's page in Android's settings, where "Open by default › Clear"
 *   frees it, then the sample.
 * Android's own Files button and its "download finished" notices always open Google's Files; no app can change that.
 */
class DefaultsActivity : FilesBaseActivity() {
    private data class Kind(val label: Int, val icon: Int, val mime: String, val ext: String)

    private val kinds = listOf(
        Kind(R.string.k_pdf, R.drawable.f_ic_pdf, "application/pdf", "pdf"),
        Kind(R.string.k_word, R.drawable.f_ic_document, "application/vnd.openxmlformats-officedocument.wordprocessingml.document", "docx"),
        Kind(R.string.k_excel, R.drawable.f_ic_document, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", "xlsx"),
        Kind(R.string.k_powerpoint, R.drawable.f_ic_document, "application/vnd.openxmlformats-officedocument.presentationml.presentation", "pptx"),
        Kind(R.string.k_text, R.drawable.f_ic_text, "text/plain", "txt"),
        Kind(R.string.k_epub, R.drawable.f_ic_book, "application/epub+zip", "epub"),
        Kind(R.string.k_zip, R.drawable.f_ic_archive, "application/zip", "zip"),
        Kind(R.string.k_archive, R.drawable.f_ic_archive, "application/x-7z-compressed", "7z"),
        Kind(R.string.k_image, R.drawable.f_ic_image, "image/jpeg", "jpg"),
        Kind(R.string.k_audio, R.drawable.f_ic_audio, "audio/mpeg", "mp3"),
        Kind(R.string.k_video, R.drawable.f_ic_video, "video/mp4", "mp4"),
    )

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(getString(R.string.df_title))
    }

    override fun onResume() {
        super.onResume()
        draw()
    }

    private fun draw() {
        column.removeAllViews()
        column.addView(PlentyUi.text(this, getString(R.string.df_intro), 0.92f, FilesUi.muted(this)).apply { setPadding(dp(6), 0, dp(6), dp(14)) })
        val rows = kinds.map { k ->
            val (state, other) = who(k)
            val sub = when (state) {
                State.US -> getString(R.string.df_is_us)
                State.ASKS -> getString(R.string.df_asks)
                State.OTHER -> getString(R.string.df_other, other?.second ?: "?")
            }
            val action = if (state == State.US) PlentyUi.text(this, "✓", 1.2f, FilesUi.ink(this, "green"), bold = true)
            else PlentyUi.text(this, getString(R.string.df_set), 0.9f, PlentyTheme.onColor(PlentyTheme.buttonColor(this)), bold = true).apply {
                background = PlentyUi.rounded(this@DefaultsActivity, PlentyTheme.buttonColor(this@DefaultsActivity), 16)
                setPadding(dp(14), dp(7), dp(14), dp(7))
            }
            FilesUi.row(this, FilesUi.accentTile(this, k.icon), getString(k.label), sub, action) {
                when (state) {
                    State.US -> toast(R.string.df_is_us)
                    State.ASKS -> sample(k)
                    State.OTHER -> clearOther(k, other!!)
                }
            }
        }
        column.addView(FilesUi.cardOf(this, rows))
        column.addView(PlentyUi.text(this, getString(R.string.df_limits), 0.85f, FilesUi.muted(this)).apply { setPadding(dp(6), dp(16), dp(6), 0) })
    }

    private enum class State { US, ASKS, OTHER }

    /** Who opens [k] now: us, nobody yet (Android asks), or another app (its package and name). */
    private fun who(k: Kind): Pair<State, Pair<String, String>?> {
        val i = Intent(Intent.ACTION_VIEW).setDataAndType(Uri.parse("content://${packageName}.provider/sample.${k.ext}"), k.mime)
        val r = try {
            if (Build.VERSION.SDK_INT >= 33) packageManager.resolveActivity(i, PackageManager.ResolveInfoFlags.of(PackageManager.MATCH_DEFAULT_ONLY.toLong()))
            else @Suppress("DEPRECATION") packageManager.resolveActivity(i, PackageManager.MATCH_DEFAULT_ONLY)
        } catch (_: Exception) {
            null
        } ?: return State.ASKS to null
        val pkg = r.activityInfo?.packageName ?: return State.ASKS to null
        return when {
            pkg == packageName -> State.US to null
            // Android's "which app?" screen is what comes back when nothing is set yet
            pkg == "android" || pkg.contains("resolver") || r.activityInfo.name.contains("Resolver") -> State.ASKS to null
            else -> State.OTHER to (pkg to (try {
                r.loadLabel(packageManager).toString()
            } catch (_: Exception) {
                pkg
            }))
        }
    }

    /** Opens a tiny sample file of this kind, so Android asks which app to use. */
    private fun sample(k: Kind) {
        PlentyDialogs.show(this, getString(R.string.df_how_title, getString(k.label)), getString(R.string.df_how_body), getString(R.string.df_go), {
            val f = try {
                makeSample(k)
            } catch (_: Exception) {
                null
            } ?: return@show toast(R.string.dv_no_app)
            val u = FileProvider.getUriForFile(this, "$packageName.provider", f)
            try {
                startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(u, k.mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION))
            } catch (_: Exception) {
                toast(R.string.dv_no_app)
            }
        }, getString(R.string.cancel))
    }

    /** Another app is the default: its page in Android's settings is where its default is cleared. */
    private fun clearOther(k: Kind, other: Pair<String, String>) {
        PlentyDialogs.show(this, getString(R.string.df_clear_title, other.second), getString(R.string.df_clear_body, other.second, getString(k.label)), getString(R.string.df_open_settings), {
            try {
                startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${other.first}")))
            } catch (_: Exception) {
                toast(R.string.dv_no_app)
            }
        }, getString(R.string.cancel))
    }

    /** A real little file of each kind, made on the spot (so whichever app you pick can open it). */
    private fun makeSample(k: Kind): File {
        val dir = File(cacheDir, "defaults").apply { mkdirs() }
        val f = File(dir, getString(R.string.df_sample_name) + "." + k.ext)
        when (k.ext) {
            "pdf" -> PdfDocument().apply {
                val p = startPage(PdfDocument.PageInfo.Builder(595, 842, 1).create())
                p.canvas.drawText(getString(R.string.df_sample_text), 72f, 100f, android.graphics.Paint().apply { textSize = 18f })
                finishPage(p)
                f.outputStream().use { writeTo(it) }
                close()
            }
            "txt" -> f.writeText(getString(R.string.df_sample_text))
            "jpg" -> Bitmap.createBitmap(64, 64, Bitmap.Config.ARGB_8888).apply { eraseColor(Color.rgb(46, 125, 80)) }.let { b -> f.outputStream().use { b.compress(Bitmap.CompressFormat.JPEG, 80, it) } }
            "docx" -> zip(f, mapOf(
                "[Content_Types].xml" to """<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>""",
                "_rels/.rels" to """<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="r1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>""",
                "word/document.xml" to """<?xml version="1.0"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body><w:p><w:r><w:t>${getString(R.string.df_sample_text)}</w:t></w:r></w:p></w:body></w:document>""",
            ))
            "zip", "xlsx", "pptx", "epub" -> zip(f, mapOf("readme.txt" to getString(R.string.df_sample_text)))
            else -> f.writeBytes(ByteArray(0))
        }
        return f
    }

    private fun zip(f: File, parts: Map<String, String>) = ZipOutputStream(f.outputStream()).use { z ->
        for ((n, v) in parts) {
            z.putNextEntry(ZipEntry(n))
            z.write(v.toByteArray())
            z.closeEntry()
        }
    }
}
