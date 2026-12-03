package org.plentysoftware.files.sync

import android.content.Context
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectPull
import org.plentysoftware.files.R
import org.plentysoftware.files.clouds.CloudAccount
import org.plentysoftware.files.clouds.Clouds
import org.plentysoftware.settings.PlentySettingsFile
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import org.fossify.commons.helpers.ensureBackgroundThread
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicBoolean

/**
 * What Plenty Files keeps on Plenty Connect: only its setup, as one private "settings" record. Your settings
 * (colours, accessibility, how folders show) and the clouds and shares you added: their names, addresses,
 * usernames and folders, never their passwords and never your files. A new phone that joins gets the same setup
 * and asks for each cloud's password the first time it's opened.
 */
object FilesSync {
    const val SETTINGS = "settings"
    private const val EVERY = 60 * 1000L
    private val running = AtomicBoolean(false)

    private fun prefs(c: Context) = c.getSharedPreferences("plenty_files_sync", Context.MODE_PRIVATE)

    fun register(app: Context) {
        org.plentysoftware.connect.ConnectSync.register(app) { c, force, done -> maybeSync(c, force, done) }
        org.plentysoftware.connect.Connect.onLeft = { c -> forget(c) }
        org.plentysoftware.welcome.PlentyWelcome.connectKinds = listOf(SETTINGS to app.getString(R.string.f_sync_kind))
    }

    /** Something worth sending changed (a cloud added, a setting): sent next time it syncs. */
    fun changed(c: Context) {
        prefs(c).edit().putBoolean("dirty", true).apply()
        maybeSync(c, force = true)
    }

    fun maybeSync(context: Context, force: Boolean = false, done: ((String?) -> Unit)? = null) {
        val app = context.applicationContext
        val client = Connect.client(app)
        if (!client.isJoined || (!force && System.currentTimeMillis() - Connect.lastSync(app) < EVERY) || !running.compareAndSet(false, true)) {
            done?.invoke(null)
            return
        }
        ensureBackgroundThread {
            val problem = try {
                if (Connect.sends(app, SETTINGS)) syncOnce(app)
                Connect.setLastSync(app, System.currentTimeMillis())
                null
            } catch (e: Exception) {
                e.message ?: e.javaClass.simpleName
            } finally {
                running.set(false)
            }
            Connect.setLastProblem(app, problem)
            done?.invoke(problem)
        }
    }

    private fun recordId(c: Context) = "files-" + (Connect.client(c).personId ?: "me")

    private fun values(c: Context): JSONObject {
        val v = JSONObject()
        v.put("settings", PlentySettingsFile.toJson(c))
        // addresses and usernames of your clouds go along (your own record, private to you); passwords never do
        v.put("clouds", JSONArray(Clouds.all(c).filter { it.type != org.plentysoftware.files.clouds.CloudType.SAF }.map { it.toJson() }))
        return v
    }

    private fun syncOnce(c: Context) {
        val client = Connect.client(c)
        val p = prefs(c)
        if (p.getBoolean("dirty", true)) {
            val data = Json.parseToJsonElement(JSONObject().put("app", c.packageName.removeSuffix(".debug")).put("values", values(c)).toString())
            val body = buildJsonObject {
                put("lastWins", true)
                put("changes", JsonArray(listOf(buildJsonObject {
                    put("c", SETTINGS)
                    put("id", recordId(c))
                    put("base", p.getLong("rev", 0))
                    put("share", "private")
                    put("deleted", false)
                    put("data", data)
                })))
            }
            val results = client.call("POST", "/api/v1/sync", body).jsonObject["results"]?.jsonArray
            val r = results?.firstOrNull()?.jsonObject
            if (r?.get("ok")?.jsonPrimitive?.booleanOrNull == true) {
                p.edit().putBoolean("dirty", false).putLong("rev", r["rev"]?.jsonPrimitive?.longOrNull ?: 0).apply()
            }
        }
        // from your other phones: their Plenty Files setup, brought in when this phone has nothing newer
        ConnectPull(c, client, "files").pull(listOf(SETTINGS)) { changes ->
            for (ch in changes) {
                if (ch.deleted || ch.id != recordId(c)) continue
                val data = ch.data ?: continue
                if (data["app"]?.jsonPrimitive?.contentOrNull?.removeSuffix(".debug") != c.packageName.removeSuffix(".debug")) continue
                if (ch.rev <= p.getLong("rev", 0)) continue
                try {
                    val values = JSONObject(data["values"].toString())
                    values.optJSONObject("settings")?.let { PlentySettingsFile.fromJson(c, it) }
                    values.optJSONArray("clouds")?.let { a ->
                        Clouds.merge(c, (0 until a.length()).mapNotNull { CloudAccount.from(a.getJSONObject(it)) })
                    }
                    p.edit().putLong("rev", ch.rev).apply()
                } catch (_: Exception) {
                }
            }
        }
    }

    fun forget(c: Context) {
        prefs(c).edit().clear().apply()
        ConnectPull(c, Connect.client(c), "files").reset()
    }
}
