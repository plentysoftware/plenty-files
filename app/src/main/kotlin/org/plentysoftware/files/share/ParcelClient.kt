package org.plentysoftware.files.share

import android.content.Context
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.contentOrNull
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
import java.io.IOException
import java.io.PipedInputStream
import java.io.PipedOutputStream

/**
 * Sending sealed files to people on your Plenty Connect server, and picking up what they sent you. The server
 * says it can do this in hello's `features` ("parcels", Plenty Connect 0.20.0); a server without it needs updating
 * ([NeedsUpdate]). The app never compares version numbers.
 *
 * Server calls (signed by this phone, like all Plenty Connect calls):
 * - GET    /api/v1/people               → { people: [ { id, name, devices: [ { id, key, app } ] } ] }
 * - PUT    /api/v1/inbox-key            { key, app: "files" }
 * - POST   /api/v1/parcels              { to, keys: { deviceId: wrapped }, name, size, sha256 } → { id, expires }
 * - PUT    /api/v1/parcels/{id}/body    the sealed bytes, streamed (signed by their SHA-256, X-Content-SHA256)
 * - GET    /api/v1/parcels              → { parcels: [ { id, from, fromName, size, sent, expires, key, name } ] }
 * - GET    /api/v1/parcels/{id}/body    the sealed bytes, streamed down (any size, never held in memory)
 * - DELETE /api/v1/parcels/{id}
 * Refusals come with words to show: 413 too-big / too-much-waiting / too-much-sent, 507 full ([Refused]).
 */
object ParcelClient {
    data class Person(val id: String, val name: String, val keys: Map<String, String>)
    data class Waiting(val id: String, val fromName: String, val size: Long, val sent: Long, val expires: Long, val key: String, val name: String)

    /** The server can't take parcels yet (no "parcels" in its features, or it doesn't know the calls). */
    class NeedsUpdate : Exception("server needs updating")
    class NobodyCanReceive : Exception("no phones with Plenty Files")

    /** The server said no, in words meant for people (too big, too much waiting, server full). */
    class Refused(message: String) : Exception(message)

    /** Not enough room on this phone for what's being picked up. */
    class NoRoom(val needed: Long) : Exception("not enough room")

    /** What the server calls a parcel: "pcl_" and 16 more letters (anything else is never put in a path). */
    private val PARCEL_ID = Regex("^pcl_[A-Za-z0-9_-]{16}$")
    fun isParcelId(id: String) = PARCEL_ID.matches(id)

    const val FEATURE = "parcels"

    private fun client(c: Context): ConnectClient = Connect.client(c)

    fun joined(c: Context) = try {
        client(c).isJoined
    } catch (_: Exception) {
        false
    }

    private fun <T> call(block: () -> T): T = try {
        block()
    } catch (e: ConnectClient.ConnectException) {
        throw plain(e)
    }

    /** A server refusal in plain words; a server that doesn't know the call needs an update. */
    private fun plain(e: ConnectClient.ConnectException): Exception = when {
        e.status == 405 || e.status == 501 -> NeedsUpdate()
        // a call the server doesn't have at all (an older server answers 404 "not-found" for unknown routes)
        e.status == 404 && FEATURE !in known -> NeedsUpdate()
        e.status == 413 || e.status == 507 || e.code in REFUSALS -> Refused(e.message ?: "The server said no.")
        else -> e
    }

    private val REFUSALS = setOf("too-big", "too-much-waiting", "too-much-sent", "full", "person", "keys", "not-found", "uploaded", "checksum", "size")

    // ------------------------------------------------------------------ what the server can do

    /** What the server said it can do, the last time it was asked ([checkServer]). */
    @Volatile
    private var known: Set<String> = emptySet()

    /**
     * Asks the server what it can do (hello's `features`) and throws [NeedsUpdate] if it can't take parcels.
     * Call from a background thread before the first parcel call on a screen.
     */
    fun checkServer(c: Context) {
        val hello = client(c).hello()
        known = (hello["features"] as? JsonArray)?.mapNotNull { (it as? JsonPrimitive)?.contentOrNull }?.toSet().orEmpty()
        prefs(c).edit().putBoolean("server_has_parcels", FEATURE in known).apply()
        if (FEATURE !in known) throw NeedsUpdate()
    }

