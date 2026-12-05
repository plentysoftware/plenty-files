package org.plentysoftware.files.open

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.text.format.DateFormat
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.core.view.ViewCompat
import com.google.android.material.bottomsheet.BottomSheetBehavior
import com.google.android.material.bottomsheet.BottomSheetDialog
import org.fossify.commons.extensions.formatSize
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.files.R
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyUi
import java.io.File
import java.io.InputStream
import java.security.MessageDigest
import java.util.Date

/**
 * File info: name, type, size, where it is, when it changed, and on request its SHA-256 checksum (to check a
 * download is the real thing). An app (APK) also shows its name, package, version and what it asks for, before
 * you install it.
 */
object FileInfo {
    fun show(activity: Activity, file: File?, uri: Uri?, name: String, size: Long, action: Pair<String, () -> Unit>? = null) {
        val c: Context = activity
        val dp = { v: Int -> PlentyUi.dp(c, v) }
        val d = BottomSheetDialog(c)
        val box = LinearLayout(c).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(16), dp(10), dp(16), dp(24))
            background = PlentyUi.rounded(c, c.getProperBackgroundColor(), 28, bottom = false)
        }
        box.addView(View(c).apply {
            background = PlentyUi.rounded(c, PlentyTheme.mix(c.getProperTextColor(), c.getProperBackgroundColor(), 0.7f), 3)
        }, LinearLayout.LayoutParams(dp(36), dp(5)).apply { gravity = Gravity.CENTER_HORIZONTAL; bottomMargin = dp(12) })
        box.addView(PlentyUi.text(c, name, 1.2f, bold = true).apply {
            setPadding(dp(4), 0, dp(4), dp(12))
            ViewCompat.setAccessibilityHeading(this, true)
        })
        val rows = ArrayList<View>()
        fun fact(label: Int, value: String) = rows.add(FilesUi.row(c, null, c.getString(label), value, null, null).apply {
            (getChildAt(0) as? LinearLayout)?.getChildAt(1)?.let { (it as TextView).maxLines = 4; it.setTextIsSelectable(true) }
        })
        val ext = name.substringAfterLast('.', "").lowercase()
        fact(R.string.fi_type, Kinds.describe(c, ext))
        if (file?.isDirectory == true) {
            val n = file.list()?.size ?: 0
            fact(R.string.fi_items, c.resources.getQuantityString(R.plurals.fi_n_items, n, n))
        } else fact(R.string.fi_size, "${size.formatSize()} (${"%,d".format(size)} bytes)")
        if (file != null) {
            fact(R.string.fi_where, file.parent ?: "")
            if (file.lastModified() > 0) fact(R.string.fi_changed,
                DateFormat.getLongDateFormat(c).format(Date(file.lastModified())) + ", " + DateFormat.getTimeFormat(c).format(Date(file.lastModified())))
        }
        // the checksum is worked out only when asked (a big file takes a while)
        if (file?.isDirectory != true) {
            val hashValue = PlentyUi.text(c, c.getString(R.string.fi_hash_tap), 0.82f, PlentyTheme.textAccent(c), bold = true).apply { setTextIsSelectable(false) }
            lateinit var hashRow: LinearLayout
            hashRow = FilesUi.row(c, FilesUi.accentTile(c, R.drawable.f_ic_hash), c.getString(R.string.fi_hash), null, null) {
                if (hashValue.tag == "done") {
                    (c.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("SHA-256", hashValue.text))
                    c.toast(R.string.ts_copied)
                    return@row
                }
                if (hashValue.tag == "working") return@row
                hashValue.tag = "working"
                hashValue.text = c.getString(R.string.fi_hash_working)
                ensureBackgroundThread {
                    val h = try {
                        (file?.inputStream() ?: uri?.let { c.contentResolver.openInputStream(it) })?.use { sha256(it) }
                    } catch (_: Exception) {
                        null
                    }
                    activity.runOnUiThread {
                        hashValue.tag = if (h != null) "done" else null
                        hashValue.text = h ?: c.getString(R.string.fi_hash_failed)
                        hashValue.setTextColor(c.getProperTextColor())
                        hashValue.typeface = android.graphics.Typeface.MONOSPACE
                        hashRow.contentDescription = c.getString(R.string.fi_hash) + ", " + (h ?: "")
                    }
                }
            }
            (hashRow.getChildAt(1) as LinearLayout).addView(hashValue)
            rows.add(hashRow)
        }
        if (ext == "apk" && file != null) apkRows(c, file)?.let { rows.addAll(it) }
        if (action != null) box.addView(FilesUi.button(c, action.first, R.drawable.f_ic_download, true) {
            d.dismiss()
            action.second()
        }, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT).apply { bottomMargin = dp(12) })
        box.addView(FilesUi.cardOf(c, rows))
        d.setContentView(ScrollView(c).apply { addView(box) })
        d.setOnShowListener {
            d.findViewById<View>(com.google.android.material.R.id.design_bottom_sheet)?.let {
                it.setBackgroundColor(android.graphics.Color.TRANSPARENT)
                BottomSheetBehavior.from(it).state = BottomSheetBehavior.STATE_EXPANDED
            }
        }
        d.show()
    }

    fun sha256(input: InputStream): String {
        val md = MessageDigest.getInstance("SHA-256")
        val buf = ByteArray(256 * 1024)
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            md.update(buf, 0, n)
        }
        return md.digest().joinToString("") { "%02x".format(it) }
    }

    /** What an APK is before you install it: its name, package, version, the Android it needs and what it asks for. */
    private fun apkRows(c: Context, file: File): List<View>? {
        val pm = c.packageManager
        val flags = PackageManager.GET_PERMISSIONS
        val info = try {
            if (Build.VERSION.SDK_INT >= 33) pm.getPackageArchiveInfo(file.absolutePath, PackageManager.PackageInfoFlags.of(flags.toLong()))
            else @Suppress("DEPRECATION") pm.getPackageArchiveInfo(file.absolutePath, flags)
        } catch (_: Exception) {
            null
        } ?: return null
        val app = info.applicationInfo ?: return null
        app.sourceDir = file.absolutePath
        app.publicSourceDir = file.absolutePath
        val label = try {
            app.loadLabel(pm).toString()
        } catch (_: Exception) {
            info.packageName
        }
        val installed = try {
            pm.getPackageInfo(info.packageName, 0).versionName
        } catch (_: Exception) {
            null
        }
        val perms = info.requestedPermissions?.map { it.substringAfterLast('.').replace('_', ' ').lowercase().replaceFirstChar { ch -> ch.uppercase() } }?.sorted() ?: emptyList()
        val out = ArrayList<View>()
        fun fact(label: Int, value: String) = out.add(FilesUi.row(c, null, c.getString(label), value, null, null).apply {
            (getChildAt(0) as? LinearLayout)?.getChildAt(1)?.let { (it as TextView).maxLines = 30 }
        })
        fact(R.string.fi_app, label)
        fact(R.string.fi_package, info.packageName)
        fact(R.string.fi_version, info.versionName ?: "?")
        fact(R.string.fi_installed, installed ?: c.getString(R.string.fi_not_installed))
        if (Build.VERSION.SDK_INT >= 24) fact(R.string.fi_needs_android, androidName(app.minSdkVersion))
        fact(R.string.fi_permissions, if (perms.isEmpty()) c.getString(R.string.fi_no_permissions) else perms.joinToString("\n"))
        return out
    }

    private fun androidName(sdk: Int) = when {
        sdk >= 36 -> "Android 16"
        sdk >= 35 -> "Android 15"
        sdk >= 34 -> "Android 14"
        sdk >= 33 -> "Android 13"
        sdk >= 31 -> "Android 12"
        sdk >= 30 -> "Android 11"
        sdk >= 29 -> "Android 10"
        sdk >= 28 -> "Android 9"
        sdk >= 26 -> "Android 8"
        sdk >= 24 -> "Android 7"
        else -> "Android 6 or older"
    } + " or newer"
}
