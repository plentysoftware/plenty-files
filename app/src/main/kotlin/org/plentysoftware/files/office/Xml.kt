package org.plentysoftware.files.office

import org.w3c.dom.Document
import org.w3c.dom.Element
import org.w3c.dom.Node
import java.io.ByteArrayInputStream
import java.io.File
import java.io.InputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipFile
import javax.xml.parsers.DocumentBuilderFactory

/**
 * Small, safe helpers for reading the XML inside Office, OpenDocument and EPUB files (which are all zips):
 * - no outside entities or DTDs loaded, with the parser's own limits on (so a booby-trapped file can't read other
 *   files or hang the phone),
 * - a cap on how much of any one part is read (so a "zip bomb" can't fill the memory),
 * - lookups by local name, ignoring the many namespace prefixes these formats use.
 */
object Xml {
    const val MAX_PART = 48L * 1024 * 1024
    const val MAX_PICTURE = 16L * 1024 * 1024

    class TooBig(what: String) : Exception(what)

    /**
     * The safest parser this phone's Android allows: each protection is asked for on its own, because Android's
     * built-in parser refuses some it doesn't need (it never loads outside entities or DTDs anyway).
     */
    private val factory: DocumentBuilderFactory by lazy {
        DocumentBuilderFactory.newInstance().apply {
            isNamespaceAware = true
            try {
                isXIncludeAware = false
            } catch (_: Throwable) {
            }
            for ((f, on) in listOf(
                javax.xml.XMLConstants.FEATURE_SECURE_PROCESSING to true,
                "http://xml.org/sax/features/external-general-entities" to false,
                "http://xml.org/sax/features/external-parameter-entities" to false,
                "http://apache.org/xml/features/nonvalidating/load-external-dtd" to false,
            )) try {
                setFeature(f, on)
            } catch (_: Throwable) {
            }
        }
    }

    /** A plain namespace-aware parser, if the phone's parser won't make one with the settings above. */
    private val plain: DocumentBuilderFactory by lazy { DocumentBuilderFactory.newInstance().apply { isNamespaceAware = true } }

    private fun builder() = try {
        factory.newDocumentBuilder()
    } catch (_: Throwable) {
        plain.newDocumentBuilder()
    }

    fun parse(bytes: ByteArray): Document = builder().apply {
        // anything the file points at outside itself is read as nothing
        try {
            setEntityResolver { _, _ -> org.xml.sax.InputSource(java.io.StringReader("")) }
        } catch (_: Throwable) {
        }
    }.parse(ByteArrayInputStream(bytes))

    /** Reads at most [max] bytes of [input]; more than that is a [TooBig]. */
    fun capped(input: InputStream, max: Long, what: String): ByteArray {
        val out = java.io.ByteArrayOutputStream()
        val buf = ByteArray(64 * 1024)
        var total = 0L
        while (true) {
            val n = input.read(buf)
            if (n < 0) break
            total += n
            if (total > max) throw TooBig(what)
            out.write(buf, 0, n)
        }
        return out.toByteArray()
    }

    /** A zip read part by part, with names matched case-insensitively (some apps write "Word/Document.xml"). */
    class Package(file: File) : AutoCloseable {
        val zip = ZipFile(file)
        private val names: Map<String, ZipEntry> = zip.entries().asSequence().filter { !it.isDirectory }.associateBy { it.name.trimStart('/').lowercase() }

        fun has(name: String) = names.containsKey(norm(name))
        fun bytes(name: String, max: Long = MAX_PART): ByteArray? = names[norm(name)]?.let { e -> zip.getInputStream(e).use { capped(it, max, name) } }
        fun xml(name: String): Document? = bytes(name)?.let { parse(it) }
        fun list(): Collection<String> = names.values.map { it.name }

        override fun close() = zip.close()

        private fun norm(n: String) = resolve("", n).lowercase()
    }

