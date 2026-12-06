package org.plentysoftware.files.office

import android.annotation.SuppressLint
import android.content.Intent
import android.graphics.Color
import android.net.Uri
import android.os.Bundle
import android.print.PrintManager
import android.provider.OpenableColumns
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.webkit.WebResourceRequest
import android.webkit.WebResourceResponse
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.core.content.FileProvider
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.open.FileInfo
import org.plentysoftware.files.open.Kinds
import org.plentysoftware.files.security.Inbound
import org.plentysoftware.files.ui.FilesBars
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose
import java.io.File
import java.util.UUID

/**
 * The reading view for documents that aren't PDFs: Word, Excel, PowerPoint, OpenDocument, RTF, CSV, Markdown,
 * EPUB books and web pages saved as files. Read only, on this phone: no scripts run, nothing is loaded from the
 * internet, and the file itself is never changed.
 *
 * Bottom bar: Share, Find, Contents (sheets, slides or chapters, when there's more than one) and More (open with
 * another app, print or save as PDF, file info). Books also get Back and Next for turning chapters.
 */
class DocViewerActivity : FilesBaseActivity() {
    companion object {
        const val EXTRA_PATH = "path"
        /** The made-up address pages are shown at, so links to places in the page (#s2) work. Never loaded. */
        private const val BASE = "https://view.plenty-files.invalid/"
    }

    private var pendingAnchor = ""

    private lateinit var web: WebView
    private lateinit var spinner: ProgressBar
    private lateinit var actions: FilesBars.ActionBar
    private var findBar: View? = null

