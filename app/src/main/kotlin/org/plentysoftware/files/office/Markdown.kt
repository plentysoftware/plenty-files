package org.plentysoftware.files.office

import org.commonmark.ext.gfm.tables.TablesExtension
import org.commonmark.parser.Parser
import org.commonmark.renderer.html.HtmlRenderer
import java.io.File

/**
 * Markdown shown formatted (headings, lists, tables, code, links, pictures). Any HTML written inside the
 * Markdown is shown as text rather than run, and pictures are only taken from next to the file on this phone.
 */
object Markdown {
    private val ext = listOf(TablesExtension.create())
    private val parser by lazy { Parser.builder().extensions(ext).build() }
    private val renderer by lazy { HtmlRenderer.builder().extensions(ext).escapeHtml(true).sanitizeUrls(true).build() }

    fun html(src: String, folder: File?): String {
        val out = renderer.render(parser.parse(src))
        val budget = longArrayOf(40L * 1024 * 1024)
        // <img src="pic.png"> next to the file → the picture itself; anything else (the internet) is left out
        return Regex("<img src=\"([^\"]*)\"").replace(out) { m ->
            val src2 = m.groupValues[1].replace("&amp;", "&")
            val data = picture(folder, src2, budget)
            if (data != null) "<img src=\"$data\"" else "<img data-left-out=\"\""
        }.replace(Regex("<table>"), "<div class=\"wide\"><table>").replace("</table>", "</table></div>")
    }

    private fun picture(folder: File?, src: String, budget: LongArray): String? {
        if (folder == null || src.contains("://") || src.startsWith("data:")) return null
        val f = try {
            File(folder, java.net.URLDecoder.decode(src, "UTF-8")).canonicalFile
        } catch (_: Exception) {
            return null
        }
        // only pictures in the file's own folder or below it
        if (!f.path.startsWith(folder.canonicalPath + File.separator)) return null
        val mime = Xml.mimeOfPicture(f.name) ?: return null
        if (!f.isFile || f.length() > Xml.MAX_PICTURE || f.length() > budget[0]) return null
        budget[0] -= f.length()
        return "data:$mime;base64," + java.util.Base64.getEncoder().encodeToString(f.readBytes())
    }
}
