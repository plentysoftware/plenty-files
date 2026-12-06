package org.plentysoftware.files.clouds

import android.util.Xml
import org.plentysoftware.PlentyNet
import okhttp3.Credentials
import okhttp3.MediaType.Companion.toMediaTypeOrNull
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody
import okhttp3.RequestBody.Companion.toRequestBody
import okio.BufferedSink
import okio.source
import org.xmlpull.v1.XmlPullParser
import java.io.InputStream
import java.io.OutputStream
import java.net.URLDecoder
import java.net.URLEncoder
import java.text.SimpleDateFormat
import java.util.Locale
import java.util.concurrent.TimeUnit

/**
 * WebDAV: Nextcloud, OpenCloud, ownCloud, Seafile (SeafDAV) and any other WebDAV server. Paths are kept as
 * plain, unencoded paths under [base] ("/Photos/2026"); they're encoded only when a request is made.
 */
class WebDavSource(baseUrl: String, private val user: String, password: String?) : Source {
    private val base = baseUrl.trimEnd('/')
    private val auth = if (user.isNotEmpty()) Credentials.basic(user, password ?: "", Charsets.UTF_8) else null
    private val client = OkHttpClient.Builder()
        .dns(NetGuard.dnsFor(base))
        .connectTimeout(20, TimeUnit.SECONDS)
        .readTimeout(60, TimeUnit.SECONDS)
        .writeTimeout(60, TimeUnit.SECONDS)
        .followRedirects(false)
        .build()

    init {
        // http only to a server on your own network: the name is looked up, and every address must be at home
        NetGuard.checkUrl(base)
    }

    override val root = "/"

    private fun url(path: String): String {
        val parts = path.split('/').filter { it.isNotEmpty() }.joinToString("/") { URLEncoder.encode(it, "UTF-8").replace("+", "%20") }
        return "$base/$parts"
    }

    private fun request(path: String) = Request.Builder().url(url(path)).apply { auth?.let { header("Authorization", it) } }

    private fun check(code: Int, what: String) {
        when {
            code in 200..299 -> return
            code == 401 -> throw SourceProblem("The username or password wasn't accepted.")
            code == 403 -> throw SourceProblem("The server won't let this account do that.")
            code == 404 -> throw SourceProblem("$what isn't there any more.")
            code == 507 -> throw SourceProblem("The server is out of space.")
            code in 300..399 -> throw SourceProblem("The server sent Plenty Files somewhere else ($code). Check the address.")
            else -> throw SourceProblem("The server answered $code.")
        }
    }

    override fun list(folder: String): List<RemoteItem> {
        val body = """<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:displayname/><d:getcontentlength/><d:getlastmodified/><d:resourcetype/><d:getcontenttype/></d:prop></d:propfind>"""
        val req = request(folder.trimEnd('/') + "/").method("PROPFIND", body.toRequestBody("application/xml; charset=utf-8".toMediaTypeOrNull()))
            .header("Depth", "1").build()
        client.newCall(req).execute().use { res ->
            check(res.code, folderName(folder))
            val text = res.body?.string() ?: return emptyList()
            return parse(text, folder)
        }
    }

    private val dateFormat get() = SimpleDateFormat("EEE, dd MMM yyyy HH:mm:ss zzz", Locale.US)

    private fun parse(xml: String, folder: String): List<RemoteItem> {
        val out = ArrayList<RemoteItem>()
        val p = Xml.newPullParser()
        p.setFeature(XmlPullParser.FEATURE_PROCESS_NAMESPACES, true)
        p.setInput(xml.reader())
        var href = ""
        var size = 0L
        var modified = 0L
        var mime: String? = null
        var isCollection = false
        var text = StringBuilder()
        while (true) {
            when (p.next()) {
                XmlPullParser.END_DOCUMENT -> break
                XmlPullParser.START_TAG -> {
                    text = StringBuilder()
                    when (p.name) {
                        "response" -> { href = ""; size = 0; modified = 0; mime = null; isCollection = false }
                        "collection" -> isCollection = true
                    }
                }
                XmlPullParser.TEXT -> text.append(p.text)
                XmlPullParser.END_TAG -> when (p.name) {
                    "href" -> href = text.toString().trim()
                    "getcontentlength" -> size = text.toString().trim().toLongOrNull() ?: 0
                    "getlastmodified" -> modified = try {
                        dateFormat.parse(text.toString().trim())?.time ?: 0
                    } catch (_: Exception) {
                        0
                    }
                    "getcontenttype" -> mime = text.toString().trim().ifEmpty { null }
                    "response" -> {
                        val path = pathFromHref(href)
                        if (path.trimEnd('/') != folder.trimEnd('/') && path.isNotEmpty()) {
                            val name = path.trimEnd('/').substringAfterLast('/')
                            if (name.isNotEmpty()) out.add(RemoteItem(path.trimEnd('/'), name, isCollection, size, modified, mime))
                        }
                    }
                }
            }
        }
        return out
    }

