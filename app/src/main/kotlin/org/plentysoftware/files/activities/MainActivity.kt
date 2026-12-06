package org.plentysoftware.files.activities

import android.app.Activity
import android.content.ClipData
import android.content.Intent
import android.media.RingtoneManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.provider.Settings
import android.view.Gravity
import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.PopupMenu
import com.stericson.RootTools.RootTools
import org.plentysoftware.files.BuildConfig
import org.plentysoftware.files.R
import org.plentysoftware.files.clean.CleanPage
import org.plentysoftware.files.clouds.Clouds
import org.plentysoftware.files.dialogs.ChangeSortingDialog
import org.plentysoftware.files.dialogs.ChangeViewTypeDialog
import org.plentysoftware.files.dialogs.InsertFilenameDialog
import org.plentysoftware.files.extensions.config
import org.plentysoftware.files.extensions.tryOpenPathIntent
import org.plentysoftware.files.fragments.ItemsFragment
import org.plentysoftware.files.helpers.MAX_COLUMN_COUNT
import org.plentysoftware.files.helpers.RootHelpers
import org.plentysoftware.files.home.BrowseHome
import org.plentysoftware.files.scan.ScanPage
import org.plentysoftware.files.share.SharePage
import org.plentysoftware.files.storage.Places
import org.plentysoftware.theme.PlentyTheme
import org.plentysoftware.ui.PlentyBottomBar
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.PlentyTopBar
import org.plentysoftware.ui.choose
import org.plentysoftware.files.ui.PlentyRadio
import org.fossify.commons.extensions.appLockManager
import org.fossify.commons.extensions.getFilePublicUri
import org.fossify.commons.extensions.getMimeType
import org.fossify.commons.extensions.getProperBackgroundColor
import org.fossify.commons.extensions.getProperTextColor
import org.fossify.commons.extensions.getRealPathFromURI
import org.plentysoftware.files.safe.SafeFolder
import org.plentysoftware.files.security.Inbound
import org.fossify.commons.extensions.getStorageDirectories
import org.fossify.commons.extensions.handleHiddenFolderPasswordProtection
import org.fossify.commons.extensions.hasOTGConnected
import org.fossify.commons.extensions.hasPermission
import org.fossify.commons.extensions.hideKeyboard
import org.fossify.commons.extensions.humanizePath
import org.fossify.commons.extensions.internalStoragePath
import org.fossify.commons.extensions.isPathOnOTG
import org.fossify.commons.extensions.isPathOnSD
import org.fossify.commons.extensions.sdCardPath
import org.fossify.commons.extensions.setNavigationBarAppearance
import org.fossify.commons.extensions.setStatusBarAppearance
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.PERMISSION_WRITE_STORAGE
import org.fossify.commons.helpers.VIEW_TYPE_GRID
import org.fossify.commons.helpers.ensureBackgroundThread
import org.fossify.commons.models.RadioItem
import java.io.File

/**
 * Plenty Files' main screen, as designed: Clean, Browse, Scan and Share along the bottom, the coloured top bar
 * with the title, search and settings. Browse opens on its home (categories, collections, storage and clouds)
 * and turns into a folder view when a folder is opened, with back going up a folder and then home.
 *
 * When another app asks for a file (pick a file, save a file, pick a ringtone) it opens straight into folders,
 * without the bottom bar.
 */
class MainActivity : SimpleActivity(), BrowseHome.Actions {
    companion object {
        private const val BACK_PRESS_TIMEOUT = 5000L
        private const val PICKED_PATH = "picked_path"
        private const val SAFE_UNLOCKED_AT = "safe_unlocked_at"
        private const val TAB = "tab"
        const val CLEAN = "clean"
        const val BROWSE = "browse"
        const val SCAN = "scan"
        const val SHARE = "share"
        const val EXTRA_TAB = "plenty_files_tab"
        const val EXTRA_OPEN_PATH = "plenty_files_open_path"
        const val EXTRA_OPEN_SAFE = "plenty_files_open_safe"
        /** Opening a file from the safe folder in another app and coming straight back doesn't ask again. */
        private const val SAFE_RELOCK_MS = 2 * 60 * 1000L
    }

