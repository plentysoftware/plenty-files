package org.plentysoftware.files.security

import java.io.File

/** Where a zip's entries may go: inside the folder they're unpacked into, and nowhere else. */
object ZipPaths {
    /**
     * Is [path] inside [folder] once ../, doubled slashes and links are followed? An entry named
     * "../../Download/x" (a "zip slip") would otherwise land, or overwrite, outside the folder you picked.
     */
    fun isInside(folder: String, path: String): Boolean = try {
        val root = File(folder).canonicalPath.trimEnd(File.separatorChar)
        val target = File(path).canonicalPath
        target == root || target.startsWith(root + File.separator)
    } catch (_: Exception) {
        false
    }

    /** An entry name that could never be inside the folder (absolute, or with a NUL in it). */
    fun isBadName(name: String) = name.startsWith("/") || name.startsWith("\\") || name.contains('\u0000')

    /**
     * Where an archive entry called [entryPath] goes inside [dest], or null if it must not be written: an absolute
     * path, a "..", a NUL, or anything that would end up outside [dest] once links are followed.
     */
    fun target(dest: File, entryPath: String): File? {
        if (entryPath.contains('\u0000')) return null
        val clean = entryPath.replace('\\', '/').split('/').filter { it.isNotEmpty() && it != "." }
        if (clean.isEmpty() || clean.any { it == ".." }) return null
        val f = File(dest, clean.joinToString(File.separator))
        return if (f.path != dest.path && isInside(dest.path, f.path)) f else null
    }
}
