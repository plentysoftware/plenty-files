package org.plentysoftware.files.clean

import android.content.Context
import android.content.pm.PackageManager
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import org.fossify.commons.extensions.getLongValue
import org.fossify.commons.extensions.getStringValue
import org.fossify.commons.extensions.queryCursor
import java.io.File
import java.io.FileInputStream
import java.security.MessageDigest
import java.util.Locale

/**
 * Finds what could be cleaned up, carefully. Nothing here deletes anything: it only makes lists, and every list
 * is shown to you, ticked or not, before anything moves (and then it goes to the recycle bin for 30 days).
 *
 * What counts, and why it's safe:
 *  - Junk: Android's thumbnail caches (.thumbnails folders, which the gallery rebuilds), empty folders in your own
 *    folders, and leftover ".tmp"/".part" downloads more than a day old.
 *  - Duplicates: files whose contents are exactly the same (checked byte for byte with SHA-256, not by name),
 *    with the oldest copy of each left unticked so one always stays.
 *  - Large files, old screenshots and old downloads: by size and date, nothing is ticked you'd miss without seeing it.
 *  - Installed app files: .apk files for apps that are already installed at the same or a newer version.
 * System folders (Android/, hidden folders, other apps' storage) are never looked in.
 */
object Cleaner {
    enum class Kind { JUNK, DUPLICATES, LARGE, SCREENSHOTS, DOWNLOADS, APKS }

    class Found(val file: File, val size: Long, val modified: Long, val ticked: Boolean, val group: Int = 0)

    class Result(val lists: Map<Kind, List<Found>>) {
        fun size(k: Kind) = lists[k].orEmpty().filter { it.ticked }.sumOf { it.size }
        fun count(k: Kind) = lists[k].orEmpty().count { it.ticked }
        fun all(k: Kind) = lists[k].orEmpty()
        val total get() = Kind.entries.sumOf { size(it) }
    }

    private const val DAY = 24 * 3600_000L

