//! Marking up a PDF, as Plenty Files 0.20.4 did with PDFBox (`app/src/main/kotlin/…/pdf/PdfDoc.kt`), in Rust with
//! `lopdf` (MIT, pure Rust): drawing, highlighting, typing and signing on a page ([`draw_marks`]), filling in its
//! form and locking the answers in ([`fields`], [`fill`]), a password on it and off it again ([`protect`],
//! [`unlock`]), a smaller copy made from its pages drawn as pictures ([`from_pictures`]), and signatures drawn with a
//! finger ([`signature`]). Every change reads the PDF's bytes and gives new ones, so the file you started with is
//! never half-written; the app chooses where things are kept. Pages are drawn as pictures by Android's own renderer
//! (the shell), never here.
//!
//! Positions on a page are fractions (0 to 1) of the page as it's shown (turned the way the PDF says), from its top
//! left; sizes and line widths are fractions of the shown page's width, as 0.20.4's marks were, so a mark lands in
//! the same place whatever size the page is shown at.
//!
//! Typed words are written in Helvetica (which every PDF reader has, so nothing is carried) when Helvetica's Western
//! European letters have them all; otherwise in the phone's own font (Roboto, as 0.20.4), carried in the PDF once
//! and used again by later changes. Without the phone's font such letters print as `?`, as 0.20.4's did.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lopdf::encryption::crypt_filters::{Aes256CryptFilter, CryptFilter};
use lopdf::{
    dictionary, Dictionary, Document, EncryptionState, EncryptionVersion, LoadOptions, Object,
    ObjectId, Permissions, Stream, StringFormat,
};
use plenty_ui::picture::Picture;

/// What went wrong, as one of Files' words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// It isn't a PDF this can read.
    Unreadable,
    /// It needs a password to open.
    Locked,
    /// The password given isn't the one it was locked with.
    WrongPassword,
    /// The PDF hasn't that page.
    NoSuchPage,
    /// The PDF has no boxes to fill in.
    NoForm,
    /// The new PDF couldn't be made.
    Unwritable,
}

impl Problem {
    /// The word's key in Files' words (0.20.4's strings).
    pub fn key(self) -> &'static str {
        match self {
            Problem::Unreadable => "pdf_cant_open",
            Problem::Locked => "pdf_locked_body",
            Problem::WrongPassword => "pdf_wrong_password",
            Problem::NoForm => "pdf_no_form",
            Problem::NoSuchPage | Problem::Unwritable => "pdf_change_failed",
        }
    }
}

/// The shortest password 0.20.4 took.
pub const SHORTEST_PASSWORD: usize = 4;

/// The fonts on the phone typed words may be written in, the first one there (0.20.4's list, newest Android first).
pub const PHONE_FONTS: [&str; 4] = [
    "/system/fonts/Roboto-Regular.ttf",
    "/system/fonts/RobotoStatic-Regular.ttf",
    "/system/fonts/NotoSans-Regular.ttf",
    "/system/fonts/DroidSans.ttf",
];

/// The phone's font for typed words (the first of [`PHONE_FONTS`] that can be read).
pub fn phone_font() -> Option<Vec<u8>> {
    PHONE_FONTS
        .iter()
        .find_map(|p| std::fs::read(p).ok().filter(|b| !b.is_empty()))
}

// ---------------------------------------------------------------- reading and writing

fn open(pdf: &[u8]) -> Result<Document, Problem> {
    let mut doc = Document::load_mem(pdf).map_err(|_| Problem::Unreadable)?;
    if doc.encryption_state.is_some() {
        // opened without a password (only an owner's password was set): written out unlocked, as PDFBox did
        doc.encryption_state = None;
        doc.trailer.remove(b"Encrypt");
    } else if doc.is_encrypted() {
        return Err(Problem::Locked);
    }
    Ok(doc)
}

fn save(mut doc: Document) -> Result<Vec<u8>, Problem> {
    let mut out = Vec::new();
    doc.save_to(&mut out).map_err(|_| Problem::Unwritable)?;
    Ok(out)
}

/// Whether the PDF needs a password to open (0.20.4's Locked PDF).
pub fn needs_password(pdf: &[u8]) -> bool {
    matches!(open(pdf), Err(Problem::Locked))
}

/// The PDF opened with its password and written out unlocked (the working copy); [`Problem::WrongPassword`] when
/// it isn't the password.
pub fn unlock(pdf: &[u8], password: &str) -> Result<Vec<u8>, Problem> {
    let mut doc = match Document::load_mem_with_options(pdf, LoadOptions::with_password(password)) {
        Ok(d) => d,
        Err(lopdf::Error::InvalidPassword) => return Err(Problem::WrongPassword),
        Err(_) => return Err(Problem::Unreadable),
    };
    if doc.encryption_state.is_none() && doc.is_encrypted() {
        return Err(Problem::WrongPassword);
    }
    doc.encryption_state = None;
    doc.trailer.remove(b"Encrypt");
    save(doc)
}

/// The PDF locked with `password` (AES-256, as 0.20.4: the same password to open it and to change it, everything
/// allowed once it's open).
pub fn protect(pdf: &[u8], password: &str) -> Result<Vec<u8>, Problem> {
    use ring::rand::SecureRandom;
    let mut doc = open(pdf)?;
    let rng = ring::rand::SystemRandom::new();
    let mut key = [0u8; 32];
    rng.fill(&mut key).map_err(|_| Problem::Unwritable)?;
    if doc.trailer.get(b"ID").is_err() {
        let mut id = [0u8; 16];
        rng.fill(&mut id).map_err(|_| Problem::Unwritable)?;
        doc.trailer.set(
            "ID",
            Object::Array(vec![
                Object::String(id.to_vec(), StringFormat::Hexadecimal),
                Object::String(id.to_vec(), StringFormat::Hexadecimal),
            ]),
        );
    }
    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let filters = BTreeMap::from([(b"StdCF".to_vec(), filter)]);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: filters,
        file_encryption_key: &key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    })
    .map_err(|_| Problem::Unwritable)?;
    doc.encrypt(&state).map_err(|_| Problem::Unwritable)?;
    save(doc)
}

// ---------------------------------------------------------------- pages

fn resolve<'a>(doc: &'a Document, o: &'a Object) -> &'a Object {
    match o {
        Object::Reference(id) => doc.get_object(*id).unwrap_or(o),
        _ => o,
    }
}

/// A page's own value for `key`, or the nearest page tree node's above it (PDF 1.7, 7.7.3.4).
fn inherited(doc: &Document, page: ObjectId, key: &[u8]) -> Option<Object> {
    let mut at = Some(page);
    for _ in 0..64 {
        let d = doc.get_dictionary(at?).ok()?;
        if let Ok(v) = d.get(key) {
            return Some(v.clone());
        }
        at = d.get(b"Parent").and_then(Object::as_reference).ok();
    }
    None
}

fn numbers(doc: &Document, o: &Object) -> Vec<f32> {
    match resolve(doc, o) {
        Object::Array(a) => a
            .iter()
            .filter_map(|v| resolve(doc, v).as_float().ok())
            .collect(),
        _ => Vec::new(),
    }
}

/// A rectangle as [left, bottom, right, top].
fn rect(doc: &Document, o: &Object) -> Option<[f32; 4]> {
    match numbers(doc, o).as_slice() {
        [a, b, c, d] => Some([a.min(*c), b.min(*d), a.max(*c), b.max(*d)]),
        _ => None,
    }
}

/// The page as it's shown: its box, and how far it's turned.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    left: f32,
    bottom: f32,
    w: f32,
    h: f32,
    turn: i64,
}

impl Frame {
    fn of(doc: &Document, page: ObjectId) -> Frame {
        let [x0, y0, x1, y1] = inherited(doc, page, b"CropBox")
            .and_then(|o| rect(doc, &o))
            .or_else(|| inherited(doc, page, b"MediaBox").and_then(|o| rect(doc, &o)))
            .unwrap_or([0.0, 0.0, 612.0, 792.0]);
        let turn = match inherited(doc, page, b"Rotate").map(|o| resolve(doc, &o).clone()) {
            Some(Object::Integer(n)) => n,
            Some(Object::Real(r)) => r as i64,
            _ => 0,
        };
        Frame {
            left: x0,
            bottom: y0,
            w: (x1 - x0).max(1.0),
            h: (y1 - y0).max(1.0),
            turn: turn.rem_euclid(360) / 90 * 90,
        }
    }

    /// Wide and high as shown, in points.
    fn shown(&self) -> (f32, f32) {
        if self.turn % 180 == 0 {
            (self.w, self.h)
        } else {
            (self.h, self.w)
        }
    }

