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
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.format.DateTimeFormatter

/**
 * Turns Word, Excel, PowerPoint, OpenDocument, RTF and CSV files into a plain page to read, on this phone. It's a
 * reading view, not an editor: headings, paragraphs, bold/italic/underline, lists, tables, pictures, sheets and
 * slides come through; exact page layout, fonts and charts don't. Nothing is sent anywhere.
 *
 * The result is a piece of HTML (no scripts, no outside addresses; pictures are inside it) plus notes about
 * anything left out (a sheet cut short, pictures that couldn't be shown).
 */
object OfficeHtml {
    data class Result(val html: String, val notes: List<String>, val sections: List<String> = emptyList(), val text: String = "")

    const val MAX_ROWS = 5000
    const val MAX_COLS = 200
    private const val PICTURE_BUDGET = 80L * 1024 * 1024

    class Unsupported(msg: String) : Exception(msg)

    /** [pictures] off leaves pictures out (search inside documents only wants the words). */
    fun convert(file: File, ext: String, pictures: Boolean = true): Result = when (ext.lowercase()) {
        "docx", "docm", "dotx" -> Xml.Package(file).use { docx(it, pictures) }
        "xlsx", "xlsm", "xltx" -> Xml.Package(file).use { xlsx(it) }
        "pptx", "pptm", "ppsx" -> Xml.Package(file).use { pptx(it, pictures) }
        "odt", "ott", "ods", "ots", "odp", "otp" -> Xml.Package(file).use { odf(it, pictures) }
        "rtf" -> rtf(file.readBytes().let { if (it.size > Xml.MAX_PART) throw Xml.TooBig("rtf") else String(it, Charsets.ISO_8859_1) })
        "csv" -> csv(readText(file), ',')
        "tsv" -> csv(readText(file), '\t')
        else -> throw Unsupported(ext)
    }

    private fun readText(file: File): String {
        if (file.length() > Xml.MAX_PART) throw Xml.TooBig(file.name)
        val b = file.readBytes()
        // spreadsheets saved by Excel are often not UTF-8; fall back to Windows-1252 if it isn't valid UTF-8
        val utf = Charsets.UTF_8.newDecoder()
        return try {
            utf.decode(java.nio.ByteBuffer.wrap(b)).toString().removePrefix("﻿")
        } catch (_: Exception) {
            String(b, charset("windows-1252"))
        }
    }

    // ================================================================== Word (.docx)

    private class DocxCtx(val pkg: Xml.Package, val rels: Map<String, String>, val budget: LongArray, val styles: Map<String, String>, val numbering: Map<String, Map<Int, Boolean>>) {
        var missingPictures = 0
        val text = StringBuilder()
    }

    fun docx(pkg: Xml.Package, pictures: Boolean = true): Result {
        val main = "word/document.xml"
        val doc = pkg.xml(main) ?: throw Unsupported("docx")
        val ctx = DocxCtx(pkg, Xml.rels(pkg, main), longArrayOf(if (pictures) PICTURE_BUDGET else -1), docxStyles(pkg), docxNumbering(pkg))
        val body = kid(doc.documentElement, "body") ?: throw Unsupported("docx")
        val sb = StringBuilder()
        blocks(body, ctx, sb)
        val notes = ArrayList<String>()
        if (ctx.missingPictures > 0) notes.add("pictures:${ctx.missingPictures}")
        return Result(sb.toString(), notes, text = ctx.text.toString())
    }

    /** Style id → heading level ("1".."6"), from styles.xml (Heading 1, Title …), so custom-named headings still show. */
    private fun docxStyles(pkg: Xml.Package): Map<String, String> {
        val doc = pkg.xml("word/styles.xml") ?: return emptyMap()
        val out = HashMap<String, String>()
        for (s in all(doc.documentElement, "style")) {
            val id = attr(s, "styleId") ?: continue
            val name = kid(s, "name")?.let { attr(it, "val") }?.lowercase() ?: continue
            val lvl = kid(s, "pPr")?.let { kid(it, "outlineLvl") }?.let { attr(it, "val")?.toIntOrNull() }
            out[id] = when {
                name == "title" -> "1"
                name == "subtitle" -> "2"
                name.startsWith("heading ") -> name.removePrefix("heading ").trim().toIntOrNull()?.coerceIn(1, 6)?.toString() ?: continue
                lvl != null && lvl in 0..5 -> (lvl + 1).toString()
                else -> continue
            }
        }
        return out
    }

    /** numId → (level → is it numbered rather than bulleted). */
    private fun docxNumbering(pkg: Xml.Package): Map<String, Map<Int, Boolean>> {
        val doc = pkg.xml("word/numbering.xml") ?: return emptyMap()
        val abstract = HashMap<String, Map<Int, Boolean>>()
        for (a in kids(doc.documentElement, "abstractNum")) {
            val id = attr(a, "abstractNumId") ?: continue
            abstract[id] = kids(a, "lvl").associate { l ->
                (attr(l, "ilvl")?.toIntOrNull() ?: 0) to (kid(l, "numFmt")?.let { attr(it, "val") }?.let { it != "bullet" && it != "none" } ?: false)
            }
        }
        val out = HashMap<String, Map<Int, Boolean>>()
        for (n in kids(doc.documentElement, "num")) {
            val id = attr(n, "numId") ?: continue
            val a = kid(n, "abstractNumId")?.let { attr(it, "val") } ?: continue
            abstract[a]?.let { out[id] = it }
        }
        return out
    }

