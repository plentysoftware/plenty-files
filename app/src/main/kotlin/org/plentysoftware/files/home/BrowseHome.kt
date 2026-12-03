package org.plentysoftware.files.home

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.GridLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.MimeTypesActivity
import org.plentysoftware.files.helpers.APKS
import org.plentysoftware.files.helpers.AUDIO
import org.plentysoftware.files.helpers.DOCUMENTS
import org.plentysoftware.files.helpers.IMAGES
import org.plentysoftware.files.helpers.SHOW_MIMETYPE
import org.plentysoftware.files.helpers.VIDEOS
import org.plentysoftware.files.helpers.VOLUME_NAME
import org.plentysoftware.files.storage.Places
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * The Browse home, as designed: Categories (Downloads, Images, Videos, Audio, Documents, Apps), Collections
 * (Favourites, Safe folder, Bin), then Storage and clouds (this phone, SD cards and USB drives as tiles, then
 * the clouds and folders from other apps you've added).
 */
@SuppressLint("ViewConstructor")
class BrowseHome(private val activity: Activity, private val actions: Actions) : ScrollView(activity) {
    interface Actions {
        fun openFolder(path: String)
        fun openFavourites()
        fun openSafeFolder()
        fun openBin()
        fun eject(place: Places.Place)
        fun addCloud()
        /** Clouds, shares and folders from other apps, each as a row (drawn by whoever keeps them). */
        fun cloudRows(): List<View>
        fun hasAccess(): Boolean
        fun askAccess()
    }

    private val column = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(16), dp(4), dp(16), dp(120))
    }
    private var places: List<Places.Place> = emptyList()
    private var breakdown: Places.Breakdown? = null

    init {
        isFillViewport = true
        clipToPadding = false
        addView(column)
    }

    private fun dp(v: Int) = PlentyUi.dp(activity, v)

    /** Draws straight away with what's known, then again once sizes are worked out. */
    fun refresh() {
        draw()
        ensureBackgroundThread {
            val p = Places.all(activity)
            val b = try {
                Places.breakdown(activity, android.provider.MediaStore.VOLUME_EXTERNAL)
            } catch (_: Exception) {
                null
            }
            activity.runOnUiThread {
                if (activity.isFinishing || activity.isDestroyed) return@runOnUiThread
                places = p
                breakdown = b
                draw()
            }
        }
    }

    fun draw() {
        column.removeAllViews()
        if (!actions.hasAccess()) column.addView(accessCard(), FilesUi.lp(top = dp(8)))
        column.addView(FilesUi.heading(activity, activity.getString(R.string.f_categories)))
        column.addView(categories())
        column.addView(FilesUi.heading(activity, activity.getString(R.string.f_collections)))
        column.addView(collections())
        column.addView(FilesUi.headingWithAction(activity, activity.getString(R.string.f_storage_and_clouds), activity.getString(R.string.f_add), R.drawable.f_ic_plus) { actions.addCloud() })
        if (places.isNotEmpty()) column.addView(placeTiles())
        val clouds = actions.cloudRows()
        if (clouds.isNotEmpty()) column.addView(FilesUi.cardOf(activity, clouds), FilesUi.lp(top = dp(10)))
    }

    /** Without All files access there's little to show: say so, with the button to allow it. */
    private fun accessCard(): View {
        val card = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(18), dp(16), dp(18), dp(16))
        }
        PlentyUi.card(card, 22)
        card.addView(PlentyUi.text(activity, activity.getString(R.string.f_access_title), 1.1f, bold = true))
        card.addView(PlentyUi.text(activity, activity.getString(R.string.f_access_needed), 0.9f).apply { setPadding(0, dp(4), 0, dp(12)) })
        card.addView(FilesUi.button(activity, activity.getString(R.string.f_access_grant), R.drawable.f_ic_folder, true) { actions.askAccess() })
        return card
    }

    // ------------------------------------------------------------------ categories

    private class Cat(val name: Int, val icon: Int, val colour: String, val size: Long?, val open: () -> Unit)

    private fun categories(): View {
        val b = breakdown
        val cats = listOf(
            Cat(R.string.f_cat_downloads, R.drawable.f_ic_download, "green", b?.downloads) { actions.openFolder(Places.downloadsPath()) },
            Cat(R.string.f_cat_images, R.drawable.f_ic_image, "ochre", b?.sizes?.get(Places.Category.IMAGES)) { byType(IMAGES) },
            Cat(R.string.f_cat_videos, R.drawable.f_ic_video, "red", b?.sizes?.get(Places.Category.VIDEOS)) { byType(VIDEOS) },
            Cat(R.string.f_cat_audio, R.drawable.f_ic_audio, "blue", b?.sizes?.get(Places.Category.AUDIO)) { byType(AUDIO) },
            Cat(R.string.f_cat_documents, R.drawable.f_ic_document, "purple", b?.sizes?.get(Places.Category.DOCUMENTS)) { byType(DOCUMENTS) },
            Cat(R.string.f_cat_apps, R.drawable.f_ic_apps, "teal", b?.sizes?.get(Places.Category.APKS)) { byType(APKS) },
        )
        val grid = GridLayout(activity).apply { columnCount = 3; useDefaultMargins = false }
        cats.forEachIndexed { i, cat ->
            val colour = FilesUi.ink(activity, cat.colour)
            val name = activity.getString(cat.name)
            val size = cat.size?.formatSize() ?: "…"
            val card = LinearLayout(activity).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(12), dp(12), dp(10), dp(12))
                minimumHeight = dp(84)
                isClickable = true
                isFocusable = true
                contentDescription = "$name, $size"
                setOnClickListener { cat.open() }
            }
            PlentyUi.card(card, 18)
            card.foreground = FilesUi.ripple(activity)
            card.addView(FilesUi.tile(activity, cat.icon, colour, 34, 19))
            card.addView(PlentyUi.text(activity, name, 0.92f, bold = true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, dp(8), 0, 0) })
            card.addView(PlentyUi.text(activity, size, 0.78f, FilesUi.muted(activity)).apply { maxLines = 1 })
            grid.addView(card, GridLayout.LayoutParams(GridLayout.spec(i / 3), GridLayout.spec(i % 3, 1f)).apply {
                width = 0
                setMargins(if (i % 3 == 0) 0 else dp(5), if (i < 3) 0 else dp(10), if (i % 3 == 2) 0 else dp(5), 0)
            })
        }
        return grid
    }

    private fun byType(type: String) {
        activity.startActivity(Intent(activity, MimeTypesActivity::class.java).apply {
            putExtra(SHOW_MIMETYPE, type)
            putExtra(VOLUME_NAME, android.provider.MediaStore.VOLUME_EXTERNAL)
        })
    }

    // ------------------------------------------------------------------ collections

    private fun collections(): View {
        val row = LinearLayout(activity).apply { orientation = LinearLayout.HORIZONTAL }
        val items = listOf(
            Triple(R.string.f_favourites, R.drawable.f_ic_star, "ochre") to { actions.openFavourites() },
            Triple(R.string.f_safe_folder, R.drawable.f_ic_lock, "green") to { actions.openSafeFolder() },
            Triple(R.string.f_bin, R.drawable.f_ic_bin, "red") to { actions.openBin() },
        )
        items.forEachIndexed { i, (t, go) ->
            val (name, icon, colour) = t
            val chip = LinearLayout(activity).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                minimumHeight = dp(52)
                setPadding(dp(10), dp(6), dp(8), dp(6))
                isClickable = true
                isFocusable = true
                contentDescription = activity.getString(name)
                setOnClickListener { go() }
            }
            PlentyUi.card(chip, 16)
            chip.foreground = FilesUi.ripple(activity)
            chip.addView(android.widget.ImageView(activity).apply {
                setImageResource(icon)
                imageTintList = android.content.res.ColorStateList.valueOf(FilesUi.ink(activity, colour))
            }, LinearLayout.LayoutParams(dp(20), dp(20)))
            chip.addView(PlentyUi.text(activity, activity.getString(name), 0.88f, bold = true).apply {
                maxLines = 1
                ellipsize = android.text.TextUtils.TruncateAt.END
                setPadding(dp(8), 0, 0, 0)
            })
            row.addView(chip, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                if (i > 0) marginStart = dp(8)
            })
        }
        return row
    }

    // ------------------------------------------------------------------ this phone, SD cards, USB drives

    private fun placeTiles(): View {
        val wrap = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL }
        places.chunked(3).forEachIndexed { r, chunk ->
            val row = LinearLayout(activity).apply { orientation = LinearLayout.HORIZONTAL }
            chunk.forEachIndexed { i, p -> row.addView(placeTile(p), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (i > 0) marginStart = dp(8) }) }
            // keep tiles the same width when a row isn't full
            repeat(3 - chunk.size) { row.addView(View(activity), LinearLayout.LayoutParams(0, 1, 1f).apply { marginStart = dp(8) }) }
            wrap.addView(row, FilesUi.lp(top = if (r == 0) 0 else dp(8)))
        }
        return wrap
    }

    private fun placeTile(p: Places.Place): View {
        val ochre = FilesUi.ink(activity, "ochre")
        val icon = when (p.kind) {
            Places.Kind.PHONE -> R.drawable.f_ic_phone
            Places.Kind.SD_CARD -> R.drawable.f_ic_sdcard
            Places.Kind.USB -> R.drawable.f_ic_usb
        }
        val free = activity.getString(R.string.f_free, p.free.formatSize())
        val tile = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(10), dp(10), dp(10), dp(10))
            isClickable = true
            isFocusable = true
            contentDescription = "${p.name}, $free"
            setOnClickListener { actions.openFolder(p.path) }
        }
        PlentyUi.card(tile, 16)
        tile.foreground = FilesUi.ripple(activity)
        val top = LinearLayout(activity).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        top.addView(FilesUi.tile(activity, icon, ochre, 30, 17))
        top.addView(View(activity), LinearLayout.LayoutParams(0, 1, 1f))
        if (p.removable) {
            val green = FilesUi.ink(activity, "green")
            top.addView(android.widget.ImageButton(activity).apply {
                setImageResource(R.drawable.f_ic_eject)
                imageTintList = android.content.res.ColorStateList.valueOf(green)
                background = PlentyUi.rounded(activity, (green and 0x00FFFFFF) or 0x26000000, 16)
                contentDescription = activity.getString(R.string.f_eject) + ", " + p.name
                setPadding(dp(6), dp(6), dp(6), dp(6))
                scaleType = android.widget.ImageView.ScaleType.FIT_CENTER
                setOnClickListener { actions.eject(p) }
            }, LinearLayout.LayoutParams(dp(32), dp(32)))
        }
        tile.addView(top)
        tile.addView(PlentyUi.text(activity, p.name, 0.9f, bold = true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END; setPadding(0, dp(6), 0, dp(6)) })
        tile.addView(FilesUi.bar(activity, p.usedFraction, ochre))
        tile.addView(PlentyUi.text(activity, free, 0.75f, FilesUi.muted(activity)).apply { maxLines = 1; setPadding(0, dp(4), 0, 0) })
        return tile
    }
}