    /// A point as shown (points from the top left) in the PDF's own space.
    fn map(&self, dx: f32, dy: f32) -> (f32, f32) {
        let (x, y) = match self.turn {
            90 => (dy, dx),
            180 => (self.w - dx, dy),
            270 => (self.w - dy, self.h - dx),
            _ => (dx, self.h - dy),
        };
        (x + self.left, y + self.bottom)
    }

    /// How far things drawn upright as shown are turned in the PDF's own space (anticlockwise).
    fn angle(&self) -> f32 {
        (self.turn as f32).to_radians()
    }
}

fn page_id(doc: &Document, index: usize) -> Result<ObjectId, Problem> {
    doc.get_pages()
        .values()
        .nth(index)
        .copied()
        .ok_or(Problem::NoSuchPage)
}

/// Every page's size as it's shown (turned the way the PDF says), in points.
pub fn shown_sizes(pdf: &[u8]) -> Result<Vec<(f32, f32)>, Problem> {
    let doc = open(pdf)?;
    Ok(doc
        .get_pages()
        .values()
        .map(|id| Frame::of(&doc, *id).shown())
        .collect())
}

// ---------------------------------------------------------------- what a page uses

/// A name not yet in `d`: `stem` with the first number free.
fn free_name(d: &Dictionary, stem: &str) -> String {
    (1..10_000)
        .map(|n| format!("{stem}{n}"))
        .find(|n| !d.has(n.as_bytes()))
        .unwrap_or_else(|| stem.to_string())
}

/// A copy of what the page uses (its own, or what it takes from above), so nothing another page shares is changed.
fn own_resources(doc: &Document, page: ObjectId) -> Dictionary {
    match inherited(doc, page, b"Resources") {
        Some(Object::Reference(id)) => doc.get_dictionary(id).cloned().unwrap_or_default(),
        Some(Object::Dictionary(d)) => d,
        _ => Dictionary::new(),
    }
}

/// Puts `value` among `res`'s `kind` (Font, XObject, ExtGState) under a free name, and gives the name.
fn add_resource(
    doc: &Document,
    res: &mut Dictionary,
    kind: &str,
    stem: &str,
    value: Object,
) -> String {
    let mut sub = match res.get(kind.as_bytes()) {
        Ok(Object::Reference(id)) => doc.get_dictionary(*id).cloned().unwrap_or_default(),
        Ok(Object::Dictionary(d)) => d.clone(),
        _ => Dictionary::new(),
    };
    let name = free_name(&sub, stem);
    sub.set(name.clone(), value);
    res.set(kind, Object::Dictionary(sub));
    name
}

/// Draws `content` over the page: what was there is kept in its own `q … Q`, so nothing it left behind (a turned or
/// moved drawing space) moves what's added.
fn add_content(
    doc: &mut Document,
    page: ObjectId,
    content: Vec<u8>,
    res: Dictionary,
) -> Result<(), Problem> {
    let old = doc
        .get_dictionary(page)
        .ok()
        .and_then(|d| d.get(b"Contents").ok().cloned());
    let mut list: Vec<Object> = Vec::new();
    match old {
        Some(Object::Reference(id)) => match doc.get_object(id) {
            Ok(Object::Array(a)) => list.extend(a.iter().cloned()),
            Ok(_) => list.push(Object::Reference(id)),
            Err(_) => {}
        },
        Some(Object::Array(a)) => list.extend(a),
        _ => {}
    }
    let before = doc.add_object(Stream::new(Dictionary::new(), b"q\n".to_vec()));
    let after = doc.add_object(Stream::new(Dictionary::new(), b"\nQ\n".to_vec()));
    let mut mine = Stream::new(Dictionary::new(), content);
    let _ = mine.compress();
    let mine = doc.add_object(mine);
    let mut all = vec![Object::Reference(before)];
    all.extend(list);
    all.push(Object::Reference(after));
    all.push(Object::Reference(mine));
    let d = doc
        .get_dictionary_mut(page)
        .map_err(|_| Problem::Unreadable)?;
    d.set("Contents", Object::Array(all));
    d.set("Resources", Object::Dictionary(res));
    Ok(())
}

/// A number as a PDF writes it.
fn num(v: f32) -> String {
    if !v.is_finite() {
        return "0".into();
    }
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" || s == "-0" {
        "0".into()
    } else {
        s.to_string()
    }
}

fn rgb(colour: u32) -> String {
    let c = |shift: u32| num(((colour >> shift) & 0xFF) as f32 / 255.0);
    format!("{} {} {}", c(16), c(8), c(0))
}

fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2 + 2);
    s.push('<');
    for b in bytes {
        s.push_str(&format!("{b:02X}"));
    }
    s.push('>');
    s
}

// ---------------------------------------------------------------- typed words

/// The name the phone's font is carried under, so a later change finds it and uses it again.
const CARRIED: &[u8] = b"PlentyFilesSans";

/// Whether Helvetica's Western European letters have every letter of `text`.
pub fn western(text: &str) -> bool {
    text.chars()
        .all(|c| c == '?' || c == '\n' || plenty_pdf::win_ansi(c) != b'?')
}

/// The font typed words are written in.
enum Font<'f> {
    Helvetica,
    Carried(ObjectId, Box<ttf_parser::Face<'f>>),
}

impl Font<'_> {
    /// The words as the font's codes, as a PDF string.
    fn encode(&self, text: &str) -> String {
        match self {
            Font::Helvetica => hex(&text.chars().map(plenty_pdf::win_ansi).collect::<Vec<_>>()),
            Font::Carried(_, face) => hex(&text
                .chars()
                .flat_map(|c| face.glyph_index(c).map_or(0, |g| g.0).to_be_bytes())
                .collect::<Vec<_>>()),
        }
    }

    /// How wide the words are at `size` points.
    fn width(&self, text: &str, size: f32) -> f32 {
        match self {
            Font::Helvetica => plenty_pdf::text_width(text, size, false),
            Font::Carried(_, face) => {
                let units: f32 = text
                    .chars()
                    .map(|c| {
                        face.glyph_index(c)
                            .and_then(|g| face.glyph_hor_advance(g))
                            .map_or(0.0, f32::from)
                    })
                    .sum();
                units * size / f32::from(face.units_per_em().max(1))
            }
        }
    }

    fn object(&self) -> Object {
        match self {
            Font::Helvetica => Object::Dictionary(dictionary! {
                "Type" => "Font",
                "Subtype" => "Type1",
                "BaseFont" => "Helvetica",
                "Encoding" => "WinAnsiEncoding",
            }),
            Font::Carried(id, _) => Object::Reference(*id),
        }
    }
}

/// The font for these words: Helvetica when it has them all, else the phone's (carried once), else Helvetica.
fn font_for<'f>(doc: &mut Document, words: &[&str], phone: Option<&'f [u8]>) -> Font<'f> {
    if words.iter().copied().all(western) {
        return Font::Helvetica;
    }
    let Some(data) = phone else {
        return Font::Helvetica;
    };
    let Ok(face) = ttf_parser::Face::parse(data, 0) else {
        return Font::Helvetica;
    };
    match carried(doc, &face, data) {
        Some(id) => Font::Carried(id, Box::new(face)),
        None => Font::Helvetica,
    }
}

fn is_name(d: &Dictionary, key: &[u8], name: &[u8]) -> bool {
    d.get(key).and_then(Object::as_name).ok() == Some(name)
}

