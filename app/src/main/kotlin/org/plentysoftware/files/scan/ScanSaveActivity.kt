package org.plentysoftware.files.scan

import android.app.Dialog
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfDocument
import android.net.Uri
import android.os.Bundle
import android.text.InputType
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.FileProvider
import androidx.documentfile.provider.DocumentFile
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.clouds.CloudType
import org.plentysoftware.files.clouds.Clouds
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.io.File
import java.io.FileOutputStream
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * Save scan, as designed: the pages along the top (tap one to choose it; Corners, Rotate and Remove change it),
 * Add page, the look (Auto, Colour, Grey, B&W), the name, PDF or picture, and where it goes: a folder on this
 * phone, a folder from another app, or one of your clouds. Share sends it straight to another app instead.
 */
class ScanSaveActivity : FilesBaseActivity() {
    private var selected = 0
    private lateinit var name: EditText
    private var format = "pdf"
    private var target: Target = Target.Folder(File(""))
    private val thumbs = HashMap<ScanSession.Page, Bitmap>()

    sealed class Target {
        class Folder(val dir: File) : Target()
        class Tree(val uri: Uri, val label: String) : Target()
        class Cloud(val id: String, val label: String) : Target()
    }

    private val pickTree = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri ->
        if (uri != null) {
            try {
                contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
            } catch (_: Exception) {
            }
            target = Target.Tree(uri, DocumentFile.fromTreeUri(this, uri)?.name ?: uri.lastPathSegment ?: "")
            draw()
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (ScanSession.pages.isEmpty()) {
            finish()
            return
        }
        format = ScanSettings.format(this)
        target = Target.Folder(ScanSettings.folder(this))
        setupPage(getString(R.string.s_save_title))
        top.setSubtitle(resources.getQuantityString(R.plurals.s_pages, ScanSession.pages.size, ScanSession.pages.size))
        name = EditText(this).apply {
            setText(getString(R.string.s_default_name, SimpleDateFormat("d MMM yyyy HH.mm", Locale.getDefault()).format(Date())))
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            isSingleLine = true
            background = null
            gravity = Gravity.END or Gravity.CENTER_VERTICAL
            setTextColor(getProperTextColor())
            contentDescription = getString(R.string.c_name)
        }
        draw()
    }

    override fun onBackPressedCompat(): Boolean {
        PlentyDialogs.show(this, getString(R.string.s_discard_title), getString(R.string.s_discard_body_save), getString(R.string.s_keep_editing), {},
            getString(R.string.s_discard), {
                ScanSession.clear(this)
                finish()
            })
        return true
    }

    private fun thumb(p: ScanSession.Page, then: (Bitmap) -> Unit) {
        thumbs[p]?.let { return then(it) }
        ensureBackgroundThread {
            val b = ScanSession.finished(p, 600) ?: return@ensureBackgroundThread
            runOnUiThread {
                thumbs[p] = b
                then(b)
            }
        }
    }

