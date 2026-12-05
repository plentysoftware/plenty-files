package org.plentysoftware.files.scan

import android.content.Context
import java.io.File

/** How scans are saved (Settings, Scanner). */
object ScanSettings {
    private fun prefs(c: Context) = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE)

    fun folder(c: Context): File = prefs(c).getString("plenty_files_scan_folder", null)?.let { File(it) } ?: ScanPage.defaultFolder()
    fun setFolder(c: Context, f: File) = prefs(c).edit().putString("plenty_files_scan_folder", f.absolutePath).apply()

    /** "pdf", "jpg" or "png". */
    fun format(c: Context) = prefs(c).getString("plenty_files_scan_format", "pdf") ?: "pdf"
    fun setFormat(c: Context, f: String) = prefs(c).edit().putString("plenty_files_scan_format", f).apply()

    fun look(c: Context) = try {
        ScanImage.Look.valueOf(prefs(c).getString("plenty_files_scan_look", ScanImage.Look.AUTO.name)!!)
    } catch (_: Exception) {
        ScanImage.Look.AUTO
    }

    fun setLook(c: Context, l: ScanImage.Look) = prefs(c).edit().putString("plenty_files_scan_look", l.name).apply()

    /** Read the words on each page and lay them under the picture, so the PDF's text can be selected and searched. */
    fun selectable(c: Context) = prefs(c).getBoolean("plenty_files_scan_text", true)
    fun setSelectable(c: Context, on: Boolean) = prefs(c).edit().putBoolean("plenty_files_scan_text", on).apply()

    fun autoCapture(c: Context) = prefs(c).getBoolean("plenty_files_scan_auto", false)
    fun setAutoCapture(c: Context, on: Boolean) = prefs(c).edit().putBoolean("plenty_files_scan_auto", on).apply()

    /** Page size for PDFs: "a4", "letter" or "fit" (the scan's own shape). */
    fun pageSize(c: Context) = prefs(c).getString("plenty_files_scan_page", "a4") ?: "a4"
    fun setPageSize(c: Context, s: String) = prefs(c).edit().putString("plenty_files_scan_page", s).apply()
}
