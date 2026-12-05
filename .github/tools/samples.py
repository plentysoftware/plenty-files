#!/usr/bin/env python3
"""Makes one small, real file of every kind Plenty Files opens, for the walkthrough (files_walk.py).

Usage: samples.py <folder>
Office, OpenDocument and EPUB files are built from their XML; the PDF by hand; pictures and sound with the
standard library; video, 7z and tar with the tools on the CI runner when they're there.
"""
import io
import os
import shutil
import struct
import subprocess
import sys
import tarfile
import wave
import zipfile
import zlib

OUT = sys.argv[1]
os.makedirs(OUT, exist_ok=True)


def png(w=320, h=200, rgb=(46, 125, 80)):
    raw = b"".join(b"\x00" + bytes(rgb) * w for _ in range(h))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b"")


def zipped(name, parts):
    with zipfile.ZipFile(os.path.join(OUT, name), "w", zipfile.ZIP_DEFLATED) as z:
        for p, v in parts.items():
            z.writestr(p, v)


def pdf(name, lines):
    """A two-page PDF with real text (so Select text and Find have something to find)."""
    objs = []
    font = 3
    pages_kids = []
    content_objs = []
    for i, page_lines in enumerate(lines):
        y = 760
        ops = ["BT", "/F1 18 Tf"]
        for l in page_lines:
            ops.append(f"1 0 0 1 72 {y} Tm ({l}) Tj")
            y -= 28
        ops.append("ET")
        content_objs.append("\n".join(ops).encode())
    n_pages = len(lines)
    # 1 catalog, 2 pages, 3 font, then (page, content) pairs
    page_ids = [4 + 2 * i for i in range(n_pages)]
    objs.append(b"<< /Type /Catalog /Pages 2 0 R >>")
    objs.append(("<< /Type /Pages /Kids [" + " ".join(f"{p} 0 R" for p in page_ids) + f"] /Count {n_pages} >>").encode())
    objs.append(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>")
    for i in range(n_pages):
        objs.append(f"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 {font} 0 R >> >> /Contents {page_ids[i] + 1} 0 R >>".encode())
        c = content_objs[i]
        objs.append(b"<< /Length " + str(len(c)).encode() + b" >>\nstream\n" + c + b"\nendstream")
    out = io.BytesIO()
    out.write(b"%PDF-1.4\n")
    offsets = []
    for i, o in enumerate(objs, 1):
        offsets.append(out.tell())
        out.write(f"{i} 0 obj\n".encode() + o + b"\nendobj\n")
    xref = out.tell()
    out.write(f"xref\n0 {len(objs) + 1}\n0000000000 65535 f \n".encode())
    for off in offsets:
        out.write(f"{off:010d} 00000 n \n".encode())
    out.write(f"trailer\n<< /Size {len(objs) + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n".encode())
    open(os.path.join(OUT, name), "wb").write(out.getvalue())


W = ('xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" '
     'xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" '
     'xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" '
     'xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing"')


def main():
    pdf("Invoice.pdf", [["Invoice 2041", "Plenty Plumbing, Canberra", "Total due: $482.50", "Pay by 20 December"],
                        ["Page two", "Thank you for your business"]])
    zipped("Letter.docx", {
        "[Content_Types].xml": '<?xml version="1.0"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"/>',
        "word/document.xml": f'''<?xml version="1.0"?><w:document {W}><w:body>
<w:p><w:pPr><w:pStyle w:val="Title"/></w:pPr><w:r><w:t>Moving house checklist</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Things to sort before </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>moving day</w:t></w:r><w:r><w:t>.</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Book the truck</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Change the address on licences</w:t></w:r></w:p>
<w:p><w:r><w:drawing><wp:inline><a:graphic><a:graphicData><a:blip r:embed="rPic"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Room</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Boxes</w:t></w:r></w:p></w:tc></w:tr>
<w:tr><w:tc><w:p><w:r><w:t>Kitchen</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>12</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>''',
        "word/_rels/document.xml.rels": '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rPic" Type="x" Target="media/image1.png"/></Relationships>',
        "word/styles.xml": f'<?xml version="1.0"?><w:styles {W}><w:style w:styleId="Title"><w:name w:val="Title"/></w:style></w:styles>',
        "word/numbering.xml": f'<?xml version="1.0"?><w:numbering {W}><w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>',
        "word/media/image1.png": png(),
    })
    rows = "".join(f'<row r="{r}"><c r="A{r}" t="inlineStr"><is><t>{name}</t></is></c><c r="B{r}"><v>{amt}</v></c><c r="C{r}" s="1"><v>{46000 + r}</v></c></row>'
                   for r, (name, amt) in enumerate([("Rent", 1950), ("Power", 212.4), ("Internet", 89), ("Groceries", 640.75)], start=2))
    zipped("Budget.xlsx", {
        "xl/workbook.xml": '<?xml version="1.0"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="December" sheetId="1" r:id="rId1"/><sheet name="January" sheetId="2" r:id="rId2"/></sheets></workbook>',
        "xl/_rels/workbook.xml.rels": '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="x" Target="worksheets/sheet1.xml"/><Relationship Id="rId2" Type="x" Target="worksheets/sheet2.xml"/></Relationships>',
        "xl/styles.xml": '<?xml version="1.0"?><styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><cellXfs count="2"><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>',
        "xl/worksheets/sheet1.xml": f'<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Bill</t></is></c><c r="B1" t="inlineStr"><is><t>Amount</t></is></c><c r="C1" t="inlineStr"><is><t>Paid</t></is></c></row>{rows}</sheetData></worksheet>',
        "xl/worksheets/sheet2.xml": '<?xml version="1.0"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Next month</t></is></c></row></sheetData></worksheet>',
    })
    P = 'xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"'
    def slide(title, bullets):
        return (f'<?xml version="1.0"?><p:sld {P}><p:cSld><p:spTree>'
                f'<p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>{title}</a:t></a:r></a:p></p:txBody></p:sp>'
                f'<p:sp><p:nvSpPr><p:nvPr><p:ph type="body"/></p:nvPr></p:nvSpPr><p:txBody>{"".join(f"<a:p><a:r><a:t>{b}</a:t></a:r></a:p>" for b in bullets)}</p:txBody></p:sp>'
                '</p:spTree></p:cSld></p:sld>')
    zipped("Talk.pptx", {
        "ppt/presentation.xml": f'<?xml version="1.0"?><p:presentation {P}><p:sldIdLst><p:sldId id="256" r:id="rId1"/><p:sldId id="257" r:id="rId2"/></p:sldIdLst></p:presentation>',
        "ppt/_rels/presentation.xml.rels": '<?xml version="1.0"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="x" Target="slides/slide1.xml"/><Relationship Id="rId2" Type="x" Target="slides/slide2.xml"/></Relationships>',
        "ppt/slides/slide1.xml": slide("Plenty Apps", ["Free and open source", "Private by design"]),
        "ppt/slides/slide2.xml": slide("What's next", ["Plenty Files 0.4.0", "Search inside documents"]),
    })
    zipped("Notes.odt", {
        "mimetype": "application/vnd.oasis.opendocument.text",
        "content.xml": '<?xml version="1.0"?><office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:text><text:h text:outline-level="1">Garden notes</text:h><text:p>Water the tomatoes every morning.</text:p><text:list><text:list-item><text:p>Basil</text:p></text:list-item><text:list-item><text:p>Mint</text:p></text:list-item></text:list></office:text></office:body></office:document-content>',
    })
    zipped("Short story.epub", {
        "mimetype": "application/epub+zip",
        "META-INF/container.xml": '<?xml version="1.0"?><container xmlns="urn:oasis:names:tc:opendocument:xmlns:container"><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>',
        "OEBPS/content.opf": '<?xml version="1.0"?><package xmlns="http://www.idpf.org/2007/opf" xmlns:dc="http://purl.org/dc/elements/1.1/"><metadata><dc:title>The Long Drive North</dc:title><dc:creator>A. Writer</dc:creator></metadata><manifest><item id="nav" href="nav.xhtml" properties="nav" media-type="application/xhtml+xml"/><item id="c1" href="c1.xhtml" media-type="application/xhtml+xml"/><item id="c2" href="c2.xhtml" media-type="application/xhtml+xml"/></manifest><spine><itemref idref="c1"/><itemref idref="c2"/></spine></package>',
        "OEBPS/nav.xhtml": '<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><body><nav><ol><li><a href="c1.xhtml">Leaving Melbourne</a></li><li><a href="c2.xhtml">Arriving in Canberra</a></li></ol></nav></body></html>',
        "OEBPS/c1.xhtml": '<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Leaving Melbourne</h1>' + "".join("<p>The road went on and on through the night, past paddocks and small towns.</p>" for _ in range(25)) + '</body></html>',
        "OEBPS/c2.xhtml": '<?xml version="1.0"?><html xmlns="http://www.w3.org/1999/xhtml"><body><h1>Arriving in Canberra</h1><p>The heat met them at the door.</p></body></html>',
    })
    open(os.path.join(OUT, "Readme.md"), "w").write("# Plenty Files\n\nA **file manager** for the Plenty family.\n\n- Clean\n- Browse\n- Scan\n- Share\n\n| Tab | What it does |\n|---|---|\n| Clean | Frees space |\n| Scan | Makes PDFs |\n\n<script>alert(1)</script>\n")
    open(os.path.join(OUT, "Contacts.csv"), "w").write('Name,Phone,Suburb\n"Smith, Jo",0400 000 000,Canberra\nSam,0411 111 111,Kirwan\n')
    open(os.path.join(OUT, "Notes.txt"), "w").write("Shopping: milk, bread, eggs.\nRemember the bins go out on Tuesday.\n")
    open(os.path.join(OUT, "Photo.png"), "wb").write(png(1200, 800, (200, 140, 60)))
    # a page to scan: dark desk, white paper with some lines on it
    w, h = 900, 1200
    rows_ = []
    for y in range(h):
        row = bytearray()
        for x in range(w):
            on_paper = 150 < x < 750 and 150 < y < 1050
            line = on_paper and 250 < y < 950 and (y // 40) % 2 == 0 and (y % 40) < 6 and 200 < x < 700
            c = (25, 25, 30) if not on_paper else ((40, 40, 40) if line else (245, 245, 240))
            row += bytes(c)
        rows_.append(b"\x00" + bytes(row))
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d) & 0xFFFFFFFF)
    open(os.path.join(OUT, "Page photo.png"), "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + chunk(b"IDAT", zlib.compress(b"".join(rows_))) + chunk(b"IEND", b""))
    with wave.open(os.path.join(OUT, "Voice note.wav"), "w") as wv:
        wv.setnchannels(1)
        wv.setsampwidth(2)
        wv.setframerate(8000)
        wv.writeframes(b"\x00\x00" * 8000 * 3)
    if shutil.which("ffmpeg"):
        subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc=duration=3:size=640x360:rate=24", "-pix_fmt", "yuv420p", os.path.join(OUT, "Clip.mp4")])
    # archives: tar.gz always, 7z when the runner has it
    with tarfile.open(os.path.join(OUT, "Backup.tar.gz"), "w:gz") as t:
        for n in ("Notes.txt", "Readme.md", "Photo.png"):
            t.add(os.path.join(OUT, n), arcname="Backup/" + n)
    if shutil.which("7z"):
        subprocess.run(["7z", "a", "-bso0", "-bsp0", os.path.join(OUT, "Photos.7z"), os.path.join(OUT, "Photo.png"), os.path.join(OUT, "Notes.txt")])
    zipped("Old letters.zip", {"letters/one.txt": "Dear Sam", "letters/two.txt": "Dear Jo"})
    open(os.path.join(OUT, "Meeting.ics"), "w").write("BEGIN:VCALENDAR\nVERSION:2.0\nBEGIN:VEVENT\nUID:1@plenty\nDTSTART:20261220T090000Z\nSUMMARY:Meeting\nEND:VEVENT\nEND:VCALENDAR\n")
    print("\n".join(sorted(os.listdir(OUT))))


main()
