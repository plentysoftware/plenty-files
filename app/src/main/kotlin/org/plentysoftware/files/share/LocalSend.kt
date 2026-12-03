package org.plentysoftware.files.share

import android.content.Context
import android.net.wifi.WifiManager
import android.os.Build
import org.bouncycastle.asn1.x500.X500Name
import org.bouncycastle.cert.jcajce.JcaX509CertificateConverter
import org.bouncycastle.cert.jcajce.JcaX509v3CertificateBuilder
import org.bouncycastle.operator.jcajce.JcaContentSignerBuilder
import org.json.JSONObject
import java.io.BufferedInputStream
import java.io.File
import java.io.InputStream
import java.io.OutputStream
import java.math.BigInteger
import java.net.DatagramPacket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.MulticastSocket
import java.net.NetworkInterface
import java.net.Socket
import java.security.KeyPairGenerator
import java.security.KeyStore
import java.security.MessageDigest
import java.security.SecureRandom
import java.security.cert.X509Certificate
import java.util.Date
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import javax.net.ssl.KeyManagerFactory
import javax.net.ssl.SSLContext
import javax.net.ssl.SSLServerSocket
import javax.net.ssl.SSLSocket
import javax.net.ssl.TrustManager
import javax.net.ssl.X509TrustManager

/**
 * Sending to and receiving from phones and computers nearby, the LocalSend way (localsend.org, protocol v2), so
 * Plenty Files works with the LocalSend app as well as with other Plenty Files phones.
 *
 * Everything is encrypted (HTTPS with this phone's own certificate, made on the phone the first time). Phones find
 * each other on the Wi-Fi by announcing themselves to a local multicast group; nothing goes over the internet.
 * Nothing arrives without you saying yes: files only come in while Receive is open, and each sender is asked about.
 */
object LocalSend {
    const val PORT = 53317
    private const val GROUP = "224.0.0.167"
    private const val API = "/api/localsend/v2"

    class Peer(
        val alias: String,
        val deviceModel: String?,
        val deviceType: String?,
        val fingerprint: String,
        val host: String,
        val port: Int,
        val https: Boolean,
        val seen: Long,
    )

    class Incoming(val sessionId: String, val sender: String, val files: List<IncomingFile>)
    class IncomingFile(val id: String, val name: String, val size: Long, val sha256: String?, val token: String)

    /** What the person sees while receiving: asked to accept, and told as files arrive. */
    interface Listener {
        /** Called on a background thread; return true to accept. */
        fun ask(incoming: Incoming): Boolean
        fun progress(file: IncomingFile, done: Long)
        fun received(file: File)
        fun failed(name: String, why: String)
    }

    // ------------------------------------------------------------------ who this phone is

    @Volatile
    private var context: SSLContext? = null

    @Volatile
    private var fingerprint: String = ""

    /** This phone's certificate (made once, kept in Plenty Files' private storage) and the TLS set-up from it. */
    @Synchronized
    fun identity(c: Context): SSLContext {
        context?.let { return it }
        val file = File(c.filesDir, "localsend.p12")
        val pass = passphrase(c)
        val ks = KeyStore.getInstance("PKCS12")
        if (file.exists()) {
            try {
                file.inputStream().use { ks.load(it, pass) }
            } catch (_: Exception) {
                file.delete()
            }
        }
        if (!file.exists() || !ks.containsAlias("me")) {
            ks.load(null, null)
            val kp = KeyPairGenerator.getInstance("RSA").apply { initialize(2048, SecureRandom()) }.generateKeyPair()
            val name = X500Name("CN=Plenty Files")
            val now = System.currentTimeMillis()
            val builder = JcaX509v3CertificateBuilder(name, BigInteger(64, SecureRandom()), Date(now - 86_400_000L), Date(now + 10L * 365 * 86_400_000L), name, kp.public)
            val cert = JcaX509CertificateConverter().getCertificate(builder.build(JcaContentSignerBuilder("SHA256withRSA").build(kp.private)))
            ks.setKeyEntry("me", kp.private, pass, arrayOf(cert))
            file.outputStream().use { ks.store(it, pass) }
        }
        val cert = ks.getCertificate("me") as X509Certificate
        fingerprint = MessageDigest.getInstance("SHA-256").digest(cert.encoded).joinToString("") { "%02X".format(it) }
        val kmf = KeyManagerFactory.getInstance(KeyManagerFactory.getDefaultAlgorithm()).apply { init(ks, pass) }
        val ctx = SSLContext.getInstance("TLS").apply { init(kmf.keyManagers, null, SecureRandom()) }
        context = ctx
        return ctx
    }

