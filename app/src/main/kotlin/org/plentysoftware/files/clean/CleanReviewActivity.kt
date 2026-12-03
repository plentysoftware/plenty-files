package org.plentysoftware.files.clean

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.text.format.DateUtils
import android.view.ViewGroup
import android.widget.CheckBox
import android.widget.FrameLayout
import android.widget.LinearLayout
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.storage.FileBin
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread

/**
 * One clean-up list to check before anything moves: each file with its size, date and where it is, a tick to
 * keep it or not, and Move to bin at the bottom. Duplicates come in their groups, one copy always unticked.
 */
class CleanReviewActivity : FilesBaseActivity() {
    companion object {
        private const val KIND = "kind"
        fun open(activity: Activity, kind: Cleaner.Kind) =
            activity.startActivity(Intent(activity, CleanReviewActivity::class.java).putExtra(KIND, kind.name))
    }

    private lateinit var kind: Cleaner.Kind
    private var found: List<Cleaner.Found> = emptyList()
    private val ticked = HashSet<String>()
    private lateinit var total: android.widget.TextView
    private lateinit var list: RecyclerView

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        kind = Cleaner.Kind.valueOf(intent.getStringExtra(KIND) ?: Cleaner.Kind.JUNK.name)
        setupPage(getString(title(kind)), scrolling = false)
        column.setPadding(0, 0, 0, 0)
        found = Cleaner.last?.all(kind).orEmpty()
        found.filter { it.ticked }.forEach { ticked.add(it.file.absolutePath) }
        list = RecyclerView(this).apply {
            layoutManager = LinearLayoutManager(this@CleanReviewActivity)
            adapter = Rows()
            clipToPadding = false
            setPadding(dp(12), dp(8), dp(12), dp(16))
        }
        column.addView(list, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        val bottom = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(10), dp(16), dp(14))
        }
        total = PlentyUi.text(this, "", 0.9f, bold = true).apply { setPadding(dp(4), 0, 0, dp(8)) }
        bottom.addView(total)
        val buttons = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        buttons.addView(FilesUi.button(this, getString(R.string.f_clean_select_all), null, false) { toggleAll() }, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        buttons.addView(FilesUi.button(this, getString(R.string.f_clean_move_to_bin), R.drawable.f_ic_bin, true) { confirm() },
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1.3f).apply { marginStart = dp(10) })
        bottom.addView(buttons)
        column.addView(bottom)
        updateTotal()
    }

    private fun title(k: Cleaner.Kind) = when (k) {
        Cleaner.Kind.JUNK -> R.string.f_clean_junk
        Cleaner.Kind.DUPLICATES -> R.string.f_clean_duplicates
        Cleaner.Kind.LARGE -> R.string.f_clean_large
        Cleaner.Kind.SCREENSHOTS -> R.string.f_clean_screenshots
        Cleaner.Kind.DOWNLOADS -> R.string.f_clean_downloads
        Cleaner.Kind.APKS -> R.string.f_clean_apks
    }

    private fun chosen() = found.filter { it.file.absolutePath in ticked }

    private fun updateTotal() {
        val c = chosen()
        total.text = getString(R.string.f_clean_selected, c.size, c.sumOf { it.size }.formatSize())
    }

    private fun toggleAll() {
        if (ticked.size == found.size) ticked.clear() else {
            ticked.clear()
            // duplicates: everything but the first copy in each group, so one always stays
            found.groupBy { it.group }.forEach { (g, copies) ->
                (if (kind == Cleaner.Kind.DUPLICATES && g > 0) copies.drop(1) else copies).forEach { ticked.add(it.file.absolutePath) }
            }
        }
        list.adapter?.notifyDataSetChanged()
        updateTotal()
    }

    private fun confirm() {
        val c = chosen()
        if (c.isEmpty()) return
        // a duplicate group with every copy ticked would lose the file: never allowed
        if (kind == Cleaner.Kind.DUPLICATES && found.groupBy { it.group }.any { (_, copies) -> copies.all { it.file.absolutePath in ticked } }) {
            PlentyDialogs.show(this, getString(R.string.f_clean_duplicates), getString(R.string.f_clean_keep_one), getString(R.string.ok), {})
            return
        }
        PlentyDialogs.show(this, getString(R.string.f_clean_move_to_bin),
            getString(R.string.f_move_to_bin_question, resources.getQuantityString(R.plurals.delete_items, c.size, c.size)),
            getString(R.string.f_clean_move_to_bin), {
                ensureBackgroundThread {
                    val failed = FileBin.moveToBin(this, c.map { it.file })
                    val moved = c.filter { f -> failed.none { it.absolutePath == f.file.absolutePath } }
                    runOnUiThread {
                        toast(getString(R.string.f_clean_done, moved.size, moved.sumOf { it.size }.formatSize()))
                        FileBin.tell(this)
                        // what's gone comes off the list
                        found = found.filter { f -> moved.none { it.file.absolutePath == f.file.absolutePath } }
                        moved.forEach { ticked.remove(it.file.absolutePath) }
                        list.adapter?.notifyDataSetChanged()
                        updateTotal()
                        if (found.isEmpty()) finish()
                    }
                }
            }, getString(R.string.cancel))
    }

    private inner class Rows : RecyclerView.Adapter<RecyclerView.ViewHolder>() {
        override fun getItemCount() = found.size
        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = object : RecyclerView.ViewHolder(FrameLayout(parent.context).apply {
            layoutParams = RecyclerView.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT)
        }) {}

        override fun onBindViewHolder(holder: RecyclerView.ViewHolder, position: Int) {
            val f = found[position]
            val c = this@CleanReviewActivity
            val path = f.file.absolutePath
            val firstOfGroup = kind == Cleaner.Kind.DUPLICATES && (position == 0 || found[position - 1].group != f.group)
            val box = CheckBox(c).apply {
                isChecked = path in ticked
                buttonTintList = android.content.res.ColorStateList.valueOf(PlentyTheme.buttonColor(c))
                contentDescription = f.file.name
                isClickable = false
                isFocusable = false
            }
            val sub = listOf(
                f.size.formatSize(),
                DateUtils.getRelativeTimeSpanString(f.modified, System.currentTimeMillis(), DateUtils.DAY_IN_MILLIS).toString(),
                f.file.parentFile?.name ?: "",
            ).filter { it.isNotEmpty() }.joinToString(" · ")
            val row = FilesUi.row(c, box, f.file.name, sub, null) {
                if (path in ticked) ticked.remove(path) else ticked.add(path)
                notifyItemChanged(position)
                updateTotal()
            }
            val wrap = LinearLayout(c).apply { orientation = LinearLayout.VERTICAL }
            if (firstOfGroup) wrap.addView(PlentyUi.text(c, getString(R.string.f_dup_group, found.count { it.group == f.group }), 0.82f, PlentyTheme.textAccent(c), bold = true).apply {
                setPadding(dp(10), dp(14), dp(10), dp(4))
            })
            wrap.addView(row)
            (holder.itemView as FrameLayout).apply {
                removeAllViews()
                addView(wrap)
            }
        }
    }
}
