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
                startActivity(Intent(this, org.plentysoftware.files.activities.SettingsActivity::class.java))
            })))
            return
        }
        val spinner = ProgressBar(this)
        body.addView(spinner, LinearLayout.LayoutParams(dp(40), dp(40)).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(24) })
        ensureBackgroundThread {
            val result = try {
                Result.success(ParcelClient.waiting(this))
            } catch (e: Exception) {
                Result.failure(e)
            }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                body.removeView(spinner)
                result.onFailure { e ->
                    body.addView(FilesUi.cardOf(this, listOf(FilesUi.row(this, FilesUi.accentTile(this, R.drawable.f_ic_info),
                        getString(if (e is ParcelClient.NeedsUpdate) R.string.ps_needs_update else R.string.ps_cant_reach),
                        if (e is ParcelClient.NeedsUpdate) getString(R.string.ps_needs_update_info) else e.message, null, null))))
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

    private fun downloads() = File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS), "Plenty Files")

    private fun save(w: ParcelClient.Waiting) {
        if (w.size > ParcelClient.MAX_RECEIVE) {
            PlentyDialogs.show(this, w.name, getString(R.string.ps_too_big_now, ParcelClient.MAX_RECEIVE.formatSize()), getString(R.string.ok), {})
            return
        }
        val (wait, _) = busy(getString(R.string.ps_receiving))
        ensureBackgroundThread {
            val out = try {
                ParcelClient.receive(this, w, File(downloads(), getString(R.string.ps_folder_from, w.fromName.replace('/', '_'))))
            } catch (e: Exception) {
                null
            }
            runOnUiThread {
                wait.dismiss()
                if (out == null) return@runOnUiThread toast(R.string.ps_receive_failed)
                android.media.MediaScannerConnection.scanFile(applicationContext, arrayOf(out.absolutePath), null, null)
                PlentyDialogs.show(this, getString(R.string.ps_saved_title), getString(R.string.ps_saved, out.name, out.parentFile?.name ?: ""), getString(R.string.sh_open_folder), {
                    startActivity(Inbound.mark(this, Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_PATH, out.parent)))
                }, getString(R.string.ok))
                load()
            }
        }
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
                Result.success(ParcelClient.people(this))
            } catch (e: Exception) {
                Result.failure(e)
            }
            runOnUiThread {
                wait.dismiss()
                people.onFailure { e ->
                    PlentyDialogs.show(this, getString(R.string.ps_title), if (e is ParcelClient.NeedsUpdate) getString(R.string.ps_needs_update_info) else getString(R.string.ps_cant_reach), getString(R.string.ok), {})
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
                // a private copy to seal from (another app's file may only be readable once)
                val tmp = File(cacheDir, "parcel-in-${System.nanoTime()}")
                try {
                    contentResolver.openInputStream(u)?.use { input -> tmp.outputStream().use { input.copyTo(it) } } ?: throw java.io.FileNotFoundException(name)
                    val total = tmp.length().coerceAtLeast(1)
                    ParcelClient.send(this, tmp, name, to) { done ->
                        runOnUiThread { label.text = getString(R.string.ps_sending_n, i + 1, uris.size, (done * 100 / total).toInt()) }
                    }
                    sent++
                } catch (e: ParcelClient.NeedsUpdate) {
                    problem = getString(R.string.ps_needs_update_info)
                    break
                } catch (e: Exception) {
                    problem = e.message ?: e.javaClass.simpleName
                } finally {
                    tmp.delete()
                }
            }
            runOnUiThread {
                wait.dismiss()
                picked.clear()
                val msg = resources.getQuantityString(R.plurals.ps_sent, sent, sent, to.name) + (problem?.let { "\n\n" + getString(R.string.ps_some_failed, it) } ?: "")
                PlentyDialogs.show(this, getString(R.string.ps_title), msg, getString(R.string.ok), {})
            }
        }
    }

    private fun busy(text: String): Pair<android.app.AlertDialog, TextView> {
        val label = PlentyUi.text(this, text).apply { setPadding(dp(16), 0, 0, 0) }
        val box = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(24), dp(20), dp(24), dp(20))
            addView(ProgressBar(this@ServerSendActivity), LinearLayout.LayoutParams(dp(36), dp(36)))
            addView(label, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        return android.app.AlertDialog.Builder(this).setView(box).setCancelable(false).show() to label
    }
}
