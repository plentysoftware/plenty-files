package org.plentysoftware.files.open

import android.app.Activity
import android.content.Intent
import androidx.core.content.FileProvider
import org.fossify.commons.extensions.toast
import org.plentysoftware.files.R
import java.io.File

/** Tapping an app (APK): what it is, its version, what it asks for and its checksum, then Install if you want it. */
object ApkSheet {
    fun show(activity: Activity, file: File) {
        FileInfo.show(activity, file, null, file.name, file.length(), activity.getString(R.string.ap_install) to { install(activity, file) })
    }

    private fun install(activity: Activity, file: File) {
        val uri = try {
            FileProvider.getUriForFile(activity, "${activity.packageName}.provider", file)
        } catch (_: Exception) {
            return activity.toast(R.string.dv_no_app)
        }
        try {
            activity.startActivity(Intent(Intent.ACTION_VIEW).setDataAndType(uri, "application/vnd.android.package-archive")
                .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK))
        } catch (_: Exception) {
            activity.toast(R.string.dv_no_app)
        }
    }
}
