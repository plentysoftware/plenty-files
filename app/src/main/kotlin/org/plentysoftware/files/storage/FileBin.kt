package org.plentysoftware.files.storage

import android.app.Activity
import android.content.Context
import android.media.MediaScannerConnection
import org.plentysoftware.bin.PlentyBin
import org.json.JSONObject
import java.io.File
import java.util.UUID

/**
 * Deleted files go to the recycle bin first, the same bin every Plenty app has. The file itself is moved (not
 * copied, so it's instant) into Plenty Files' own private folder on the same drive (Android/data/org.plentysoftware.files),
 * which other apps can't see, and listed in the bin. It can be put back for 30 days; then, or when the bin is
 * emptied, it's deleted for good.
 */
object FileBin {
    const val KIND = "file"
    private const val DIR = "bin"

    /** Called once when the app starts: how the shared bin puts files back and empties itself. */
    fun register(context: Context) {
        PlentyBin.restorers[KIND] = { c, e -> restore(c, e) }
        PlentyBin.emptier = { c ->
            PlentyBin.empty(c)
            sweep(c)
        }
    }

    /** The bin folder on the same drive as [file] (so moving there is a rename), or null if there isn't one. */
    private fun binFor(context: Context, file: File): File? {
        val dirs = context.getExternalFilesDirs(null).filterNotNull()
        val path = file.canonicalPath
        val own = dirs.firstOrNull { d ->
            val volumeRoot = d.canonicalPath.substringBefore("/Android/data/")
            path.startsWith("$volumeRoot/")
        } ?: return null
        return File(own, DIR).apply { mkdirs() }
    }

    /**
     * Moves [files] to the bin. Returns the ones that couldn't be moved (on a drive without a bin folder, or
     * read-only), which the caller can offer to delete for good instead.
     */
    fun moveToBin(context: Context, files: List<File>): List<File> {
        val failed = ArrayList<File>()
        val scanned = ArrayList<String>()
        for (f in files) {
            if (!f.exists()) continue
            val bin = binFor(context, f)
            if (bin == null) {
                failed.add(f)
                continue
            }
            val id = UUID.randomUUID().toString()
            val holder = File(bin, id).apply { mkdirs() }
            val target = File(holder, f.name)
            val moved = try {
                f.renameTo(target)
            } catch (_: Exception) {
                false
            }
            if (!moved) {
                holder.delete()
                failed.add(f)
                continue
            }
            val data = JSONObject().put("from", f.absolutePath).put("held", target.absolutePath).put("dir", f.isDirectory || target.isDirectory)
            PlentyBin.put(context, KIND, f.name, f.parent ?: "", data.toString())
            scanned.add(f.absolutePath)
        }
        // let the gallery and music apps know the files are gone from where they were
        if (scanned.isNotEmpty()) try {
            MediaScannerConnection.scanFile(context.applicationContext, scanned.toTypedArray(), null, null)
        } catch (_: Exception) {
        }
        return failed
    }

    private fun restore(context: Context, e: PlentyBin.Entry): Boolean {
        val o = try {
            JSONObject(e.data)
        } catch (_: Exception) {
            return false
        }
        val held = File(o.optString("held"))
        if (!held.exists()) return false
        var to = File(o.optString("from"))
        to.parentFile?.mkdirs()
        if (to.exists()) {
            // something new has the name now: put it back alongside as "name (restored)"
            val base = to.nameWithoutExtension
            val ext = to.extension.let { if (it.isEmpty()) "" else ".$it" }
            var n = 1
            do {
                to = File(to.parentFile, if (n == 1) "$base (restored)$ext" else "$base (restored $n)$ext")
                n++
            } while (to.exists())
        }
        val ok = held.renameTo(to)
        if (ok) {
            held.parentFile?.delete()
            try {
                MediaScannerConnection.scanFile(context.applicationContext, arrayOf(to.absolutePath), null, null)
            } catch (_: Exception) {
            }
        }
        return ok
    }

    /**
     * Deletes for good whatever's in the bin folders that the bin no longer lists (expired after 30 days, deleted
     * for good, or the bin emptied). Call off the main thread.
     */
    fun sweep(context: Context) {
        val listed = PlentyBin.all(context).filter { it.kind == KIND }.mapNotNull {
            try {
                File(JSONObject(it.data).optString("held")).parentFile?.canonicalPath
            } catch (_: Exception) {
                null
            }
        }.toSet()
        for (d in context.getExternalFilesDirs(null).filterNotNull()) {
            val bin = File(d, DIR)
            bin.listFiles()?.forEach { holder ->
                if (holder.canonicalPath !in listed) holder.deleteRecursively()
            }
        }
    }

    /** How much space the bin holds right now. */
    fun size(context: Context): Long =
        context.getExternalFilesDirs(null).filterNotNull().sumOf { d -> File(d, DIR).walkBottomUp().filter { it.isFile }.sumOf { it.length() } }

    fun tell(activity: Activity) = PlentyBin.tellIfPending(activity)
}
