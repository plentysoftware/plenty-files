package org.plentysoftware.files.scan

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import org.plentysoftware.ui.PlentyUi
import kotlin.math.hypot

/**
 * The photo with the page's four corners on it, each one draggable. A magnified circle shows what's under your
 * finger so the corner can be put exactly on the page's edge. Corners are in the photo's pixels.
 */
@SuppressLint("ViewConstructor")
class CornerView(context: Context, private val photo: Bitmap, start: ScanImage.Quad) : View(context) {
    var quad: ScanImage.Quad = start
        private set

    private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = PlentyUi.dp(context, 3).toFloat(); color = 0xFF4CB277.toInt() }
    private val shade = Paint().apply { color = 0x66000000 }
    private val dot = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
    private val ring = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = PlentyUi.dp(context, 3).toFloat(); color = 0xFF4CB277.toInt() }
    private var dragging = -1
    private val dst = RectF()

    init {
        contentDescription = context.getString(org.plentysoftware.files.R.string.s_corners_help)
    }

    private fun fit() {
        val k = minOf(width.toFloat() / photo.width, height.toFloat() / photo.height)
        val w = photo.width * k
        val h = photo.height * k
        dst.set((width - w) / 2, (height - h) / 2, (width + w) / 2, (height + h) / 2)
    }

    private fun k() = dst.width() / photo.width
    private fun toView(p: ScanImage.Pt) = (dst.left + p.x * k()) to (dst.top + p.y * k())

    override fun onDraw(canvas: Canvas) {
        fit()
        canvas.drawBitmap(photo, null, dst, null)
        val pts = quad.p.map { toView(it) }
        val path = Path().apply {
            moveTo(pts[0].first, pts[0].second)
            for (i in 1 until 4) lineTo(pts[i].first, pts[i].second)
            close()
        }
        // dim what's outside the page
        canvas.save()
        canvas.clipOutPath(path)
        canvas.drawRect(dst, shade)
        canvas.restore()
        canvas.drawPath(path, line)
        val r = PlentyUi.dp(context, 11).toFloat()
        pts.forEach { (x, y) ->
            canvas.drawCircle(x, y, r, dot)
            canvas.drawCircle(x, y, r, ring)
        }
        if (dragging >= 0) {
            // magnifier above the finger
            val (x, y) = pts[dragging]
            val mr = PlentyUi.dp(context, 48).toFloat()
            val cy = (y - mr * 1.8f).coerceAtLeast(mr)
            val zoom = 2.5f
            canvas.save()
            val clip = Path().apply { addCircle(x, cy, mr, Path.Direction.CW) }
            canvas.clipPath(clip)
            canvas.translate(x - (x - dst.left) * zoom, cy - (y - dst.top) * zoom)
            canvas.scale(zoom * k(), zoom * k())
            canvas.drawBitmap(photo, 0f, 0f, null)
            canvas.restore()
            canvas.drawCircle(x, cy, mr, ring)
            canvas.drawCircle(x, cy, PlentyUi.dp(context, 3).toFloat(), ring)
        }
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        val pts = quad.p.map { toView(it) }
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                val near = pts.withIndex().minByOrNull { (_, p) -> hypot(p.first - e.x, p.second - e.y) } ?: return false
                dragging = if (hypot(near.value.first - e.x, near.value.second - e.y) < PlentyUi.dp(context, 48)) near.index else -1
                parent?.requestDisallowInterceptTouchEvent(dragging >= 0)
                invalidate()
                return dragging >= 0
            }
            MotionEvent.ACTION_MOVE -> if (dragging >= 0) {
                val x = ((e.x - dst.left) / k()).coerceIn(0f, photo.width.toFloat())
                val y = ((e.y - dst.top) / k()).coerceIn(0f, photo.height.toFloat())
                quad = ScanImage.Quad(quad.p.toMutableList().also { it[dragging] = ScanImage.Pt(x, y) })
                invalidate()
                return true
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                dragging = -1
                invalidate()
                return true
            }
        }
        return super.onTouchEvent(e)
    }
}