    /** Paragraphs, tables and lists in a body, table cell or text box. Consecutive list paragraphs become one list. */
    private fun blocks(parent: Element, ctx: DocxCtx, sb: StringBuilder) {
        val open = ArrayList<String>() // the list tags we're inside, outermost first
        fun closeTo(depth: Int) {
            while (open.size > depth) sb.append("</li></").append(open.removeAt(open.size - 1)).append('>')
        }
        for (e in kids(parent)) {
            when (local(e)) {
                "p" -> {
                    val pPr = kid(e, "pPr")
                    val num = pPr?.let { kid(it, "numPr") }
                    val numId = num?.let { kid(it, "numId") }?.let { attr(it, "val") }
                    if (num != null && numId != null && numId != "0") {
                        val lvl = num.let { kid(it, "ilvl") }?.let { attr(it, "val")?.toIntOrNull() } ?: 0
                        val ordered = ctx.numbering[numId]?.get(lvl) ?: false
                        val tag = if (ordered) "ol" else "ul"
                        val depth = lvl.coerceIn(0, 8) + 1
                        if (open.size == depth) sb.append("</li><li>")
                        else if (open.size > depth) {
                            closeTo(depth)
                            sb.append("</li><li>")
                        } else while (open.size < depth) {
                            sb.append('<').append(tag).append("><li>")
                            open.add(tag)
                        }
                        runs(e, ctx, sb)
                        ctx.text.append('\n')
                    } else {
                        closeTo(0)
                        paragraph(e, ctx, sb)
                    }
                }
                "tbl" -> {
                    closeTo(0)
                    table(e, ctx, sb)
                }
                "sdt" -> kid(e, "sdtContent")?.let {
                    closeTo(0)
                    blocks(it, ctx, sb)
                }
                "customXml", "smartTag", "ins" -> blocks(e, ctx, sb)
            }
        }
        closeTo(0)
    }

    private fun paragraph(p: Element, ctx: DocxCtx, sb: StringBuilder) {
        val pPr = kid(p, "pPr")
        val style = pPr?.let { kid(it, "pStyle") }?.let { attr(it, "val") }
        val level = style?.let { ctx.styles[it] }
        val align = pPr?.let { kid(it, "jc") }?.let { attr(it, "val") }
        val tag = if (level != null) "h$level" else "p"
        val inner = StringBuilder()
        runs(p, ctx, inner)
        ctx.text.append('\n')
        if (inner.isBlank() && level == null) {
            sb.append("<p class=\"gap\"></p>")
            return
        }
        sb.append('<').append(tag)
        when (align) {
            "center" -> sb.append(" style=\"text-align:center\"")
            "right", "end" -> sb.append(" style=\"text-align:right\"")
            "both", "distribute" -> sb.append(" style=\"text-align:justify\"")
        }
        sb.append('>').append(inner).append("</").append(tag).append('>')
    }

    /** The runs (bits of text with one look) in a paragraph, with links, pictures, tabs and line breaks. */
    private fun runs(p: Element, ctx: DocxCtx, sb: StringBuilder) {
        for (e in kids(p)) when (local(e)) {
            "r" -> run(e, ctx, sb)
            "hyperlink" -> {
                val target = attr(e, "id")?.let { ctx.rels[it] }
                val anchor = attr(e, "anchor")
                val href = when {
                    target != null && (target.startsWith("http://") || target.startsWith("https://") || target.startsWith("mailto:")) -> target
                    anchor != null -> "#$anchor"
                    else -> null
                }
                if (href != null) sb.append("<a href=\"").append(esc(href)).append("\">")
                runs(e, ctx, sb)
                if (href != null) sb.append("</a>")
            }
            "smartTag", "ins", "fldSimple", "customXml", "sdt" -> runs(if (local(e) == "sdt") kid(e, "sdtContent") ?: e else e, ctx, sb)
            "bookmarkStart" -> attr(e, "name")?.let { sb.append("<a id=\"").append(esc(it)).append("\"></a>") }
        }
    }

