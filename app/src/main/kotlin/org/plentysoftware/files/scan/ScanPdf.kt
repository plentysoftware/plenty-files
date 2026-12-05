package org.plentysoftware.files.scan

import android.content.Context
import android.graphics.Bitmap
import com.tom_roush.pdfbox.pdmodel.PDDocument
import com.tom_roush.pdfbox.pdmodel.PDPage
import com.tom_roush.pdfbox.pdmodel.PDPageContentStream
import com.tom_roush.pdfbox.pdmodel.common.PDRectangle
import com.tom_roush.pdfbox.pdmodel.font.PDFont
import com.tom_roush.pdfbox.pdmodel.font.PDType1Font
import com.tom_roush.pdfbox.pdmodel.graphics.image.JPEGFactory
import com.tom_roush.pdfbox.pdmodel.graphics.image.LosslessFactory
import com.tom_roush.pdfbox.pdmodel.graphics.state.RenderingMode
import org.plentysoftware.files.pdf.PdfDoc
import java.io.File

/**
 * Writes scanned pages into a PDF. With [selectable] on, each page's words are read on this phone and laid over
 * the picture as invisible text in the same places, so you can select, copy and search them in any PDF app
 * (what's called a "searchable PDF"). The picture is exactly as you scanned it.
 */
object ScanPdf {
    class Page(val bitmap: Bitmap, val widthPt: Int, val heightPt: Int, val blackAndWhite: Boolean)

    fun write(c: Context, pages: List<() -> Page?>, out: File, selectable: Boolean, progress: (Int) -> Unit = {}) {
        PdfDoc.init(c)
        PDDocument().use { doc ->
            val font: PDFont = PDType1Font.HELVETICA
            pages.forEachIndexed { i, make ->
                progress(i)
                val p = make() ?: return@forEachIndexed
                val bmp = p.bitmap
                val page = PDPage(PDRectangle(p.widthPt.toFloat(), p.heightPt.toFloat()))
                doc.addPage(page)
                val k = minOf(p.widthPt.toFloat() / bmp.width, p.heightPt.toFloat() / bmp.height)
                val w = bmp.width * k
                val h = bmp.height * k
                val ox = (p.widthPt - w) / 2
                val oy = (p.heightPt - h) / 2
                // black and white pages stay sharp and small without JPEG smudges; the rest are JPEG
                val image = if (p.blackAndWhite) LosslessFactory.createFromImage(doc, bmp) else JPEGFactory.createFromImage(doc, bmp, 0.85f)
                val words = if (selectable) ScanText.read(c, bmp).words else emptyList()
                PDPageContentStream(doc, page).use { cs ->
                    cs.drawImage(image, ox, oy, w, h)
                    if (words.isNotEmpty()) {
                        cs.beginText()
                        cs.setRenderingMode(RenderingMode.NEITHER)
                        for (word in words) {
                            val text = safe(font, word.text)
                            if (text.isBlank()) continue
                            val boxW = word.box.width() * k
                            val boxH = word.box.height() * k
                            if (boxW <= 0f || boxH <= 0f) continue
                            val size = (boxH * 0.92f).coerceIn(1f, 200f)
                            val natural = try {
                                font.getStringWidth(text) / 1000f * size
                            } catch (_: Exception) {
                                continue
                            }
                            if (natural <= 0f) continue
                            cs.setFont(font, size)
                            // stretch each word to cover exactly the word in the picture, so selecting lines up
                            cs.setHorizontalScaling((boxW / natural * 100f).coerceIn(10f, 1000f))
                            cs.setTextMatrix(com.tom_roush.pdfbox.util.Matrix.getTranslateInstance(ox + word.box.left * k, p.heightPt - (oy + word.box.bottom * k) + boxH * 0.18f))
                            cs.showText(text)
                        }
                        cs.endText()
                    }
                }
                bmp.recycle()
            }
            doc.save(out)
        }
    }

    /** Only the letters the built-in PDF font can write (it covers English and most of Western Europe). */
    private fun safe(font: PDFont, text: String): String {
        val sb = StringBuilder()
        for (ch in text) {
            try {
                font.encode(ch.toString())
                sb.append(ch)
            } catch (_: Exception) {
                sb.append('?')
            }
        }
        return sb.toString()
    }
}
