package org.plentysoftware.files.activities

import org.plentysoftware.files.storage.DocIndex

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import org.plentysoftware.files.R
import org.plentysoftware.files.clean.Cleaner
import org.plentysoftware.files.clouds.AccountFormActivity
import org.plentysoftware.files.clouds.AddCloudActivity
import org.plentysoftware.files.clouds.Clouds
import org.plentysoftware.files.clouds.RemoteActivity
import org.plentysoftware.files.extensions.config
import org.plentysoftware.files.helpers.RootHelpers
import org.plentysoftware.files.open.Opener
import org.plentysoftware.files.scan.ScanImage
import org.plentysoftware.files.scan.ScanSettings
import org.plentysoftware.files.share.ShareSettings
import org.plentysoftware.files.sync.FilesSync
import org.plentysoftware.settings.ConnectPage
import org.plentysoftware.settings.PlentySettingsScreen
import org.plentysoftware.settings.SettingsPage
import org.plentysoftware.settings.SettingsRow
import org.plentysoftware.settings.SettingsSection
import org.plentysoftware.settings.SharedPages
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.ask
import org.plentysoftware.ui.choose
import org.fossify.commons.dialogs.FilePickerDialog
import org.fossify.commons.extensions.humanizePath
import org.fossify.commons.extensions.toast