    private var file: File? = null
    private var uri: Uri? = null
    private var name = ""
    private var ext = ""
    private var viewer = Kinds.Viewer.NONE
    private var local: File? = null
    private var sections: List<String> = emptyList()
    private var book: Epub? = null
    private var chapter = 0
    private val work by lazy { File(cacheDir, "doc/" + UUID.randomUUID()).apply { mkdirs() } }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(null, scrolling = false)
        column.setPadding(0, 0, 0, 0)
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
        name = file?.name ?: uri?.let { queryName(it) } ?: getString(R.string.dv_document)
        ext = name.substringAfterLast('.', "").lowercase().ifEmpty { Kinds.extFor(intent.type ?: uri?.let { contentResolver.getType(it) }) ?: "" }
        viewer = Kinds.viewer(ext, intent.type)
        top.setTitle(name)
        top.setSubtitle(getString(R.string.dv_read_only, Kinds.of(ext)?.let { getString(it.name) } ?: ext.uppercase()))
        build()
        load()
    }

    private fun queryName(u: Uri): String? = try {
        contentResolver.query(u, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c -> if (c.moveToFirst()) c.getString(0) else null }
    } catch (_: Exception) {
        null
    }

    @SuppressLint("SetJavaScriptEnabled")
    private fun build() {
        val frame = FrameLayout(this)
        web = WebView(this).apply {
            setBackgroundColor(getProperBackgroundColor())
            settings.apply {
                // Only for scrolling to a sheet, slide or place in a chapter: these pages are made by Plenty Files from
                // the file's text, with no scripts in them. Saved web pages (which could have their own) never get it.
                javaScriptEnabled = false
                allowFileAccess = false
                allowContentAccess = false
                blockNetworkImage = true
                blockNetworkLoads = true
                builtInZoomControls = true
                displayZoomControls = false
                loadWithOverviewMode = false
                useWideViewPort = false
                textZoom = (resources.configuration.fontScale * 100).toInt().coerceIn(85, 200)
                setSupportMultipleWindows(false)
                @Suppress("DEPRECATION")
                saveFormData = false
            }
            webViewClient = object : WebViewClient() {
                // nothing comes from the internet or from files: pictures are already inside the page
                override fun shouldInterceptRequest(view: WebView, request: WebResourceRequest): WebResourceResponse? {
                    val u = request.url
                    if (u.scheme == "data" || u.toString().startsWith("about:")) return null
                    if (u.toString().startsWith(BASE) && request.isForMainFrame) return null
                    return WebResourceResponse("text/plain", "utf-8", java.io.ByteArrayInputStream(ByteArray(0)))
                }

                override fun onPageFinished(view: WebView, url: String?) {
                    if (pendingAnchor.isNotEmpty()) {
                        scrollToId(pendingAnchor)
                        pendingAnchor = ""
                    }
                }

                override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                    val u = request.url.toString()
                    // a place in this page (the sheet and slide chips at the top): let the page scroll there
                    if (u.startsWith(BASE + "#")) return false
                    if (u.startsWith(Epub.LINK)) {
                        val rest = u.removePrefix(Epub.LINK)
                        rest.substringBefore('#').toIntOrNull()?.let { showChapter(it, rest.substringAfter('#', "")) }
                        return true
                    }
                    if (u.startsWith("http://") || u.startsWith("https://") || u.startsWith("mailto:")) {
                        PlentyDialogs.show(this@DocViewerActivity, getString(R.string.dv_open_link), u, getString(R.string.dv_open), {
                            try {
                                startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(u)))
                            } catch (_: Exception) {
                            }
                        }, getString(R.string.cancel))
                    }
                    return true
                }
            }
        }
        frame.addView(web, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        spinner = ProgressBar(this)
        frame.addView(spinner, FrameLayout.LayoutParams(dp(48), dp(48), Gravity.CENTER))
        column.addView(frame, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        actions = FilesBars.ActionBar(this)
        addBottomBar(actions)
        drawBottom()
    }

    private fun drawBottom() {
        val list = ArrayList<FilesBars.Action>()
        if (viewer == Kinds.Viewer.EBOOK && book != null) {
            list.add(FilesBars.Action("contents", R.drawable.f_ic_list, getString(R.string.dv_contents)) { contents() })
            list.add(FilesBars.Action("back", R.drawable.f_ic_undo, getString(R.string.dv_back)) { showChapter(chapter - 1) })
            list.add(FilesBars.Action("next", R.drawable.f_ic_redo, getString(R.string.dv_next)) { showChapter(chapter + 1) })
        } else {
            list.add(FilesBars.Action("share", R.drawable.f_ic_share, getString(R.string.f_tab_share)) { share() })
            list.add(FilesBars.Action("find", R.drawable.f_ic_search, getString(R.string.pdf_find)) { find() })
            if (sections.size > 1) list.add(FilesBars.Action("contents", R.drawable.f_ic_list, getString(sectionsLabel())) { contents() })
        }
        list.add(FilesBars.Action("more", R.drawable.f_ic_more, getString(R.string.pdf_more)) { more() })
        actions.set(list)
    }

    private fun sectionsLabel() = when (viewer) {
        Kinds.Viewer.OFFICE -> if (ext in setOf("pptx", "pptm", "ppsx", "odp", "otp")) R.string.dv_slides else R.string.dv_sheets
        else -> R.string.dv_contents
    }

    // ------------------------------------------------------------------ loading

    /** A file we can open with ZipFile and friends: the file itself, or a private copy of what another app sent. */
    private fun localFile(): File {
        file?.let { if (it.canRead()) return it }
        val out = File(work, "in." + ext.ifEmpty { "bin" })
        contentResolver.openInputStream(uri!!)?.use { i -> out.outputStream().use { i.copyTo(it) } } ?: throw java.io.FileNotFoundException()
        return out
    }

    private fun load() {
        ensureBackgroundThread {
            val page: String? = try {
                val f = localFile()
                local = f
                when (viewer) {
                    Kinds.Viewer.EBOOK -> {
                        val b = Epub.open(f)
                        runOnUiThread { allowScroll() }
                        book = b
                        sections = b.chapters.map { it.title }
                        null
                    }
                    Kinds.Viewer.MARKDOWN -> {
                        runOnUiThread { allowScroll() }
                        page(Markdown.html(f.readCapped(), file?.parentFile), emptyList())
                    }
                    Kinds.Viewer.WEB -> f.readCapped()
                    else -> {
                        val r = OfficeHtml.convert(f, ext)
                        runOnUiThread { allowScroll() }
                        sections = r.sections
                        page(r.html, r.notes)
                    }
                }
            } catch (e: Xml.TooBig) {
                failed(getString(R.string.dv_too_big))
            } catch (e: OfficeHtml.Unsupported) {
                failed(getString(R.string.dv_cant_read) + if (org.plentysoftware.files.BuildConfig.DEBUG) "\nUnsupported: ${e.message}" else "")
            } catch (e: Throwable) {
                // (never the file's name in the log: debug builds show the reason on screen instead)
                if (org.plentysoftware.files.BuildConfig.DEBUG) android.util.Log.w("PlentyFiles", "reading view couldn't read a file", e)
                // debug builds say why, so the screen check can show it
                failed(getString(R.string.dv_cant_read) + if (org.plentysoftware.files.BuildConfig.DEBUG) "\n" + e.toString().take(300) else "")
            }
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                spinner.visibility = View.GONE
                drawBottom()
                if (book != null) {
                    book?.title?.takeIf { it.isNotBlank() }?.let { top.setTitle(it) }
                    showChapter(0)
                } else if (page != null) web.loadDataWithBaseURL(BASE, page, "text/html", "utf-8", null)
            }
        }
    }

    private fun File.readCapped(): String {
        if (length() > Xml.MAX_PART) throw Xml.TooBig(name)
        return readText()
    }

    /** A page saying it couldn't be shown, with a nudge to try another app. */
    private fun failed(why: String) = page("<div class=\"failed\"><h2>${Xml.esc(why)}</h2><p>${Xml.esc(getString(R.string.dv_try_other))}</p></div>", emptyList())

    private fun hex(c: Int) = String.format("#%06X", 0xFFFFFF and c)

    /** Wraps the document in a page coloured like the rest of the app, with a note for anything left out. */
    private fun page(body: String, notes: List<String>): String {
        val bg = getProperBackgroundColor()
        val fg = getProperTextColor()
        val card = PlentyUi.cardColor(this)
        val line = PlentyTheme.mix(fg, bg, 0.82f)
        val accent = FilesUi.onCardAccent(this)
        val muted = FilesUi.muted(this)
        val dark = PlentyTheme.isDark(this)
        val shown = ArrayList<String>()
        for (n in notes) when {
            n.startsWith("pictures:") -> shown.add(getString(R.string.dv_note_pictures, n.removePrefix("pictures:").toIntOrNull() ?: 1))
            n.startsWith("cut:") -> shown.add(getString(R.string.dv_note_cut, OfficeHtml.MAX_ROWS))
        }
        val noteHtml = (listOf(getString(R.string.dv_note_view)) + shown).joinToString("") { "<p>" + Xml.esc(it) + "</p>" }
        val jump = if (sections.size > 1 && viewer == Kinds.Viewer.OFFICE)
            "<nav>" + sections.mapIndexed { i, s -> "<a href=\"#s${i + 1}\">" + Xml.esc(s) + "</a>" }.joinToString("") + "</nav>" else ""
        return """<!DOCTYPE html><html><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src data:; style-src 'unsafe-inline'">
<style>
html{background:${hex(bg)};color:${hex(fg)};font-family:sans-serif;line-height:1.55;-webkit-text-size-adjust:100%}
body{margin:0;padding:14px 16px 40px;word-wrap:break-word}
h1,h2,h3,h4,h5,h6{line-height:1.25;margin:1.1em 0 .45em}
h1{font-size:1.55em}h2{font-size:1.3em}h3{font-size:1.12em}
p{margin:.45em 0}p.gap{margin:0;height:.6em}
a{color:${hex(accent)}}
img{max-width:100%;height:auto;display:block;margin:10px auto;border-radius:6px;${if (dark) "background:#fff;" else ""}}
.wide{overflow-x:auto;margin:10px 0;-webkit-overflow-scrolling:touch}
table{border-collapse:collapse;font-size:.92em}
td,th{border:1px solid ${hex(line)};padding:5px 8px;vertical-align:top;text-align:left}
th{background:${hex(card)};font-weight:600}
table.grid th{color:${hex(muted)};font-weight:500;text-align:center;font-size:.85em}
table.grid td{white-space:nowrap;max-width:24em;overflow:hidden;text-overflow:ellipsis}
td.n{text-align:right;font-variant-numeric:tabular-nums}
tr.skip th,tr.skip td{border:none;padding:0 8px;color:${hex(muted)}}
h2.sheet{position:sticky;top:0;background:${hex(bg)};padding:8px 0;margin-top:1.4em;border-bottom:2px solid ${hex(accent)}}
section.slide{background:${hex(card)};border-radius:16px;padding:14px 16px;margin:0 0 16px;position:relative}
section.slide .num{position:absolute;top:10px;right:14px;font-size:.8em;color:${hex(muted)}}
section.slide h2{margin-top:.2em;padding-right:2em}
details{margin-top:10px;color:${hex(muted)}}
mark{background:#ffe680;color:#000}
.ink{${if (dark) "filter:brightness(1.6);" else ""}}
.note{background:${hex(card)};border-radius:14px;padding:4px 14px;margin:0 0 14px;color:${hex(muted)};font-size:.88em}
nav{display:flex;flex-wrap:wrap;gap:8px;margin:0 0 12px}
nav a{background:${hex(card)};border-radius:16px;padding:6px 12px;text-decoration:none;font-weight:600;font-size:.9em}
.quiet{color:${hex(muted)}}
.failed{text-align:center;padding-top:30%}
pre,code{font-family:monospace;font-size:.9em;background:${hex(card)};border-radius:6px}
pre{padding:10px;overflow-x:auto}code{padding:1px 4px}pre code{padding:0}
blockquote{border-left:4px solid ${hex(line)};margin:8px 0;padding:2px 12px;color:${hex(muted)}}
</style></head><body><div class="note">$noteHtml</div>$jump$body</body></html>"""
    }

    // ------------------------------------------------------------------ books

    private fun showChapter(index: Int, anchor: String = "") {
        val b = book ?: return
        if (index !in b.chapters.indices) {
            toast(if (index < 0) R.string.dv_first_chapter else R.string.dv_last_chapter)
            return
        }
        chapter = index
        top.setSubtitle(getString(R.string.dv_chapter_of, b.chapters[index].title, index + 1, b.chapters.size))
        spinner.visibility = View.VISIBLE
        ensureBackgroundThread {
            val body = try {
                b.chapter(index)
            } catch (_: Exception) {
                "<p>" + Xml.esc(getString(R.string.dv_cant_read)) + "</p>"
            }
            val nav = "<p style=\"text-align:center;margin-top:2em\">" +
                (if (index + 1 < b.chapters.size) "<a href=\"${Epub.LINK}${index + 1}\">" + Xml.esc(getString(R.string.dv_next_chapter, b.chapters[index + 1].title)) + "</a>" else "") + "</p>"
            val html = page(body + nav, emptyList()).replace("<div class=\"note\">", "<div class=\"note\" style=\"display:none\">")
            runOnUiThread {
                if (isDestroyed) return@runOnUiThread
                spinner.visibility = View.GONE
                pendingAnchor = anchor
                web.loadDataWithBaseURL(BASE, html, "text/html", "utf-8", null)
                web.scrollTo(0, 0)
                remember()
            }
        }
    }

    private fun remember() {
        val key = "book:" + (file?.absolutePath ?: uri.toString()).hashCode()
        getSharedPreferences("plenty_files_books", MODE_PRIVATE).edit().putInt(key, chapter).apply()
    }

    private fun contents() {
        if (sections.size <= 1) return
        PlentyDialogs.choose(this, getString(sectionsLabel()), null, sections.mapIndexed { i, s ->
            PlentyChoice(s, if (book != null && i == chapter) getString(R.string.dv_reading_now) else null) {
                if (book != null) showChapter(i) else scrollToId("s${i + 1}")
            }
        })
    }

    /** Pages made by Plenty Files (not saved web pages) may run the one line that scrolls to a place. */
    @SuppressLint("SetJavaScriptEnabled")
    private fun allowScroll() {
        if (viewer != Kinds.Viewer.WEB) web.settings.javaScriptEnabled = true
    }

    /** Scrolls to the element with [id] (each sheet and slide is "sN"; chapters have their own ids). */
    private fun scrollToId(id: String) {
        if (!web.settings.javaScriptEnabled) return
        val safe = id.replace(Regex("[^A-Za-z0-9_.:-]"), "")
        if (safe.isEmpty()) return
        web.evaluateJavascript("(function(){var e=document.getElementById('$safe');if(e)e.scrollIntoView();})()", null)
    }

    // ------------------------------------------------------------------ find

    private fun find() {
        findBar?.let {
            (it.parent as? ViewGroup)?.removeView(it)
            findBar = null
            web.clearMatches()
            return
        }
        val bar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(12), dp(6), dp(6), dp(6))
            background = PlentyUi.rounded(this@DocViewerActivity, PlentyUi.cardColor(this@DocViewerActivity), 22)
            elevation = dp(6).toFloat()
        }
        val field = EditText(this).apply {
            hint = getString(R.string.pdf_find_hint)
            inputType = InputType.TYPE_CLASS_TEXT
            imeOptions = EditorInfo.IME_ACTION_SEARCH
            isSingleLine = true
            background = null
            setTextColor(getProperTextColor())
            contentDescription = getString(R.string.pdf_find_hint)
        }
        PlentyUi.readableHint(field)
        val count = PlentyUi.text(this, "", 0.82f, FilesUi.muted(this)).apply { setPadding(dp(6), 0, dp(6), 0) }
        web.setFindListener { active, matches, done -> if (done) count.text = if (matches == 0) getString(R.string.dv_none) else "${active + 1} / $matches" }
        field.addTextChangedListener(object : android.text.TextWatcher {
            override fun afterTextChanged(s: android.text.Editable?) {
                val q = s?.toString() ?: ""
                if (q.isEmpty()) {
                    web.clearMatches()
                    count.text = ""
                } else web.findAllAsync(q)
            }

            override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
            override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
        })
        field.setOnEditorActionListener { _, _, _ -> web.findNext(true); true }
        bar.addView(field, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        bar.addView(count)
        val ink = PlentyTheme.textAccent(this)
        bar.addView(PlentyUi.iconButton(this, R.drawable.f_ic_undo, getString(R.string.dv_previous_match), ink) { web.findNext(false) }.apply { rotation = 90f })
        bar.addView(PlentyUi.iconButton(this, R.drawable.f_ic_redo, getString(R.string.dv_next_match), ink) { web.findNext(true) }.apply { rotation = 90f })
        bar.addView(PlentyUi.iconButton(this, R.drawable.f_ic_plus, getString(R.string.dv_close_find), ink) { find() }.apply { rotation = 45f })
        val frame = web.parent as FrameLayout
        frame.addView(bar, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM).apply { setMargins(dp(12), 0, dp(12), dp(12)) })
        findBar = bar
        field.requestFocus()
        (getSystemService(INPUT_METHOD_SERVICE) as android.view.inputmethod.InputMethodManager).showSoftInput(field, 0)
    }

    // ------------------------------------------------------------------ share, more

    private fun shareUri(): Uri? = try {
        val src = local ?: localFile()
        val named = File(File(cacheDir, "doc-share/" + UUID.randomUUID()).apply { mkdirs() }, name)
        src.copyTo(named, overwrite = true)
        FileProvider.getUriForFile(this, "$packageName.provider", named)
    } catch (_: Exception) {
        null
    }

    private fun mime() = intent.type ?: android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "application/octet-stream"

    private fun share() = ensureBackgroundThread {
        val u = shareUri()
        runOnUiThread {
            if (u == null) return@runOnUiThread
            startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType(mime()).putExtra(Intent.EXTRA_STREAM, u).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), name))
        }
    }

    private fun openWith() = ensureBackgroundThread {
        val u = shareUri()
        runOnUiThread {
            if (u == null) return@runOnUiThread
            try {
                startActivity(Intent.createChooser(Intent(Intent.ACTION_VIEW).setDataAndType(u, mime()).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), getString(R.string.pdf_open_with)))
            } catch (_: Exception) {
                toast(R.string.dv_no_app)
            }
        }
    }

    private fun print() {
        val pm = getSystemService(PRINT_SERVICE) as PrintManager
        pm.print(name, web.createPrintDocumentAdapter(name), null)
    }

    private fun more() {
        val tools = ArrayList<FilesBars.Tool>()
        if (book != null) {
            tools.add(FilesBars.Tool(R.drawable.f_ic_share, getString(R.string.f_tab_share)) { share() })
            tools.add(FilesBars.Tool(R.drawable.f_ic_search, getString(R.string.pdf_find)) { find() })
        }
        tools.add(FilesBars.Tool(R.drawable.f_ic_open_with, getString(R.string.pdf_open_with)) { openWith() })
        tools.add(FilesBars.Tool(R.drawable.f_ic_print, getString(R.string.dv_print)) { print() })
        tools.add(FilesBars.Tool(R.drawable.f_ic_text_select, getString(R.string.dv_text_size)) { textSize() })
        tools.add(FilesBars.Tool(R.drawable.f_ic_info, getString(R.string.c_file_info)) { FileInfo.show(this, file, uri, name, local?.length() ?: file?.length() ?: 0L) })
        FilesBars.ToolSheet.show(this, getString(R.string.pdf_more), listOf(FilesBars.Group(null, tools)))
    }

    private fun textSize() {
        val sizes = listOf(85, 100, 115, 130, 150, 175)
        PlentyDialogs.choose(this, getString(R.string.dv_text_size), null, sizes.map { z ->
            PlentyChoice("$z%", if (z == web.settings.textZoom) getString(R.string.dv_reading_now) else null) { web.settings.textZoom = z }
        })
    }

    override fun onDestroy() {
        super.onDestroy()
        try {
            book?.close()
        } catch (_: Exception) {
        }
        if (::web.isInitialized) web.destroy()
        if (isFinishing) work.deleteRecursively()
    }
}
