package org.plentysoftware.files.pdf

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import org.plentysoftware.files.pdf.PdfDoc.Mark
import kotlin.math.abs
import kotlin.math.hypot

/**
 * The see-through layer over a page where you draw, highlight, place text and signatures. Everything is kept in
 * fractions of the page, so it lands in the same place in the PDF whatever size the page is shown at.
 */
@SuppressLint("ViewConstructor")
class MarkView(context: Context, private val listener: Listener) : View(context) {
    interface Listener {
        fun placeText(x: Float, y: Float)
        fun placeSignature(x: Float, y: Float)
        fun editText(mark: Mark.Text)
        fun changed()
    }

    var tool = PdfMarkActivity.DRAW
    var colour = Color.BLACK
    var thickness = 0.004f

    val marks = ArrayList<Mark>()
    private val undone = ArrayList<Mark>()

    private val ink = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val fill = Paint(Paint.ANTI_ALIAS_FLAG)
    private val words = Paint(Paint.ANTI_ALIAS_FLAG)
    private val outline = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = resources.displayMetrics.density * 1.5f
        pathEffect = android.graphics.DashPathEffect(floatArrayOf(10f, 8f), 0f)
        color = 0xFF1E6B47.toInt()
    }
    private val handlePaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = 0xFF1E6B47.toInt() }

    private var stroke: ArrayList<Pair<Float, Float>>? = null
    private var box: FloatArray? = null
    private var dragging: Mark? = null
    private var resizing = false
    private var selected: Mark? = null
    private var downX = 0f
    private var downY = 0f
    private var lastX = 0f
    private var lastY = 0f
    private var moved = false

    private val handleR get() = resources.displayMetrics.density * 14f

    fun undo(): Boolean {
        val m = marks.removeLastOrNull() ?: return false
        undone.add(m)
        if (selected === m) selected = null
        invalidate()
        listener.changed()
        return true
    }

    fun add(m: Mark) {
        marks.add(m)
        undone.clear()
        selected = if (m is Mark.Text || m is Mark.Picture) m else null
        invalidate()
        listener.changed()
    }

    fun remove(m: Mark) {
        marks.remove(m)
        if (selected === m) selected = null
        invalidate()
        listener.changed()
    }

    fun replace(old: Mark, new: Mark) {
        val i = marks.indexOf(old)
        if (i < 0) return add(new)
        marks[i] = new
        selected = new
        invalidate()
        listener.changed()
    }

    private fun textBounds(m: Mark.Text): RectF {
        words.textSize = m.size * width
        val lines = m.text.split('\n')
        val w = lines.maxOf { words.measureText(it) }
        val h = m.size * width * (0.25f + lines.size * 1.2f)
        val x = m.x * width
        val y = m.y * height
        return RectF(x, y, x + w, y + h)
    }

    private fun pictureBounds(m: Mark.Picture): RectF {
        val x = m.x * width
        val y = m.y * height
        return RectF(x, y, x + m.w * width, y + m.h * width)
    }

    private fun bounds(m: Mark): RectF? = when (m) {
        is Mark.Text -> textBounds(m)
        is Mark.Picture -> pictureBounds(m)
        else -> null
    }

    private fun hit(x: Float, y: Float): Mark? {
        val slop = resources.displayMetrics.density * 8
        for (m in marks.asReversed()) {
            val b = bounds(m) ?: continue
            if (RectF(b.left - slop, b.top - slop, b.right + slop, b.bottom + slop).contains(x, y)) return m
        }
        return null
    }

    private fun onHandle(x: Float, y: Float): Boolean {
        val m = selected as? Mark.Picture ?: return false
        val b = pictureBounds(m)
        return hypot(x - b.right, y - b.bottom) < handleR * 1.6f
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (width == 0 || height == 0) return false
        val x = e.x.coerceIn(0f, width.toFloat())
        val y = e.y.coerceIn(0f, height.toFloat())
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                downX = x; downY = y; lastX = x; lastY = y
                moved = false
                parent?.requestDisallowInterceptTouchEvent(false)
                if (onHandle(x, y)) {
                    resizing = true
                    dragging = selected
                    return true
                }
                val target = hit(x, y)
                if (target != null) {
                    dragging = target
                    selected = target
                    invalidate()
                    return true
                }
                selected = null
                when (tool) {
                    PdfMarkActivity.DRAW -> stroke = arrayListOf(x / width to y / height)
                    PdfMarkActivity.HIGHLIGHT -> box = floatArrayOf(x, y, x, y)
                }
                invalidate()
            }
            MotionEvent.ACTION_MOVE -> {
                if (abs(x - downX) > 6 || abs(y - downY) > 6) moved = true
                val d = dragging
                if (d != null) {
                    if (resizing && d is Mark.Picture) {
                        val b = pictureBounds(d)
                        d.w = ((x - b.left) / width).coerceIn(0.05f, 1f)
                    } else when (d) {
                        is Mark.Text -> {
                            d.x = (d.x + (x - lastX) / width).coerceIn(0f, 0.98f)
                            d.y = (d.y + (y - lastY) / height).coerceIn(0f, 0.98f)
                        }
                        is Mark.Picture -> {
                            d.x = (d.x + (x - lastX) / width).coerceIn(-0.2f, 0.98f)
                            d.y = (d.y + (y - lastY) / height).coerceIn(-0.1f, 0.98f)
                        }
                        else -> {}
                    }
                } else {
                    stroke?.add(x / width to y / height)
                    box?.let { it[2] = x; it[3] = y }
                }
                lastX = x; lastY = y
                invalidate()
            }
            MotionEvent.ACTION_UP -> {
                val d = dragging
                dragging = null
                if (d != null) {
                    if (resizing || moved) listener.changed()
                    else if (d is Mark.Text) listener.editText(d)
                    resizing = false
                    invalidate()
                    return true
                }
                stroke?.let { s ->
                    stroke = null
                    if (s.size == 1) s.add(s[0].first + 0.0005f to s[0].second)
                    add(Mark.Ink(simplify(s), colour, thickness))
                }
                box?.let { b ->
                    box = null
                    if (abs(b[2] - b[0]) > 8 && abs(b[3] - b[1]) > 4) {
                        add(Mark.Highlight(minOf(b[0], b[2]) / width, minOf(b[1], b[3]) / height, maxOf(b[0], b[2]) / width, maxOf(b[1], b[3]) / height, colour))
                    }
                }
                if (!moved) when (tool) {
                    PdfMarkActivity.TEXT -> listener.placeText(x / width, y / height)
                    PdfMarkActivity.SIGN -> listener.placeSignature(x / width, y / height)
                }
                invalidate()
            }
            MotionEvent.ACTION_CANCEL -> {
                // a second finger arrived: that's zooming, not drawing
                stroke = null
                box = null
                dragging = null
                resizing = false
                invalidate()
            }
        }
        return true
    }

    /** Drops points too close together to matter, which keeps the PDF small. */
    private fun simplify(points: List<Pair<Float, Float>>): List<Pair<Float, Float>> {
        if (points.size < 3) return points
        val out = arrayListOf(points[0])
        val min = 0.0015f
        for (p in points.drop(1)) {
            val l = out.last()
            if (hypot(p.first - l.first, p.second - l.second) >= min) out.add(p)
        }
        if (out.last() != points.last()) out.add(points.last())
        return out
    }

    override fun onDraw(canvas: Canvas) {
        for (m in marks) drawMark(canvas, m)
        stroke?.let { drawMark(canvas, Mark.Ink(it, colour, thickness)) }
        box?.let { b ->
            fill.color = colour
            fill.alpha = 100
            canvas.drawRect(minOf(b[0], b[2]), minOf(b[1], b[3]), maxOf(b[0], b[2]), maxOf(b[1], b[3]), fill)
        }
        selected?.let { s ->
            val b = bounds(s) ?: return@let
            val pad = resources.displayMetrics.density * 4
            canvas.drawRect(b.left - pad, b.top - pad, b.right + pad, b.bottom + pad, outline)
            if (s is Mark.Picture) canvas.drawCircle(b.right, b.bottom, handleR, handlePaint)
        }
    }

    private fun drawMark(canvas: Canvas, m: Mark) {
        val w = width.toFloat()
        val h = height.toFloat()
        when (m) {
            is Mark.Ink -> {
                ink.color = m.colour
                ink.strokeWidth = m.width * w
                val path = Path()
                m.points.forEachIndexed { i, (px, py) -> if (i == 0) path.moveTo(px * w, py * h) else path.lineTo(px * w, py * h) }
                canvas.drawPath(path, ink)
            }
            is Mark.Highlight -> {
                fill.color = m.colour
                fill.alpha = 102
                fill.xfermode = PorterDuffXfermode(PorterDuff.Mode.MULTIPLY)
                canvas.drawRect(m.left * w, m.top * h, m.right * w, m.bottom * h, fill)
                fill.xfermode = null
            }
            is Mark.Text -> {
                words.color = m.colour
                words.textSize = m.size * w
                m.text.split('\n').forEachIndexed { i, line ->
                    canvas.drawText(line, m.x * w, m.y * h + m.size * w * (0.85f + i * 1.2f), words)
                }
            }
            is Mark.Picture -> canvas.drawBitmap(m.bitmap, null, pictureBounds(m), null)
        }
    }
}
