package org.plentysoftware.files.clean

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.os.Build
import android.os.storage.StorageManager
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import org.plentysoftware.files.R
import org.plentysoftware.files.storage.Places
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * The Clean tab, as designed: how full the phone is, how much could be freed, the storage map, then a card for
 * each kind of clean-up with a Review button. Nothing is ever deleted from here directly: Review shows the list
 * first, and what's removed goes to the recycle bin for 30 days.
 */
@SuppressLint("ViewConstructor")
class CleanPage(private val activity: Activity) : ScrollView(activity) {
    private val column = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(16), dp(12), dp(16), dp(120))
    }
    private var scanning = false
    private var phone: Places.Place? = null

    init {
        isFillViewport = true
        clipToPadding = false
        addView(column)
    }

    private fun dp(v: Int) = PlentyUi.dp(activity, v)

    fun refresh() {
        draw(Cleaner.last)
        if (scanning) return
        scanning = true
        ensureBackgroundThread {
            val p = Places.all(activity).firstOrNull()
            val r = try {
                Cleaner.scan(activity)
            } catch (_: Exception) {
                null
            }
            activity.runOnUiThread {
                scanning = false
                phone = p
                if (!activity.isDestroyed) draw(r)
            }
        }
    }

    private fun draw(r: Cleaner.Result?) {
        column.removeAllViews()
        column.addView(summary(r))
        if (r == null) {
            column.addView(PlentyUi.text(activity, activity.getString(R.string.f_clean_looking), 0.95f, FilesUi.muted(activity)).apply {
                gravity = Gravity.CENTER
                setPadding(dp(16), dp(40), dp(16), dp(16))
            })
            return
        }
        val cards = ArrayList<View>()
        fun add(kind: Cleaner.Kind, title: Int, icon: Int, colour: String, body: String) {
            if (r.all(kind).isEmpty()) return
            cards.add(card(activity.getString(title), body, icon, colour) {
                CleanReviewActivity.open(activity, kind)
            })
        }
        add(Cleaner.Kind.JUNK, R.string.f_clean_junk, R.drawable.f_ic_bin, "red", activity.getString(R.string.f_clean_junk_body, r.size(Cleaner.Kind.JUNK).formatSize()))
        add(Cleaner.Kind.DUPLICATES, R.string.f_clean_duplicates, R.drawable.f_ic_duplicate, "purple",
            activity.getString(R.string.f_clean_duplicates_body, r.count(Cleaner.Kind.DUPLICATES), r.size(Cleaner.Kind.DUPLICATES).formatSize()))
        add(Cleaner.Kind.LARGE, R.string.f_clean_large, R.drawable.f_ic_large, "ochre",
            activity.getString(R.string.f_clean_large_body, r.all(Cleaner.Kind.LARGE).size, r.all(Cleaner.Kind.LARGE).sumOf { it.size }.formatSize()))
        add(Cleaner.Kind.SCREENSHOTS, R.string.f_clean_screenshots, R.drawable.f_ic_screenshot, "teal",
            activity.getString(R.string.f_clean_screenshots_body, r.count(Cleaner.Kind.SCREENSHOTS), r.size(Cleaner.Kind.SCREENSHOTS).formatSize()))
        add(Cleaner.Kind.DOWNLOADS, R.string.f_clean_downloads, R.drawable.f_ic_download, "green",
            activity.getString(R.string.f_clean_downloads_body, r.all(Cleaner.Kind.DOWNLOADS).size, r.all(Cleaner.Kind.DOWNLOADS).sumOf { it.size }.formatSize()))
        add(Cleaner.Kind.APKS, R.string.f_clean_apks, R.drawable.f_ic_apps, "blue",
            activity.getString(R.string.f_clean_apks_body, r.count(Cleaner.Kind.APKS), r.size(Cleaner.Kind.APKS).formatSize()))
        // other apps' caches: only Android may clear these, and it asks you first (Android 11+)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            cards.add(card(activity.getString(R.string.f_clean_cache), activity.getString(R.string.f_clean_cache_body), R.drawable.f_ic_clean, "grey") { clearCaches() })
        }
        if (cards.isEmpty()) {
            column.addView(PlentyUi.text(activity, activity.getString(R.string.f_clean_nothing), 0.95f, FilesUi.muted(activity)).apply {
                gravity = Gravity.CENTER
                setPadding(dp(16), dp(40), dp(16), dp(16))
            })
        }
        cards.forEach { column.addView(it, FilesUi.lp(top = dp(10))) }
        column.addView(PlentyUi.text(activity, activity.getString(R.string.f_clean_note), 0.82f, FilesUi.muted(activity)).apply { setPadding(dp(6), dp(14), dp(6), 0) })
    }

    private fun summary(r: Cleaner.Result?): View {
        val p = phone
        val card = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(16), dp(16), dp(16), dp(16))
        }
        PlentyUi.card(card, 22)
        val fraction = p?.usedFraction ?: 0f
        card.addView(Ring(activity, fraction), LinearLayout.LayoutParams(dp(86), dp(86)))
        val words = LinearLayout(activity).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(16), 0, 0, 0) }
        if (p != null) words.addView(PlentyUi.text(activity, activity.getString(R.string.f_clean_summary, p.used.formatSize(), p.total.formatSize()), 1f, bold = true))
        if (r != null && r.total > 0) words.addView(PlentyUi.text(activity, activity.getString(R.string.f_clean_can_free, r.total.formatSize()), 0.88f).apply { setPadding(0, dp(4), 0, 0) })
        words.addView(FilesUi.button(activity, activity.getString(R.string.f_storage_map), R.drawable.f_ic_chart, false) {
            activity.startActivity(Intent(activity, StorageMapActivity::class.java))
        }.apply { minimumHeight = dp(44) }, FilesUi.lp(widthMatch = false, top = dp(10)))
        card.addView(words, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        card.contentDescription = p?.let { activity.getString(R.string.f_clean_summary, it.used.formatSize(), it.total.formatSize()) }
        return card
    }

    private fun card(title: String, body: String, icon: Int, colour: String, review: () -> Unit): View {
        val c = activity
        val btn = PlentyUi.text(c, c.getString(R.string.f_clean_review), 0.88f, PlentyTheme.onColor(PlentyTheme.buttonColor(c)), bold = true).apply {
            gravity = Gravity.CENTER
            minHeight = dp(44)
            minWidth = dp(84)
            setPadding(dp(14), 0, dp(14), 0)
            background = PlentyUi.rounded(c, PlentyTheme.buttonColor(c), 22)
            isClickable = true
            isFocusable = true
            contentDescription = c.getString(R.string.f_clean_review) + ", " + title
            setOnClickListener { review() }
        }
        val row = FilesUi.row(c, FilesUi.tile(c, icon, FilesUi.ink(c, colour), 42, 22), title, body, btn, review)
        return FilesUi.cardOf(c, listOf(row))
    }

    private fun clearCaches() {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.R) return
        try {
            activity.startActivityForResult(Intent(StorageManager.ACTION_CLEAR_APP_CACHE), 0)
        } catch (_: Exception) {
            PlentyDialogs.show(activity, activity.getString(R.string.f_clean_cache), activity.getString(org.fossify.commons.R.string.unknown_error_occurred), activity.getString(R.string.ok), {})
        }
    }

    /** The round "how full" ring. */
    private class Ring(c: Activity, val fraction: Float) : View(c) {
        private val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND }
        private val t = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER; isFakeBoldText = true }

        override fun onDraw(canvas: Canvas) {
            val w = width.toFloat()
            val stroke = w * 0.12f
            p.strokeWidth = stroke
            val r = RectF(stroke / 2, stroke / 2, w - stroke / 2, w - stroke / 2)
            p.color = PlentyTheme.mix(context.getProperTextColor(), PlentyUi.cardColor(context), 0.85f)
            canvas.drawArc(r, 0f, 360f, false, p)
            p.color = PlentyTheme.shownBarColor(context)
            canvas.drawArc(r, -90f, 360f * fraction.coerceIn(0f, 1f), false, p)
            t.color = context.getProperTextColor()
            t.textSize = w * 0.22f
            canvas.drawText("${(fraction * 100).toInt()}%", w / 2, w / 2 + t.textSize / 3, t)
        }
    }
}
