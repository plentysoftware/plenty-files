package org.plentysoftware.files.pdf

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.pdf.PdfRenderer
import android.os.ParcelFileDescriptor
import com.tom_roush.pdfbox.android.PDFBoxResourceLoader
import com.tom_roush.pdfbox.io.MemoryUsageSetting
import com.tom_roush.pdfbox.multipdf.PDFMergerUtility
import com.tom_roush.pdfbox.pdmodel.PDDocument
import com.tom_roush.pdfbox.pdmodel.PDPage
import com.tom_roush.pdfbox.pdmodel.PDPageContentStream
import com.tom_roush.pdfbox.pdmodel.common.PDRectangle
import com.tom_roush.pdfbox.pdmodel.encryption.AccessPermission
import com.tom_roush.pdfbox.pdmodel.encryption.StandardProtectionPolicy
import com.tom_roush.pdfbox.pdmodel.font.PDFont
import com.tom_roush.pdfbox.pdmodel.font.PDType0Font
import com.tom_roush.pdfbox.pdmodel.font.PDType1Font
import com.tom_roush.pdfbox.pdmodel.graphics.blend.BlendMode
import com.tom_roush.pdfbox.pdmodel.graphics.image.JPEGFactory
import com.tom_roush.pdfbox.pdmodel.graphics.image.LosslessFactory
import com.tom_roush.pdfbox.pdmodel.graphics.state.PDExtendedGraphicsState
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDCheckBox
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDChoice
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDField
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDRadioButton
import com.tom_roush.pdfbox.pdmodel.interactive.form.PDTextField
import com.tom_roush.pdfbox.util.Matrix
import java.io.File
import java.io.FileOutputStream

/**
 * Everything that changes a PDF, done on this phone with PdfBox (nothing is uploaded anywhere). Every change reads
 * one file and writes a new one, so the file you started with is never half-written.
 */
object PdfDoc {
    @Volatile
    private var ready = false

    fun init(c: Context) {
        if (ready) return
        PDFBoxResourceLoader.init(c.applicationContext)
        ready = true
    }

    private fun mem() = MemoryUsageSetting.setupMixed(32L * 1024 * 1024)

    fun load(c: Context, file: File, password: String? = null): PDDocument {
        init(c)
        return if (password == null) PDDocument.load(file, mem()) else PDDocument.load(file, password, mem())
    }

    /** True if [file] needs a password to open. */
    fun needsPassword(c: Context, file: File): Boolean = try {
        load(c, file).close()
        false
    } catch (e: com.tom_roush.pdfbox.pdmodel.encryption.InvalidPasswordException) {
        true
    } catch (_: Exception) {
        false
    }

    /** Writes an unlocked copy of [file] to [out]; false if the password is wrong. */
    fun unlock(c: Context, file: File, password: String, out: File): Boolean = try {
        load(c, file, password).use { d ->
            d.isAllSecurityToBeRemoved = true
            d.save(out)
        }
        true
    } catch (_: com.tom_roush.pdfbox.pdmodel.encryption.InvalidPasswordException) {
        false
    }

    // ------------------------------------------------------------------ the text in a PDF

    /** The text on page [index] (from 0), as PDF text; empty for a page that's only a picture (a scan). */
    fun pageText(c: Context, file: File, index: Int): String = load(c, file).use { d ->
        if (index !in 0 until d.numberOfPages) return ""
        com.tom_roush.pdfbox.text.PDFTextStripper().apply {
            startPage = index + 1
            endPage = index + 1
            sortByPosition = true
        }.getText(d).trim()
    }

    /** Every page's text, at most [maxChars] in all (for search inside documents). */
    fun allText(c: Context, file: File, maxChars: Int): String = load(c, file).use { d ->
        val strip = com.tom_roush.pdfbox.text.PDFTextStripper().apply { sortByPosition = true }
        val sb = StringBuilder()
        for (i in 1..d.numberOfPages) {
            strip.startPage = i
            strip.endPage = i
            sb.append(strip.getText(d)).append('\n')
            if (sb.length >= maxChars) break
        }
        if (sb.length > maxChars) sb.setLength(maxChars)
        sb.toString()
    }

    data class Hit(val page: Int, val snippet: String)