    private fun run(r: Element, ctx: DocxCtx, sb: StringBuilder) {
        val rPr = kid(r, "rPr")
        fun on(name: String) = rPr?.let { kid(it, name) }?.let { attr(it, "val").let { v -> v == null || (v != "0" && v != "false" && v != "none") } } == true
        val b = on("b")
        val i = on("i")
        val u = on("u")
        val s = on("strike") || on("dstrike")
        val vert = rPr?.let { kid(it, "vertAlign") }?.let { attr(it, "val") }
        val colour = rPr?.let { kid(it, "color") }?.let { attr(it, "val") }?.takeIf { it.matches(Regex("[0-9A-Fa-f]{6}")) && it != "000000" }
        val mark = rPr?.let { kid(it, "highlight") }?.let { attr(it, "val") }?.takeIf { it != "none" }
        val open = StringBuilder()
        val close = StringBuilder()
        fun wrap(o: String, c: String) {
            open.append(o)
            close.insert(0, c)
        }
        if (b) wrap("<b>", "</b>")
        if (i) wrap("<i>", "</i>")
        if (u) wrap("<u>", "</u>")
        if (s) wrap("<s>", "</s>")
        if (vert == "superscript") wrap("<sup>", "</sup>") else if (vert == "subscript") wrap("<sub>", "</sub>")
        if (mark != null) wrap("<mark>", "</mark>")
        if (colour != null) wrap("<span class=\"ink\" style=\"color:#$colour\">", "</span>")
        val inner = StringBuilder()
        for (e in kids(r)) when (local(e)) {
            "t" -> {
                val t = e.textContent ?: ""
                inner.append(esc(t))
                ctx.text.append(t)
            }
            "tab" -> {
                inner.append("&emsp;")
                ctx.text.append('\t')
            }
            "br", "cr" -> {
                inner.append("<br>")
                ctx.text.append('\n')
            }
            "noBreakHyphen" -> inner.append("&#8209;")
            "softHyphen" -> inner.append("&shy;")
            "sym" -> inner.append("&#x").append(attr(e, "char")?.takeLast(4) ?: "25A1").append(';')
            "drawing", "pict", "object" -> {
                val ids = all(e, "blip").mapNotNull { attr(it, "embed") ?: attr(it, "link") } +
                    all(e, "imagedata").mapNotNull { attr(it, "id") }
                for (id in ids) {
                    val path = ctx.rels[id] ?: continue
                    val data = Xml.picture(ctx.pkg, path, ctx.budget)
                    if (data != null) inner.append("<img src=\"").append(data).append("\" alt=\"\">") else ctx.missingPictures++
                }
                // text boxes drawn on the page
                all(e, "txbxContent").forEach { blocks(it, ctx, inner) }
            }
        }
        if (inner.isNotEmpty()) sb.append(open).append(inner).append(close)
    }

    private fun table(t: Element, ctx: DocxCtx, sb: StringBuilder) {
        sb.append("<div class=\"wide\"><table>")
        for (tr in kids(t, "tr")) {
            sb.append("<tr>")
            for (tc in kids(tr, "tc")) {
                val tcPr = kid(tc, "tcPr")
                val span = tcPr?.let { kid(it, "gridSpan") }?.let { attr(it, "val")?.toIntOrNull() } ?: 1
                // a cell merged with the one above it is drawn empty (the merge itself isn't kept)
                sb.append("<td").append(if (span > 1) " colspan=\"$span\"" else "").append('>')
                blocks(tc, ctx, sb)
                sb.append("</td>")
                ctx.text.append('\t')
            }
            sb.append("</tr>")
            ctx.text.append('\n')
        }
        sb.append("</table></div>")
    }

    // ================================================================== Excel (.xlsx)