/// The phone's font in the PDF: the one an earlier change carried, else carried now (the whole font, every glyph's
/// width, and the letters each glyph is, so the words can be found and copied).
fn carried(doc: &mut Document, face: &ttf_parser::Face, data: &[u8]) -> Option<ObjectId> {
    let had = doc.objects.iter().find_map(|(id, o)| match o {
        Object::Dictionary(d)
            if is_name(d, b"Subtype", b"Type0") && is_name(d, b"BaseFont", CARRIED) =>
        {
            Some(*id)
        }
        _ => None,
    });
    if had.is_some() {
        return had;
    }
    let upem = f32::from(face.units_per_em().max(1));
    let k = |v: f32| (v * 1000.0 / upem).round() as i64;
    let widths: Vec<Object> = (0..face.number_of_glyphs())
        .map(|g| {
            Object::Integer(
                face.glyph_hor_advance(ttf_parser::GlyphId(g))
                    .map_or(0, |a| k(f32::from(a))),
            )
        })
        .collect();
    let bb = face.global_bounding_box();
    let mut file = Stream::new(
        dictionary! { "Length1" => i64::try_from(data.len()).unwrap_or(0) },
        data.to_vec(),
    );
    let _ = file.compress();
    let file = doc.add_object(file);
    let descriptor = doc.add_object(dictionary! {
        "Type" => "FontDescriptor",
        "FontName" => Object::Name(CARRIED.to_vec()),
        "Flags" => 32,
        "FontBBox" => vec![
            Object::Integer(k(f32::from(bb.x_min))),
            Object::Integer(k(f32::from(bb.y_min))),
            Object::Integer(k(f32::from(bb.x_max))),
            Object::Integer(k(f32::from(bb.y_max))),
        ],
        "ItalicAngle" => 0,
        "Ascent" => k(f32::from(face.ascender())),
        "Descent" => k(f32::from(face.descender())),
        "CapHeight" => k(f32::from(face.ascender())),
        "StemV" => 80,
        "FontFile2" => file,
    });
    let cid = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "CIDFontType2",
        "BaseFont" => Object::Name(CARRIED.to_vec()),
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::string_literal("Adobe"),
            "Ordering" => Object::string_literal("Identity"),
            "Supplement" => 0,
        },
        "FontDescriptor" => descriptor,
        "DW" => 1000,
        "W" => vec![Object::Integer(0), Object::Array(widths)],
        "CIDToGIDMap" => "Identity",
    });
    let mut cmap = Stream::new(Dictionary::new(), to_unicode(face));
    let _ = cmap.compress();
    let cmap = doc.add_object(cmap);
    Some(doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type0",
        "BaseFont" => Object::Name(CARRIED.to_vec()),
        "Encoding" => "Identity-H",
        "DescendantFonts" => vec![Object::Reference(cid)],
        "ToUnicode" => cmap,
    }))
}

/// Which letters each glyph is (a ToUnicode map), for finding and copying the words.
fn to_unicode(face: &ttf_parser::Face) -> Vec<u8> {
    let mut letters: BTreeMap<u16, u32> = BTreeMap::new();
    if let Some(cmap) = face.tables().cmap {
        for sub in cmap.subtables {
            if !sub.is_unicode() {
                continue;
            }
            sub.codepoints(|cp| {
                if let Some(g) = sub.glyph_index(cp) {
                    letters.entry(g.0).or_insert(cp);
                }
            });
        }
    }
    let mut s = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let pairs: Vec<(u16, u32)> = letters.into_iter().filter(|(g, _)| *g != 0).collect();
    for chunk in pairs.chunks(100) {
        s.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (g, cp) in chunk {
            let text: String = char::from_u32(*cp)
                .map(|c| {
                    let mut units = [0u16; 2];
                    c.encode_utf16(&mut units)
                        .iter()
                        .map(|u| format!("{u:04X}"))
                        .collect()
                })
                .unwrap_or_default();
            if !text.is_empty() {
                s.push_str(&format!("<{g:04X}> <{text}>\n"));
            }
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s.into_bytes()
}

// ---------------------------------------------------------------- marks

/// Something drawn on a page (0.20.4's marks). See the module's note on positions.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// A line drawn with a finger.
    Ink {
        /// The points, in order.
        points: Vec<(f32, f32)>,
        /// Its colour, `0xRRGGBB`.
        colour: u32,
        /// How thick, as a fraction of the page's width.
        width: f32,
    },
    /// A see-through box over words.
    Highlight {
        /// Its left edge.
        left: f32,
        /// Its top edge.
        top: f32,
        /// Its right edge.
        right: f32,
        /// Its bottom edge.
        bottom: f32,
        /// Its colour, `0xRRGGBB`.
        colour: u32,
    },
    /// Words typed onto the page, a line each.
    Text {
        /// The left of the first line.
        x: f32,
        /// The top of the first line.
        y: f32,
        /// The words (`\n` between lines).
        text: String,
        /// The letters' size, as a fraction of the page's width.
        size: f32,
        /// Their colour, `0xRRGGBB`.
        colour: u32,
    },
    /// A picture (a signature), see-through where it is.
    Picture {
        /// Its left.
        x: f32,
        /// Its top.
        y: f32,
        /// How wide, as a fraction of the page's width (its height keeps the picture's shape).
        w: f32,
        /// The picture.
        picture: Picture,
    },
}

/// How high a picture mark is, as a fraction of the page's width (0.20.4's `h`).
pub fn picture_height(w: f32, picture: &Picture) -> f32 {
    w * picture.height as f32 / picture.width.max(1) as f32
}

/// A picture's see-through image in the PDF: its colours and, beside them, how see-through each pixel is.
fn image_object(doc: &mut Document, p: &Picture) -> ObjectId {
    let n = p.pixels.len();
    let (mut colours, mut alpha) = (Vec::with_capacity(n * 3), Vec::with_capacity(n));
    for px in &p.pixels {
        let [a, r, g, b] = px.to_be_bytes();
        colours.extend_from_slice(&[r, g, b]);
        alpha.push(a);
    }
    let size = |kind: &str| {
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => i64::from(p.width),
            "Height" => i64::from(p.height),
            "ColorSpace" => kind,
            "BitsPerComponent" => 8,
        }
    };
    let mut mask = Stream::new(size("DeviceGray"), alpha);
    let _ = mask.compress();
    let mask = doc.add_object(mask);
    let mut d = size("DeviceRGB");
    d.set("SMask", mask);
    let mut img = Stream::new(d, colours);
    let _ = img.compress();
    doc.add_object(img)
}

