package org.plentysoftware.files

import com.github.ajalt.reprint.core.Reprint
import org.plentysoftware.files.storage.FileBin
import org.fossify.commons.FossifyApp
import org.fossify.commons.helpers.ensureBackgroundThread

/** Plenty Files' application (Fossify's, which sets up the shared Plenty code). */
class App : FossifyApp() {
    override val isAppLockFeatureAvailable = true

    override fun onCreate() {
        super.onCreate()
        Reprint.initialize(this)
        // the recycle bin: how files go back, and clearing out what's been there 30 days
        FileBin.register(this)
        ensureBackgroundThread { FileBin.sweep(this) }
        // Plenty Connect keeps only Plenty Files' settings and saved clouds (never files), so a new phone is set up in one scan
        org.plentysoftware.files.sync.FilesSync.register(this)
        // search inside documents: the list of words is brought up to date now and then in the background
        org.plentysoftware.files.storage.DocIndex.schedule(this)
        settingsFile()
        // Your data's Export and Move to a new phone: your saved clouds too (never their passwords, never files)
        org.plentysoftware.share.PlentyData.app = org.plentysoftware.files.data.FilesData
        // Files keeps its setup on Plenty Connect its own way (FilesSync's "files-<person>" settings record)
        org.plentysoftware.connect.ConnectSettingsCopy.enabled = false
        // Sync with your other phone, or through a folder: Plenty Files' settings only (never files)
        org.plentysoftware.sync.PlentySync.register(this, org.plentysoftware.sync.PlentySync.settingsSource())
        // Settings › Permissions: what each one is for, in Plenty Files' words
        org.plentysoftware.settings.PlentyPermissions.why = mapOf(
            org.plentysoftware.settings.PlentyPermissions.ALL_FILES to getString(R.string.fs_why_all_files),
            org.plentysoftware.settings.PlentyPermissions.STORAGE to getString(R.string.fs_why_storage),
            org.plentysoftware.settings.PlentyPermissions.CAMERA to getString(R.string.fs_why_camera),
            org.plentysoftware.settings.PlentyPermissions.NOTIFICATIONS to getString(R.string.fs_why_notifications),
        )
    }

    /**
     * Plenty Files keeps all its own settings in the shared settings file ("Prefs"). Each is listed with its default,
     * so settings files, Move your data and phone sync give a new phone every one of them, not only the ones it
     * already has. Settings about this phone (its folders, its name for nearby sharing, how many columns fit its
     * screen) are this phone's own: never in a settings file, Move or phone sync, and never taken from one.
     */
    private fun settingsFile() {
        val file = org.plentysoftware.settings.PlentySettingsFile
        val main = file.MAIN_FILE
        file.addDefaults(main, mapOf(
            // Browsing
            org.plentysoftware.files.helpers.SHOW_HIDDEN to false,
            org.plentysoftware.files.helpers.PRESS_BACK_TWICE to true,
            org.plentysoftware.files.helpers.DISPLAY_FILE_NAMES to true,
            org.plentysoftware.files.helpers.SHOW_TABS to org.plentysoftware.files.helpers.ALL_TABS_MASK,
            org.plentysoftware.files.helpers.EDITOR_TEXT_ZOOM to 1.2f,
            "plenty_files_search_inside" to true,
            "plenty_files_open_own" to true,
            // Clean up
            "plenty_files_large_mb" to 100,
            "plenty_files_screens_days" to 30,
            "plenty_files_downloads_days" to 90,
            // Scanner
            "plenty_files_scan_auto" to false,
            "plenty_files_scan_look" to org.plentysoftware.files.scan.ScanImage.Look.AUTO.name,
            "plenty_files_scan_format" to "pdf",
            "plenty_files_scan_text" to true,
            "plenty_files_scan_page" to "a4",
            // Sharing
            "plenty_files_share_visible" to true,
            "plenty_files_share_localsend" to true,
        ))
        // the scanner's choices are words: only ones Plenty Files knows are taken from a file
        org.plentysoftware.settings.PlentySettingsRules.appTextRules = org.plentysoftware.settings.PlentySettingsRules.appTextRules + mapOf(
            "plenty_files_scan_format" to { v: String -> v in setOf("pdf", "jpg", "png") },
            "plenty_files_scan_page" to { v: String -> v in setOf("a4", "letter", "fit") },
            "plenty_files_scan_look" to { v: String -> org.plentysoftware.files.scan.ScanImage.Look.entries.any { it.name == v } },
        )
        // this phone's own: never in a settings file, Move or phone sync, and never taken from one
        file.phoneOnly(
            main,
            org.plentysoftware.files.helpers.HOME_FOLDER, "plenty_files_scan_folder", "plenty_files_share_folder", "plenty_files_share_name",
            org.plentysoftware.files.helpers.FILE_COLUMN_CNT, org.plentysoftware.files.helpers.FILE_LANDSCAPE_COLUMN_CNT,
            org.plentysoftware.files.helpers.TEMPORARILY_SHOW_HIDDEN, "plenty_files_search_inside_at",
        )
    }
}
