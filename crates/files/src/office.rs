//! The reading view's documents (0.20.4's `OfficeHtml`, `Epub` and `Xml`): Word (.docx), Excel (.xlsx), PowerPoint
//! (.pptx), OpenDocument (.odt, .ods, .odp), EPUB, RTF and CSV/TSV, read from their own XML into plain blocks the
//! screen lays out (headings, paragraphs, list items, tables, and a part's start: a sheet, a slide or a chapter).
//! Nothing in a document is ever run; pictures and styles are left out. The same blocks give search inside
//! documents its words ([`plain_text`]).
//!
//! Everything read from a file is capped ([`MAX_PART`] per piece inside the zip, [`MAX_BLOCKS`] in all, tables at
//! [`MAX_ROWS`] by [`MAX_COLUMNS`]), so a damaged or hostile file can't fill the phone's memory.

use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;

/// The most read from one piece inside a document's zip (64 MB).
pub const MAX_PART: u64 = 64 * 1024 * 1024;
/// The most blocks in one document.
pub const MAX_BLOCKS: usize = 50_000;
/// The most rows of one table.
pub const MAX_ROWS: usize = 5_000;
/// The most columns of one table.
pub const MAX_COLUMNS: usize = 64;

/// One block of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A heading, level 1 to 6.
    Heading(u8, String),
    /// A paragraph.
    Para(String),
    /// A list item.
    Item(String),
    /// A table's rows.
    Table(Vec<Vec<String>>),
    /// The start of a part: a sheet, a slide or a chapter, with its name.
    Part(String),
}

/// A document read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Doc {
    /// Its own title, when it has one (an e-book's).
    pub title: Option<String>,
    /// Its blocks, in order.
    pub blocks: Vec<Block>,
}

impl Doc {
    /// Where each part starts (the index of each [`Block::Part`]): an e-book's chapters, a workbook's sheets.
    pub fn parts(&self) -> Vec<(usize, String)> {
        self.blocks
            .iter()
            .enumerate()
            .filter_map(|(i, b)| match b {
                Block::Part(n) => Some((i, n.clone())),
                _ => None,
            })
            .collect()
    }

    fn push(&mut self, b: Block) {
        if self.blocks.len() >= MAX_BLOCKS {
            return;
        }
        match &b {
            Block::Para(t) | Block::Item(t) | Block::Heading(_, t) if t.trim().is_empty() => {}
            Block::Table(rows) if rows.is_empty() => {}
            _ => self.blocks.push(b),
        }
    }
}

/// Why a document couldn't be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Not the kind it says (not a zip, a piece missing, damaged XML).
    Damaged,
    /// Locked with a password.
    Locked,
    /// A kind the reading view doesn't read.
    NotThisKind,
}

impl Problem {
    /// In plain words.
    pub fn words(self) -> &'static str {
        match self {
            Problem::Damaged => "This document couldn't be read. It may be damaged.",
            Problem::Locked => {
                "This document is locked with a password, so it can't be shown here."
            }
            Problem::NotThisKind => "This kind of document can't be shown here.",
        }
    }
}

/// Reads a document by its extension (lower case, no dot).
pub fn read(ext: &str, bytes: &[u8]) -> Result<Doc, Problem> {
    match ext {
        "docx" | "docm" | "dotx" => docx(bytes),
        "xlsx" | "xlsm" => xlsx(bytes),
        "pptx" | "ppsx" => pptx(bytes),
        "odt" | "ods" | "odp" | "ott" => odf(bytes),
        "epub" => epub(bytes),
        "rtf" => Ok(rtf(bytes)),
        "csv" => Ok(csv(bytes, b',')),
        "tsv" | "tab" => Ok(csv(bytes, b'\t')),
        "htm" | "html" | "xhtml" => Ok(html(bytes)),
        _ => Err(Problem::NotThisKind),
    }
}

/// The words of a document, for search inside documents: every block's text, one line each.
pub fn plain_text(doc: &Doc) -> String {
    let mut out = String::new();
    if let Some(t) = &doc.title {
        out.push_str(t);
        out.push('\n');
    }
    for b in &doc.blocks {
        match b {
            Block::Heading(_, t) | Block::Para(t) | Block::Item(t) | Block::Part(t) => {
                out.push_str(t);
                out.push('\n');
            }
            Block::Table(rows) => {
                for r in rows {
                    out.push_str(&r.join(" "));
                    out.push('\n');
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------------------------------------- zip and XML

type Zip<'a> = zip::ZipArchive<Cursor<&'a [u8]>>;

fn open_zip(bytes: &[u8]) -> Result<Zip<'_>, Problem> {
    if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0]) {
        // an Office file locked with a password is an OLE file holding the encrypted package
        return Err(Problem::Locked);
    }
    zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| Problem::Damaged)
}

fn part(z: &mut Zip<'_>, name: &str) -> Option<Vec<u8>> {
    let f = z.by_name(name).ok()?;
    if f.encrypted() {
        return None;
    }
    let mut out = Vec::new();
    f.take(MAX_PART).read_to_end(&mut out).ok()?;
    Some(out)
}

fn names(z: &Zip<'_>) -> Vec<String> {
    z.file_names().flatten().map(|n| n.into_owned()).collect()
}

fn reader(xml: &[u8]) -> Reader<&[u8]> {
    let mut r = Reader::from_reader(xml);
    let c = r.config_mut();
    c.trim_text(false);
    c.check_end_names = false;
    r
}

fn local(e: &BytesStart<'_>) -> String {
    String::from_utf8_lossy(e.local_name().as_ref()).into_owned()
}

fn attr(e: &BytesStart<'_>, name: &str) -> Option<String> {
    e.attributes().flatten().find_map(|a| {
        (a.key.local_name().as_ref() == name.as_bytes())
            .then(|| entities(&String::from_utf8_lossy(&a.value)))
    })
}

/// Text with XML's and HTML's common entities read (an e-book's `&nbsp;` isn't XML's).
fn entities(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(rest.get(..at).unwrap_or(""));
        let after = rest.get(at + 1..).unwrap_or("");
        let end = after.find(';').filter(|&e| e <= 10);
        let Some(end) = end else {
            out.push('&');
            rest = after;
            continue;
        };
        let name = after.get(..end).unwrap_or("");
        let ch = match name {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "mdash" => Some('—'),
            "ndash" => Some('–'),
            "hellip" => Some('…'),
            "lsquo" => Some('‘'),
            "rsquo" => Some('’'),
            "ldquo" => Some('“'),
            "rdquo" => Some('”'),
            "copy" => Some('©'),
            _ => name
                .strip_prefix("#x")
                .or_else(|| name.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| name.strip_prefix('#').and_then(|d| d.parse::<u32>().ok()))
                .and_then(char::from_u32),
        };
        match ch {
            Some(c) => out.push(c),
            None => {
                out.push('&');
                out.push_str(name);
                out.push(';');
            }
        }
        rest = after.get(end + 1..).unwrap_or("");
    }
    out.push_str(rest);
    out
}