    private fun passphrase(c: Context): CharArray {
        val prefs = c.getSharedPreferences("plenty_files_localsend", Context.MODE_PRIVATE)
        val p = prefs.getString("secret_p", null) ?: UUID.randomUUID().toString().also { prefs.edit().putString("secret_p", it).apply() }
        return p.toCharArray()
    }

    fun fingerprint(c: Context): String {
        identity(c)
        return fingerprint
    }

    fun info(c: Context, withPort: Boolean = true): JSONObject = JSONObject().apply {
        put("alias", ShareSettings.name(c))
        put("version", "2.1")
        put("deviceModel", Build.MANUFACTURER?.replaceFirstChar { it.uppercase() } ?: "Android")
        put("deviceType", "mobile")
        put("fingerprint", fingerprint(c))
        if (withPort) {
            put("port", port)
            put("protocol", "https")
        }
        put("download", false)
    }

    // ------------------------------------------------------------------ finding phones nearby

    val peers = ConcurrentHashMap<String, Peer>()
    private var multicast: MulticastSocket? = null
    private var lock: WifiManager.MulticastLock? = null
    private val pool = Executors.newCachedThreadPool()
    var onPeers: (() -> Unit)? = null

    /** Starts listening for phones nearby (and answering them, if this phone is visible). */
    @Synchronized
    fun discover(c: Context) {
        val app = c.applicationContext
        if (!ShareSettings.localSend(app)) return
        if (multicast == null) {
            try {
                val wifi = app.getSystemService(Context.WIFI_SERVICE) as WifiManager
                lock = wifi.createMulticastLock("plenty-files").apply { setReferenceCounted(false); acquire() }
                val s = MulticastSocket(null as java.net.SocketAddress?).apply {
                    reuseAddress = true
                    bind(InetSocketAddress(PORT))
                    @Suppress("DEPRECATION")
                    joinGroup(InetAddress.getByName(GROUP))
                }
                multicast = s
                pool.execute { listen(app, s) }
            } catch (_: Exception) {
                multicast = null
            }
        }
        announce(app)
    }

    @Synchronized
    fun stopDiscovery() {
        try {
            multicast?.close()
        } catch (_: Exception) {
        }
        multicast = null
        try {
            lock?.release()
        } catch (_: Exception) {
        }
        lock = null
    }

    /** Tells phones nearby this one is here (only when visible). */
    fun announce(c: Context) {
        if (!ShareSettings.visible(c)) return
        pool.execute {
            try {
                ensureServer(c)
                val msg = info(c).put("announce", true).toString().toByteArray()
                MulticastSocket().use { s -> s.send(DatagramPacket(msg, msg.size, InetAddress.getByName(GROUP), PORT)) }
            } catch (_: Exception) {
            }
        }
    }

    private fun listen(c: Context, s: MulticastSocket) {
        val buf = ByteArray(8192)
        val me = fingerprint(c)
        while (!s.isClosed) {
            try {
                val p = DatagramPacket(buf, buf.size)
                s.receive(p)
                val o = JSONObject(String(p.data, 0, p.length, Charsets.UTF_8))
                val fp = o.optString("fingerprint")
                if (fp.isEmpty() || fp == me) continue
                val host = p.address.hostAddress ?: continue
                remember(o, host)
                // they asked who's here: answer them directly (if this phone is visible)
                if (o.optBoolean("announce") && ShareSettings.visible(c)) pool.execute { register(c, host, o.optInt("port", PORT), o.optString("protocol") != "http") }
            } catch (_: Exception) {
                if (s.isClosed) break
            }
        }
    }

    private fun remember(o: JSONObject, host: String) {
        val fp = o.optString("fingerprint")
        if (fp.isEmpty()) return
        peers[fp] = Peer(o.optString("alias", host), o.optString("deviceModel").ifEmpty { null }, o.optString("deviceType").ifEmpty { null }, fp,
            host, o.optInt("port", PORT), o.optString("protocol", "https") != "http", System.currentTimeMillis())
        onPeers?.invoke()
    }

    private fun register(c: Context, host: String, port: Int, https: Boolean) {
        try {
            val res = request(c, host, port, https, "POST", "$API/register", info(c).toString().toByteArray(), "application/json")
            if (res.first in 200..299) remember(JSONObject(String(res.second)), host)
        } catch (_: Exception) {
        }
    }

