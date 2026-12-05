package org.plentysoftware.files.office

import org.plentysoftware.files.office.Xml.all
import org.plentysoftware.files.office.Xml.attr
import org.plentysoftware.files.office.Xml.esc
import org.plentysoftware.files.office.Xml.kid
import org.plentysoftware.files.office.Xml.kids
import org.plentysoftware.files.office.Xml.local
import org.w3c.dom.Element
import org.w3c.dom.Node
import java.io.File

/**
 * EPUB books, read on this phone: the chapters in reading order with the book's own contents list, each chapter
 * cleaned down to plain HTML (text, headings, lists, tables, pictures) with the book's scripts, styles and fonts
 * left out. Links between chapters keep working.
 */
class Epub private constructor(private val pkg: Xml.Package) : AutoCloseable {
    data class Chapter(val path: String, val title: String)

    var title: String = ""
        private set
    var author: String = ""
        private set
    val chapters = ArrayList<Chapter>()
    private val budget = longArrayOf(60L * 1024 * 1024)
    private var withPictures = true

    companion object {
        const val LINK = "plenty-book://ch/"

        fun open(file: File): Epub {
            val pkg = Xml.Package(file)
            try {
                return Epub(pkg).apply { read() }
            } catch (e: Exception) {
                pkg.close()
                throw e
            }
        }

        private val ALLOWED = setOf(
            "p", "div", "span", "section", "article", "aside", "header", "footer", "main", "nav", "blockquote", "pre", "code",
            "h1", "h2", "h3", "h4", "h5", "h6", "br", "hr", "em", "i", "strong", "b", "u", "s", "small", "sub", "sup", "mark",
            "ul", "ol", "li", "dl", "dt", "dd", "table", "thead", "tbody", "tfoot", "tr", "td", "th", "caption",
            "img", "figure", "figcaption", "a", "abbr", "cite", "q", "ruby", "rt", "rp",
        )
        private val DROPPED = setOf("script", "style", "link", "meta", "iframe", "object", "embed", "form", "input", "button", "audio", "video", "svg", "math", "head", "title", "noscript", "template")
    }

    override fun close() = pkg.close()

    private fun read() {
        val container = pkg.xml("META-INF/container.xml") ?: throw OfficeHtml.Unsupported("epub")
        val opfPath = all(container.documentElement, "rootfile").firstOrNull()?.let { attr(it, "full-path") } ?: throw OfficeHtml.Unsupported("epub")
        val opf = pkg.xml(opfPath) ?: throw OfficeHtml.Unsupported("epub")
        val root = opf.documentElement
        kid(root, "metadata")?.let { m ->
            title = kids(m, "title").firstOrNull()?.textContent?.trim() ?: ""
            author = kids(m, "creator").joinToString(", ") { it.textContent.trim() }
        }
        val manifest = HashMap<String, Pair<String, String>>() // id → (path, properties)
        var ncx: String? = null
        kid(root, "manifest")?.let { m ->
            for (item in kids(m, "item")) {
                val id = attr(item, "id") ?: continue
                val href = attr(item, "href") ?: continue
                val path = Xml.resolve(opfPath, java.net.URLDecoder.decode(href, "UTF-8"))
                manifest[id] = path to (attr(item, "properties") ?: "")
                if (attr(item, "media-type") == "application/x-dtbncx+xml") ncx = path
            }
        }
        val spine = kid(root, "spine")
        if (ncx == null) spine?.let { attr(it, "toc") }?.let { manifest[it]?.first }?.let { ncx = it }
        val order = spine?.let { kids(it, "itemref") }?.filter { attr(it, "linear") != "no" }?.mapNotNull { attr(it, "idref")?.let { id -> manifest[id]?.first } } ?: emptyList()
        // names from the book's own contents (EPUB 3 nav, or EPUB 2 toc.ncx)
        val names = HashMap<String, String>()
        manifest.values.firstOrNull { it.second.split(' ').contains("nav") }?.first?.let { nav ->
            try {
                pkg.xml(nav)?.let { d ->
                    for (a in all(d.documentElement, "a")) {
                        val href = attr(a, "href") ?: continue
                        val p = Xml.resolve(nav, java.net.URLDecoder.decode(href.substringBefore('#'), "UTF-8"))
                        names.putIfAbsent(p.lowercase(), a.textContent.trim().replace(Regex("\\s+"), " "))
                    }
                }
            } catch (_: Exception) {
            }
        }
        if (names.isEmpty()) ncx?.let { n ->
            try {
                pkg.xml(n)?.let { d ->
                    for (pt in all(d.documentElement, "navPoint")) {
                        val label = kid(pt, "navLabel")?.let { kid(it, "text") }?.textContent?.trim() ?: continue
                        val src = kid(pt, "content")?.let { attr(it, "src") } ?: continue
                        names.putIfAbsent(Xml.resolve(n, java.net.URLDecoder.decode(src.substringBefore('#'), "UTF-8")).lowercase(), label)
                    }
                }
            } catch (_: Exception) {
            }
        }
        order.forEachIndexed { i, p -> chapters.add(Chapter(p, names[p.lowercase()]?.takeIf { it.isNotBlank() } ?: "Part ${i + 1}")) }
        if (chapters.isEmpty()) throw OfficeHtml.Unsupported("epub")
    }

