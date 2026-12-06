package org.plentysoftware.files.sync

import android.content.Context
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectPull
import org.plentysoftware.files.R
import org.plentysoftware.files.clouds.CloudAccount
import org.plentysoftware.files.clouds.CloudType
import org.plentysoftware.files.clouds.Clouds
import org.plentysoftware.files.clouds.Secrets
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
 *
 * How it stays safe:
 * - It always takes in what's on the server before it sends, so a reinstall, the new app ID or a new phone gets
 *   your clouds back instead of sending an empty list over them. Taking in only adds or merges.
 * - Settings that belong to one phone (its storage and folders, root access, its name for nearby sharing) stay
 *   on that phone, both ways.
 * - A cloud you remove is remembered as removed, so another phone doesn't bring it back.
 * - Anything that looks like a password in a cloud's address (https://sam:secret@…) is taken out before sending.
 */
object FilesSync {
    const val SETTINGS = "settings"
    private const val EVERY = 60 * 1000L
    /** Plenty Files before the move to Plenty Software (4 Dec 2026): its setup is yours too. */
    private val OLD_APP_IDS = setOf("family.plenty.files")
    private const val MAX_CLOUDS = 200
    private const val MAX_REMOVED = 500
    private val running = AtomicBoolean(false)

    /**
     * Settings that are about this phone, not about you: where its storage, SD card and USB drive are, folders
     * on it, whether it's rooted and allowed root access, its name for nearby sharing, how many columns fit its
     * screen, notices it has shown. Never sent, and never taken from another phone.
     */
    private val THIS_PHONE_ONLY = Regex(
        "(?i)(root|path|uri|tree|folder|otg|^sd_|volume|external|internal_storage|device|share_name|^was_|^last_|temporarily|protected|column|_cnt$|^plenty_connect|^plenty_welcome)"
    )

    fun isThisPhoneOnly(key: String) = THIS_PHONE_ONLY.containsMatchIn(key)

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

    /** A cloud was removed here: remembered, so your other phones remove it too rather than bring it back. */
    fun removed(c: Context, id: String) {
        val now = removedIds(c) + id
        prefs(c).edit().putString("removed", JSONArray(now.toList().takeLast(MAX_REMOVED)).toString()).apply()
    }

    /** A cloud was added (again) here: no longer remembered as removed. */
    fun added(c: Context, id: String) {
        val ids = removedIds(c)
        if (id in ids) prefs(c).edit().putString("removed", JSONArray((ids - id).toList()).toString()).apply()
    }

