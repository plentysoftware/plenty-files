package org.plentysoftware.files.clean

import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.activities.MainActivity
import org.plentysoftware.files.activities.MimeTypesActivity
import org.plentysoftware.files.helpers.APKS
import org.plentysoftware.files.helpers.ARCHIVES
import org.plentysoftware.files.helpers.AUDIO
import org.plentysoftware.files.helpers.DOCUMENTS
import org.plentysoftware.files.helpers.IMAGES
import org.plentysoftware.files.helpers.OTHERS
import org.plentysoftware.files.helpers.SHOW_MIMETYPE
import org.plentysoftware.files.helpers.VIDEOS
import org.plentysoftware.files.helpers.VOLUME_NAME
import org.plentysoftware.files.storage.Places
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * The storage map: a ring showing what takes up the space on this phone, an SD card or a USB drive (switch with
 * the chips at the top), with each kind listed underneath. Tap a kind to see those files, biggest first.
 */
class StorageMapActivity : FilesBaseActivity() {
    private var places: List<Places.Place> = emptyList()
    private var shown = 0
    private var breakdown: Places.Breakdown? = null

    private class Slice(val label: Int, val size: Long, val colour: Int, val type: String?)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(getString(R.string.f_storage_map_title))
        load()
    }

    private fun load() {
        draw()
        ensureBackgroundThread {
            val p = Places.all(this)
            val place = p.getOrNull(shown) ?: p.firstOrNull()
            val b = place?.let { Places.breakdown(this, it.volume) }
            runOnUiThread {
                places = p
                breakdown = b
                if (!isDestroyed) draw()
            }
        }
    }

    private fun draw() {
        column.removeAllViews()
        if (places.size > 1) {
            top.setChips(places.mapIndexed { i, p -> i.toString() to p.name }, shown.toString()) {
                shown = it.toInt()
                breakdown = null
                load()
            }
        }
        val place = places.getOrNull(shown)
        val b = breakdown
        if (place == null || b == null) {
            column.addView(PlentyUi.text(this, getString(R.string.f_clean_looking), 0.95f, FilesUi.muted(this)).apply {
                gravity = Gravity.CENTER
                setPadding(dp(16), dp(60), dp(16), dp(16))
            })
            return
        }
        val c = this
        val slices = listOf(
            Slice(R.string.f_cat_videos, b.sizes[Places.Category.VIDEOS] ?: 0, FilesUi.ink(c, "red"), VIDEOS),
            Slice(R.string.f_cat_images, b.sizes[Places.Category.IMAGES] ?: 0, FilesUi.ink(c, "ochre"), IMAGES),
            Slice(R.string.f_cat_apps, b.sizes[Places.Category.APKS] ?: 0, FilesUi.ink(c, "teal"), APKS),
            Slice(R.string.f_cat_audio, b.sizes[Places.Category.AUDIO] ?: 0, FilesUi.ink(c, "blue"), AUDIO),
            Slice(R.string.f_cat_documents, b.sizes[Places.Category.DOCUMENTS] ?: 0, FilesUi.ink(c, "purple"), DOCUMENTS),
            Slice(R.string.f_cat_archives, b.sizes[Places.Category.ARCHIVES] ?: 0, FilesUi.ink(c, "green"), ARCHIVES),
            Slice(R.string.f_cat_other, b.sizes[Places.Category.OTHER] ?: 0, 0xFFB3A68F.toInt(), OTHERS),
        ).filter { it.size > 0 }.sortedByDescending { it.size }.toMutableList()
        // on the phone itself, what isn't files is Android and apps
        val system = (place.used - b.files).coerceAtLeast(0)
        if (place.kind == Places.Kind.PHONE && system > 0) slices.add(Slice(R.string.f_cat_system, system, 0xFF7A7366.toInt(), null))
        val free = Slice(R.string.f_cat_free, place.free, PlentyTheme.mix(getProperTextColor(), PlentyUi.cardColor(c), 0.86f), null)

        val ringHolder = FrameLayout(this)
        ringHolder.addView(Donut(this, slices.map { it.size to it.colour } + (free.size to free.colour)), FrameLayout.LayoutParams(dp(220), dp(220), Gravity.CENTER))
        val middle = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER }
        middle.addView(PlentyUi.text(this, place.used.formatSize(), 1.6f, bold = true).apply { gravity = Gravity.CENTER })
        middle.addView(PlentyUi.text(this, getString(R.string.f_used_of_total, place.total.formatSize()), 0.82f, FilesUi.muted(this)).apply { gravity = Gravity.CENTER })
        ringHolder.addView(middle, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.CENTER))
        ringHolder.contentDescription = getString(R.string.f_used_of, place.used.formatSize(), place.total.formatSize())
        column.addView(ringHolder, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(236)))

        val rows = (slices + free).map { s ->
            val dot = View(this).apply {
                background = PlentyUi.rounded(c, s.colour, 4)
                layoutParams = LinearLayout.LayoutParams(dp(14), dp(14))
            }
            val pct = if (place.total > 0) "${(s.size * 100 / place.total)}%" else ""
            val right = PlentyUi.text(this, "${s.size.formatSize()}   $pct", 0.85f, bold = true)
            FilesUi.row(this, dot, getString(s.label), null, right, s.type?.let { t -> { openType(t, place) } })
        }
        column.addView(FilesUi.cardOf(this, rows), FilesUi.lp(top = dp(12)))
        if (place.kind == Places.Kind.PHONE) {
            column.addView(FilesUi.button(this, getString(R.string.f_free_up), R.drawable.f_ic_clean, true) {
                startActivity(Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_TAB, MainActivity.CLEAN).addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP))
                finish()
            }, FilesUi.lp(top = dp(18)))
        }
    }

    private fun openType(type: String, place: Places.Place) {
        startActivity(Intent(this, MimeTypesActivity::class.java).apply {
            putExtra(SHOW_MIMETYPE, type)
            putExtra(VOLUME_NAME, place.volume)
        })
    }

    /** A ring split into slices, each in its colour, with a little gap between. */
    private class Donut(c: Context, val parts: List<Pair<Long, Int>>) : View(c) {
        private val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.BUTT }

        init {
            importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        }

        override fun onDraw(canvas: Canvas) {
            val w = minOf(width, height).toFloat()
            val stroke = w * 0.16f
            p.strokeWidth = stroke
            val r = RectF(stroke / 2, stroke / 2, w - stroke / 2, w - stroke / 2)
            val total = parts.sumOf { it.first }.coerceAtLeast(1)
            var start = -90f
            for ((size, colour) in parts) {
                val sweep = 360f * size / total
                if (sweep <= 0f) continue
                p.color = colour
                canvas.drawArc(r, start, (sweep - 1.2f).coerceAtLeast(0.6f), false, p)
                start += sweep
            }
        }
    }
}
