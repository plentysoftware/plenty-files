package org.plentysoftware.files

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.plentysoftware.files.office.Epub
import org.plentysoftware.files.office.OfficeHtml
import org.plentysoftware.files.office.Xml
import org.plentysoftware.files.security.ZipPaths
import java.io.File
import java.nio.file.Files
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** Builds small real Office, OpenDocument and EPUB files and checks what the reading view makes of them. */
class OfficeTest {
    private val dir = Files.createTempDirectory("office").toFile()

    private fun zip(name: String, parts: Map<String, Any>): File {
        val f = File(dir, name)
        ZipOutputStream(f.outputStream()).use { z ->
            for ((p, v) in parts) {
                z.putNextEntry(ZipEntry(p))
                z.write(if (v is ByteArray) v else v.toString().toByteArray())
                z.closeEntry()
            }
        }
        return f
    }

    private val png = byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3)

    private val W = "xmlns:w=\"http://schemas.openxmlformats.org/wordprocessingml/2006/main\" " +
        "xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\" " +
        "xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" " +
        "xmlns:wp=\"http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing\""

    @Test fun word() {
        val f = zip("a.docx", mapOf(
            "word/document.xml" to """<?xml version="1.0"?><w:document $W><w:body>
                <w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Big title</w:t></w:r></w:p>
                <w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Bold</w:t></w:r><w:r><w:t xml:space="preserve"> and &lt;plain&gt;</w:t></w:r></w:p>
                <w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>First</w:t></w:r></w:p>
                <w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Second</w:t></w:r></w:p>
                <w:p><w:hyperlink r:id="rLink"><w:r><w:t>site</w:t></w:r></w:hyperlink><w:hyperlink r:id="rBad"><w:r><w:t>bad</w:t></w:r></w:hyperlink></w:p>
                <w:p><w:r><w:drawing><wp:inline><a:graphic><a:graphicData><a:blip r:embed="rPic"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
                <w:tbl><w:tr><w:tc><w:p><w:r><w:t>A1</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B1</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
                </w:body></w:document>""",
            "word/_rels/document.xml.rels" to """<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
                <Relationship Id="rLink" Type="x" Target="https://example.org/a" TargetMode="External"/>
                <Relationship Id="rBad" Type="x" Target="javascript:alert(1)" TargetMode="External"/>
                <Relationship Id="rPic" Type="x" Target="media/image1.png"/></Relationships>""",
            "word/styles.xml" to """<?xml version="1.0"?><w:styles $W><w:style w:styleId="Heading1"><w:name w:val="heading 1"/></w:style></w:styles>""",
            "word/numbering.xml" to """<?xml version="1.0"?><w:numbering $W><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>""",
            "word/media/image1.png" to png,
        ))
        val r = OfficeHtml.convert(f, "docx")
        assertTrue(r.html, r.html.contains("<h1>Big title</h1>"))
        assertTrue(r.html.contains("<b>Bold</b> and &lt;plain&gt;"))
        assertTrue(r.html, r.html.contains("<ol><li>First</li><li>Second</li></ol>"))
        assertTrue(r.html.contains("<a href=\"https://example.org/a\">site</a>"))
        assertFalse("a javascript: link never becomes a link", r.html.contains("javascript"))
        assertTrue(r.html.contains("src=\"data:image/png;base64,"))
        assertTrue(r.html.contains("<td><p>A1</p></td><td><p>B1</p></td>"))
        assertTrue(r.text.contains("Big title") && r.text.contains("B1"))
    }

    @Test fun excel() {
        val f = zip("b.xlsx", mapOf(
            "xl/workbook.xml" to """<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
                <sheets><sheet name="Budget" sheetId="1" r:id="rId1"/><sheet name="Secret" sheetId="2" state="hidden" r:id="rId2"/></sheets></workbook>""",
            "xl/_rels/workbook.xml.rels" to """<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
                <Relationship Id="rId1" Type="x" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="x" Target="worksheets/sheet2.xml"/></Relationships>""",
            "xl/sharedStrings.xml" to """<?xml version="1.0"?><sst xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><si><t>Rent</t></si><si><r><t>Food </t></r><r><t>&amp; drink</t></r></si></sst>""",
            "xl/styles.xml" to """<?xml version="1.0"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>""",
            "xl/worksheets/sheet1.xml" to """<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>
                <row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1"><v>1250.5</v></c></row>
                <row r="2"><c r="A2" t="s"><v>1</v></c><c r="B2" s="1"><v>46000</v></c><c r="C2" t="b"><v>1</v></c></row>
                </sheetData></worksheet>""",
            "xl/worksheets/sheet2.xml" to """<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>hidden</t></is></c></row></sheetData></worksheet>""",
        ))
        val r = OfficeHtml.convert(f, "xlsx")
        assertEquals(listOf("Budget"), r.sections)
        assertTrue(r.html.contains("Rent"))
        assertTrue(r.html.contains("Food &amp; drink"))
        assertTrue("a gap at B1 stays a gap", r.html.contains("<td>Rent</td><td></td><td class=\"n\">1250.5</td>"))
        assertTrue("dates show as dates", r.html.contains("2025-12-09"))
        assertTrue(r.html.contains("TRUE"))
        assertFalse("hidden sheets stay hidden", r.html.contains("hidden"))
    }

    @Test fun excelHelpers() {
        assertEquals(1, OfficeHtml.colOf("A1"))
        assertEquals(28, OfficeHtml.colOf("AB7"))
        assertEquals("AB", OfficeHtml.colName(28))
        assertEquals("Z", OfficeHtml.colName(26))
        assertEquals("1900-01-01", OfficeHtml.excelDate(1.0, false))
        assertEquals("1900-03-01", OfficeHtml.excelDate(61.0, false))
        assertEquals("2024-01-01 12:00", OfficeHtml.excelDate(45292.5, false))
        assertEquals("3", OfficeHtml.number(3.0))
        assertEquals("0.1", OfficeHtml.number(0.1))
    }

    @Test fun powerPoint() {
        val P = "xmlns:p=\"http://schemas.openxmlformats.org/presentationml/2006/main\" xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\""
        fun slide(title: String, bullets: List<String>) = """<?xml version="1.0"?><p:sld $P><p:cSld><p:spTree>
            <p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>$title</a:t></a:r></a:p></p:txBody></p:sp>
            <p:sp><p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr><p:txBody>${bullets.joinToString("") { "<a:p><a:r><a:t>$it</a:t></a:r></a:p>" }}</p:txBody></p:sp>
            </p:spTree></p:cSld></p:sld>"""
        val f = zip("c.pptx", mapOf(
            "ppt/presentation.xml" to """<?xml version="1.0"?><p:presentation $P><p:sldIdLst><p:sldId id="256" r:id="rId2"/><p:sldId id="257" r:id="rId1"/></p:sldIdLst></p:presentation>""",
            "ppt/_rels/presentation.xml.rels" to """<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
                <Relationship Id="rId1" Type="x" Target="slides/slide1.xml"/><Relationship Id="rId2" Type="x" Target="slides/slide2.xml"/></Relationships>""",
            "ppt/slides/slide1.xml" to slide("Second", listOf("x")),
            "ppt/slides/slide2.xml" to slide("First", listOf("one", "two")),
        ))
        val r = OfficeHtml.convert(f, "pptx")
        assertEquals(2, r.sections.size)
        // slides come in the presentation's order, not the files' names
        assertTrue(r.html.indexOf("First") < r.html.indexOf("Second"))
        assertTrue(r.html.contains("<h2>First</h2>"))
        assertTrue(r.html.contains("<li"))
    }

    @Test fun openDocument() {
        val f = zip("d.ods", mapOf(
            "content.xml" to """<?xml version="1.0"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0">
                <office:body><office:spreadsheet><table:table table:name="Jobs">
                <table:table-row><table:table-cell><text:p>Mow</text:p></table:table-cell><table:table-cell table:number-columns-repeated="16384"/></table:table-row>
                <table:table-row table:number-rows-repeated="1048570"><table:table-cell table:number-columns-repeated="16384"/></table:table-row>
                </table:table></office:spreadsheet></office:body></office:document-content>""",
        ))
        val r = OfficeHtml.convert(f, "ods")
        assertEquals(listOf("Jobs"), r.sections)
        assertTrue(r.html.contains("Mow"))
        // a million padded empty rows don't become a million table rows
        assertTrue(r.html.length < 2000)
    }

    @Test fun rtfAndCsv() {
        val src = "{\\rtf1\\ansi{\\fonttbl{\\f0 Arial;}}{\\colortbl;\\red0\\green0\\blue0;}\\f0 Hello \\b world\\b0\\par Caf\\'e9 \\u8364?\\par}"
        val r = OfficeHtml.rtf(src)
        assertTrue(r.text, r.text.contains("Hello world"))
        assertTrue(r.text, r.text.contains("Café €"))
        assertFalse(r.text.contains("Arial"))
        val c = OfficeHtml.csv("name,amount\n\"Smith, J\",12\n\"say \"\"hi\"\"\",3", ',')
        assertTrue(c.html.contains("<td>Smith, J</td>"))
        assertTrue(c.html.contains("say &quot;hi&quot;"))
        assertTrue(c.html.contains("<th>name</th>"))
    }

    @Test fun outsideEntitiesAreNotRead() {
        val secret = File(dir, "secret.txt").apply { writeText("TOPSECRET") }
        val f = zip("e.docx", mapOf(
            "word/document.xml" to """<?xml version="1.0"?><!DOCTYPE d [<!ENTITY x SYSTEM "file://${secret.absolutePath}">]><w:document $W><w:body><w:p><w:r><w:t>&x;</w:t></w:r></w:p></w:body></w:document>""",
        ))
        val html = try {
            OfficeHtml.convert(f, "docx").html
        } catch (_: Exception) {
            ""
        }
        assertFalse(html.contains("TOPSECRET"))
    }

    @Test fun bigPartsAreRefused() {
        val big = ByteArray((Xml.MAX_PART + 10).toInt())
        val f = zip("f.docx", mapOf("word/document.xml" to big))
        try {
            OfficeHtml.convert(f, "docx")
            throw AssertionError("should have refused")
        } catch (_: Xml.TooBig) {
        }
    }

    @Test fun relativePaths() {
        assertEquals("word/media/a.png", Xml.resolve("word/document.xml", "media/a.png"))
        assertEquals("ppt/media/a.png", Xml.resolve("ppt/slides/slide1.xml", "../media/a.png"))
        assertEquals("a.png", Xml.resolve("word/document.xml", "../../../a.png"))
        assertEquals("x/y.png", Xml.resolve("word/document.xml", "/x/y.png"))
    }

    @Test fun epub() {
        val f = zip("g.epub", mapOf(
            "mimetype" to "application/epub+zip",
            "META-INF/container.xml" to """<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>""",
            "OEBPS/content.opf" to """<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="http://purl.org/dc/elements/1.1/"><metadata><dc:title>My Book</dc:title><dc:creator>Sam</dc:creator></metadata>
                <manifest><item id="nav" href="nav.xhtml" properties="nav" media-type="application/xhtml+xml"/><item id="c1" href="text/one.xhtml" media-type="application/xhtml+xml"/><item id="c2" href="text/two.xhtml" media-type="application/xhtml+xml"/><item id="i" href="img/p.png" media-type="image/png"/></manifest>
                <spine><itemref idref="c1"/><itemref idref="c2"/></spine></package>""",
            "OEBPS/nav.xhtml" to """<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><body><nav><ol><li><a href="text/one.xhtml">Beginning</a></li><li><a href="text/two.xhtml">End</a></li></ol></nav></body></html>""",
            "OEBPS/text/one.xhtml" to """<?xml version="1.0"?><!DOCTYPE html><html xmlns="http://www.w3.org/1999/xhtml"><head><script>bad()</script></head><body>
                <h1 onclick="bad()">One</h1><p>Hello <a href="two.xhtml#end">next</a> <a href="javascript:bad()">x</a></p><img src="../img/p.png" onerror="bad()"/><script>bad()</script><iframe src="https://evil"/></body></html>""",
            "OEBPS/text/two.xhtml" to """<html xmlns="http://www.w3.org/1999/xhtml"><body><p id="end">Two</p></body></html>""",
            "OEBPS/img/p.png" to png,
        ))
        Epub.open(f).use { b ->
            assertEquals("My Book", b.title)
            assertEquals(listOf("Beginning", "End"), b.chapters.map { it.title })
            val one = b.chapter(0)
            assertTrue(one, one.contains("<h1>One</h1>"))
            assertTrue(one.contains("href=\"${Epub.LINK}1#end\""))
            assertTrue(one.contains("data:image/png;base64,"))
            assertFalse("no scripts, handlers, frames or javascript: links", one.contains("bad()") || one.contains("onclick") || one.contains("iframe") || one.contains("javascript"))
            assertTrue(b.chapter(1).contains("<p id=\"end\">Two</p>"))
        }
    }

    @Test fun archivePathsStayInside() {
        val dest = File(dir, "out").apply { mkdirs() }
        assertNotNull(ZipPaths.target(dest, "a/b.txt"))
        assertEquals(File(dest, "c.txt").path, ZipPaths.target(dest, "./c.txt")!!.path)
        assertNull(ZipPaths.target(dest, "../evil.txt"))
        assertNull(ZipPaths.target(dest, "a/../../evil.txt"))
        assertNull(ZipPaths.target(dest, "..\\evil.txt"))
        assertNull(ZipPaths.target(dest, ""))
        assertNull(ZipPaths.target(dest, "a\u0000b"))
        // a leading slash is taken as inside the folder, never as the phone's root
        assertTrue(ZipPaths.target(dest, "/etc/passwd")!!.path.startsWith(dest.path))
    }
}