    /** What the last check said (false until a check said yes). */
    fun serverHasParcels(c: Context) = prefs(c).getBoolean("server_has_parcels", false)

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
        prefs(c).edit().putString(PUB, Parcel.b64u(pair.public.encoded)).remove(PUBLISHED_TO).apply()
        return pair.private to pair.public.encoded
    }

    private const val PUBLISHED_TO = "published_to"

    /** Which server and phone the inbox key was given to: after joining again (a new device), it's given again. */
    private fun where(c: Context) = "${client(c).serverId}/${client(c).deviceId}"

    /** Tells the server this phone's inbox key (once per server and join). */
    fun publish(c: Context) {
        val (_, pub) = inbox(c)
        if (prefs(c).getString(PUBLISHED_TO, null) == where(c)) return
        call {
            client(c).call("PUT", "/api/v1/inbox-key", buildJsonObject {
                put("key", Parcel.b64u(pub))
                put("app", "files")
            })
        }
        prefs(c).edit().putString(PUBLISHED_TO, where(c)).apply()
    }

    /**
     * From the background sync: gives the server this phone's inbox key if it hasn't got it, so people can send to
     * this phone before Send through Plenty Connect was ever opened here. Quiet, and tried at most once a day.
     */
    fun publishQuietly(c: Context) {
        if (!joined(c) || prefs(c).getString(PUBLISHED_TO, null) == where(c)) return
        val now = System.currentTimeMillis()
        if (now - prefs(c).getLong("publish_tried", 0) < 24 * 3600_000L) return
        prefs(c).edit().putLong("publish_tried", now).apply()
        try {
            publish(c)
        } catch (_: Exception) {
            // an older server, or offline: next time
        }
    }

    /** Left the server: the key goes to the next server (or this one again) when joined. */
    fun forget(c: Context) {
        prefs(c).edit().remove(PUBLISHED_TO).remove("publish_tried").remove("server_has_parcels").apply()
        known = emptySet()
    }

    // ------------------------------------------------------------------ sending

    /** Everyone on the server (you're left out); [Person.keys] is empty for people with no phone that can take files. */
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
            Person(id, p["name"]?.jsonPrimitive?.contentOrNull?.take(100) ?: "?", keys)
        }.sortedBy { it.name.lowercase() }
    }

    /**
     * Seals what [open] gives (read once, straight into the sealed copy: no plain copy is made) for [to]'s phones and
     * sends it; [progress] gets bytes done of the file.
     */
    fun send(c: Context, open: () -> java.io.InputStream, name: String, to: Person, progress: (Long) -> Unit, uploading: (Long, Long) -> Unit = { _, _ -> }) {
        if (to.keys.isEmpty()) throw NobodyCanReceive()
        val fileKey = Parcel.newFileKey()
        val sealed = File(c.cacheDir, "parcel-out-${System.nanoTime()}")
        try {
            val sha = FileOutputStream(sealed).use { out -> open().use { Parcel.sealStream(fileKey, it, out, progress) } }
            val o = call {
                client(c).call("POST", "/api/v1/parcels", buildJsonObject {
                    put("to", to.id)
                    putJsonObject("keys") { to.keys.forEach { (dev, key) -> put(dev, Parcel.wrap(fileKey, key)) } }
                    put("name", Parcel.sealName(fileKey, name))
                    put("size", sealed.length())
                    put("sha256", sha)
                }).jsonObject
            }
            val id = o["id"]?.jsonPrimitive?.contentOrNull?.takeIf { isParcelId(it) } ?: throw NeedsUpdate()
            try {
                val total = sealed.length()
                call { client(c).uploadStream("/api/v1/parcels/$id/body", total, sha) { Counting(sealed.inputStream()) { uploading(it, total) } } }
            } catch (e: Exception) {
                // the parcel can't be finished: take it off the server so it doesn't count against anyone
                try {
                    client(c).call("DELETE", "/api/v1/parcels/$id")
                } catch (_: Exception) {
                }
                throw e
            }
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
            val id = p["id"]?.jsonPrimitive?.contentOrNull?.takeIf { isParcelId(it) } ?: return@mapNotNull null
            val key = p["key"]?.jsonPrimitive?.contentOrNull ?: return@mapNotNull null
            // the name is sealed too: open it here so the list can show it
            val name = try {
                Parcel.openName(Parcel.unwrap(key, priv, pub), p["name"]?.jsonPrimitive?.contentOrNull ?: "")
            } catch (_: Exception) {
                return@mapNotNull null
            }
            Waiting(id, p["fromName"]?.jsonPrimitive?.contentOrNull?.take(100) ?: "?", p["size"]?.jsonPrimitive?.longOrNull ?: 0L,
                p["sent"]?.jsonPrimitive?.longOrNull ?: 0L, p["expires"]?.jsonPrimitive?.longOrNull ?: 0L, key, name)
        }
    }

    /** A name in [dir] that isn't taken yet: "Report.pdf", then "Report (2).pdf" and so on. */
    fun freeName(dir: File, name: String): File {
        val base = name.substringBeforeLast('.', name)
        val ext = name.substringAfterLast('.', "").let { if (it.isEmpty() || it == name) "" else ".$it" }
        var out = File(dir, name)
        var n = 2
        while (out.exists() || File(dir, ".${out.name}.part").exists()) out = File(dir, "$base ($n)$ext").also { n++ }
        return out
    }

    /**
     * Downloads [w] (streamed: any size the server allows, never held in memory), checks and opens it into [dir] (a
     * free name is picked), then takes it off the server. [progress] gets (bytes so far, total). Nothing is left
     * behind if anything goes wrong; it stays waiting on the server then.
     */
    fun receive(c: Context, w: Waiting, dir: File, progress: (Long, Long) -> Unit = { _, _ -> }): File {
        if (!isParcelId(w.id)) throw IllegalArgumentException("not a parcel")
        val (priv, pub) = inbox(c)
        val fileKey = Parcel.unwrap(w.key, priv, pub)
        dir.mkdirs()
        // the opened file is a little smaller than the sealed one: room for the sealed size is enough
        if (dir.usableSpace in 0 until w.size + 16L * 1024 * 1024) throw NoRoom(w.size)
        val out = freeName(dir, Parcel.safeName(w.name))
        val part = File(dir, ".${out.name}.part")
        try {
            FileOutputStream(part).use { sink -> streamOpen(c, w, fileKey, sink, progress) }
            if (!part.renameTo(out)) throw IOException("couldn't save")
        } catch (e: Exception) {
            part.delete()
            throw e
        }
        try {
            client(c).call("DELETE", "/api/v1/parcels/${w.id}")
        } catch (_: Exception) {
            // it goes by itself after 7 days
        }
        return out
    }

    /**
     * The sealed body comes down on one thread (ConnectClient.downloadStream) into a pipe, and is checked and opened
     * piece by piece on this one into [sink]: nothing sealed is kept on the phone, and the first damaged piece stops it.
     */
    private fun streamOpen(c: Context, w: Waiting, fileKey: ByteArray, sink: java.io.OutputStream, progress: (Long, Long) -> Unit) {
        val input = PipedInputStream(1024 * 1024)
        val pipe = PipedOutputStream(input)
        val readerStopped = java.util.concurrent.atomic.AtomicBoolean(false)
        var failed: Exception? = null
        val down = Thread({
            try {
                pipe.use { p -> client(c).downloadStream("/api/v1/parcels/${w.id}/body", p) { got, size -> progress(got, if (size > 0) size else w.size) } }
            } catch (e: Exception) {
                // once the opening side has stopped (a damaged piece), the closed pipe isn't the download's fault
                if (!readerStopped.get()) failed = e
            }
        }, "parcel-download")
        down.start()
        try {
            Parcel.openStream(fileKey, input, sink)
        } catch (e: Exception) {
            readerStopped.set(true)
            try {
                input.close()
            } catch (_: Exception) {
            }
            down.join(30_000)
            // the download's own problem ("can't reach the server") says more than "cut short"
            failed?.let { f -> throw downloadProblem(f) }
            throw e
        }
        down.join(30_000)
        input.close()
        failed?.let { f -> throw downloadProblem(f) }
    }

    /**
     * Why a pickup's download failed. A server that won't stream a parcel's sealed body without the encrypted link
     * (400 "box": Plenty Connect 0.20.0 with encryption required) needs an update: the body is sealed end to end and
     * signed, so it never goes through the link.
     */
    private fun downloadProblem(f: Exception): Exception {
        val e = f as? ConnectClient.ConnectException ?: return f
        if (e.code == "box" && e.status == 400) return NeedsUpdate()
        return plain(e)
    }

    fun decline(c: Context, w: Waiting) {
        if (!isParcelId(w.id)) return
        call { client(c).call("DELETE", "/api/v1/parcels/${w.id}") }
    }

    /** Says how much has been read so far (for "Sending… 40%"), every 256 KB or so. */
    private class Counting(inner: java.io.InputStream, private val onRead: (Long) -> Unit) : java.io.FilterInputStream(inner) {
        private var done = 0L
        private var told = 0L

        private fun add(n: Int) {
            if (n <= 0) return
            done += n
            if (done - told >= 256 * 1024) {
                told = done
                onRead(done)
            }
        }

        override fun read(): Int = super.read().also { if (it >= 0) add(1) }
        override fun read(b: ByteArray, off: Int, len: Int): Int = super.read(b, off, len).also { add(it) }
    }
}
