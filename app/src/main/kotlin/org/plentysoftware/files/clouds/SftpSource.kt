package org.plentysoftware.files.clouds

import android.content.Context
import android.util.Base64
import net.schmizz.sshj.AndroidConfig
import net.schmizz.sshj.SSHClient
import net.schmizz.sshj.sftp.OpenMode
import net.schmizz.sshj.sftp.SFTPClient
import net.schmizz.sshj.transport.verification.HostKeyVerifier
import java.io.InputStream
import java.io.OutputStream
import java.security.MessageDigest
import java.security.PublicKey
import java.security.Security
import java.util.EnumSet

/**
 * SFTP: files over SSH, on a NAS, a server or a Raspberry Pi. Everything is encrypted. The first time, the
 * server's key is shown so you can check it; after that, a different key stops the connection (it could be
 * someone pretending to be your server) until you say it's fine.
 */
class SftpSource(context: Context, accountId: String, host: String, port: Int, user: String, password: String?, start: String) : Source {
    /** The server's key isn't trusted yet: [fingerprint] is shown, and trusting it stores it. */
    class NewKey(val fingerprint: String, val changed: Boolean) : Exception("new host key")

    private val ssh: SSHClient
    private val sftp: SFTPClient

    init {
        useFullBouncyCastle()
        val prefs = context.getSharedPreferences("plenty_files_host_keys", Context.MODE_PRIVATE)
        val known = prefs.getString(accountId, null)
        ssh = SSHClient(AndroidConfig())
        ssh.connectTimeout = 20_000
        ssh.timeout = 60_000
        ssh.addHostKeyVerifier(object : HostKeyVerifier {
            override fun verify(hostname: String?, port: Int, key: PublicKey?): Boolean {
                val fp = fingerprint(key ?: return false)
                if (known == fp) return true
                throw NewKey(fp, known != null)
            }

            override fun findExistingAlgorithms(hostname: String?, port: Int): MutableList<String> = mutableListOf()
        })
        try {
            ssh.connect(host.trim(), if (port > 0) port else 22)
            ssh.authPassword(user, password ?: "")
            sftp = ssh.newSFTPClient()
        } catch (e: Exception) {
            val newKey = generateSequence(e as Throwable) { it.cause }.filterIsInstance<NewKey>().firstOrNull()
            try {
                ssh.disconnect()
            } catch (_: Exception) {
            }
            if (newKey != null) throw newKey
            val m = e.message ?: e.javaClass.simpleName
            throw SourceProblem(
                when {
                    "Exhausted available authentication" in m || "auth" in m.lowercase() -> "The username or password wasn't accepted."
                    "refused" in m.lowercase() -> "The server didn't answer on that port."
                    else -> m
                }, e
            )
        }
    }

    override val root: String = start.trim().ifEmpty { "." }

    private fun join(folder: String, name: String) = if (folder == "." || folder.isEmpty()) name else folder.trimEnd('/') + "/" + name

    override fun list(folder: String): List<RemoteItem> = wrap {
        sftp.ls(folder).filter { it.name != "." && it.name != ".." }.map {
            RemoteItem(join(folder, it.name), it.name, it.isDirectory, it.attributes.size, it.attributes.mtime * 1000)
        }
    }

    override fun read(item: RemoteItem, out: OutputStream) = wrap {
        sftp.open(item.id, EnumSet.of(OpenMode.READ)).use { f -> f.RemoteFileInputStream().use { it.copyTo(out) } }
        Unit
    }

    override fun write(folder: String, name: String, size: Long, input: InputStream): RemoteItem? = wrap {
        val path = join(folder, name)
        sftp.open(path, EnumSet.of(OpenMode.WRITE, OpenMode.CREAT, OpenMode.TRUNC)).use { f -> f.RemoteFileOutputStream().use { input.copyTo(it) } }
        RemoteItem(path, name, false, size, System.currentTimeMillis())
    }

    override fun makeFolder(parent: String, name: String): RemoteItem? = wrap {
        val path = join(parent, name)
        sftp.mkdir(path)
        RemoteItem(path, name, true, 0, System.currentTimeMillis())
    }

    override fun delete(item: RemoteItem) = wrap {
        if (item.isFolder) deleteTree(item.id) else sftp.rm(item.id)
    }

    private fun deleteTree(path: String) {
        sftp.ls(path).filter { it.name != "." && it.name != ".." }.forEach {
            val p = join(path, it.name)
            if (it.isDirectory) deleteTree(p) else sftp.rm(p)
        }
        sftp.rmdir(path)
    }

    override fun rename(item: RemoteItem, newName: String): RemoteItem? = wrap {
        val to = join(item.id.substringBeforeLast('/', "."), newName)
        sftp.rename(item.id, to)
        item.copy(id = to, name = newName)
    }

    override fun parent(folder: String): String? {
        if (folder == root || folder == "." || folder == "/") return null
        return folder.substringBeforeLast('/', ".").ifEmpty { "/" }
    }

    override fun folderName(folder: String) = folder.trimEnd('/').substringAfterLast('/').ifEmpty { folder }

    override fun close() {
        try {
            sftp.close()
            ssh.disconnect()
        } catch (_: Exception) {
        }
    }

    private fun <T> wrap(block: () -> T): T = try {
        block()
    } catch (e: SourceProblem) {
        throw e
    } catch (e: Exception) {
        throw SourceProblem(e.message ?: e.javaClass.simpleName, e)
    }

    companion object {
        fun fingerprint(key: PublicKey): String =
            "SHA256:" + Base64.encodeToString(MessageDigest.getInstance("SHA-256").digest(key.encoded), Base64.NO_WRAP or Base64.NO_PADDING)

        fun trust(context: Context, accountId: String, fingerprint: String) =
            context.getSharedPreferences("plenty_files_host_keys", Context.MODE_PRIVATE).edit().putString(accountId, fingerprint).apply()

        @Volatile
        private var bcReady = false

        /** Android ships a cut-down BouncyCastle; SSH needs the full one, put first. */
        private fun useFullBouncyCastle() {
            if (bcReady) return
            synchronized(this) {
                if (bcReady) return
                try {
                    Security.removeProvider("BC")
                    Security.insertProviderAt(org.bouncycastle.jce.provider.BouncyCastleProvider(), 1)
                } catch (_: Exception) {
                }
                bcReady = true
            }
        }
    }
}