    /** Chapter [index] as clean HTML. Links to other chapters become [LINK] addresses the reader handles. */
    fun chapter(index: Int, pictures: Boolean = true): String {
        withPictures = pictures
        val ch = chapters.getOrNull(index) ?: return ""
        val bytes = pkg.bytes(ch.path) ?: return ""
        val doc = try {
            Xml.parse(bytes)
        } catch (_: Exception) {
            // not proper XHTML: show its words at least
            val raw = String(bytes, Charsets.UTF_8)
                .replace(Regex("(?is)<(script|style|head)[^>]*>.*?</\\1>"), "")
                .replace(Regex("(?i)</(p|div|h[1-6]|li|br)>|<br\\s*/?>"), "\n")
                .replace(Regex("<[^>]+>"), "")
            return raw.split('\n').filter { it.isNotBlank() }.joinToString("") { "<p>" + esc(it.trim()) + "</p>" }
        }
        val body = all(doc.documentElement, "body").firstOrNull() ?: doc.documentElement
        val sb = StringBuilder()
        clean(body, ch.path, sb)
        return sb.toString()
    }

    private fun clean(e: Element, base: String, sb: StringBuilder) {
        var n: Node? = e.firstChild
        while (n != null) {
            when {
                n.nodeType == Node.TEXT_NODE || n.nodeType == Node.CDATA_SECTION_NODE -> sb.append(esc(n.nodeValue))
                n is Element -> {
                    val tag = local(n).lowercase()
                    when {
                        tag in DROPPED -> {
                            // an SVG wrapper round a cover picture still shows the picture
                            if (tag == "svg") all(n, "image").forEach { img ->
                                (attr(img, "href"))?.let { picture(base, it) }?.let { sb.append("<img src=\"").append(it).append("\" alt=\"\">") }
                            }
                        }
                        tag == "img" -> {
                            val src = attr(n, "src")?.let { picture(base, it) }
                            if (src != null) sb.append("<img src=\"").append(src).append("\" alt=\"").append(esc(attr(n, "alt") ?: "")).append("\">")
                        }
                        tag == "a" -> {
                            val href = attr(n, "href")
                            val to = href?.let { link(base, it) }
                            val id = attr(n, "id")
                            sb.append("<a")
                            if (to != null) sb.append(" href=\"").append(esc(to)).append('"')
                            if (id != null) sb.append(" id=\"").append(esc(id)).append('"')
                            sb.append('>')
                            clean(n, base, sb)
                            sb.append("</a>")
                        }
                        tag in ALLOWED -> {
                            sb.append('<').append(tag)
                            attr(n, "id")?.let { sb.append(" id=\"").append(esc(it)).append('"') }
                            if (tag == "td" || tag == "th") {
                                attr(n, "colspan")?.toIntOrNull()?.let { sb.append(" colspan=\"").append(it.coerceIn(1, 50)).append('"') }
                                attr(n, "rowspan")?.toIntOrNull()?.let { sb.append(" rowspan=\"").append(it.coerceIn(1, 500)).append('"') }
                            }
                            if (tag == "br" || tag == "hr") sb.append('>') else {
                                sb.append('>')
                                clean(n, base, sb)
                                sb.append("</").append(tag).append('>')
                            }
                        }
                        else -> clean(n, base, sb) // unknown wrapper: keep what's inside
                    }
                }
            }
            n = n.nextSibling
        }
    }

    private fun picture(base: String, src: String): String? {
        if (!withPictures) return null
        if (src.startsWith("data:image/") && !src.startsWith("data:image/svg")) return src
        if (src.contains("://")) return null
        return Xml.picture(pkg, Xml.resolve(base, java.net.URLDecoder.decode(src, "UTF-8")), budget)
    }

    /** A link in the book: another chapter (and place in it), a place in this chapter, or a web address. */
    private fun link(base: String, href: String): String? {
        if (href.startsWith("http://") || href.startsWith("https://") || href.startsWith("mailto:")) return href
        if (href.startsWith("#")) return href
        if (href.contains("://")) return null
        val path = Xml.resolve(base, java.net.URLDecoder.decode(href.substringBefore('#'), "UTF-8"))
        val idx = chapters.indexOfFirst { it.path.equals(path, ignoreCase = true) }
        if (idx < 0) return null
        val frag = href.substringAfter('#', "")
        return LINK + idx + if (frag.isNotEmpty()) "#$frag" else ""
    }

    /** Every chapter's text (for search inside documents), at most [max] characters. */
    fun allText(max: Int): String {
        val sb = StringBuilder()
        for (i in chapters.indices) {
            sb.append(chapter(i, pictures = false).replace(Regex("<[^>]+>"), " ").replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'"))
            sb.append('\n')
            if (sb.length > max) break
        }
        return sb.take(max).toString()
    }
}
