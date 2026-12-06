package org.plentysoftware.files.pdf

import android.app.Activity
import android.content.Intent
import android.content.res.ColorStateList
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.showPlenty
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.io.File

/** One page, full screen, for drawing, highlighting, typing and signing on. Done writes a new copy of the PDF. */
class PdfMarkActivity : FilesBaseActivity(), MarkView.Listener {
    companion object {
        const val EXTRA_FILE = "file"
        const val EXTRA_PAGE = "page"
        const val EXTRA_TOOL = "tool"
        const val EXTRA_OUT = "out"
        const val DRAW = "draw"
        const val HIGHLIGHT = "highlight"
        const val TEXT = "text"
        const val SIGN = "sign"

        private val INKS = intArrayOf(Color.BLACK, 0xFF1A3A8A.toInt(), 0xFFC62828.toInt(), 0xFF1E6B47.toInt())
        private val MARKERS = intArrayOf(0xFFFFE14D.toInt(), 0xFF8EF0A0.toInt(), 0xFFFF9EC7.toInt(), 0xFF8FD3FF.toInt())
        private val TEXT_SIZES = floatArrayOf(0.018f, 0.024f, 0.034f)
    }

    private lateinit var file: File
    private lateinit var out: File
    private var pageIndex = 0
    private var pageCount = 1
    private lateinit var marks: MarkView
    private lateinit var image: ImageView
    private lateinit var zoom: ZoomFrame
    private lateinit var holder: FrameLayout
    private lateinit var toolRow: LinearLayout
    private lateinit var colourRow: LinearLayout
    private var bitmap: Bitmap? = null
    private var ratio = 1.414f
    private var inkColour = Color.BLACK
    private var markerColour = MARKERS[0]
    private var textSize = TEXT_SIZES[1]

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        file = File(intent.getStringExtra(EXTRA_FILE) ?: return finish())
        out = File(intent.getStringExtra(EXTRA_OUT) ?: return finish())
        pageIndex = intent.getIntExtra(EXTRA_PAGE, 0)
        setupPage(null, scrolling = false)
        column.setPadding(0, 0, 0, 0)