fn text_of(t: &[u8]) -> String {
    entities(&String::from_utf8_lossy(t))
}

fn tidy(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A1-style cell reference's column (A = 0).
fn column_of(r: &str) -> Option<usize> {
    let letters: String = r.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    let mut n = 0usize;
    for c in letters.chars() {
        n = n * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1);
    }
    Some(n - 1)
}

fn trim_table(mut rows: Vec<Vec<String>>) -> Vec<Vec<String>> {
    while rows
        .last()
        .is_some_and(|r| r.iter().all(|c| c.trim().is_empty()))
    {
        rows.pop();
    }
    let width = rows
        .iter()
        .map(|r| {
            r.iter()
                .rposition(|c| !c.trim().is_empty())
                .map_or(0, |p| p + 1)
        })
        .max()
        .unwrap_or(0);
    for r in &mut rows {
        r.truncate(width);
        while r.len() < width {
            r.push(String::new());
        }
    }
    rows
}

// ---------------------------------------------------------------------------------------------- Word

fn docx(bytes: &[u8]) -> Result<Doc, Problem> {
    let mut z = open_zip(bytes)?;
    let xml = part(&mut z, "word/document.xml").ok_or(Problem::Damaged)?;
    let mut doc = Doc::default();
    let mut r = reader(&xml);
    let mut buf = Vec::new();
    let mut para = String::new();
    let mut style: Option<String> = None;
    let mut listed = false;
    let mut in_text = false;
    // tables: rows of cells; a cell's paragraphs join with a space
    let mut table_depth = 0usize;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cell = String::new();
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match local(&e).as_str() {
                "p" => {
                    para.clear();
                    style = None;
                    listed = false;
                }
                "t" => in_text = true,
                "tbl" => {
                    table_depth += 1;
                    if table_depth == 1 {
                        rows.clear();
                    }
                }
                "tr" if table_depth == 1 => {
                    if rows.len() < MAX_ROWS {
                        rows.push(Vec::new());
                    }
                }
                "tc" if table_depth == 1 => cell.clear(),
                _ => {}
            },
            Ok(Event::Empty(e)) => match local(&e).as_str() {
                "pStyle" => style = attr(&e, "val"),
                "numPr" => listed = true,
                "tab" => para.push('\t'),
                "br" | "cr" => para.push('\n'),
                _ => {}
            },
            Ok(Event::Text(t)) if in_text => para.push_str(&text_of(&t)),
            Ok(Event::End(e)) => match String::from_utf8_lossy(e.local_name().as_ref()).as_ref() {
                "t" => in_text = false,
                "numPr" => listed = true,
                "p" => {
                    if table_depth > 0 {
                        if !cell.is_empty() && !para.is_empty() {
                            cell.push(' ');
                        }
                        cell.push_str(para.trim());
                    } else {
                        let text = para.trim().to_string();
                        doc.push(match heading_level(style.as_deref()) {
                            Some(l) => Block::Heading(l, tidy(&text)),
                            None if listed => Block::Item(text),
                            None => Block::Para(text),
                        });
                    }
                    para.clear();
                }
                "tc" if table_depth == 1 => {
                    if let Some(row) = rows.last_mut() {
                        if row.len() < MAX_COLUMNS {
                            row.push(cell.clone());
                        }
                    }
                }
                "tbl" => {
                    table_depth = table_depth.saturating_sub(1);
                    if table_depth == 0 {
                        doc.push(Block::Table(trim_table(std::mem::take(&mut rows))));
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) => break,
            Err(_) => return Err(Problem::Damaged),
            _ => {}
        }
        buf.clear();
    }
    Ok(doc)
}

/// A Word paragraph style's heading level ("Heading1" … "Heading6", "Title"; other languages' names too, as Word
/// keeps the style's id in English).
fn heading_level(style: Option<&str>) -> Option<u8> {
    let s = style?.to_ascii_lowercase().replace([' ', '-', '_'], "");
    if s == "title" {
        return Some(1);
    }
    let n = s
        .strip_prefix("heading")
        .or_else(|| s.strip_prefix("berschrift"))
        .or_else(|| s.strip_prefix("titre"))?;
    n.parse::<u8>().ok().filter(|l| (1..=6).contains(l))
}