    private lateinit var root: FrameLayout
    private lateinit var topHolder: FrameLayout
    private lateinit var content: FrameLayout
    private lateinit var bottom: PlentyBottomBar
    private var top: PlentyTopBar? = null

    private lateinit var home: BrowseHome
    private lateinit var items: ItemsFragment
    private var clean: CleanPage? = null
    private var scan: ScanPage? = null
    private var share: SharePage? = null

    private var tab = BROWSE
    private var inFolder = false
    private var wasBackJustPressed = false
    private var askedAccess = false
    private var searchText = ""
    /** Unlocked with the fingerprint or screen lock; locks again when Plenty Files has been away a while. */
    private var safeUnlocked = false
    private var stoppedAt = 0L

    private val isPicker: Boolean
        get() = intent?.action in setOf(RingtoneManager.ACTION_RINGTONE_PICKER, Intent.ACTION_GET_CONTENT, Intent.ACTION_PICK, Intent.ACTION_CREATE_DOCUMENT)

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Clouds.load(this)
        buildLayout()
        // first open: welcome, privacy promise, bring in a backup, join the household server
        if (!isPicker) {
            org.plentysoftware.welcome.PlentyWelcome.privacyNote = getString(R.string.f_privacy_note_title) to getString(R.string.f_privacy_note)
            org.plentysoftware.welcome.PlentyWelcome.maybeShow(this)
        }
        tab = savedInstanceState?.getString(TAB) ?: intent?.getStringExtra(EXTRA_TAB) ?: BROWSE
        if (isPicker) tab = BROWSE
        bottom.setTabs(tabs(), tab)
        showTab(tab)

