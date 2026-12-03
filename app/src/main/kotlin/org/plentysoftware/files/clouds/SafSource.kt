package org.plentysoftware.files.clouds

import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import java.io.InputStream
import java.io.OutputStream

/**
 * A folder another app shares through Android's file picker: Google Drive, OneDrive, Dropbox, Nextcloud's app,
 * a USB drive Android manages... Plenty Files never sees a password: the other app does the signing in, and
 * Android only gives Plenty Files the one folder you picked.
 */
class SafSource(private val context: Context, private val tree: Uri) : Source {
    private val resolver get() = context.contentResolver
    override val root: String = DocumentsContract.getTreeDocumentId(tree)

    private fun docUri(id: String) = DocumentsContract.buildDocumentUriUsingTree(tree, id)

    override fun list(folder: String): List<RemoteItem> {
        val children = DocumentsContract.buildChildDocumentsUriUsingTree(tree, folder)
        val out = ArrayList<RemoteItem>()
        val cols = arrayOf(
            DocumentsContract.Document.COLUMN_DOCUMENT_ID,
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_LAST_MODIFIED,
        )
        try {
            resolver.query(children, cols, null, null, null)?.use { c ->
                while (c.moveToNext()) {
                    val mime = c.getString(2)
                    out.add(
                        RemoteItem(
                            id = c.getString(0),
                            name = c.getString(1) ?: "",
                            isFolder = mime == DocumentsContract.Document.MIME_TYPE_DIR,
                            size = if (c.isNull(3)) 0 else c.getLong(3),
                            modified = if (c.isNull(4)) 0 else c.getLong(4),
                            mime = mime,
                        )
                    )
                }
            } ?: throw SourceProblem("The other app didn't answer. Open it once, then try again.")
        } catch (e: SecurityException) {
            throw SourceProblem("Plenty Files no longer has this folder. Remove it and add it again.", e)
        }
        return out
    }

    override fun read(item: RemoteItem, out: OutputStream) {
        resolver.openInputStream(docUri(item.id))?.use { it.copyTo(out) } ?: throw SourceProblem("Couldn't open ${item.name}.")
    }

    override fun write(folder: String, name: String, size: Long, input: InputStream): RemoteItem? {
        val mime = android.webkit.MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase()) ?: "application/octet-stream"
        val made = DocumentsContract.createDocument(resolver, docUri(folder), mime, name) ?: return null
        resolver.openOutputStream(made, "w")?.use { input.copyTo(it) } ?: return null
        return RemoteItem(DocumentsContract.getDocumentId(made), name, false, size, System.currentTimeMillis(), mime)
    }

    override fun makeFolder(parent: String, name: String): RemoteItem? {
        val made = DocumentsContract.createDocument(resolver, docUri(parent), DocumentsContract.Document.MIME_TYPE_DIR, name) ?: return null
        return RemoteItem(DocumentsContract.getDocumentId(made), name, true, 0, System.currentTimeMillis())
    }

    override fun delete(item: RemoteItem) {
        if (!DocumentsContract.deleteDocument(resolver, docUri(item.id))) throw SourceProblem("Couldn't delete ${item.name}.")
    }

    override fun rename(item: RemoteItem, newName: String): RemoteItem? {
        val renamed = DocumentsContract.renameDocument(resolver, docUri(item.id), newName) ?: return null
        return item.copy(id = DocumentsContract.getDocumentId(renamed), name = newName)
    }

    /** Document ids don't say where their folder is; [RemoteActivity] keeps the trail it came by instead. */
    override fun parent(folder: String): String? = null

    override fun folderName(folder: String): String {
        return try {
            resolver.query(docUri(folder), arrayOf(DocumentsContract.Document.COLUMN_DISPLAY_NAME), null, null, null)?.use { c ->
                if (c.moveToFirst()) c.getString(0) else null
            } ?: folder.substringAfterLast('/').substringAfterLast(':')
        } catch (_: Exception) {
            folder.substringAfterLast('/')
        }
    }
}
