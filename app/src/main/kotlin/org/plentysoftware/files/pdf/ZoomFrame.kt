package org.plentysoftware.files.pdf

import android.content.Context
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import android.widget.FrameLayout

/**
 * Holds the page: one finger goes through to the page (to draw), two fingers zoom and move it. Double-tap with
 * two fingers isn't needed: zooming back out below 1× snaps it back to fit.
 */
class ZoomFrame(context: Context) : FrameLayout(context) {
    var content: View? = null
    private var scale = 1f
    private var tx = 0f
    private var ty = 0f
    private var lastX = 0f
    private var lastY = 0f
    private var twoFinger = false

    private val scaler = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(d: ScaleGestureDetector): Boolean {
            val v = content ?: return false
            val next = (scale * d.scaleFactor).coerceIn(1f, 5f)
            val f = next / scale
            // keep the point between your fingers still
            val px = d.focusX - v.left
            val py = d.focusY - v.top
            tx = px - (px - tx) * f
            ty = py - (py - ty) * f
            scale = next
            apply()
            return true
        }
    })

    private fun apply() {
        val v = content ?: return
        if (scale <= 1.001f) {
            scale = 1f; tx = 0f; ty = 0f
        }
        val maxX = v.width * (scale - 1)
        val maxY = v.height * (scale - 1)
        tx = tx.coerceIn(-maxX, 0f)
        ty = ty.coerceIn(-maxY, 0f)
        v.pivotX = 0f
        v.pivotY = 0f
        v.scaleX = scale
        v.scaleY = scale
        v.translationX = tx
        v.translationY = ty
    }

    override fun onInterceptTouchEvent(e: MotionEvent): Boolean {
        if (e.pointerCount >= 2) {
            twoFinger = true
            lastX = mid(e, true)
            lastY = mid(e, false)
            return true
        }
        return false
    }

    private fun mid(e: MotionEvent, x: Boolean): Float {
        var s = 0f
        for (i in 0 until e.pointerCount) s += if (x) e.getX(i) else e.getY(i)
        return s / e.pointerCount
    }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        scaler.onTouchEvent(e)
        if (e.pointerCount >= 2 && e.actionMasked == MotionEvent.ACTION_MOVE) {
            val mx = mid(e, true)
            val my = mid(e, false)
            tx += mx - lastX
            ty += my - lastY
            lastX = mx
            lastY = my
            apply()
        } else if (e.actionMasked == MotionEvent.ACTION_POINTER_DOWN || e.actionMasked == MotionEvent.ACTION_POINTER_UP) {
            lastX = mid(e, true)
            lastY = mid(e, false)
        }
        if (e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL) twoFinger = false
        return twoFinger || e.pointerCount >= 2
    }

    fun reset() {
        scale = 1f; tx = 0f; ty = 0f
        apply()
    }
}
