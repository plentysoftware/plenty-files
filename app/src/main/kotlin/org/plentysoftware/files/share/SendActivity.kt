package org.plentysoftware.files.share

import org.plentysoftware.files.security.Inbound
import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.Gravity
import android.widget.LinearLayout
import android.widget.ProgressBar
import androidx.activity.result.contract.ActivityResultContracts
import com.journeyapps.barcodescanner.ScanContract
import com.journeyapps.barcodescanner.ScanOptions
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * Sending files: pick them (or they come from Browse, or from another app's Share), then pick who: a phone or
 * computer nearby, a phone by its QR code, Bluetooth, or any app. Full quality, nothing squashed.
 */
class SendActivity : FilesBaseActivity() {
    companion object {
        const val TARGET = "target"
        const val QR = "qr"
        const val BLUETOOTH = "bluetooth"
        const val APPS = "apps"
        const val URIS = "uris"

        /** Picks files to send, then sends them to [target] (a peer's fingerprint, or one of the ways above). */
        fun pick(activity: Activity, target: String? = null) =
            activity.startActivity(org.plentysoftware.files.security.Inbound.mark(activity, Intent(activity, SendActivity::class.java).putExtra(TARGET, target)))

        fun send(activity: Activity, uris: List<Uri>) =
            activity.startActivity(org.plentysoftware.files.security.Inbound.mark(activity, Intent(activity, SendActivity::class.java).putParcelableArrayListExtra(URIS, ArrayList(uris))))
    }

    private class Picked(val uri: Uri, val name: String, val size: Long, val mime: String)

    private var picked: List<Picked> = emptyList()
    private var target: String? = null
    private var busy = false

    private val pickFiles = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isEmpty()) finish() else got(uris)
    }

    /** Plenty Files' own Browse to pick from (Android's picker if that can't open). */
    private val pickOwn = registerForActivityResult(org.plentysoftware.files.ui.OwnPicker()) { uris ->
        if (uris.isEmpty()) finish() else got(uris)
    }

    private val scanCode = registerForActivityResult(ScanContract()) { r ->
        val text = r.contents ?: return@registerForActivityResult
        val peer = LocalSend.peerFromCode(text)
        if (peer == null) toast(R.string.sh_not_a_code) else sendTo(peer)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(getString(R.string.f_share_send))
        // only Plenty Files itself can say who to send to: another app's Share always stops here for you to pick
        val own = Inbound.isOwn(this, intent)
        target = if (own) intent.getStringExtra(TARGET) else null
        val incoming = ArrayList<Uri>()
        try {
            if (own) intent.getParcelableArrayListExtra<Uri>(URIS)?.let { incoming.addAll(it) }
            if (intent.action == Intent.ACTION_SEND) (intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM))?.let { incoming.add(it) }
            if (intent.action == Intent.ACTION_SEND_MULTIPLE) intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)?.let { incoming.addAll(it) }
        } catch (_: Exception) {
            // a malformed share from another app
        }
        // another app can't have Plenty Files send its own private files (the safe folder, its settings)
        val refused = if (own) 0 else incoming.count { Inbound.isPrivateUri(this, it) }
        if (refused > 0) {
            incoming.removeAll { Inbound.isPrivateUri(this, it) }
            toast(R.string.f_private_refused)
            if (incoming.isEmpty()) {
                finish()
                return
            }
        }
        Nearby.start(this, "send") { runOnUiThread { if (!isDestroyed && !busy) draw() } }
        if (incoming.isNotEmpty()) got(incoming) else if (savedInstanceState == null) {
            try {
                try {
                    pickOwn.launch(Unit)
                } catch (_: Exception) {
                    pickFiles.launch(arrayOf("*/*"))
                }
            } catch (_: Exception) {
                finish()
            }
        }
    }

    private fun got(uris: List<Uri>) {
        picked = uris.map { u ->
            var name = u.lastPathSegment ?: "file"
            var size = -1L
            try {
                contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
                    if (c.moveToFirst()) {
                        name = c.getString(0) ?: name
                        if (!c.isNull(1)) size = c.getLong(1)
                    }
                }
            } catch (_: Exception) {
            }
            if (u.scheme == "file") size = java.io.File(u.path ?: "").length()
            Picked(u, name, size, contentResolver.getType(u) ?: "application/octet-stream")
        }
        when (target) {
            null -> draw()
            QR -> scanCode.launch(ScanOptions().setPrompt(getString(R.string.sh_scan_their_code)).setBeepEnabled(false).setOrientationLocked(false))
            BLUETOOTH -> bluetooth()
            APPS -> apps()
            else -> LocalSend.peers[target]?.let { sendTo(it) } ?: draw()
        }
    }

    private fun what(): String = if (picked.size == 1) picked[0].name else resources.getQuantityString(R.plurals.f_n_files, picked.size, picked.size)

    private fun draw() {
        column.removeAllViews()
        if (picked.isEmpty()) return
        val total = picked.filter { it.size > 0 }.sumOf { it.size }
        column.addView(PlentyUi.text(this, getString(R.string.sh_send_to, what()), 1.15f, bold = true).apply { setPadding(dp(6), dp(6), dp(6), 0) })
        if (total > 0) column.addView(PlentyUi.text(this, total.formatSize(), 0.85f, FilesUi.muted(this)).apply { setPadding(dp(6), dp(2), dp(6), 0) })
        column.addView(FilesUi.heading(this, getString(R.string.sh_nearby)))
        val peers = Nearby.peers()
        if (peers.isEmpty()) column.addView(PlentyUi.text(this, getString(R.string.sh_nearby_none), 0.88f, FilesUi.muted(this)).apply { setPadding(dp(6), 0, dp(6), 0) })
        else column.addView(FilesUi.cardOf(this, peers.map { p ->
            FilesUi.row(this, PlentyUi.avatar(this, p.alias, null, 40), p.alias, p.deviceModel ?: getString(R.string.sh_localsend), FilesUi.chevron(this)) { sendTo(p) }
        }))
        column.addView(FilesUi.heading(this, getString(R.string.f_share_other_ways)))
        column.addView(FilesUi.cardOf(this, listOf(
            FilesUi.row(this, FilesUi.tile(this, R.drawable.f_ic_qr, FilesUi.ink(this, "green"), 38, 20), getString(R.string.f_share_qr), getString(R.string.f_share_qr_body), FilesUi.chevron(this)) {
                scanCode.launch(ScanOptions().setPrompt(getString(R.string.sh_scan_their_code)).setBeepEnabled(false).setOrientationLocked(false))
            },
            FilesUi.row(this, FilesUi.tile(this, R.drawable.f_ic_bluetooth, FilesUi.ink(this, "blue"), 38, 20), getString(R.string.f_share_bt), getString(R.string.f_share_bt_body), FilesUi.chevron(this)) { bluetooth() },
            FilesUi.row(this, FilesUi.tile(this, R.drawable.f_ic_apps_share, FilesUi.ink(this, "purple"), 38, 20), getString(R.string.f_share_apps), getString(R.string.f_share_apps_body), FilesUi.chevron(this)) { apps() },
        )))
    }

    override fun onDestroy() {
        super.onDestroy()
        Nearby.stop("send")
    }

    private fun shareIntent(): Intent {
        val uris = ArrayList(picked.map { it.uri })
        val i = if (uris.size == 1) Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_STREAM, uris[0])
        else Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
        i.type = if (picked.map { it.mime }.distinct().size == 1) picked[0].mime else "*/*"
        i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        return i
    }

    private fun apps() {
        startActivity(Intent.createChooser(shareIntent(), what()))
        finish()
    }

    private fun bluetooth() {
        val i = shareIntent().setPackage("com.android.bluetooth")
        try {
            startActivity(i)
        } catch (_: Exception) {
            toast(R.string.sh_bluetooth_missing)
            startActivity(Intent.createChooser(shareIntent(), what()))
        }
        finish()
    }

    private fun sendTo(peer: LocalSend.Peer) {
        if (busy) return
        busy = true
        column.removeAllViews()
        val title = PlentyUi.text(this, getString(R.string.sh_sending, peer.alias), 1.15f, bold = true).apply { setPadding(dp(6), dp(20), dp(6), dp(12)) }
        val bar = ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal).apply {
            max = 1000
            progressTintList = android.content.res.ColorStateList.valueOf(PlentyTheme.buttonColor(this@SendActivity))
        }
        val line = PlentyUi.text(this, what(), 0.88f, FilesUi.muted(this)).apply { setPadding(dp(6), dp(8), dp(6), 0) }
        column.addView(title)
        column.addView(bar, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(10)).apply { setMargins(dp(6), 0, dp(6), 0) })
        column.addView(line)
        val total = picked.sumOf { it.size.coerceAtLeast(0) }.coerceAtLeast(1)
        val before = picked.runningFold(0L) { acc, p -> acc + p.size.coerceAtLeast(0) }
        ensureBackgroundThread {
            val files = picked.map { p -> LocalSend.Outgoing(p.name, p.size.coerceAtLeast(0), p.mime) { contentResolver.openInputStream(p.uri) ?: throw Exception(p.name) } }
            val result = LocalSend.send(this, peer, files) { i, sent ->
                runOnUiThread {
                    bar.progress = ((before[i] + sent) * 1000 / total).toInt()
                    line.text = "${picked[i].name} · ${(before[i] + sent).formatSize()} / ${total.formatSize()}"
                }
            }
            runOnUiThread {
                busy = false
                when (result) {
                    null -> {
                        toast(getString(R.string.sh_sent, peer.alias))
                        finish()
                    }
                    "declined" -> PlentyDialogs.show(this, peer.alias, getString(R.string.sh_declined, peer.alias), getString(R.string.ok), { finish() })
                    "busy" -> PlentyDialogs.show(this, peer.alias, getString(R.string.sh_busy, peer.alias), getString(R.string.ok), { draw() })
                    else -> PlentyDialogs.show(this, peer.alias, getString(R.string.sh_failed, result), getString(R.string.ok), { draw() })
                }
            }
        }
    }
}
