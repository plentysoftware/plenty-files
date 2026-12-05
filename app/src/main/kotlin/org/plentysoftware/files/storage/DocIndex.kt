package org.plentysoftware.files.storage

import android.content.ContentValues
import android.content.Context
import android.database.sqlite.SQLiteDatabase
import android.os.Build
import android.os.Environment
import androidx.work.Constraints
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.ExistingWorkPolicy
import androidx.work.OneTimeWorkRequestBuilder
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.Worker
import androidx.work.WorkerParameters
import org.plentysoftware.files.office.Epub
import org.plentysoftware.files.office.OfficeHtml
import org.plentysoftware.files.open.Kinds
import org.plentysoftware.files.pdf.PdfDoc
import java.io.File
import java.util.Locale
import java.util.concurrent.TimeUnit

/**
 * Search inside documents: a list of the words in your PDFs, Word, Excel, PowerPoint, OpenDocument, text,
 * Markdown and e-book files, kept in a small database on this phone (only the words, never copies of the files,
 * usually a few megabytes). It's brought up to date in the background now and then, when the battery isn't low,
 * and only looks at files that changed. Scanned pages with no text in them aren't read (that would take hours).
 * Turn it off in Settings › Browsing and the list is deleted.
 */
object DocIndex {
    private const val DB = "plenty_files_words.db"
    private const val MAX_FILE = 40L * 1024 * 1024
    private const val MAX_CHARS = 200_000
    private const val MAX_FILES = 50_000
    private const val WORK = "plenty_files_words"

