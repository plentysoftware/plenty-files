package org.plentysoftware.files.security

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Environment
import java.io.File
import java.util.UUID

/**
 * Guards the doors other apps can knock on (open this folder, view or edit this file, save or send this).
 *
 * Plenty Files can read its own private storage (the safe folder, its settings, the recycle bin's notes), so a
 * link to one of those passed in by another app would have Plenty Files open, show, save or send it on that
 * app's behalf. Links into Plenty Files' own storage are only followed when Plenty Files itself made the request
 * ([mark] puts a secret on its own requests that no other app can know). The safe folder still asks for the
 * fingerprint or screen lock whoever asks.
 */
object Inbound {
    private const val EXTRA = "plenty_files_own_request"
    private const val PREFS = "plenty_files_inbound"
    @Volatile private var cached: String? = null

    private fun token(c: Context): String {
        cached?.let { return it }
        val p = c.applicationContext.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
        val t = p.getString("t", null) ?: UUID.randomUUID().toString().also { p.edit().putString("t", it).apply() }
        cached = t
        return t
    }

    /** Marks a request Plenty Files makes to itself. */
    fun mark(c: Context, i: Intent): Intent = i.putExtra(EXTRA, token(c))

    /** Did Plenty Files itself make this request? */
    fun isOwn(c: Context, i: Intent?): Boolean = try {
        i?.getStringExtra(EXTRA)?.let { it == token(c) } == true
    } catch (_: Exception) {
        false // a malformed extra from another app
    }

    private fun canonical(path: String): String? = try {
        File(path).canonicalPath
    } catch (_: Exception) {
        null
    }

    /** Places that belong to Plenty Files alone. */
    private fun privateRoots(c: Context): List<String> {
        val pkg = c.packageName
        val roots = ArrayList<String>()
        listOfNotNull(c.applicationInfo.dataDir, c.filesDir.parent, "/data/data/$pkg", "/data/user/0/$pkg", "/data/user_de/0/$pkg").forEach {
            roots += it
            canonical(it)?.let { cp -> roots += cp }
        }
        // its folder in shared storage (Android/data/<app>) holds the bin's notes and caches
        listOfNotNull(c.getExternalFilesDir(null)?.parentFile, File(Environment.getExternalStorageDirectory(), "Android/data/$pkg")).forEach {
            roots += it.absolutePath
            canonical(it.absolutePath)?.let { cp -> roots += cp }
        }
        return roots.map { it.trimEnd('/') }.distinct()
    }

    /** Is [path] inside Plenty Files' own storage (after following ../ and links)? */
    fun isPrivatePath(c: Context, path: String?): Boolean {
        if (path.isNullOrEmpty()) return false
        val candidates = listOfNotNull(path, canonical(path)).map { it.trimEnd('/') }
        // a path with /data/user/<n>/ for another user profile is still this app's
        val pkg = c.packageName
        if (candidates.any { Regex("^/data/(user|user_de)/\\d+/" + Regex.escape(pkg) + "(/|$)").containsMatchIn(it) }) return true
        val roots = privateRoots(c)
        return candidates.any { p -> roots.any { r -> p == r || p.startsWith("$r/") } }
    }

    /** The file a link points at, when it's a file:// link or one of Plenty Files' own content links. */
    private fun pathsOf(c: Context, uri: Uri): List<String> = when {
        uri.scheme.equals("file", true) -> listOfNotNull(uri.path)
        uri.scheme.equals("content", true) && uri.authority?.startsWith(c.packageName) == true -> {
            // its own FileProvider: "external_files" maps to the root or to shared storage
            val rest = uri.pathSegments.drop(1).joinToString("/")
            listOf("/$rest", File(Environment.getExternalStorageDirectory(), rest).absolutePath)
        }
        else -> emptyList()
    }

    /** Does [uri] lead into Plenty Files' own storage? */
    fun isPrivateUri(c: Context, uri: Uri?): Boolean {
        uri ?: return false
        // a link to its own provider that can't be worked out is refused rather than guessed at
        if (uri.scheme.equals("content", true) && uri.authority?.startsWith(c.packageName) == true && uri.pathSegments.size < 2) return true
        return pathsOf(c, uri).any { isPrivatePath(c, it) }
    }

    /** May this request open [uri]? Another app's links into Plenty Files' own storage are refused. */
    fun allowed(c: Context, i: Intent?, uri: Uri?): Boolean = isOwn(c, i) || !isPrivateUri(c, uri)

    /** May this request open [path]? */
    fun allowedPath(c: Context, i: Intent?, path: String?): Boolean = isOwn(c, i) || !isPrivatePath(c, path)
}
