package org.plentysoftware.files.ui

import android.content.Context
import android.content.res.ColorStateList
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.core.view.ViewCompat
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperPrimaryColor
import org.fossify.commons.extensions.getProperTextColor

/** The small building blocks of Plenty Files' own screens, in the family look (cards, tiles, labels, bars). */
object FilesUi {
    fun dp(c: Context, v: Int) = PlentyUi.dp(c, v)

    /** Colours for each kind of thing: a colour that reads on the card, and a soft tile behind its icon. */
    val INK = mapOf(
        "green" to 0xFF2F8F5B.toInt(), "ochre" to 0xFFB0761E.toInt(), "red" to 0xFFC24A4A.toInt(),
        "blue" to 0xFF3F6DB5.toInt(), "purple" to 0xFF7A55B0.toInt(), "teal" to 0xFF2A8A93.toInt(), "grey" to 0xFF7A7366.toInt(),
    )

    fun ink(c: Context, name: String): Int =
        PlentyTheme.readableAccent(INK[name] ?: INK.getValue("grey"), PlentyUi.cardColor(c), PlentyTheme.highContrast(c))

    fun muted(c: Context) = PlentyTheme.mix(c.getProperTextColor(), c.getProperBackgroundColor(), 0.38f)

    /** An icon on a soft rounded tile in [colour]. */
    fun tile(c: Context, icon: Int, colour: Int, sizeDp: Int = 36, iconDp: Int = 20): View = FrameLayout(c).apply {
        background = PlentyUi.rounded(c, (colour and 0x00FFFFFF) or 0x26000000, sizeDp * 3 / 10)
        addView(ImageView(c).apply {
            setImageResource(icon)
            imageTintList = ColorStateList.valueOf(colour)
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }, FrameLayout.LayoutParams(dp(c, iconDp), dp(c, iconDp), Gravity.CENTER))
        layoutParams = LinearLayout.LayoutParams(dp(c, sizeDp), dp(c, sizeDp))
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    /** An icon on a filled tile in the accent colour (settings-style rows). */
    fun accentTile(c: Context, icon: Int, sizeDp: Int = 36): View {
        val accent = PlentyTheme.buttonColor(c)
        return FrameLayout(c).apply {
            background = PlentyUi.rounded(c, accent, sizeDp / 4)
            addView(ImageView(c).apply {
                setImageResource(icon)
                imageTintList = ColorStateList.valueOf(PlentyTheme.onColor(accent))
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, FrameLayout.LayoutParams(dp(c, sizeDp * 5 / 9), dp(c, sizeDp * 5 / 9), Gravity.CENTER))
            layoutParams = LinearLayout.LayoutParams(dp(c, sizeDp), dp(c, sizeDp))
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        }
    }

    /** A section heading between cards ("Categories"), marked as a heading for TalkBack. */
    fun heading(c: Context, text: String): TextView = PlentyUi.text(c, text, 0.95f, bold = true).apply {
        setPadding(dp(c, 4), dp(c, 18), dp(c, 4), dp(c, 8))
        ViewCompat.setAccessibilityHeading(this, true)
    }

    /** A heading with a small accent action on the right ("Storage and clouds  + Add"). */
    fun headingWithAction(c: Context, text: String, action: String, icon: Int, onClick: () -> Unit): View {
        val row = LinearLayout(c).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        row.addView(heading(c, text), LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        val accent = PlentyTheme.textAccent(c)
        val btn = LinearLayout(c).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(c, 44)
            setPadding(dp(c, 8), dp(c, 14), dp(c, 4), 0)
            isClickable = true
            isFocusable = true
            contentDescription = action
            setOnClickListener { onClick() }
            addView(ImageView(c).apply { setImageResource(icon); imageTintList = ColorStateList.valueOf(accent) }, LinearLayout.LayoutParams(dp(c, 16), dp(c, 16)))
            addView(PlentyUi.text(c, action, 0.85f, accent, bold = true).apply { setPadding(dp(c, 4), 0, 0, 0) })
        }
        row.addView(btn)
        return row
    }

    /** A card holding rows, with thin lines between them. */
    fun cardOf(c: Context, rows: List<View>): LinearLayout {
        val card = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL; clipToOutline = true }
        PlentyUi.card(card, 20)
        rows.forEachIndexed { i, r ->
            if (i > 0) card.addView(View(c).apply {
                setBackgroundColor(c.getProperTextColor())
                alpha = 0.08f
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(c, 1)).apply { marginStart = dp(c, 16); marginEnd = dp(c, 16) })
            card.addView(r)
        }
        return card
    }

    /** A tappable row: a leading view, a title and a line under it, something on the right. */
    fun row(c: Context, lead: View?, title: String, sub: String?, trailing: View? = null, onClick: (() -> Unit)?): LinearLayout {
        val line = LinearLayout(c).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            minimumHeight = dp(c, if (PlentyTheme.bigTouch(c)) 64 else 56)
            setPadding(dp(c, 14), dp(c, 10), dp(c, 10), dp(c, 10))
        }
        if (lead != null) line.addView(lead, (lead.layoutParams as? LinearLayout.LayoutParams ?: LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT)).apply { marginEnd = dp(c, 12) })
        val texts = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
        texts.addView(PlentyUi.text(c, title, 1f, bold = true).apply { maxLines = 2; ellipsize = TextUtils.TruncateAt.END })
        if (!sub.isNullOrEmpty()) texts.addView(PlentyUi.text(c, sub, 0.82f, muted(c)).apply { maxLines = 2; ellipsize = TextUtils.TruncateAt.END })
        line.addView(texts, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        if (trailing != null) line.addView(trailing)
        if (onClick != null) {
            line.isClickable = true
            line.isFocusable = true
            line.background = ripple(c)
            line.contentDescription = listOfNotNull(title, sub).joinToString(", ")
            line.setOnClickListener { onClick() }
        }
        return line
    }

