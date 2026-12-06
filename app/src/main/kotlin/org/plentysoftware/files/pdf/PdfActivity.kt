package org.plentysoftware.files.pdf

import org.plentysoftware.files.security.Inbound
import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.net.Uri
import android.os.Bundle
import android.os.CancellationSignal
import android.os.ParcelFileDescriptor
import android.print.PageRange
import android.print.PrintAttributes
import android.print.PrintDocumentAdapter
import android.print.PrintDocumentInfo
import android.print.PrintManager
import android.provider.OpenableColumns
import android.util.LruCache
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.FileProvider
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import com.alexvasilkov.gestures.views.GestureImageView
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.activities.MainActivity
import org.plentysoftware.files.storage.FileBin
import org.plentysoftware.files.ui.FilesBars
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.files.ui.TextSheet
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.getRealPathFromURI
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.io.File
import java.io.FileOutputStream
import java.util.UUID
import java.util.concurrent.Executors

/**
 * The PDF viewer and editor. The PDF is copied to a private working file and every change (marks, signatures,
 * forms, page changes) makes a new working copy, so Undo always works and nothing touches the original until you
 * press Save. Saving over the original moves the old version to the bin first.
 */
class PdfActivity : FilesBaseActivity() {
    companion object {
        const val EXTRA_PATH = "path"
        private const val HISTORY = 12
    }

    private lateinit var dir: File
    private lateinit var work: File
    private val history = ArrayList<File>()
    private var original: File? = null
    private var originalUri: Uri? = null
    private var displayName = "Document.pdf"
    private var lockPassword: String? = null
    private var dirty = false

    private lateinit var list: RecyclerView
    private lateinit var counter: TextView
    private lateinit var actions: FilesBars.ActionBar
    private var renderer: PdfRenderer? = null
    private var rendererFd: ParcelFileDescriptor? = null
    private var pages = 0
    private val renderLock = Any()
    private val renderPool = Executors.newSingleThreadExecutor()
    private val cache = object : LruCache<Int, Bitmap>(24 * 1024 * 1024) {
        override fun sizeOf(key: Int, value: Bitmap) = value.byteCount
    }

    private var pickedPage = 0

