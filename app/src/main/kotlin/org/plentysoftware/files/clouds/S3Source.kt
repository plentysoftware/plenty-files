package org.plentysoftware.files.clouds

import android.util.Xml
import org.plentysoftware.PlentyNet
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okio.BufferedSink
import okio.source
import org.xmlpull.v1.XmlPullParser
import java.io.InputStream
import java.io.OutputStream
import java.security.MessageDigest
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.TimeZone
import java.util.concurrent.TimeUnit
import javax.crypto.Mac
import javax.crypto.spec.SecretKeySpec

/**
 * S3-compatible storage: MinIO, Garage, Backblaze B2, Wasabi, Cloudflare R2, AWS. Uses path-style addresses
 * (endpoint/bucket/key), which every S3-compatible server understands, and signs each request (Signature V4)
 * with your access key. Folders are just name prefixes ending in "/".
 */
class S3Source(endpoint: String, private val bucket: String, private val accessKey: String, private val secretKey: String, region: String) : Source {
    private val endpoint = endpoint.trim().trimEnd('/').let { if (it.startsWith("http")) it else "https://$it" }
    private val region = region.trim().ifEmpty { "us-east-1" }
    private val host = java.net.URI(this.endpoint).let { u -> u.host + if (u.port > 0) ":${u.port}" else "" }
    // no redirects: a signed request is never sent on somewhere else (and never from https down to http)
    private val client = OkHttpClient.Builder().dns(NetGuard.dnsFor(this.endpoint)).followRedirects(false).followSslRedirects(false)
        .connectTimeout(20, TimeUnit.SECONDS).readTimeout(60, TimeUnit.SECONDS).writeTimeout(60, TimeUnit.SECONDS).build()

    init {
        if (bucket.isBlank()) throw SourceProblem("Type the bucket's name.")
        NetGuard.checkUrl(this.endpoint)
    }

    override val root = ""

    private fun enc(s: String, slash: Boolean = false): String {
        val sb = StringBuilder()
        for (b in s.toByteArray(Charsets.UTF_8)) {
            val c = b.toInt() and 0xFF
            val ch = c.toChar()
            if (ch in 'A'..'Z' || ch in 'a'..'z' || ch in '0'..'9' || ch == '-' || ch == '_' || ch == '.' || ch == '~' || (slash && ch == '/')) sb.append(ch)
            else sb.append('%').append(String.format("%02X", c))
        }
        return sb.toString()
    }

    private fun hex(b: ByteArray) = b.joinToString("") { String.format("%02x", it) }
    private fun sha256(b: ByteArray) = MessageDigest.getInstance("SHA-256").digest(b)
    private fun hmac(key: ByteArray, data: String): ByteArray = Mac.getInstance("HmacSHA256").run {
        init(SecretKeySpec(key, "HmacSHA256"))
        doFinal(data.toByteArray(Charsets.UTF_8))
    }

    /** A signed request for [key] in the bucket, with [query] parameters and any extra headers. */
    private fun signed(method: String, key: String, query: Map<String, String> = emptyMap(), extra: Map<String, String> = emptyMap(), body: RequestBody? = null, unsigned: Boolean = false): Request {
        val now = Date()
        val amzDate = SimpleDateFormat("yyyyMMdd'T'HHmmss'Z'", Locale.US).apply { timeZone = TimeZone.getTimeZone("UTC") }.format(now)
        val day = amzDate.substring(0, 8)
        val path = "/" + enc(bucket) + if (key.isEmpty()) "" else "/" + enc(key, slash = true)
        val canonicalQuery = query.toSortedMap().entries.joinToString("&") { enc(it.key) + "=" + enc(it.value) }
        val payload = if (unsigned) "UNSIGNED-PAYLOAD" else hex(sha256(ByteArray(0)))
        val headers = (mapOf("host" to host, "x-amz-content-sha256" to payload, "x-amz-date" to amzDate) + extra.mapKeys { it.key.lowercase() }).toSortedMap()
        val signedHeaders = headers.keys.joinToString(";")
        val canonical = listOf(method, path, canonicalQuery, headers.entries.joinToString("") { "${it.key}:${it.value.trim()}\n" }, signedHeaders, payload).joinToString("\n")
        val scope = "$day/$region/s3/aws4_request"
        val toSign = "AWS4-HMAC-SHA256\n$amzDate\n$scope\n" + hex(sha256(canonical.toByteArray(Charsets.UTF_8)))
        var k = hmac(("AWS4$secretKey").toByteArray(Charsets.UTF_8), day)
        k = hmac(k, region)
        k = hmac(k, "s3")
        k = hmac(k, "aws4_request")
        val signature = hex(hmac(k, toSign))
        val url = endpoint + path + if (canonicalQuery.isEmpty()) "" else "?$canonicalQuery"
        return Request.Builder().url(url).method(method, body).apply {
            headers.forEach { (h, v) -> if (h != "host") header(h, v) }
            header("Authorization", "AWS4-HMAC-SHA256 Credential=$accessKey/$scope, SignedHeaders=$signedHeaders, Signature=$signature")
        }.build()
    }

    private fun run(req: Request, what: String): okhttp3.Response {
        val res = client.newCall(req).execute()
        if (res.code !in 200..299) {
            val body = res.body?.string().orEmpty()
            res.close()
            val code = Regex("<Code>([^<]+)</Code>").find(body)?.groupValues?.get(1)
            throw SourceProblem(
                when (code) {
                    "InvalidAccessKeyId", "SignatureDoesNotMatch" -> "The access key or secret key wasn't accepted."
                    "NoSuchBucket" -> "There's no bucket called \"$bucket\"."
                    "AccessDenied" -> "This key isn't allowed to do that."
                    "NoSuchKey" -> "$what isn't there any more."
                    else -> "The server answered ${res.code}${code?.let { " ($it)" } ?: ""}."
                }
            )
        }
        return res
    }