    fun chevron(c: Context) = ImageView(c).apply {
        setImageResource(org.fossify.commons.R.drawable.ic_chevron_right_vector)
        imageTintList = ColorStateList.valueOf(c.getProperTextColor())
        alpha = 0.5f
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        layoutParams = LinearLayout.LayoutParams(dp(c, 24), dp(c, 24))
    }

    fun ripple(c: Context): android.graphics.drawable.Drawable? {
        val tv = android.util.TypedValue()
        c.theme.resolveAttribute(android.R.attr.selectableItemBackground, tv, true)
        return c.getDrawable(tv.resourceId)
    }

    /** A thin usage bar, filled to [fraction] in [colour]. */
    fun bar(c: Context, fraction: Float, colour: Int): View = object : View(c) {
        private val p = Paint(Paint.ANTI_ALIAS_FLAG)
        override fun onDraw(canvas: Canvas) {
            val r = height / 2f
            p.color = PlentyTheme.mix(c.getProperTextColor(), PlentyUi.cardColor(c), 0.88f)
            canvas.drawRoundRect(RectF(0f, 0f, width.toFloat(), height.toFloat()), r, r, p)
            p.color = colour
            val w = (width * fraction.coerceIn(0f, 1f)).coerceAtLeast(if (fraction > 0f) height.toFloat() else 0f)
            canvas.drawRoundRect(RectF(0f, 0f, w, height.toFloat()), r, r, p)
        }
    }.apply {
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        layoutParams = LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(c, 6))
    }

    /** A big rounded button: filled in the accent colour (the main one) or outlined. */
    fun button(c: Context, text: String, icon: Int?, filled: Boolean, onClick: () -> Unit): View {
        val accent = PlentyTheme.buttonColor(c)
        val fg = if (filled) PlentyTheme.onColor(accent) else PlentyTheme.textAccent(c)
        return LinearLayout(c).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER
            minimumHeight = dp(c, if (PlentyTheme.bigTouch(c)) 60 else 52)
            setPadding(dp(c, 14), dp(c, 10), dp(c, 14), dp(c, 10))
            background = if (filled) PlentyUi.rounded(c, accent, 26) else PlentyUi.rounded(c, 0, 26).apply { setStroke(dp(c, 2), fg) }
            isClickable = true
            isFocusable = true
            contentDescription = text
            setOnClickListener { onClick() }
            if (icon != null) addView(ImageView(c).apply { setImageResource(icon); imageTintList = ColorStateList.valueOf(fg); importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO }, LinearLayout.LayoutParams(dp(c, 20), dp(c, 20)).apply { marginEnd = dp(c, 8) })
            // a long word on a narrow button wraps onto a second line rather than being cut off
            addView(PlentyUi.text(c, text, 1f, fg, bold = true).apply { gravity = Gravity.CENTER; maxLines = 2 })
        }
    }

    fun lp(widthMatch: Boolean = true, top: Int = 0) =
        LinearLayout.LayoutParams(if (widthMatch) ViewGroup.LayoutParams.MATCH_PARENT else ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { topMargin = top }

    fun accent(c: Context) = c.getProperPrimaryColor()

    /** The accent colour made readable on a card, in light and dark (and stronger with High contrast). */
    fun onCardAccent(c: Context) = PlentyTheme.readableAccent(PlentyTheme.buttonColor(c), PlentyUi.cardColor(c), PlentyTheme.highContrast(c))
}