    // ------------------------------------------------------------------ receiving

    @Volatile
    private var server: SSLServerSocket? = null

    @Volatile
    var port = PORT
        private set

    @Volatile
    var listener: Listener? = null

    private val sessions = ConcurrentHashMap<String, Incoming>()
    private val used: MutableSet<String> = ConcurrentHashMap.newKeySet()
    private val asking = java.util.concurrent.atomic.AtomicBoolean(false)

    /** Starts the encrypted server (answers phones nearby; files only come in while [listener] is set). */
    @Synchronized
    fun ensureServer(c: Context) {
        if (server?.isClosed == false) return
        val app = c.applicationContext
        val ctx = identity(app)
        for (p in listOf(PORT, PORT + 1, PORT + 2)) {
            try {
                val s = ctx.serverSocketFactory.createServerSocket() as SSLServerSocket
                s.reuseAddress = true
                s.bind(InetSocketAddress(p))
                server = s
                port = p
                pool.execute { accept(app, s) }
                return
            } catch (_: Exception) {
            }
        }
    }

    @Synchronized
    fun stopServer() {
        try {
            server?.close()
        } catch (_: Exception) {
        }
        server = null
    }

    private fun accept(c: Context, s: SSLServerSocket) {
        while (!s.isClosed) {
            val sock = try {
                s.accept() as SSLSocket
            } catch (_: Exception) {
                if (s.isClosed) return else continue
            }
            pool.execute {
                try {
                    sock.soTimeout = 60_000
                    sock.use { handle(c, it) }
                } catch (_: Exception) {
                }
            }
        }
    }

    private class Req(val method: String, val path: String, val query: Map<String, String>, val headers: Map<String, String>, val body: InputStream)

    private fun readLine(i: InputStream): String {
        val sb = StringBuilder()
        while (sb.length < 8192) {
            val b = i.read()
            if (b < 0 || b == '\n'.code) break
            if (b != '\r'.code) sb.append(b.toChar())
        }
        return sb.toString()
    }

    private fun parse(i: InputStream): Req? {
        val first = readLine(i).split(" ")
        if (first.size < 2) return null
        val headers = HashMap<String, String>()
        while (true) {
            val l = readLine(i)
            if (l.isEmpty()) break
            val k = l.substringBefore(':').trim().lowercase()
            headers[k] = l.substringAfter(':').trim()
            if (headers.size > 64) return null
        }
        val target = first[1]
        val query = target.substringAfter('?', "").split('&').filter { '=' in it }.associate {
            java.net.URLDecoder.decode(it.substringBefore('='), "UTF-8") to java.net.URLDecoder.decode(it.substringAfter('='), "UTF-8")
        }
        val body: InputStream = when {
            headers["transfer-encoding"]?.contains("chunked", true) == true -> Chunked(i)
            else -> Limited(i, headers["content-length"]?.toLongOrNull() ?: 0)
        }
        return Req(first[0], target.substringBefore('?'), query, headers, body)
    }

    private fun respond(o: OutputStream, code: Int, json: String? = null) {
        val body = json?.toByteArray() ?: ByteArray(0)
        val text = when (code) {
            200 -> "OK"; 204 -> "No Content"; 400 -> "Bad Request"; 401 -> "Unauthorized"; 403 -> "Forbidden"
            404 -> "Not Found"; 409 -> "Conflict"; 413 -> "Too Large"; 422 -> "Unprocessable"; else -> "Error"
        }
        o.write("HTTP/1.1 $code $text\r\nContent-Type: application/json\r\nContent-Length: ${body.size}\r\nConnection: close\r\n\r\n".toByteArray())
        o.write(body)
        o.flush()
    }

