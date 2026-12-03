package org.plentysoftware.files.scan

import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Matrix
import androidx.exifinterface.media.ExifInterface
import java.io.File

/**
 * The pages of the scan being made, kept between the camera and the save screen. Each page is the original photo
 * (in Plenty Files' private cache, removed when the scan is saved or thrown away), the page's corners, a turn
 * and a look. The finished picture is worked out from those whenever it's needed, so every change can be undone.
 */
object ScanSession {
    class Page(val photo: File, var quad: ScanImage.Quad, var turns: Int = 0, var look: ScanImage.Look)

    val pages = ArrayList<Page>()
    var mode = "document"

    fun dir(c: Context) = File(c.cacheDir, "scan").apply { mkdirs() }

    fun clear(c: Context) {
        pages.clear()
        dir(c).listFiles()?.forEach { it.delete() }
    }

    /** Reads a photo the right way up, no bigger than [maxSide] on its long side. */
    fun load(file: File, maxSide: Int = 3000): Bitmap? {
        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(file.absolutePath, bounds)
        var sample = 1
        while (maxOf(bounds.outWidth, bounds.outHeight) / (sample * 2) >= maxSide) sample *= 2
        val bmp = BitmapFactory.decodeFile(file.absolutePath, BitmapFactory.Options().apply { inSampleSize = sample }) ?: return null
        val turn = try {
            when (ExifInterface(file.absolutePath).getAttributeInt(ExifInterface.TAG_ORIENTATION, ExifInterface.ORIENTATION_NORMAL)) {
                ExifInterface.ORIENTATION_ROTATE_90 -> 90f
                ExifInterface.ORIENTATION_ROTATE_180 -> 180f
                ExifInterface.ORIENTATION_ROTATE_270 -> 270f
                else -> 0f
            }
        } catch (_: Exception) {
            0f
        }
        if (turn == 0f) return bmp
        return Bitmap.createBitmap(bmp, 0, 0, bmp.width, bmp.height, Matrix().apply { postRotate(turn) }, true)
    }

    /** The page as it'll be saved: straightened, turned and cleaned up. */
    fun finished(p: Page, maxSide: Int = 2600): Bitmap? {
        val photo = load(p.photo) ?: return null
        val flat = ScanImage.warp(photo, p.quad, maxSide)
        return ScanImage.apply(ScanImage.rotate(flat, p.turns), p.look)
    }

    /** Adds a photo as a new page, finding its corners. */
    fun add(c: Context, photo: File, look: ScanImage.Look): Page? {
        val bmp = load(photo) ?: return null
        val page = Page(photo, ScanImage.detect(bmp), 0, look)
        pages.add(page)
        return page
    }
}