/// Draws `marks` onto page `index` (from 0). `font` is the phone's font, for words Helvetica hasn't the letters for.
pub fn draw_marks(
    pdf: &[u8],
    index: usize,
    marks: &[Mark],
    font: Option<&[u8]>,
) -> Result<Vec<u8>, Problem> {
    let mut doc = open(pdf)?;
    let page = page_id(&doc, index)?;
    let f = Frame::of(&doc, page);
    let (sw, sh) = f.shown();
    let mut res = own_resources(&doc, page);
    let words: Vec<&str> = marks
        .iter()
        .filter_map(|m| match m {
            Mark::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    let font = (!words.is_empty()).then(|| font_for(&mut doc, &words, font));
    let font_name = font
        .as_ref()
        .map(|ft| add_resource(&doc, &mut res, "Font", "PlentyF", ft.object()));
    let mut c = String::new();
    let (cos, sin) = (f.angle().cos(), f.angle().sin());
    for m in marks {
        match m {
            Mark::Ink {
                points,
                colour,
                width,
            } => {
                if points.is_empty() {
                    continue;
                }
                c.push_str(&format!(
                    "q {} RG {} w 1 J 1 j\n",
                    rgb(*colour),
                    num(width * sw)
                ));
                for (i, (px, py)) in points.iter().enumerate() {
                    let (x, y) = f.map(px * sw, py * sh);
                    c.push_str(&format!(
                        "{} {} {}\n",
                        num(x),
                        num(y),
                        if i == 0 { "m" } else { "l" }
                    ));
                }
                if points.len() == 1 {
                    if let Some((px, py)) = points.first() {
                        let (x, y) = f.map(px * sw + 0.01, py * sh);
                        c.push_str(&format!("{} {} l\n", num(x), num(y)));
                    }
                }
                c.push_str("S Q\n");
            }
            Mark::Highlight {
                left,
                top,
                right,
                bottom,
                colour,
            } => {
                let gs = add_resource(
                    &doc,
                    &mut res,
                    "ExtGState",
                    "PlentyGS",
                    Object::Dictionary(dictionary! {
                        "Type" => "ExtGState",
                        "ca" => 0.4,
                        "BM" => "Multiply",
                    }),
                );
                let (x1, y1) = f.map(left * sw, top * sh);
                let (x2, y2) = f.map(right * sw, bottom * sh);
                c.push_str(&format!(
                    "q /{gs} gs {} rg {} {} {} {} re f Q\n",
                    rgb(*colour),
                    num(x1.min(x2)),
                    num(y1.min(y2)),
                    num((x2 - x1).abs()),
                    num((y2 - y1).abs())
                ));
            }
            Mark::Text {
                x,
                y,
                text,
                size,
                colour,
            } => {
                let (Some(ft), Some(name)) = (font.as_ref(), font_name.as_ref()) else {
                    continue;
                };
                let pt = size * sw;
                c.push_str(&format!("q {} rg\n", rgb(*colour)));
                for (i, line) in text.split('\n').enumerate() {
                    // the line's baseline, measured down from the top of the words
                    let (bx, by) = f.map(x * sw, y * sh + pt * (0.85 + i as f32 * 1.2));
                    c.push_str(&format!(
                        "BT /{name} {} Tf {} {} {} {} {} {} Tm {} Tj ET\n",
                        num(pt),
                        num(cos),
                        num(sin),
                        num(-sin),
                        num(cos),
                        num(bx),
                        num(by),
                        ft.encode(line)
                    ));
                }
                c.push_str("Q\n");
            }
            Mark::Picture { x, y, w, picture } => {
                if picture.width == 0 || picture.height == 0 {
                    continue;
                }
                let img = image_object(&mut doc, picture);
                let im = add_resource(&doc, &mut res, "XObject", "PlentyIm", img.into());
                let pw = w * sw;
                let ph = picture_height(*w, picture) * sw;
                // the picture's bottom left as shown
                let (bx, by) = f.map(x * sw, y * sh + ph);
                c.push_str(&format!(
                    "q {} {} {} {} {} {} cm /{im} Do Q\n",
                    num(pw * cos),
                    num(pw * sin),
                    num(-ph * sin),
                    num(ph * cos),
                    num(bx),
                    num(by)
                ));
            }
        }
    }
    add_content(&mut doc, page, c.into_bytes(), res)?;
    save(doc)
}

// ---------------------------------------------------------------- signatures

/// How thick a signature's line is, as a fraction of the pad's width (0.20.4's 3.2 dp on a phone's pad).
pub const SIGNATURE_PEN: f32 = 0.01;

/// A signature's ink: black, or 0.20.4's blue.
pub const INK_BLUE: u32 = 0x1A3A8A;

/// A signature drawn on the pad, as a picture: `strokes` are runs of points (fractions of the pad's width and
/// height), `aspect` the pad's height over its width, drawn `wide` pixels across the whole pad in `ink`
/// (`0xRRGGBB`), trimmed to the ink with a little room, see-through around it (0.20.4's pad, drawn at twice the
/// screen's size so it stays sharp when printed). None when nothing was drawn.
pub fn signature(strokes: &[Vec<(f32, f32)>], aspect: f32, ink: u32, wide: u32) -> Option<Picture> {
    let (pw, ph) = (wide.max(16) as f32, wide.max(16) as f32 * aspect.max(0.05));
    let r = SIGNATURE_PEN * pw / 2.0;
    let pts: Vec<Vec<(f32, f32)>> = strokes
        .iter()
        .filter(|s| !s.is_empty())
        .map(|s| s.iter().map(|(x, y)| (x * pw, y * ph)).collect())
        .collect();
    let all = pts.iter().flatten();
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (x, y) in all {
        x0 = x0.min(*x);
        y0 = y0.min(*y);
        x1 = x1.max(*x);
        y1 = y1.max(*y);
    }
    if x0 > x1 {
        return None;
    }
    let room = r * 3.0;
    let (left, top) = ((x0 - room).max(0.0), (y0 - room).max(0.0));
    let (right, bottom) = ((x1 + room).min(pw), (y1 + room).min(ph));
    let (w, h) = ((right - left).ceil() as u32, (bottom - top).ceil() as u32);
    if w < 4 || h < 4 {
        return None;
    }
    let mut alpha = vec![0f32; (w * h) as usize];
    for s in &pts {
        let segs: Vec<((f32, f32), (f32, f32))> = if s.len() == 1 {
            s.iter().map(|p| (*p, *p)).collect()
        } else {
            s.windows(2)
                .filter_map(|p| match p {
                    [a, b] => Some((*a, *b)),
                    _ => None,
                })
                .collect()
        };
        for ((ax, ay), (bx, by)) in segs {
            let (ax, ay, bx, by) = (ax - left, ay - top, bx - left, by - top);
            let fx0 = (ax.min(bx) - r - 1.0).floor().max(0.0) as u32;
            let fy0 = (ay.min(by) - r - 1.0).floor().max(0.0) as u32;
            let fx1 = ((ax.max(bx) + r + 1.0).ceil() as u32).min(w);
            let fy1 = ((ay.max(by) + r + 1.0).ceil() as u32).min(h);
            let (dx, dy) = (bx - ax, by - ay);
            let len2 = dx * dx + dy * dy;
            for py in fy0..fy1 {
                for px in fx0..fx1 {
                    let (cx, cy) = (px as f32 + 0.5, py as f32 + 0.5);
                    let t = if len2 > 0.0 {
                        (((cx - ax) * dx + (cy - ay) * dy) / len2).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let (qx, qy) = (ax + t * dx - cx, ay + t * dy - cy);
                    let d = (qx * qx + qy * qy).sqrt();
                    let cover = (r + 0.5 - d).clamp(0.0, 1.0);
                    if let Some(a) = alpha.get_mut((py * w + px) as usize) {
                        *a = a.max(cover);
                    }
                }
            }
        }
    }
    let colour = ink & 0xFF_FFFF;
    let pixels = alpha
        .into_iter()
        .map(|a| (((a * 255.0).round() as u32) << 24) | colour)
        .collect();
    Picture::from_argb(w, h, pixels)
}

/// Where 0.20.4 kept your signatures (the app's own `files/signatures`, never backed up or synced).
pub fn signatures_dir(app_dir: &Path) -> PathBuf {
    app_dir.join("files").join("signatures")
}

/// The signatures kept, newest first (0.20.4's `sig-….png`).
pub fn saved_signatures(dir: &Path) -> Vec<PathBuf> {
    let mut list: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)
        .map(|r| {
            r.filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("png")))
                .map(|p| {
                    let t = std::fs::metadata(&p)
                        .and_then(|m| m.modified())
                        .unwrap_or(std::time::UNIX_EPOCH);
                    (t, p)
                })
                .collect()
        })
        .unwrap_or_default();
    list.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
    list.into_iter().map(|(_, p)| p).collect()
}

/// Keeps a signature for next time; its file.
pub fn keep_signature(dir: &Path, picture: &Picture, now_ms: i64) -> Option<PathBuf> {
    std::fs::create_dir_all(dir).ok()?;
    let png = picture.to_png().ok()?;
    let path = dir.join(format!("sig-{now_ms}.png"));
    std::fs::write(&path, png).ok()?;
    Some(path)
}

/// A kept signature, read back.
pub fn load_signature(path: &Path) -> Option<Picture> {
    let bytes = std::fs::read(path).ok()?;
    plenty_ui::picture::decode(
        &bytes,
        &plenty_ui::picture::Read {
            max_side: 3000,
            upright: false,
        },
    )
    .ok()
}

// ---------------------------------------------------------------- forms

/// What kind of box a form field is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    /// Words typed in.
    Text,
    /// A tick box ("yes", or "" for not ticked).
    Check,
    /// One of a list (a drop-down, a list or round buttons).
    Choice,
}

/// A box on the PDF's form (0.20.4's `PdfDoc.Field`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Its full name, which [`fill`] takes.
    pub name: String,
    /// What it's called on screen (its description, else its own name).
    pub label: String,
    /// What kind it is.
    pub kind: FieldKind,
    /// What's in it now (a choice as it's shown).
    pub value: String,
    /// A choice's options, as shown.
    pub options: Vec<String>,
    /// It can't be changed.
    pub read_only: bool,
}

/// A field as found in the form's tree.
struct Node {
    id: ObjectId,
    name: String,
    label: String,
    kind: Vec<u8>,
    flags: i64,
    widgets: Vec<ObjectId>,
}

fn text_of(doc: &Document, o: &Object) -> Option<String> {
    lopdf::decode_text_string(resolve(doc, o)).ok()
}

fn walk(
    doc: &Document,
    id: ObjectId,
    parent: &str,
    kind: &[u8],
    flags: i64,
    out: &mut Vec<Node>,
    depth: usize,
) {
    if depth > 32 || out.len() > 2000 {
        return;
    }
    let Ok(d) = doc.get_dictionary(id) else {
        return;
    };
    let part = d.get(b"T").ok().and_then(|t| text_of(doc, t));
    let name = match (&part, parent.is_empty()) {
        (Some(p), true) => p.clone(),
        (Some(p), false) => format!("{parent}.{p}"),
        (None, _) => parent.to_string(),
    };
    let kind = d
        .get(b"FT")
        .and_then(Object::as_name)
        .map_or(kind.to_vec(), <[u8]>::to_vec);
    let flags = d
        .get(b"Ff")
        .map(|o| resolve(doc, o))
        .and_then(Object::as_i64)
        .unwrap_or(flags);
    let kids: Vec<ObjectId> = d
        .get(b"Kids")
        .map(|o| resolve(doc, o))
        .and_then(Object::as_array)
        .map(|a| a.iter().filter_map(|k| k.as_reference().ok()).collect())
        .unwrap_or_default();
    // kids with names of their own are fields; kids without are this field's boxes on the pages
    let named = |k: &ObjectId| doc.get_dictionary(*k).is_ok_and(|kd| kd.has(b"T"));
    if kids.iter().any(named) {
        for k in kids {
            walk(doc, k, &name, &kind, flags, out, depth + 1);
        }
        return;
    }
    let label = d
        .get(b"TU")
        .ok()
        .and_then(|t| text_of(doc, t))
        .filter(|t| !t.trim().is_empty())
        .or(part)
        .unwrap_or_else(|| name.clone());
    out.push(Node {
        id,
        name,
        label,
        kind,
        flags,
        widgets: if kids.is_empty() { vec![id] } else { kids },
    });
}