/** Plenty Files' settings: its own pages first, then the pages every Plenty app has, in the same layout. */
class SettingsActivity : SimpleActivity() {
    private lateinit var screen: PlentySettingsScreen

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        screen = PlentySettingsScreen(this, ::page) { row ->
            // a changed setting goes to Plenty Connect and to your other phone (if paired) soon
            FilesSync.changed(this)
            org.plentysoftware.sync.PlentySync.soon(this)
            if (SharedPages.changesLook(row, this)) recreate()
        }
        screen.onCreate()
    }

    override fun onResume() {
        super.onResume()
        screen.onResume()
    }

    private fun s(id: Int) = getString(id)

    private fun page(id: String): SettingsPage? = when (id) {
        PlentySettingsScreen.MAIN -> main()
        ACCOUNTS -> accounts()
        BROWSING -> browsing()
        CLEAN -> clean()
        SCANNER -> scanner()
        SHARING -> sharing()
        SAFE -> safe()
        SOON -> soon()
        // Plenty Connect keeps only Plenty Files' setup (settings and saved clouds), never files: said on the page.
        // Sync now runs Plenty Files' registered sync and shows how it went on the page itself.
        ConnectPage.ID -> ConnectPage.page(
            activity = this,
            kinds = listOf(FilesSync.SETTINGS to s(R.string.f_sync_kind)),
            syncNow = {},
            redraw = { screen.draw() },
            note = s(R.string.fs_connect_note),
        )
        SharedPages.YOUR_DATA -> SharedPages.yourData(this, note = s(R.string.fs_data_note))
        else -> SharedPages.shared(this, id) { screen.draw() }
    }

    private fun main(): SettingsPage {
        SharedPages.issuesUrl = "$REPO/issues"
        return SharedPages.main(
            context = this,
            icon = R.drawable.f_ic_folder,
            description = s(R.string.fs_desc),
            // Plenty Files' own settings, each a page of its own (no words under the rows, like every Plenty app)
            appSections = listOf(
                SettingsSection(s(R.string.fs_files), listOf(
                    SettingsRow.Page(s(R.string.fs_accounts), R.drawable.f_ic_cloud, ACCOUNTS),
                    SettingsRow.Page(s(R.string.fs_browsing), R.drawable.f_ic_folder, BROWSING),
                    SettingsRow.Page(s(R.string.fs_clean), R.drawable.f_ic_clean, CLEAN),
                    SettingsRow.Page(s(R.string.fs_scanner), R.drawable.f_ic_scan, SCANNER),
                    SettingsRow.Page(s(R.string.fs_sharing), R.drawable.f_ic_share, SHARING),
                    SettingsRow.Page(s(R.string.f_coming_soon), R.drawable.f_ic_star, SOON),
                )),
            ),
            // the safe folder sits with the rest of Privacy and security, as in every Plenty app
            privacyRows = listOf(SettingsRow.Page(s(R.string.fs_safe), R.drawable.f_ic_lock, SAFE)),
            // the one real advanced setting: root access, only on a phone that has root
            advanced = if (config.isRootAvailable) listOf(SettingsSection(null, listOf(rootRow()))) else emptyList(),
            helpUrl = "$REPO#help",
            about = SharedPages.AboutInfo(
                whatsNewUrl = "$REPO/releases",
                credits = CREDITS,
            ),
        )
    }

    private fun rootRow() = SettingsRow.Toggle(s(R.string.fs_root), s(R.string.fs_root_info), get = { config.enableRootAccess }, set = { on ->
        if (!on) config.enableRootAccess = false
        else RootHelpers(this).askRootIfNeeded { ok ->
            config.enableRootAccess = ok
            runOnUiThread { screen.draw() }
        }
    })

    // ------------------------------------------------------------------ Accounts and clouds

    private fun accounts(): SettingsPage {
        val rows = ArrayList<SettingsRow>()
        Clouds.all(this).forEach { a ->
            rows += SettingsRow.Action(a.name, value = { s(a.type.label) }, icon = R.drawable.f_ic_cloud) { act ->
                PlentyDialogs.choose(act, a.name, null, listOf(
                    PlentyChoice(s(R.string.fs_cloud_open)) { RemoteActivity.open(act, a.id) },
                    PlentyChoice(s(R.string.fs_cloud_edit)) { AccountFormActivity.edit(act, a.id) },
                    PlentyChoice(s(R.string.fs_cloud_remove), s(R.string.fs_cloud_remove_info), danger = true) {
                        Clouds.remove(this, a.id)
                        FilesSync.changed(this)
                        screen.draw()
                    },
                ))
            }
        }
        rows += SettingsRow.Action(s(R.string.f_add_cloud), icon = R.drawable.f_ic_cloud_add) { it.startActivity(Intent(it, AddCloudActivity::class.java)) }
        return SettingsPage(ACCOUNTS, s(R.string.fs_accounts), R.drawable.f_ic_cloud, s(R.string.fs_accounts_desc), listOf(
            SettingsSection(null, rows),
            SettingsSection(null, listOf(SettingsRow.Note(s(R.string.fs_accounts_note)))),
        ))
    }

    // ------------------------------------------------------------------ Browsing

    private fun browsing() = SettingsPage(BROWSING, s(R.string.fs_browsing), R.drawable.f_ic_folder, s(R.string.fs_browsing_desc), listOf(
        SettingsSection(s(R.string.fs_in_folders), listOf(
            SettingsRow.Toggle(s(R.string.fs_show_hidden), s(R.string.fs_show_hidden_info), get = { config.showHidden }, set = { config.showHidden = it }),
            SettingsRow.Action(s(R.string.fs_home_folder), s(R.string.fs_home_folder_info), value = { humanizePath(config.homeFolder) }) {
                FilePickerDialog(this, config.homeFolder, pickFile = false, showFAB = true) { path ->
                    config.homeFolder = path
                    screen.draw()
                }
            },
            SettingsRow.Toggle(s(R.string.fs_back_twice), null, get = { config.pressBackTwice }, set = { config.pressBackTwice = it }),
            SettingsRow.Toggle(s(R.string.ix_setting), s(R.string.ix_setting_info), get = { DocIndex.enabled(this) }, set = { on ->
                DocIndex.setEnabled(this, on)
                screen.draw()
            }),
        )),
        SettingsSection(s(R.string.fs_opening), listOf(
            SettingsRow.Toggle(s(R.string.fs_open_as), s(R.string.fs_open_as_info), get = { Opener.enabled(this) }, set = { Opener.setEnabled(this, it) }),
            SettingsRow.Action(s(R.string.df_title), s(R.string.df_row_info)) { a ->
                a.startActivity(Intent(a, org.plentysoftware.files.open.DefaultsActivity::class.java))
            },
        )),
    ))

    // ------------------------------------------------------------------ Clean-up

    private fun clean() = SettingsPage(CLEAN, s(R.string.fs_clean), R.drawable.f_ic_clean, s(R.string.fs_clean_desc), listOf(
        SettingsSection(null, listOf(
            SettingsRow.Choice(s(R.string.fs_clean_large_size), s(R.string.fs_clean_large_info),
                options = { listOf(50, 100, 250, 500, 1000).map { it to if (it >= 1000) "1 GB" else "$it MB" } },
                get = { Cleaner.largeMb(this) }, set = { Cleaner.prefs(this).edit().putInt("plenty_files_large_mb", it).apply() }),
            SettingsRow.Choice(s(R.string.fs_clean_old_screens), s(R.string.fs_clean_old_screens_info),
                options = { listOf(7, 30, 90, 365).map { it to getString(R.string.fs_days, it) } },
                get = { Cleaner.screenshotDays(this) }, set = { Cleaner.prefs(this).edit().putInt("plenty_files_screens_days", it).apply() }),
            SettingsRow.Choice(s(R.string.fs_clean_old_downloads), s(R.string.fs_clean_old_downloads_info),
                options = { listOf(30, 90, 180, 365).map { it to getString(R.string.fs_days, it) } },
                get = { Cleaner.downloadDays(this) }, set = { Cleaner.prefs(this).edit().putInt("plenty_files_downloads_days", it).apply() }),
        )),
        SettingsSection(null, listOf(SettingsRow.Note(s(R.string.fs_clean_promise)))),
    ))

    // ------------------------------------------------------------------ Scanner

    private fun scanner() = SettingsPage(SCANNER, s(R.string.fs_scanner), R.drawable.f_ic_scan, s(R.string.fs_scanner_desc), listOf(
        SettingsSection(s(R.string.fs_scan_taking), listOf(
            SettingsRow.Toggle(s(R.string.fs_scan_auto), s(R.string.fs_scan_auto_info), get = { ScanSettings.autoCapture(this) }, set = { ScanSettings.setAutoCapture(this, it) }),
            SettingsRow.Choice(s(R.string.fs_scan_look), null,
                options = {
                    listOf(ScanImage.Look.AUTO to s(R.string.s_look_auto), ScanImage.Look.COLOUR to s(R.string.s_look_colour),
                        ScanImage.Look.GREY to s(R.string.s_look_grey), ScanImage.Look.BLACK_WHITE to s(R.string.s_look_bw))
                },
                get = { ScanSettings.look(this) }, set = { ScanSettings.setLook(this, it) }),
        )),
        SettingsSection(s(R.string.fs_scan_saving), listOf(
            SettingsRow.Choice(s(R.string.fs_scan_format), null,
                options = { listOf("pdf" to s(R.string.s_as_pdf), "jpg" to s(R.string.s_as_jpg), "png" to s(R.string.s_as_png)) },
                get = { ScanSettings.format(this) }, set = { ScanSettings.setFormat(this, it) }),
            SettingsRow.Toggle(s(R.string.s_text_layer), s(R.string.s_text_layer_info), get = { ScanSettings.selectable(this) }, set = { ScanSettings.setSelectable(this, it) }),
            SettingsRow.Choice(s(R.string.fs_scan_page), s(R.string.fs_scan_page_info),
                options = { listOf("a4" to "A4", "letter" to "US Letter", "fit" to s(R.string.fs_scan_page_fit)) },
                get = { ScanSettings.pageSize(this) }, set = { ScanSettings.setPageSize(this, it) }),
            SettingsRow.Action(s(R.string.fs_scan_folder), value = { humanizePath(ScanSettings.folder(this).absolutePath) }) {
                FilePickerDialog(this, ScanSettings.folder(this).absolutePath, pickFile = false, showFAB = true) { path ->
                    ScanSettings.setFolder(this, java.io.File(path))
                    screen.draw()
                }
            },
        )),
    ))

    // ------------------------------------------------------------------ Sharing

    private fun sharing() = SettingsPage(SHARING, s(R.string.fs_sharing), R.drawable.f_ic_share, s(R.string.fs_sharing_desc), listOf(
        SettingsSection(null, listOf(
            SettingsRow.Action(s(R.string.fs_device_name), s(R.string.fs_device_name_info), value = { ShareSettings.name(this) }) { a ->
                PlentyDialogs.ask(a, s(R.string.fs_device_name), s(R.string.fs_device_name), ShareSettings.name(this)) {
                    ShareSettings.setName(this, it)
                    FilesSync.changed(this)
                    screen.draw()
                }
            },
            SettingsRow.Toggle(s(R.string.fs_visible), s(R.string.fs_visible_info), get = { ShareSettings.visible(this) }, set = { ShareSettings.setVisible(this, it) }),
            SettingsRow.Toggle(s(R.string.fs_localsend), s(R.string.fs_localsend_info), get = { ShareSettings.localSend(this) }, set = { ShareSettings.setLocalSend(this, it) }),
            SettingsRow.Action(s(R.string.fs_save_received), value = { humanizePath(ShareSettings.receiveFolder(this).absolutePath) }) {
                FilePickerDialog(this, ShareSettings.receiveFolder(this).absolutePath, pickFile = false, showFAB = true) { path ->
                    ShareSettings.setReceiveFolder(this, java.io.File(path))
                    screen.draw()
                }
            },
        )),
        SettingsSection(null, listOf(SettingsRow.Note(s(R.string.fs_sharing_note)))),
    ))

    // ------------------------------------------------------------------ Safe folder

    private fun safe() = SettingsPage(SAFE, s(R.string.fs_safe), R.drawable.f_ic_lock, s(R.string.fs_safe_desc), listOf(
        SettingsSection(null, listOf(
            SettingsRow.Note(s(R.string.fs_safe_note)),
            SettingsRow.Action(s(R.string.fs_safe_open), icon = R.drawable.f_ic_lock) { a ->
                a.startActivity(Intent(a, MainActivity::class.java).putExtra(MainActivity.EXTRA_OPEN_SAFE, true)
                    .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP or Intent.FLAG_ACTIVITY_SINGLE_TOP))
            },
        )),
    ))

    // ------------------------------------------------------------------ Coming soon

    private fun soon() = SettingsPage(SOON, s(R.string.f_coming_soon), R.drawable.f_ic_star, s(R.string.fs_soon_desc), listOf(
        SettingsSection(s(R.string.fs_soon_clouds), listOf(
            soonRow(R.string.f_soon_big_clouds, R.string.f_soon_big_clouds_info),
            soonRow(R.string.f_soon_proton, R.string.f_soon_proton_info),
        )),
        SettingsSection(s(R.string.fs_soon_more), listOf(
            soonRow(R.string.f_soon_sync, R.string.f_soon_sync_info),
            soonRow(R.string.f_soon_vault, R.string.f_soon_vault_info),
            soonRow(R.string.fs_soon_wifi, R.string.fs_soon_wifi_info),
            soonRow(R.string.fs_soon_plenty, R.string.fs_soon_plenty_info),
        )),
    ))

    private fun soonRow(title: Int, info: Int) = SettingsRow.Action(s(title), s(info), value = { s(R.string.f_soon) }) { a ->
        PlentyDialogs.show(a, s(title), s(info), s(org.fossify.commons.R.string.ok), {})
    }

    companion object {
        const val ACCOUNTS = "accounts"
        const val BROWSING = "browsing"
        const val CLEAN = "clean"
        const val SCANNER = "scanner"
        const val SHARING = "sharing"
        const val SAFE = "safe"
        const val SOON = "soon"
        private const val REPO = "https://github.com/plentysoftware/plenty-files"

        /** The open-source projects Plenty Files is built with (after Fossify, which the About page always lists). */
        private val CREDITS = listOf(
            "LocalSend (its open sharing protocol)" to "https://github.com/localsend/protocol",
            "PdfBox-Android" to "https://github.com/TomRoush/PdfBox-Android",
            "smbj" to "https://github.com/hierynomus/smbj",
            "SSHJ" to "https://github.com/hierynomus/sshj",
            "Apache Commons Net" to "https://commons.apache.org/proper/commons-net/",
            "OkHttp" to "https://square.github.io/okhttp/",
            "Bouncy Castle" to "https://www.bouncycastle.org/",
            "Zip4j" to "https://github.com/srikanth-lingala/zip4j",
            "ZXing" to "https://github.com/zxing/zxing",
            "AndroidX CameraX and Media3" to "https://developer.android.com/jetpack/androidx",
            "Tesseract4Android" to "https://github.com/adaptech-cz/Tesseract4Android",
            "libarchive-android" to "https://github.com/zhanghai/libarchive-android",
            "commonmark-java" to "https://github.com/commonmark/commonmark-java",
        )

        fun open(activity: Activity) = activity.startActivity(Intent(activity, SettingsActivity::class.java))
    }
}