    /** Where [query] appears (any case), page by page, with a bit of the text around it. */
    fun find(c: Context, file: File, query: String): List<Hit> = load(c, file).use { d ->
        val strip = com.tom_roush.pdfbox.text.PDFTextStripper().apply { sortByPosition = true }
        val hits = ArrayList<Hit>()
        for (i in 1..d.numberOfPages) {
            strip.startPage = i
            strip.endPage = i
            hits.addAll(snippets(strip.getText(d), query).map { Hit(i - 1, it) })
            if (hits.size >= 200) break
        }
        hits
    }

    /** Bits of [text] around each place [query] is found (whitespace tidied), for showing a search result. */
    fun snippets(text: String, query: String, around: Int = 40, max: Int = 20): List<String> {
        val flat = text.replace(Regex("\\s+"), " ")
        val out = ArrayList<String>()
        var from = 0
        while (out.size < max) {
            val at = flat.indexOf(query, from, ignoreCase = true)
            if (at < 0) break
            val a = (at - around).coerceAtLeast(0)
            val b = (at + query.length + around).coerceAtMost(flat.length)
            out.add((if (a > 0) "…" else "") + flat.substring(a, b).trim() + (if (b < flat.length) "…" else ""))
            from = at + query.length
        }
        return out
    }

    // ------------------------------------------------------------------ marks drawn onto a page

    /** Something drawn on a page. Positions are fractions (0–1) of the page as it's shown, top-left first. */
    sealed class Mark {
        class Ink(val points: List<Pair<Float, Float>>, val colour: Int, val width: Float) : Mark()
        class Highlight(val left: Float, val top: Float, val right: Float, val bottom: Float, val colour: Int) : Mark()
        class Text(var x: Float, var y: Float, val text: String, val size: Float, val colour: Int) : Mark()
        class Picture(var x: Float, var y: Float, var w: Float, val bitmap: Bitmap) : Mark() {
            val h get() = w * bitmap.height / bitmap.width
        }
    }

    /** The page's shown size in points (after its rotation) and a mapping from shown points to PDF space. */
    private class Frame(page: PDPage) {
        val box: PDRectangle = page.cropBox
        val rot = ((page.rotation % 360) + 360) % 360
        val w = box.width
        val h = box.height
        val shownW = if (rot % 180 == 0) w else h
        val shownH = if (rot % 180 == 0) h else w

        /** Shown point (top-left origin, points) → PDF user space. */
        fun map(dx: Float, dy: Float): Pair<Float, Float> {
            val (x, y) = when (rot) {
                90 -> dy to dx
                180 -> (w - dx) to dy
                270 -> (w - dy) to (h - dx)
                else -> dx to (h - dy)
            }
            return (x + box.lowerLeftX) to (y + box.lowerLeftY)
        }

        val angle get() = Math.toRadians(rot.toDouble())
    }

    fun shownSize(c: Context, file: File, index: Int): Pair<Float, Float> = load(c, file).use { d ->
        val f = Frame(d.getPage(index))
        f.shownW to f.shownH
    }

    private fun rgb(colour: Int) = floatArrayOf(Color.red(colour) / 255f, Color.green(colour) / 255f, Color.blue(colour) / 255f)

    private fun font(d: PDDocument): PDFont {
        for (path in listOf("/system/fonts/Roboto-Regular.ttf", "/system/fonts/NotoSans-Regular.ttf", "/system/fonts/DroidSans.ttf")) {
            val f = File(path)
            if (f.canRead()) try {
                return f.inputStream().use { PDType0Font.load(d, it, true) }
            } catch (_: Exception) {
            }
        }
        return PDType1Font.HELVETICA
    }