fn nodes(doc: &Document) -> Vec<Node> {
    let mut out = Vec::new();
    let fields: Vec<ObjectId> = doc
        .catalog()
        .ok()
        .and_then(|c| c.get(b"AcroForm").ok())
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_dict().ok())
        .and_then(|f| f.get(b"Fields").ok())
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_array().ok())
        .map(|a| a.iter().filter_map(|k| k.as_reference().ok()).collect())
        .unwrap_or_default();
    for id in fields {
        walk(doc, id, "", b"", 0, &mut out, 0);
    }
    out
}

const READ_ONLY: i64 = 1;
const MULTILINE: i64 = 1 << 12;
const RADIO: i64 = 1 << 15;
const PUSH_BUTTON: i64 = 1 << 16;

/// A box's "on" state: the name of its ticked look (anything but Off).
fn on_state(doc: &Document, widget: ObjectId) -> Option<Vec<u8>> {
    let d = doc.get_dictionary(widget).ok()?;
    let ap = resolve(doc, d.get(b"AP").ok()?).as_dict().ok()?;
    let n = resolve(doc, ap.get(b"N").ok()?).as_dict().ok()?;
    n.iter()
        .map(|(k, _)| k.clone())
        .find(|k| k.as_slice() != b"Off")
}

/// A choice's options: (what's kept, what's shown).
fn options(doc: &Document, id: ObjectId) -> Vec<(String, String)> {
    let Some(opt) = doc
        .get_dictionary(id)
        .ok()
        .and_then(|d| d.get(b"Opt").ok())
        .map(|o| resolve(doc, o))
        .and_then(|o| o.as_array().ok())
    else {
        return Vec::new();
    };
    opt.iter()
        .filter_map(|o| match resolve(doc, o) {
            Object::Array(pair) => {
                let mut it = pair.iter().filter_map(|p| text_of(doc, p));
                let kept = it.next()?;
                let shown = it.next().unwrap_or_else(|| kept.clone());
                Some((kept, shown))
            }
            other => text_of(doc, other).map(|t| (t.clone(), t)),
        })
        .collect()
}

fn value_of(doc: &Document, id: ObjectId) -> Option<Object> {
    let mut at = Some(id);
    for _ in 0..32 {
        let d = doc.get_dictionary(at?).ok()?;
        if let Ok(v) = d.get(b"V") {
            return Some(resolve(doc, v).clone());
        }
        at = d.get(b"Parent").and_then(Object::as_reference).ok();
    }
    None
}

fn describe(doc: &Document, n: &Node) -> Option<Field> {
    let read_only = n.flags & READ_ONLY != 0;
    let v = value_of(doc, n.id);
    let (kind, value, options) = match n.kind.as_slice() {
        b"Tx" => (
            FieldKind::Text,
            v.as_ref().and_then(|v| text_of(doc, v)).unwrap_or_default(),
            Vec::new(),
        ),
        b"Btn" if n.flags & PUSH_BUTTON != 0 => return None,
        b"Btn" if n.flags & RADIO != 0 => {
            let mut names: Vec<String> = Vec::new();
            for w in &n.widgets {
                if let Some(s) = on_state(doc, *w) {
                    let s = String::from_utf8_lossy(&s).into_owned();
                    if !names.contains(&s) {
                        names.push(s);
                    }
                }
            }
            let now = v
                .as_ref()
                .and_then(|v| v.as_name().ok())
                .map(|b| String::from_utf8_lossy(b).into_owned())
                .filter(|s| s != "Off")
                .unwrap_or_default();
            (FieldKind::Choice, now, names)
        }
        b"Btn" => {
            let on = v
                .as_ref()
                .and_then(|v| v.as_name().ok())
                .is_some_and(|b| b != b"Off");
            (
                FieldKind::Check,
                if on { "yes".into() } else { String::new() },
                Vec::new(),
            )
        }
        b"Ch" => {
            let opts = options(doc, n.id);
            let kept = match v.as_ref() {
                Some(Object::Array(a)) => a.first().and_then(|o| text_of(doc, o)),
                Some(o) => text_of(doc, o),
                None => None,
            }
            .unwrap_or_default();
            let shown = opts
                .iter()
                .find(|(k, _)| *k == kept)
                .map_or(kept, |(_, s)| s.clone());
            (
                FieldKind::Choice,
                shown,
                opts.into_iter().map(|(_, s)| s).collect(),
            )
        }
        _ => return None,
    };
    Some(Field {
        name: n.name.clone(),
        label: n.label.clone(),
        kind,
        value,
        options,
        read_only,
    })
}

/// The form's boxes, in order (0.20.4's Fill in). Empty when the PDF has no form.
pub fn fields(pdf: &[u8]) -> Result<Vec<Field>, Problem> {
    let doc = open(pdf)?;
    Ok(nodes(&doc)
        .iter()
        .filter_map(|n| describe(&doc, n))
        .collect())
}

/// The letters' size and colour a box asks for (its `DA`): (size, 0 for "fit the box"; the colour operator).
fn appearance_asks(doc: &Document, widget: ObjectId) -> (f32, String) {
    let da = inherited(doc, widget, b"DA")
        .or_else(|| {
            doc.catalog()
                .ok()
                .and_then(|c| c.get(b"AcroForm").ok())
                .map(|o| resolve(doc, o))
                .and_then(|o| o.as_dict().ok())
                .and_then(|f| f.get(b"DA").ok().cloned())
        })
        .and_then(|o| resolve(doc, &o).as_str().ok().map(<[u8]>::to_vec))
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let words: Vec<&str> = da.split_whitespace().collect();
    let mut size = 0.0;
    let mut colour = "0 g".to_string();
    for (i, w) in words.iter().enumerate() {
        let back = |n: usize| -> Vec<&str> {
            i.checked_sub(n)
                .and_then(|s| words.get(s..i))
                .map(<[&str]>::to_vec)
                .unwrap_or_default()
        };
        match *w {
            "Tf" => {
                size = back(1)
                    .first()
                    .and_then(|s| s.parse::<f32>().ok())
                    .unwrap_or(0.0)
            }
            "g" | "rg" | "k" => {
                let n = match *w {
                    "g" => 1,
                    "rg" => 3,
                    _ => 4,
                };
                let parts = back(n);
                if parts.len() == n && parts.iter().all(|p| p.parse::<f32>().is_ok()) {
                    colour = format!("{} {w}", parts.join(" "));
                }
            }
            _ => {}
        }
    }
    (size, colour)
}

/// Words cut into lines no wider than `width` (a box that takes several lines).
fn wrap(font: &Font, text: &str, size: f32, width: f32) -> Vec<String> {
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let next = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if !line.is_empty() && font.width(&next, size) > width {
                lines.push(std::mem::replace(&mut line, word.to_string()));
            } else {
                line = next;
            }
        }
        lines.push(line);
    }
    lines
}

