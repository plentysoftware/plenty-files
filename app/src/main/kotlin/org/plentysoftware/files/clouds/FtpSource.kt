package org.plentysoftware.files.clouds

import org.plentysoftware.PlentyNet
import org.apache.commons.net.ftp.FTP
import org.apache.commons.net.ftp.FTPClient
import org.apache.commons.net.ftp.FTPReply
import org.apache.commons.net.ftp.FTPSClient
import java.io.InputStream
import java.io.OutputStream

/**
 * FTP and FTPS. Plain FTP sends passwords and files as they are, so Plenty Files only uses it for servers on your
 * own network; anything out on the internet must use FTPS (encrypted).
 */
class FtpSource(host: String, port: Int, user: String, password: String?, secure: Boolean, start: String) : Source {
    private val ftp: FTPClient = if (secure) FTPSClient(false) else FTPClient()

    init {
        if (!secure && !PlentyNet.isLocal(host.trim())) throw SourceProblem("Plain FTP isn't encrypted, so it's only for servers on your own network. Turn on FTPS.")
        try {
            ftp.connectTimeout = 20_000
            ftp.defaultTimeout = 60_000
            ftp.controlEncoding = "UTF-8"
            ftp.connect(host.trim(), if (port > 0) port else 21)
            if (!FTPReply.isPositiveCompletion(ftp.replyCode)) throw SourceProblem("The server didn't let Plenty Files in.")
            if (ftp is FTPSClient) {
                ftp.execPBSZ(0)
                ftp.execPROT("P")
            }
            if (!ftp.login(user.ifEmpty { "anonymous" }, password ?: "")) throw SourceProblem("The username or password wasn't accepted.")
            ftp.enterLocalPassiveMode()
            ftp.setFileType(FTP.BINARY_FILE_TYPE)
        } catch (e: SourceProblem) {
            quietClose()
            throw e
        } catch (e: Exception) {
            quietClose()
            throw SourceProblem(e.message ?: e.javaClass.simpleName, e)
        }
    }

    override val root: String = start.trim().ifEmpty { "/" }

    private fun join(folder: String, name: String) = folder.trimEnd('/') + "/" + name

    private fun ok(done: Boolean, what: String) {
        if (!done) throw SourceProblem("$what didn't work: ${ftp.replyString?.trim() ?: ""}")
    }

    override fun list(folder: String): List<RemoteItem> = ftp.listFiles(folder).filter { it.name != "." && it.name != ".." }.map {
        RemoteItem(join(folder, it.name), it.name, it.isDirectory, it.size, it.timestamp?.timeInMillis ?: 0)
    }

    override fun read(item: RemoteItem, out: OutputStream) = ok(ftp.retrieveFile(item.id, out), item.name)

    override fun write(folder: String, name: String, size: Long, input: InputStream): RemoteItem? {
        val path = join(folder, name)
        ok(ftp.storeFile(path, input), name)
        return RemoteItem(path, name, false, size, System.currentTimeMillis())
    }

    override fun makeFolder(parent: String, name: String): RemoteItem? {
        val path = join(parent, name)
        ok(ftp.makeDirectory(path), name)
        return RemoteItem(path, name, true, 0, System.currentTimeMillis())
    }

    override fun delete(item: RemoteItem) {
        if (item.isFolder) {
            list(item.id).forEach { delete(it) }
            ok(ftp.removeDirectory(item.id), item.name)
        } else ok(ftp.deleteFile(item.id), item.name)
    }

    override fun rename(item: RemoteItem, newName: String): RemoteItem? {
        val to = join(item.id.substringBeforeLast('/', ""), newName)
        ok(ftp.rename(item.id, to), item.name)
        return item.copy(id = to, name = newName)
    }

    override fun parent(folder: String): String? {
        val f = folder.trimEnd('/')
        if (f.isEmpty() || folder == root) return null
        return f.substringBeforeLast('/', "").ifEmpty { "/" }
    }

    override fun folderName(folder: String) = folder.trimEnd('/').substringAfterLast('/').ifEmpty { "/" }

    private fun quietClose() {
        try {
            if (ftp.isConnected) ftp.disconnect()
        } catch (_: Exception) {
        }
    }

    override fun close() {
        try {
            ftp.logout()
        } catch (_: Exception) {
        }
        quietClose()
    }
}
