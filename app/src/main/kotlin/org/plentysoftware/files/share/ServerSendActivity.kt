package org.plentysoftware.files.share

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.humanizePath
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.activities.MainActivity
import org.plentysoftware.files.security.Inbound
import org.plentysoftware.files.ui.FilesBars
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose
import java.io.File

/**
 * Send through Plenty Connect: full-quality files to someone on your household server, sealed on this phone so
 * only their phones can open them (the server can't). They're held on the server until picked up, for 7 days at
 * most. Also lists what's waiting for you, to save or turn down.
 */
class ServerSendActivity : FilesBaseActivity() {
    companion object {
        /** Files handed over to send (from another app's Share, or a selection in Browse). */
        const val EXTRA_URIS = "uris"
    }

    private val picked = ArrayList<Uri>()
    private lateinit var body: LinearLayout

    private val pickFiles = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) {
            picked.clear()
            picked.addAll(uris)
            choosePerson()
        }
    }

    private val pickOwn = registerForActivityResult(org.plentysoftware.files.ui.OwnPicker()) { uris ->
        if (uris.isNotEmpty()) {
            picked.clear()
            picked.addAll(uris)
            choosePerson()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(getString(R.string.ps_title))
        body = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(body)
        @Suppress("DEPRECATION")
        intent.getParcelableArrayListExtra<Uri>(EXTRA_URIS)?.let { picked.addAll(it) }
        val actions = FilesBars.ActionBar(this)
        addBottomBar(actions)
        actions.set(listOf(FilesBars.Action("send", R.drawable.f_ic_send, getString(R.string.ps_send_files), primary = true) {
            if (picked.isNotEmpty()) choosePerson() else try {
                pickOwn.launch(Unit)
            } catch (_: Exception) {
                pickFiles.launch(arrayOf("*/*"))
            }
        }))
        load()
    }

    private fun load() {
        body.removeAllViews()
        body.addView(PlentyUi.text(this, getString(R.string.ps_intro), 0.92f, FilesUi.muted(this)).apply { setPadding(dp(6), 0, dp(6), dp(14)) })
        if (!ParcelClient.joined(this)) {
            body.addView(FilesUi.cardOf(this, listOf(FilesUi.row(this, FilesUi.accentTile(this, R.drawable.f_ic_nas), getString(R.string.ps_join_first), getString(R.string.ps_join_first_info), FilesUi.chevron(this)) {
                org.plentysoftware.settings.PlentySettingsScreen.open(this, org.plentysoftware.files.activities.SettingsActivity::class.java, org.plentysoftware.settings.ConnectPage.ID)
            })))
            return
        }
        val spinner = ProgressBar(this)
        body.addView(spinner, LinearLayout.LayoutParams(dp(40), dp(40)).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(24) })
        ensureBackgroundThread {
            val result = try {
                // what the server can do comes first: an older server needs an update (never a version compare)
                ParcelClient.checkServer(this)
                Result.success(ParcelClient.waiting(this))
            } catch (e: Exception) {
                Result.failure(e)
            }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                body.removeView(spinner)
                result.onFailure { e ->
                    body.addView(FilesUi.cardOf(this, listOf(FilesUi.row(this, FilesUi.accentTile(this, R.drawable.f_ic_info),
                        getString(if (e is ParcelClient.NeedsUpdate) R.string.ps_needs_update else R.string.ps_cant_reach_title),
                        describe(e), null, null))))
                }
                result.onSuccess { list ->
                    body.addView(FilesUi.heading(this, getString(R.string.ps_waiting)))
                    if (list.isEmpty()) body.addView(PlentyUi.text(this, getString(R.string.ps_nothing_waiting), 0.9f, FilesUi.muted(this)).apply { setPadding(dp(6), 0, dp(6), 0) })
                    else body.addView(FilesUi.cardOf(this, list.map { w ->
                        FilesUi.row(this, FilesUi.tile(this, R.drawable.f_ic_receive, FilesUi.ink(this, "green")), w.name,
                            getString(R.string.ps_from, w.fromName, w.size.formatSize()), FilesUi.chevron(this)) { pickUp(w) }
                    }))
                    if (picked.isNotEmpty()) choosePerson()
                }
            }
        }
    }

    private fun pickUp(w: ParcelClient.Waiting) {
        PlentyDialogs.choose(this, w.name, getString(R.string.ps_from, w.fromName, w.size.formatSize()), listOf(
            PlentyChoice(getString(R.string.ps_save), getString(R.string.ps_save_info)) { save(w) },
            PlentyChoice(getString(R.string.ps_decline), danger = true) {
                ensureBackgroundThread {
                    try {
                        ParcelClient.decline(this, w)
                    } catch (_: Exception) {
                    }
                    runOnUiThread { load() }
                }
            },
        ))
    }

    private fun save(w: ParcelClient.Waiting) {
        val (wait, label) = busy(getString(R.string.ps_receiving))
        // where Settings › Sharing says received files go (Download › Plenty Files to start), in a folder per sender
        val dir = File(ShareSettings.receiveFolder(this), getString(R.string.ps_folder_from, org.plentysoftware.files.share.Parcel.safeName(w.fromName, "?")))
        ensureBackgroundThread {
            var shown = -1
            val result = try {
                Result.success(ParcelClient.receive(this, w, dir) { got, size ->
                    val pct = if (size > 0) (got * 100 / size).toInt().coerceIn(0, 100) else 0
                    // only when the number changes (the download reports every few KB)
                    if (pct != shown) {
                        shown = pct
                        runOnUiThread { label.text = getString(R.string.ps_receiving_pct, pct) }
                    }
                })
            } catch (e: Exception) {
                Result.failure(e)
            }
            runOnUiThread {
                wait.dismiss()
                if (isDestroyed) return@runOnUiThread
                result.onFailure { e ->
                    PlentyDialogs.show(this, w.name, getString(R.string.ps_receive_failed) + "\n\n" + describe(e), getString(R.string.ok), {})
                }
                result.onSuccess { out ->
                    android.media.MediaScannerConnection.scanFile(applicationContext, arrayOf(out.absolutePath), null, null)
                    PlentyDialogs.show(this, getString(R.string.ps_saved_title), getString(R.string.ps_saved, out.name, humanizePath(out.parent ?: "")), getString(R.string.sh_open_folder), {
                        startActivity(Inbound.mark(this, Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_PATH, out.parent)))
                    }, getString(R.string.ok))
                }
                load()
            }
        }
    }

    /** What went wrong, in plain words: the server's own words when it refused, never a code. */
    private fun describe(e: Throwable): String = when (e) {
        is ParcelClient.NeedsUpdate -> getString(R.string.ps_needs_update_info)
        is ParcelClient.Refused -> e.message ?: getString(R.string.ps_cant_reach)
        is ParcelClient.NoRoom -> getString(R.string.ps_no_room, e.needed.formatSize())
        is ParcelClient.NobodyCanReceive -> getString(R.string.ps_cant_reach)
        is org.plentysoftware.connect.ConnectClient.ConnectException -> when (e.code) {
            // the shared code's own words for these are already plain
            "unreachable", "insecure", "not-joined", "box", "removed", "replaced", "too-big", "checksum" -> e.message ?: getString(R.string.ps_cant_reach)
            else -> e.message?.takeIf { it.isNotBlank() && !it.startsWith("The server answered") } ?: getString(R.string.ps_cant_reach)
        }
        is java.io.IOException -> getString(R.string.ps_cant_reach)
        // a damaged or changed file is refused while it's opened: nothing is saved
        else -> getString(R.string.ps_damaged)
    }

    private fun nameOf(u: Uri): String = try {
        contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
    } catch (_: Exception) {
        null
    } ?: u.lastPathSegment?.substringAfterLast('/') ?: "File"

    private fun choosePerson() {
        val (wait, _) = busy(getString(R.string.c_loading))
        ensureBackgroundThread {
            val people = try {
                ParcelClient.checkServer(this)
                Result.success(ParcelClient.people(this))
            } catch (e: Exception) {
                Result.failure(e)
            }
            runOnUiThread {
                wait.dismiss()
                people.onFailure { e ->
                    PlentyDialogs.show(this, getString(R.string.ps_title), describe(e), getString(R.string.ok), {})
                }
                people.onSuccess { list ->
                    if (list.isEmpty()) {
                        PlentyDialogs.show(this, getString(R.string.ps_title), getString(R.string.ps_nobody), getString(R.string.ok), {})
                        return@onSuccess
                    }
                    PlentyDialogs.choose(this, resources.getQuantityString(R.plurals.ps_send_n_to, picked.size, picked.size), null, list.map { p ->
                        PlentyChoice(p.name, if (p.keys.isEmpty()) getString(R.string.ps_no_files_app) else null) {
                            if (p.keys.isEmpty()) PlentyDialogs.show(this, p.name, getString(R.string.ps_no_files_app_info, p.name), getString(R.string.ok), {})
                            else send(p)
                        }
                    })
                }
            }
        }
    }

    private fun send(to: ParcelClient.Person) {
        val (wait, label) = busy(getString(R.string.ps_sealing))
        val uris = ArrayList(picked)
        ensureBackgroundThread {
            var sent = 0
            var problem: String? = null
            for ((i, u) in uris.withIndex()) {
                val name = nameOf(u)
                // how big it is, for the progress (sealed straight from the file: no copy of it is made)
                val total = try {
                    contentResolver.openAssetFileDescriptor(u, "r")?.use { it.length }
                } catch (_: Exception) {
                    null
                }?.takeIf { it > 0 } ?: 1L
                var shown = ""
                fun show(text: String) {
                    // only when the words change (sealing reports every 64 KB)
                    if (text != shown) {
                        shown = text
                        runOnUiThread { label.text = text }
                    }
                }
                try {
                    ParcelClient.send(this, { contentResolver.openInputStream(u) ?: throw java.io.FileNotFoundException(name) }, name, to,
                        progress = { done -> show(getString(R.string.ps_sealing_n, i + 1, uris.size, (done * 100 / total).toInt().coerceIn(0, 100))) },
                        uploading = { done, size -> show(getString(R.string.ps_sending_n, i + 1, uris.size, (done * 100 / size.coerceAtLeast(1)).toInt().coerceIn(0, 100))) },
                    )
                    sent++
                } catch (e: ParcelClient.NeedsUpdate) {
                    problem = describe(e)
                    break
                } catch (e: Exception) {
                    problem = describe(e)
                }
            }
            runOnUiThread {
                wait.dismiss()
                picked.clear()
                val msg = if (sent == 0 && problem != null) problem!!
                else resources.getQuantityString(R.plurals.ps_sent, sent, sent, to.name) + (problem?.let { "\n\n" + getString(R.string.ps_some_failed, it) } ?: "")
                PlentyDialogs.show(this, getString(R.string.ps_title), msg, getString(R.string.ok), {})
            }
        }
    }

    private fun busy(text: String): Pair<androidx.appcompat.app.AlertDialog, TextView> {
        val label = PlentyUi.text(this, text).apply { setPadding(dp(16), 0, 0, 0) }
        val box = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(24), dp(20), dp(24), dp(20))
            addView(ProgressBar(this@ServerSendActivity), LinearLayout.LayoutParams(dp(36), dp(36)))
            addView(label, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        return org.plentysoftware.ui.PlentyAlertBuilder(this).setView(box).setCancelable(false).show() to label
    }
}
