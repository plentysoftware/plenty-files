package org.plentysoftware.files.scan

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.os.Environment
import android.text.format.DateUtils
import android.view.Gravity
import android.widget.LinearLayout
import android.widget.ScrollView
import org.plentysoftware.files.R
import org.plentysoftware.files.open.Opener
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.helpers.ensureBackgroundThread
import java.io.File

/**
 * The Scan tab: a big Start scanning button (the camera finds the page, straightens it and cleans it up), From your
 * photos, and your recent scans underneath.
 */
@SuppressLint("ViewConstructor")
class ScanPage(private val activity: Activity) : ScrollView(activity) {
    private val column = LinearLayout(activity).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(16), dp(12), dp(16), dp(120))
    }

    init {
        isFillViewport = true
        clipToPadding = false
        addView(column)
    }

    private fun dp(v: Int) = PlentyUi.dp(activity, v)

    fun refresh() {
        draw(emptyList())
        ensureBackgroundThread {
            val recent = recentScans(activity)
            activity.runOnUiThread { if (!activity.isDestroyed) draw(recent) }
        }
    }

    private fun draw(recent: List<File>) {
        column.removeAllViews()
        val card = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(20), dp(22), dp(20), dp(20))
        }
        PlentyUi.card(card, 22)
        card.addView(FilesUi.accentTile(activity, R.drawable.f_ic_scan, 60))
        card.addView(PlentyUi.text(activity, activity.getString(R.string.f_scan_title), 1.3f, bold = true).apply {
            gravity = Gravity.CENTER
            setPadding(0, dp(12), 0, dp(4))
            androidx.core.view.ViewCompat.setAccessibilityHeading(this, true)
        })
        card.addView(PlentyUi.text(activity, activity.getString(R.string.f_scan_body), 0.9f).apply { gravity = Gravity.CENTER; alpha = 0.85f })
        card.addView(FilesUi.button(activity, activity.getString(R.string.f_scan_start), R.drawable.f_ic_scan, true) {
            activity.startActivity(Intent(activity, ScanActivity::class.java))
        }, FilesUi.lp(top = dp(18)))
        card.addView(FilesUi.button(activity, activity.getString(R.string.f_scan_from_photos), R.drawable.f_ic_photos, false) {
            activity.startActivity(Intent(activity, ScanActivity::class.java).putExtra(ScanActivity.FROM_PHOTOS, true))
        }, FilesUi.lp(top = dp(10)))
        column.addView(card)

        column.addView(FilesUi.heading(activity, activity.getString(R.string.f_scan_recent)))
        if (recent.isEmpty()) {
            column.addView(PlentyUi.text(activity, activity.getString(R.string.f_scan_none), 0.9f, FilesUi.muted(activity)).apply { setPadding(dp(6), 0, dp(6), 0) })
        } else {
            val rows = recent.take(12).map { f ->
                FilesUi.row(activity, FilesUi.tile(activity, R.drawable.f_ic_pdf, FilesUi.ink(activity, "purple"), 40, 20), f.name,
                    listOf(f.length().formatSize(), DateUtils.getRelativeTimeSpanString(f.lastModified(), System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS)).joinToString(" · "),
                    FilesUi.chevron(activity)) {
                    Opener.open(activity, f, null) ?: activity.startActivity(Intent(activity, org.plentysoftware.files.activities.MainActivity::class.java)
                        .putExtra(org.plentysoftware.files.activities.MainActivity.EXTRA_OPEN_PATH, f.absolutePath))
                }
            }
            column.addView(FilesUi.cardOf(activity, rows))
        }
    }

    companion object {
        fun defaultFolder(): File = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOCUMENTS), "Scans")

        fun recentScans(activity: Activity): List<File> {
            val folder = ScanSettings.folder(activity)
            return folder.listFiles()?.filter { it.isFile && (it.extension.equals("pdf", true) || it.extension.equals("jpg", true) || it.extension.equals("png", true)) }
                ?.sortedByDescending { it.lastModified() }.orEmpty()
        }
    }
}