    /** "word/document.xml" + "../media/a.png" → "media/a.png" (relative to the folder the part is in). */
    fun resolve(base: String, target: String): String {
        if (target.startsWith("/")) return target.trimStart('/')
        val parts = ArrayList(base.substringBeforeLast('/', "").split('/').filter { it.isNotEmpty() })
        for (p in target.split('/')) when (p) {
            "", "." -> {}
            ".." -> if (parts.isNotEmpty()) parts.removeAt(parts.size - 1)
            else -> parts.add(p)
        }
        return parts.joinToString("/")
    }

    /** The relationships of part [part]: id → target path in the zip (or the address, for links). */
    fun rels(pkg: Package, part: String): Map<String, String> {
        val relName = part.substringBeforeLast('/', "").let { if (it.isEmpty()) "" else "$it/" } + "_rels/" + part.substringAfterLast('/') + ".rels"
        val doc = pkg.xml(relName) ?: return emptyMap()
        val out = HashMap<String, String>()
        for (r in all(doc.documentElement, "Relationship")) {
            val id = r.getAttribute("Id")
            val target = r.getAttribute("Target")
            out[id] = if (r.getAttribute("TargetMode") == "External") target else resolve(part, target)
        }
        return out
    }

    // ------------------------------------------------------------------ DOM by local name

    fun local(n: Node): String = n.localName ?: n.nodeName.substringAfter(':')

    fun kids(e: Element): List<Element> {
        val out = ArrayList<Element>()
        var n = e.firstChild
        while (n != null) {
            if (n is Element) out.add(n)
            n = n.nextSibling
        }
        return out
    }

    fun kid(e: Element, name: String): Element? = kids(e).firstOrNull { local(it) == name }
    fun kids(e: Element, name: String): List<Element> = kids(e).filter { local(it) == name }

    /** Every element named [name] under [e], in document order. */
    fun all(e: Element, name: String): List<Element> {
        val out = ArrayList<Element>()
        fun walk(x: Element) {
            for (k in kids(x)) {
                if (local(k) == name) out.add(k)
                walk(k)
            }
        }
        walk(e)
        return out
    }

    /** An attribute by its local name, whatever its prefix (w:val, r:id, xlink:href …). */
    fun attr(e: Element, name: String): String? {
        val a = e.attributes
        for (i in 0 until a.length) {
            val n = a.item(i)
            if (local(n) == name) return n.nodeValue
        }
        return null
    }

    /** The r:id of an element (its link to another part), not any other attribute that's also called "id". */
    fun rid(e: Element): String? {
        val a = e.attributes
        for (i in 0 until a.length) {
            val n = a.item(i)
            if (local(n) == "id" && (n.namespaceURI?.contains("relationships") == true || n.nodeName.startsWith("r:"))) return n.nodeValue
        }
        return null
    }

    fun esc(s: String): String {
        val sb = StringBuilder(s.length + 16)
        for (ch in s) when (ch) {
            '<' -> sb.append("&lt;")
            '>' -> sb.append("&gt;")
            '&' -> sb.append("&amp;")
            '"' -> sb.append("&quot;")
            '\'' -> sb.append("&#39;")
            else -> sb.append(ch)
        }
        return sb.toString()
    }

    fun mimeOfPicture(name: String): String? = when (name.substringAfterLast('.').lowercase()) {
        "png" -> "image/png"
        "jpg", "jpeg" -> "image/jpeg"
        "gif" -> "image/gif"
        "bmp" -> "image/bmp"
        "webp" -> "image/webp"
        "svg" -> "image/svg+xml"
        else -> null // emf/wmf and friends can't be shown in a web page
    }

    /** A picture inside the zip as a data: address, or null if it's missing, too big or a kind we can't show. */
    fun picture(pkg: Package, path: String, budget: LongArray): String? {
        if (budget[0] < 0) return null // pictures not wanted (only the words)
        val mime = mimeOfPicture(path) ?: return null
        val b = try {
            pkg.bytes(path, MAX_PICTURE)
        } catch (_: TooBig) {
            null
        } ?: return null
        if (budget[0] < b.size) return null
        budget[0] -= b.size.toLong()
        return "data:$mime;base64," + java.util.Base64.getEncoder().encodeToString(b)
    }
}
