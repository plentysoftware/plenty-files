package org.plentysoftware.files.pdf

import android.app.Activity
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.recyclerview.widget.GridLayoutManager
import androidx.recyclerview.widget.ItemTouchHelper
import androidx.recyclerview.widget.RecyclerView
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import java.io.File
import java.util.Collections
import java.util.concurrent.Executors

/**
 * Every page as a thumbnail: drag to reorder, tap to pick, then turn or remove the picked pages. Nothing changes
 * until Done, and the viewer can still Undo it after.
 */
class PdfPagesActivity : FilesBaseActivity() {
    companion object {
        const val EXTRA_FILE = "file"
        const val EXTRA_OUT = "out"
        const val EXTRA_SELECT = "select"
    }

    private class Item(val from: Int, var turn: Int = 0, var picked: Boolean = false)

    private lateinit var file: File
    private lateinit var out: File
    private val items = ArrayList<Item>()
    private val thumbs = HashMap<Int, Bitmap>()
    private val pool = Executors.newSingleThreadExecutor()
    private lateinit var grid: RecyclerView
    private lateinit var actions: LinearLayout
    private var changed = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        file = File(intent.getStringExtra(EXTRA_FILE) ?: return finish())
        out = File(intent.getStringExtra(EXTRA_OUT) ?: return finish())
        setupPage(getString(R.string.pdf_pages), scrolling = false)
        column.setPadding(0, 0, 0, 0)
        val count = try {
            PdfDoc.render(file) { it.pageCount }
        } catch (_: Exception) {
            0
        }
        if (count == 0) return finish()
        repeat(count) { items.add(Item(it)) }
        intent.getIntExtra(EXTRA_SELECT, -1).takeIf { it in 0 until count }?.let { items[it].picked = true }

        grid = RecyclerView(this).apply {
            layoutManager = GridLayoutManager(this@PdfPagesActivity, if (resources.configuration.screenWidthDp > 600) 5 else 3)
            adapter = Thumbs()
            setPadding(dp(8), dp(8), dp(8), dp(8))
            clipToPadding = false
        }
        ItemTouchHelper(object : ItemTouchHelper.SimpleCallback(ItemTouchHelper.UP or ItemTouchHelper.DOWN or ItemTouchHelper.START or ItemTouchHelper.END, 0) {
            override fun onMove(rv: RecyclerView, a: RecyclerView.ViewHolder, b: RecyclerView.ViewHolder): Boolean {
                val from = a.bindingAdapterPosition
                val to = b.bindingAdapterPosition
                if (from < 0 || to < 0) return false
                Collections.swap(items, from, to)
                rv.adapter?.notifyItemMoved(from, to)
                changed = true
                drawTop()
                return true
            }

            override fun onSwiped(vh: RecyclerView.ViewHolder, direction: Int) {}
            override fun clearView(rv: RecyclerView, vh: RecyclerView.ViewHolder) {
                super.clearView(rv, vh)
                rv.adapter?.notifyDataSetChanged()
            }
        }).attachToRecyclerView(grid)
        column.addView(PlentyUi.text(this, getString(R.string.pdf_pages_help), 0.82f, FilesUi.muted(this)).apply { setPadding(dp(16), dp(10), dp(16), 0) })
        column.addView(grid, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        actions = LinearLayout(this).apply {
            gravity = Gravity.CENTER
            setPadding(dp(8), dp(6), dp(8), dp(8))
            setBackgroundColor(PlentyUi.cardColor(this@PdfPagesActivity))
        }
        column.addView(actions)
        drawTop()
    }

    private fun picked() = items.filter { it.picked }

    private fun drawTop() {
        top.clearActions()
        if (changed) top.addAction(R.drawable.f_ic_tick, getString(R.string.pdf_done)) { done() }
        val n = picked().size
        top.setSubtitle(if (n > 0) getString(R.string.pdf_n_picked, n) else null)
        actions.removeAllViews()
        fun act(icon: Int, label: Int, enabled: Boolean, onClick: () -> Unit) {
            actions.addView(LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER
                setPadding(dp(10), dp(6), dp(10), dp(6))
                background = FilesUi.ripple(this@PdfPagesActivity)
                isEnabled = enabled
                alpha = if (enabled) 1f else 0.4f
                contentDescription = getString(label)
                setOnClickListener { if (enabled) onClick() }
                addView(ImageView(this@PdfPagesActivity).apply { setImageResource(icon); setColorFilter(getProperTextColor()) }, LinearLayout.LayoutParams(dp(24), dp(24)))
                addView(PlentyUi.text(this@PdfPagesActivity, getString(label), 0.72f).apply { setPadding(0, dp(3), 0, 0) })
            }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        }
        act(R.drawable.f_ic_tick, if (n == items.size) R.string.pdf_pick_none else R.string.pdf_pick_all, true) {
            val all = n != items.size
            items.forEach { it.picked = all }
            grid.adapter?.notifyDataSetChanged()
            drawTop()
        }
        act(R.drawable.f_ic_rotate, R.string.pdf_turn_left, n > 0) { turn(-90) }
        act(R.drawable.f_ic_rotate, R.string.pdf_turn_right, n > 0) { turn(90) }
        act(R.drawable.f_ic_page_remove, R.string.pdf_remove, n > 0) { removePicked() }
    }

