package org.plentysoftware.files.clouds

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.Environment
import android.provider.OpenableColumns
import android.text.format.DateUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.PopupMenu
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.FileProvider
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.ask
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.getMimeType
import org.fossify.commons.extensions.toast
import java.io.File
import java.util.concurrent.Executors

/**
 * Browsing a cloud, a network share or a folder from another app. Folders open in place (back goes up), files are
 * fetched and opened with the right app, and the menu on each saves it to this phone, shares, renames or deletes.
 * Upload and New folder are at the bottom. One connection is kept open while the screen is, used one step at a time.
 */
class RemoteActivity : FilesBaseActivity() {
    companion object {
        private const val ACCOUNT = "account"
        fun open(activity: Activity, id: String) =
            activity.startActivity(Intent(activity, RemoteActivity::class.java).putExtra(ACCOUNT, id))
    }

    private lateinit var account: CloudAccount
    private var source: Source? = null
    private val worker = Executors.newSingleThreadExecutor()
    private val trail = ArrayList<Pair<String, String>>() // folder id to name
    private var items: List<RemoteItem> = emptyList()
    private var filter = ""
    private lateinit var list: RecyclerView
    private lateinit var status: android.widget.TextView
    private val adapter = Rows()

    private val pickUploads = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris -> if (uris.isNotEmpty()) upload(uris) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        account = Clouds.get(this, intent.getStringExtra(ACCOUNT) ?: "") ?: run { finish(); return }
        setupPage(account.name, scrolling = false)
        column.setPadding(0, 0, 0, 0)
        top.enableSearch(getString(R.string.f_search_hint)) {
            filter = it.trim().lowercase()
            adapter.notifyDataSetChanged()
        }
        status = PlentyUi.text(this, getString(R.string.c_loading), 0.95f, FilesUi.muted(this)).apply {
            gravity = Gravity.CENTER
            setPadding(dp(24), dp(48), dp(24), dp(24))
        }
        list = RecyclerView(this).apply {
            layoutManager = LinearLayoutManager(this@RemoteActivity)
            adapter = this@RemoteActivity.adapter
            clipToPadding = false
            setPadding(dp(12), dp(8), dp(12), dp(120))
        }
        val holder = FrameLayout(this)
        holder.addView(list)
        holder.addView(status, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        column.addView(holder, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        column.addView(bottomActions())
        connect()
    }

    override fun onDestroy() {
        super.onDestroy()
        val s = source
        worker.execute { s?.close() }
        worker.shutdown()
    }

    private fun bottomActions(): View {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            setPadding(dp(16), dp(10), dp(16), dp(14))
        }
        row.addView(FilesUi.button(this, getString(R.string.c_upload), R.drawable.f_ic_receive, true) {
            try {
                pickUploads.launch(arrayOf("*/*"))
            } catch (_: Exception) {
            }
        }.apply { (this as LinearLayout).getChildAt(0)?.rotation = 180f }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1.3f))
        row.addView(FilesUi.button(this, getString(R.string.c_new_folder), R.drawable.f_ic_plus, false) { newFolder() },
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(10) })
        return row
    }

    private val current get() = trail.lastOrNull()?.first ?: ""

    private fun connect() {
        showStatus(getString(R.string.c_loading))
        worker.execute {
            try {
                val s = Clouds.source(this, account)
                source = s
                runOnUiThread {
                    trail.clear()
                    trail.add(s.root to account.name)
                    load()
                }
            } catch (k: SftpSource.NewKey) {
                runOnUiThread {
                    PlentyDialogs.show(this, account.name, getString(if (k.changed) R.string.c_fingerprint_changed else R.string.c_fingerprint_new, k.fingerprint),
                        getString(R.string.c_trust), {
                            SftpSource.trust(this, account.id, k.fingerprint)
                            connect()
                        }, getString(R.string.cancel), { finish() })
                }
            } catch (e: Exception) {
                runOnUiThread { problem(e, retry = ::connect) }
            }
        }
    }

    private fun load() {
        val s = source ?: return
        val folder = current
        top.setTitle(trail.lastOrNull()?.second ?: account.name)
        top.setSubtitle(if (trail.size > 1) account.name else null)
        showStatus(getString(R.string.c_loading))
        worker.execute {
            try {
                val got = s.list(folder).sortedWith(compareBy<RemoteItem>({ !it.isFolder }, { it.name.lowercase() }))
                runOnUiThread {
                    if (folder != current) return@runOnUiThread
                    items = got
                    adapter.notifyDataSetChanged()
                    if (got.isEmpty()) showStatus(getString(R.string.c_empty_folder)) else status.visibility = View.GONE
                }
            } catch (e: Exception) {
                runOnUiThread { problem(e, retry = ::load) }
            }
        }
    }

    private fun showStatus(text: String) {
        status.text = text
        status.visibility = View.VISIBLE
        if (text == getString(R.string.c_loading)) {
            items = emptyList()
            adapter.notifyDataSetChanged()
        }
    }

    private fun problem(e: Exception, retry: () -> Unit) {
        val m = (e as? SourceProblem)?.message ?: e.message ?: e.javaClass.simpleName
        showStatus(getString(R.string.c_cant_connect, m))
        val needsPassword = Secrets.get(this, account.id) == null && account.type != CloudType.SAF
        val yes = getString(if (needsPassword) R.string.c_password else R.string.f_try_again)
        PlentyDialogs.show(this, account.name, if (needsPassword) getString(R.string.c_needs_password, account.name) else getString(R.string.c_cant_connect, m),
            yes, {
                if (needsPassword) {
                    AccountFormActivity.edit(this, account.id)
                    finish()
                } else retry()
            }, getString(R.string.cancel))
    }

    override fun onBackPressedCompat(): Boolean {
        if (top.isSearching) {
            top.clearSearch()
            return true
        }
        if (trail.size > 1) {
            trail.removeAt(trail.size - 1)
            load()
            return true
        }
        return false
    }

    private fun shown() = if (filter.isEmpty()) items else items.filter { it.name.lowercase().contains(filter) }

    // ------------------------------------------------------------------ files

    private fun cacheFile(item: RemoteItem): File {
        val dir = File(cacheDir, "remote/${account.id}").apply { mkdirs() }
        return File(dir, item.name.replace('/', '_'))
    }

    /** Fetches a file to Plenty Files' private cache (it's cleared by Android when space is short). */
    private fun fetch(item: RemoteItem, then: (File) -> Unit) {
        val s = source ?: return
        toast(R.string.c_loading)
        worker.execute {
            try {
                val f = cacheFile(item)
                val tmp = File(f.parentFile, f.name + ".part")
                tmp.outputStream().use { s.read(item, it) }
                tmp.renameTo(f)
                runOnUiThread { then(f) }
            } catch (e: Exception) {
                runOnUiThread { toast(getString(R.string.c_open_failed, (e as? SourceProblem)?.message ?: e.message ?: "")) }
            }
        }
    }

    private fun uriFor(f: File): Uri = FileProvider.getUriForFile(this, "$packageName.provider", f)

    private fun openFile(item: RemoteItem) = fetch(item) { f ->
        val mime = item.mime ?: f.absolutePath.getMimeType()
        try {
            val i = Intent(Intent.ACTION_VIEW).setDataAndType(uriFor(f), mime).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            // Plenty Files' own viewers first (PDFs, text), then any app
            org.plentysoftware.files.open.Opener.open(this, f, mime) ?: startActivity(Intent.createChooser(i, item.name))
        } catch (e: Exception) {
            toast(getString(R.string.c_open_failed, e.message ?: ""))
        }
    }

    private fun saveToPhone(item: RemoteItem) = fetch(item) { f ->
        val dir = File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "Plenty Files").apply { mkdirs() }
        var to = File(dir, item.name)
        var n = 1
        while (to.exists()) to = File(dir, "${item.name.substringBeforeLast('.')} ($n)" + item.name.substringAfterLast('.', "").let { if (it.isEmpty() || it == item.name) "" else ".$it" }).also { n++ }
        try {
            f.copyTo(to)
            android.media.MediaScannerConnection.scanFile(this, arrayOf(to.absolutePath), null, null)
            toast(getString(R.string.c_saved_to, "Download/Plenty Files"))
        } catch (e: Exception) {
            toast(e.message ?: "")
        }
    }

    private fun share(item: RemoteItem) = fetch(item) { f ->
        val i = Intent(Intent.ACTION_SEND).setType(item.mime ?: f.absolutePath.getMimeType()).putExtra(Intent.EXTRA_STREAM, uriFor(f)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
        startActivity(Intent.createChooser(i, item.name))
    }

    private fun rename(item: RemoteItem) {
        PlentyDialogs.ask(this, getString(R.string.c_rename), getString(R.string.c_name), item.name) { name ->
            val s = source ?: return@ask
            worker.execute {
                try {
                    s.rename(item, name)
                    runOnUiThread { load() }
                } catch (e: Exception) {
                    runOnUiThread { toast((e as? SourceProblem)?.message ?: e.message ?: "") }
                }
            }
        }
    }

    private fun delete(item: RemoteItem) {
        PlentyDialogs.show(this, getString(R.string.f_delete_for_good), getString(R.string.c_delete_sure, item.name, account.name),
            getString(R.string.f_delete_for_good), {
                val s = source ?: return@show
                worker.execute {
                    try {
                        s.delete(item)
                        runOnUiThread { load() }
                    } catch (e: Exception) {
                        runOnUiThread { toast((e as? SourceProblem)?.message ?: e.message ?: "") }
                    }
                }
            }, getString(R.string.cancel))
    }

    private fun newFolder() {
        PlentyDialogs.ask(this, getString(R.string.c_new_folder), getString(R.string.c_name)) { name ->
            val s = source ?: return@ask
            val at = current
            worker.execute {
                try {
                    s.makeFolder(at, name)
                    runOnUiThread { load() }
                } catch (e: Exception) {
                    runOnUiThread { toast((e as? SourceProblem)?.message ?: e.message ?: "") }
                }
            }
        }
    }

    private fun upload(uris: List<Uri>) {
        val s = source ?: return
        val at = current
        toast(R.string.c_loading)
        worker.execute {
            var done = 0
            var last: String? = null
            for (u in uris) {
                try {
                    var name = "file"
                    var size = -1L
                    contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use { c ->
                        if (c.moveToFirst()) {
                            name = c.getString(0) ?: name
                            if (!c.isNull(1)) size = c.getLong(1)
                        }
                    }
                    contentResolver.openInputStream(u)?.use { s.write(at, name, size, it) }
                    done++
                } catch (e: Exception) {
                    last = (e as? SourceProblem)?.message ?: e.message
                }
            }
            runOnUiThread {
                toast(last ?: getString(R.string.c_uploaded, done))
                load()
            }
        }
    }

    private fun menu(anchor: View, item: RemoteItem) {
        // the shared ⋮ menu (deleting from a cloud is for good: in red, last)
        org.plentysoftware.ui.PlentyMenu.show(anchor, listOfNotNull(
            if (!item.isFolder) org.plentysoftware.ui.PlentyListItem(getString(R.string.c_download)) { saveToPhone(item) } else null,
            if (!item.isFolder) org.plentysoftware.ui.PlentyListItem(getString(R.string.f_tab_share)) { share(item) } else null,
            org.plentysoftware.ui.PlentyListItem(getString(R.string.c_rename)) { rename(item) },
            org.plentysoftware.ui.PlentyListItem(getString(R.string.f_delete_for_good), danger = true) { delete(item) },
        ))
    }

    private inner class Rows : RecyclerView.Adapter<RecyclerView.ViewHolder>() {
        override fun getItemCount() = shown().size
        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = object : RecyclerView.ViewHolder(FrameLayout(parent.context).apply {
            layoutParams = RecyclerView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        }) {}

        override fun onBindViewHolder(holder: RecyclerView.ViewHolder, position: Int) {
            val item = shown()[position]
            val c = this@RemoteActivity
            val (icon, colour) = if (item.isFolder) R.drawable.f_ic_folder to "ochre" else iconFor(item.name, item.mime)
            val sub = if (item.isFolder) null else listOfNotNull(
                item.size.takeIf { it > 0 }?.formatSize(),
                item.modified.takeIf { it > 0 }?.let { DateUtils.getRelativeTimeSpanString(it, System.currentTimeMillis(), DateUtils.MINUTE_IN_MILLIS).toString() },
            ).joinToString(" · ")
            val more = android.widget.ImageButton(c).apply {
                setImageResource(R.drawable.f_ic_more)
                imageTintList = android.content.res.ColorStateList.valueOf(FilesUi.muted(c))
                background = null
                contentDescription = getString(R.string.f_folder_options) + ", " + item.name
                setOnClickListener { v -> menu(v, item) }
            }
            val row = FilesUi.row(c, FilesUi.tile(c, icon, FilesUi.ink(c, colour), 44, 22), item.name, sub, more) {
                if (item.isFolder) {
                    trail.add(item.id to item.name)
                    top.clearSearch()
                    load()
                } else openFile(item)
            }
            row.setOnLongClickListener {
                menu(it, item)
                true
            }
            (holder.itemView as FrameLayout).apply {
                removeAllViews()
                addView(row)
            }
        }
    }

    private fun iconFor(name: String, mime: String?): Pair<Int, String> {
        val m = mime ?: name.getMimeType()
        return when {
            m.startsWith("image/") -> R.drawable.f_ic_image to "blue"
            m.startsWith("video/") -> R.drawable.f_ic_video to "red"
            m.startsWith("audio/") -> R.drawable.f_ic_audio to "blue"
            m == "application/pdf" -> R.drawable.f_ic_pdf to "purple"
            name.endsWith(".zip", true) || name.endsWith(".7z", true) -> R.drawable.f_ic_archive to "teal"
            else -> R.drawable.f_ic_document to "purple"
        }
    }
}
