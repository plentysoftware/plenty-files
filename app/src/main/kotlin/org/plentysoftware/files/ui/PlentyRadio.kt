package org.plentysoftware.files.ui

import android.app.Activity
import org.fossify.commons.models.RadioItem
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyListItem
import org.plentysoftware.ui.list

/**
 * Fossify's radio-button picker (RadioGroupDialog), drawn as the shared Plenty picker instead: settings-style rows, a
 * tick on the current choice (read out as selected), Cancel at the bottom. The same arguments as Fossify's, so every
 * picker in the app looks and works the same as the rest of the family.
 */
class PlentyRadio(
    activity: Activity,
    items: ArrayList<RadioItem>,
    checkedItemId: Int = -1,
    titleId: Int = 0,
    @Suppress("UNUSED_PARAMETER") showOKButton: Boolean = false,
    cancelCallback: (() -> Unit)? = null,
    callback: (newValue: Any) -> Unit,
) {
    init {
        var picked = false
        val rows = items.map { item ->
            PlentyListItem(item.title, picked = item.id == checkedItemId) {
                picked = true
                callback(item.value)
            }
        }
        val dialog = PlentyDialogs.list(activity, if (titleId != 0) activity.getString(titleId) else null, null, rows)
        if (dialog == null) {
            cancelCallback?.invoke()
        } else if (cancelCallback != null) {
            // Cancel, Back or a tap outside: nothing was picked
            dialog.setOnDismissListener { if (!picked) cancelCallback() }
        }
    }
}