        if (savedInstanceState == null) {
            config.temporarilyShowHidden = false
            checkIfRootAvailable()
            checkInvalidFavorites()
        }
        setupItems()
        if (isPicker) {
            whenAllowed { openPath(config.homeFolder) }
        } else if (intent?.action == Intent.ACTION_VIEW && intent.data != null) {
            whenAllowed { openFromIntent(intent) }
        } else {
            intent?.getStringExtra(EXTRA_OPEN_PATH)?.let { p -> whenAllowed { openAsked(p, intent) } }
            if (intent?.getBooleanExtra(EXTRA_OPEN_SAFE, false) == true) openSafeFolder()
        }
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        setIntent(intent)
        intent.getStringExtra(EXTRA_TAB)?.let { selectTab(it) }
        intent.getStringExtra(EXTRA_OPEN_PATH)?.let { p -> whenAllowed { openAsked(p, intent) } }
        if (intent.getBooleanExtra(EXTRA_OPEN_SAFE, false)) {
            selectTab(BROWSE)
            openSafeFolder()
        }
        if (intent.action == Intent.ACTION_VIEW && intent.data != null) whenAllowed { openFromIntent(intent) }
    }

    override fun onResume() {
        super.onResume()
        root.setBackgroundColor(getProperBackgroundColor())
        val bar = PlentyTheme.shownBarColor(this)
        window.setStatusBarAppearance(bar)
        window.setNavigationBarAppearance(bar)
        top?.colour()
        bottom.colour()
        items.onResume(getProperTextColor())
        // right after the welcome (or any time it's still missing): ask for All files access, explained first
        if (org.plentysoftware.welcome.PlentyWelcome.done(this) || isPicker) {
            if (!hasStoragePermission() && !askedAccess) {
                askedAccess = true
                askForAccess()
            }
        }
        if (hasStoragePermission()) {
            checkOTGPath()
            if (tab == BROWSE && !inFolder) home.refresh()
            if (inFolder) items.refreshFragment()
            clean?.takeIf { tab == CLEAN }?.refresh()
            scan?.takeIf { tab == SCAN }?.refresh()
        } else if (tab == BROWSE && !inFolder) home.draw()
        share?.takeIf { tab == SHARE }?.refresh()
    }

    override fun onStop() {
        super.onStop()
        stoppedAt = System.currentTimeMillis()
    }

    override fun onRestart() {
        super.onRestart()
        // back after a while: the safe folder locks again, and what was showing from it is put away
        if (safeUnlocked && System.currentTimeMillis() - stoppedAt > SAFE_RELOCK_MS) {
            safeUnlocked = false
            if (inFolder && SafeFolder.isInside(this, items.currentPath)) goHome()
        }
    }

    override fun onPause() {
        super.onPause()
        if (inFolder) items.finishActMode()
        // nothing listens for phones nearby while Plenty Files is in the background
        share?.hidden()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        super.onSaveInstanceState(outState)
        outState.putString(TAB, tab)
        if (inFolder) outState.putString(PICKED_PATH, items.currentPath)
        // turning the phone doesn't lock the safe folder again; being away a while (or the app being closed) does
        if (safeUnlocked) outState.putLong(SAFE_UNLOCKED_AT, android.os.SystemClock.elapsedRealtime())
    }

    override fun onRestoreInstanceState(savedInstanceState: Bundle) {
        super.onRestoreInstanceState(savedInstanceState)
        val at = savedInstanceState.getLong(SAFE_UNLOCKED_AT, 0L)
        safeUnlocked = at > 0 && android.os.SystemClock.elapsedRealtime() - at in 0..SAFE_RELOCK_MS
        savedInstanceState.getString(PICKED_PATH)?.takeIf { it.isNotEmpty() }?.let { p -> root.post { openPath(p, true) } }
    }

    // ------------------------------------------------------------------ layout

    private fun buildLayout() {
        root = FrameLayout(this)
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        topHolder = FrameLayout(this)
        content = FrameLayout(this)
        bottom = PlentyBottomBar(this)
        column.addView(topHolder, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        column.addView(content, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f))
        column.addView(bottom, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        root.addView(column)
        setContentView(root)

        home = BrowseHome(this, this)
        items = LayoutInflater.from(this).inflate(R.layout.items_fragment, content, false) as ItemsFragment
        content.addView(home)
        content.addView(items)
        items.visibility = View.GONE

        bottom.onSelect = { showTab(it) }
        bottom.onReselect = {
            if (it == BROWSE && inFolder) goHome()
        }
        if (isPicker) bottom.visibility = View.GONE
    }

    private fun tabs() = listOf(
        PlentyBottomBar.Tab(CLEAN, R.drawable.f_ic_clean, getString(R.string.f_tab_clean)),
        PlentyBottomBar.Tab(BROWSE, R.drawable.f_ic_folder, getString(R.string.f_tab_browse)),
        PlentyBottomBar.Tab(SCAN, R.drawable.f_ic_scan, getString(R.string.f_tab_scan)),
        PlentyBottomBar.Tab(SHARE, R.drawable.f_ic_share, getString(R.string.f_tab_share)),
    )

    private fun selectTab(id: String) {
        bottom.select(id)
        showTab(id)
    }

    private fun showTab(id: String) {
        if (tab == BROWSE && id != BROWSE && inFolder) items.finishActMode()
        if (tab == SHARE && id != SHARE) share?.hidden()
        tab = id
        for (i in 0 until content.childCount) content.getChildAt(i).visibility = View.GONE
        when (id) {
            CLEAN -> page(clean ?: CleanPage(this).also { clean = it }).also { clean?.refresh() }
            SCAN -> page(scan ?: ScanPage(this).also { scan = it }).also { scan?.refresh() }
            SHARE -> page(share ?: SharePage(this).also { share = it }).also { share?.refresh() }
            else -> {
                if (inFolder) items.visibility = View.VISIBLE else {
                    home.visibility = View.VISIBLE
                    home.refresh()
                }
            }
        }
        buildTop()
    }

    private fun page(v: View) {
        if (v.parent == null) content.addView(v)
        v.visibility = View.VISIBLE
    }

    /** The top bar for what's showing: a tab's title, or a folder's name with back, sort, view and more. */
    private fun buildTop() {
        topHolder.removeAllViews()
        val bar = PlentyTopBar(this)
        top = bar
        topHolder.addView(bar)
        // a bar made after the first layout needs the status bar height again
        bar.post { androidx.core.view.ViewCompat.requestApplyInsets(bar) }
        val settings = { _: View -> openSettings() }
        when {
            tab == BROWSE && inFolder -> {
                bar.showBack { onBackPressedCompat() }
                bar.setTitle(folderTitle(items.currentPath))
                bar.setSubtitle(placeName(items.currentPath))
                bar.addAction(R.drawable.f_ic_sort, getString(R.string.f_sort)) { showSortingDialog() }
                val grid = config.getFolderViewType(items.currentPath) == VIEW_TYPE_GRID
                bar.addAction(if (grid) R.drawable.f_ic_list else R.drawable.f_ic_grid, getString(R.string.f_view)) { changeViewType() }
                bar.addAction(R.drawable.f_ic_more, getString(R.string.f_folder_options)) { v -> folderMenu(v) }
                bar.enableSearch(getString(R.string.f_search_in, folderTitle(items.currentPath))) { searched(it) }.setText(searchText)
            }
            tab == BROWSE -> {
                bar.setTitle(getString(R.string.f_files))
                bar.addAction(org.fossify.commons.R.drawable.ic_settings_cog_vector, getString(R.string.f_settings), settings)
                bar.enableSearch(getString(R.string.f_search_hint)) { searched(it) }
            }
            else -> {
                bar.setTitle(getString(when (tab) {
                    CLEAN -> R.string.f_tab_clean
                    SCAN -> R.string.f_tab_scan
                    else -> R.string.f_tab_share
                }))
                bar.addAction(org.fossify.commons.R.drawable.ic_settings_cog_vector, getString(R.string.f_settings), settings)
            }
        }
        if (isPicker) bar.clearActions()
        bar.colour()
    }

    private fun searched(text: String) {
        searchText = text
        if (text.isNotEmpty() && tab == BROWSE && !inFolder) {
            openPath(Places.all(this).firstOrNull()?.path ?: internalStoragePath)
        }
        if (inFolder) items.searchQueryChanged(text)
    }

    private fun folderTitle(path: String): String {
        val place = Places.all(this).firstOrNull { it.path.trimEnd('/') == path.trimEnd('/') }
        return place?.name ?: File(path).name.ifEmpty { humanizePath(path) }
    }

    private fun placeName(path: String): String? {
        val place = Places.all(this).filter { path.startsWith(it.path) }.maxByOrNull { it.path.length } ?: return null
        return if (place.path.trimEnd('/') == path.trimEnd('/')) null else place.name
    }

    // ------------------------------------------------------------------ folders

    private fun setupItems() {
        items.setupFragment(this)
        items.isGetRingtonePicker = intent?.action == RingtoneManager.ACTION_RINGTONE_PICKER
        items.isGetContentIntent = intent?.action == Intent.ACTION_GET_CONTENT || intent?.action == Intent.ACTION_PICK
        items.isPickMultipleIntent = intent?.getBooleanExtra(Intent.EXTRA_ALLOW_MULTIPLE, false) == true
        items.updateIsCreateDocumentIntent(intent?.action == Intent.ACTION_CREATE_DOCUMENT)
        intent?.type?.let { t -> items.wantedMimeTypes = listOf(t) }
        intent?.getStringArrayExtra(Intent.EXTRA_MIME_TYPES)?.takeIf { it.isNotEmpty() }?.let { items.wantedMimeTypes = it.toList() }
    }

    /** Opens a folder (or the folder a file is in) in Browse. */
    fun openPath(path: String, forceRefresh: Boolean = false) {
        // the safe folder (and anything in it: a favourite, the home folder, a shortcut) opens only once unlocked
        if (SafeFolder.isInside(this, path) && !safeUnlocked) {
            if (isPicker) {
                toast(R.string.f_safe_not_in_picker)
                return
            }
            SafeFolder.unlock(this) {
                safeUnlocked = true
                openPath(path, forceRefresh)
            }
            return
        }
        var newPath = path
        val file = File(path)
        if (config.OTGPath.isNotEmpty() && config.OTGPath == path.trimEnd('/')) {
            newPath = path
        } else if (file.exists() && !file.isDirectory) {
            newPath = file.parent ?: internalStoragePath
        } else if (!file.exists() && !isPathOnOTG(newPath)) {
            newPath = internalStoragePath
        }
        if (tab != BROWSE) selectTab(BROWSE)
        val wasInFolder = inFolder
        inFolder = true
        home.visibility = View.GONE
        items.visibility = View.VISIBLE
        items.openPath(newPath, forceRefresh)
        if (!wasInFolder) buildTop()
    }

    private fun goHome() {
        items.finishActMode()
        inFolder = false
        searchText = ""
        items.visibility = View.GONE
        home.visibility = View.VISIBLE
        home.refresh()
        buildTop()
    }

    private fun openFromIntent(i: Intent) {
        val data = i.data ?: return
        val path = if (data.scheme == "file") data.path else getRealPathFromURI(data)
        if (path == null) {
            openPath(config.homeFolder)
            return
        }
        if (!Inbound.allowedPath(this, i, path) || Inbound.isPrivateUri(this, data) && !Inbound.isOwn(this, i)) {
            refusePrivate(path)
            return
        }
        openPath(path)
        if (!File(path).isDirectory) tryOpenPathIntent(path, false, finishActivity = true)
    }

    /** Opens a folder asked for in a request: another app's request can't open Plenty Files' own storage. */
    private fun openAsked(path: String, i: Intent?) {
        if (Inbound.allowedPath(this, i, path)) openPath(path) else refusePrivate(path)
    }

    /** Another app asked to open something in Plenty Files' own storage: only the safe folder, and only once unlocked. */
    private fun refusePrivate(path: String) {
        if (SafeFolder.isInside(this, path) && !isPicker) openSafeFolder()
        else {
            toast(R.string.f_private_refused)
            openPath(config.homeFolder)
        }
    }

    /** Called by the folder view whenever it shows a folder: the title follows along. */
    fun refreshMenuItems() {
        if (tab == BROWSE && inFolder) {
            top?.setTitle(folderTitle(items.currentPath))
            top?.setSubtitle(placeName(items.currentPath))
        }
    }

    fun openedDirectory() {
        if (searchText.isNotEmpty()) {
            searchText = ""
            top?.clearSearch()
        }
    }

    fun updateFragmentColumnCounts() {
        items.columnCountChanged()
    }

    override fun onBackPressedCompat(): Boolean {
        if (top?.isSearching == true) {
            top?.clearSearch()
            return true
        }
        if (tab != BROWSE && !isPicker) {
            selectTab(BROWSE)
            return true
        }
        if (inFolder) {
            val crumbs = items.getBreadcrumbs()
            val atPlaceRoot = Places.all(this).any { it.path.trimEnd('/') == items.currentPath.trimEnd('/') } || crumbs.getItemCount() <= 1 ||
                items.currentPath.trimEnd('/') == org.plentysoftware.files.safe.SafeFolder.dir(this).absolutePath
            if (!atPlaceRoot) {
                crumbs.removeBreadcrumb()
                openPath(crumbs.getLastItem().path)
                return true
            }
            if (!isPicker) {
                goHome()
                return true
            }
        }
        if (!wasBackJustPressed && config.pressBackTwice) {
            wasBackJustPressed = true
            toast(R.string.press_back_again)
            Handler(Looper.getMainLooper()).postDelayed({ wasBackJustPressed = false }, BACK_PRESS_TIMEOUT)
            return true
        }
        appLockManager.lock()
        finish()
        return true
    }

    private fun folderMenu(anchor: View) {
        val path = items.currentPath
        val favourite = config.favorites.contains(path)
        // the shared ⋮ menu: a rounded card in the card colour with the page's text, in light and dark
        org.plentysoftware.ui.PlentyMenu.show(anchor, listOfNotNull(
            org.plentysoftware.ui.PlentyListItem(getString(if (favourite) R.string.f_remove_favourite else R.string.f_add_favourite)) {
                if (favourite) config.removeFavorite(path) else config.addFavorite(path)
            },
            org.plentysoftware.ui.PlentyListItem(getString(if (config.shouldShowHidden()) R.string.f_hide_hidden else R.string.f_show_hidden)) { tryToggleShowHidden() },
            if (config.getFolderViewType(path) == VIEW_TYPE_GRID) org.plentysoftware.ui.PlentyListItem(getString(R.string.column_count)) { changeColumnCount() } else null,
            if (path != config.homeFolder) org.plentysoftware.ui.PlentyListItem(getString(R.string.set_as_home_folder)) {
                config.homeFolder = path
                toast(R.string.home_folder_updated)
            } else null,
            org.plentysoftware.ui.PlentyListItem(getString(R.string.f_settings)) { openSettings() },
        ))
    }

    private fun showSortingDialog() {
        ChangeSortingDialog(this, items.currentPath) { items.refreshFragment() }
    }

    private fun changeViewType() {
        ChangeViewTypeDialog(this, items.currentPath, true) {
            items.refreshFragment()
            buildTop()
        }
    }

    private fun changeColumnCount() {
        val choices = ArrayList<RadioItem>()
        for (i in 1..MAX_COLUMN_COUNT) choices.add(RadioItem(i, resources.getQuantityString(R.plurals.column_counts, i, i)))
        val current = config.fileColumnCnt
        PlentyRadio(this, choices, current) {
            val n = it as Int
            if (n != current) {
                config.fileColumnCnt = n
                items.columnCountChanged()
            }
        }
    }

    private fun tryToggleShowHidden() {
        if (config.shouldShowHidden()) {
            config.temporarilyShowHidden = false
            config.showHidden = false
            items.refreshFragment()
        } else {
            handleHiddenFolderPasswordProtection {
                config.temporarilyShowHidden = true
                items.refreshFragment()
            }
        }
    }

    private fun openSettings() {
        hideKeyboard()
        startActivity(Intent(applicationContext, SettingsActivity::class.java))
    }

    // ------------------------------------------------------------------ the Browse home's actions

    override fun openFolder(path: String) {
        whenAllowed { openPath(path) }
    }

    override fun openFavourites() {
        val favourites = config.favorites.filter { File(it).exists() || isPathOnOTG(it) || isPathOnSD(it) }
        if (favourites.isEmpty()) {
            PlentyDialogs.show(this, getString(R.string.f_favourites), getString(R.string.f_no_favourites), getString(R.string.ok), {})
            return
        }
        PlentyDialogs.choose(this, getString(R.string.f_favourites), null, favourites.map { p ->
            PlentyChoice(File(p).name.ifEmpty { p }, humanizePath(p)) { openPath(p) }
        })
    }

    override fun openSafeFolder() {
        // when another app is picking a file, the safe folder stays shut: what's in it never leaves through a picker
        if (isPicker) {
            toast(R.string.f_safe_not_in_picker)
            return
        }
        SafeFolder.open(this)
    }

    override fun hasAccess() = hasStoragePermission()

    override fun askAccess() = askForAccess()

    override fun openBin() {
        org.plentysoftware.bin.PlentyBin.open(this)
    }

    override fun eject(place: Places.Place) {
        PlentyDialogs.show(this, getString(R.string.f_eject), getString(R.string.f_eject_how), getString(R.string.ok), {
            try {
                startActivity(Intent(Settings.ACTION_INTERNAL_STORAGE_SETTINGS))
            } catch (_: Exception) {
                try {
                    startActivity(Intent(Settings.ACTION_SETTINGS))
                } catch (_: Exception) {
                }
            }
        }, getString(R.string.cancel))
    }

    override fun addCloud() {
        Clouds.add(this)
    }

    override fun cloudRows(): List<View> = Clouds.rows(this)

    /** Redraws the Browse home (a cloud added or removed). */
    fun recreateHome() {
        if (!inFolder) home.refresh()
    }

    // ------------------------------------------------------------------ permission

    private fun whenAllowed(then: () -> Unit) {
        if (hasStoragePermission()) then() else {
            askForAccess(then)
        }
    }

    /** Asks for All files access, saying why first, in the Plenty look. */
    private fun askForAccess(then: (() -> Unit)? = null) {
        PlentyDialogs.show(this, getString(R.string.f_access_title), getString(R.string.f_access_body), getString(R.string.f_access_go), {
            handleStoragePermission { granted ->
                if (granted) {
                    home.refresh()
                    then?.invoke()
                } else {
                    toast(R.string.f_access_needed)
                }
            }
        }, getString(R.string.f_access_later))
    }

    private fun checkOTGPath() {
        ensureBackgroundThread {
            if (!config.wasOTGHandled && hasPermission(PERMISSION_WRITE_STORAGE) && hasOTGConnected() && config.OTGPath.isEmpty()) {
                getStorageDirectories().firstOrNull { it.trimEnd('/') != internalStoragePath && it.trimEnd('/') != sdCardPath }?.apply {
                    config.wasOTGHandled = true
                    config.OTGPath = trimEnd('/')
                }
            }
        }
    }

    private fun checkIfRootAvailable() {
        ensureBackgroundThread {
            config.isRootAvailable = RootTools.isRootAvailable()
            if (config.isRootAvailable && config.enableRootAccess) {
                RootHelpers(this).askRootIfNeeded { config.enableRootAccess = it }
            }
        }
    }

    private fun checkInvalidFavorites() {
        ensureBackgroundThread {
            config.favorites.forEach {
                if (!isPathOnOTG(it) && !isPathOnSD(it) && !File(it).exists()) config.removeFavorite(it)
            }
        }
    }

    // ------------------------------------------------------------------ answering other apps

    fun pickedPath(path: String) {
        val resultIntent = Intent()
        val uri = getFilePublicUri(File(path), BuildConfig.APPLICATION_ID)
        resultIntent.setDataAndType(uri, path.getMimeType())
        resultIntent.flags = Intent.FLAG_GRANT_READ_URI_PERMISSION
        setResult(Activity.RESULT_OK, resultIntent)
        finish()
    }

    fun createDocumentConfirmed(path: String) {
        val filename = intent.getStringExtra(Intent.EXTRA_TITLE) ?: ""
        if (filename.isEmpty()) {
            InsertFilenameDialog(this, internalStoragePath) { newFilename -> finishCreateDocumentIntent(path, newFilename) }
        } else {
            finishCreateDocumentIntent(path, filename)
        }
    }

    private fun finishCreateDocumentIntent(path: String, filename: String) {
        val resultIntent = Intent()
        val uri = getFilePublicUri(File(path, filename), BuildConfig.APPLICATION_ID)
        resultIntent.setDataAndType(uri, path.getMimeType())
        resultIntent.flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_PERSISTABLE_URI_PERMISSION
        setResult(Activity.RESULT_OK, resultIntent)
        finish()
    }

    fun pickedRingtone(path: String) {
        val uri = getFilePublicUri(File(path), BuildConfig.APPLICATION_ID)
        Intent().apply {
            setDataAndType(uri, path.getMimeType())
            flags = Intent.FLAG_GRANT_READ_URI_PERMISSION
            putExtra(RingtoneManager.EXTRA_RINGTONE_PICKED_URI, uri)
            setResult(Activity.RESULT_OK, this)
        }
        finish()
    }

    fun pickedPaths(paths: ArrayList<String>) {
        val newPaths = paths.map { getFilePublicUri(File(it), BuildConfig.APPLICATION_ID) } as ArrayList
        val clipData = ClipData("Attachment", arrayOf(paths.getMimeType()), ClipData.Item(newPaths.removeAt(0)))
        newPaths.forEach { clipData.addItem(ClipData.Item(it)) }
        Intent().apply {
            this.clipData = clipData
            flags = Intent.FLAG_GRANT_READ_URI_PERMISSION
            setResult(Activity.RESULT_OK, this)
        }
        finish()
    }
}