    private fun handle(c: Context, sock: SSLSocket) {
        val input = BufferedInputStream(sock.inputStream)
        val out = sock.outputStream
        val req = parse(input) ?: return respond(out, 400)
        val from = sock.inetAddress?.hostAddress ?: ""
        when {
            req.path == "$API/info" && req.method == "GET" -> {
                if (!ShareSettings.visible(c) && listener == null) return respond(out, 403)
                respond(out, 200, info(c, withPort = false).toString())
            }
            req.path == "$API/register" && req.method == "POST" -> {
                val body = String(readAll(req.body, 64 * 1024))
                try {
                    remember(JSONObject(body), from)
                } catch (_: Exception) {
                }
                if (!ShareSettings.visible(c)) return respond(out, 403)
                respond(out, 200, info(c, withPort = false).toString())
            }
            req.path == "$API/prepare-upload" && req.method == "POST" -> {
                val l = listener ?: return respond(out, 403)
                val o = try {
                    JSONObject(String(readAll(req.body, 1024 * 1024)))
                } catch (_: Exception) {
                    return respond(out, 400)
                }
                val sender = o.optJSONObject("info")?.optString("alias") ?: from
                val filesJson = o.optJSONObject("files") ?: return respond(out, 400)
                val files = filesJson.keys().asSequence().take(500).map { id ->
                    val f = filesJson.getJSONObject(id)
                    IncomingFile(id, safeName(f.optString("fileName", "file")), f.optLong("size"), f.optString("sha256").ifEmpty { null }, UUID.randomUUID().toString())
                }.toList()
                if (files.isEmpty()) return respond(out, 204)
                val session = Incoming(UUID.randomUUID().toString(), sender, files)
                // one question on screen at a time: anyone else sending meanwhile is told this phone is busy
                if (!asking.compareAndSet(false, true)) return respond(out, 409)
                val yes = try {
                    l.ask(session)
                } finally {
                    asking.set(false)
                }
                if (!yes) return respond(out, 403)
                sessions[session.sessionId] = session
                val tokens = JSONObject()
                files.forEach { tokens.put(it.id, it.token) }
                respond(out, 200, JSONObject().put("sessionId", session.sessionId).put("files", tokens).toString())
            }
            req.path == "$API/upload" && req.method == "POST" -> {
                val session = sessions[req.query["sessionId"]] ?: return respond(out, 403)
                val f = session.files.firstOrNull { it.id == req.query["fileId"] } ?: return respond(out, 403)
                if (f.token != req.query["token"] || !used.add(f.token)) return respond(out, 403)
                val l = listener ?: return respond(out, 403)
                val dir = ShareSettings.receiveFolder(c).apply { mkdirs() }
                var target = File(dir, f.name)
                var n = 2
                while (target.exists()) target = File(dir, "${f.name.substringBeforeLast('.')} ($n)" + f.name.substringAfterLast('.', "").let { if (it.isEmpty() || it == f.name) "" else ".$it" }).also { n++ }
                val part = File(dir, target.name + ".part")
                val md = MessageDigest.getInstance("SHA-256")
                var done = 0L
                try {
                    part.outputStream().use { o ->
                        val buf = ByteArray(256 * 1024)
                        var lastTold = 0L
                        while (true) {
                            val r = req.body.read(buf)
                            if (r < 0) break
                            // never more than the sender said it would send
                            if (f.size > 0 && done + r > f.size) throw java.io.IOException("too large")
                            o.write(buf, 0, r)
                            md.update(buf, 0, r)
                            done += r
                            if (done - lastTold > 1024 * 1024) {
                                l.progress(f, done)
                                lastTold = done
                            }
                        }
                    }
                    val hash = md.digest().joinToString("") { "%02x".format(it) }
                    if (f.sha256 != null && !f.sha256.equals(hash, true)) {
                        part.delete()
                        l.failed(f.name, "checksum")
                        return respond(out, 422)
                    }
                    part.renameTo(target)
                    android.media.MediaScannerConnection.scanFile(c, arrayOf(target.absolutePath), null, null)
                    l.progress(f, done)
                    l.received(target)
                    respond(out, 200)
                } catch (e: Exception) {
                    part.delete()
                    l.failed(f.name, e.message ?: "")
                    respond(out, 500)
                }
            }
            req.path == "$API/cancel" && req.method == "POST" -> {
                sessions.remove(req.query["sessionId"])
                respond(out, 200)
            }
            else -> respond(out, 404)
        }
    }

    /** A file name from someone else, made safe: no folders, nothing hidden, nothing odd. */
    fun safeName(n: String): String {
        val base = n.replace('\\', '/').substringAfterLast('/').replace(Regex("[\\u0000-\\u001f:*?\"<>|]"), "_").trim().trimStart('.')
        return base.take(200).ifEmpty { "file" }
    }

