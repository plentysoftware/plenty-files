package org.plentysoftware.files.share

import android.content.Context
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import kotlinx.serialization.json.putJsonObject
import org.plentysoftware.connect.Connect
import org.plentysoftware.connect.ConnectClient
import org.plentysoftware.files.clouds.Secrets
import java.io.File
import java.io.FileOutputStream

/**
 * Sending sealed files to people on your Plenty Connect server, and picking up what they sent you. The server
 * side arrives with Plenty Connect 0.17.0; until then [available] says the server needs updating.
 *
 * Server calls (signed by this phone, like all Plenty Connect calls):
 * - GET    /api/v1/people               → { people: [ { id, name, devices: [ { id, key, app } ] } ] }
 * - PUT    /api/v1/inbox-key            { key, app: "files" }
 * - POST   /api/v1/parcels              { to, keys: { deviceId: wrapped }, name, size, sha256 } → { id }
 * - PUT    /api/v1/parcels/{id}/body    the sealed bytes, streamed
 * - GET    /api/v1/parcels              → { parcels: [ { id, from, fromName, size, sent, expires, key, name } ] }
 * - GET    /api/v1/parcels/{id}/body    the sealed bytes
 * - DELETE /api/v1/parcels/{id}
 */
object ParcelClient {
    data class Person(val id: String, val name: String, val keys: Map<String, String>)
    data class Waiting(val id: String, val fromName: String, val size: Long, val sent: Long, val expires: Long, val key: String, val name: String)

    class NeedsUpdate : Exception("server needs updating")
    class NobodyCanReceive : Exception("no phones with Plenty Files")

    /** Until Plenty Connect can stream a download to a file, received parcels are held in memory: keep them sane. */
    const val MAX_RECEIVE = 256L * 1024 * 1024

    private fun client(c: Context): ConnectClient = Connect.client(c)

    fun joined(c: Context) = try {
        client(c).isJoined
    } catch (_: Exception) {
        false
    }

    private fun <T> call(block: () -> T): T = try {
        block()
    } catch (e: ConnectClient.ConnectException) {
        if (e.status == 404 || e.status == 405 || e.status == 501) throw NeedsUpdate()
        throw e
    }

    // ------------------------------------------------------------------ this phone's inbox key

    private const val PRIV = "parcel_inbox_private"
    private const val PUB = "parcel_inbox_public"
    private fun prefs(c: Context) = c.getSharedPreferences("plenty_files_parcels", Context.MODE_PRIVATE)

    /** This phone's inbox key pair, made the first time (the private half encrypted by Android's key store). */
    private fun inbox(c: Context): Pair<java.security.PrivateKey, ByteArray> {
        val priv = Secrets.get(c, PRIV)
        val pub = prefs(c).getString(PUB, null)
        if (priv != null && pub != null) return Parcel.privateKey(Parcel.unb64u(priv)) to Parcel.unb64u(pub)
        val pair = Parcel.newInbox()
        Secrets.put(c, PRIV, Parcel.b64u(pair.private.encoded))
        prefs(c).edit().putString(PUB, Parcel.b64u(pair.public.encoded)).putBoolean("published", false).apply()
        return pair.private to pair.public.encoded
    }

    /** Tells the server this phone's inbox key (once, and again after joining again). */
    fun publish(c: Context) {
        val (_, pub) = inbox(c)
        if (prefs(c).getBoolean("published", false) && prefs(c).getString("published_to", null) == client(c).serverId) return
        call {
            client(c).call("PUT", "/api/v1/inbox-key", buildJsonObject {
                put("key", Parcel.b64u(pub))
                put("app", "files")
            })
        }
        prefs(c).edit().putBoolean("published", true).putString("published_to", client(c).serverId).apply()
    }

    // ------------------------------------------------------------------ sending

