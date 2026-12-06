package org.plentysoftware.files.pdf

import android.annotation.SuppressLint
import android.app.Activity
import androidx.appcompat.app.AlertDialog
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import org.plentysoftware.files.R
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.showPlenty
import java.io.File
import java.io.FileOutputStream

/**
 * Your signatures, drawn once and kept privately on this phone (in the app's own storage, never backed up or
 * synced) so you can sign the next document with a tap.
 */
object Signatures {
    private fun dir(c: Context) = File(c.filesDir, "signatures").apply { mkdirs() }

    fun saved(c: Context): List<File> = dir(c).listFiles { f -> f.name.endsWith(".png") }?.sortedByDescending { it.lastModified() } ?: emptyList()

    fun load(f: File): Bitmap? = try {
        BitmapFactory.decodeFile(f.absolutePath)
    } catch (_: Exception) {
        null
    }

    /** Asks which signature to use (or draws a new one), then hands it back. */
    fun pick(activity: Activity, onPick: (Bitmap) -> Unit) {
        val files = saved(activity)
        if (files.isEmpty()) return draw(activity, onPick)
        val dp = { v: Int -> PlentyUi.dp(activity, v) }
        var dialog: AlertDialog? = null
        val list = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(8), dp(20), dp(4))
        }
        for (f in files) {
            val bmp = load(f) ?: continue
            val row = LinearLayout(activity).apply {
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(8), dp(6), dp(4), dp(6))
                background = FilesUi.ripple(activity)
                isClickable = true
                setOnClickListener {
                    dialog?.dismiss()
                    onPick(bmp)
                }
            }
            row.addView(ImageView(activity).apply {
                setImageBitmap(bmp)
                setBackgroundColor(Color.WHITE)
                setPadding(dp(8), dp(4), dp(8), dp(4))
                scaleType = ImageView.ScaleType.FIT_CENTER
                contentDescription = activity.getString(R.string.pdf_signature)
            }, LinearLayout.LayoutParams(0, dp(64), 1f))
            row.addView(PlentyUi.iconButton(activity, R.drawable.f_ic_bin, activity.getString(R.string.pdf_signature_forget), FilesUi.muted(activity)) {
                PlentyDialogs.show(activity, activity.getString(R.string.pdf_signature_forget), activity.getString(R.string.pdf_signature_forget_body),
                    activity.getString(R.string.pdf_forget), {
                        f.delete()
                        dialog?.dismiss()
                        pick(activity, onPick)
                    }, activity.getString(R.string.cancel))
            }, LinearLayout.LayoutParams(dp(48), dp(48)))
            list.addView(row)
        }
        list.addView(FilesUi.button(activity, activity.getString(R.string.pdf_signature_new), R.drawable.f_ic_sign, false) {
            dialog?.dismiss()
            draw(activity, onPick)
        }, FilesUi.lp(top = dp(10)))
        dialog = org.plentysoftware.ui.PlentyAlertBuilder(activity).setTitle(R.string.pdf_sign).setView(ScrollView(activity).apply { addView(list) })
            .setNegativeButton(R.string.cancel, null).showPlenty(activity)
    }

    /** A pad to sign on with your finger. Kept for next time unless you untick it. */
    fun draw(activity: Activity, onPick: (Bitmap) -> Unit) {
        val dp = { v: Int -> PlentyUi.dp(activity, v) }
        val pad = Pad(activity)
        var keep = true
        var blue = false
        val box = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(20), dp(4), dp(20), 0)
        }
        box.addView(pad, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, dp(200)))
        box.addView(PlentyUi.text(activity, activity.getString(R.string.pdf_signature_hint), 0.8f, FilesUi.muted(activity)).apply {
            gravity = Gravity.CENTER
            setPadding(0, dp(6), 0, dp(6))
        })
        val options = LinearLayout(activity).apply { gravity = Gravity.CENTER_VERTICAL }
        val colourBtn = PlentyUi.text(activity, activity.getString(R.string.pdf_ink_black), 0.9f, bold = true).apply {
            setPadding(dp(12), dp(10), dp(12), dp(10))
            background = FilesUi.ripple(activity)
            setOnClickListener {
                blue = !blue
                pad.inkColour = if (blue) 0xFF1A3A8A.toInt() else Color.BLACK
                text = activity.getString(if (blue) R.string.pdf_ink_blue else R.string.pdf_ink_black)
            }
        }
        val clear = PlentyUi.text(activity, activity.getString(R.string.pdf_clear), 0.9f, bold = true).apply {
            setPadding(dp(12), dp(10), dp(12), dp(10))
            background = FilesUi.ripple(activity)
            setOnClickListener { pad.clear() }
        }
        val keepBox = android.widget.CheckBox(activity).apply {
            text = activity.getString(R.string.pdf_signature_keep)
            isChecked = true
            setTextColor(PlentyUi.text(activity, "").currentTextColor)
            setOnCheckedChangeListener { _, on -> keep = on }
        }
        options.addView(colourBtn)
        options.addView(clear)
        box.addView(options)
        box.addView(keepBox)
        org.plentysoftware.ui.PlentyAlertBuilder(activity).setTitle(R.string.pdf_signature_new).setView(box)
            .setPositiveButton(R.string.pdf_use) { _, _ ->
                val bmp = pad.result() ?: return@setPositiveButton
                if (keep) try {
                    FileOutputStream(File(dir(activity), "sig-${System.currentTimeMillis()}.png")).use { bmp.compress(Bitmap.CompressFormat.PNG, 100, it) }
                } catch (_: Exception) {
                }
                onPick(bmp)
            }
            .setNegativeButton(R.string.cancel, null).showPlenty(activity)
    }

    @SuppressLint("ViewConstructor")
    private class Pad(c: Context) : View(c) {
        var inkColour = Color.BLACK
            set(v) {
                field = v; paint.color = v; invalidate()
            }
        private val path = Path()
        private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
            style = Paint.Style.STROKE
            strokeWidth = c.resources.displayMetrics.density * 3.2f
            strokeCap = Paint.Cap.ROUND
            strokeJoin = Paint.Join.ROUND
            color = Color.BLACK
        }
        private val line = Paint().apply { color = 0x33000000; strokeWidth = c.resources.displayMetrics.density }
        private var empty = true
        private var lx = 0f
        private var ly = 0f

        init {
            setBackgroundColor(Color.WHITE)
            contentDescription = c.getString(R.string.pdf_signature_hint)
        }

        fun clear() {
            path.reset()
            empty = true
            invalidate()
        }

        @SuppressLint("ClickableViewAccessibility")
        override fun onTouchEvent(e: MotionEvent): Boolean {
            parent?.requestDisallowInterceptTouchEvent(true)
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    path.moveTo(e.x, e.y); lx = e.x; ly = e.y
                    path.lineTo(e.x + 0.1f, e.y)
                    empty = false
                }
                MotionEvent.ACTION_MOVE -> {
                    for (i in 0 until e.historySize) {
                        val hx = e.getHistoricalX(i)
                        val hy = e.getHistoricalY(i)
                        path.quadTo(lx, ly, (hx + lx) / 2, (hy + ly) / 2); lx = hx; ly = hy
                    }
                    path.quadTo(lx, ly, (e.x + lx) / 2, (e.y + ly) / 2); lx = e.x; ly = e.y
                }
                MotionEvent.ACTION_UP -> path.lineTo(e.x, e.y)
            }
            invalidate()
            return true
        }

        override fun onDraw(canvas: Canvas) {
            val y = height * 0.75f
            canvas.drawLine(width * 0.08f, y, width * 0.92f, y, line)
            canvas.drawPath(path, paint)
        }

        /** The signature on a see-through background, trimmed to just the ink. */
        fun result(): Bitmap? {
            if (empty || width == 0) return null
            val b = RectF()
            path.computeBounds(b, true)
            val pad = paint.strokeWidth * 2
            val l = (b.left - pad).coerceAtLeast(0f)
            val t = (b.top - pad).coerceAtLeast(0f)
            val r = (b.right + pad).coerceAtMost(width.toFloat())
            val btm = (b.bottom + pad).coerceAtMost(height.toFloat())
            if (r - l < 4 || btm - t < 4) return null
            // drawn at 2× so it stays sharp when printed
            val bmp = Bitmap.createBitmap(((r - l) * 2).toInt(), ((btm - t) * 2).toInt(), Bitmap.Config.ARGB_8888)
            val canvas = Canvas(bmp)
            canvas.scale(2f, 2f)
            canvas.translate(-l, -t)
            canvas.drawPath(path, paint)
            return bmp
        }
    }
}
