package org.plentysoftware.files.ui

import android.app.Activity
import android.content.Context
import android.content.res.ColorStateList
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.GridLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.accessibility.AccessibilityNodeInfoCompat
import com.google.android.material.bottomsheet.BottomSheetBehavior
import com.google.android.material.bottomsheet.BottomSheetDialog
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi

/**
 * The bars and tool sheets every Plenty Files screen with actions uses, so they all look and work the same:
 *
 * - [ActionBar]: the app-coloured bar along the bottom (same colour and curve as the main screen's tabs), with a
 *   few big actions, icon over label. The main action (Save) is drawn as a filled pill so it can't be missed.
 * - [toolButton]: one tool, icon over its name, that never cuts its name off (it wraps to two lines instead).
 * - [ToolSheet]: a sheet from the bottom with the tools as big tiles in a grid, for "Tools" and "More".
 */
object FilesBars {
    data class Action(val id: String, val icon: Int, val label: String, val primary: Boolean = false, val onClick: () -> Unit)

    class ActionBar(context: Context) : LinearLayout(context) {
        private var items: List<Action> = emptyList()

        init {
            orientation = HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            ViewCompat.setOnApplyWindowInsetsListener(this) { v, insets ->
                val bottom = insets.getInsets(WindowInsetsCompat.Type.navigationBars()).bottom
                v.setPadding(dp(8), dp(8), dp(8), bottom + dp(8))
                insets
            }
            setPadding(dp(8), dp(8), dp(8), dp(8))
        }

        private fun dp(v: Int) = PlentyUi.dp(context, v)