    fun xlsx(pkg: Xml.Package): Result {
        val wbPart = "xl/workbook.xml"
        val wb = pkg.xml(wbPart) ?: throw Unsupported("xlsx")
        val rels = Xml.rels(pkg, wbPart)
        val date1904 = kid(wb.documentElement, "workbookPr")?.let { attr(it, "date1904") }.let { it == "1" || it == "true" }
        val shared = pkg.xml("xl/sharedStrings.xml")?.let { d -> kids(d.documentElement, "si").map { richText(it) } } ?: emptyList()
        val dateStyles = xlsxDateStyles(pkg)
        val sheets = kid(wb.documentElement, "sheets")?.let { kids(it, "sheet") } ?: emptyList()
        val sb = StringBuilder()
        val text = StringBuilder()
        val notes = ArrayList<String>()
        val names = ArrayList<String>()
        for ((index, sh) in sheets.withIndex()) {
            if (attr(sh, "state") == "hidden" || attr(sh, "state") == "veryHidden") continue
            val name = attr(sh, "name") ?: "Sheet ${index + 1}"
            val path = attr(sh, "id")?.let { rels[it] } ?: continue
            val doc = pkg.xml(path) ?: continue
            names.add(name)
            sb.append("<h2 id=\"s").append(names.size).append("\" class=\"sheet\">").append(esc(name)).append("</h2>")
            text.append(name).append('\n')
            val data = kid(doc.documentElement, "sheetData")
            val rows = data?.let { kids(it, "row") } ?: emptyList()
            if (rows.isEmpty()) {
                sb.append("<p class=\"quiet\">(empty)</p>")
                continue
            }
            // place each cell by its reference (B7), so gaps stay where they are
            val grid = java.util.TreeMap<Int, java.util.TreeMap<Int, String>>()
            var maxCol = 0
            var cut = false
            for ((ri, row) in rows.withIndex()) {
                val r = attr(row, "r")?.toIntOrNull() ?: (ri + 1)
                if (grid.size >= MAX_ROWS) {
                    cut = true
                    break
                }
                var nextCol = 1
                for (c in kids(row, "c")) {
                    val col = attr(c, "r")?.let { colOf(it) } ?: nextCol
                    nextCol = col + 1
                    if (col > MAX_COLS) {
                        cut = true
                        continue
                    }
                    val v = cellValue(c, shared, dateStyles, date1904)
                    if (v.isEmpty()) continue
                    grid.getOrPut(r) { java.util.TreeMap() }[col] = v
                    if (col > maxCol) maxCol = col
                }
            }
            if (cut) notes.add("cut:$name")
            if (grid.isEmpty()) {
                sb.append("<p class=\"quiet\">(empty)</p>")
                continue
            }
            sb.append("<div class=\"wide\"><table class=\"grid\"><tr><th></th>")
            for (c in 1..maxCol) sb.append("<th>").append(colName(c)).append("</th>")
            sb.append("</tr>")
            val first = grid.firstKey()
            val last = grid.lastKey()
            var shownRows = 0
            for (r in first..last) {
                val cells = grid[r]
                // long runs of empty rows are folded into one
                if (cells == null) {
                    if (grid[r - 1] != null) sb.append("<tr class=\"skip\"><th>⋮</th><td colspan=\"").append(maxCol).append("\"></td></tr>")
                    continue
                }
                shownRows++
                sb.append("<tr><th>").append(r).append("</th>")
                for (c in 1..maxCol) {
                    val v = cells[c]
                    if (v == null) sb.append("<td></td>") else {
                        val numeric = v.matches(Regex("-?[0-9.,]+%?"))
                        sb.append(if (numeric) "<td class=\"n\">" else "<td>").append(esc(v)).append("</td>")
                        text.append(v).append('\t')
                    }
                }
                sb.append("</tr>")
                text.append('\n')
            }
            sb.append("</table></div>")
        }
        if (names.isEmpty()) throw Unsupported("xlsx")
        return Result(sb.toString(), notes, names, text.toString())
    }

    /** Style index → is it a date (or time) format, from styles.xml. */
    private fun xlsxDateStyles(pkg: Xml.Package): Set<Int> {
        val doc = pkg.xml("xl/styles.xml") ?: return emptySet()
        val custom = HashMap<Int, String>()
        kid(doc.documentElement, "numFmts")?.let { kids(it, "numFmt") }?.forEach { f ->
            val id = attr(f, "numFmtId")?.toIntOrNull() ?: return@forEach
            custom[id] = attr(f, "formatCode") ?: ""
        }
        fun isDate(id: Int): Boolean {
            if (id in 14..22 || id in 45..47 || id in 27..36 || id in 50..58) return true
            val code = custom[id] ?: return false
            // strip quoted text and colours, then look for day/month/year/hour letters
            val bare = code.replace(Regex("\"[^\"]*\"|\\[[^]]*]|\\\\."), "").lowercase()
            return bare.any { it in "dmyhs" } && !bare.contains("0.0") && bare.none { it == '#' }
        }
        val out = HashSet<Int>()
        kid(doc.documentElement, "cellXfs")?.let { kids(it, "xf") }?.forEachIndexed { i, xf ->
            if (isDate(attr(xf, "numFmtId")?.toIntOrNull() ?: 0)) out.add(i)
        }
        return out
    }

    private fun cellValue(c: Element, shared: List<String>, dateStyles: Set<Int>, date1904: Boolean): String {
        val t = attr(c, "t")
        val v = kid(c, "v")?.textContent ?: ""
        return when (t) {
            "s" -> v.toIntOrNull()?.let { shared.getOrNull(it) } ?: ""
            "inlineStr" -> kid(c, "is")?.let { richText(it) } ?: ""
            "str" -> v
            "b" -> if (v == "1") "TRUE" else "FALSE"
            "e" -> v
            "d" -> v.replace('T', ' ').removeSuffix("Z")
            else -> {
                if (v.isEmpty()) return ""
                val n = v.toDoubleOrNull() ?: return v
                val style = attr(c, "s")?.toIntOrNull() ?: 0
                if (style in dateStyles) excelDate(n, date1904) else number(n)
            }
        }
    }

    /** Text in a shared string or inline string: plain <t>, or rich runs <r><t>. */
    private fun richText(e: Element): String {
        val sb = StringBuilder()
        for (k in kids(e)) when (local(k)) {
            "t" -> sb.append(k.textContent)
            "r" -> kid(k, "t")?.let { sb.append(it.textContent) }
        }
        return sb.toString()
    }

    /** A number as Excel would show it in General: no trailing ".0", no scientific notation for ordinary sizes. */
    fun number(n: Double): String {
        if (n == Math.rint(n) && kotlin.math.abs(n) < 1e15) return n.toLong().toString()
        val s = java.math.BigDecimal(n).round(java.math.MathContext(12)).stripTrailingZeros().toPlainString()
        return s
    }

