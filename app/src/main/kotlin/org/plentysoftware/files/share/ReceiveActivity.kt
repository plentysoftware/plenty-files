package org.plentysoftware.files.share

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.WindowManager
import android.widget.ImageView
import android.widget.LinearLayout
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.activities.MainActivity
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.share.SendOnce
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.toast
import java.io.File

/**
 * Receive: while this screen is open, phones and computers on the same Wi-Fi (Plenty Files and LocalSend) can
 * send to this phone, and each sender is asked about first. A QR code lets another Plenty Files phone find it
 * straight away. Received files go to Download/Plenty Files (Settings, Sharing can change that).
 */
class ReceiveActivity : FilesBaseActivity(), LocalSend.Listener {
    companion object {
        fun open(activity: Activity) = activity.startActivity(Intent(activity, ReceiveActivity::class.java))
    }

    private lateinit var log: LinearLayout
    private val got = ArrayList<File>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(getString(R.string.f_share_receive))
        window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
        draw()
    }

    override fun onResume() {
        super.onResume()
        LocalSend.listener = this
        Nearby.start(this, "receive") {}
        org.fossify.commons.helpers.ensureBackgroundThread {
            try {
                LocalSend.ensureServer(this)
            } catch (_: Exception) {
            }
            runOnUiThread { if (!isDestroyed) draw() }
        }
    }

    override fun onPause() {
        super.onPause()
        // nothing comes in once you've left this screen
        if (LocalSend.listener === this) LocalSend.listener = null
        Nearby.stop("receive")
    }

    private fun draw() {
        column.removeAllViews()
        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(20), dp(22), dp(20), dp(20))
        }
        PlentyUi.card(card, 22)
        card.addView(FilesUi.accentTile(this, R.drawable.f_ic_receive, 56))
        card.addView(PlentyUi.text(this, getString(R.string.sh_receive_title), 1.3f, bold = true).apply { gravity = Gravity.CENTER; setPadding(0, dp(12), 0, dp(4)) })
        val code = LocalSend.receiveCode(this)
        if (code == null) {
            card.addView(PlentyUi.text(this, getString(R.string.sh_no_wifi), 0.92f).apply { gravity = Gravity.CENTER })
        } else {
            card.addView(PlentyUi.text(this, getString(R.string.sh_receive_body, ShareSettings.name(this)), 0.92f).apply { gravity = Gravity.CENTER; alpha = 0.85f })
            SendOnce.qr(code, dp(220))?.let { bmp ->
                card.addView(ImageView(this).apply {
                    setImageBitmap(bmp)
                    setBackgroundColor(Color.WHITE)
                    setPadding(dp(10), dp(10), dp(10), dp(10))
                    contentDescription = getString(R.string.sh_receive_code)
                }, LinearLayout.LayoutParams(dp(240), dp(240)).apply { topMargin = dp(16) })
                card.addView(PlentyUi.text(this, getString(R.string.sh_receive_code), 0.82f, FilesUi.muted(this)).apply { gravity = Gravity.CENTER; setPadding(0, dp(8), 0, 0) })
            }
        }
        column.addView(card)
        log = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(log, FilesUi.lp(top = dp(12)))
        showGot()
    }

    private fun showGot() {
        if (!::log.isInitialized) return
        log.removeAllViews()
        if (got.isEmpty()) return
        log.addView(FilesUi.heading(this, getString(R.string.sh_saved_in, ShareSettings.receiveFolder(this).name)))
        log.addView(FilesUi.cardOf(this, got.takeLast(20).reversed().map { f ->
            FilesUi.row(this, FilesUi.tile(this, R.drawable.f_ic_document, FilesUi.ink(this, "green"), 38, 20), f.name, f.length().formatSize(), FilesUi.chevron(this)) {
                startActivity(org.plentysoftware.files.security.Inbound.mark(this, Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_PATH, f.absolutePath)))
            }
        }))
        log.addView(FilesUi.button(this, getString(R.string.sh_open_folder), R.drawable.f_ic_folder, false) {
            startActivity(org.plentysoftware.files.security.Inbound.mark(this, Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_PATH, ShareSettings.receiveFolder(this).absolutePath)))
        }, FilesUi.lp(top = dp(10)))
    }

    // ------------------------------------------------------------------ LocalSend.Listener (background threads)

    override fun ask(incoming: LocalSend.Incoming): Boolean {
        val answer = LocalSend.Answer()
        runOnUiThread {
            if (isDestroyed) return@runOnUiThread answer.give(false)
            val total = incoming.files.sumOf { it.size }
            val list = incoming.files.take(8).joinToString("\n") { "• " + it.name } + if (incoming.files.size > 8) "\n…" else ""
            PlentyDialogs.show(this, getString(R.string.sh_accept_title, incoming.sender), "$list\n\n${total.formatSize()}",
                getString(R.string.sh_accept), { answer.give(true) }, getString(R.string.sh_decline), { answer.give(false) })
                ?.setOnCancelListener { answer.give(false) }
        }
        return answer.await()
    }

    override fun progress(file: LocalSend.IncomingFile, done: Long) {}

    override fun received(file: File) {
        runOnUiThread {
            got.add(file)
            toast(getString(R.string.sh_received, file.name))
            showGot()
        }
    }

    override fun failed(name: String, why: String) {
        runOnUiThread { toast(getString(R.string.sh_failed, "$name ($why)")) }
    }
}