        fun set(list: List<Action>) {
            items = list
            removeAllViews()
            val bar = PlentyTheme.shownBarColor(context)
            val on = PlentyTheme.onColor(bar)
            val accent = PlentyTheme.readableAccent(PlentyTheme.accentColor(context), bar, PlentyTheme.highContrast(context))
            background = PlentyUi.rounded(context, bar, 28, bottom = false)
            elevation = if (PlentyTheme.isSimple(context)) 0f else dp(8).toFloat()
            for (a in list) {
                val holder = LinearLayout(context).apply {
                    orientation = VERTICAL
                    gravity = Gravity.CENTER
                    minimumHeight = dp(if (PlentyTheme.bigTouch(context)) 64 else 56)
                    isClickable = true
                    isFocusable = true
                    background = FilesUi.ripple(context)
                    tag = a.id
                    setOnClickListener { a.onClick() }
                    contentDescription = a.label
                    ViewCompat.setAccessibilityDelegate(this, object : androidx.core.view.AccessibilityDelegateCompat() {
                        override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfoCompat) {
                            super.onInitializeAccessibilityNodeInfo(host, info)
                            info.className = "android.widget.Button"
                        }
                    })
                }
                val fg = if (a.primary) PlentyTheme.onColor(accent) else on
                val pill = FrameLayout(context).apply {
                    setPadding(dp(18), dp(5), dp(18), dp(5))
                    if (a.primary) background = PlentyUi.rounded(context, accent, 16)
                }
                pill.addView(ImageView(context).apply {
                    setImageResource(a.icon)
                    imageTintList = ColorStateList.valueOf(fg)
                    importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
                }, FrameLayout.LayoutParams(dp(24), dp(24), Gravity.CENTER))
                holder.addView(pill, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT).apply { gravity = Gravity.CENTER_HORIZONTAL })
                holder.addView(PlentyUi.text(context, a.label, 0.75f, on, bold = a.primary).apply {
                    gravity = Gravity.CENTER
                    maxLines = 1
                    ellipsize = TextUtils.TruncateAt.END
                    setPadding(0, dp(4), 0, 0)
                    importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
                }, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT))
                addView(holder, LayoutParams(0, LayoutParams.WRAP_CONTENT, 1f))
            }
        }

        /** Paints it again after Make it yours changed. */
        fun colour() = set(items)
    }

    /** One tool, icon over its name, in an outlined rounded box. The name wraps instead of being cut off. */
    fun toolButton(c: Context, icon: Int, label: String, danger: Boolean = false, onClick: () -> Unit): View {
        val ink = if (danger) FilesUi.ink(c, "red") else PlentyTheme.textAccent(c)
        return LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER
            minimumHeight = PlentyUi.dp(c, if (PlentyTheme.bigTouch(c)) 76 else 68)
            setPadding(PlentyUi.dp(c, 6), PlentyUi.dp(c, 10), PlentyUi.dp(c, 6), PlentyUi.dp(c, 10))
            background = PlentyUi.rounded(c, PlentyUi.cardColor(c), 18, stroke = PlentyTheme.mix(c.getProperTextColor(), PlentyUi.cardColor(c), 0.8f))
            foreground = FilesUi.ripple(c)
            isClickable = true
            isFocusable = true
            contentDescription = label
            setOnClickListener { onClick() }
            addView(ImageView(c).apply {
                setImageResource(icon)
                imageTintList = ColorStateList.valueOf(ink)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, LinearLayout.LayoutParams(PlentyUi.dp(c, 24), PlentyUi.dp(c, 24)))
            addView(PlentyUi.text(c, label, 0.8f, if (danger) ink else c.getProperTextColor(), bold = true).apply {
                gravity = Gravity.CENTER
                maxLines = 2
                setPadding(0, PlentyUi.dp(c, 6), 0, 0)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        }
    }

    /** A row of [toolButton]s sharing the width evenly. */
    fun toolRow(c: Context, tools: List<View>): LinearLayout = LinearLayout(c).apply {
        orientation = LinearLayout.HORIZONTAL
        tools.forEachIndexed { i, v ->
            addView(v, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f).apply { if (i > 0) marginStart = PlentyUi.dp(c, 8) })
        }
    }

    data class Tool(val icon: Int, val label: String, val sub: String? = null, val danger: Boolean = false, val onClick: () -> Unit)

    /** A section of a [ToolSheet]: a heading (or none) and its tools. */
    data class Group(val title: String?, val tools: List<Tool>)

    object ToolSheet {
        fun show(activity: Activity, title: String, groups: List<Group>): BottomSheetDialog {
            val c = activity
            val d = BottomSheetDialog(c)
            val dp = { v: Int -> PlentyUi.dp(c, v) }
            val box = LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(16), dp(10), dp(16), dp(24))
                background = PlentyUi.rounded(c, c.getProperBackgroundColor(), 28, bottom = false)
            }
            box.addView(View(c).apply {
                background = PlentyUi.rounded(c, PlentyTheme.mix(c.getProperTextColor(), c.getProperBackgroundColor(), 0.7f), 3)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, LinearLayout.LayoutParams(dp(36), dp(5)).apply { gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(12) })
            box.addView(PlentyUi.text(c, title, 1.25f, bold = true).apply {
                setPadding(dp(4), 0, dp(4), dp(8))
                ViewCompat.setAccessibilityHeading(this, true)
            })
            // big fonts and narrow phones get 3 across, everyone else 4
            val wide = c.resources.configuration.screenWidthDp
            val cols = if (wide < 360 || c.resources.configuration.fontScale > 1.25f) 3 else 4
            for (g in groups) {
                if (g.tools.isEmpty()) continue
                if (g.title != null) box.addView(PlentyUi.text(c, g.title, 0.9f, PlentyTheme.textAccent(c), bold = true).apply {
                    setPadding(dp(4), dp(12), dp(4), dp(8))
                    ViewCompat.setAccessibilityHeading(this, true)
                })
                val grid = GridLayout(c).apply { columnCount = cols; useDefaultMargins = false }
                g.tools.forEach { t ->
                    val v = tile(c, t) {
                        d.dismiss()
                        t.onClick()
                    }
                    grid.addView(v, GridLayout.LayoutParams(GridLayout.spec(GridLayout.UNDEFINED), GridLayout.spec(GridLayout.UNDEFINED, 1f)).apply {
                        width = 0
                        setMargins(dp(4), dp(4), dp(4), dp(4))
                    })
                }
                box.addView(grid, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            }
            d.setContentView(ScrollView(c).apply { addView(box) })
            d.setOnShowListener {
                (d.findViewById<View>(com.google.android.material.R.id.design_bottom_sheet))?.let {
                    it.setBackgroundColor(android.graphics.Color.TRANSPARENT)
                    BottomSheetBehavior.from(it).state = BottomSheetBehavior.STATE_EXPANDED
                }
            }
            d.show()
            return d
        }

        private fun tile(c: Context, t: Tool, onClick: () -> Unit): View {
            val ink = if (t.danger) FilesUi.ink(c, "red") else PlentyTheme.textAccent(c)
            val v = LinearLayout(c).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(PlentyUi.dp(c, 4), PlentyUi.dp(c, 12), PlentyUi.dp(c, 4), PlentyUi.dp(c, 10))
                background = PlentyUi.rounded(c, PlentyUi.cardColor(c), 18)
                foreground = FilesUi.ripple(c)
                minimumHeight = PlentyUi.dp(c, 92)
                isClickable = true
                isFocusable = true
                contentDescription = listOfNotNull(t.label, t.sub).joinToString(", ")
                setOnClickListener { onClick() }
            }
            v.addView(FrameLayout(c).apply {
                background = PlentyUi.rounded(c, PlentyTheme.mix(ink, PlentyUi.cardColor(c), 0.85f), 14)
                addView(ImageView(c).apply {
                    setImageResource(t.icon)
                    imageTintList = ColorStateList.valueOf(ink)
                    importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
                }, FrameLayout.LayoutParams(PlentyUi.dp(c, 24), PlentyUi.dp(c, 24), Gravity.CENTER))
            }, LinearLayout.LayoutParams(PlentyUi.dp(c, 46), PlentyUi.dp(c, 46)))
            v.addView(PlentyUi.text(c, t.label, 0.78f, if (t.danger) ink else c.getProperTextColor(), bold = true).apply {
                gravity = Gravity.CENTER
                maxLines = 2
                setPadding(0, PlentyUi.dp(c, 8), 0, 0)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            return v
        }
    }

    /** A label over a full-width text box, so long names and paths always fit. */
    fun labelled(c: Context, label: String, field: View): LinearLayout = LinearLayout(c).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(PlentyUi.dp(c, 14), PlentyUi.dp(c, 12), PlentyUi.dp(c, 14), PlentyUi.dp(c, 12))
        addView(PlentyUi.text(c, label, 0.82f, FilesUi.muted(c), bold = true).apply { setPadding(PlentyUi.dp(c, 2), 0, 0, PlentyUi.dp(c, 6)) })
        addView(field, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
    }

    /** The outlined box a text field sits in. */
    fun fieldBox(c: Context, field: TextView) {
        field.background = PlentyUi.rounded(c, PlentyTheme.mix(c.getProperTextColor(), PlentyUi.cardColor(c), 0.94f), 14,
            stroke = PlentyTheme.mix(c.getProperTextColor(), PlentyUi.cardColor(c), 0.75f))
        field.setPadding(PlentyUi.dp(c, 14), PlentyUi.dp(c, 12), PlentyUi.dp(c, 14), PlentyUi.dp(c, 12))
        field.minHeight = PlentyUi.dp(c, 48)
    }
}