    /** Excel's day number → a date (and time, if it has one). */
    fun excelDate(serial: Double, date1904: Boolean): String {
        if (serial < 0 || serial > 2958465) return number(serial)
        val days = kotlin.math.floor(serial).toLong()
        val secs = Math.round((serial - days) * 86400)
        // Excel thinks 1900 was a leap year: day 60 is the made-up 29 Feb 1900
        val base = if (date1904) LocalDate.of(1904, 1, 1) else LocalDate.of(1899, 12, 30)
        val adjusted = if (!date1904 && days < 61) days + 1 else days
        val date = base.plusDays(adjusted)
        if (days == 0L && !date1904) return LocalDateTime.of(date, java.time.LocalTime.ofSecondOfDay(secs.coerceIn(0, 86399))).format(DateTimeFormatter.ofPattern("HH:mm"))
        return if (secs == 0L) date.format(DateTimeFormatter.ISO_LOCAL_DATE)
        else LocalDateTime.of(date, java.time.LocalTime.ofSecondOfDay(secs.coerceIn(0, 86399))).format(DateTimeFormatter.ofPattern("yyyy-MM-dd HH:mm"))
    }

    /** "AB12" → 28. */
    fun colOf(ref: String): Int {
        var n = 0
        for (ch in ref) {
            if (ch !in 'A'..'Z' && ch !in 'a'..'z') break
            n = n * 26 + (ch.uppercaseChar() - 'A' + 1)
        }
        return n
    }

    fun colName(c: Int): String {
        var n = c
        val sb = StringBuilder()
        while (n > 0) {
            val r = (n - 1) % 26
            sb.insert(0, 'A' + r)
            n = (n - 1) / 26
        }
        return sb.toString()
    }

    // ================================================================== PowerPoint (.pptx)

    fun pptx(pkg: Xml.Package, pictures: Boolean = true): Result {
        val presPart = "ppt/presentation.xml"
        val pres = pkg.xml(presPart) ?: throw Unsupported("pptx")
        val rels = Xml.rels(pkg, presPart)
        val ids = kid(pres.documentElement, "sldIdLst")?.let { kids(it, "sldId") } ?: emptyList()
        val budget = longArrayOf(if (pictures) PICTURE_BUDGET else -1)
        val sb = StringBuilder()
        val text = StringBuilder()
        var missing = 0
        var n = 0
        for (sid in ids) {
            if (attr(sid, "show") == "0") continue
            val path = attr(sid, "id")?.let { rels[it] } ?: continue
            val slide = pkg.xml(path) ?: continue
            if (attr(slide.documentElement, "show") == "0") continue
            val tree = kid(slide.documentElement, "cSld")?.let { kid(it, "spTree") } ?: continue
            n++
            val srels = Xml.rels(pkg, path)
            sb.append("<section class=\"slide\" id=\"s").append(n).append("\"><div class=\"num\">").append(n).append("</div>")
            fun shapes(group: Element) {
                for (sp in kids(group)) when (local(sp)) {
                    "sp" -> {
                        val ph = all(sp, "ph").firstOrNull()?.let { attr(it, "type") }
                        val isTitle = ph == "title" || ph == "ctrTitle"
                        val body = kid(sp, "txBody") ?: continue
                        val paras = kids(body, "p")
                        val lines = paras.map { p ->
                            val lvl = kid(p, "pPr")?.let { attr(it, "lvl")?.toIntOrNull() } ?: 0
                            val bullet = kid(p, "pPr")?.let { kid(it, "buNone") } == null && !isTitle && ph != "subTitle"
                            Triple(lvl, bullet, slideRuns(p))
                        }.filter { it.third.isNotBlank() }
                        if (lines.isEmpty()) continue
                        if (isTitle) {
                            sb.append("<h2>").append(lines.joinToString("<br>") { it.third }).append("</h2>")
                        } else if (lines.size == 1 || lines.none { it.second }) {
                            lines.forEach { sb.append("<p>").append(it.third).append("</p>") }
                        } else {
                            sb.append("<ul>")
                            lines.forEach { sb.append("<li style=\"margin-left:").append(it.first * 1.2).append("em\">").append(it.third).append("</li>") }
                            sb.append("</ul>")
                        }
                        lines.forEach { text.append(it.third.replace(Regex("<[^>]+>"), "")).append('\n') }
                    }
                    "pic" -> {
                        val id = all(sp, "blip").firstOrNull()?.let { attr(it, "embed") } ?: continue
                        val p = srels[id] ?: continue
                        val data = Xml.picture(pkg, p, budget)
                        if (data != null) sb.append("<img src=\"").append(data).append("\" alt=\"\">") else missing++
                    }
                    "graphicFrame" -> all(sp, "tbl").forEach { tbl ->
                        sb.append("<div class=\"wide\"><table>")
                        for (tr in kids(tbl, "tr")) {
                            sb.append("<tr>")
                            for (tc in kids(tr, "tc")) {
                                sb.append("<td>").append(kid(tc, "txBody")?.let { b -> kids(b, "p").joinToString("<br>") { slideRuns(it) } } ?: "").append("</td>")
                            }
                            sb.append("</tr>")
                        }
                        sb.append("</table></div>")
                    }
                    "grpSp" -> shapes(sp)
                }
            }
            shapes(tree)
            // speaker notes, if any, folded underneath
            val notesPath = srels.values.firstOrNull { it.contains("notesSlide") }
            val notes = notesPath?.let { pkg.xml(it) }?.let { d ->
                all(d.documentElement, "sp").filter { s -> all(s, "ph").any { attr(it, "type") == "body" } }
                    .flatMap { s -> kid(s, "txBody")?.let { kids(it, "p") } ?: emptyList() }.map { slideRuns(it) }.filter { it.isNotBlank() }
            } ?: emptyList()
            if (notes.isNotEmpty()) sb.append("<details><summary>Notes</summary>").append(notes.joinToString("") { "<p>$it</p>" }).append("</details>")
            sb.append("</section>")
        }
        if (n == 0) throw Unsupported("pptx")
        return Result(sb.toString(), if (missing > 0) listOf("pictures:$missing") else emptyList(), (1..n).map { "Slide $it" }, text.toString())
    }

