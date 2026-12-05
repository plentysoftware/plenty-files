package org.plentysoftware.files.open

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.os.ParcelFileDescriptor
import android.provider.OpenableColumns
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ProgressBar
import me.zhanghai.android.libarchive.Archive
import me.zhanghai.android.libarchive.ArchiveEntry
import me.zhanghai.android.libarchive.ArchiveException
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.activities.MainActivity
import org.plentysoftware.files.security.Inbound
import org.plentysoftware.files.ui.FilesBars
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.ask
import java.io.File
import java.util.UUID

/**
 * Look inside 7z, RAR (including RAR5), tar, tar.gz/.bz2/.xz, gz, ISO, CAB and other archives, open a file from
 * inside one, or take everything out into a folder next to it. Zip files have their own screen (they can also be
 * made, and locked with a password).
 *
 * Taking things out is careful: nothing is written outside the new folder (paths like "../../" are refused),
 * links inside the archive aren't followed, and it stops before the phone runs out of space.
 */
class ArchiveActivity : FilesBaseActivity() {
    companion object {
        const val EXTRA_PATH = "path"
        private const val MAX_ENTRIES = 100_000
    }

    data class Entry(val path: String, val size: Long, val folder: Boolean, val locked: Boolean)

    private var file: File? = null
    private var uri: Uri? = null
    private var name = ""
    private var password: String? = null
    private val entries = ArrayList<Entry>()
    private var here = ""
    private lateinit var list: LinearLayout
    private lateinit var actions: FilesBars.ActionBar

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(null)
        val path = try {
            intent.getStringExtra(EXTRA_PATH)
        } catch (_: Exception) {
            null
        }
        val data = intent.data
        if (!Inbound.allowedPath(this, intent, path) || !Inbound.allowed(this, intent, data)) {
            toast(R.string.f_private_refused)
            return finish()
        }
        when {
            path != null -> file = File(path)
            data?.scheme == "file" -> file = File(data.path ?: "")
            data != null -> uri = data
            else -> return finish()
        }
        name = file?.name ?: uri?.let { u ->
            try {
                contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
            } catch (_: Exception) {
                null
            }
        } ?: getString(R.string.k_archive)
        top.setTitle(name)
        list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        column.addView(list)
        actions = FilesBars.ActionBar(this)
        addBottomBar(actions)
        actions.set(listOf(
            FilesBars.Action("extract", R.drawable.f_ic_download, getString(R.string.ar_extract_all), primary = true) { extractAll() },
            FilesBars.Action("info", R.drawable.f_ic_info, getString(R.string.c_file_info)) { FileInfo.show(this, file, uri, name, file?.length() ?: 0L) },
        ))
        read()
    }

    private fun open(): ParcelFileDescriptor? = file?.let { ParcelFileDescriptor.open(it, ParcelFileDescriptor.MODE_READ_ONLY) }
        ?: uri?.let { contentResolver.openFileDescriptor(it, "r") }

    /** Opens the archive and hands each entry to [each]; returning false stops. Closes everything afterwards. */
    private fun walk(each: (archive: Long, entry: Long) -> Boolean) {
        val pfd = open() ?: throw java.io.FileNotFoundException(name)
        pfd.use {
            val a = Archive.readNew()
            try {
                Archive.readSupportFilterAll(a)
                Archive.readSupportFormatAll(a)
                password?.let { Archive.readAddPassphrase(a, it.toByteArray()) }
                Archive.readOpenFd(a, pfd.fd, 64 * 1024)
                while (true) {
                    val e = Archive.readNextHeader(a)
                    if (e == 0L) break
                    if (!each(a, e)) break
                }
            } finally {
                try {
                    Archive.free(a)
                } catch (_: Exception) {
                }
            }
        }
    }

    private fun pathOf(e: Long): String = (ArchiveEntry.pathnameUtf8(e) ?: ArchiveEntry.pathname(e)?.let { String(it, Charsets.UTF_8) } ?: "").trimStart('/')

    private fun read() {
        list.removeAllViews()
        list.addView(ProgressBar(this), LinearLayout.LayoutParams(dp(40), dp(40)).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(40) })
        ensureBackgroundThread {
            val found = ArrayList<Entry>()
            var problem: Exception? = null
            try {
                walk { a, e ->
                    val p = pathOf(e)
                    val type = ArchiveEntry.filetype(e)
                    if (p.isNotEmpty() && type != ArchiveEntry.AE_IFLNK) // links are listed nowhere and never followed
                        found.add(Entry(p.trimEnd('/'), if (ArchiveEntry.sizeIsSet(e)) ArchiveEntry.size(e) else 0L, type == ArchiveEntry.AE_IFDIR, ArchiveEntry.isEncrypted(e)))
                    Archive.readDataSkip(a)
                    found.size < MAX_ENTRIES
                }
            } catch (e: Exception) {
                problem = e
            }
            runOnUiThread {
                entries.clear()
                entries.addAll(found)
                val p = problem
                if (p != null && needsPassword(p)) askPassword()
                else if (p != null && found.isEmpty()) showProblem(p)
                else draw()
            }
        }
    }

    private fun needsPassword(e: Exception) = e is ArchiveException && (e.message ?: "").let { m ->
        m.contains("passphrase", true) || m.contains("encrypt", true) || m.contains("password", true)
    }

    private fun askPassword(wrong: Boolean = false) {
        PlentyDialogs.ask(this, getString(R.string.ar_locked), getString(R.string.c_password), password = true,
            note = getString(if (wrong) R.string.pdf_wrong_password else R.string.ar_locked_body)) { pw ->
            password = pw
            read()
        }?.setOnCancelListener { if (entries.isEmpty()) finish() }
    }

    private fun showProblem(e: Exception) {
        list.removeAllViews()
        list.addView(PlentyUi.text(this, getString(R.string.ar_cant_read), 1.1f, bold = true).apply { gravity = Gravity.CENTER; setPadding(dp(16), dp(48), dp(16), dp(8)) })
        list.addView(PlentyUi.text(this, e.message ?: "", 0.85f, FilesUi.muted(this)).apply { gravity = Gravity.CENTER })
    }

    /** What's in the folder you're in: folders first, then files, each tappable. */
    private fun draw() {
        list.removeAllViews()
        // every folder that has something in it, even if the archive doesn't list the folder itself
        val folders = HashSet<String>()
        entries.forEach { e ->
            var p = if (e.folder) e.path else e.path.substringBeforeLast('/', "")
            while (p.isNotEmpty()) {
                folders.add(p)
                p = p.substringBeforeLast('/', "")
            }
        }
        val prefix = if (here.isEmpty()) "" else "$here/"
        val subFolders = folders.filter { it.startsWith(prefix) && !it.removePrefix(prefix).contains('/') && it != here }.sortedBy { it.lowercase() }
        val files = entries.filter { !it.folder && it.path.startsWith(prefix) && !it.path.removePrefix(prefix).contains('/') }.sortedBy { it.path.lowercase() }
        val total = entries.filter { !it.folder }
        top.setSubtitle(if (here.isEmpty()) getString(R.string.ar_summary, total.size, total.sumOf { it.size }.formatSize()) else here)
        val rows = ArrayList<View>()
        if (here.isNotEmpty()) rows.add(FilesUi.row(this, FilesUi.tile(this, R.drawable.f_ic_folder, FilesUi.ink(this, "ochre")), getString(R.string.ar_up), null, null) {
            here = here.substringBeforeLast('/', "")
            draw()
        })
        subFolders.forEach { f ->
            val n = entries.count { !it.folder && it.path.startsWith("$f/") }
            rows.add(FilesUi.row(this, FilesUi.tile(this, R.drawable.f_ic_folder, FilesUi.ink(this, "ochre")), f.substringAfterLast('/'),
                resources.getQuantityString(R.plurals.fi_n_items, n, n), FilesUi.chevron(this)) {
                here = f
                draw()
            })
        }
        files.take(2000).forEach { e ->
            val sub = e.size.formatSize() + if (e.locked) " · " + getString(R.string.ar_locked_short) else ""
            rows.add(FilesUi.row(this, FilesUi.tile(this, iconFor(e.path), FilesUi.ink(this, "blue")), e.path.substringAfterLast('/'), sub, null) { openEntry(e) })
        }
        if (rows.isEmpty()) list.addView(PlentyUi.text(this, getString(R.string.c_empty_folder), 1f, FilesUi.muted(this)).apply { gravity = Gravity.CENTER; setPadding(0, dp(40), 0, 0) })
        else list.addView(FilesUi.cardOf(this, rows))
        if (files.size > 2000) list.addView(PlentyUi.text(this, getString(R.string.ar_more_files, files.size - 2000), 0.85f, FilesUi.muted(this)).apply { setPadding(dp(8), dp(10), dp(8), 0) })
    }

    private fun iconFor(path: String) = when (Kinds.viewer(path.substringAfterLast('.', ""), null)) {
        Kinds.Viewer.IMAGE -> R.drawable.f_ic_image
        Kinds.Viewer.AUDIO -> R.drawable.f_ic_audio
        Kinds.Viewer.VIDEO -> R.drawable.f_ic_video
        Kinds.Viewer.PDF -> R.drawable.f_ic_pdf
        Kinds.Viewer.ZIP, Kinds.Viewer.ARCHIVE -> R.drawable.f_ic_archive
        Kinds.Viewer.APK -> R.drawable.f_ic_apps
        else -> R.drawable.f_ic_document
    }

    override fun onBackPressedCompat(): Boolean {
        if (here.isEmpty()) return false
        here = here.substringBeforeLast('/', "")
        draw()
        return true
    }

    // ------------------------------------------------------------------ taking things out

    /** Where [entryPath] goes inside [dest], or null if it would land outside it. */
    fun safeTarget(dest: File, entryPath: String): File? {
        val clean = entryPath.replace('\\', '/').split('/').filter { it.isNotEmpty() && it != "." }
        if (clean.isEmpty() || clean.any { it == ".." }) return null
        val f = File(dest, clean.joinToString("/"))
        return try {
            if (f.canonicalPath.startsWith(dest.canonicalPath + File.separator)) f else null
        } catch (_: Exception) {
            null
        }
    }

    /** Copies one entry out to [target]; false if it couldn't. */
    private fun extractOne(wanted: String, target: File): Boolean {
        var ok = false
        walk { a, e ->
            if (pathOf(e).trimEnd('/') == wanted) {
                target.parentFile?.mkdirs()
                ParcelFileDescriptor.open(target, ParcelFileDescriptor.MODE_WRITE_ONLY or ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE).use {
                    Archive.readDataIntoFd(a, it.fd)
                }
                ok = true
                false
            } else {
                Archive.readDataSkip(a)
                true
            }
        }
        return ok
    }

    /** Opens a file from inside the archive (a private copy, deleted when you're done with this archive). */
    private fun openEntry(e: Entry) {
        val tmp = File(cacheDir, "archive-open/" + UUID.randomUUID())
        val target = safeTarget(tmp, e.path.substringAfterLast('/')) ?: return
        if (e.size > tmp.parentFile!!.usableSpace - 100L * 1024 * 1024) return toast(R.string.ar_no_space)
        val wait = busy()
        ensureBackgroundThread {
            val ok = try {
                extractOne(e.path, target)
            } catch (ex: Exception) {
                if (needsPassword(ex)) runOnUiThread { askPassword(password != null) }
                false
            }
            runOnUiThread {
                wait.dismiss()
                if (!ok) return@runOnUiThread
                val mime = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(target.extension.lowercase())
                if (Opener.open(this, target, mime) == null) {
                    val u = androidx.core.content.FileProvider.getUriForFile(this, "$packageName.provider", target)
                    try {
                        startActivity(Intent.createChooser(Intent(Intent.ACTION_VIEW).setDataAndType(u, mime ?: "*/*").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), target.name))
                    } catch (_: Exception) {
                        toast(R.string.dv_no_app)
                    }
                }
            }
        }
    }

    private fun destination(): File {
        val base = name.replace(Regex("\\.(tar\\.(gz|bz2|xz|zst)|t[gbx]z2?|[^.]+)$", RegexOption.IGNORE_CASE), "").ifEmpty { "Archive" }
        val parent = file?.parentFile?.takeIf { it.canWrite() }
            ?: File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS), "Plenty Files").apply { mkdirs() }
        var f = File(parent, base)
        var n = 2
        while (f.exists()) f = File(parent, "$base ($n)").also { n++ }
        return f
    }

    private fun extractAll() {
        val dest = destination()
        val need = entries.sumOf { it.size }
        if (need > (dest.parentFile?.usableSpace ?: 0L) - 100L * 1024 * 1024) {
            return PlentyDialogs.show(this, getString(R.string.ar_extract_all), getString(R.string.ar_no_space_body, need.formatSize()), getString(R.string.ok), {})
        }
        val wait = busy()
        ensureBackgroundThread {
            var made = 0
            var refused = 0
            var problem: Exception? = null
            try {
                dest.mkdirs()
                walk { a, e ->
                    val p = pathOf(e)
                    val type = ArchiveEntry.filetype(e)
                    val target = safeTarget(dest, p)
                    when {
                        target == null -> {
                            refused++
                            Archive.readDataSkip(a)
                        }
                        type == ArchiveEntry.AE_IFDIR -> {
                            target.mkdirs()
                            Archive.readDataSkip(a)
                        }
                        type == ArchiveEntry.AE_IFREG || type == 0 -> {
                            // stop before the phone fills up, whatever the archive claimed about its sizes
                            if (dest.usableSpace < 64L * 1024 * 1024) throw java.io.IOException(getString(R.string.ar_no_space))
                            target.parentFile?.mkdirs()
                            ParcelFileDescriptor.open(target, ParcelFileDescriptor.MODE_WRITE_ONLY or ParcelFileDescriptor.MODE_CREATE or ParcelFileDescriptor.MODE_TRUNCATE).use {
                                Archive.readDataIntoFd(a, it.fd)
                            }
                            if (ArchiveEntry.mtimeIsSet(e)) target.setLastModified(ArchiveEntry.mtime(e) * 1000)
                            made++
                        }
                        else -> {
                            refused++ // links and devices
                            Archive.readDataSkip(a)
                        }
                    }
                    made + refused < MAX_ENTRIES
                }
            } catch (e: Exception) {
                problem = e
            }
            android.media.MediaScannerConnection.scanFile(applicationContext, arrayOf(dest.absolutePath), null, null)
            runOnUiThread {
                wait.dismiss()
                val p = problem
                if (p != null && needsPassword(p)) {
                    dest.deleteRecursively()
                    return@runOnUiThread askPassword(password != null)
                }
                val body = buildString {
                    append(resources.getQuantityString(R.plurals.ar_made, made, made, dest.name))
                    if (refused > 0) append("\n\n").append(getString(R.string.ar_refused, refused))
                    if (p != null) append("\n\n").append(getString(R.string.ar_stopped, p.message ?: ""))
                }
                PlentyDialogs.show(this, getString(R.string.ar_extract_all), body, getString(R.string.sh_open_folder), {
                    startActivity(Inbound.mark(this, Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_PATH, dest.absolutePath)))
                }, getString(R.string.ok))
            }
        }
    }

    private fun busy(): android.app.AlertDialog {
        val box = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(24), dp(20), dp(24), dp(20))
            addView(ProgressBar(this@ArchiveActivity), LinearLayout.LayoutParams(dp(36), dp(36)))
            addView(PlentyUi.text(this@ArchiveActivity, getString(R.string.pdf_working)).apply { setPadding(dp(16), 0, 0, 0) },
                LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        return android.app.AlertDialog.Builder(this).setView(box).setCancelable(false).show()
    }

    override fun onDestroy() {
        super.onDestroy()
        if (isFinishing) File(cacheDir, "archive-open").deleteRecursively()
    }
}