    private fun turn(by: Int) {
        picked().forEach { it.turn = ((it.turn + by) % 360 + 360) % 360 }
        changed = true
        grid.adapter?.notifyDataSetChanged()
        drawTop()
    }

    private fun removePicked() {
        val gone = picked()
        if (gone.size == items.size) return toast(R.string.pdf_last_page)
        items.removeAll(gone.toSet())
        changed = true
        grid.adapter?.notifyDataSetChanged()
        drawTop()
    }

    private inner class Holder(v: View, val image: ImageView, val label: TextView, val tick: View) : RecyclerView.ViewHolder(v) {
        var bound = -1
    }

    private inner class Thumbs : RecyclerView.Adapter<Holder>() {
        override fun getItemCount() = items.size
        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int): Holder {
            val frame = FrameLayout(this@PdfPagesActivity).apply { setPadding(dp(6), dp(6), dp(6), dp(6)) }
            val col = LinearLayout(this@PdfPagesActivity).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL }
            val image = ImageView(this@PdfPagesActivity).apply {
                scaleType = ImageView.ScaleType.FIT_CENTER
            }
            col.addView(image, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, dp(150)))
            val label = PlentyUi.text(this@PdfPagesActivity, "", 0.8f).apply { gravity = Gravity.CENTER; setPadding(0, dp(4), 0, 0) }
            col.addView(label)
            frame.addView(col)
            val tick = ImageView(this@PdfPagesActivity).apply {
                setImageResource(R.drawable.f_ic_tick)
                val accent = FilesUi.accent(this@PdfPagesActivity)
                background = PlentyUi.rounded(this@PdfPagesActivity, accent, 14)
                setColorFilter(PlentyTheme.onColor(accent))
                setPadding(dp(4), dp(4), dp(4), dp(4))
            }
            frame.addView(tick, FrameLayout.LayoutParams(dp(26), dp(26), Gravity.TOP or Gravity.END))
            frame.layoutParams = RecyclerView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
            return Holder(frame, image, label, tick)
        }

        override fun onBindViewHolder(h: Holder, position: Int) {
            val item = items[position]
            h.bound = item.from
            h.label.text = getString(R.string.pdf_page_n, position + 1)
            h.tick.visibility = if (item.picked) View.VISIBLE else View.GONE
            h.image.rotation = item.turn.toFloat()
            h.image.alpha = if (item.picked) 0.75f else 1f
            h.itemView.contentDescription = getString(R.string.pdf_page_n, position + 1)
            h.itemView.setOnClickListener {
                item.picked = !item.picked
                notifyItemChanged(h.bindingAdapterPosition)
                drawTop()
            }
            val have = thumbs[item.from]
            if (have != null) h.image.setImageBitmap(have) else {
                h.image.setImageDrawable(null)
                val want = item.from
                pool.execute {
                    val bmp = try {
                        PdfDoc.render(file) { r -> PdfDoc.pageBitmap(r, want, dp(160)) }
                    } catch (_: Exception) {
                        null
                    } ?: return@execute
                    runOnUiThread {
                        thumbs[want] = bmp
                        if (h.bound == want) h.image.setImageBitmap(bmp)
                    }
                }
            }
        }
    }

    private fun done() {
        val picks = items.map { PdfDoc.Pick(it.from, it.turn) }
        ensureBackgroundThread {
            val ok = try {
                PdfDoc.arrange(this, file, picks, out)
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
        if (!changed) return false
        PlentyDialogs.show(this, getString(R.string.pdf_unsaved_title), getString(R.string.pdf_pages_unsaved), getString(R.string.pdf_done), { done() },
            getString(R.string.pdf_discard), { finish() })
        return true
    }

    override fun onDestroy() {
        super.onDestroy()
        pool.shutdownNow()
    }
}