// ---------------------------------------------------------------------------------------------- Excel

fn rels(z: &mut Zip<'_>, name: &str) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(xml) = part(z, name) else {
        return out;
    };
    let mut r = reader(&xml);
    let mut buf = Vec::new();
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Empty(e)) | Ok(Event::Start(e)) if local(&e) == "Relationship" => {
                if let (Some(id), Some(t)) = (attr(&e, "Id"), attr(&e, "Target")) {
                    out.insert(id, t);
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// A relationship's target, from the folder of the part that names it.
fn resolve(folder: &str, target: &str) -> String {
    if let Some(abs) = target.strip_prefix('/') {
        return abs.to_string();
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for p in target.split('/') {
        match p {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            _ => parts.push(p),
        }
    }
    parts.join("/")
}

fn shared_strings(z: &mut Zip<'_>) -> Vec<String> {
    let mut out = Vec::new();
    let Some(xml) = part(z, "xl/sharedStrings.xml") else {
        return out;
    };
    let mut r = reader(&xml);
    let mut buf = Vec::new();
    let mut cur = String::new();
    let mut in_t = false;
    let mut in_rph = false;
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match local(&e).as_str() {
                "si" => cur.clear(),
                "t" => in_t = true,
                "rPh" => in_rph = true,
                _ => {}
            },
            Ok(Event::Text(t)) if in_t && !in_rph => cur.push_str(&text_of(&t)),
            Ok(Event::End(e)) => match String::from_utf8_lossy(e.local_name().as_ref()).as_ref() {
                "si" => out.push(std::mem::take(&mut cur)),
                "t" => in_t = false,
                "rPh" => in_rph = false,
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

fn xlsx(bytes: &[u8]) -> Result<Doc, Problem> {
    let mut z = open_zip(bytes)?;
    let book = part(&mut z, "xl/workbook.xml").ok_or(Problem::Damaged)?;
    let links = rels(&mut z, "xl/_rels/workbook.xml.rels");
    let strings = shared_strings(&mut z);
    let mut sheets: Vec<(String, String)> = Vec::new();
    {
        let mut r = reader(&book);
        let mut buf = Vec::new();
        loop {
            match r.read_event_into(&mut buf) {
                Ok(Event::Empty(e)) | Ok(Event::Start(e)) if local(&e) == "sheet" => {
                    let name = attr(&e, "name").unwrap_or_default();
                    if let Some(t) = attr(&e, "id").and_then(|id| links.get(&id)) {
                        sheets.push((name, resolve("xl", t)));
                    }
                }
                Ok(Event::Eof) => break,
                Err(_) => return Err(Problem::Damaged),
                _ => {}
            }
            buf.clear();
        }
    }
    let mut doc = Doc::default();
    for (name, path) in sheets {
        let Some(xml) = part(&mut z, &path) else {
            continue;
        };
        doc.push(Block::Part(name));
        doc.push(Block::Table(trim_table(sheet_rows(&xml, &strings))));
    }
    Ok(doc)
}

fn sheet_rows(xml: &[u8], strings: &[String]) -> Vec<Vec<String>> {
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut r = reader(xml);
    let mut buf = Vec::new();
    let mut kind = String::new();
    let mut col = 0usize;
    let mut value = String::new();
    let mut in_value = false;
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => match local(&e).as_str() {
                "row" => {
                    if rows.len() >= MAX_ROWS {
                        break;
                    }
                    // a row's own number puts it in place (empty rows are left out of the file)
                    let n = attr(&e, "r")
                        .and_then(|n| n.parse::<usize>().ok())
                        .unwrap_or(rows.len() + 1);
                    while rows.len() + 1 < n && rows.len() < MAX_ROWS {
                        rows.push(Vec::new());
                    }
                    rows.push(Vec::new());
                    col = 0;
                }
                "c" => {
                    kind = attr(&e, "t").unwrap_or_default();
                    if let Some(c) = attr(&e, "r").and_then(|r| column_of(&r)) {
                        col = c;
                    }
                    value.clear();
                }
                "v" | "t" => in_value = true,
                _ => {}
            },
            Ok(Event::Empty(e)) if local(&e) == "c" => {
                if let Some(c) = attr(&e, "r").and_then(|r| column_of(&r)) {
                    col = c + 1;
                } else {
                    col += 1;
                }
            }
            Ok(Event::Text(t)) if in_value => value.push_str(&text_of(&t)),
            Ok(Event::End(e)) => match String::from_utf8_lossy(e.local_name().as_ref()).as_ref() {
                "v" | "t" => in_value = false,
                "c" => {
                    let shown = match kind.as_str() {
                        "s" => value
                            .trim()
                            .parse::<usize>()
                            .ok()
                            .and_then(|i| strings.get(i).cloned())
                            .unwrap_or_default(),
                        "b" => if value.trim() == "1" { "TRUE" } else { "FALSE" }.to_string(),
                        _ => value.clone(),
                    };
                    if col < MAX_COLUMNS {
                        if let Some(row) = rows.last_mut() {
                            while row.len() < col {
                                row.push(String::new());
                            }
                            row.push(shown);
                        }
                    }
                    col += 1;
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    rows
}

// ---------------------------------------------------------------------------------------------- PowerPoint

fn pptx(bytes: &[u8]) -> Result<Doc, Problem> {
    let mut z = open_zip(bytes)?;
    // the slides in the presentation's own order, else by their numbers
    let mut slides: Vec<String> = Vec::new();
    if let Some(pres) = part(&mut z, "ppt/presentation.xml") {
        let links = rels(&mut z, "ppt/_rels/presentation.xml.rels");
        let mut r = reader(&pres);
        let mut buf = Vec::new();
        loop {
            match r.read_event_into(&mut buf) {
                Ok(Event::Empty(e)) | Ok(Event::Start(e)) if local(&e) == "sldId" => {
                    if let Some(t) = attr(&e, "id").and_then(|id| links.get(&id)) {
                        slides.push(resolve("ppt", t));
                    }
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }
    if slides.is_empty() {
        let mut found: Vec<(u32, String)> = names(&z)
            .into_iter()
            .filter_map(|n| {
                let num = n
                    .strip_prefix("ppt/slides/slide")?
                    .strip_suffix(".xml")?
                    .parse::<u32>()
                    .ok()?;
                Some((num, n))
            })
            .collect();
        found.sort();
        slides = found.into_iter().map(|(_, n)| n).collect();
    }
    if slides.is_empty() {
        return Err(Problem::Damaged);
    }
    let mut doc = Doc::default();
    for (i, path) in slides.iter().enumerate() {
        let Some(xml) = part(&mut z, path) else {
            continue;
        };
        doc.push(Block::Part(format!("{}", i + 1)));
        let mut r = reader(&xml);
        let mut buf = Vec::new();
        let mut para = String::new();
        let mut in_t = false;
        let mut first = true;
        let mut title_shape = false;
        loop {
            match r.read_event_into(&mut buf) {
                Ok(Event::Start(e)) => match local(&e).as_str() {
                    "sp" => title_shape = false,
                    "t" => in_t = true,
                    "p" => para.clear(),
                    _ => {}
                },
                Ok(Event::Empty(e)) => match local(&e).as_str() {
                    "ph" => {
                        let t = attr(&e, "type").unwrap_or_default();
                        title_shape = t == "title" || t == "ctrTitle";
                    }
                    "br" => para.push('\n'),
                    _ => {}
                },
                Ok(Event::Text(t)) if in_t => para.push_str(&text_of(&t)),
                Ok(Event::End(e)) => {
                    match String::from_utf8_lossy(e.local_name().as_ref()).as_ref() {
                        "t" => in_t = false,
                        "p" => {
                            let text = para.trim().to_string();
                            if !text.is_empty() {
                                doc.push(if title_shape || first {
                                    Block::Heading(2, tidy(&text))
                                } else {
                                    Block::Para(text)
                                });
                                first = false;
                            }
                            para.clear();
                        }
                        _ => {}
                    }
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }
    Ok(doc)
}

// ---------------------------------------------------------------------------------------------- OpenDocument

fn odf(bytes: &[u8]) -> Result<Doc, Problem> {
    let mut z = open_zip(bytes)?;
    if let Some(m) = part(&mut z, "META-INF/manifest.xml") {
        if String::from_utf8_lossy(&m).contains("encryption-data") {
            return Err(Problem::Locked);
        }
    }
    let xml = part(&mut z, "content.xml").ok_or(Problem::Damaged)?;
    let mut doc = Doc::default();
    let mut r = reader(&xml);
    let mut buf = Vec::new();
    // what's open: h(level) / p / li, and the text gathered
    let mut stack: Vec<String> = Vec::new();
    let mut text = String::new();
    let mut level: u8 = 1;
    let mut list_depth = 0usize;
    let mut table_depth = 0usize;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut cell = String::new();
    let mut repeat_cols = 1usize;
    let mut repeat_rows = 1usize;
    let mut in_note = 0usize;
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let n = local(&e);
                match n.as_str() {
                    "h" => {
                        level = attr(&e, "outline-level")
                            .and_then(|l| l.parse::<u8>().ok())
                            .unwrap_or(1)
                            .clamp(1, 6);
                        text.clear();
                    }
                    "p" if stack.iter().all(|s| s != "p" && s != "h") => text.clear(),
                    "list" => list_depth += 1,
                    "note" | "annotation" => in_note += 1,
                    "page" => doc.push(Block::Part(
                        attr(&e, "name").unwrap_or_else(|| format!("{}", doc.parts().len() + 1)),
                    )),
                    "table" => {
                        table_depth += 1;
                        if table_depth == 1 {
                            rows.clear();
                            if let Some(name) = attr(&e, "name") {
                                if stack.iter().any(|s| s == "spreadsheet") {
                                    doc.push(Block::Part(name));
                                }
                            }
                        }
                    }
                    "table-row" if table_depth == 1 => {
                        repeat_rows = attr(&e, "number-rows-repeated")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(1)
                            .clamp(1, 100);
                        if rows.len() < MAX_ROWS {
                            rows.push(Vec::new());
                        }
                    }
                    "table-cell" if table_depth == 1 => {
                        cell.clear();
                        repeat_cols = attr(&e, "number-columns-repeated")
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(1)
                            .clamp(1, MAX_COLUMNS);
                    }
                    _ => {}
                }
                stack.push(n);
            }
            Ok(Event::Empty(e)) => match local(&e).as_str() {
                "s" => {
                    let c = attr(&e, "c")
                        .and_then(|c| c.parse::<usize>().ok())
                        .unwrap_or(1)
                        .min(100);
                    text.push_str(&" ".repeat(c));
                }
                "tab" => text.push('\t'),
                "line-break" => text.push('\n'),
                "table-cell" if table_depth == 1 => {
                    let n = attr(&e, "number-columns-repeated")
                        .and_then(|v| v.parse().ok())
                        .unwrap_or(1usize)
                        .clamp(1, MAX_COLUMNS);
                    if let Some(row) = rows.last_mut() {
                        for _ in 0..n {
                            if row.len() < MAX_COLUMNS {
                                row.push(String::new());
                            }
                        }
                    }
                }
                _ => {}
            },
            Ok(Event::Text(t)) if in_note == 0 => {
                if stack.iter().any(|s| s == "p" || s == "h") {
                    text.push_str(&text_of(&t));
                }
            }
            Ok(Event::End(_)) => {
                let n = stack.pop().unwrap_or_default();
                match n.as_str() {
                    "note" | "annotation" => in_note = in_note.saturating_sub(1),
                    "h" => {
                        if table_depth == 0 {
                            doc.push(Block::Heading(level, tidy(&text)));
                        }
                        text.clear();
                    }
                    "p" if stack.iter().all(|s| s != "p" && s != "h") => {
                        if table_depth > 0 {
                            if !cell.is_empty() && !text.trim().is_empty() {
                                cell.push(' ');
                            }
                            cell.push_str(text.trim());
                        } else if list_depth > 0 {
                            doc.push(Block::Item(text.trim().to_string()));
                        } else {
                            doc.push(Block::Para(text.trim().to_string()));
                        }
                        text.clear();
                    }
                    "list" => list_depth = list_depth.saturating_sub(1),
                    "table-cell" if table_depth == 1 => {
                        if let Some(row) = rows.last_mut() {
                            for _ in 0..repeat_cols {
                                if row.len() < MAX_COLUMNS {
                                    row.push(cell.clone());
                                }
                            }
                        }
                    }
                    "table-row" if table_depth == 1 => {
                        // repeated rows matter only when they hold something (a sheet's end repeats empty ones)
                        if let Some(last) = rows.last().cloned() {
                            if last.iter().any(|c| !c.trim().is_empty()) {
                                for _ in 1..repeat_rows {
                                    if rows.len() < MAX_ROWS {
                                        rows.push(last.clone());
                                    }
                                }
                            }
                        }
                    }
                    "table" => {
                        table_depth = table_depth.saturating_sub(1);
                        if table_depth == 0 {
                            doc.push(Block::Table(trim_table(std::mem::take(&mut rows))));
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return Err(Problem::Damaged),
            _ => {}
        }
        buf.clear();
    }
    Ok(doc)
}

// ---------------------------------------------------------------------------------------------- EPUB and HTML

fn epub(bytes: &[u8]) -> Result<Doc, Problem> {
    let mut z = open_zip(bytes)?;
    let container = part(&mut z, "META-INF/container.xml").ok_or(Problem::Damaged)?;
    let mut opf_path = None;
    {
        let mut r = reader(&container);
        let mut buf = Vec::new();
        loop {
            match r.read_event_into(&mut buf) {
                Ok(Event::Empty(e)) | Ok(Event::Start(e)) if local(&e) == "rootfile" => {
                    opf_path = attr(&e, "full-path");
                    break;
                }
                Ok(Event::Eof) | Err(_) => break,
                _ => {}
            }
            buf.clear();
        }
    }
    let opf_path = opf_path.ok_or(Problem::Damaged)?;
    let opf = part(&mut z, &opf_path).ok_or(Problem::Damaged)?;
    let folder = opf_path.rsplit_once('/').map_or("", |(f, _)| f).to_string();
    let mut manifest: HashMap<String, String> = HashMap::new();
    let mut spine: Vec<String> = Vec::new();
    let mut title = None;
    {
        let mut r = reader(&opf);
        let mut buf = Vec::new();
        let mut in_title = false;
        loop {
            match r.read_event_into(&mut buf) {
                Ok(Event::Start(e)) if local(&e) == "title" && title.is_none() => in_title = true,
                Ok(Event::Text(t)) if in_title => {
                    title = Some(tidy(&text_of(&t)));
                    in_title = false;
                }
                Ok(Event::Empty(e)) | Ok(Event::Start(e)) => match local(&e).as_str() {
                    "item" => {
                        if let (Some(id), Some(h)) = (attr(&e, "id"), attr(&e, "href")) {
                            manifest.insert(id, h);
                        }
                    }
                    "itemref" => {
                        if let Some(id) = attr(&e, "idref") {
                            spine.push(id);
                        }
                    }
                    _ => {}
                },
                Ok(Event::Eof) => break,
                Err(_) => return Err(Problem::Damaged),
                _ => {}
            }
            buf.clear();
        }
    }
    let mut doc = Doc {
        title: title.filter(|t| !t.is_empty()),
        blocks: Vec::new(),
    };
    for (i, id) in spine.iter().enumerate() {
        let Some(href) = manifest.get(id) else {
            continue;
        };
        let href = href.split('#').next().unwrap_or("");
        let path = resolve(&folder, &percent_decoded(href));
        let Some(xhtml) = part(&mut z, &path) else {
            continue;
        };
        let chapter = html(&xhtml);
        let name = chapter
            .blocks
            .iter()
            .find_map(|b| match b {
                Block::Heading(_, t) => Some(t.clone()),
                _ => None,
            })
            .unwrap_or_else(|| format!("{}", i + 1));
        doc.push(Block::Part(name));
        for b in chapter.blocks {
            doc.push(b);
        }
    }
    if doc.blocks.is_empty() {
        return Err(Problem::Damaged);
    }
    Ok(doc)
}

fn percent_decoded(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b.get(i).copied().unwrap_or(0);
        if c == b'%' {
            let h = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok());
            if let Some(h) = h {
                out.push(h);
                i += 3;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// A web page or an e-book's chapter as blocks: headings, paragraphs, list items and tables; scripts and styles left
/// out, nothing run.
pub fn html(bytes: &[u8]) -> Doc {
    let mut doc = Doc::default();
    let mut r = reader(bytes);
    let mut buf = Vec::new();
    let mut text = String::new();
    let mut skip = 0usize;
    let mut kind: Option<(String, u8)> = None;
    let mut table_depth = 0usize;
    let mut rows: Vec<Vec<String>> = Vec::new();
    let flush = |doc: &mut Doc, text: &mut String, kind: &Option<(String, u8)>| {
        let t = tidy(text);
        if !t.is_empty() {
            doc.push(match kind {
                Some((k, l)) if k == "h" => Block::Heading(*l, t),
                Some((k, _)) if k == "li" => Block::Item(t),
                _ => Block::Para(t),
            });
        }
        text.clear();
    };
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let n = local(&e).to_ascii_lowercase();
                match n.as_str() {
                    "script" | "style" | "head" | "svg" | "math" => skip += 1,
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" if table_depth == 0 => {
                        flush(&mut doc, &mut text, &kind);
                        let l = n.get(1..).and_then(|l| l.parse().ok()).unwrap_or(1);
                        kind = Some(("h".into(), l));
                    }
                    "p" | "div" | "blockquote" | "pre" | "section" if table_depth == 0 => {
                        flush(&mut doc, &mut text, &kind);
                        kind = None;
                    }
                    "li" if table_depth == 0 => {
                        flush(&mut doc, &mut text, &kind);
                        kind = Some(("li".into(), 0));
                    }
                    "table" => {
                        if table_depth == 0 {
                            flush(&mut doc, &mut text, &kind);
                            rows.clear();
                        }
                        table_depth += 1;
                    }
                    "tr" if table_depth == 1 && rows.len() < MAX_ROWS => rows.push(Vec::new()),
                    "td" | "th" if table_depth == 1 => text.clear(),
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let n = local(&e).to_ascii_lowercase();
                if n == "br" {
                    if table_depth > 0 {
                        text.push(' ');
                    } else {
                        flush(&mut doc, &mut text, &kind);
                    }
                }
            }
            Ok(Event::Text(t)) if skip == 0 => {
                text.push_str(&text_of(&t));
                text.push(' ');
            }
            Ok(Event::CData(t)) if skip == 0 => text.push_str(&String::from_utf8_lossy(&t)),
            Ok(Event::End(e)) => {
                let n = String::from_utf8_lossy(e.local_name().as_ref()).to_ascii_lowercase();
                match n.as_str() {
                    "script" | "style" | "head" | "svg" | "math" => skip = skip.saturating_sub(1),
                    "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "p" | "div" | "li" | "blockquote"
                    | "pre" | "section"
                        if table_depth == 0 =>
                    {
                        flush(&mut doc, &mut text, &kind);
                        kind = None;
                    }
                    "td" | "th" if table_depth == 1 => {
                        if let Some(row) = rows.last_mut() {
                            if row.len() < MAX_COLUMNS {
                                row.push(tidy(&text));
                            }
                        }
                        text.clear();
                    }
                    "table" => {
                        table_depth = table_depth.saturating_sub(1);
                        if table_depth == 0 {
                            doc.push(Block::Table(trim_table(std::mem::take(&mut rows))));
                            text.clear();
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    flush(&mut doc, &mut text, &kind);
    doc
}

// ---------------------------------------------------------------------------------------------- RTF and CSV

/// RTF's words: paragraphs at `\par`, its escapes read (`\'e9`, `舒?`), its tables of fonts, colours and
/// styles, pictures and hidden groups left out.
pub fn rtf(bytes: &[u8]) -> Doc {
    let s = String::from_utf8_lossy(bytes);
    let mut doc = Doc::default();
    let mut text = String::new();
    // each group: whether it's skipped
    let mut groups: Vec<bool> = vec![false];
    let mut skip_chars = 0usize;
    let mut chars = s.chars().peekable();
    let skipped = |g: &Vec<bool>| g.last().copied().unwrap_or(false);
    while let Some(c) = chars.next() {
        match c {
            '{' => {
                let parent = skipped(&groups);
                groups.push(parent);
            }
            '}' => {
                groups.pop();
                if groups.is_empty() {
                    groups.push(false);
                }
            }
            '\\' => {
                let Some(&n) = chars.peek() else { break };
                if n == '\'' {
                    chars.next();
                    let h: String = chars.by_ref().take(2).collect();
                    if let Ok(b) = u8::from_str_radix(&h, 16) {
                        if !skipped(&groups) && skip_chars == 0 {
                            // Windows-1252 for the common ones; Latin-1 otherwise
                            text.push(cp1252(b));
                        }
                        skip_chars = skip_chars.saturating_sub(1);
                    }
                    continue;
                }
                if !n.is_ascii_alphabetic() {
                    chars.next();
                    match n {
                        '*' => {
                            if let Some(g) = groups.last_mut() {
                                *g = true;
                            }
                        }
                        '~' => text.push(' '),
                        '\\' | '{' | '}' if !skipped(&groups) => text.push(n),
                        '\n' | '\r' if !skipped(&groups) => {
                            doc.push(Block::Para(text.trim().to_string()));
                            text.clear();
                        }
                        _ => {}
                    }
                    continue;
                }
                let mut word = String::new();
                while let Some(&a) = chars.peek() {
                    if a.is_ascii_alphabetic() {
                        word.push(a);
                        chars.next();
                    } else {
                        break;
                    }
                }
                let mut num = String::new();
                if chars.peek() == Some(&'-') {
                    num.push('-');
                    chars.next();
                }
                while let Some(&d) = chars.peek() {
                    if d.is_ascii_digit() {
                        num.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
                if chars.peek() == Some(&' ') {
                    chars.next();
                }
                match word.as_str() {
                    "fonttbl" | "colortbl" | "stylesheet" | "info" | "pict" | "header"
                    | "footer" | "object" | "listtable" | "listoverridetable" | "rsidtbl"
                    | "generator" | "themedata" | "datastore" | "latentstyles" => {
                        if let Some(g) = groups.last_mut() {
                            *g = true;
                        }
                    }
                    "par" | "line" | "row" if !skipped(&groups) => {
                        doc.push(Block::Para(text.trim().to_string()));
                        text.clear();
                    }
                    "tab" | "cell" if !skipped(&groups) => text.push(' '),
                    "u" if !skipped(&groups) => {
                        if let Ok(v) = num.parse::<i32>() {
                            let v = if v < 0 { v + 65536 } else { v };
                            if let Some(ch) = char::from_u32(v as u32) {
                                text.push(ch);
                            }
                            skip_chars = 1;
                        }
                    }
                    "emdash" if !skipped(&groups) => text.push('—'),
                    "endash" if !skipped(&groups) => text.push('–'),
                    "bullet" if !skipped(&groups) => text.push('•'),
                    "lquote" if !skipped(&groups) => text.push('‘'),
                    "rquote" if !skipped(&groups) => text.push('’'),
                    "ldblquote" if !skipped(&groups) => text.push('“'),
                    "rdblquote" if !skipped(&groups) => text.push('”'),
                    _ => {}
                }
            }
            '\r' | '\n' => {}
            _ => {
                if skip_chars > 0 {
                    skip_chars -= 1;
                } else if !skipped(&groups) {
                    text.push(c);
                }
            }
        }
    }
    doc.push(Block::Para(text.trim().to_string()));
    doc
}

fn cp1252(b: u8) -> char {
    const HIGH: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž',
        '\u{8f}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}',
        'ž', 'Ÿ',
    ];
    if (0x80..0xA0).contains(&b) {
        HIGH.get(usize::from(b - 0x80)).copied().unwrap_or('?')
    } else {
        char::from(b)
    }
}

/// A CSV (or tab-separated) file as one table.
pub fn csv(bytes: &[u8], sep: u8) -> Doc {
    let mut r = ::csv::ReaderBuilder::new()
        .delimiter(sep)
        .has_headers(false)
        .flexible(true)
        .from_reader(bytes);
    let mut rows = Vec::new();
    for rec in r.records().flatten() {
        if rows.len() >= MAX_ROWS {
            break;
        }
        rows.push(rec.iter().take(MAX_COLUMNS).map(str::to_string).collect());
    }
    let mut doc = Doc::default();
    doc.push(Block::Table(trim_table(rows)));
    doc
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use zip::write::SimpleFileOptions;

    fn zipped(files: &[(&str, &str)]) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut out);
            for (n, body) in files {
                z.start_file(*n, SimpleFileOptions::default()).unwrap();
                z.write_all(body.as_bytes()).unwrap();
            }
            z.finish().unwrap();
        }
        out.into_inner()
    }

    #[test]
    fn word() {
        let body = r#"<w:document xmlns:w="w"><w:body>
<w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Big news</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Hello </w:t></w:r><w:r><w:t>world &amp; all</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/></w:numPr></w:pPr><w:r><w:t>milk</w:t></w:r></w:p>
<w:tbl><w:tr><w:tc><w:p><w:r><w:t>a</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>b</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
</w:body></w:document>"#;
        let d = read("docx", &zipped(&[("word/document.xml", body)])).unwrap();
        assert_eq!(
            d.blocks,
            vec![
                Block::Heading(1, "Big news".into()),
                Block::Para("Hello world & all".into()),
                Block::Item("milk".into()),
                Block::Table(vec![vec!["a".into(), "b".into()]]),
            ]
        );
        assert!(plain_text(&d).contains("world & all"));
        assert_eq!(read("docx", b"not a zip"), Err(Problem::Damaged));
        assert_eq!(
            read("docx", &[0xD0, 0xCF, 0x11, 0xE0, 0, 0]),
            Err(Problem::Locked)
        );
    }

    #[test]
    fn excel() {
        let book = r#"<workbook><sheets><sheet name="Money" sheetId="1" r:id="rId1" xmlns:r="r"/></sheets></workbook>"#;
        let rels = r#"<Relationships><Relationship Id="rId1" Target="worksheets/sheet1.xml"/></Relationships>"#;
        let strings = r#"<sst><si><t>Rent</t></si><si><r><t>Fo</t></r><r><t>od</t></r></si></sst>"#;
        let sheet = r#"<worksheet><sheetData>
<row r="1"><c r="A1" t="s"><v>0</v></c><c r="C1"><v>950</v></c></row>
<row r="3"><c r="A3" t="s"><v>1</v></c><c r="B3" t="inlineStr"><is><t>weekly</t></is></c></row>
</sheetData></worksheet>"#;
        let d = read(
            "xlsx",
            &zipped(&[
                ("xl/workbook.xml", book),
                ("xl/_rels/workbook.xml.rels", rels),
                ("xl/sharedStrings.xml", strings),
                ("xl/worksheets/sheet1.xml", sheet),
            ]),
        )
        .unwrap();
        assert_eq!(d.parts(), vec![(0, "Money".to_string())]);
        assert_eq!(
            d.blocks.get(1),
            Some(&Block::Table(vec![
                vec!["Rent".into(), "".into(), "950".into()],
                vec!["".into(), "".into(), "".into()],
                vec!["Food".into(), "weekly".into(), "".into()],
            ]))
        );
        assert_eq!(column_of("AA12"), Some(26));
    }

    #[test]
    fn slides() {
        let s1 = r#"<p:sld><p:cSld><p:spTree><p:sp><p:nvSpPr><p:nvPr><p:ph type="title"/></p:nvPr></p:nvSpPr><p:txBody><a:p><a:r><a:t>Plan</a:t></a:r></a:p></p:txBody></p:sp>
<p:sp><p:txBody><a:p><a:r><a:t>Step one</a:t></a:r></a:p></p:txBody></p:sp></p:spTree></p:cSld></p:sld>"#;
        let s2 = r#"<p:sld><a:p><a:r><a:t>Two</a:t></a:r></a:p></p:sld>"#;
        let d = read(
            "pptx",
            &zipped(&[("ppt/slides/slide2.xml", s2), ("ppt/slides/slide1.xml", s1)]),
        )
        .unwrap();
        assert_eq!(
            d.blocks,
            vec![
                Block::Part("1".into()),
                Block::Heading(2, "Plan".into()),
                Block::Para("Step one".into()),
                Block::Part("2".into()),
                Block::Heading(2, "Two".into()),
            ]
        );
    }

    #[test]
    fn open_document() {
        let c = r#"<office:document-content><office:body><office:text>
<text:h text:outline-level="2">Shopping</text:h>
<text:p>Eggs<text:s text:c="2"/>and <text:span>bread</text:span><office:annotation><text:p>note</text:p></office:annotation></text:p>
<text:list><text:list-item><text:p>Milk</text:p></text:list-item></text:list>
<table:table table:name="T"><table:table-row><table:table-cell><text:p>x</text:p></table:table-cell><table:table-cell table:number-columns-repeated="2"><text:p>y</text:p></table:table-cell></table:table-row></table:table>
</office:text></office:body></office:document-content>"#;
        let d = read("odt", &zipped(&[("content.xml", c)])).unwrap();
        assert_eq!(
            d.blocks,
            vec![
                Block::Heading(2, "Shopping".into()),
                Block::Para("Eggs  and bread".into()),
                Block::Item("Milk".into()),
                Block::Table(vec![vec!["x".into(), "y".into(), "y".into()]]),
            ]
        );
        let locked = zipped(&[
            (
                "META-INF/manifest.xml",
                "<m><manifest:encryption-data/></m>",
            ),
            ("content.xml", c),
        ]);
        assert_eq!(read("odt", &locked), Err(Problem::Locked));
    }

    #[test]
    fn ebook() {
        let container = r#"<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>"#;
        let opf = r#"<package><metadata><dc:title>A Tale</dc:title></metadata><manifest>
<item id="c1" href="ch%201.xhtml"/><item id="c2" href="text/c2.xhtml"/></manifest>
<spine><itemref idref="c1"/><itemref idref="c2"/></spine></package>"#;
        let c1 = r#"<html><head><title>x</title><style>p{}</style></head><body><h1>One</h1><p>It was&nbsp;dark.</p><script>bad()</script></body></html>"#;
        let c2 = r#"<html><body><p>The end<br/>really</p><ul><li>a</li></ul></body></html>"#;
        let d = read(
            "epub",
            &zipped(&[
                ("META-INF/container.xml", container),
                ("OEBPS/book.opf", opf),
                ("OEBPS/ch 1.xhtml", c1),
                ("OEBPS/text/c2.xhtml", c2),
            ]),
        )
        .unwrap();
        assert_eq!(d.title.as_deref(), Some("A Tale"));
        assert_eq!(
            d.blocks,
            vec![
                Block::Part("One".into()),
                Block::Heading(1, "One".into()),
                Block::Para("It was dark.".into()),
                Block::Part("2".into()),
                Block::Para("The end".into()),
                Block::Para("really".into()),
                Block::Item("a".into()),
            ]
        );
        assert_eq!(d.parts().len(), 2);
    }

    #[test]
    fn rtf_and_csv() {
        let d = read(
            "rtf",
            br"{\rtf1\ansi{\fonttbl{\f0 Arial;}}{\*\generator x}Caf\'e9 \b bold\b0\par Next \u8212? line\par}",
        )
        .unwrap();
        assert_eq!(
            d.blocks,
            vec![
                Block::Para("Café bold".into()),
                Block::Para("Next — line".into())
            ]
        );
        let d = read("csv", b"name,qty\n\"Eggs, free range\",12\n").unwrap();
        assert_eq!(
            d.blocks,
            vec![Block::Table(vec![
                vec!["name".into(), "qty".into()],
                vec!["Eggs, free range".into(), "12".into()],
            ])]
        );
        assert_eq!(read("tsv", b"a\tb").unwrap().blocks.len(), 1);
        assert_eq!(read("exe", b""), Err(Problem::NotThisKind));
        assert_eq!(entities("&#x41;&#66;&bogus;"), "AB&bogus;");
    }
}