    private val markPage = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        if (r.resultCode == Activity.RESULT_OK) r.data?.getStringExtra(PdfMarkActivity.EXTRA_OUT)?.let { accept(File(it)) }
    }

    private val arrangePages = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { r ->
        if (r.resultCode == Activity.RESULT_OK) r.data?.getStringExtra(PdfPagesActivity.EXTRA_OUT)?.let { accept(File(it)) }
    }

    private val pickToMerge = registerForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        if (uris.isNotEmpty()) merge(uris)
    }

    private val saveCopy = registerForActivityResult(ActivityResultContracts.CreateDocument("application/pdf")) { uri ->
        if (uri != null) ensureBackgroundThread {
            val ok = try {
                val out = sealed()
                contentResolver.openOutputStream(uri, "wt")?.use { o -> out.inputStream().use { it.copyTo(o) } } != null
            } catch (_: Exception) {
                false
            }
            runOnUiThread {
                if (ok) {
                    dirty = false
                    drawTop()
                    toast(R.string.pdf_saved)
                } else toast(R.string.pdf_save_failed)
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(null, scrolling = false)
        column.setPadding(0, 0, 0, 0)
        dir = File(cacheDir, "pdf/" + UUID.randomUUID()).apply { mkdirs() }
        work = File(dir, "work-0.pdf")
        buildBody()
        val path = try {
            intent.getStringExtra(EXTRA_PATH)
        } catch (_: Exception) {
            null
        }
        val uri = intent.data
        // another app can't have Plenty Files open or change its own private files (the safe folder, its settings)
        if (!Inbound.allowedPath(this, intent, path) || !Inbound.allowed(this, intent, uri)) {
            toast(R.string.f_private_refused)
            return finish()
        }
        if (path != null) original = File(path)
        else if (uri != null) {
            if (uri.scheme == "file") original = File(uri.path ?: "")
            else {
                originalUri = uri
                try {
                    getRealPathFromURI(uri)?.takeIf { Inbound.allowedPath(this, intent, it) }?.let { File(it) }?.takeIf { it.canRead() }?.let { original = it }
                } catch (_: Exception) {
                }
            }
        }
        if (original == null && originalUri == null) return finish()
        displayName = (original?.name ?: queryName(originalUri!!) ?: displayName).replace('/', '_').trim().ifEmpty { "Document.pdf" }
        top.setTitle(displayName)
        ensureBackgroundThread {
            val ok = try {
                original?.inputStream()?.use { i -> FileOutputStream(work).use { i.copyTo(it) } }
                    ?: contentResolver.openInputStream(originalUri!!)?.use { i -> FileOutputStream(work).use { i.copyTo(it) } }
                work.length() > 0
            } catch (_: Exception) {
                false
            }
            runOnUiThread {
                if (!ok) {
                    toast(R.string.pdf_cant_open)
                    finish()
                } else checkLock()
            }
        }
    }

    private fun queryName(u: Uri): String? = try {
        contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
    } catch (_: Exception) {
        null
    }

    private fun checkLock() {
        ensureBackgroundThread {
            val locked = PdfDoc.needsPassword(this, work)
            runOnUiThread { if (locked) askPassword() else reopen() }
        }
    }

    private fun askPassword(wrong: Boolean = false) {
        val d = PlentyDialogs.ask(this, getString(R.string.pdf_locked_title), getString(R.string.pdf_password),
            password = true, note = getString(if (wrong) R.string.pdf_wrong_password else R.string.pdf_locked_body)) { pw ->
            ensureBackgroundThread {
                val open = File(dir, "open.pdf")
                val ok = try {
                    PdfDoc.unlock(this, work, pw, open)
                } catch (_: Exception) {
                    false
                }
                runOnUiThread {
                    if (ok) {
                        open.renameTo(work)
                        lockPassword = pw
                        reopen()
                    } else askPassword(true)
                }
            }
        }
        d?.setOnCancelListener { finish() }
    }

    // ------------------------------------------------------------------ layout

    private fun buildBody() {
        val frame = FrameLayout(this)
        list = RecyclerView(this).apply {
            layoutManager = LinearLayoutManager(this@PdfActivity)
            setBackgroundColor(PlentyTheme.mix(getProperBackgroundColor(), Color.GRAY, 0.12f))
            clipToPadding = false
            setPadding(dp(10), dp(10), dp(10), dp(16))
            adapter = Pages()
            addOnScrollListener(object : RecyclerView.OnScrollListener() {
                override fun onScrolled(rv: RecyclerView, dx: Int, dy: Int) = showCounter()
            })
        }
        frame.addView(list, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        counter = PlentyUi.text(this, "", 0.82f, Color.WHITE, bold = true).apply {
            background = PlentyUi.rounded(this@PdfActivity, 0xAA000000.toInt(), 14)
            setPadding(dp(12), dp(5), dp(12), dp(5))
        }
        frame.addView(counter, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.TOP or Gravity.END).apply {
            setMargins(0, dp(12), dp(16), 0)
        })
        column.addView(frame, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        actions = FilesBars.ActionBar(this)
        addBottomBar(actions)
        drawBottom()
    }

    /** The bottom bar: Share, Tools, More, and a filled Save as soon as something has changed. */
    private fun drawBottom() {
        val list = ArrayList<FilesBars.Action>()
        list.add(FilesBars.Action("share", R.drawable.f_ic_share, getString(R.string.f_tab_share)) { share() })
        list.add(FilesBars.Action("tools", R.drawable.f_ic_tools, getString(R.string.pdf_tools_tab)) { toolsSheet() })
        list.add(FilesBars.Action("more", R.drawable.f_ic_more, getString(R.string.pdf_more)) { moreTools() })
        if (dirty) list.add(FilesBars.Action("save", R.drawable.f_ic_save, getString(R.string.pdf_save), primary = true) { save() })
        actions.set(list)
    }

    /** Tools: everything that marks up or changes the document, as big tiles. */
    private fun toolsSheet() {
        FilesBars.ToolSheet.show(this, getString(R.string.pdf_tools_tab), listOf(
            FilesBars.Group(getString(R.string.pdf_group_mark), listOf(
                FilesBars.Tool(R.drawable.f_ic_draw, getString(R.string.pdf_draw)) { markOn(PdfMarkActivity.DRAW) },
                FilesBars.Tool(R.drawable.f_ic_highlight, getString(R.string.pdf_highlight)) { markOn(PdfMarkActivity.HIGHLIGHT) },
                FilesBars.Tool(R.drawable.f_ic_text, getString(R.string.pdf_text)) { markOn(PdfMarkActivity.TEXT) },
                FilesBars.Tool(R.drawable.f_ic_sign, getString(R.string.pdf_sign)) { markOn(PdfMarkActivity.SIGN) },
                FilesBars.Tool(R.drawable.f_ic_form, getString(R.string.pdf_form)) { fillForm() },
            )),
            FilesBars.Group(getString(R.string.pdf_group_text), listOf(
                FilesBars.Tool(R.drawable.f_ic_text_select, getString(R.string.pdf_select_text)) { selectText() },
                FilesBars.Tool(R.drawable.f_ic_search, getString(R.string.pdf_find)) { find() },
            )),
            FilesBars.Group(getString(R.string.pdf_group_pages), listOf(
                FilesBars.Tool(R.drawable.f_ic_reorder, getString(R.string.pdf_pages)) { arrange() },
                FilesBars.Tool(R.drawable.f_ic_rotate, getString(R.string.pdf_rotate_page)) { quickArrange { all -> all.map { PdfDoc.Pick(it, if (it == visiblePage()) 90 else 0) } } },
                FilesBars.Tool(R.drawable.f_ic_merge, getString(R.string.pdf_merge)) { pickToMerge.launch(arrayOf("application/pdf")) },
                FilesBars.Tool(R.drawable.f_ic_split, getString(R.string.pdf_split)) { split() },
            )),
        ))
    }

    /** The page you're looking at (a page that's mostly scrolled past isn't). */
    private fun visiblePage(): Int {
        val lm = list.layoutManager as LinearLayoutManager
        val page = lm.findFirstVisibleItemPosition().coerceAtLeast(0)
        val v = lm.findViewByPosition(page)
        return if (v != null && v.bottom < list.height / 3 && page + 1 < pages) page + 1 else page
    }

    /** The text on the page you're looking at, to select and copy. A scanned page with no text is read first. */
    private fun selectText() {
        val page = visiblePage()
        TextSheet.show(this, getString(R.string.pdf_text_on_page, page + 1)) { done ->
            val text = try {
                PdfDoc.pageText(this, work, page)
            } catch (_: Exception) {
                ""
            }
            if (text.isNotBlank()) return@show done(text, false)
            val bmp = render(page, 2000)
            done(if (bmp == null) "" else org.plentysoftware.files.scan.ScanText.read(this, bmp).text, true)
        }
    }

    /** Find words in the document; tapping a result jumps to its page. */
    private fun find() {
        PlentyDialogs.ask(this, getString(R.string.pdf_find), getString(R.string.pdf_find_hint)) { query ->
            val q = query.trim()
            if (q.isEmpty()) return@ask
            val wait = progressDialog()
            ensureBackgroundThread {
                val hits = try {
                    PdfDoc.find(this, work, q)
                } catch (_: Exception) {
                    emptyList()
                }
                runOnUiThread {
                    wait.dismiss()
                    if (hits.isEmpty()) {
                        PlentyDialogs.show(this, getString(R.string.pdf_find), getString(R.string.pdf_find_none, q), getString(R.string.ok), {})
                        return@runOnUiThread
                    }
                    PlentyDialogs.choose(this, resources.getQuantityString(R.plurals.pdf_find_n, hits.size, hits.size, q), null, hits.take(60).map { h ->
                        PlentyChoice(getString(R.string.pdf_page_n, h.page + 1), h.snippet) { (list.layoutManager as LinearLayoutManager).scrollToPositionWithOffset(h.page, 0) }
                    })
                }
            }
        }
    }

    private fun drawTop() {
        top.clearActions()
        if (history.isNotEmpty()) top.addAction(R.drawable.f_ic_undo, getString(R.string.pdf_undo)) { undo() }
        top.setSubtitle(if (dirty) getString(R.string.pdf_unsaved) else null)
        if (::actions.isInitialized) drawBottom()
    }

    private fun showCounter() {
        val lm = list.layoutManager as LinearLayoutManager
        val first = lm.findFirstVisibleItemPosition()
        counter.text = if (pages == 0 || first < 0) "" else "${first + 1} / $pages"
        counter.visibility = if (pages > 1) View.VISIBLE else View.GONE
    }

    // ------------------------------------------------------------------ rendering

    private fun reopen() {
        synchronized(renderLock) {
            try {
                renderer?.close()
                rendererFd?.close()
            } catch (_: Exception) {
            }
            renderer = null
            try {
                rendererFd = ParcelFileDescriptor.open(work, ParcelFileDescriptor.MODE_READ_ONLY)
                renderer = PdfRenderer(rendererFd!!)
            } catch (_: Exception) {
                rendererFd = null
            }
            pages = renderer?.pageCount ?: 0
        }
        if (renderer == null) {
            toast(R.string.pdf_cant_open)
            return finish()
        }
        cache.evictAll()
        list.adapter?.notifyDataSetChanged()
        list.post { showCounter() }
        drawTop()
    }

    private fun render(index: Int, width: Int): Bitmap? = synchronized(renderLock) {
        val r = renderer ?: return null
        if (index >= r.pageCount) return null
        try {
            PdfDoc.pageBitmap(r, index, width)
        } catch (_: Exception) {
            null
        }
    }

    /** Page ratio (height / width) without drawing it, so the list doesn't jump about while pages load. */
    private fun ratio(index: Int): Float = synchronized(renderLock) {
        val r = renderer ?: return 1.414f
        try {
            r.openPage(index).use { it.height.toFloat() / it.width.coerceAtLeast(1) }
        } catch (_: Exception) {
            1.414f
        }
    }

    private inner class Holder(val image: ImageView) : RecyclerView.ViewHolder(image) {
        var bound = -1
    }

    private inner class Pages : RecyclerView.Adapter<Holder>() {
        override fun getItemCount() = pages
        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
            val iv = ImageView(this@PdfActivity).apply {
                scaleType = ImageView.ScaleType.FIT_CENTER
                adjustViewBounds = true
                setBackgroundColor(Color.WHITE)
                elevation = dp(2).toFloat()
            }
            iv.layoutParams = RecyclerView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply {
                setMargins(0, 0, 0, dp(10))
            }
            return Holder(iv)
        }

        override fun onBindViewHolder(h: Holder, position: Int) {
            h.bound = position
            val width = (list.width - list.paddingLeft - list.paddingRight).coerceAtLeast(dp(200))
            h.image.contentDescription = getString(R.string.pdf_page_n, position + 1)
            h.image.setOnClickListener { zoom(position) }
            h.image.setOnLongClickListener {
                pickedPage = position
                pageMenu(position)
                true
            }
            val have = cache.get(position)
            if (have != null) {
                h.image.minimumHeight = 0
                h.image.setImageBitmap(have)
                return
            }
            h.image.setImageDrawable(null)
            h.image.minimumHeight = (width * ratio(position)).toInt()
            renderPool.execute {
                if (h.bound != position) return@execute
                val bmp = render(position, width) ?: return@execute
                cache.put(position, bmp)
                runOnUiThread {
                    if (h.bound == position && !isDestroyed) {
                        h.image.minimumHeight = 0
                        h.image.setImageBitmap(bmp)
                    }
                }
            }
        }
    }

    private fun zoom(index: Int) {
        val view = GestureImageView(this).apply { setBackgroundColor(Color.BLACK) }
        view.controller.settings.setMaxZoom(6f).setDoubleTapZoom(3f)
        val dialog = android.app.Dialog(this, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
        dialog.setContentView(view)
        dialog.show()
        val width = (resources.displayMetrics.widthPixels * 2.2f).toInt()
        renderPool.execute {
            val bmp = render(index, width) ?: return@execute
            runOnUiThread { if (dialog.isShowing) view.setImageBitmap(bmp) }
        }
    }

    // ------------------------------------------------------------------ edits

    /** A new working copy came back from an edit: keep the old one for Undo. */
    private fun accept(next: File) {
        if (!next.exists() || next.length() == 0L) return
        history.add(work)
        while (history.size > HISTORY) history.removeAt(0).delete()
        work = File(dir, "work-${System.nanoTime()}.pdf")
        next.renameTo(work)
        dirty = true
        reopen()
    }

    private fun undo() {
        val back = history.removeLastOrNull() ?: return
        work.delete()
        work = back
        dirty = history.isNotEmpty() || dirty
        reopen()
    }

    private fun fresh() = File(dir, "out-${System.nanoTime()}.pdf")

    private fun markOn(tool: String) {
        val chosen = visiblePage()
        markPage.launch(Intent(this, PdfMarkActivity::class.java)
            .putExtra(PdfMarkActivity.EXTRA_FILE, work.absolutePath)
            .putExtra(PdfMarkActivity.EXTRA_PAGE, chosen)
            .putExtra(PdfMarkActivity.EXTRA_TOOL, tool)
            .putExtra(PdfMarkActivity.EXTRA_OUT, fresh().absolutePath))
    }

    private fun arrange(select: Int = -1) {
        arrangePages.launch(Intent(this, PdfPagesActivity::class.java)
            .putExtra(PdfPagesActivity.EXTRA_FILE, work.absolutePath)
            .putExtra(PdfPagesActivity.EXTRA_SELECT, select)
            .putExtra(PdfPagesActivity.EXTRA_OUT, fresh().absolutePath))
    }

    private fun pageMenu(index: Int) {
        PlentyDialogs.choose(this, getString(R.string.pdf_page_n, index + 1), null, listOf(
            PlentyChoice(getString(R.string.pdf_rotate_page)) { quickArrange { all -> all.map { PdfDoc.Pick(it, if (it == index) 90 else 0) } } },
            PlentyChoice(getString(R.string.pdf_remove_page), danger = true) {
                if (pages <= 1) toast(R.string.pdf_last_page) else quickArrange { all -> all.filter { it != index }.map { PdfDoc.Pick(it, 0) } }
            },
            PlentyChoice(getString(R.string.pdf_page_tools)) { arrange(index) },
        ))
    }

    private fun quickArrange(picks: (List<Int>) -> List<PdfDoc.Pick>) = busy { out ->
        PdfDoc.arrange(this, work, picks((0 until pages).toList()), out)
    }

    /** Runs a change on a background thread, then takes the result as the new working copy. */
    private fun busy(job: (File) -> Unit) {
        val wait = progressDialog()
        ensureBackgroundThread {
            val out = fresh()
            val ok = try {
                job(out)
                out.length() > 0
            } catch (_: Exception) {
                false
            }
            runOnUiThread {
                wait.dismiss()
                if (ok) accept(out) else toast(R.string.pdf_change_failed)
            }
        }
    }

    private fun progressDialog(): androidx.appcompat.app.AlertDialog {
        val box = LinearLayout(this).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(24), dp(20), dp(24), dp(20))
            addView(ProgressBar(this@PdfActivity), LinearLayout.LayoutParams(dp(36), dp(36)))
            addView(PlentyUi.text(this@PdfActivity, getString(R.string.pdf_working)).apply { setPadding(dp(16), 0, 0, 0) })
        }
        return org.plentysoftware.ui.PlentyAlertBuilder(this).setView(box).setCancelable(false).show()
    }

    private fun merge(uris: List<Uri>) {
        busy { out ->
            val files = uris.mapIndexed { i, u ->
                File(dir, "merge-$i.pdf").also { f -> contentResolver.openInputStream(u)!!.use { i2 -> FileOutputStream(f).use { i2.copyTo(it) } } }
            }
            try {
                PdfDoc.merge(this, work, files, out)
            } finally {
                files.forEach { it.delete() }
            }
        }
    }

    private fun fillForm() {
        val wait = progressDialog()
        ensureBackgroundThread {
            val fields = try {
                PdfDoc.fields(this, work)
            } catch (_: Exception) {
                emptyList()
            }
            runOnUiThread {
                wait.dismiss()
                if (fields.none { !it.readOnly }) PlentyDialogs.show(this, getString(R.string.pdf_form), getString(R.string.pdf_no_form), getString(R.string.pdf_add_text_instead), {
                    markOn(PdfMarkActivity.TEXT)
                }, getString(R.string.cancel))
                else PdfFormDialog.show(this, fields) { values, flatten ->
                    busy { out -> PdfDoc.fill(this, work, values, flatten, out) }
                }
            }
        }
    }

    /** More: things that make a new file or take the document elsewhere. */
    private fun moreTools() {
        val saveGroup = ArrayList<FilesBars.Tool>()
        if (dirty) saveGroup.add(FilesBars.Tool(R.drawable.f_ic_save, getString(R.string.pdf_save)) { save() })
        saveGroup.add(FilesBars.Tool(R.drawable.f_ic_copy, getString(R.string.pdf_save_copy)) {
            val file = original
            if (file?.parentFile?.canWrite() == true) saveNextTo(file, null) else saveCopy.launch("${base()} (edited).pdf")
        })
        FilesBars.ToolSheet.show(this, getString(R.string.pdf_more), listOf(
            FilesBars.Group(null, saveGroup + listOf(
                FilesBars.Tool(R.drawable.f_ic_shrink, getString(R.string.pdf_shrink)) { shrink() },
                FilesBars.Tool(R.drawable.f_ic_lock, getString(if (lockPassword == null) R.string.pdf_password else R.string.pdf_unlock)) { password() },
                FilesBars.Tool(R.drawable.f_ic_image, getString(R.string.pdf_images)) { images() },
                FilesBars.Tool(R.drawable.f_ic_print, getString(R.string.pdf_print)) { print() },
                FilesBars.Tool(R.drawable.f_ic_open_with, getString(R.string.pdf_open_with)) { openWith() },
                FilesBars.Tool(R.drawable.f_ic_info, getString(R.string.c_file_info)) {
                    org.plentysoftware.files.open.FileInfo.show(this, original, originalUri, displayName, work.length())
                },
            )),
        ))
    }

    // ------------------------------------------------------------------ things that make new files

    /** Where new files go: next to the original if we can write there, otherwise Download/Plenty Files. */
    private fun outDir(): File {
        original?.parentFile?.takeIf { it.canWrite() }?.let { return it }
        return File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS), "Plenty Files").apply { mkdirs() }
    }

    private fun base() = displayName.removeSuffix(".pdf").removeSuffix(".PDF")

    private fun unique(folder: File, name: String, ext: String): File {
        var f = File(folder, "$name.$ext")
        var n = 2
        while (f.exists()) f = File(folder, "$name ($n).$ext").also { n++ }
        return f
    }

    private fun uniqueFolder(parent: File, name: String): File {
        var f = File(parent, name)
        var n = 2
        while (f.exists()) f = File(parent, "$name ($n)").also { n++ }
        f.mkdirs()
        return f
    }

    private fun made(files: List<File>) {
        if (files.isEmpty()) return toast(R.string.pdf_change_failed)
        android.media.MediaScannerConnection.scanFile(applicationContext, files.map { it.absolutePath }.toTypedArray(), null, null)
        val folder = files[0].parentFile ?: return
        PlentyDialogs.show(this, getString(R.string.pdf_made_title),
            if (files.size == 1) getString(R.string.pdf_made_one, files[0].name, folder.name) else getString(R.string.pdf_made_many, files.size, folder.name),
            getString(R.string.sh_open_folder), {
                startActivity(org.plentysoftware.files.security.Inbound.mark(this, Intent(this, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_PATH, folder.absolutePath)))
            }, getString(R.string.ok))
    }

    private fun produce(job: () -> List<File>) {
        val wait = progressDialog()
        ensureBackgroundThread {
            val files = try {
                job()
            } catch (_: Exception) {
                emptyList()
            }
            runOnUiThread {
                wait.dismiss()
                made(files)
            }
        }
    }

    private fun split() {
        if (pages < 2) return toast(R.string.pdf_one_page)
        PlentyDialogs.choose(this, getString(R.string.pdf_split), null, listOf(
            PlentyChoice(getString(R.string.pdf_split_each), resources.getQuantityString(R.plurals.pdf_n_files, pages, pages)) {
                produce {
                    val folder = uniqueFolder(outDir(), base())
                    (0 until pages).map { i -> File(folder, "${base()} - ${i + 1}.pdf").also { PdfDoc.extract(this, work, i, i, it) } }
                }
            },
            PlentyChoice(getString(R.string.pdf_split_range), getString(R.string.pdf_split_range_body, pages)) {
                PlentyDialogs.ask(this, getString(R.string.pdf_split_range), "1-$pages", note = getString(R.string.pdf_split_range_note)) { text ->
                    val ranges = parseRanges(text)
                    if (ranges.isEmpty()) toast(R.string.pdf_bad_range)
                    else produce {
                        ranges.map { (a, b) ->
                            val label = if (a == b) "${a + 1}" else "${a + 1}-${b + 1}"
                            unique(outDir(), "${base()} ($label)", "pdf").also { PdfDoc.extract(this, work, a, b, it) }
                        }
                    }
                }
            },
        ))
    }

    /** "1-3, 5, 8-10" → page ranges from 0; anything outside the document is left out. */
    private fun parseRanges(text: String): List<Pair<Int, Int>> = text.split(',', ';', ' ').mapNotNull { part ->
        val p = part.trim()
        if (p.isEmpty()) return@mapNotNull null
        val bits = p.split('-', '–')
        val a = bits[0].trim().toIntOrNull() ?: return@mapNotNull null
        val b = if (bits.size > 1) bits[1].trim().toIntOrNull() ?: pages else a
        val lo = minOf(a, b).coerceAtLeast(1)
        val hi = maxOf(a, b).coerceAtMost(pages)
        if (lo > hi) null else (lo - 1) to (hi - 1)
    }

    private fun shrink() {
        fun run(dpi: Int, q: Float) {
            val wait = progressDialog()
            ensureBackgroundThread {
                val out = unique(outDir(), "${base()} (smaller)", "pdf")
                val ok = try {
                    PdfDoc.shrink(this, work, dpi, q, out) { _, _ -> }
                    true
                } catch (_: Exception) {
                    out.delete()
                    false
                }
                runOnUiThread {
                    wait.dismiss()
                    if (!ok) return@runOnUiThread toast(R.string.pdf_change_failed)
                    if (out.length() >= work.length()) {
                        out.delete()
                        PlentyDialogs.show(this, getString(R.string.pdf_shrink), getString(R.string.pdf_shrink_no_gain), getString(R.string.ok), {})
                    } else {
                        toast(getString(R.string.pdf_shrunk, work.length().formatSize(), out.length().formatSize()))
                        made(listOf(out))
                    }
                }
            }
        }
        PlentyDialogs.choose(this, getString(R.string.pdf_shrink), getString(R.string.pdf_shrink_note, work.length().formatSize()), listOf(
            PlentyChoice(getString(R.string.pdf_shrink_medium), getString(R.string.pdf_shrink_medium_body)) { run(150, 0.72f) },
            PlentyChoice(getString(R.string.pdf_shrink_small), getString(R.string.pdf_shrink_small_body)) { run(110, 0.55f) },
        ))
    }

    private fun password() {
        if (lockPassword != null) {
            PlentyDialogs.show(this, getString(R.string.pdf_password), getString(R.string.pdf_unlock_question), getString(R.string.pdf_unlock), {
                lockPassword = null
                dirty = true
                drawTop()
                toast(R.string.pdf_unlocked_note)
            }, getString(R.string.cancel))
            return
        }
        PlentyDialogs.ask(this, getString(R.string.pdf_password), getString(R.string.pdf_password), password = true, note = getString(R.string.pdf_password_note)) { first ->
            if (first.length < 4) return@ask toast(R.string.pdf_password_short)
            PlentyDialogs.ask(this, getString(R.string.pdf_password_again), getString(R.string.pdf_password), password = true) { second ->
                if (second != first) return@ask toast(R.string.pdf_password_mismatch)
                lockPassword = first
                dirty = true
                drawTop()
                toast(R.string.pdf_locked_note)
            }
        }
    }

    private fun images() = produce {
        val folder = uniqueFolder(outDir(), "${base()} pages")
        PdfDoc.toImages(work, folder, base())
    }

    private fun print() {
        val pm = getSystemService(PRINT_SERVICE) as PrintManager
        val file = work
        pm.print(base(), object : PrintDocumentAdapter() {
            override fun onLayout(old: PrintAttributes?, new: PrintAttributes?, cancel: CancellationSignal?, cb: LayoutResultCallback, extras: Bundle?) {
                if (cancel?.isCanceled == true) return cb.onLayoutCancelled()
                cb.onLayoutFinished(PrintDocumentInfo.Builder(displayName).setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).setPageCount(pages).build(), true)
            }

            override fun onWrite(ranges: Array<out PageRange>?, dest: ParcelFileDescriptor, cancel: CancellationSignal?, cb: WriteResultCallback) {
                try {
                    file.inputStream().use { i -> FileOutputStream(dest.fileDescriptor).use { i.copyTo(it) } }
                    cb.onWriteFinished(arrayOf(PageRange.ALL_PAGES))
                } catch (e: Exception) {
                    cb.onWriteFailed(e.message)
                }
            }
        }, null)
    }

    /** The working copy, locked again if it was locked (or you added a password), ready to leave the app. */
    private fun sealed(): File {
        val pw = lockPassword ?: return work
        val out = File(dir, "sealed.pdf")
        PdfDoc.protect(this, work, pw, out)
        return out
    }

    /** Shared copies live a little longer than this screen (the other app may still be reading), then go. */
    private fun shareDir() = File(cacheDir, "pdf-share").apply {
        mkdirs()
        listFiles()?.filter { System.currentTimeMillis() - it.lastModified() > 24 * 3600_000L }?.forEach { it.deleteRecursively() }
    }

    private fun shareUri(f: File): Uri {
        val named = File(shareDir(), UUID.randomUUID().toString() + "/" + displayName).apply { parentFile?.mkdirs() }
        f.copyTo(named, overwrite = true)
        return FileProvider.getUriForFile(this, "$packageName.provider", named)
    }

    private fun share() = ensureBackgroundThread {
        val uri = try {
            shareUri(sealed())
        } catch (_: Exception) {
            null
        }
        runOnUiThread {
            if (uri == null) return@runOnUiThread toast(R.string.pdf_change_failed)
            val i = Intent(Intent.ACTION_SEND).setType("application/pdf").putExtra(Intent.EXTRA_STREAM, uri).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            startActivity(Intent.createChooser(i, displayName))
        }
    }

    private fun openWith() = ensureBackgroundThread {
        val uri = try {
            shareUri(sealed())
        } catch (_: Exception) {
            null
        }
        runOnUiThread {
            if (uri == null) return@runOnUiThread
            val i = Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/pdf").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
            try {
                startActivity(Intent.createChooser(i, getString(R.string.pdf_open_with)))
            } catch (_: Exception) {
            }
        }
    }

    // ------------------------------------------------------------------ saving

    private fun save(then: (() -> Unit)? = null) {
        val file = original
        val choices = ArrayList<PlentyChoice>()
        if ((file != null && file.canWrite()) || (file == null && originalUri != null)) {
            choices.add(PlentyChoice(getString(R.string.pdf_save_over), getString(if (file != null) R.string.pdf_save_over_body else R.string.pdf_save_over_app_body)) {
                saveOver(then)
            })
        }
        choices.add(PlentyChoice(getString(R.string.pdf_save_copy), getString(R.string.pdf_save_copy_body)) {
            if (file?.parentFile?.canWrite() == true) saveNextTo(file, then) else saveCopy.launch("${base()} (edited).pdf")
        })
        PlentyDialogs.choose(this, getString(R.string.pdf_save), null, choices)
    }

    private fun saveOver(then: (() -> Unit)?) = ensureBackgroundThread {
        val ok = try {
            val out = sealed()
            val file = original
            if (file != null) {
                val tmp = File(file.parentFile, ".${file.name}.saving")
                out.copyTo(tmp, overwrite = true)
                // the old version goes to the bin, so a bad save can always be undone
                val stuck = FileBin.moveToBin(this, listOf(file))
                if (stuck.isNotEmpty()) file.delete()
                tmp.renameTo(file) || run { tmp.copyTo(file, overwrite = true); tmp.delete(); true }
            } else {
                contentResolver.openOutputStream(originalUri!!, "wt")?.use { o -> out.inputStream().use { it.copyTo(o) } } != null
            }
        } catch (_: Exception) {
            false
        }
        runOnUiThread {
            if (ok) {
                dirty = false
                drawTop()
                original?.let { android.media.MediaScannerConnection.scanFile(applicationContext, arrayOf(it.absolutePath), null, null) }
                toast(R.string.pdf_saved)
                then?.invoke()
            } else toast(R.string.pdf_save_failed)
        }
    }

    private fun saveNextTo(file: File, then: (() -> Unit)?) = ensureBackgroundThread {
        val target = unique(file.parentFile!!, "${base()} (edited)", "pdf")
        val ok = try {
            sealed().copyTo(target)
            true
        } catch (_: Exception) {
            false
        }
        runOnUiThread {
            if (ok) {
                dirty = false
                drawTop()
                android.media.MediaScannerConnection.scanFile(applicationContext, arrayOf(target.absolutePath), null, null)
                toast(getString(R.string.pdf_saved_as, target.name))
                then?.invoke()
            } else toast(R.string.pdf_save_failed)
        }
    }

    override fun onBackPressedCompat(): Boolean {
        if (!dirty) return false
        PlentyDialogs.show(this, getString(R.string.pdf_unsaved_title), getString(R.string.pdf_unsaved_body), getString(R.string.pdf_save), {
            save { finish() }
        }, getString(R.string.pdf_discard), { dirty = false; finish() })
        return true
    }

    override fun onDestroy() {
        super.onDestroy()
        renderPool.shutdownNow()
        synchronized(renderLock) {
            try {
                renderer?.close()
                rendererFd?.close()
            } catch (_: Exception) {
            }
            renderer = null
        }
        if (isFinishing) dir.deleteRecursively()
    }
}
