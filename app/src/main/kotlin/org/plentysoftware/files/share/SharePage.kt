package org.plentysoftware.files.share

import android.annotation.SuppressLint
import android.app.Activity
import android.content.Intent
import android.view.Gravity
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import org.plentysoftware.files.R
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi

/**
 * The Share tab, as designed: big Send and Receive buttons, the phones and computers nearby on your Wi-Fi (Plenty
 * Files and LocalSend), and other ways to send: a QR code, Bluetooth, or any app.
 */
@SuppressLint("ViewConstructor")
class SharePage(private val activity: Activity) : ScrollView(activity) {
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

    /** The tab went away: stop listening for phones nearby. */
    fun hidden() = Nearby.stop("share-tab")

    fun refresh() {
        draw()
        Nearby.start(activity, "share-tab") { activity.runOnUiThread { if (!activity.isDestroyed) draw() } }
    }

    private fun draw() {
        column.removeAllViews()
        val big = LinearLayout(activity).apply { orientation = LinearLayout.HORIZONTAL }
        big.addView(bigButton(R.string.f_share_send, R.drawable.f_ic_send, true) { SendActivity.pick(activity) }, LinearLayout.LayoutParams(0, dp(96), 1f))
        big.addView(bigButton(R.string.f_share_receive, R.drawable.f_ic_receive, false) { ReceiveActivity.open(activity) },
            LinearLayout.LayoutParams(0, dp(96), 1f).apply { marginStart = dp(10) })
        column.addView(big)

        column.addView(FilesUi.heading(activity, activity.getString(R.string.sh_nearby)))
        val peers = Nearby.peers()
        if (peers.isEmpty()) {
            column.addView(PlentyUi.text(activity, activity.getString(R.string.sh_nearby_none), 0.88f, FilesUi.muted(activity)).apply { setPadding(dp(6), 0, dp(6), 0) })
        } else {
            column.addView(FilesUi.cardOf(activity, peers.map { p ->
                FilesUi.row(activity, PlentyUi.avatar(activity, p.alias, null, 40), p.alias, p.deviceModel ?: activity.getString(R.string.sh_localsend), FilesUi.chevron(activity)) {
                    SendActivity.pick(activity, p.fingerprint)
                }
            }))
        }

        column.addView(FilesUi.heading(activity, activity.getString(R.string.f_share_other_ways)))
        val rows = listOf(
            FilesUi.row(activity, FilesUi.tile(activity, R.drawable.f_ic_qr, FilesUi.ink(activity, "green"), 38, 20), activity.getString(R.string.f_share_qr), activity.getString(R.string.f_share_qr_body), FilesUi.chevron(activity)) {
                SendActivity.pick(activity, SendActivity.QR)
            },
            FilesUi.row(activity, FilesUi.tile(activity, R.drawable.f_ic_bluetooth, FilesUi.ink(activity, "blue"), 38, 20), activity.getString(R.string.f_share_bt), activity.getString(R.string.f_share_bt_body), FilesUi.chevron(activity)) {
                SendActivity.pick(activity, SendActivity.BLUETOOTH)
            },
            FilesUi.row(activity, FilesUi.tile(activity, R.drawable.f_ic_apps_share, FilesUi.ink(activity, "purple"), 38, 20), activity.getString(R.string.f_share_apps), activity.getString(R.string.f_share_apps_body), FilesUi.chevron(activity)) {
                SendActivity.pick(activity, SendActivity.APPS)
            },
            FilesUi.row(activity, FilesUi.tile(activity, R.drawable.f_ic_lock, FilesUi.ink(activity, "grey"), 38, 20), activity.getString(R.string.f_soon_server_send), activity.getString(R.string.f_coming_soon), null) {
                PlentyDialogs.show(activity, activity.getString(R.string.f_soon_server_send), activity.getString(R.string.f_soon_server_send_info), activity.getString(R.string.ok), {})
            },
        )
        column.addView(FilesUi.cardOf(activity, rows))
        column.addView(PlentyUi.text(activity, activity.getString(R.string.sh_visible_as, ShareSettings.name(activity)), 0.8f, FilesUi.muted(activity)).apply {
            setPadding(dp(6), dp(14), dp(6), 0)
        })
    }

    private fun bigButton(label: Int, icon: Int, filled: Boolean, onClick: () -> Unit): LinearLayout {
        val accent = PlentyTheme.buttonColor(activity)
        val fg = if (filled) PlentyTheme.onColor(accent) else PlentyTheme.textAccent(activity)
        val b = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            isClickable = true
            isFocusable = true
            contentDescription = activity.getString(label)
            setOnClickListener { onClick() }
        }
        if (filled) b.background = PlentyUi.rounded(activity, accent, 22) else PlentyUi.card(b, 22)
        b.addView(android.widget.ImageView(activity).apply {
            setImageResource(icon)
            imageTintList = android.content.res.ColorStateList.valueOf(fg)
        }, LinearLayout.LayoutParams(dp(28), dp(28)))
        b.addView(PlentyUi.text(activity, activity.getString(label), 1.05f, fg, bold = true).apply { setPadding(0, dp(6), 0, 0) },
            LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        return b
    }
}