/// A box's new look showing `text` (what PDFBox's `setValue` made), so the answer shows in every reader.
fn text_look(doc: &mut Document, widget: ObjectId, text: &str, phone_font: Option<&[u8]>) {
    let Some([x0, y0, x1, y1]) = doc
        .get_dictionary(widget)
        .ok()
        .and_then(|d| d.get(b"Rect").ok().cloned())
        .and_then(|o| rect(doc, &o))
    else {
        return;
    };
    let (w, h) = ((x1 - x0).max(1.0), (y1 - y0).max(1.0));
    let (asked, colour) = appearance_asks(doc, widget);
    let flags = inherited(doc, widget, b"Ff")
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    let align = inherited(doc, widget, b"Q")
        .and_then(|o| o.as_i64().ok())
        .unwrap_or(0);
    let font = font_for(doc, &[text], phone_font);
    let mut res = Dictionary::new();
    let name = add_resource(doc, &mut res, "Font", "PlentyF", font.object());
    let multi = flags & MULTILINE != 0;
    let size = if asked > 0.0 {
        asked
    } else if multi {
        12.0
    } else {
        ((h - 4.0) * 0.7).clamp(4.0, 12.0)
    };
    let lines = if multi {
        wrap(&font, text, size, w - 4.0)
    } else {
        vec![text.replace('\n', " ")]
    };
    let mut c = format!(
        "/Tx BMC q 1 1 {} {} re W n BT /{name} {} Tf {colour}\n",
        num(w - 2.0),
        num(h - 2.0),
        num(size)
    );
    for (i, line) in lines.iter().enumerate() {
        let lw = font.width(line, size);
        let x = match align {
            1 => (w - lw) / 2.0,
            2 => w - 2.0 - lw,
            _ => 2.0,
        };
        let y = if multi {
            h - 2.0 - size * (0.9 + i as f32 * 1.15)
        } else {
            (h - size * 0.72) / 2.0
        };
        c.push_str(&format!(
            "1 0 0 1 {} {} Tm {} Tj\n",
            num(x),
            num(y),
            font.encode(line)
        ));
    }
    c.push_str("ET Q EMC\n");
    let look = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Form",
            "BBox" => vec![0.into(), 0.into(), w.into(), h.into()],
            "Resources" => res,
        },
        c.into_bytes(),
    ));
    if let Ok(d) = doc.get_dictionary_mut(widget) {
        d.set("AP", dictionary! { "N" => look });
    }
}

fn set_on(doc: &mut Document, widget: ObjectId, state: &[u8]) {
    if let Ok(d) = doc.get_dictionary_mut(widget) {
        d.set("AS", Object::Name(state.to_vec()));
    }
}

/// Fills in the form: `values` by each field's full name ([`Field::name`]): words, "yes" or "" for a tick box, a
/// choice as it's shown. Read-only boxes are left as they are, as is a box that won't take what's given. `lock`
/// makes the answers part of the page, so they can't be changed after (0.20.4's "Lock the answers in"). `font` is
/// the phone's font, for answers Helvetica hasn't the letters for.
pub fn fill(
    pdf: &[u8],
    values: &[(String, String)],
    lock: bool,
    font: Option<&[u8]>,
) -> Result<Vec<u8>, Problem> {
    let mut doc = open(pdf)?;
    let all = nodes(&doc);
    if all.is_empty() {
        return Err(Problem::NoForm);
    }
    for (name, v) in values {
        let Some(n) = all.iter().find(|n| n.name == *name) else {
            continue;
        };
        if n.flags & READ_ONLY != 0 {
            continue;
        }
        match n.kind.as_slice() {
            b"Tx" => {
                if let Ok(d) = doc.get_dictionary_mut(n.id) {
                    d.set("V", lopdf::text_string(v));
                }
                for w in &n.widgets {
                    text_look(&mut doc, *w, v, font);
                }
            }
            b"Btn" if n.flags & PUSH_BUTTON != 0 => {}
            b"Btn" => {
                let radio = n.flags & RADIO != 0;
                let mut chosen: Option<Vec<u8>> = None;
                for w in &n.widgets {
                    let on = on_state(&doc, *w).unwrap_or_else(|| b"Yes".to_vec());
                    let pick = if radio {
                        on.as_slice() == v.as_bytes()
                    } else {
                        !v.is_empty()
                    };
                    if pick {
                        chosen = Some(on.clone());
                        set_on(&mut doc, *w, &on);
                    } else {
                        set_on(&mut doc, *w, b"Off");
                    }
                }
                if let Ok(d) = doc.get_dictionary_mut(n.id) {
                    d.set("V", Object::Name(chosen.unwrap_or_else(|| b"Off".to_vec())));
                }
            }
            b"Ch" => {
                let opts = options(&doc, n.id);
                let kept = opts
                    .iter()
                    .find(|(_, s)| s == v)
                    .map_or(v.clone(), |(k, _)| k.clone());
                if let Ok(d) = doc.get_dictionary_mut(n.id) {
                    d.set("V", lopdf::text_string(&kept));
                    d.remove(b"I");
                }
                for w in &n.widgets {
                    text_look(&mut doc, *w, v, font);
                }
            }
            _ => {}
        }
    }
    if lock {
        flatten(&mut doc);
    } else if let Some(form) = acro_form_mut(&mut doc) {
        // readers that can, draw the boxes again themselves
        form.set("NeedAppearances", true);
    }
    save(doc)
}

fn acro_form_mut(doc: &mut Document) -> Option<&mut Dictionary> {
    let at = doc.catalog().ok()?.get(b"AcroForm").ok()?.clone();
    match at {
        Object::Reference(id) => doc.get_dictionary_mut(id).ok(),
        _ => doc
            .catalog_mut()
            .ok()?
            .get_mut(b"AcroForm")
            .ok()?
            .as_dict_mut()
            .ok(),
    }
}

/// A box's look as it shows now: its "normal" appearance (the state it's in, for a tick box).
fn look_of(doc: &Document, annot: &Dictionary) -> Option<ObjectId> {
    let ap = resolve(doc, annot.get(b"AP").ok()?).as_dict().ok()?;
    match ap.get(b"N").ok()? {
        Object::Reference(id) if doc.get_object(*id).is_ok_and(|o| o.as_stream().is_ok()) => {
            Some(*id)
        }
        n => {
            let states = resolve(doc, n).as_dict().ok()?;
            let state = annot.get(b"AS").and_then(Object::as_name).ok()?;
            states.get(state).and_then(Object::as_reference).ok()
        }
    }
}

/// The form's answers made part of the pages (PDFBox's `flatten`): each box's look drawn where it is, the boxes and
/// the form taken away.
fn flatten(doc: &mut Document) {
    let pages: Vec<ObjectId> = doc.get_pages().values().copied().collect();
    for page in pages {
        let annots: Vec<Object> = match doc
            .get_dictionary(page)
            .ok()
            .and_then(|d| d.get(b"Annots").ok().cloned())
        {
            Some(Object::Reference(id)) => doc
                .get_object(id)
                .ok()
                .and_then(|o| o.as_array().ok().cloned())
                .unwrap_or_default(),
            Some(Object::Array(a)) => a,
            _ => continue,
        };
        let mut keep = Vec::new();
        let mut res = own_resources(doc, page);
        let mut c = String::new();
        for a in annots {
            let d = resolve(doc, &a).as_dict().ok().cloned();
            let Some(d) = d else {
                keep.push(a);
                continue;
            };
            if !is_name(&d, b"Subtype", b"Widget") {
                keep.push(a);
                continue;
            }
            let hidden = d.get(b"F").and_then(Object::as_i64).unwrap_or(0) & 2 != 0;
            let (Some(look), Some([rx0, ry0, rx1, ry1])) = (
                look_of(doc, &d),
                d.get(b"Rect").ok().and_then(|o| rect(doc, o)),
            ) else {
                continue;
            };
            if hidden {
                continue;
            }
            let Some(form) = doc.get_object(look).ok().and_then(|o| o.as_stream().ok()) else {
                continue;
            };
            let [bx0, by0, bx1, by1] = form
                .dict
                .get(b"BBox")
                .ok()
                .and_then(|o| rect(doc, o))
                .unwrap_or([0.0, 0.0, rx1 - rx0, ry1 - ry0]);
            let m: Vec<f32> = form
                .dict
                .get(b"Matrix")
                .map(|o| numbers(doc, o))
                .unwrap_or_default();
            let (ma, mb, mc, md, me, mf) = match m.as_slice() {
                [a, b, c, d, e, f] => (*a, *b, *c, *d, *e, *f),
                _ => (1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
            };
            // the look's box as its matrix turns it, fitted to where the box is on the page (PDF 1.7, 12.5.5)
            let corners = [(bx0, by0), (bx1, by0), (bx0, by1), (bx1, by1)]
                .map(|(x, y)| (ma * x + mc * y + me, mb * x + md * y + mf));
            let (tx0, ty0, tx1, ty1) = corners.iter().fold(
                (f32::MAX, f32::MAX, f32::MIN, f32::MIN),
                |(a, b, c, d), (x, y)| (a.min(*x), b.min(*y), c.max(*x), d.max(*y)),
            );
            let (tw, th) = ((tx1 - tx0).max(0.001), (ty1 - ty0).max(0.001));
            let (sx, sy) = ((rx1 - rx0) / tw, (ry1 - ry0) / th);
            let name = add_resource(doc, &mut res, "XObject", "PlentyBox", look.into());
            c.push_str(&format!(
                "q {} 0 0 {} {} {} cm /{name} Do Q\n",
                num(sx),
                num(sy),
                num(rx0 - tx0 * sx),
                num(ry0 - ty0 * sy)
            ));
        }
        if !c.is_empty() {
            let _ = add_content(doc, page, c.into_bytes(), res);
        }
        if let Ok(d) = doc.get_dictionary_mut(page) {
            if keep.is_empty() {
                d.remove(b"Annots");
            } else {
                d.set("Annots", Object::Array(keep));
            }
        }
    }
    if let Ok(c) = doc.catalog_mut() {
        c.remove(b"AcroForm");
    }
}

// ---------------------------------------------------------------- a smaller copy, pages as pictures

/// How a smaller copy is made: the pages drawn at `dpi`, kept as JPEG at `quality` (0.20.4's two choices).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shrink {
    /// Dots per inch the pages are drawn at.
    pub dpi: u32,
    /// The JPEG's quality, 1 to 100.
    pub quality: u8,
}