    private fun prefs(c: Context) = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE)
    fun enabled(c: Context) = prefs(c).getBoolean("plenty_files_search_inside", true)
    fun setEnabled(c: Context, on: Boolean) {
        prefs(c).edit().putBoolean("plenty_files_search_inside", on).apply()
        if (on) schedule(c, now = true) else {
            WorkManager.getInstance(c).cancelUniqueWork(WORK)
            WorkManager.getInstance(c).cancelUniqueWork("$WORK-now")
            synchronized(lock) {
                db?.close()
                db = null
                c.deleteDatabase(DB)
            }
        }
    }

    /** How much room the list takes. */
    fun size(c: Context): Long = c.getDatabasePath(DB).let { it.length() + File(it.path + "-journal").length() + File(it.path + "-wal").length() }

    fun lastRun(c: Context) = prefs(c).getLong("plenty_files_search_inside_at", 0L)

    private val lock = Any()
    private var db: SQLiteDatabase? = null

    private fun open(c: Context): SQLiteDatabase = synchronized(lock) {
        db?.takeIf { it.isOpen }?.let { return it }
        val d = c.openOrCreateDatabase(DB, Context.MODE_PRIVATE, null)
        d.execSQL("CREATE VIRTUAL TABLE IF NOT EXISTS words USING fts4(path, body, tokenize=unicode61)")
        d.execSQL("CREATE TABLE IF NOT EXISTS files(path TEXT PRIMARY KEY, modified INTEGER, size INTEGER)")
        db = d
        d
    }

    /** Runs it in the background now and then; [now] also runs it once straight away. */
    fun schedule(c: Context, now: Boolean = false) {
        if (!enabled(c)) return
        val wm = WorkManager.getInstance(c)
        val rules = Constraints.Builder().setRequiresBatteryNotLow(true).build()
        wm.enqueueUniquePeriodicWork(WORK, ExistingPeriodicWorkPolicy.KEEP,
            PeriodicWorkRequestBuilder<Job>(12, TimeUnit.HOURS).setConstraints(rules).build())
        if (now || System.currentTimeMillis() - lastRun(c) > 6 * 3600_000L) {
            wm.enqueueUniqueWork("$WORK-now", ExistingWorkPolicy.KEEP, OneTimeWorkRequestBuilder<Job>().setConstraints(rules).build())
        }
    }

    class Job(c: Context, p: WorkerParameters) : Worker(c, p) {
        override fun doWork(): Result {
            return try {
                update(applicationContext) { isStopped }
                Result.success()
            } catch (_: Exception) {
                Result.retry()
            }
        }
    }

    /** Folders never looked in: other apps' private data, hidden folders, the bin and the safe folder. */
    private fun skip(c: Context, dir: File, root: File): Boolean {
        val n = dir.name
        if (n.startsWith(".")) return true
        val rel = dir.absolutePath.removePrefix(root.absolutePath).trimStart('/')
        if (rel == "Android/data" || rel == "Android/obb" || rel == "Android/media") return true
        if (org.plentysoftware.files.safe.SafeFolder.isInside(c, dir.absolutePath)) return true
        return false
    }

    fun update(c: Context, stop: () -> Boolean = { false }) {
        if (!enabled(c)) return
        if (Build.VERSION.SDK_INT >= 30 && !Environment.isExternalStorageManager()) return
        val d = open(c)
        val known = HashMap<String, Pair<Long, Long>>()
        d.rawQuery("SELECT path, modified, size FROM files", null).use { cur ->
            while (cur.moveToNext()) known[cur.getString(0)] = cur.getLong(1) to cur.getLong(2)
        }
        val seen = HashSet<String>()
        val root = Environment.getExternalStorageDirectory()
        var count = 0
        fun walk(dir: File) {
            if (stop() || count >= MAX_FILES) return
            val list = dir.listFiles() ?: return
            for (f in list) {
                if (stop() || count >= MAX_FILES) return
                if (f.isDirectory) {
                    if (!skip(c, f, root)) walk(f)
                    continue
                }
                val ext = f.extension.lowercase(Locale.ROOT)
                if (!Kinds.searchable(ext) || f.length() > MAX_FILE || f.name.startsWith(".")) continue
                count++
                val path = f.absolutePath
                seen.add(path)
                val was = known[path]
                if (was != null && was.first == f.lastModified() && was.second == f.length()) continue
                val text = try {
                    text(c, f, ext)
                } catch (_: Throwable) {
                    ""
                }
                d.beginTransaction()
                try {
                    d.delete("words", "path = ?", arrayOf(path))
                    if (text.isNotBlank()) d.insert("words", null, ContentValues().apply { put("path", path); put("body", text) })
                    d.insertWithOnConflict("files", null, ContentValues().apply { put("path", path); put("modified", f.lastModified()); put("size", f.length()) }, SQLiteDatabase.CONFLICT_REPLACE)
                    d.setTransactionSuccessful()
                } finally {
                    d.endTransaction()
                }
            }
        }
        walk(root)
        if (stop()) return
        // files that are gone (deleted, moved, now in the bin) come out of the list
        val gone = known.keys - seen
        if (gone.isNotEmpty()) {
            d.beginTransaction()
            try {
                for (p in gone) {
                    d.delete("words", "path = ?", arrayOf(p))
                    d.delete("files", "path = ?", arrayOf(p))
                }
                d.setTransactionSuccessful()
            } finally {
                d.endTransaction()
            }
        }
        prefs(c).edit().putLong("plenty_files_search_inside_at", System.currentTimeMillis()).apply()
    }

    /** The words in a file, at most [MAX_CHARS] of them. */
    fun text(c: Context, f: File, ext: String): String = when (Kinds.of(ext)?.viewer) {
        Kinds.Viewer.PDF -> PdfDoc.allText(c, f, MAX_CHARS)
        Kinds.Viewer.TEXT, Kinds.Viewer.MARKDOWN -> f.bufferedReader().use { r -> CharArray(MAX_CHARS).let { buf -> String(buf, 0, r.read(buf).coerceAtLeast(0)) } }
        Kinds.Viewer.WEB -> f.bufferedReader().use { r -> CharArray(MAX_CHARS).let { buf -> String(buf, 0, r.read(buf).coerceAtLeast(0)) } }
            .replace(Regex("(?is)<(script|style)[^>]*>.*?</\\1>"), " ").replace(Regex("<[^>]+>"), " ")
        Kinds.Viewer.EBOOK -> Epub.open(f).use { it.allText(MAX_CHARS) }
        Kinds.Viewer.OFFICE -> OfficeHtml.convert(f, ext, pictures = false).text.take(MAX_CHARS)
        else -> ""
    }

    /** "invoice 2024" → each word must be there, and the last one may be the start of a word. */
    fun query(text: String): String? {
        val words = text.lowercase(Locale.getDefault()).split(Regex("[^\\p{L}\\p{N}]+")).filter { it.isNotEmpty() }
        if (words.isEmpty()) return null
        return words.mapIndexed { i, w -> if (i == words.size - 1 && w.length >= 2) "$w*" else w }.joinToString(" ")
    }

    /** Files under [folder] whose words match [text] (not those whose names match: search already finds them). */
    fun find(c: Context, text: String, folder: String, limit: Int = 200): List<File> {
        if (!enabled(c) || !c.getDatabasePath(DB).exists()) return emptyList()
        val q = query(text) ?: return emptyList()
        val prefix = folder.trimEnd('/') + "/"
        val out = ArrayList<File>()
        try {
            open(c).rawQuery("SELECT path FROM words WHERE body MATCH ? LIMIT 2000", arrayOf(q)).use { cur ->
                while (cur.moveToNext() && out.size < limit) {
                    val p = cur.getString(0)
                    if (!p.startsWith(prefix)) continue
                    val f = File(p)
                    if (f.exists()) out.add(f)
                }
            }
        } catch (_: Exception) {
        }
        return out
    }
}
