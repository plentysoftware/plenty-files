package org.plentysoftware.files.share

import android.content.Context
import android.os.Build
import android.os.Environment
import java.io.File

/** Settings, Sharing: this phone's name, whether phones nearby can see it, and where received files go. */
object ShareSettings {
    private fun prefs(c: Context) = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE)

    fun name(c: Context): String = prefs(c).getString("plenty_files_share_name", null)?.takeIf { it.isNotBlank() }
        // the name you gave the phone in Android's settings (About phone), else its model
        ?: try {
            android.provider.Settings.Global.getString(c.contentResolver, android.provider.Settings.Global.DEVICE_NAME)
        } catch (_: Exception) {
            null
        }?.trim()?.takeIf { it.isNotEmpty() }?.take(40)
        ?: (Build.MODEL ?: "Phone").trim()

    fun setName(c: Context, n: String) = prefs(c).edit().putString("plenty_files_share_name", n.trim().take(40)).apply()

    fun visible(c: Context) = prefs(c).getBoolean("plenty_files_share_visible", true)
    fun setVisible(c: Context, on: Boolean) = prefs(c).edit().putBoolean("plenty_files_share_visible", on).apply()

    fun localSend(c: Context) = prefs(c).getBoolean("plenty_files_share_localsend", true)
    fun setLocalSend(c: Context, on: Boolean) = prefs(c).edit().putBoolean("plenty_files_share_localsend", on).apply()

    fun receiveFolder(c: Context): File = prefs(c).getString("plenty_files_share_folder", null)?.let { File(it) }
        ?: File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "Plenty Files")

    fun setReceiveFolder(c: Context, f: File) = prefs(c).edit().putString("plenty_files_share_folder", f.absolutePath).apply()
}