/// Smaller: still sharp to read and print.
pub const SMALLER: Shrink = Shrink {
    dpi: 150,
    quality: 72,
};

/// Smallest: fine on a screen.
pub const SMALLEST: Shrink = Shrink {
    dpi: 110,
    quality: 55,
};

/// The dots per inch pages are saved as pictures at (0.20.4's).
pub const PICTURE_DPI: u32 = 150;

/// How many pixels across a page `points` wide is drawn at `dpi`.
pub fn pixels_across(points: f32, dpi: u32) -> u32 {
    ((points / 72.0 * dpi as f32) as u32).clamp(16, 4096)
}

/// One page of a smaller copy: its JPEG, the JPEG's size in pixels and the page's width in points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sheet {
    /// The JPEG.
    pub jpeg: Vec<u8>,
    /// Wide, in pixels.
    pub width: u32,
    /// High, in pixels.
    pub height: u32,
    /// The page's width in points (its height keeps the picture's shape).
    pub points: u32,
}

/// A PDF of pictures, a page each, each page the size it was (0.20.4's smaller copy; its words can't be selected).
pub fn from_pictures(sheets: &[Sheet]) -> Result<Vec<u8>, Problem> {
    if sheets.is_empty() {
        return Err(Problem::Unwritable);
    }
    let mut doc = Document::with_version("1.5");
    let tree = doc.new_object_id();
    let mut kids = Vec::new();
    for s in sheets {
        if s.width == 0 || s.height == 0 {
            return Err(Problem::Unwritable);
        }
        let pw = s.points.max(1) as f32;
        let ph = pw * s.height as f32 / s.width as f32;
        let mut img = Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => i64::from(s.width),
                "Height" => i64::from(s.height),
                "ColorSpace" => "DeviceRGB",
                "BitsPerComponent" => 8,
                "Filter" => "DCTDecode",
            },
            s.jpeg.clone(),
        );
        img.allows_compression = false;
        let img = doc.add_object(img);
        let content = doc.add_object(Stream::new(
            Dictionary::new(),
            format!("q {} 0 0 {} 0 0 cm /Im1 Do Q\n", num(pw), num(ph)).into_bytes(),
        ));
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => tree,
            "MediaBox" => vec![0.into(), 0.into(), pw.into(), ph.into()],
            "Contents" => content,
            "Resources" => dictionary! { "XObject" => dictionary! { "Im1" => img } },
        });
        kids.push(Object::Reference(page));
    }
    let count = i64::try_from(kids.len()).unwrap_or(0);
    doc.objects.insert(
        tree,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => count,
        }),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
    doc.trailer.set("Root", catalog);
    save(doc)
}