    private fun draw() {
        column.removeAllViews()
        top.setSubtitle(resources.getQuantityString(R.plurals.s_pages, ScanSession.pages.size, ScanSession.pages.size))
        // the pages
        val strip = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.BOTTOM }
        ScanSession.pages.forEachIndexed { i, p ->
            val holder = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                isClickable = true
                isFocusable = true
                contentDescription = getString(R.string.s_page_n, i + 1)
                setOnClickListener {
                    selected = i
                    draw()
                }
            }
            val img = ImageView(this).apply {
                scaleType = ImageView.ScaleType.FIT_CENTER
                setBackgroundColor(Color.WHITE)
                val ring = if (i == selected) PlentyTheme.buttonColor(this@ScanSaveActivity) else PlentyTheme.mix(getProperTextColor(), PlentyUi.cardColor(this@ScanSaveActivity), 0.8f)
                background = PlentyUi.rounded(this@ScanSaveActivity, Color.WHITE, 10, stroke = ring)
                setPadding(dp(3), dp(3), dp(3), dp(3))
            }
            thumb(p) { img.setImageBitmap(it) }
            holder.addView(img, LinearLayout.LayoutParams(dp(104), dp(146)))
            holder.addView(PlentyUi.text(this, getString(R.string.s_page_n, i + 1), 0.78f, bold = i == selected).apply { setPadding(0, dp(6), 0, 0) })
            strip.addView(holder, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginEnd = dp(12) })
        }
        val add = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            background = PlentyUi.rounded(this@ScanSaveActivity, 0, 10).apply { setStroke(dp(2), PlentyTheme.textAccent(this@ScanSaveActivity), dp(6).toFloat(), dp(4).toFloat()) }
            isClickable = true
            isFocusable = true
            contentDescription = getString(R.string.s_add_page)
            setOnClickListener {
                startActivity(Intent(this@ScanSaveActivity, ScanActivity::class.java).putExtra(ScanActivity.ADDING, true))
                finish()
            }
            addView(ImageView(this@ScanSaveActivity).apply {
                setImageResource(R.drawable.f_ic_plus)
                imageTintList = android.content.res.ColorStateList.valueOf(PlentyTheme.textAccent(this@ScanSaveActivity))
            }, LinearLayout.LayoutParams(dp(26), dp(26)))
            addView(PlentyUi.text(this@ScanSaveActivity, getString(R.string.s_add_page), 0.82f, PlentyTheme.textAccent(this@ScanSaveActivity), bold = true).apply { setPadding(0, dp(6), 0, 0) })
        }
        strip.addView(add, LinearLayout.LayoutParams(dp(104), dp(146)).apply { bottomMargin = dp(24) })
        column.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(strip) })

        // what to do to the chosen page
        val tools = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        tools.addView(FilesUi.button(this, getString(R.string.s_corners), R.drawable.f_ic_corners, false) { editCorners() }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        tools.addView(FilesUi.button(this, getString(R.string.s_rotate), R.drawable.f_ic_rotate, false) {
            val p = ScanSession.pages.getOrNull(selected) ?: return@button
            p.turns = (p.turns + 1) % 4
            thumbs.remove(p)
            draw()
        }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(8) })
        tools.addView(FilesUi.button(this, getString(R.string.s_remove), R.drawable.f_ic_bin, false) { removePage() }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(8) })
        column.addView(tools, FilesUi.lp(top = dp(14)))

        // look
        column.addView(PlentyUi.text(this, getString(R.string.fs_scan_look), 0.9f, PlentyTheme.textAccent(this), bold = true).apply { setPadding(dp(6), dp(18), dp(6), dp(8)) })
        val looks = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        val current = ScanSession.pages.getOrNull(selected)?.look
        listOf(ScanImage.Look.AUTO to R.string.s_look_auto, ScanImage.Look.COLOUR to R.string.s_look_colour, ScanImage.Look.GREY to R.string.s_look_grey,
            ScanImage.Look.BLACK_WHITE to R.string.s_look_bw).forEachIndexed { i, (look, label) ->
            looks.addView(chip(getString(label), look == current) {
                // a look applies to every page (that's what people expect); each page can still be changed after
                ScanSession.pages.forEach { it.look = look }
                thumbs.clear()
                ScanSettings.setLook(this, look)
                draw()
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { if (i > 0) marginStart = dp(8) })
        }
        column.addView(looks)

        // name, format, where
        (name.parent as? ViewGroup)?.removeView(name)
        val nameRow = FilesUi.row(this, null, getString(R.string.c_name), null, name, null)
        (name.layoutParams as? LinearLayout.LayoutParams)?.let { }
        name.layoutParams = LinearLayout.LayoutParams(dp(190), ViewGroup.LayoutParams.WRAP_CONTENT)
        val formats = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        listOf("pdf" to "PDF", "jpg" to "JPG", "png" to "PNG").forEach { (id, label) ->
            formats.addView(chip(label, format == id, small = true) {
                format = id
                ScanSettings.setFormat(this, id)
                draw()
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { marginStart = dp(6) })
        }
        val formatRow = FilesUi.row(this, null, getString(R.string.fs_scan_format), null, formats, null)
        val whereLabel = PlentyUi.text(this, targetLabel(), 0.85f, PlentyTheme.textAccent(this), bold = true).apply { maxLines = 1 }
        val whereRow = FilesUi.row(this, null, getString(R.string.fs_scan_folder), null, whereLabel) { pickTarget() }
        column.addView(FilesUi.cardOf(this, listOf(nameRow, formatRow, whereRow)), FilesUi.lp(top = dp(18)))

        // share or save
        val buttons = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        buttons.addView(FilesUi.button(this, getString(R.string.f_tab_share), R.drawable.f_ic_share, false) { share() }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        buttons.addView(FilesUi.button(this, getString(R.string.s_save), R.drawable.f_ic_tick, true) { save() }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1.4f).apply { marginStart = dp(10) })
        column.addView(buttons, FilesUi.lp(top = dp(22)))
    }

    private fun chip(text: String, on: Boolean, small: Boolean = false, onClick: () -> Unit): View {
        val accent = PlentyTheme.buttonColor(this)
        return PlentyUi.text(this, text, if (small) 0.82f else 0.88f, if (on) PlentyTheme.onColor(accent) else getProperTextColor(), bold = true).apply {
            gravity = Gravity.CENTER
            minHeight = dp(if (small) 36 else 44)
            setPadding(dp(12), 0, dp(12), 0)
            background = if (on) PlentyUi.rounded(this@ScanSaveActivity, accent, 22)
            else PlentyUi.rounded(this@ScanSaveActivity, 0, 22).apply { setStroke(dp(1), PlentyTheme.mix(getProperTextColor(), PlentyUi.cardColor(this@ScanSaveActivity), 0.7f)) }
            isClickable = true
            isFocusable = true
            isSelected = on
            setOnClickListener { onClick() }
        }
    }

    private fun targetLabel() = when (val t = target) {
        is Target.Folder -> t.dir.absolutePath.removePrefix(android.os.Environment.getExternalStorageDirectory().absolutePath + "/")
        is Target.Tree -> t.label
        is Target.Cloud -> t.label + " › Scans"
    }

    private fun pickTarget() {
        val choices = ArrayList<PlentyChoice>()
        choices.add(PlentyChoice(getString(R.string.s_to_documents)) { target = Target.Folder(ScanPage.defaultFolder()); ScanSettings.setFolder(this, ScanPage.defaultFolder()); draw() })
        val dl = File(android.os.Environment.getExternalStoragePublicDirectory(android.os.Environment.DIRECTORY_DOWNLOADS), "Scans")
        choices.add(PlentyChoice(getString(R.string.s_to_downloads)) { target = Target.Folder(dl); ScanSettings.setFolder(this, dl); draw() })
        Clouds.all(this).filter { it.type != CloudType.SAF }.forEach { a ->
            choices.add(PlentyChoice(a.name, getString(a.type.label)) { target = Target.Cloud(a.id, a.name); draw() })
        }
        choices.add(PlentyChoice(getString(R.string.c_pick_folder), getString(R.string.f_other_apps_folder_info)) {
            try {
                pickTree.launch(null)
            } catch (_: Exception) {
            }
        })
        PlentyDialogs.choose(this, getString(R.string.fs_scan_folder), null, choices)
    }

    private fun editCorners() {
        val p = ScanSession.pages.getOrNull(selected) ?: return
        ensureBackgroundThread {
            val photo = ScanSession.load(p.photo) ?: return@ensureBackgroundThread
            runOnUiThread {
                val d = Dialog(this, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
                val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setBackgroundColor(0xFF15120D.toInt()) }
                val editor = CornerView(this, photo, p.quad)
                box.addView(PlentyUi.text(this, getString(R.string.s_corners_help), 0.9f, Color.WHITE).apply { gravity = Gravity.CENTER; setPadding(dp(16), dp(36), dp(16), dp(8)) })
                box.addView(editor, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f).apply { setMargins(dp(12), dp(8), dp(12), dp(8)) })
                val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(dp(16), dp(8), dp(16), dp(28)) }
                row.addView(FilesUi.button(this, getString(R.string.s_whole_photo), null, false) {
                    p.quad = ScanImage.fullQuad(photo.width, photo.height, 0f)
                    thumbs.remove(p)
                    d.dismiss()
                    draw()
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
                row.addView(FilesUi.button(this, getString(R.string.s_done), R.drawable.f_ic_tick, true) {
                    p.quad = editor.quad
                    thumbs.remove(p)
                    d.dismiss()
                    draw()
                }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply { marginStart = dp(10) })
                box.addView(row)
                d.setContentView(box)
                d.show()
            }
        }
    }

    private fun removePage() {
        if (ScanSession.pages.size <= 1) {
            onBackPressedCompat()
            return
        }
        ScanSession.pages.getOrNull(selected)?.let {
            ScanSession.pages.remove(it)
            it.photo.delete()
        }
        selected = selected.coerceAtMost(ScanSession.pages.size - 1)
        draw()
    }

    private fun cleanName() = name.text.toString().trim().ifEmpty { getString(R.string.s_default_name, "") }.replace(Regex("[\\\\/:*?\"<>|]"), "-")

    /** Writes the scan into [dir] (a PDF, or one picture per page); returns the files made. */
    private fun write(dir: File): List<File> {
        dir.mkdirs()
        val base = cleanName()
        fun free(n: String, ext: String): File {
            var f = File(dir, "$n.$ext")
            var i = 2
            while (f.exists()) f = File(dir, "$n ($i).$ext").also { i++ }
            return f
        }
        val out = ArrayList<File>()
        if (format == "pdf") {
            val f = free(base, "pdf")
            val doc = PdfDocument()
            try {
                ScanSession.pages.forEachIndexed { i, p ->
                    val bmp = ScanSession.finished(p) ?: return@forEachIndexed
                    val (pw, ph) = pageSize(bmp)
                    val page = doc.startPage(PdfDocument.PageInfo.Builder(pw, ph, i + 1).create())
                    val k = minOf(pw.toFloat() / bmp.width, ph.toFloat() / bmp.height)
                    val w = bmp.width * k
                    val h = bmp.height * k
                    page.canvas.drawColor(Color.WHITE)
                    page.canvas.drawBitmap(bmp, null, android.graphics.RectF((pw - w) / 2, (ph - h) / 2, (pw + w) / 2, (ph + h) / 2),
                        android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG))
                    doc.finishPage(page)
                    bmp.recycle()
                }
                FileOutputStream(f).use { doc.writeTo(it) }
            } finally {
                doc.close()
            }
            out.add(f)
        } else {
            ScanSession.pages.forEachIndexed { i, p ->
                val bmp = ScanSession.finished(p) ?: return@forEachIndexed
                val f = free(if (ScanSession.pages.size > 1) "$base ${i + 1}" else base, format)
                FileOutputStream(f).use { bmp.compress(if (format == "png") Bitmap.CompressFormat.PNG else Bitmap.CompressFormat.JPEG, 90, it) }
                out.add(f)
            }
        }
        return out
    }

    /** A4 or Letter (in points) turned to suit the page, or the scan's own shape for receipts and cards. */
    private fun pageSize(bmp: Bitmap): Pair<Int, Int> {
        val landscape = bmp.width > bmp.height
        val size = if (ScanSession.mode == "receipt" || ScanSession.mode == "id") "fit" else ScanSettings.pageSize(this)
        return when (size) {
            "letter" -> if (landscape) 792 to 612 else 612 to 792
            "fit" -> {
                val k = 595f / maxOf(bmp.width, bmp.height)
                maxOf(1, (bmp.width * k).toInt()) to maxOf(1, (bmp.height * k).toInt())
            }
            else -> if (landscape) 842 to 595 else 595 to 842
        }
    }

    private fun save() {
        toast(R.string.s_saving)
        val t = target
        ensureBackgroundThread {
            val problem = try {
                when (t) {
                    is Target.Folder -> {
                        val made = write(t.dir)
                        android.media.MediaScannerConnection.scanFile(this, made.map { it.absolutePath }.toTypedArray(), null, null)
                    }
                    is Target.Tree -> {
                        val tmp = File(cacheDir, "scan-out").apply { deleteRecursively(); mkdirs() }
                        val tree = DocumentFile.fromTreeUri(this, t.uri) ?: throw Exception(getString(R.string.c_pick_folder))
                        for (f in write(tmp)) {
                            val doc = tree.createFile(mimeOf(f), f.name) ?: throw Exception(f.name)
                            contentResolver.openOutputStream(doc.uri)?.use { o -> f.inputStream().use { it.copyTo(o) } }
                        }
                        tmp.deleteRecursively()
                    }
                    is Target.Cloud -> {
                        val a = Clouds.get(this, t.id) ?: throw Exception(t.label)
                        val tmp = File(cacheDir, "scan-out").apply { deleteRecursively(); mkdirs() }
                        val s = Clouds.source(this, a)
                        try {
                            val folder = s.list(s.root).firstOrNull { it.isFolder && it.name == "Scans" }?.id ?: s.makeFolder(s.root, "Scans")?.id ?: s.root
                            for (f in write(tmp)) f.inputStream().use { s.write(folder, f.name, f.length(), it) }
                        } finally {
                            s.close()
                            tmp.deleteRecursively()
                        }
                    }
                }
                null
            } catch (e: Exception) {
                e.message ?: e.javaClass.simpleName
            }
            runOnUiThread {
                if (problem != null) {
                    PlentyDialogs.show(this, getString(R.string.s_save), getString(R.string.c_open_failed, problem), getString(R.string.ok), {})
                } else {
                    toast(getString(R.string.c_saved_to, targetLabel()))
                    ScanSession.clear(this)
                    finish()
                }
            }
        }
    }

    private fun mimeOf(f: File) = when (f.extension.lowercase()) {
        "pdf" -> "application/pdf"
        "png" -> "image/png"
        else -> "image/jpeg"
    }

    private fun share() {
        toast(R.string.s_saving)
        ensureBackgroundThread {
            val tmp = File(cacheDir, "scan-share").apply { deleteRecursively(); mkdirs() }
            val made = try {
                write(tmp)
            } catch (_: Exception) {
                emptyList()
            }
            runOnUiThread {
                if (made.isEmpty()) return@runOnUiThread
                val uris = ArrayList(made.map { FileProvider.getUriForFile(this, "$packageName.provider", it) })
                val i = if (uris.size == 1) Intent(Intent.ACTION_SEND).putExtra(Intent.EXTRA_STREAM, uris[0])
                else Intent(Intent.ACTION_SEND_MULTIPLE).putParcelableArrayListExtra(Intent.EXTRA_STREAM, uris)
                i.type = mimeOf(made[0])
                i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
                startActivity(Intent.createChooser(i, cleanName()))
            }
        }
    }
}