    private fun slideRuns(p: Element): String {
        val sb = StringBuilder()
        for (k in kids(p)) when (local(k)) {
            "r" -> {
                val t = esc(kid(k, "t")?.textContent ?: "")
                val pr = kid(k, "rPr")
                var s = t
                if (pr != null) {
                    if (attr(pr, "b") == "1") s = "<b>$s</b>"
                    if (attr(pr, "i") == "1") s = "<i>$s</i>"
                    if (attr(pr, "u").let { it != null && it != "none" }) s = "<u>$s</u>"
                }
                sb.append(s)
            }
            "br" -> sb.append("<br>")
            "fld" -> sb.append(esc(kid(k, "t")?.textContent ?: ""))
        }
        return sb.toString()
    }

    // ================================================================== OpenDocument (.odt, .ods, .odp)

    fun odf(pkg: Xml.Package, pictures: Boolean = true): Result {
        val doc = pkg.xml("content.xml") ?: throw Unsupported("odf")
        val body = kid(doc.documentElement, "body") ?: throw Unsupported("odf")
        val budget = longArrayOf(if (pictures) PICTURE_BUDGET else -1)
        val sb = StringBuilder()
        val text = StringBuilder()
        val notes = ArrayList<String>()
        val sections = ArrayList<String>()
        var missing = 0

        fun inlineOf(e: Node, out: StringBuilder) {
            var n = e.firstChild
            while (n != null) {
                if (n.nodeType == Node.TEXT_NODE) {
                    out.append(esc(n.nodeValue))
                    text.append(n.nodeValue)
                } else if (n is Element) when (local(n)) {
                    "s" -> {
                        val c = attr(n, "c")?.toIntOrNull()?.coerceIn(1, 50) ?: 1
                        repeat(c) { out.append(' ') }
                    }
                    "tab" -> out.append("&emsp;")
                    "line-break" -> out.append("<br>")
                    "a" -> {
                        val href = attr(n, "href")?.takeIf { it.startsWith("http://") || it.startsWith("https://") || it.startsWith("mailto:") }
                        if (href != null) out.append("<a href=\"").append(esc(href)).append("\">")
                        inlineOf(n, out)
                        if (href != null) out.append("</a>")
                    }
                    "frame" -> kid(n, "image")?.let { img ->
                        val href = attr(img, "href") ?: return@let
                        val data = Xml.picture(pkg, href, budget)
                        if (data != null) out.append("<img src=\"").append(data).append("\" alt=\"\">") else missing++
                    }
                    "note", "annotation", "soft-page-break", "bookmark", "bookmark-start", "bookmark-end" -> {}
                    else -> inlineOf(n, out)
                }
                n = n.nextSibling
            }
        }

        fun blocksOf(parent: Element) {
            for (e in kids(parent)) when (local(e)) {
                "h" -> {
                    val lvl = attr(e, "outline-level")?.toIntOrNull()?.coerceIn(1, 6) ?: 2
                    sb.append("<h$lvl>")
                    inlineOf(e, sb)
                    sb.append("</h$lvl>")
                    text.append('\n')
                }
                "p" -> {
                    val inner = StringBuilder()
                    inlineOf(e, inner)
                    sb.append(if (inner.isBlank()) "<p class=\"gap\"></p>" else "<p>$inner</p>")
                    text.append('\n')
                }
                "list" -> {
                    sb.append("<ul>")
                    for (li in kids(e)) if (local(li) == "list-item" || local(li) == "list-header") {
                        sb.append("<li>")
                        blocksOf(li)
                        sb.append("</li>")
                    }
                    sb.append("</ul>")
                }
                "table" -> {
                    val name = attr(e, "name")
                    val isSheet = local(parent) == "spreadsheet"
                    if (isSheet && name != null) {
                        sections.add(name)
                        sb.append("<h2 id=\"s").append(sections.size).append("\" class=\"sheet\">").append(esc(name)).append("</h2>")
                    }
                    odfTable(e, sb, isSheet, notes, name ?: "", ::inlineOf)
                }
                "section", "index-body", "table-of-content", "text", "spreadsheet", "presentation" -> blocksOf(e)
                "page" -> {
                    sections.add(attr(e, "name") ?: "Slide ${sections.size + 1}")
                    sb.append("<section class=\"slide\"><div class=\"num\">").append(sections.size).append("</div>")
                    for (frame in kids(e, "frame")) {
                        kid(frame, "text-box")?.let { blocksOf(it) }
                        kid(frame, "image")?.let { img ->
                            attr(img, "href")?.let { Xml.picture(pkg, it, budget) }?.let { sb.append("<img src=\"").append(it).append("\" alt=\"\">") }
                        }
                    }
                    sb.append("</section>")
                }
                "frame" -> {
                    val inner = StringBuilder()
                    inlineOf(e, inner)
                    sb.append(inner)
                }
            }
        }
        blocksOf(body)
        if (missing > 0) notes.add("pictures:$missing")
        return Result(sb.toString(), notes, sections, text.toString())
    }