    override fun list(folder: String): List<RemoteItem> {
        val prefix = folder.trim('/').let { if (it.isEmpty()) "" else "$it/" }
        val out = ArrayList<RemoteItem>()
        var token: String? = null
        do {
            val q = mutableMapOf("list-type" to "2", "delimiter" to "/", "prefix" to prefix)
            token?.let { q["continuation-token"] = it }
            val xml = run(signed("GET", "", q), folderName(folder)).use { it.body?.string().orEmpty() }
            token = parse(xml, prefix, out)
        } while (token != null)
        return out
    }

    private val iso get() = SimpleDateFormat("yyyy-MM-dd'T'HH:mm:ss", Locale.US).apply { timeZone = TimeZone.getTimeZone("UTC") }

    /** Adds the folders and files in one page of a listing; returns the next page's token. */
    private fun parse(xml: String, prefix: String, out: MutableList<RemoteItem>): String? {
        val p = Xml.newPullParser()
        p.setInput(xml.reader())
        var next: String? = null
        var truncated = false
        var key = ""
        var size = 0L
        var modified = 0L
        var inContents = false
        var inPrefix = false
        val text = StringBuilder()
        while (true) {
            when (p.next()) {
                XmlPullParser.END_DOCUMENT -> break
                XmlPullParser.START_TAG -> {
                    text.setLength(0)
                    when (p.name) {
                        "Contents" -> { inContents = true; key = ""; size = 0; modified = 0 }
                        "CommonPrefixes" -> inPrefix = true
                    }
                }
                XmlPullParser.TEXT -> text.append(p.text)
                XmlPullParser.END_TAG -> when (p.name) {
                    "Key" -> key = text.toString()
                    "Size" -> size = text.toString().trim().toLongOrNull() ?: 0
                    "LastModified" -> modified = try {
                        iso.parse(text.toString().trim().take(19))?.time ?: 0
                    } catch (_: Exception) {
                        0
                    }
                    "Prefix" -> if (inPrefix) {
                        val pf = text.toString().trimEnd('/')
                        if (pf.isNotEmpty() && pf + "/" != prefix) out.add(RemoteItem(pf, pf.substringAfterLast('/'), true, 0, 0))
                    }
                    "CommonPrefixes" -> inPrefix = false
                    "Contents" -> {
                        inContents = false
                        if (key != prefix && !key.endsWith("/")) out.add(RemoteItem(key, key.substringAfterLast('/'), false, size, modified))
                    }
                    "IsTruncated" -> truncated = text.toString().trim() == "true"
                    "NextContinuationToken" -> next = text.toString().trim()
                }
            }
        }
        return if (truncated) next else null
    }

    override fun read(item: RemoteItem, out: OutputStream) {
        run(signed("GET", item.id), item.name).use { res -> res.body?.byteStream()?.use { it.copyTo(out) } }
    }

    override fun write(folder: String, name: String, size: Long, input: InputStream): RemoteItem? {
        val key = folder.trim('/').let { if (it.isEmpty()) name else "$it/$name" }
        val body = object : RequestBody() {
            override fun contentType() = "application/octet-stream".toMediaTypeOrNull()
            override fun contentLength() = size
            override fun writeTo(sink: BufferedSink) {
                input.source().use { sink.writeAll(it) }
            }
        }
        if (size < 0) throw SourceProblem("The file's size isn't known.")
        run(signed("PUT", key, body = body, unsigned = true, extra = mapOf("content-length" to size.toString())), name).close()
        return RemoteItem(key, name, false, size, System.currentTimeMillis())
    }

    override fun makeFolder(parent: String, name: String): RemoteItem? {
        val key = parent.trim('/').let { if (it.isEmpty()) "$name/" else "$it/$name/" }
        val empty = object : RequestBody() {
            override fun contentType() = "application/x-directory".toMediaTypeOrNull()
            override fun contentLength() = 0L
            override fun writeTo(sink: BufferedSink) {}
        }
        run(signed("PUT", key, body = empty, unsigned = true, extra = mapOf("content-length" to "0")), name).close()
        return RemoteItem(key.trimEnd('/'), name, true, 0, System.currentTimeMillis())
    }

    override fun delete(item: RemoteItem) {
        if (item.isFolder) {
            list(item.id).forEach { delete(it) }
            try {
                run(signed("DELETE", item.id.trimEnd('/') + "/"), item.name).close()
            } catch (_: SourceProblem) {
            }
        } else run(signed("DELETE", item.id), item.name).close()
    }

    override fun rename(item: RemoteItem, newName: String): RemoteItem? {
        if (item.isFolder) throw SourceProblem("S3 can't rename folders. Make a new one and move things into it.")
        val to = item.id.substringBeforeLast('/', "").let { if (it.isEmpty()) newName else "$it/$newName" }
        val empty = object : RequestBody() {
            override fun contentType() = null
            override fun contentLength() = 0L
            override fun writeTo(sink: BufferedSink) {}
        }
        run(signed("PUT", to, body = empty, unsigned = true, extra = mapOf("x-amz-copy-source" to "/" + enc(bucket) + "/" + enc(item.id, slash = true), "content-length" to "0")), item.name).close()
        run(signed("DELETE", item.id), item.name).close()
        return item.copy(id = to, name = newName)
    }

    override fun parent(folder: String): String? {
        val f = folder.trim('/')
        if (f.isEmpty()) return null
        return f.substringBeforeLast('/', "")
    }

    override fun folderName(folder: String) = folder.trim('/').substringAfterLast('/').ifEmpty { bucket }
}
