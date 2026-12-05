package org.plentysoftware.files.ui

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.activity.result.contract.ActivityResultContract
import org.plentysoftware.files.activities.MainActivity

/**
 * Picking files to send with Plenty Files' own Browse (same look, your favourites and clouds), instead of Android's
 * picker. If it can't open for some reason, Android's picker is used.
 */
class OwnPicker : ActivityResultContract<Unit, List<Uri>>() {
    override fun createIntent(context: Context, input: Unit): Intent =
        org.plentysoftware.files.security.Inbound.mark(context, Intent(Intent.ACTION_GET_CONTENT)
            .setClass(context, MainActivity::class.java)
            .setType("*/*")
            .addCategory(Intent.CATEGORY_OPENABLE)
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true))

    override fun parseResult(resultCode: Int, intent: Intent?): List<Uri> {
        if (resultCode != Activity.RESULT_OK || intent == null) return emptyList()
        val out = ArrayList<Uri>()
        intent.clipData?.let { c -> for (i in 0 until c.itemCount) c.getItemAt(i).uri?.let { out.add(it) } }
        if (out.isEmpty()) intent.data?.let { out.add(it) }
        return out
    }
}
