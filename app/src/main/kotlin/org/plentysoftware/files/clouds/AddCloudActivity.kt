package org.plentysoftware.files.clouds

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.view.Gravity
import android.view.View
import android.widget.GridLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.activity.result.contract.ActivityResultContracts
import org.plentysoftware.files.R
import org.plentysoftware.files.activities.FilesBaseActivity
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.choose
import org.plentysoftware.ui.PlentyUi
import org.fossify.commons.extensions.toast
import java.util.UUID

/**
 * Add a cloud or share, as designed: the centred card, then tiles in groups (self-hosted, online clouds, home
 * network and servers, something else), and a note on what's kept where. Search narrows the tiles.
 */
class AddCloudActivity : FilesBaseActivity() {
    private class Choice(val name: String, val mark: String, val colour: String, val group: Int, val pick: () -> Unit)

    private var query = ""

    private val pickTree = registerForActivityResult(ActivityResultContracts.OpenDocumentTree()) { uri: Uri? ->
        if (uri != null) addTree(uri)
    }

    private val pickRclone = registerForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri != null) RcloneImport.run(this, uri)
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setupPage(null)
        top.enableSearch(getString(R.string.c_search)) {
            query = it.trim().lowercase()
            draw()
        }
        draw()
    }

    private fun choices(): List<Choice> {
        fun form(t: CloudType) = { AccountFormActivity.open(this, t) }
        return listOf(
            Choice(getString(R.string.c_nextcloud), "Nc", "blue", R.string.c_group_self_hosted, form(CloudType.NEXTCLOUD)),
            Choice(getString(R.string.c_opencloud), "Oc", "blue", R.string.c_group_self_hosted, form(CloudType.OPENCLOUD)),
            Choice(getString(R.string.c_owncloud), "oC", "blue", R.string.c_group_self_hosted, form(CloudType.OWNCLOUD)),
            Choice(getString(R.string.c_seafile), "Sf", "blue", R.string.c_group_self_hosted, form(CloudType.SEAFILE)),
            Choice(getString(R.string.c_google_drive), "GD", "green", R.string.c_group_online) { viaApp(getString(R.string.c_google_drive)) },
            Choice(getString(R.string.c_onedrive), "OD", "green", R.string.c_group_online) { viaApp(getString(R.string.c_onedrive)) },
            Choice(getString(R.string.c_dropbox), "Db", "green", R.string.c_group_online) { viaApp(getString(R.string.c_dropbox)) },
            Choice(getString(R.string.c_proton), "PD", "green", R.string.c_group_online) {
                PlentyDialogs.show(this, getString(R.string.c_proton), getString(R.string.f_soon_proton_info), getString(R.string.ok), {})
            },
            Choice(getString(R.string.c_smb), "SMB", "ochre", R.string.c_group_network, form(CloudType.SMB)),
            Choice(getString(R.string.c_webdav), "DAV", "ochre", R.string.c_group_network, form(CloudType.WEBDAV)),
            Choice(getString(R.string.c_sftp), "SSH", "ochre", R.string.c_group_network, form(CloudType.SFTP)),
            Choice(getString(R.string.c_ftp), "FTP", "ochre", R.string.c_group_network, form(CloudType.FTP)),
            Choice(getString(R.string.c_own_service), "+", "accent", R.string.c_group_other) { ownService() },
            Choice(getString(R.string.c_s3), "S3", "accent", R.string.c_group_other, form(CloudType.S3)),
            Choice(getString(R.string.c_rclone), "rc", "accent", R.string.c_group_other) {
                PlentyDialogs.show(this, getString(R.string.c_rclone), getString(R.string.c_rclone_info), getString(R.string.c_pick_folder).let { getString(R.string.f_access_go) }, {
                    try {
                        pickRclone.launch(arrayOf("*/*"))
                    } catch (_: Exception) {
                        toast(org.fossify.commons.R.string.system_service_disabled)
                    }
                }, getString(R.string.cancel))
            },
            Choice(getString(R.string.f_other_apps_folder), "App", "accent", R.string.c_group_other) { launchTree() },
        )
    }

    private fun draw() {
        column.removeAllViews()
        if (query.isEmpty()) column.addView(headerCard())
        val all = choices().filter { query.isEmpty() || it.name.lowercase().contains(query) }
        for (group in listOf(R.string.c_group_self_hosted, R.string.c_group_online, R.string.c_group_network, R.string.c_group_other)) {
            val items = all.filter { it.group == group }
            if (items.isEmpty()) continue
            column.addView(PlentyUi.text(this, getString(group), 0.9f, PlentyTheme.textAccent(this), bold = true).apply {
                setPadding(dp(8), dp(20), dp(8), dp(8))
                androidx.core.view.ViewCompat.setAccessibilityHeading(this, true)
            })
            column.addView(grid(items))
        }
        if (query.isEmpty()) {
            val note = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL
                setPadding(dp(16), dp(14), dp(16), dp(14))
            }
            PlentyUi.card(note, 20)
            note.addView(android.widget.ImageView(this).apply {
                setImageResource(R.drawable.f_ic_lock)
                imageTintList = android.content.res.ColorStateList.valueOf(PlentyTheme.textAccent(this@AddCloudActivity))
            }, LinearLayout.LayoutParams(dp(20), dp(20)).apply { marginEnd = dp(12); topMargin = dp(2) })
            note.addView(PlentyUi.text(this, getString(R.string.c_note), 0.85f), LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))
            column.addView(note, FilesUi.lp(top = dp(20)))
        }
    }

    private fun headerCard(): View {
        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(20), dp(20), dp(20), dp(20))
            isFocusable = true
            contentDescription = getString(R.string.c_add_title) + ". " + getString(R.string.c_add_desc)
        }
        PlentyUi.card(card, 22)
        card.addView(FilesUi.accentTile(this, R.drawable.f_ic_cloud_add, 56))
        card.addView(PlentyUi.text(this, getString(R.string.c_add_title), 1.3f, bold = true).apply {
            gravity = Gravity.CENTER
            setPadding(0, dp(12), 0, dp(4))
            androidx.core.view.ViewCompat.setAccessibilityHeading(this, true)
        })
        card.addView(PlentyUi.text(this, getString(R.string.c_add_desc), 0.9f).apply { gravity = Gravity.CENTER; alpha = 0.85f })
        return card
    }

    private fun grid(items: List<Choice>): View {
        val g = GridLayout(this).apply { columnCount = 4 }
        items.forEachIndexed { i, ch ->
            val colour = if (ch.colour == "accent") PlentyTheme.buttonColor(this) else FilesUi.ink(this, ch.colour)
            val tile = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                gravity = Gravity.CENTER_HORIZONTAL
                setPadding(dp(4), dp(12), dp(4), dp(10))
                minimumHeight = dp(92)
                isClickable = true
                isFocusable = true
                contentDescription = ch.name
                setOnClickListener { ch.pick() }
            }
            PlentyUi.card(tile, 18)
            tile.foreground = FilesUi.ripple(this)
            val mark = TextView(this).apply {
                text = ch.mark
                gravity = Gravity.CENTER
                textSize = if (ch.mark.length > 2) 11f else 13f
                setTypeface(typeface, android.graphics.Typeface.BOLD)
                if (ch.colour == "accent") {
                    setTextColor(PlentyTheme.onColor(colour))
                    background = PlentyUi.rounded(this@AddCloudActivity, colour, 11)
                } else {
                    setTextColor(colour)
                    background = PlentyUi.rounded(this@AddCloudActivity, (colour and 0x00FFFFFF) or 0x26000000, 11)
                }
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            }
            tile.addView(mark, LinearLayout.LayoutParams(dp(40), dp(40)))
            tile.addView(PlentyUi.text(this, ch.name, 0.75f, bold = true).apply {
                gravity = Gravity.CENTER
                maxLines = 2
                setPadding(0, dp(7), 0, 0)
                importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            })
            g.addView(tile, GridLayout.LayoutParams(GridLayout.spec(i / 4), GridLayout.spec(i % 4, 1f)).apply {
                width = 0
                setMargins(if (i % 4 == 0) 0 else dp(4), if (i < 4) 0 else dp(8), if (i % 4 == 3) 0 else dp(4), 0)
            })
        }
        return g
    }

    private fun viaApp(name: String) {
        PlentyDialogs.show(this, getString(R.string.c_via_app_title, name), getString(R.string.c_via_app_body, name),
            getString(R.string.c_pick_folder), { launchTree() }, getString(R.string.cancel))
    }

    private fun ownService() {
        org.plentysoftware.ui.PlentyDialogs.choose(this, getString(R.string.c_own_service), getString(R.string.c_own_service_info), listOf(
            org.plentysoftware.ui.PlentyChoice(getString(R.string.c_webdav)) { AccountFormActivity.open(this, CloudType.WEBDAV) },
            org.plentysoftware.ui.PlentyChoice(getString(R.string.c_smb)) { AccountFormActivity.open(this, CloudType.SMB) },
            org.plentysoftware.ui.PlentyChoice(getString(R.string.c_sftp)) { AccountFormActivity.open(this, CloudType.SFTP) },
            org.plentysoftware.ui.PlentyChoice(getString(R.string.c_ftp)) { AccountFormActivity.open(this, CloudType.FTP) },
            org.plentysoftware.ui.PlentyChoice(getString(R.string.c_s3)) { AccountFormActivity.open(this, CloudType.S3) },
        ))
    }

    private fun launchTree() {
        try {
            pickTree.launch(null)
        } catch (_: Exception) {
            toast(org.fossify.commons.R.string.system_service_disabled)
        }
    }

    private fun addTree(uri: Uri) {
        try {
            contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        } catch (_: Exception) {
            try {
                contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
            } catch (_: Exception) {
            }
        }
        val name = try {
            SafSource(this, uri).let { s -> s.folderName(s.root) }
        } catch (_: Exception) {
            null
        } ?: uri.lastPathSegment ?: getString(R.string.f_other_apps_folder)
        Clouds.put(this, CloudAccount(UUID.randomUUID().toString(), CloudType.SAF, name, uri.toString()), null)
        toast(getString(R.string.c_added, name))
        finish()
    }
}
