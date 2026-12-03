package org.plentysoftware.files.clouds

import android.app.Activity
import android.net.Uri
import org.plentysoftware.files.R
import org.plentysoftware.share.PlentyFiles
import org.plentysoftware.ui.PlentyDialogs
import org.json.JSONObject
import java.util.UUID

/**
 * Bring in the remotes from an rclone.conf: WebDAV (Nextcloud, ownCloud and the rest), SMB, SFTP, FTP and S3.
 * Addresses, usernames and folders come across; passwords don't (rclone hides them in a way that's not meant to
 * be undone), so each asks for its password the first time you open it.
 */
object RcloneImport {
    fun run(activity: Activity, uri: Uri) {
        val text = try {
            activity.contentResolver.openInputStream(uri)?.use { String(PlentyFiles.readLimited(it, 1024 * 1024L), Charsets.UTF_8) } ?: ""
        } catch (_: Exception) {
            ""
        }
        val added = parse(text).onEach { Clouds.put(activity, it, null) }.size
        PlentyDialogs.show(activity, activity.getString(R.string.c_rclone),
            if (added == 0) activity.getString(R.string.c_rclone_none) else activity.getString(R.string.c_rclone_added, added),
            activity.getString(R.string.ok), { if (added > 0) activity.finish() })
    }

    fun parse(text: String): List<CloudAccount> {
        val sections = LinkedHashMap<String, MutableMap<String, String>>()
        var current: MutableMap<String, String>? = null
        for (raw in text.lines()) {
            val line = raw.trim()
            if (line.isEmpty() || line.startsWith("#") || line.startsWith(";")) continue
            if (line.startsWith("[") && line.endsWith("]")) {
                current = HashMap<String, String>().also { sections[line.trim('[', ']')] = it }
            } else if ('=' in line) {
                current?.set(line.substringBefore('=').trim().lowercase(), line.substringAfter('=').trim())
            }
        }
        return sections.mapNotNull { (name, s) ->
            val id = UUID.randomUUID().toString()
            when (s["type"]) {
                // rclone keeps the whole WebDAV address (Nextcloud's included); it's used as it is
                "webdav" -> CloudAccount(id, CloudType.WEBDAV, name, s["url"] ?: return@mapNotNull null, s["user"] ?: "")
                "smb" -> CloudAccount(id, CloudType.SMB, name, s["host"] ?: return@mapNotNull null, s["user"] ?: "", "", s["port"]?.toIntOrNull() ?: 0)
                "sftp" -> CloudAccount(id, CloudType.SFTP, name, s["host"] ?: return@mapNotNull null, s["user"] ?: "", "", s["port"]?.toIntOrNull() ?: 0)
                "ftp" -> CloudAccount(id, CloudType.FTP, name, s["host"] ?: return@mapNotNull null, s["user"] ?: "", "", s["port"]?.toIntOrNull() ?: 0,
                    JSONObject().put("ftps", s["explicit_tls"] == "true" || s["tls"] == "true"))
                "s3" -> CloudAccount(id, CloudType.S3, name, s["endpoint"] ?: "https://s3.amazonaws.com", s["access_key_id"] ?: "", "", 0,
                    JSONObject().put("region", s["region"] ?: ""))
                else -> null
            }
        }
    }
}