    fun prefs(c: Context) = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE)
    fun largeMb(c: Context) = prefs(c).getInt("plenty_files_large_mb", 100)
    fun screenshotDays(c: Context) = prefs(c).getInt("plenty_files_screens_days", 30)
    fun downloadDays(c: Context) = prefs(c).getInt("plenty_files_downloads_days", 90)

    @Volatile
    var last: Result? = null
        private set

    /** Looks through the phone (off the main thread). [progress] gets a word or two now and then. */
    fun scan(c: Context, progress: (String) -> Unit = {}): Result {
        val files = mediaFiles(c)
        val lists = HashMap<Kind, List<Found>>()
        val now = System.currentTimeMillis()

        progress("junk")
        lists[Kind.JUNK] = junk(c)

        val large = largeMb(c) * 1024L * 1024L
        lists[Kind.LARGE] = files.filter { it.size >= large && now - it.modified > 90 * DAY }
            .sortedByDescending { it.size }.map { Found(it.file, it.size, it.modified, false) }

        val shotsCut = now - screenshotDays(c) * DAY
        lists[Kind.SCREENSHOTS] = files.filter { isScreenshot(it.file) && it.modified < shotsCut }
            .sortedBy { it.modified }.map { Found(it.file, it.size, it.modified, true) }

        val dl = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS).absolutePath.lowercase(Locale.ROOT) + "/"
        val dlCut = now - downloadDays(c) * DAY
        lists[Kind.DOWNLOADS] = files.filter { it.file.absolutePath.lowercase(Locale.ROOT).startsWith(dl) && it.modified < dlCut }
            .sortedBy { it.modified }.map { Found(it.file, it.size, it.modified, false) }

        progress("apks")
        lists[Kind.APKS] = installedApks(c, files)

        progress("duplicates")
        lists[Kind.DUPLICATES] = duplicates(files)

        return Result(lists).also { last = it }
    }

    private class Entry(val file: File, val size: Long, val modified: Long)

    /** Every file Android's media index knows about, outside hidden and system folders. */
    private fun mediaFiles(c: Context): List<Entry> {
        val out = ArrayList<Entry>()
        val cols = arrayOf(MediaStore.Files.FileColumns.DATA, MediaStore.Files.FileColumns.SIZE, MediaStore.Files.FileColumns.DATE_MODIFIED, MediaStore.Files.FileColumns.MIME_TYPE)
        try {
            c.queryCursor(MediaStore.Files.getContentUri("external"), cols) { cur ->
                val path = cur.getStringValue(MediaStore.Files.FileColumns.DATA) ?: return@queryCursor
                val size = cur.getLongValue(MediaStore.Files.FileColumns.SIZE)
                if (size <= 0 || !safeToTouch(path)) return@queryCursor
                val f = File(path)
                if (cur.getStringValue(MediaStore.Files.FileColumns.MIME_TYPE) == null && f.isDirectory) return@queryCursor
                out.add(Entry(f, size, cur.getLongValue(MediaStore.Files.FileColumns.DATE_MODIFIED) * 1000))
            }
        } catch (_: Exception) {
        }
        return out.filter { it.file.isFile }
    }

    /** Never inside Android/ (other apps' storage) or hidden folders, never Plenty Files' own bin. */
    fun safeToTouch(path: String): Boolean {
        val parts = path.split('/')
        if (parts.any { it.equals("Android", true) && parts.indexOf(it) <= 4 }) return false
        if (parts.dropLast(1).any { it.startsWith(".") }) return false
        return true
    }

    private fun isScreenshot(f: File): Boolean {
        val parent = f.parentFile?.name?.lowercase(Locale.ROOT) ?: return false
        return parent == "screenshots" || parent == "screen recordings" || parent == "screenrecords"
    }

    private fun junk(c: Context): List<Found> {
        val out = ArrayList<Found>()
        val root = Environment.getExternalStorageDirectory()
        val now = System.currentTimeMillis()
        // thumbnail caches the gallery rebuilds by itself
        for (d in listOf(File(root, "DCIM/.thumbnails"), File(root, "Pictures/.thumbnails"), File(root, "Movies/.thumbnails"))) {
            d.listFiles()?.filter { it.isFile }?.forEach { out.add(Found(it, it.length(), it.lastModified(), true)) }
        }
        // half-finished downloads left behind
        val dl = Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS)
        dl.listFiles()?.filter { it.isFile && (it.name.endsWith(".tmp", true) || it.name.endsWith(".part", true) || it.name.endsWith(".crdownload", true)) && now - it.lastModified() > DAY }
            ?.forEach { out.add(Found(it, it.length(), it.lastModified(), true)) }
        // empty folders in your own folders (never the standard ones themselves)
        val standard = listOf(Environment.DIRECTORY_DOWNLOADS, Environment.DIRECTORY_DOCUMENTS, Environment.DIRECTORY_PICTURES, Environment.DIRECTORY_DCIM,
            Environment.DIRECTORY_MUSIC, Environment.DIRECTORY_MOVIES).map { File(root, it) }
        for (top in standard) {
            top.walkTopDown().maxDepth(4).filter { it != top && it.isDirectory && !it.name.startsWith(".") && (it.list()?.isEmpty() == true) }
                .forEach { out.add(Found(it, 0, it.lastModified(), true)) }
        }
        return out
    }

    private fun installedApks(c: Context, files: List<Entry>): List<Found> {
        val pm = c.packageManager
        return files.filter { it.file.name.endsWith(".apk", true) }.mapNotNull { e ->
            val info = try {
                pm.getPackageArchiveInfo(e.file.absolutePath, 0)
            } catch (_: Exception) {
                null
            } ?: return@mapNotNull null
            val installed = try {
                pm.getPackageInfo(info.packageName, 0)
            } catch (_: PackageManager.NameNotFoundException) {
                null
            } ?: return@mapNotNull null
            val have = if (Build.VERSION.SDK_INT >= 28) installed.longVersionCode else @Suppress("DEPRECATION") installed.versionCode.toLong()
            val apk = if (Build.VERSION.SDK_INT >= 28) info.longVersionCode else @Suppress("DEPRECATION") info.versionCode.toLong()
            if (have >= apk) Found(e.file, e.size, e.modified, true) else null
        }
    }

    /** Same size first (cheap), then the first 64 KB, then the whole file: only identical contents count. */
    private fun duplicates(files: List<Entry>): List<Found> {
        val out = ArrayList<Found>()
        var group = 0
        val bySize = files.filter { it.size >= 1024 }.groupBy { it.size }.filter { it.value.size > 1 }
        for ((_, same) in bySize) {
            val byStart = same.groupBy { hash(it.file, 64 * 1024) }.filter { it.key != null && it.value.size > 1 }
            for ((_, start) in byStart) {
                val byWhole = start.groupBy { if (it.size <= 64 * 1024) "same" else hash(it.file, Long.MAX_VALUE) }.filter { it.key != null && it.value.size > 1 }
                for ((_, copies) in byWhole) {
                    group++
                    // the oldest copy stays; the newer ones are ticked
                    val sorted = copies.sortedBy { it.modified }
                    sorted.forEachIndexed { i, e -> out.add(Found(e.file, e.size, e.modified, i > 0, group)) }
                }
            }
        }
        return out
    }

    private fun hash(f: File, limit: Long): String? = try {
        val md = MessageDigest.getInstance("SHA-256")
        FileInputStream(f).use { input ->
            val buf = ByteArray(64 * 1024)
            var left = limit
            while (left > 0) {
                val n = input.read(buf, 0, minOf(buf.size.toLong(), left).toInt())
                if (n <= 0) break
                md.update(buf, 0, n)
                left -= n
            }
        }
        md.digest().joinToString("") { "%02x".format(it) }
    } catch (_: Exception) {
        null
    }
}