    fun removedIds(c: Context): LinkedHashSet<String> = try {
        val a = JSONArray(prefs(c).getString("removed", "[]"))
        LinkedHashSet((0 until a.length()).map { a.getString(it) })
    } catch (_: Exception) {
        LinkedHashSet()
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
                // so people can send this phone files before Send through Plenty Connect was ever opened here
                org.plentysoftware.files.share.ParcelClient.publishQuietly(app)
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

    private fun myAppId(c: Context) = c.packageName.removeSuffix(".debug")

    /** Is a record's app this one (or Plenty Files before the move)? */
    private fun isMine(c: Context, app: String?): Boolean {
        val a = app?.removeSuffix(".debug") ?: return false
        return a == myAppId(c) || a in OLD_APP_IDS
    }

    /** A cloud's address with any username and password written into it taken out (https://sam:secret@host → https://host). */
    fun withoutSignIn(address: String): String {
        Regex("^([a-zA-Z][a-zA-Z0-9+.-]*://)([^/?#]*@)").find(address)?.let { m ->
            return m.groupValues[1] + address.substring(m.range.last + 1)
        }
        // no scheme, but "sam:secret@192.168.1.10"
        Regex("^[^/?#@:]*:[^/?#]*@").find(address)?.let { m -> return address.substring(m.range.last + 1) }
        return address
    }

    /** A cloud as it goes to (or comes from) the server: no SAF folders, nothing secret, only what each type uses. */
    fun cleanCloud(a: CloudAccount): CloudAccount? {
        if (a.type == CloudType.SAF) return null // another phone's app folders mean nothing elsewhere
        if (a.id.isBlank() || a.id.length > 100) return null
        val extra = JSONObject()
        if (a.type == CloudType.S3) a.extra.optString("region").take(40).takeIf { it.isNotEmpty() }?.let { extra.put("region", it) }
        if (a.type == CloudType.FTP) extra.put("ftps", a.extra.optBoolean("ftps", true))
        return a.copy(
            name = a.name.take(100),
            address = withoutSignIn(a.address).take(500),
            user = a.user.take(200),
            folder = a.folder.take(500),
            port = a.port.takeIf { it in 0..65535 } ?: 0,
            extra = extra,
        )
    }

    /** Your settings as they're sent: not secrets (left out by the settings file), and not this phone's own. */
    fun settingsToSend(c: Context): JSONObject {
        val all = PlentySettingsFile.toJson(c)
        val prefs = all.optJSONObject("Prefs") ?: return all
        val kept = JSONObject()
        prefs.keys().forEach { k -> if (!isThisPhoneOnly(k)) kept.put(k, prefs.get(k)) }
        return all.put("Prefs", kept)
    }

    /** Settings from your other phone, without anything about that phone. */
    private fun settingsToTake(json: JSONObject): JSONObject {
        val prefs = json.optJSONObject("Prefs") ?: return json
        val kept = JSONObject()
        prefs.keys().forEach { k -> if (!isThisPhoneOnly(k)) kept.put(k, prefs.get(k)) }
        return JSONObject(json.toString()).put("Prefs", kept)
    }

    /** The scanner's choices are text, which the shared settings file won't take: only known good values here. */
    private fun takeScannerChoices(c: Context, json: JSONObject) {
        val p = json.optJSONObject("Prefs") ?: return
        val edit = c.getSharedPreferences("Prefs", Context.MODE_PRIVATE).edit()
        p.optString("plenty_files_scan_format").takeIf { it in setOf("pdf", "jpg", "png") }?.let { edit.putString("plenty_files_scan_format", it) }
        p.optString("plenty_files_scan_page").takeIf { it in setOf("a4", "letter", "fit") }?.let { edit.putString("plenty_files_scan_page", it) }
        p.optString("plenty_files_scan_look").takeIf { v -> org.plentysoftware.files.scan.ScanImage.Look.entries.any { it.name == v } }
            ?.let { edit.putString("plenty_files_scan_look", it) }
        edit.apply()
    }

    private fun values(c: Context): JSONObject {
        val v = JSONObject()
        v.put("settings", settingsToSend(c))
        // addresses and usernames of your clouds go along (your own record, private to you); passwords never do
        v.put("clouds", JSONArray(Clouds.all(c).mapNotNull { cleanCloud(it)?.toJson() }))
        v.put("removed", JSONArray(removedIds(c).toList()))
        return v
    }

    /**
     * Your clouds here and on the server, put together: every cloud either has, minus any removed on either.
     * A cloud on both keeps this phone's version when this phone has changes not sent yet, otherwise the server's.
     */
    fun mergeClouds(local: List<CloudAccount>, remote: List<CloudAccount>, removed: Set<String>, localWins: Boolean): List<CloudAccount> {
        val out = LinkedHashMap<String, CloudAccount>()
        for (a in local) out[a.id] = a
        for (r in remote) {
            val here = out[r.id]
            if (here == null || (!localWins && here.type != CloudType.SAF)) out[r.id] = r
        }
        return out.values.filter { it.id !in removed }
    }

    private fun syncOnce(c: Context) {
        val client = Connect.client(c)
        val p = prefs(c)
        val fresh = p.getLong("rev", 0) == 0L
        // 1. take in what your other phones (or this phone before a reinstall) left on the server
        ConnectPull(c, client, "files").pull(listOf(SETTINGS)) { changes ->
            for (ch in changes) {
                if (ch.deleted || ch.id != recordId(c)) continue
                val data = ch.data ?: continue
                if (!isMine(c, data["app"]?.jsonPrimitive?.contentOrNull)) continue
                if (ch.rev <= p.getLong("rev", 0)) continue
                try {
                    val values = JSONObject(data["values"].toString())
                    val dirty = p.getBoolean("dirty", true) && p.getLong("rev", 0) != 0L
                    // settings: a new install takes yours; otherwise this phone's own unsent change is the newer one
                    if (!dirty) values.optJSONObject("settings")?.let { s ->
                        val take = settingsToTake(s)
                        try {
                            PlentySettingsFile.fromJson(c, take)
                        } catch (_: Exception) {
                        }
                        takeScannerChoices(c, take)
                    }
                    val remoteRemoved = values.optJSONArray("removed")?.let { a -> (0 until a.length()).mapNotNull { a.optString(it).takeIf { s -> s.isNotEmpty() } } } ?: emptyList()
                    val removed = removedIds(c).apply { addAll(remoteRemoved) }
                    val remote = values.optJSONArray("clouds")?.let { a ->
                        (0 until minOf(a.length(), MAX_CLOUDS)).mapNotNull { i -> a.optJSONObject(i)?.let { CloudAccount.from(it) }?.let { cleanCloud(it) } }
                    } ?: emptyList()
                    val local = Clouds.all(c)
                    val merged = mergeClouds(local, remote, removed, localWins = dirty)
                    for (gone in local.filter { l -> merged.none { it.id == l.id } }) Secrets.remove(c, gone.id)
                    Clouds.replaceFromSync(c, merged)
                    p.edit().putString("removed", JSONArray(removed.toList().takeLast(MAX_REMOVED)).toString()).putLong("rev", ch.rev).apply()
                    // what came back is sent again with anything this phone had, so the server has both
                    if (fresh || merged.size != remote.size) p.edit().putBoolean("dirty", true).apply()
                } catch (_: Exception) {
                }
            }
        }
        // 2. then send your setup, now including what was taken in
        if (p.getBoolean("dirty", true)) {
            val data = Json.parseToJsonElement(JSONObject().put("app", myAppId(c)).put("values", values(c)).toString())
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
            } else {
                // not kept (your space is full, say): the server's reason in plain words on the Plenty Connect page; it
                // goes again next time
                r?.let { org.plentysoftware.connect.ConnectProblem.of(it, recordId(c), SETTINGS, "") }?.let { throw IllegalStateException(it.words) }
            }
        }
    }

    fun forget(c: Context) {
        // leaving keeps your clouds and settings on this phone; only what it knew about the server goes
        prefs(c).edit().clear().apply()
        ConnectPull(c, Connect.client(c), "files").reset()
        org.plentysoftware.files.share.ParcelClient.forget(c)
    }
}