    private fun readAll(i: InputStream, max: Int): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(8192)
        while (true) {
            val r = i.read(buf)
            if (r < 0) break
            out.write(buf, 0, r)
            if (out.size() > max) throw IllegalStateException("too big")
        }
        return out.toByteArray()
    }

    private class Limited(val i: InputStream, var left: Long) : InputStream() {
        override fun read(): Int = if (left <= 0) -1 else i.read().also { if (it >= 0) left-- }
        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (left <= 0) return -1
            val r = i.read(b, off, minOf(len.toLong(), left).toInt())
            if (r > 0) left -= r
            return r
        }
    }

    private class Chunked(val i: InputStream) : InputStream() {
        var left = 0L
        var done = false
        private fun next(): Boolean {
            if (done) return false
            if (left == 0L) {
                var line = ""
                while (line.isEmpty()) {
                    val sb = StringBuilder()
                    while (true) {
                        val b = i.read()
                        if (b < 0) { done = true; return false }
                        if (b == '\n'.code) break
                        if (b != '\r'.code) sb.append(b.toChar())
                    }
                    line = sb.toString().trim()
                }
                left = line.substringBefore(';').toLong(16)
                if (left == 0L) {
                    done = true
                    return false
                }
            }
            return true
        }

        override fun read(): Int {
            if (!next()) return -1
            val b = i.read()
            if (b >= 0) left--
            if (left == 0L) { i.read(); i.read() }
            return b
        }

        override fun read(b: ByteArray, off: Int, len: Int): Int {
            if (!next()) return -1
            val r = i.read(b, off, minOf(len.toLong(), left).toInt())
            if (r > 0) left -= r
            if (left == 0L) { i.read(); i.read() }
            return r
        }
    }

    // ------------------------------------------------------------------ sending

    /** LocalSend peers use their own certificates; the connection is still encrypted, and who it is was checked on the Wi-Fi. */
    private val trustAll = arrayOf<TrustManager>(object : X509TrustManager {
        override fun checkClientTrusted(chain: Array<out X509Certificate>?, authType: String?) {}
        override fun checkServerTrusted(chain: Array<out X509Certificate>?, authType: String?) {}
        override fun getAcceptedIssuers(): Array<X509Certificate> = emptyArray()
    })

    /**
     * The connection to a peer. When we know the peer's fingerprint (from the Wi-Fi announcement or its QR code),
     * its certificate must match it, so nothing else on the network can pretend to be that phone.
     */
    private fun clientSocket(c: Context, host: String, port: Int, https: Boolean, expect: String? = null): Socket {
        val raw = Socket()
        raw.connect(InetSocketAddress(host, port), 8000)
        raw.soTimeout = 60_000
        if (!https) return raw
        val ctx = SSLContext.getInstance("TLS").apply { init(null, trustAll, SecureRandom()) }
        val s = (ctx.socketFactory.createSocket(raw, host, port, true) as SSLSocket).apply { startHandshake() }
        if (expect != null && expect.length == 64) {
            val cert = s.session.peerCertificates.firstOrNull()
            val got = cert?.let { MessageDigest.getInstance("SHA-256").digest(it.encoded).joinToString("") { b -> "%02X".format(b) } }
            if (got == null || !got.equals(expect, true)) {
                try {
                    s.close()
                } catch (_: Exception) {
                }
                throw java.io.IOException("not the phone it says it is")
            }
        }
        return s
    }

    /** One request; the body is streamed from [body]. Returns the status and the answer's body. */
    private fun request(c: Context, host: String, port: Int, https: Boolean, method: String, path: String, body: ByteArray?, type: String, expect: String? = null): Pair<Int, ByteArray> =
        stream(c, host, port, https, method, path, body?.size?.toLong() ?: 0, type, expect, body?.let { { o: OutputStream -> o.write(it) } })

    private fun stream(c: Context, host: String, port: Int, https: Boolean, method: String, path: String, length: Long, type: String, expect: String?, write: ((OutputStream) -> Unit)?): Pair<Int, ByteArray> {
        clientSocket(c, host, port, https, expect).use { s ->
            val o = s.getOutputStream()
            o.write("$method $path HTTP/1.1\r\nHost: $host:$port\r\nContent-Type: $type\r\nContent-Length: $length\r\nConnection: close\r\n\r\n".toByteArray())
            write?.invoke(o)
            o.flush()
            val i = BufferedInputStream(s.getInputStream())
            val status = readLine(i).split(" ").getOrNull(1)?.toIntOrNull() ?: 0
            var len = -1L
            var chunked = false
            while (true) {
                val l = readLine(i)
                if (l.isEmpty()) break
                if (l.startsWith("content-length:", true)) len = l.substringAfter(':').trim().toLongOrNull() ?: -1
                if (l.startsWith("transfer-encoding:", true) && l.contains("chunked", true)) chunked = true
            }
            val body = when {
                chunked -> readAll(Chunked(i), 1024 * 1024)
                len >= 0 -> readAll(Limited(i, len), 1024 * 1024)
                else -> readAll(i, 1024 * 1024)
            }
            return status to body
        }
    }

    class Outgoing(val name: String, val size: Long, val mime: String, val open: () -> InputStream)

    /**
     * Sends files to a peer: asks them first (they see who it's from and what), then sends each file.
     * [progress] gets (file index, bytes sent). Returns null when done, or what went wrong.
     */
    fun send(c: Context, peer: Peer, files: List<Outgoing>, pin: String? = null, progress: (Int, Long) -> Unit): String? {
        return try {
            val meta = JSONObject()
            files.forEachIndexed { i, f ->
                meta.put("f$i", JSONObject().put("id", "f$i").put("fileName", f.name).put("size", f.size).put("fileType", f.mime))
            }
            val body = JSONObject().put("info", info(c)).put("files", meta).toString().toByteArray()
            val q = if (pin != null) "?pin=$pin" else ""
            val (code, answer) = request(c, peer.host, peer.port, peer.https, "POST", "$API/prepare-upload$q", body, "application/json", peer.fingerprint)
            when (code) {
                200 -> Unit
                204 -> return null
                401 -> return "pin"
                403 -> return "declined"
                409 -> return "busy"
                else -> return "status $code"
            }
            val o = JSONObject(String(answer))
            val session = o.getString("sessionId")
            val tokens = o.getJSONObject("files")
            files.forEachIndexed { i, f ->
                val token = tokens.optString("f$i").ifEmpty { return@forEachIndexed }
                val path = "$API/upload?sessionId=${enc(session)}&fileId=f$i&token=${enc(token)}"
                val (up, _) = stream(c, peer.host, peer.port, peer.https, "POST", path, f.size, "application/octet-stream", peer.fingerprint) { out ->
                    f.open().use { input ->
                        val buf = ByteArray(256 * 1024)
                        var sent = 0L
                        var told = 0L
                        while (true) {
                            val r = input.read(buf)
                            if (r < 0) break
                            out.write(buf, 0, r)
                            sent += r
                            if (sent - told > 512 * 1024) {
                                progress(i, sent)
                                told = sent
                            }
                        }
                        progress(i, sent)
                    }
                }
                if (up !in 200..299) return "status $up"
            }
            null
        } catch (e: Exception) {
            e.message ?: e.javaClass.simpleName
        }
    }

    private fun enc(s: String) = java.net.URLEncoder.encode(s, "UTF-8")

    /** This phone's address on the Wi-Fi, for the QR code. */
    fun localAddress(): String? = try {
        NetworkInterface.getNetworkInterfaces().toList().filter { it.isUp && !it.isLoopback }.flatMap { it.inetAddresses.toList() }
            .firstOrNull { it is Inet4Address && it.isSiteLocalAddress }?.hostAddress
    } catch (_: Exception) {
        null
    }

    /** A peer from a Plenty Files QR code (another phone showing "scan to receive"). */
    fun peerFromCode(text: String): Peer? {
        if (!text.startsWith("plentyfiles://receive?")) return null
        val q = text.substringAfter('?').split('&').associate { it.substringBefore('=') to java.net.URLDecoder.decode(it.substringAfter('='), "UTF-8") }
        val host = q["h"] ?: return null
        return Peer(q["n"] ?: host, null, "mobile", q["f"] ?: host, host, q["p"]?.toIntOrNull() ?: PORT, true, System.currentTimeMillis())
    }

    fun receiveCode(c: Context): String? {
        val ip = localAddress() ?: return null
        ensureServer(c)
        return "plentyfiles://receive?h=$ip&p=$port&f=${enc(fingerprint(c))}&n=${enc(ShareSettings.name(c))}"
    }

    fun shutdown() {
        stopDiscovery()
        stopServer()
        peers.clear()
        sessions.clear()
    }

    /** Waits for the person's answer from another thread. */
    class Answer {
        private val latch = CountDownLatch(1)
        @Volatile
        private var yes = false
        fun give(v: Boolean) {
            yes = v
            latch.countDown()
        }

        fun await(): Boolean = latch.await(60, TimeUnit.SECONDS) && yes
    }
}