    private fun odfTable(t: Element, sb: StringBuilder, isSheet: Boolean, notes: MutableList<String>, name: String, inlineOf: (Node, StringBuilder) -> Unit) {
        // spreadsheets pad every row out to the edge of the sheet with "repeated" empty cells; keep only what's used
        data class Row(val cells: List<String>)
        val rows = ArrayList<Row>()
        var cut = false
        fun rowsIn(parent: Element) {
            for (e in kids(parent)) when (local(e)) {
                "table-row" -> {
                    val rep = (attr(e, "number-rows-repeated")?.toIntOrNull() ?: 1).coerceAtLeast(1)
                    val cells = ArrayList<String>()
                    for (c in kids(e)) if (local(c) == "table-cell" || local(c) == "covered-table-cell") {
                        val crep = (attr(c, "number-columns-repeated")?.toIntOrNull() ?: 1).coerceAtLeast(1)
                        val inner = StringBuilder()
                        kids(c).filter { local(it) == "p" }.forEachIndexed { i, p ->
                            if (i > 0) inner.append("<br>")
                            inlineOf(p, inner)
                        }
                        val room = MAX_COLS - cells.size
                        // empty padding out to the sheet's edge isn't "cut short"; real content past the limit is
                        if (crep > room && inner.isNotBlank()) cut = true
                        repeat(crep.coerceAtMost(room).coerceAtLeast(0)) { cells.add(inner.toString()) }
                        if (cells.size >= MAX_COLS) break
                    }
                    while (cells.isNotEmpty() && cells.last().isBlank()) cells.removeAt(cells.size - 1)
                    val times = if (cells.isEmpty()) rep.coerceAtMost(1) else rep.coerceAtMost(MAX_ROWS)
                    repeat(times) { rows.add(Row(cells)) }
                    if (rows.size > MAX_ROWS) {
                        if (cells.isNotEmpty()) cut = true
                        return
                    }
                }
                "table-header-rows", "table-rows", "table-row-group" -> rowsIn(e)
            }
        }
        rowsIn(t)
        while (rows.isNotEmpty() && rows.last().cells.isEmpty()) rows.removeAt(rows.size - 1)
        if (cut) notes.add("cut:$name")
        val cols = rows.maxOfOrNull { it.cells.size } ?: 0
        if (cols == 0) {
            if (isSheet) sb.append("<p class=\"quiet\">(empty)</p>")
            return
        }
        sb.append("<div class=\"wide\"><table").append(if (isSheet) " class=\"grid\"" else "").append('>')
        if (isSheet) {
            sb.append("<tr><th></th>")
            for (c in 1..cols) sb.append("<th>").append(colName(c)).append("</th>")
            sb.append("</tr>")
        }
        rows.forEachIndexed { i, r ->
            sb.append("<tr>")
            if (isSheet) sb.append("<th>").append(i + 1).append("</th>")
            for (c in 0 until cols) sb.append("<td>").append(r.cells.getOrNull(c) ?: "").append("</td>")
            sb.append("</tr>")
        }
        sb.append("</table></div>")
    }

    // ================================================================== RTF

