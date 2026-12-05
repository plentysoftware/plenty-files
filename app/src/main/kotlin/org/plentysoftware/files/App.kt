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
    }
}