/// A page saved as a picture's name: "Name 3.png" (0.20.4's).
pub fn picture_name(base: &str, page: usize) -> String {
    format!("{base} {}.png", page + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PDF of `n` blank pages, the second (if any) turned a quarter.
    fn blank(n: usize) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let tree = doc.new_object_id();
        let mut kids = Vec::new();
        for i in 0..n {
            let content = doc.add_object(Stream::new(Dictionary::new(), b"".to_vec()));
            let mut page = dictionary! {
                "Type" => "Page",
                "Parent" => tree,
                "MediaBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
                "Contents" => content,
                "Resources" => Dictionary::new(),
            };
            if i == 1 {
                page.set("Rotate", 90);
            }
            kids.push(Object::Reference(doc.add_object(page)));
        }
        let count = kids.len() as i64;
        doc.objects.insert(
            tree,
            Object::Dictionary(dictionary! { "Type" => "Pages", "Kids" => kids, "Count" => count }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => tree });
        doc.trailer.set("Root", catalog);
        save(doc).unwrap()
    }

    fn page_text(pdf: &[u8], index: usize) -> String {
        let doc = open(pdf).unwrap();
        let page = page_id(&doc, index).unwrap();
        let mut all = Vec::new();
        for id in doc.get_page_contents(page) {
            let s = doc.get_object(id).unwrap().as_stream().unwrap();
            all.extend(
                s.decompressed_content()
                    .unwrap_or_else(|_| s.content.clone()),
            );
        }
        String::from_utf8_lossy(&all).into_owned()
    }

    #[test]
    fn a_password_on_and_off() {
        let pdf = blank(2);
        assert!(!needs_password(&pdf));
        let locked = protect(&pdf, "s3cret").unwrap();
        assert!(needs_password(&locked));
        assert_eq!(shown_sizes(&locked), Err(Problem::Locked));
        assert_eq!(unlock(&locked, "wrong"), Err(Problem::WrongPassword));
        let open_again = unlock(&locked, "s3cret").unwrap();
        assert!(!needs_password(&open_again));
        assert_eq!(shown_sizes(&open_again).unwrap().len(), 2);
        assert_eq!(Problem::WrongPassword.key(), "pdf_wrong_password");
    }

    #[test]
    fn pages_shown_turned() {
        let sizes = shown_sizes(&blank(2)).unwrap();
        assert_eq!(sizes, vec![(600.0, 800.0), (800.0, 600.0)]);
    }

    #[test]
    fn points_as_shown_land_in_the_pdf() {
        let f = |turn| Frame {
            left: 10.0,
            bottom: 20.0,
            w: 600.0,
            h: 800.0,
            turn,
        };
        // the top left as shown
        assert_eq!(f(0).map(0.0, 0.0), (10.0, 820.0));
        assert_eq!(f(90).map(0.0, 0.0), (10.0, 20.0));
        assert_eq!(f(180).map(0.0, 0.0), (610.0, 20.0));
        assert_eq!(f(270).map(0.0, 0.0), (610.0, 820.0));
        assert_eq!(f(90).shown(), (800.0, 600.0));
    }

    #[test]
    fn marks_drawn_on_the_page() {
        let pdf = blank(2);
        let sig = signature(&[vec![(0.1, 0.5), (0.9, 0.5)]], 0.4, 0, 400).unwrap();
        let marks = vec![
            Mark::Ink {
                points: vec![(0.1, 0.1), (0.2, 0.2)],
                colour: 0xC62828,
                width: 0.004,
            },
            Mark::Highlight {
                left: 0.1,
                top: 0.3,
                right: 0.5,
                bottom: 0.35,
                colour: 0xFFE14D,
            },
            Mark::Text {
                x: 0.2,
                y: 0.6,
                text: "Hello\nthere".into(),
                size: 0.024,
                colour: 0,
            },
            Mark::Picture {
                x: 0.5,
                y: 0.8,
                w: 0.32,
                picture: sig,
            },
        ];
        let out = draw_marks(&pdf, 0, &marks, None).unwrap();
        assert_eq!(shown_sizes(&out).unwrap().len(), 2);
        let text = page_text(&out, 0);
        assert!(text.starts_with('q'), "{text}");
        assert!(text.contains(" RG ") && text.contains(" re f Q"), "{text}");
        assert!(
            text.contains("Tf") && text.contains(&hex(b"Hello")),
            "{text}"
        );
        assert!(text.contains("/PlentyIm1 Do"), "{text}");
        let doc = open(&out).unwrap();
        let res = own_resources(&doc, page_id(&doc, 0).unwrap());
        for kind in ["Font", "ExtGState", "XObject"] {
            assert!(res.get(kind.as_bytes()).is_ok(), "{kind}");
        }
        // the other page is as it was
        assert_eq!(page_text(&out, 1), "");
        assert_eq!(draw_marks(&pdf, 5, &marks, None), Err(Problem::NoSuchPage));
    }

    #[test]
    fn words_helvetica_lacks_are_question_marks_without_the_phones_font() {
        assert!(western("Café €5"));
        assert!(!western("Привет"));
        let out = draw_marks(
            &blank(1),
            0,
            &[Mark::Text {
                x: 0.1,
                y: 0.1,
                text: "Ж".into(),
                size: 0.02,
                colour: 0,
            }],
            None,
        )
        .unwrap();
        assert!(page_text(&out, 0).contains(&hex(b"?")));
    }

    #[test]
    fn a_signature_is_its_ink_and_see_through_around_it() {
        let sig = signature(&[vec![(0.2, 0.5), (0.8, 0.5)]], 0.5, INK_BLUE, 1000).unwrap();
        // trimmed: about the line's length, not the pad's
        assert!(sig.width > 600 && sig.width < 700, "{}", sig.width);
        assert!(sig.height < 60, "{}", sig.height);
        let mid = sig.pixels[(sig.height / 2 * sig.width + sig.width / 2) as usize];
        assert_eq!(mid, 0xFF00_0000 | INK_BLUE);
        assert_eq!(sig.pixels[0] >> 24, 0);
        assert!(signature(&[], 0.5, 0, 1000).is_none());
        // a dot is still a signature
        assert!(signature(&[vec![(0.5, 0.5)]], 0.5, 0, 1000).is_some());
    }

    #[test]
    fn signatures_kept_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let sig = signature(&[vec![(0.2, 0.5), (0.8, 0.6)]], 0.5, 0, 300).unwrap();
        let a = keep_signature(dir.path(), &sig, 1).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(20));
        let b = keep_signature(dir.path(), &sig, 2).unwrap();
        assert_eq!(saved_signatures(dir.path()), vec![b.clone(), a]);
        assert_eq!(load_signature(&b).unwrap(), sig);
        assert_eq!(
            signatures_dir(Path::new("/data/x")),
            PathBuf::from("/data/x/files/signatures")
        );
    }

    /// A one-page PDF with a form: a name box, a tick box, a drop-down and a read-only box.
    fn form() -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let tree = doc.new_object_id();
        let page = doc.new_object_id();
        let on = doc.add_object(Stream::new(
            Dictionary::new(),
            b"0 g 0 0 10 10 re f".to_vec(),
        ));
        let off = doc.add_object(Stream::new(Dictionary::new(), b"".to_vec()));
        let name = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx",
            "T" => Object::string_literal("name"), "TU" => Object::string_literal("Your name"),
            "Rect" => vec![50.into(), 700.into(), 250.into(), 720.into()],
            "DA" => Object::string_literal("/Helv 0 Tf 0 g"), "P" => page,
        });
        let tick = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Btn",
            "T" => Object::string_literal("agree"),
            "Rect" => vec![50.into(), 650.into(), 60.into(), 660.into()],
            "AP" => dictionary! { "N" => dictionary! { "Yes" => on, "Off" => off } },
            "AS" => "Off", "V" => "Off", "P" => page,
        });
        let pick = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Ch", "Ff" => 1 << 17,
            "T" => Object::string_literal("state"),
            "Opt" => vec![
                Object::Array(vec![Object::string_literal("NSW"), Object::string_literal("New South Wales")]),
                Object::Array(vec![Object::string_literal("VIC"), Object::string_literal("Victoria")]),
            ],
            "Rect" => vec![50.into(), 600.into(), 250.into(), 620.into()],
            "DA" => Object::string_literal("/Helv 10 Tf 0 0 1 rg"), "P" => page,
        });
        let fixed = doc.add_object(dictionary! {
            "Type" => "Annot", "Subtype" => "Widget", "FT" => "Tx", "Ff" => 1,
            "T" => Object::string_literal("ref"), "V" => Object::string_literal("A-1"),
            "Rect" => vec![50.into(), 550.into(), 250.into(), 570.into()], "P" => page,
        });
        doc.objects.insert(
            page,
            Object::Dictionary(dictionary! {
                "Type" => "Page", "Parent" => tree,
                "MediaBox" => vec![0.into(), 0.into(), 600.into(), 800.into()],
                "Annots" => vec![name.into(), tick.into(), pick.into(), fixed.into()],
            }),
        );
        doc.objects.insert(
            tree,
            Object::Dictionary(
                dictionary! { "Type" => "Pages", "Kids" => vec![page.into()], "Count" => 1 },
            ),
        );
        let acro = dictionary! {
            "Fields" => vec![name.into(), tick.into(), pick.into(), fixed.into()],
            "DA" => Object::string_literal("/Helv 0 Tf 0 g"),
        };
        let catalog = doc
            .add_object(dictionary! { "Type" => "Catalog", "Pages" => tree, "AcroForm" => acro });
        doc.trailer.set("Root", catalog);
        save(doc).unwrap()
    }

    #[test]
    fn a_form_read_and_filled_in() {
        let pdf = form();
        let f = fields(&pdf).unwrap();
        assert_eq!(f.len(), 4);
        assert_eq!(f[0].label, "Your name");
        assert_eq!(f[0].kind, FieldKind::Text);
        assert_eq!(f[1].kind, FieldKind::Check);
        assert_eq!(f[1].value, "");
        assert_eq!(f[2].kind, FieldKind::Choice);
        assert_eq!(f[2].options, vec!["New South Wales", "Victoria"]);
        assert!(f[3].read_only && f[3].value == "A-1");
        let values = vec![
            ("name".to_string(), "Sam Citizen".to_string()),
            ("agree".to_string(), "yes".to_string()),
            ("state".to_string(), "Victoria".to_string()),
            ("ref".to_string(), "changed".to_string()),
        ];
        let out = fill(&pdf, &values, false, None).unwrap();
        let f = fields(&out).unwrap();
        assert_eq!(f[0].value, "Sam Citizen");
        assert_eq!(f[1].value, "yes");
        assert_eq!(f[2].value, "Victoria");
        assert_eq!(f[3].value, "A-1");
        // the answer has a look of its own, so it shows in any reader
        let doc = open(&out).unwrap();
        let name = nodes(&doc).into_iter().next().unwrap();
        let look = look_of(&doc, doc.get_dictionary(name.id).unwrap()).unwrap();
        let s = doc.get_object(look).unwrap().as_stream().unwrap();
        assert!(String::from_utf8_lossy(&s.content).contains(&hex(b"Sam Citizen")));
        // ticked: its look is the "Yes" one
        let all = nodes(&doc);
        let tick = &all[1];
        assert!(is_name(doc.get_dictionary(tick.id).unwrap(), b"AS", b"Yes"));
    }

    #[test]
    fn answers_locked_in() {
        let out = fill(
            &form(),
            &[("name".to_string(), "Sam".to_string())],
            true,
            None,
        )
        .unwrap();
        assert!(fields(&out).unwrap().is_empty());
        let doc = open(&out).unwrap();
        let page = page_id(&doc, 0).unwrap();
        assert!(doc.get_dictionary(page).unwrap().get(b"Annots").is_err());
        assert!(page_text(&out, 0).contains("/PlentyBox1 Do"));
        assert_eq!(fill(&blank(1), &[], true, None), Err(Problem::NoForm));
    }

    #[test]
    fn letter_size_and_colour_from_the_box() {
        let pdf = form();
        let doc = open(&pdf).unwrap();
        let n = nodes(&doc);
        assert_eq!(appearance_asks(&doc, n[0].id), (0.0, "0 g".to_string()));
        assert_eq!(
            appearance_asks(&doc, n[2].id),
            (10.0, "0 0 1 rg".to_string())
        );
    }

    #[test]
    fn a_smaller_copy_of_pictures() {
        let jpeg = Picture::from_argb(2, 3, vec![0xFFFF_FFFF; 6])
            .unwrap()
            .to_jpeg(70)
            .unwrap();
        let sheet = Sheet {
            jpeg,
            width: 2,
            height: 3,
            points: 600,
        };
        let pdf = from_pictures(&[sheet.clone(), sheet]).unwrap();
        assert_eq!(shown_sizes(&pdf).unwrap(), vec![(600.0, 900.0); 2]);
        assert_eq!(from_pictures(&[]), Err(Problem::Unwritable));
        assert_eq!(pixels_across(595.0, 150), 1239);
        assert_eq!(pixels_across(100_000.0, 150), 4096);
        assert_eq!(picture_name("Lease", 0), "Lease 1.png");
    }

    #[test]
    fn numbers_written_plainly() {
        assert_eq!(num(1.0), "1");
        assert_eq!(num(0.5), "0.5");
        assert_eq!(num(-0.0001), "0");
        assert_eq!(num(f32::NAN), "0");
        assert_eq!(rgb(0xFF0000), "1 0 0");
    }
}
