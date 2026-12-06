package org.plentysoftware.files.data

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import org.plentysoftware.files.R
import org.plentysoftware.files.clouds.CloudAccount
import org.plentysoftware.files.clouds.Clouds
import org.plentysoftware.files.sync.FilesSync
import org.plentysoftware.share.PlentyDataSource
import org.plentysoftware.share.PlentyExport
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * What Your data's Export and Move to a new phone carry for Plenty Files besides its settings: the clouds and network
 * shares you saved. Names, addresses, usernames and folders only, the same as Plenty Connect keeps: never passwords
 * (the new phone asks the first time each is opened), never a folder from another app on this phone, and never your
 * files.
 */
object FilesData : PlentyDataSource {
    override val appName = "Plenty Files"
    override val kind = "clouds"

    /** The file's own name for what's in it. */
    private const val APP = "plenty-files"
    private const val MAX_IMPORT = 2 * 1024 * 1024
    private const val MAX_CLOUDS = 200

    /** The clouds as they go in a file: the same cleaning as Plenty Connect ([FilesSync.cleanCloud]). */
    fun cloudsJson(clouds: List<CloudAccount>): JSONObject = JSONObject()
        .put("app", APP).put("version", 1)
        .put("clouds", JSONArray(clouds.mapNotNull { FilesSync.cleanCloud(it)?.toJson() }))

    /** The clouds in a Plenty Files file, cleaned the same way; null if it isn't one. */
    fun cloudsFrom(json: JSONObject): List<CloudAccount>? {
        if (json.optString("app") != APP) return null
        val a = json.optJSONArray("clouds") ?: return emptyList()
        return (0 until minOf(a.length(), MAX_CLOUDS)).mapNotNull { i -> a.optJSONObject(i)?.let { CloudAccount.from(it) }?.let { FilesSync.cleanCloud(it) } }
    }

    override fun export(context: Context) = PlentyExport(
        "plenty-files-clouds-" + SimpleDateFormat("yyyy-MM-dd-HHmm", Locale.US).format(Date()) + ".json",
        "application/json",
        cloudsJson(Clouds.all(context)).toString(2).toByteArray(),
    )

    override fun import(context: Context, bytes: ByteArray, name: String?): String {
        val notOurs = context.getString(R.string.f_import_not_clouds)
        if (bytes.size > MAX_IMPORT) throw IllegalArgumentException(notOurs)
        val json = try {
            JSONObject(bytes.toString(Charsets.UTF_8))
        } catch (_: Exception) {
            throw IllegalArgumentException(notOurs)
        }
        val clouds = cloudsFrom(json) ?: throw IllegalArgumentException(notOurs)
        val added = Clouds.takeIn(context, clouds)
        if (added == 0) return context.getString(R.string.f_clouds_none_new)
        return context.resources.getQuantityString(R.plurals.f_clouds_added, added, added)
    }

    override fun partLine(context: Context, part: String): String? {
        val n = Clouds.all(context).count { FilesSync.cleanCloud(it) != null }
        if (n == 0) return context.getString(R.string.f_clouds_none_saved)
        return context.resources.getQuantityString(R.plurals.f_clouds_saved, n, n)
    }
}
