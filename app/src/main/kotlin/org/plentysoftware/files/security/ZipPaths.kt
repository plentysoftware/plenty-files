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
}