    /** The server's href, as a path under [base]. */
    private fun pathFromHref(href: String): String {
        val decoded = try {
            URLDecoder.decode(href.replace("+", "%2B"), "UTF-8")
        } catch (_: Exception) {
            href
        }
        val basePath = try {
            URLDecoder.decode(java.net.URI(base).rawPath ?: "", "UTF-8").trimEnd('/')
        } catch (_: Exception) {
            ""
        }
        val path = if (decoded.startsWith("http")) java.net.URI(href).path ?: decoded else decoded
        val rel = if (basePath.isNotEmpty() && path.startsWith(basePath)) path.removePrefix(basePath) else path
        return if (rel.startsWith("/")) rel else "/$rel"
    }

    override fun read(item: RemoteItem, out: OutputStream) {
        client.newCall(request(item.id).get().build()).execute().use { res ->
            check(res.code, item.name)
            res.body?.byteStream()?.use { it.copyTo(out) }
        }
    }

    override fun write(folder: String, name: String, size: Long, input: InputStream): RemoteItem? {
        val path = folder.trimEnd('/') + "/" + name
        val body = object : RequestBody() {
            override fun contentType() = "application/octet-stream".toMediaTypeOrNull()
            override fun contentLength() = if (size > 0) size else -1
            override fun writeTo(sink: BufferedSink) {
                input.source().use { sink.writeAll(it) }
            }
        }
        client.newCall(request(path).put(body).build()).execute().use { res -> check(res.code, name) }
        return RemoteItem(path, name, false, size, System.currentTimeMillis())
    }

    override fun makeFolder(parent: String, name: String): RemoteItem? {
        val path = parent.trimEnd('/') + "/" + name
        client.newCall(request("$path/").method("MKCOL", null).build()).execute().use { res -> check(res.code, name) }
        return RemoteItem(path, name, true, 0, System.currentTimeMillis())
    }

    override fun delete(item: RemoteItem) {
        client.newCall(request(item.id + if (item.isFolder) "/" else "").delete().build()).execute().use { res -> check(res.code, item.name) }
    }

    override fun rename(item: RemoteItem, newName: String): RemoteItem? {
        val parent = item.id.substringBeforeLast('/', "")
        val to = "$parent/$newName"
        client.newCall(request(item.id).method("MOVE", null).header("Destination", url(to)).header("Overwrite", "F").build()).execute().use { res ->
            check(res.code, item.name)
        }
        return item.copy(id = to, name = newName)
    }

    override fun parent(folder: String): String? {
        val f = folder.trimEnd('/')
        if (f.isEmpty() || f == "/") return null
        return f.substringBeforeLast('/', "").ifEmpty { "/" }
    }

    override fun folderName(folder: String) = folder.trimEnd('/').substringAfterLast('/').ifEmpty { "/" }

    override fun close() {
        client.connectionPool.evictAll()
    }

    companion object {
        /** Where each self-hosted cloud keeps its WebDAV, under the address you type. */
        fun baseFor(type: CloudType, address: String, user: String): String {
            val a = address.trim().trimEnd('/').let { if (it.startsWith("http://") || it.startsWith("https://")) it else "https://$it" }
            val u = URLEncoder.encode(user, "UTF-8").replace("+", "%20")
            return when (type) {
                CloudType.NEXTCLOUD -> if (a.contains("/remote.php/")) a else "$a/remote.php/dav/files/$u"
                CloudType.OWNCLOUD, CloudType.OPENCLOUD -> if (a.contains("/remote.php/") || a.contains("/dav/")) a else "$a/remote.php/webdav"
                CloudType.SEAFILE -> if (a.endsWith("/seafdav")) a else "$a/seafdav"
                else -> a
            }
        }
    }
}
