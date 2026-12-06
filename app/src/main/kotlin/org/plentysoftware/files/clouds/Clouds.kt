package org.plentysoftware.files.clouds

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.view.View
import org.plentysoftware.files.R
import org.plentysoftware.files.ui.FilesUi
import org.plentysoftware.ui.PlentyDialogs
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID

/** The kinds of place you can add, and what each needs to sign in. */
enum class CloudType(val key: String, val label: Int, val group: Int, val mark: String, val defaultPort: Int = 0) {
    NEXTCLOUD("nextcloud", R.string.c_nextcloud, R.string.c_group_self_hosted, "Nc", 443),
    OPENCLOUD("opencloud", R.string.c_opencloud, R.string.c_group_self_hosted, "Oc", 443),
    OWNCLOUD("owncloud", R.string.c_owncloud, R.string.c_group_self_hosted, "oC", 443),
    SEAFILE("seafile", R.string.c_seafile, R.string.c_group_self_hosted, "Sf", 443),
    SMB("smb", R.string.c_smb, R.string.c_group_network, "SMB", 445),
    WEBDAV("webdav", R.string.c_webdav, R.string.c_group_network, "DAV", 443),
    SFTP("sftp", R.string.c_sftp, R.string.c_group_network, "SSH", 22),
    FTP("ftp", R.string.c_ftp, R.string.c_group_network, "FTP", 21),
    S3("s3", R.string.c_s3, R.string.c_group_other, "S3", 443),
    SAF("saf", R.string.f_other_apps_folder, R.string.c_group_other, "App", 0);

    companion object {
        fun of(key: String) = entries.firstOrNull { it.key == key }
    }
}

/** One place you added. Passwords aren't in here: they're sealed in [Secrets] under the account's id. */
data class CloudAccount(
    val id: String,
    val type: CloudType,
    val name: String,
    /** The server's address (https://cloud.example.com, 192.168.1.10, s3.example.com), or the folder's uri. */
    val address: String,
    val user: String = "",
    /** Where to start: a share name, a folder, a bucket. */
    val folder: String = "",
    val port: Int = 0,
    /** Anything else a type needs (S3's region, FTPS on). */
    val extra: JSONObject = JSONObject(),
) {
    fun toJson(withAddress: Boolean = true): JSONObject = JSONObject()
        .put("id", id).put("type", type.key).put("name", name)
        .put("address", if (withAddress) address else "").put("user", user).put("folder", folder).put("port", port).put("extra", extra)

    companion object {
        fun from(o: JSONObject): CloudAccount? {
            val type = CloudType.of(o.optString("type")) ?: return null
            return CloudAccount(
                o.optString("id").ifEmpty { UUID.randomUUID().toString() }, type, o.optString("name"), o.optString("address"),
                o.optString("user"), o.optString("folder"), o.optInt("port"), o.optJSONObject("extra") ?: JSONObject(),
            )
        }
    }
}

/**
 * Your clouds, network shares and folders from other apps. Kept in Plenty Files' private settings (passwords
 * sealed separately), shown on the Browse home, and browsed in [RemoteActivity].
 */
object Clouds {
    private const val PREFS = "plenty_files_clouds"
    private const val KEY = "accounts"
    private var list: MutableList<CloudAccount> = ArrayList()
    private var loaded = false

    fun load(c: Context) {
        if (loaded) return
        list = read(c)
        loaded = true
    }

    private fun read(c: Context): MutableList<CloudAccount> = try {
        val a = JSONArray(c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(KEY, "[]"))
        (0 until a.length()).mapNotNull { CloudAccount.from(a.getJSONObject(it)) }.toMutableList()
    } catch (_: Exception) {
        ArrayList()
    }

