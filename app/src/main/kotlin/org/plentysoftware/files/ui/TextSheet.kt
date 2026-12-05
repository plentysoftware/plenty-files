package org.plentysoftware.files.ui

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.ScrollView
import androidx.core.view.ViewCompat
import com.google.android.material.bottomsheet.BottomSheetBehavior
import com.google.android.material.bottomsheet.BottomSheetDialog
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.files.R
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi

/**
 * "Select text": a sheet with the text of a page (or a picture) that you can select like any text, with
 * Copy all and Share. [load] runs off the main thread and hands back the text, and whether it was read from a
 * picture (then a note says to check it, because reading pictures isn't perfect).
 */
object TextSheet {
    fun show(activity: Activity, title: String, load: (done: (String, Boolean) -> Unit) -> Unit) {
        val c: Context = activity
        val dp = { v: Int -> PlentyUi.dp(c, v) }
        val d = BottomSheetDialog(c)
        val box = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(18), dp(10), dp(18), dp(20))
            background = PlentyUi.rounded(c, c.getProperBackgroundColor(), 28, bottom = false)
        }
        box.addView(View(c).apply {
            background = PlentyUi.rounded(c, PlentyTheme.mix(c.getProperTextColor(), c.getProperBackgroundColor(), 0.7f), 3)
        }, LinearLayout.LayoutParams(dp(36), dp(5)).apply { gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(12) })
        box.addView(PlentyUi.text(c, title, 1.25f, bold = true).apply { ViewCompat.setAccessibilityHeading(this, true) })
        val note = PlentyUi.text(c, c.getString(R.string.ts_reading), 0.85f, FilesUi.muted(c)).apply { setPadding(0, dp(4), 0, dp(10)) }
        box.addView(note)
        val spinner = ProgressBar(c)
        box.addView(spinner, LinearLayout.LayoutParams(dp(40), dp(40)).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(16); bottomMargin = dp(16) })
        val body = PlentyUi.text(c, "", 1f).apply {
            setTextIsSelectable(true)
            setPadding(dp(14), dp(12), dp(14), dp(12))
            background = PlentyUi.rounded(c, PlentyUi.cardColor(c), 16)
            visibility = View.GONE
        }
        val scroll = ScrollView(c).apply { addView(body) }
        box.addView(scroll, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        val buttons = LinearLayout(c).apply { orientation = LinearLayout.HORIZONTAL; visibility = View.GONE }
        buttons.addView(FilesUi.button(c, c.getString(R.string.f_tab_share), R.drawable.f_ic_share, false) {
            val t = body.text.toString()
            if (t.isNotBlank()) c.startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, t), title))
        }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        buttons.addView(FilesUi.button(c, c.getString(R.string.ts_copy_all), R.drawable.f_ic_copy, true) {
            val t = body.text.toString()
            (c.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText(title, t))
            c.toast(R.string.ts_copied)
        }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(10) })
        box.addView(buttons, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(12) })
        d.setContentView(box, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, (c.resources.displayMetrics.heightPixels * 0.8f).toInt()))
        d.setOnShowListener {
            d.findViewById<View>(com.google.android.material.R.id.design_bottom_sheet)?.let {
                it.setBackgroundColor(android.graphics.Color.TRANSPARENT)
                BottomSheetBehavior.from(it).apply { state = BottomSheetBehavior.STATE_EXPANDED; skipCollapsed = true }
            }
        }
        d.show()
        ensureBackgroundThread {
            load { text, fromPicture ->
                activity.runOnUiThread {
                    if (!d.isShowing) return@runOnUiThread
                    spinner.visibility = View.GONE
                    if (text.isBlank()) {
                        note.text = c.getString(R.string.ts_none)
                        return@runOnUiThread
                    }
                    note.text = c.getString(if (fromPicture) R.string.ts_from_picture else R.string.ts_select_hint)
                    body.text = text
                    body.visibility = View.VISIBLE
                    buttons.visibility = View.VISIBLE
                }
            }
        }
    }
}