    /** Just the words and paragraphs of an RTF file (its formatting is left out). */
    fun rtf(src: String): Result {
        if (!src.trimStart().startsWith("{\\rtf")) throw Unsupported("rtf")
        val out = StringBuilder()
        var depth = 0
        val skipAt = ArrayList<Int>() // group depths whose text isn't shown (fonts, colours, pictures …)
        var i = 0
        var uc = 1
        var skipChars = 0
        while (i < src.length) {
            val ch = src[i]
            when {
                ch == '{' -> {
                    depth++
                    i++
                    // destinations like {\*\…} or {\fonttbl …} hold no text
                    val rest = src.substring(i, minOf(src.length, i + 14))
                    if (rest.startsWith("\\*") || Regex("^\\\\(fonttbl|colortbl|stylesheet|info|pict|object|header|footer|listtable|listoverridetable|rsidtbl|generator|themedata|colorschememapping|latentstyles|datastore|xmlnstbl|fldinst)").containsMatchIn(rest)) skipAt.add(depth)
                }
                ch == '}' -> {
                    if (skipAt.lastOrNull() == depth) skipAt.removeAt(skipAt.size - 1)
                    depth--
                    i++
                }
                ch == '\\' -> {
                    i++
                    if (i >= src.length) break
                    val c = src[i]
                    when {
                        c == '\\' || c == '{' || c == '}' -> { if (skipAt.isEmpty()) out.append(c); i++ }
                        c == '\'' -> {
                            val hex = src.substring(i + 1, minOf(src.length, i + 3))
                            if (skipChars > 0) skipChars-- else if (skipAt.isEmpty()) hex.toIntOrNull(16)?.let { out.append(String(byteArrayOf(it.toByte()), charset("windows-1252"))) }
                            i += 3
                        }
                        c == '~' -> { if (skipAt.isEmpty()) out.append(' '); i++ }
                        c == '\n' || c == '\r' -> { if (skipAt.isEmpty()) out.append('\n'); i++ }
                        c.isLetter() -> {
                            val start = i
                            while (i < src.length && src[i].isLetter()) i++
                            val word = src.substring(start, i)
                            val numStart = i
                            if (i < src.length && (src[i] == '-' || src[i].isDigit())) {
                                i++
                                while (i < src.length && src[i].isDigit()) i++
                            }
                            val num = src.substring(numStart, i).toIntOrNull()
                            if (i < src.length && src[i] == ' ') i++
                            if (skipAt.isEmpty()) when (word) {
                                "par", "line", "sect", "page" -> out.append('\n')
                                "tab", "cell" -> out.append('\t')
                                "row" -> out.append('\n')
                                "emdash" -> out.append('—')
                                "endash" -> out.append('–')
                                "bullet" -> out.append('•')
                                "lquote" -> out.append('‘')
                                "rquote" -> out.append('’')
                                "ldblquote" -> out.append('“')
                                "rdblquote" -> out.append('”')
                                "uc" -> uc = num ?: 1
                                "u" -> if (num != null) {
                                    out.append((if (num < 0) num + 65536 else num).toChar())
                                    skipChars = uc
                                }
                            }
                        }
                        else -> i++
                    }
                }
                ch == '\r' || ch == '\n' -> i++
                else -> {
                    if (skipChars > 0) skipChars-- else if (skipAt.isEmpty()) out.append(ch)
                    i++
                }
            }
        }
        val text = out.toString().replace(Regex("\n{3,}"), "\n\n").trim()
        val html = text.split('\n').joinToString("") { if (it.isBlank()) "<p class=\"gap\"></p>" else "<p>" + esc(it).replace("\t", "&emsp;") + "</p>" }
        return Result(html, emptyList(), text = text)
    }

    // ================================================================== CSV / TSV

    fun csv(src: String, sep: Char): Result {
        val rows = ArrayList<List<String>>()
        var row = ArrayList<String>()
        val cell = StringBuilder()
        var quoted = false
        var i = 0
        var cut = false
        while (i < src.length) {
            val ch = src[i]
            if (quoted) {
                if (ch == '"') {
                    if (i + 1 < src.length && src[i + 1] == '"') {
                        cell.append('"')
                        i++
                    } else quoted = false
                } else cell.append(ch)
            } else when (ch) {
                '"' -> if (cell.isEmpty()) quoted = true else cell.append(ch)
                sep -> {
                    row.add(cell.toString())
                    cell.setLength(0)
                }
                '\r' -> {}
                '\n' -> {
                    row.add(cell.toString())
                    cell.setLength(0)
                    rows.add(row)
                    row = ArrayList()
                    if (rows.size >= MAX_ROWS) {
                        cut = i + 1 < src.length
                        break
                    }
                }
                else -> cell.append(ch)
            }
            i++
        }
        if (!cut && (cell.isNotEmpty() || row.isNotEmpty())) {
            row.add(cell.toString())
            rows.add(row)
        }
        val cols = (rows.maxOfOrNull { it.size } ?: 0).coerceAtMost(MAX_COLS)
        val sb = StringBuilder("<div class=\"wide\"><table class=\"grid\">")
        val text = StringBuilder()
        rows.forEachIndexed { r, cells ->
            sb.append("<tr>")
            for (c in 0 until cols) {
                val v = cells.getOrNull(c) ?: ""
                val tag = if (r == 0) "th" else "td"
                sb.append('<').append(tag).append(if (r > 0 && v.matches(Regex("-?[0-9.,]+%?"))) " class=\"n\"" else "").append('>').append(esc(v)).append("</").append(tag).append('>')
                text.append(v).append('\t')
            }
            sb.append("</tr>")
            text.append('\n')
        }
        sb.append("</table></div>")
        return Result(sb.toString(), if (cut) listOf("cut:") else emptyList(), text = text.toString())
    }
}
