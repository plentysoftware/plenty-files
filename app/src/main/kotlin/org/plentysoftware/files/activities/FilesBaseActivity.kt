package org.plentysoftware.files.activities

import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance

/**
 * A Plenty Files screen built in code: the coloured top bar (with back) and a scrolling column under it, painted
 * from Make it yours every time it comes back to the front.
 */
open class FilesBaseActivity : SimpleActivity() {
    lateinit var top: PlentyTopBar
    lateinit var page: FrameLayout
    lateinit var column: LinearLayout
    lateinit var scroll: ScrollView

    fun dp(v: Int) = PlentyUi.dp(this, v)

    /** Sets up the bar and a scrolling column; [title] in the bar unless the page has its own header card. */
    fun setupPage(title: String?, withBack: Boolean = true, scrolling: Boolean = true) {
        val root = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        top = PlentyTopBar(this)
        if (withBack) top.showBack { onBackPressedCompat().let { if (!it) finish() } }
        if (title != null) top.setTitle(title)
        root.addView(top)
        page = FrameLayout(this)
        root.addView(page, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        column = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(12), dp(16), dp(32))
        }
        scroll = ScrollView(this).apply { isFillViewport = true; clipToPadding = false }
        if (scrolling) {
            scroll.addView(column)
            page.addView(scroll)
        } else {
            page.addView(column)
        }
        androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(page) { v, insets ->
            val bottom = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.navigationBars() or androidx.core.view.WindowInsetsCompat.Type.ime()).bottom
            v.setPadding(0, 0, 0, bottom)
            insets
        }
        setContentView(root)
        root.setBackgroundColor(getProperBackgroundColor())
    }

    /**
     * Puts an app-coloured bar (Share, Tools, More…) under the page. The bar makes room for Android's own buttons
     * itself, so the page then only moves up for the keyboard.
     */
    fun addBottomBar(bar: android.view.View) {
        val root = top.parent as LinearLayout
        root.addView(bar, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        androidx.core.view.ViewCompat.setOnApplyWindowInsetsListener(page) { v, insets ->
            // the keyboard covers the bar too, so the page only needs to move up by what's left over
            val ime = insets.getInsets(androidx.core.view.WindowInsetsCompat.Type.ime()).bottom
            v.setPadding(0, 0, 0, if (ime == 0) 0 else (ime - bar.height).coerceAtLeast(0))
            insets
        }
        androidx.core.view.ViewCompat.requestApplyInsets(page)
    }

    override fun onResume() {
        super.onResume()
        if (::top.isInitialized) {
            top.colour()
            (top.parent as? ViewGroup)?.setBackgroundColor(getProperBackgroundColor())
            val bar = PlentyTheme.shownBarColor(this)
            window.setStatusBarAppearance(bar)
            window.setNavigationBarAppearance(getProperBackgroundColor())
        }
    }
}
