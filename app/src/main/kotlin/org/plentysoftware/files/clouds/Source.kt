package org.plentysoftware.files.clouds

import java.io.InputStream
import java.io.OutputStream

/** A file or folder somewhere other than this phone's own folders (a cloud, a share, another app's folder). */
data class RemoteItem(
    /** Where it is, in the source's own terms (a path, or a document id). */
    val id: String,
    val name: String,
    val isFolder: Boolean,
    val size: Long,
    val modified: Long,
    val mime: String? = null,
)

/**
 * One place files can be browsed: a folder from another app, Nextcloud, an SMB share, an SFTP server... Every call
 * can take a while (it may go over the network), so they're made off the main thread. Paths are the source's own
 * ids; [root] is where browsing starts.
 */
interface Source {
    val root: String

    fun list(folder: String): List<RemoteItem>
    fun read(item: RemoteItem, out: OutputStream)
    fun write(folder: String, name: String, size: Long, input: InputStream): RemoteItem?
    fun makeFolder(parent: String, name: String): RemoteItem?
    fun delete(item: RemoteItem)
    fun rename(item: RemoteItem, newName: String): RemoteItem?

    /** The folder a path is in, or null at the top. */
    fun parent(folder: String): String?

    /** A short name for a folder, for the top bar. */
    fun folderName(folder: String): String

    /** Closes any connection kept open. */
    fun close() {}
}

/** What went wrong, in plain words to show. */
class SourceProblem(message: String, cause: Throwable? = null) : Exception(message, cause)