    /** Draws [marks] onto page [index] of [src] and writes the result to [out]. */
    fun drawMarks(c: Context, src: File, index: Int, marks: List<Mark>, out: File) {
        load(c, src).use { d ->
            val page = d.getPage(index)
            val f = Frame(page)
            PDPageContentStream(d, page, PDPageContentStream.AppendMode.APPEND, true, true).use { cs ->
                for (m in marks) {
                    cs.saveGraphicsState()
                    when (m) {
                        is Mark.Ink -> if (m.points.size > 1) {
                            val col = rgb(m.colour)
                            cs.setStrokingColor(col[0], col[1], col[2])
                            cs.setLineWidth(m.width * f.shownW)
                            cs.setLineCapStyle(1)
                            cs.setLineJoinStyle(1)
                            m.points.forEachIndexed { i, (px, py) ->
                                val (x, y) = f.map(px * f.shownW, py * f.shownH)
                                if (i == 0) cs.moveTo(x, y) else cs.lineTo(x, y)
                            }
                            cs.stroke()
                        }
                        is Mark.Highlight -> {
                            val gs = PDExtendedGraphicsState().apply {
                                nonStrokingAlphaConstant = 0.4f
                                blendMode = BlendMode.MULTIPLY
                            }
                            cs.setGraphicsStateParameters(gs)
                            val col = rgb(m.colour)
                            cs.setNonStrokingColor(col[0], col[1], col[2])
                            val (x1, y1) = f.map(m.left * f.shownW, m.top * f.shownH)
                            val (x2, y2) = f.map(m.right * f.shownW, m.bottom * f.shownH)
                            cs.addRect(minOf(x1, x2), minOf(y1, y2), Math.abs(x2 - x1), Math.abs(y2 - y1))
                            cs.fill()
                        }
                        is Mark.Text -> {
                            val pdFont = font(d)
                            val size = m.size * f.shownW
                            val col = rgb(m.colour)
                            cs.setNonStrokingColor(col[0], col[1], col[2])
                            val lines = m.text.split('\n')
                            lines.forEachIndexed { i, line ->
                                // baseline of each line, measured down from the top of the box
                                val (x, y) = f.map(m.x * f.shownW, m.y * f.shownH + size * (0.85f + i * 1.2f))
                                cs.beginText()
                                cs.setFont(pdFont, size)
                                cs.setTextMatrix(Matrix.getRotateInstance(f.angle, x, y))
                                cs.showText(safe(pdFont, line))
                                cs.endText()
                            }
                        }
                        is Mark.Picture -> {
                            val img = LosslessFactory.createFromImage(d, m.bitmap)
                            val w = m.w * f.shownW
                            val h = m.h * f.shownW
                            // the picture's bottom-left corner as shown
                            val (x, y) = f.map(m.x * f.shownW, m.y * f.shownH + h)
                            val mtx = Matrix.getRotateInstance(f.angle, x, y)
                            mtx.concatenate(Matrix.getScaleInstance(w, h))
                            cs.drawImage(img, mtx)
                        }
                    }
                    cs.restoreGraphicsState()
                }
            }
            d.save(out)
        }
    }

    /** Leaves out characters the font can't draw, rather than failing the whole save. */
    private fun safe(font: PDFont, text: String): String {
        val sb = StringBuilder()
        var i = 0
        while (i < text.length) {
            val cp = text.codePointAt(i)
            val s = String(Character.toChars(cp))
            try {
                font.encode(s)
                sb.append(s)
            } catch (_: Exception) {
                sb.append('?')
            }
            i += Character.charCount(cp)
        }
        return sb.toString()
    }

    // ------------------------------------------------------------------ forms

    class Field(val name: String, val label: String, val kind: String, val value: String, val options: List<String>, val readOnly: Boolean)

    fun fields(c: Context, file: File): List<Field> = load(c, file).use { d ->
        val form = d.documentCatalog.acroForm ?: return@use emptyList()
        form.fieldTree.mapNotNull { f -> describe(f) }
    }

    private fun describe(f: PDField): Field? {
        val label = f.alternateFieldName?.takeIf { it.isNotBlank() } ?: f.partialName ?: f.fullyQualifiedName ?: return null
        val name = f.fullyQualifiedName ?: return null
        return when (f) {
            is PDTextField -> Field(name, label, "text", f.value ?: "", emptyList(), f.isReadOnly)
            is PDCheckBox -> Field(name, label, "check", if (f.isChecked) "yes" else "", emptyList(), f.isReadOnly)
            is PDRadioButton -> Field(name, label, "choice", f.value ?: "", f.exportValues.ifEmpty { f.onValues.toList() }, f.isReadOnly)
            is PDChoice -> Field(name, label, "choice", f.value.firstOrNull() ?: "", f.optionsDisplayValues.ifEmpty { f.options }, f.isReadOnly)
            else -> null
        }
    }

    /** Fills the form fields named in [values] and writes the result to [out]. [flatten] makes them part of the page. */
    fun fill(c: Context, src: File, values: Map<String, String>, flatten: Boolean, out: File) {
        load(c, src).use { d ->
            val form = d.documentCatalog.acroForm ?: return@use d.save(out)
            for ((name, v) in values) {
                val f = form.getField(name) ?: continue
                if (f.isReadOnly) continue
                try {
                    when (f) {
                        is PDCheckBox -> if (v.isNotEmpty()) f.check() else f.unCheck()
                        is PDChoice -> {
                            val shown = f.optionsDisplayValues
                            val i = shown.indexOf(v)
                            f.setValue(if (i >= 0 && i < f.optionsExportValues.size) f.optionsExportValues[i] else v)
                        }
                        else -> f.setValue(v)
                    }
                } catch (_: Exception) {
                    // a field that won't take this value is left as it was
                }
            }
            if (flatten) try {
                form.flatten()
            } catch (_: Exception) {
            }
            d.save(out)
        }
    }