        zoom = ZoomFrame(this).apply {
            setBackgroundColor(PlentyTheme.mix(getProperBackgroundColor(), Color.GRAY, 0.18f))
            clipChildren = true
        }
        holder = FrameLayout(this)
        image = ImageView(this).apply {
            setBackgroundColor(Color.WHITE)
            scaleType = ImageView.ScaleType.FIT_XY
            elevation = dp(2).toFloat()
        }
        marks = MarkView(this, this)
        holder.addView(image, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        holder.addView(marks, FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
        zoom.addView(holder, FrameLayout.LayoutParams(1, 1, Gravity.CENTER))
        zoom.content = holder
        column.addView(zoom, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        column.addView(bottomBar())
        zoom.addOnLayoutChangeListener { _, l, t, r, b, ol, ot, or2, ob -> if (r - l != or2 - ol || b - t != ob - ot) fit() }

        setTool(intent.getStringExtra(EXTRA_TOOL) ?: DRAW)
        load()
    }

    private fun load() {
        ensureBackgroundThread {
            val width = (resources.displayMetrics.widthPixels * 2).coerceAtMost(3000)
            val result = try {
                PdfDoc.render(file) { r ->
                    pageCount = r.pageCount
                    pageIndex = pageIndex.coerceIn(0, r.pageCount - 1)
                    PdfDoc.pageBitmap(r, pageIndex, width)
                }
            } catch (_: Exception) {
                null
            }
            runOnUiThread {
                if (result == null) {
                    toast(R.string.pdf_cant_open)
                    return@runOnUiThread finish()
                }
                bitmap = result
                ratio = result.height.toFloat() / result.width
                image.setImageBitmap(result)
                drawTop()
                fit()
            }
        }
    }

    /** Sizes the page to fit the space, keeping its shape. */
    private fun fit() {
        val w = zoom.width - dp(24)
        val h = zoom.height - dp(24)
        if (w <= 0 || h <= 0) return
        var pw = w
        var ph = (w * ratio).toInt()
        if (ph > h) {
            ph = h
            pw = (h / ratio).toInt()
        }
        holder.layoutParams = FrameLayout.LayoutParams(pw, ph, Gravity.CENTER)
        zoom.post { zoom.reset() }
    }

    private fun drawTop() {
        top.setTitle(getString(R.string.pdf_page_of, pageIndex + 1, pageCount))
        top.clearActions()
        if (marks.marks.isNotEmpty()) top.addAction(R.drawable.f_ic_undo, getString(R.string.pdf_undo)) { marks.undo() }
        top.addAction(R.drawable.f_ic_tick, getString(R.string.pdf_done)) { done() }
    }

    private fun bottomBar(): View {
        val bar = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(10), dp(6), dp(10), dp(8))
            setBackgroundColor(PlentyUi.cardColor(this@PdfMarkActivity))
        }
        colourRow = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL; setPadding(dp(4), dp(2), dp(4), dp(4)) }
        bar.addView(HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false; addView(colourRow) })
        toolRow = LinearLayout(this).apply { gravity = Gravity.CENTER }
        bar.addView(toolRow, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        return bar
    }

    private fun setTool(tool: String) {
        marks.tool = tool
        marks.colour = if (tool == HIGHLIGHT) markerColour else inkColour
        toolRow.removeAllViews()
        val accent = PlentyTheme.readableAccent(FilesUi.accent(this), PlentyUi.cardColor(this), false)
        for ((t, icon, label) in listOf(
            Triple(DRAW, R.drawable.f_ic_draw, R.string.pdf_draw),
            Triple(HIGHLIGHT, R.drawable.f_ic_highlight, R.string.pdf_highlight),
            Triple(TEXT, R.drawable.f_ic_text, R.string.pdf_text),
            Triple(SIGN, R.drawable.f_ic_sign, R.string.pdf_sign),
        )) {
            val on = t == tool
            toolRow.addView(LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(dp(14), dp(6), dp(14), dp(6))
                background = if (on) PlentyUi.rounded(this@PdfMarkActivity, PlentyTheme.mix(PlentyUi.cardColor(this@PdfMarkActivity), accent, 0.18f), 16) else FilesUi.ripple(this@PdfMarkActivity)
                isClickable = true
                contentDescription = getString(label)
                isSelected = on
                setOnClickListener { setTool(t) }
                addView(ImageView(this@PdfMarkActivity).apply {
                    setImageResource(icon)
                    setColorFilter(if (on) accent else getProperTextColor())
                }, LinearLayout.LayoutParams(dp(24), dp(24)))
                addView(PlentyUi.text(this@PdfMarkActivity, getString(label), 0.72f, if (on) accent else getProperTextColor(), bold = on).apply { setPadding(0, dp(3), 0, 0) })
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        drawColours()
        when (tool) {
            TEXT -> toast(R.string.pdf_tap_to_type)
            SIGN -> toast(R.string.pdf_tap_to_sign)
            HIGHLIGHT -> toast(R.string.pdf_drag_to_highlight)
        }
    }

    private fun drawColours() {
        colourRow.removeAllViews()
        val tool = marks.tool
        val list = when (tool) {
            HIGHLIGHT -> MARKERS
            DRAW, TEXT -> INKS
            else -> return colourRow.addView(PlentyUi.text(this, getString(R.string.pdf_sign_note), 0.8f, FilesUi.muted(this)).apply { setPadding(dp(4), dp(6), 0, dp(6)) })
        }
        val current = if (tool == HIGHLIGHT) markerColour else inkColour
        for (c in list) {
            colourRow.addView(View(this).apply {
                background = PlentyUi.rounded(this@PdfMarkActivity, c, 16, stroke = if (c == current) getProperTextColor() else 0)
                contentDescription = getString(R.string.pdf_colour)
                isSelected = c == current
                setOnClickListener {
                    if (tool == HIGHLIGHT) markerColour = c else inkColour = c
                    marks.colour = c
                    drawColours()
                }
            }, LinearLayout.LayoutParams(dp(30), dp(30)).apply { marginEnd = dp(10) })
        }
        if (tool == DRAW) {
            val sizes = listOf(0.0025f to R.string.pdf_thin, 0.004f to R.string.pdf_medium, 0.008f to R.string.pdf_thick)
            for ((w, label) in sizes) colourRow.addView(PlentyUi.text(this, getString(label), 0.82f, bold = marks.thickness == w).apply {
                setPadding(dp(10), dp(6), dp(10), dp(6))
                background = if (marks.thickness == w) PlentyUi.rounded(this@PdfMarkActivity, PlentyTheme.mix(PlentyUi.cardColor(this@PdfMarkActivity), getProperTextColor(), 0.12f), 14) else FilesUi.ripple(this@PdfMarkActivity)
                setOnClickListener {
                    marks.thickness = w
                    drawColours()
                }
            })
        }
        if (tool == TEXT) {
            val sizes = listOf(TEXT_SIZES[0] to R.string.pdf_small, TEXT_SIZES[1] to R.string.pdf_medium, TEXT_SIZES[2] to R.string.pdf_large)
            for ((s, label) in sizes) colourRow.addView(PlentyUi.text(this, getString(label), 0.82f, bold = textSize == s).apply {
                setPadding(dp(10), dp(6), dp(10), dp(6))
                background = if (textSize == s) PlentyUi.rounded(this@PdfMarkActivity, PlentyTheme.mix(PlentyUi.cardColor(this@PdfMarkActivity), getProperTextColor(), 0.12f), 14) else FilesUi.ripple(this@PdfMarkActivity)
                setOnClickListener {
                    textSize = s
                    drawColours()
                }
            })
        }
    }

    // ------------------------------------------------------------------ MarkView.Listener

    override fun changed() = drawTop()

    private fun askText(initial: String, onText: (String) -> Unit, onRemove: (() -> Unit)?) {
        val field = EditText(this).apply {
            setText(initial)
            setSelection(initial.length)
            hint = getString(R.string.pdf_text_hint)
            minLines = 2
            setTextColor(getProperTextColor())
            inputType = android.text.InputType.TYPE_CLASS_TEXT or android.text.InputType.TYPE_TEXT_FLAG_MULTI_LINE or android.text.InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            contentDescription = getString(R.string.pdf_text_hint)
        }
        // the dialog's own colour is behind the words
        PlentyUi.readableHint(field, PlentyUi.cardColor(this))
        val box = LinearLayout(this).apply {
            setPadding(dp(24), dp(4), dp(24), 0)
            addView(field, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        }
        val b = org.plentysoftware.ui.PlentyAlertBuilder(this).setTitle(R.string.pdf_text).setView(box)
            .setPositiveButton(R.string.ok) { _, _ -> field.text.toString().trimEnd().takeIf { it.isNotBlank() }?.let(onText) }
            .setNegativeButton(R.string.cancel, null)
        if (onRemove != null) b.setNeutralButton(R.string.pdf_remove) { _, _ -> onRemove() }
        b.showPlenty(this)
        field.requestFocus()
    }

    override fun placeText(x: Float, y: Float) {
        askText("", { text -> marks.add(PdfDoc.Mark.Text(x, (y - textSize * 0.6f / ratio).coerceAtLeast(0f), text, textSize, inkColour)) }, null)
    }

    override fun editText(mark: PdfDoc.Mark.Text) {
        askText(mark.text, { text -> marks.replace(mark, PdfDoc.Mark.Text(mark.x, mark.y, text, mark.size, mark.colour)) }, { marks.remove(mark) })
    }

    override fun placeSignature(x: Float, y: Float) {
        Signatures.pick(this) { bmp ->
            val w = 0.32f
            val h = w * bmp.height / bmp.width
            // centred on where you tapped (h is a fraction of the page's width, so convert for the height)
            marks.add(PdfDoc.Mark.Picture((x - w / 2).coerceIn(0f, 1f - w), (y - h / ratio / 2).coerceAtLeast(0f), w, bmp))
            toast(R.string.pdf_sign_move)
        }
    }

    // ------------------------------------------------------------------ done

    private fun done() {
        if (marks.marks.isEmpty()) {
            setResult(Activity.RESULT_CANCELED)
            return finish()
        }
        val list = ArrayList(marks.marks)
        ensureBackgroundThread {
            val ok = try {
                PdfDoc.drawMarks(this, file, pageIndex, list, out)
                out.length() > 0
            } catch (_: Exception) {
                false
            }
            runOnUiThread {
                if (ok) {
                    setResult(Activity.RESULT_OK, Intent().putExtra(EXTRA_OUT, out.absolutePath))
                    finish()
                } else toast(R.string.pdf_change_failed)
            }
        }
    }

    override fun onBackPressedCompat(): Boolean {
        if (marks.marks.isEmpty()) return false
        PlentyDialogs.choose(this, getString(R.string.pdf_unsaved_title), null, listOf(
            PlentyChoice(getString(R.string.pdf_keep_marks)) { done() },
            PlentyChoice(getString(R.string.pdf_discard), danger = true) {
                setResult(Activity.RESULT_CANCELED)
                finish()
            },
        ))
        return true
    }
}
