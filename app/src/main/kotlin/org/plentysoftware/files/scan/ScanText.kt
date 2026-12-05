package org.plentysoftware.files.scan

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Rect
import com.googlecode.tesseract.android.TessBaseAPI
import java.io.File

/**
 * Reads the words in a picture (a scanned page, a photo of a document), on this phone, with Tesseract and its
 * small English model shipped inside the app (about 4 MB). Nothing is sent anywhere.
 *
 * Scans saved as PDF get the words as an invisible layer over the picture, so you can select, copy and search
 * them in any PDF app. The PDF viewer uses it for "Select text" on a page that's only a picture.
 */
object ScanText {
    data class Word(val text: String, val box: Rect)
    data class Result(val text: String, val words: List<Word>)

    private val lock = Any()

    /** Copies the model out of the app once; returns the folder Tesseract wants (the one holding "tessdata"). */
    private fun dataDir(c: Context): File? {
        val root = File(c.filesDir, "tess")
        val model = File(root, "tessdata/eng.traineddata")
        if (model.length() > 0) return root
        return try {
            model.parentFile?.mkdirs()
            val tmp = File(model.parentFile, "eng.traineddata.part")
            c.assets.open("tessdata/eng.traineddata").use { i -> tmp.outputStream().use { i.copyTo(it) } }
            tmp.renameTo(model)
            root
        } catch (_: Exception) {
            null
        }
    }

    /** The words in [bitmap]; an empty result if nothing could be read. Slow (a second or two): not on the main thread. */
    fun read(c: Context, bitmap: Bitmap): Result = synchronized(lock) {
        val dir = dataDir(c) ?: return Result("", emptyList())
        val api = TessBaseAPI()
        try {
            if (!api.init(dir.absolutePath, "eng")) return Result("", emptyList())
            api.pageSegMode = TessBaseAPI.PageSegMode.PSM_AUTO
            // Tesseract works best on pages about 2,500 px across; much bigger only takes longer
            val big = maxOf(bitmap.width, bitmap.height)
            val pic = if (big > 3200) Bitmap.createScaledBitmap(bitmap, bitmap.width * 3200 / big, bitmap.height * 3200 / big, true) else bitmap
            val k = bitmap.width.toFloat() / pic.width
            api.setImage(pic)
            val text = api.utF8Text ?: ""
            val words = ArrayList<Word>()
            val it = api.resultIterator
            if (it != null) {
                try {
                    it.begin()
                    do {
                        val w = it.getUTF8Text(TessBaseAPI.PageIteratorLevel.RIL_WORD)?.trim() ?: continue
                        if (w.isEmpty() || it.confidence(TessBaseAPI.PageIteratorLevel.RIL_WORD) < 30f) continue
                        val r = it.getBoundingRect(TessBaseAPI.PageIteratorLevel.RIL_WORD)
                        words.add(Word(w, Rect((r.left * k).toInt(), (r.top * k).toInt(), (r.right * k).toInt(), (r.bottom * k).toInt())))
                    } while (it.next(TessBaseAPI.PageIteratorLevel.RIL_WORD))
                } finally {
                    it.delete()
                }
            }
            if (pic !== bitmap) pic.recycle()
            Result(tidy(text), words)
        } catch (_: Throwable) {
            Result("", emptyList())
        } finally {
            api.recycle()
        }
    }

    /** Joins lines that were only broken by the page's width, keeps real paragraph breaks. */
    fun tidy(text: String): String = text
        .replace("\r", "")
        .replace(Regex("[ \t]+"), " ")
        .replace(Regex("\n{3,}"), "\n\n")
        .trim()
}
