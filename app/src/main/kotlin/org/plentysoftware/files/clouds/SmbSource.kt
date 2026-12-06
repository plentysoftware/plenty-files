package org.plentysoftware.files.clouds

import com.hierynomus.msdtyp.AccessMask
import com.hierynomus.msfscc.FileAttributes
import com.hierynomus.mssmb2.SMB2CreateDisposition
import com.hierynomus.mssmb2.SMB2ShareAccess
import com.hierynomus.protocol.commons.EnumWithValue
import com.hierynomus.smbj.SMBClient
import com.hierynomus.smbj.SmbConfig
import com.hierynomus.smbj.auth.AuthenticationContext
import com.hierynomus.smbj.connection.Connection
import com.hierynomus.smbj.session.Session
import com.hierynomus.smbj.share.DiskShare
import java.io.InputStream
import java.io.OutputStream
import java.util.EnumSet
import java.util.concurrent.TimeUnit

/**
 * An SMB (Windows) share: a TrueNAS or Synology share, a PC's shared folder. SMB 2 and 3 only (the old SMB 1
 * is unsafe and turned off on modern servers). With SMB 3 the connection is encrypted when the server asks.
 * Paths are inside the share, with "/" between folders ("Photos/2026").
 */
class SmbSource(host: String, port: Int, user: String, password: String?, shareName: String) : Source {
    /** A share out on the internet must be encrypted (SMB 3); one at home may be plain, as most home shares are. */
    private val away = !NetGuard.isLocalHost(host)
    private val client = SMBClient(
        SmbConfig.builder()
            .withTimeout(30, TimeUnit.SECONDS)
            .withSoTimeout(60, TimeUnit.SECONDS)
            .withEncryptData(away)
            .withSigningRequired(away)
            .build()
    )
    private val connection: Connection
    private val session: Session
    private val share: DiskShare

    init {
        if (shareName.isBlank()) throw SourceProblem("Type the name of the share to open (for example: media).")
        try {
            connection = client.connect(host.trim(), if (port > 0) port else 445)
            val domain = if (user.contains('\\')) user.substringBefore('\\') else ""
            val name = user.substringAfter('\\')
            val ctx = if (name.isEmpty()) AuthenticationContext.anonymous() else AuthenticationContext(name, (password ?: "").toCharArray(), domain)
            session = connection.authenticate(ctx)
            share = session.connectShare(shareName.trim().trim('/', '\\')) as? DiskShare
                ?: throw SourceProblem("\"$shareName\" isn't a folder share.")
        } catch (e: SourceProblem) {
            client.close()
            throw e
        } catch (e: Exception) {
            client.close()
            throw SourceProblem(plain(e), e)
        }
    }

    private fun plain(e: Exception): String {
        val m = (e.message ?: e.javaClass.simpleName)
        return when {
            "STATUS_LOGON_FAILURE" in m -> "The username or password wasn't accepted."
            "STATUS_BAD_NETWORK_NAME" in m -> "There's no share by that name."
            "STATUS_ACCESS_DENIED" in m -> "This account isn't allowed in there."
            "ConnectException" in m || "Connection refused" in m -> "The server didn't answer. Is it on, and on this network?"
            else -> m
        }
    }

    override val root = ""

    private fun smbPath(p: String) = p.trim('/').replace('/', '\\')

    override fun list(folder: String): List<RemoteItem> = try {
        share.list(smbPath(folder)).filter { it.fileName != "." && it.fileName != ".." }.map {
            val dir = EnumWithValue.EnumUtils.isSet(it.fileAttributes, FileAttributes.FILE_ATTRIBUTE_DIRECTORY)
            val path = if (folder.trim('/').isEmpty()) it.fileName else folder.trim('/') + "/" + it.fileName
            RemoteItem(path, it.fileName, dir, it.endOfFile, it.lastWriteTime.toEpochMillis())
        }
    } catch (e: Exception) {
        throw SourceProblem(plain(e), e)
    }

    override fun read(item: RemoteItem, out: OutputStream) {
        try {
            share.openFile(smbPath(item.id), EnumSet.of(AccessMask.GENERIC_READ), null, SMB2ShareAccess.ALL, SMB2CreateDisposition.FILE_OPEN, null).use { f ->
                f.inputStream.use { it.copyTo(out) }
            }
        } catch (e: Exception) {
            throw SourceProblem(plain(e), e)
        }
    }

    override fun write(folder: String, name: String, size: Long, input: InputStream): RemoteItem? {
        val path = if (folder.trim('/').isEmpty()) name else folder.trim('/') + "/" + name
        try {
            share.openFile(smbPath(path), EnumSet.of(AccessMask.GENERIC_WRITE), null, SMB2ShareAccess.ALL, SMB2CreateDisposition.FILE_OVERWRITE_IF, null).use { f ->
                f.outputStream.use { input.copyTo(it) }
            }
        } catch (e: Exception) {
            throw SourceProblem(plain(e), e)
        }
        return RemoteItem(path, name, false, size, System.currentTimeMillis())
    }

    override fun makeFolder(parent: String, name: String): RemoteItem? {
        val path = if (parent.trim('/').isEmpty()) name else parent.trim('/') + "/" + name
        try {
            share.mkdir(smbPath(path))
        } catch (e: Exception) {
            throw SourceProblem(plain(e), e)
        }
        return RemoteItem(path, name, true, 0, System.currentTimeMillis())
    }

    override fun delete(item: RemoteItem) {
        try {
            if (item.isFolder) share.rmdir(smbPath(item.id), true) else share.rm(smbPath(item.id))
        } catch (e: Exception) {
            throw SourceProblem(plain(e), e)
        }
    }

    override fun rename(item: RemoteItem, newName: String): RemoteItem? {
        val parent = item.id.substringBeforeLast('/', "")
        val to = if (parent.isEmpty()) newName else "$parent/$newName"
        try {
            val access = EnumSet.of(AccessMask.DELETE, AccessMask.GENERIC_READ)
            if (item.isFolder) {
                share.openDirectory(smbPath(item.id), access, null, SMB2ShareAccess.ALL, SMB2CreateDisposition.FILE_OPEN, null).use { it.rename(smbPath(to)) }
            } else {
                share.openFile(smbPath(item.id), access, null, SMB2ShareAccess.ALL, SMB2CreateDisposition.FILE_OPEN, null).use { it.rename(smbPath(to)) }
            }
        } catch (e: Exception) {
            throw SourceProblem(plain(e), e)
        }
        return item.copy(id = to, name = newName)
    }

    override fun parent(folder: String): String? {
        val f = folder.trim('/')
        if (f.isEmpty()) return null
        return f.substringBeforeLast('/', "")
    }

    override fun folderName(folder: String) = folder.trim('/').substringAfterLast('/').ifEmpty { share.smbPath.shareName }

    override fun close() {
        try {
            share.close()
            session.close()
            connection.close()
        } catch (_: Exception) {
        }
        client.close()
    }
}