    // ------------------------------------------------------------------ pages

    /** One page in a new order: which page it was, and how far to turn it (degrees). */
    class Pick(val from: Int, val turn: Int)

    /** Writes [src] with its pages picked, ordered and turned as [picks] says (each page at most once). */
    fun arrange(c: Context, src: File, picks: List<Pick>, out: File) {
        load(c, src).use { d ->
            val tree = d.pages
            val all = (0 until tree.count).map { tree.get(it) }
            val chosen = picks.distinctBy { it.from }.filter { it.from in all.indices }.map { p ->
                all[p.from].also { it.rotation = (((it.rotation + p.turn) % 360) + 360) % 360 }
            }
            if (chosen.isEmpty()) throw IllegalArgumentException("no pages")
            while (tree.count > 0) tree.remove(0)
            chosen.forEach { tree.add(it) }
            d.save(out)
        }
    }

    fun pageCount(c: Context, file: File): Int = load(c, file).use { it.numberOfPages }

    /** Puts [others] after [src], in order, and writes the result to [out]. */
    fun merge(c: Context, src: File, others: List<File>, out: File) {
        load(c, src).use { d ->
            val m = PDFMergerUtility()
            for (o in others) load(c, o).use { m.appendDocument(d, it) }
            d.save(out)
        }
    }

    /** Writes pages [first]..[last] (from 0) of [src] to [out]. */
    fun extract(c: Context, src: File, first: Int, last: Int, out: File) =
        arrange(c, src, (first..last).map { Pick(it, 0) }, out)

    /** Locks [src] with [password] (AES-256) and writes it to [out]. */
    fun protect(c: Context, src: File, password: String, out: File) {
        load(c, src).use { d ->
            val policy = StandardProtectionPolicy(password, password, AccessPermission())
            policy.encryptionKeyLength = 256
            d.protect(policy)
            d.save(out)
        }
    }

    // ------------------------------------------------------------------ rendering (Android's own renderer)

    fun <T> render(file: File, block: (PdfRenderer) -> T): T =
        ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).use { fd -> PdfRenderer(fd).use(block) }

    fun pageBitmap(r: PdfRenderer, index: Int, widthPx: Int): Bitmap = r.openPage(index).use { p ->
        val w = widthPx.coerceIn(16, 4096)
        val h = (w.toLong() * p.height / p.width.coerceAtLeast(1)).toInt().coerceIn(16, 6000)
        val bmp = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
        bmp.eraseColor(Color.WHITE)
        p.render(bmp, null, null, PdfRenderer.Page.RENDER_MODE_FOR_DISPLAY)
        bmp
    }

    /** A smaller copy: every page redrawn as a picture at [dpi] with JPEG [quality]. Text can't be selected after. */
    fun shrink(c: Context, src: File, dpi: Int, quality: Float, out: File, progress: (Int, Int) -> Unit) {
        init(c)
        PDDocument().use { d ->
            render(src) { r ->
                for (i in 0 until r.pageCount) {
                    progress(i, r.pageCount)
                    val (wPt, hPt) = r.openPage(i).use { it.width.toFloat() to it.height.toFloat() }
                    val bmp = pageBitmap(r, i, (wPt / 72f * dpi).toInt())
                    val page = PDPage(PDRectangle(wPt, hPt))
                    d.addPage(page)
                    val img = JPEGFactory.createFromImage(d, bmp, quality)
                    PDPageContentStream(d, page).use { it.drawImage(img, 0f, 0f, wPt, hPt) }
                    bmp.recycle()
                }
            }
            d.save(out)
        }
    }

    /** Saves each page as a PNG in [dir]; returns the files. */
    fun toImages(src: File, dir: File, base: String, dpi: Int = 150): List<File> {
        dir.mkdirs()
        val made = ArrayList<File>()
        render(src) { r ->
            for (i in 0 until r.pageCount) {
                val wPt = r.openPage(i).use { it.width }
                val bmp = pageBitmap(r, i, (wPt / 72f * dpi).toInt())
                val f = File(dir, "$base ${i + 1}.png")
                FileOutputStream(f).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
                bmp.recycle()
                made.add(f)
            }
        }
        return made
    }
}