    /** Everyone on the server who has a phone with Plenty Files (you're left out). */
    fun people(c: Context): List<Person> = call {
        publish(c)
        val me = client(c).personId
        val o = client(c).call("GET", "/api/v1/people").jsonObject
        (o["people"] as? JsonArray ?: JsonArray(emptyList())).mapNotNull { e ->
            val p = e as? JsonObject ?: return@mapNotNull null
            val id = p["id"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
            if (id == me) return@mapNotNull null
            val keys = (p["devices"] as? JsonArray)?.mapNotNull { d ->
                val dev = d as? JsonObject ?: return@mapNotNull null
                if (dev["app"]?.jsonPrimitive?.contentOrNull?.let { it != "files" } == true) return@mapNotNull null
                val did = dev["id"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
                val key = dev["key"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
                did to key
            }?.toMap() ?: emptyMap()
            Person(id, p["name"]?.jsonPrimitive?.contentOrNull ?: "?", keys)
        }.sortedBy { it.name.lowercase() }
    }

    /** Seals [file] for [to]'s phones and sends it; [progress] gets bytes done of the file. */
    fun send(c: Context, file: File, name: String, to: Person, progress: (Long) -> Unit) {
        if (to.keys.isEmpty()) throw NobodyCanReceive()
        val fileKey = Parcel.newFileKey()
        val sealed = File(c.cacheDir, "parcel-out-${System.nanoTime()}")
        try {
            val sha = FileOutputStream(sealed).use { out -> file.inputStream().use { Parcel.sealStream(fileKey, it, out, progress) } }
            val o = call {
                client(c).call("POST", "/api/v1/parcels", buildJsonObject {
                    put("to", to.id)
                    putJsonObject("keys") { to.keys.forEach { (dev, key) -> put(dev, Parcel.wrap(fileKey, key)) } }
                    put("name", Parcel.sealName(fileKey, name))
                    put("size", sealed.length())
                    put("sha256", sha)
                }).jsonObject
            }
            val id = o["id"]?.jsonPrimitive?.contentOrNull ?: throw NeedsUpdate()
            call { client(c).uploadStream("/api/v1/parcels/$id/body", sealed.length(), sha) { sealed.inputStream() } }
        } finally {
            sealed.delete()
        }
    }

    // ------------------------------------------------------------------ receiving

    fun waiting(c: Context): List<Waiting> = call {
        publish(c)
        val (priv, pub) = inbox(c)
        val o = client(c).call("GET", "/api/v1/parcels").jsonObject
        (o["parcels"] as? JsonArray ?: JsonArray(emptyList())).mapNotNull { e ->
            val p = e as? JsonObject ?: return@mapNotNull null
            val id = p["id"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
            val key = p["key"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
            // the name is sealed too: open it here so the list can show it
            val name = try {
                Parcel.openName(Parcel.unwrap(key, priv, pub), p["name"]?.jsonPrimitive?.contentOrNull ?: "")
            } catch (_: Exception) {
                return@mapNotNull null
            }
            Waiting(id, p["fromName"]?.jsonPrimitive?.contentOrNull ?: "?", p["size"]?.jsonPrimitive?.longOrNull ?: 0L,
                p["sent"]?.jsonPrimitive?.longOrNull ?: 0L, p["expires"]?.jsonPrimitive?.longOrNull ?: 0L, key, name)
        }
    }

    /** Downloads, checks and opens [w] into [dir] (a free name is picked), then takes it off the server. */
    fun receive(c: Context, w: Waiting, dir: File): File {
        if (w.size > MAX_RECEIVE) throw IllegalStateException("too big")
        val (priv, pub) = inbox(c)
        val fileKey = Parcel.unwrap(w.key, priv, pub)
        val sealed = call { client(c).download("/api/v1/parcels/${w.id}/body") }
        dir.mkdirs()
        val base = w.name.substringBeforeLast('.', w.name)
        val ext = w.name.substringAfterLast('.', "").let { if (it.isEmpty() || it == w.name) "" else ".$it" }
        var out = File(dir, w.name)
        var n = 2
        while (out.exists()) out = File(dir, "$base ($n)$ext").also { n++ }
        val part = File(dir, ".${out.name}.part")
        try {
            FileOutputStream(part).use { Parcel.openStream(fileKey, sealed.inputStream(), it) }
            if (!part.renameTo(out)) throw java.io.IOException("couldn't save")
        } catch (e: Exception) {
            part.delete()
            throw e
        }
        try {
            client(c).call("DELETE", "/api/v1/parcels/${w.id}")
        } catch (_: Exception) {
        }
        return out
    }

    fun decline(c: Context, w: Waiting) = call { client(c).call("DELETE", "/api/v1/parcels/${w.id}") }
}
