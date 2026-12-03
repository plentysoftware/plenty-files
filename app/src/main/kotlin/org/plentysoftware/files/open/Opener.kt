package org.plentysoftware.files.open

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import org.plentysoftware.files.activities.DecompressActivity
import org.plentysoftware.files.activities.ReadTextActivity
import java.io.File
import java.util.Locale

/**
 * Which files open in Plenty Files itself: PDFs in the PDF viewer and editor, text and Markdown in the editor, zip
 * files to look inside. Everything else goes to the app Android picks. Settings, Browsing can turn this off.
 */
object Opener {
    private const val PREF = "plenty_files_open_own"

    fun enabled(c: Context) = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE).getBoolean(PREF, true)
    fun setEnabled(c: Context, on: Boolean) = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE).edit().putBoolean(PREF, on).apply()

    private val TEXT = setOf("txt", "md", "markdown", "csv", "json", "xml", "log", "ini", "conf", "cfg", "yaml", "yml", "toml", "properties", "sh", "py", "js", "kt", "java", "css", "html", "htm", "srt", "vtt")

    fun kind(file: File, mime: String?): String? {
        val ext = file.extension.lowercase(Locale.ROOT)
        return when {
            ext == "pdf" || mime == "application/pdf" -> "pdf"
            ext in TEXT || mime?.startsWith("text/") == true -> "text"
            ext == "zip" -> "zip"
            else -> null
        }
    }

    /** Opens [file] in Plenty Files if it's one of its kinds; null if it's for another app. */
    fun open(activity: Activity, file: File, mime: String?): Unit? {
        if (!enabled(activity)) return null
        val uri = Uri.fromFile(file)
        val intent = when (kind(file, mime)) {
            "pdf" -> Intent(activity, org.plentysoftware.files.pdf.PdfActivity::class.java).setData(uri)
            "text" -> Intent(activity, ReadTextActivity::class.java).setAction(Intent.ACTION_VIEW).setData(uri)
            "zip" -> Intent(activity, DecompressActivity::class.java).setAction(Intent.ACTION_VIEW).setData(uri)
            else -> return null
        }
        return try {
            activity.startActivity(org.plentysoftware.files.security.Inbound.mark(activity, intent))
        } catch (_: Exception) {
            null
        }
    }
}