    private fun save(c: Context) {
        c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, JSONArray(list.map { it.toJson() }).toString()).apply()
        org.plentysoftware.files.sync.FilesSync.changed(c)
    }

    fun all(c: Context): List<CloudAccount> {
        load(c)
        return list.toList()
    }

    fun get(c: Context, id: String) = all(c).firstOrNull { it.id == id }

    fun put(c: Context, a: CloudAccount, secret: String?) {
        load(c)
        list.removeAll { it.id == a.id }
        list.add(a)
        if (secret != null) Secrets.put(c, a.id, secret)
        org.plentysoftware.files.sync.FilesSync.added(c, a.id)
        save(c)
    }

    fun remove(c: Context, id: String) {
        load(c)
        val a = list.firstOrNull { it.id == id }
        list.removeAll { it.id == id }
        Secrets.remove(c, id)
        // remembered as removed, so your other phones (through Plenty Connect) remove it too
        if (a != null && a.type != CloudType.SAF) org.plentysoftware.files.sync.FilesSync.removed(c, id)
        if (a?.type == CloudType.SAF) try {
            c.contentResolver.releasePersistableUriPermission(Uri.parse(a.address), Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION)
        } catch (_: Exception) {
        }
        save(c)
    }

    /**
     * Your clouds as they are after taking in your other phones' (Plenty Connect, [org.plentysoftware.files.sync.FilesSync]):
     * this phone's folders from other apps stay as they are, and nothing is sent back from here.
     */
    fun replaceFromSync(c: Context, merged: List<CloudAccount>) {
        load(c)
        val keep = list.filter { it.type == CloudType.SAF }
        val next = (keep + merged.filter { it.type != CloudType.SAF }).distinctBy { it.id }
        if (next == list) return
        list = next.toMutableList()
        c.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(KEY, JSONArray(list.map { it.toJson() }).toString()).apply()
    }

    /**
     * Clouds from a Plenty Files file (Your data's import, or Move to a new phone): each one this phone doesn't have
     * is added, without its password (asked for the first time it's opened). Ones already here are left as they are.
     * Returns how many were added. Call off the main thread.
     */
    fun takeIn(c: Context, incoming: List<CloudAccount>): Int {
        load(c)
        val have = list.map { it.id }.toSet()
        val new = incoming.filter { it.type != CloudType.SAF && it.id !in have }.distinctBy { it.id }
        if (new.isEmpty()) return 0
        list.addAll(new)
        new.forEach { org.plentysoftware.files.sync.FilesSync.added(c, it.id) }
        save(c)
        return new.size
    }

    /** Opens the source for an account (network ones can take a moment: call off the main thread). */
    fun source(c: Context, a: CloudAccount): Source = when (a.type) {
        CloudType.SAF -> SafSource(c, Uri.parse(a.address))
        else -> NetworkSources.open(c, a, Secrets.get(c, a.id))
    }

    fun icon(t: CloudType) = when (t) {
        CloudType.SMB, CloudType.SFTP, CloudType.FTP -> R.drawable.f_ic_nas
        CloudType.SAF -> R.drawable.f_ic_apps_share
        else -> R.drawable.f_ic_cloud
    }

    fun colour(t: CloudType) = when (t) {
        CloudType.SMB, CloudType.SFTP, CloudType.FTP -> "teal"
        CloudType.SAF -> "purple"
        CloudType.S3, CloudType.WEBDAV -> "green"
        else -> "blue"
    }

    /** The rows on the Browse home: each place you added, then "Add a cloud or share". */
    fun rows(activity: Activity): List<View> {
        val rows = ArrayList<View>()
        for (a in all(activity)) {
            val sub = when (a.type) {
                CloudType.SAF -> activity.getString(R.string.f_other_apps_folder)
                else -> listOfNotNull(activity.getString(a.type.label), a.user.takeIf { it.isNotEmpty() }).joinToString(" · ")
            }
            val row = FilesUi.row(activity, FilesUi.tile(activity, icon(a.type), FilesUi.ink(activity, colour(a.type)), 38, 20), a.name, sub, FilesUi.chevron(activity)) {
                RemoteActivity.open(activity, a.id)
            }
            row.setOnLongClickListener {
                PlentyDialogs.show(activity, activity.getString(R.string.f_remove_place), activity.getString(R.string.f_remove_place_sure, a.name),
                    activity.getString(R.string.f_remove_place), {
                        remove(activity, a.id)
                        (activity as? org.plentysoftware.files.activities.MainActivity)?.let { m -> m.recreateHome() }
                    }, activity.getString(R.string.cancel))
                true
            }
            rows.add(row)
        }
        rows.add(FilesUi.row(activity, FilesUi.accentTile(activity, R.drawable.f_ic_cloud_add, 38), activity.getString(R.string.f_add_cloud), null, FilesUi.chevron(activity)) {
            add(activity)
        })
        return rows
    }

    fun add(activity: Activity) {
        activity.startActivity(Intent(activity, AddCloudActivity::class.java))
    }
}
