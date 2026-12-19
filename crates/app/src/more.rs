//! The second pass of Files' screens: the reading view (Word, Excel, PowerPoint, OpenDocument, e-books, RTF, CSV,
//! web pages and Markdown, on Plenty Core's `MarkdownView` and `FindBar`), PDF pages (Android's own renderer through
//! Plenty Core's `pdf`), inside an archive with Unzip and taking out, Zip, browsing a cloud (WebDAV, S3), the
//! scanner and Save scan (Plenty Core's scanner, its text reader for "Save the words too"), Send through Plenty
//! Connect and parcels waiting, choosing files for another app (Plenty Core's `reply`), files shared into Files,
//! search inside documents, and the grid's thumbnails.
//!
//! Work that takes a while runs on its own thread and hands its result back through [`finish`]; the screen's thread
//! picks it up in [`file_in`] (tag `m:done`), so the store and the screen are only touched there.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use files::kinds::{self, Viewer};
use files::office::{Block, Doc};
use files::remote::RemoteItem;
use files::settings as keys;
use files_logic::archives::{self, Entry};
use files_logic::fsops;
use files_logic::{fill, w};
use plenty_shell::reply::{Asked, Question};
use plenty_sync::parcels::{Person, Waiting};
use plenty_ui::markdown;
use plenty_ui::picture::Picture;
use plenty_ui::scan::{self, Quad};
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, StyledText, VecModel};

use crate::screens::{self, Where};
use crate::{
    ask_text, confirm, go_back, icon, menu, push, say, AppPhone, FItem, FilesWindow, MdBlock,
    Place, Tab, Ui,
};

/// What the second pass keeps while its screens are open.
#[derive(Default)]
pub(crate) struct More {
    /// The reading view's document.
    pub(crate) reader: Option<Reader>,
    /// The PDF shown: its path, page and how many.
    pub(crate) pdf: Option<(String, usize, usize)>,
    /// The list screen's contents.
    pub(crate) list: Option<List>,
    /// Another app asked for files (Plenty Core's reply).
    pub(crate) reply: Option<Asked>,
    /// Files shared into Files, copied into the cache.
    pub(crate) incoming: Vec<String>,
    /// What a password is asked for.
    pub(crate) password_for: String,
    /// The taking out (which file or all, whether to open it) a locked archive stopped, tried again with the password.
    pub(crate) retry_extract: Option<(Option<String>, bool)>,
    /// Files waiting for a name (Zip) or a person (Send through Plenty Connect).
    pub(crate) pending: Vec<String>,
    /// The grid's thumbnails, by path.
    pub(crate) thumbs: HashMap<String, Image>,
}

/// The reading view's document.
pub(crate) struct Reader {
    path: String,
    /// The view's blocks as the document has them; Find marks its hits on a copy.
    blocks: Vec<MdBlock>,
    /// A table row's cells as plain words (empty for other blocks), for marking Find's hits in them.
    cells: Vec<Vec<String>>,
    plain: Vec<String>,
    parts: Vec<(usize, String)>,
    found: Vec<usize>,
    at: usize,
    book: bool,
}

/// What the list screen shows.
pub(crate) enum List {
    /// Inside an archive: the file, the folder inside, everything in it, the password given.
    Archive {
        path: String,
        inside: String,
        entries: Vec<Entry>,
        password: Option<String>,
        shown: Vec<(String, bool)>,
    },
    /// A cloud: its id and name, the folder, what's in it, the place opened.
    Cloud {
        id: String,
        name: String,
        folder: String,
        items: Vec<RemoteItem>,
        place: Option<Arc<files_logic::remote::Place>>,
    },
    /// People to send to, and the files.
    People {
        people: Vec<Person>,
        files: Vec<String>,
    },
    /// Parcels waiting, with their names.
    Parcels(Vec<(Waiting, String)>),
}

/// Work finished away from the screen.
enum Done {
    Reader(String, Result<(Doc, bool), String>),
    Archive(
        String,
        Option<String>,
        Result<Vec<Entry>, archives::Problem>,
    ),
    Extracted(Result<(PathBuf, usize), archives::Problem>, bool),
    Zipped(Result<String, archives::Problem>),
    Opened(String, Result<files_logic::remote::Place, String>),
    Listed(String, String, Result<Vec<RemoteItem>, String>),
    Fetched(Result<String, String>, bool),
    Worked(Result<String, String>),
    People(Vec<String>, Result<Vec<Person>, String>),
    Parcels(Result<Vec<(Waiting, String)>, String>),
    Sent(Result<usize, String>),
    PickedUp(Result<PathBuf, String>),
    Scanned(Result<(), String>),
    ScanSaved(Result<String, String>),
    Thumbs(Vec<(String, u32, u32, Vec<u8>)>),
}

static DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());

fn finish(weak: &slint::Weak<FilesWindow>, d: Done) {
    if let Ok(mut q) = DONE.lock() {
        q.push(d);
    }
    let weak = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(win) = weak.upgrade() {
            win.invoke_file_in("m:done".into());
        }
    });
}

fn name_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn tabs(list: &[(&str, &str)]) -> ModelRc<Tab> {
    ModelRc::new(VecModel::from(
        list.iter()
            .map(|(l, i)| Tab {
                label: w(l).into(),
                icon: icon(i),
                action: false,
            })
            .collect::<Vec<_>>(),
    ))
}

fn scratch(phone: &dyn AppPhone, what: &str) -> PathBuf {
    let d = phone.cache_dir().join(what);
    let _ = std::fs::create_dir_all(&d);
    d
}

// ---------------------------------------------------------------- opening a file in Files' own viewers

/// Opens a file in one of Files' own viewers, when it has one; false to hand it to another app.
pub(crate) fn open(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, path: &str) -> bool {
    let ext = kinds::extension(&name_of(path));
    match kinds::viewer(&ext, None) {
        Viewer::Office | Viewer::Ebook | Viewer::Web | Viewer::Markdown => {
            open_reader(win, st, phone, path);
            true
        }
        Viewer::Pdf => open_pdf(win, st, phone, path),
        Viewer::Audio => crate::third::open_song(win, st, phone, path),
        Viewer::Zip | Viewer::Archive if archives::kind(path).is_some() => {
            open_archive(win, st, phone, path, None);
            true
        }
        _ => false,
    }
}

// ---------------------------------------------------------------- the reading view

fn open_reader(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, path: &str) {
    win.set_busy(true);
    win.set_busy_line(w("f2_opening").into());
    let weak = win.as_weak();
    let p = path.to_string();
    let _ = phone;
    let _ = st;
    std::thread::spawn(move || {
        let ext = kinds::extension(&name_of(&p));
        let got = match std::fs::metadata(&p) {
            Ok(m) if m.len() > 100 * 1024 * 1024 => Err(w("f2_too_big")),
            Ok(_) => std::fs::read(&p)
                .map_err(|_| w("fn_cant_open"))
                .and_then(|b| {
                    if kinds::viewer(&ext, None) == Viewer::Markdown {
                        Ok((
                            Doc {
                                title: None,
                                blocks: vec![Block::Para(String::from_utf8_lossy(&b).into_owned())],
                            },
                            true,
                        ))
                    } else {
                        files::office::read(&ext, &b)
                            .map(|d| (d, false))
                            .map_err(|e| e.words().to_string())
                    }
                }),
            Err(_) => Err(w("fn_cant_open")),
        };
        finish(&weak, Done::Reader(p, got));
    });
}

fn escape(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars() {
        if matches!(
            c,
            '\\' | '*' | '_' | '`' | '[' | ']' | '~' | '<' | '>' | '#'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn plain(t: &str) -> StyledText {
    StyledText::from_plain_text(t)
}

fn bold(t: &str) -> StyledText {
    StyledText::from_markdown(&format!("**{}**", escape(t.trim()))).unwrap_or_else(|_| plain(t))
}

fn styled(inline: &str) -> StyledText {
    StyledText::from_markdown(inline)
        .unwrap_or_else(|_| StyledText::from_plain_text(&markdown::unmark(inline)))
}

/// A document's blocks for the formatted view, each block's words for find, and a table row's cells.
fn doc_blocks(doc: &Doc, slides: bool) -> (Vec<MdBlock>, Vec<String>, Vec<Vec<String>>) {
    let mut out = Vec::new();
    let mut words = Vec::new();
    let mut cells = Vec::new();
    for b in &doc.blocks {
        match b {
            Block::Heading(l, t) => {
                out.push(MdBlock {
                    kind: 0,
                    level: i32::from(*l),
                    text: bold(t),
                    plain: t.as_str().into(),
                    ..MdBlock::default()
                });
                words.push(t.clone());
            }
            Block::Part(t) => {
                let name = if slides {
                    fill("f2_slide", &[t])
                } else {
                    t.clone()
                };
                out.push(MdBlock {
                    kind: 0,
                    level: 1,
                    text: bold(&name),
                    plain: name.as_str().into(),
                    ..MdBlock::default()
                });
                words.push(name);
            }
            Block::Para(t) => {
                out.push(MdBlock {
                    kind: 1,
                    text: plain(t),
                    plain: t.as_str().into(),
                    ..MdBlock::default()
                });
                words.push(t.clone());
            }
            Block::Item(t) => {
                out.push(MdBlock {
                    kind: 2,
                    marker: "•".into(),
                    text: plain(t),
                    plain: t.as_str().into(),
                    ..MdBlock::default()
                });
                words.push(t.clone());
            }
            Block::Table(rows) => {
                for (i, r) in rows.iter().enumerate() {
                    out.push(MdBlock {
                        kind: 6,
                        head: i == 0,
                        cells: ModelRc::new(VecModel::from(
                            r.iter()
                                .map(|c| if i == 0 { bold(c) } else { plain(c) })
                                .collect::<Vec<_>>(),
                        )),
                        plain: r.join(" ").into(),
                        ..MdBlock::default()
                    });
                    words.push(r.join(" "));
                    cells.push(r.clone());
                }
            }
        }
        cells.resize(out.len(), Vec::new());
    }
    (out, words, cells)
}

/// Markdown's blocks for the formatted view (as Plenty Notes shows them; pictures by their words only).
fn md_blocks(text: &str) -> (Vec<MdBlock>, Vec<String>, Vec<Vec<String>>) {
    use markdown::{Block as M, Marker};
    let mut out = Vec::new();
    let mut words = Vec::new();
    let mut table_cells = Vec::new();
    for b in markdown::blocks(text) {
        let mut m = MdBlock::default();
        match &b {
            M::Heading { level, inline } => {
                m.kind = 0;
                m.level = i32::from(*level);
                m.text = styled(&format!("**{}**", inline.trim()));
                m.plain = markdown::unmark(inline).into();
            }
            M::Paragraph { inline } => {
                m.kind = 1;
                m.text = styled(inline);
                m.plain = markdown::unmark(inline).into();
            }
            M::Item {
                depth,
                marker,
                inline,
            } => {
                m.kind = 2;
                m.depth = i32::from(*depth);
                m.marker = match marker {
                    Marker::Bullet => "•".into(),
                    Marker::Number(n) => format!("{n}.").into(),
                    Marker::Check(_) => SharedString::new(),
                };
                m.checked = matches!(marker, Marker::Check(true));
                m.text = styled(inline);
                m.plain = markdown::unmark(inline).into();
            }
            M::Quote { inline } => {
                m.kind = 3;
                m.text = styled(inline);
                m.plain = markdown::unmark(inline).into();
            }
            M::Code { text } => {
                m.kind = 4;
                m.plain = text.as_str().into();
            }
            M::Rule => m.kind = 5,
            M::Row { head, cells } => {
                m.kind = 6;
                m.head = *head;
                m.cells = ModelRc::new(VecModel::from(
                    cells
                        .iter()
                        .map(|c| {
                            if *head {
                                styled(&format!("**{c}**"))
                            } else {
                                styled(c)
                            }
                        })
                        .collect::<Vec<_>>(),
                ));
                m.plain = cells.join(" ").into();
                table_cells.push(cells.iter().map(|c| markdown::unmark(c)).collect());
            }
            M::Picture { alt, .. } => {
                m.kind = 7;
                m.alt = alt.as_str().into();
            }
        }
        words.push(m.plain.to_string());
        out.push(m);
        table_cells.resize(out.len(), Vec::new());
    }
    (out, words, table_cells)
}

fn show_reader(win: &FilesWindow, st: &mut Ui, path: String, doc: Doc, md: bool) {
    let ext = kinds::extension(&name_of(&path));
    let (blocks, words, cells) = if md {
        let text = match doc.blocks.first() {
            Some(Block::Para(t)) => t.clone(),
            _ => String::new(),
        };
        md_blocks(&text)
    } else {
        doc_blocks(&doc, ext == "pptx" || ext == "ppsx" || ext == "odp")
    };
    // where each part starts, counted in the view's blocks (a table is a row each)
    let mut parts = Vec::new();
    {
        let mut at = 0usize;
        for b in &doc.blocks {
            if let Block::Part(n) = b {
                parts.push((at, n.clone()));
            }
            at += match b {
                Block::Table(r) => r.len(),
                _ => 1,
            };
        }
    }
    let book = ext == "epub";
    win.set_rd_title(doc.title.clone().unwrap_or_else(|| name_of(&path)).into());
    win.set_rd_line(
        if parts.is_empty() {
            String::new()
        } else if book {
            fill("f2_chapters", &[&parts.len().to_string()])
        } else {
            fill("f2_parts", &[&parts.len().to_string()])
        }
        .into(),
    );
    win.set_rd_find_label(w("f2_find").into());
    win.set_rd_find_hint(w("f2_find_hint").into());
    win.set_rd_blocks(ModelRc::new(VecModel::from(blocks.clone())));
    win.set_rd_actions(tabs(&[
        ("fn_share", "fl-share"),
        ("mv_open_with", "fl-open-with"),
        ("c_file_info", "fl-info"),
    ]));
    win.set_rd_finding(false);
    win.set_rd_query(SharedString::new());
    let total = words.len().max(1);
    // an e-book opens where you were up to
    let at = if book {
        let key = files::misc::book_key(&path);
        let ch = st.t().state.books.get(&key).copied().unwrap_or(0);
        parts
            .get(usize::try_from(ch).unwrap_or(0))
            .map_or(0, |(i, _)| *i)
    } else {
        0
    };
    st.m.reader = Some(Reader {
        path: path.clone(),
        blocks,
        cells,
        plain: words,
        parts,
        found: Vec::new(),
        at: 0,
        book,
    });
    let here = Place::More(format!("reader:{path}"));
    if st.here != here {
        push(st, here);
    }
    win.set_screen(16);
    jump(win, at as f32 / total as f32);
}

fn jump(win: &FilesWindow, to: f32) {
    win.set_rd_jump(to.clamp(0.0, 1.0));
    win.set_rd_jump_tick(win.get_rd_jump_tick().wrapping_add(1));
}

fn reader_found(win: &FilesWindow, st: &mut Ui, q: &str) {
    let Some(r) = st.m.reader.as_mut() else {
        return;
    };
    let q = q.trim().to_lowercase();
    r.found = if q.is_empty() {
        Vec::new()
    } else {
        r.plain
            .iter()
            .enumerate()
            .filter(|(_, t)| t.to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect()
    };
    r.at = 0;
    mark_found(win, r, &q);
    win.set_rd_count(
        if q.is_empty() {
            String::new()
        } else {
            markdown::find_words(0, r.found.len())
        }
        .into(),
    );
    if let Some(i) = r.found.first() {
        let total = r.plain.len().max(1);
        jump(win, *i as f32 / total as f32);
    }
}

/// Shows the view's blocks with Find's hits marked: each hit underlined in the accent, the one Next and Previous are
/// on in bold as well. A marked block shows its plain words (its links and bold come back when Find closes).
fn mark_found(win: &FilesWindow, r: &Reader, q: &str) {
    let c = win.global::<crate::PlentyTheme>().get_text_accent();
    let accent = format!("#{:02x}{:02x}{:02x}", c.red(), c.green(), c.blue());
    let mut blocks = r.blocks.clone();
    for (n, i) in r.found.iter().enumerate() {
        let Some(b) = blocks.get_mut(*i) else {
            continue;
        };
        let on = n == r.at;
        match b.kind {
            0 => {
                if let Some(t) = marked(&b.plain, q, &accent, false, true) {
                    b.text = t;
                }
            }
            1..=3 => {
                if let Some(t) = marked(&b.plain, q, &accent, on, false) {
                    b.text = t;
                }
            }
            6 => {
                let Some(row) = r.cells.get(*i) else { continue };
                let cells: Vec<StyledText> = row
                    .iter()
                    .map(|c| {
                        marked(c, q, &accent, on, b.head).unwrap_or_else(|| {
                            if b.head {
                                bold(c)
                            } else {
                                plain(c)
                            }
                        })
                    })
                    .collect();
                if cells.len() == b.cells.row_count() {
                    b.cells = ModelRc::new(VecModel::from(cells));
                }
            }
            _ => {}
        }
    }
    win.set_rd_blocks(ModelRc::new(VecModel::from(blocks)));
}

/// `text` with each case-blind hit of `q` (lowercase, trimmed) underlined in `accent`, the current one also in bold
/// (unless the whole is bold). None when it has no hit or Slint can't read the result.
fn marked(text: &str, q: &str, accent: &str, current: bool, all_bold: bool) -> Option<StyledText> {
    if q.is_empty() {
        return None;
    }
    let mut out = String::new();
    let mut hits = 0;
    for line in text.lines() {
        let line = line.trim_start();
        if line.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        let mut at = 0;
        while at < line.len() {
            if let Some(end) = hit_at(line, at, q) {
                let words = escape_all(line.get(at..end).unwrap_or(""));
                if current && !all_bold {
                    out.push_str(&format!(
                        "<font color=\"{accent}\"><u>**{words}**</u></font>"
                    ));
                } else {
                    out.push_str(&format!("<font color=\"{accent}\"><u>{words}</u></font>"));
                }
                hits += 1;
                at = end;
            } else {
                let next = line
                    .get(at..)
                    .and_then(|t| t.chars().next())
                    .map_or(1, char::len_utf8);
                out.push_str(&escape_all(line.get(at..at + next).unwrap_or("")));
                at += next;
            }
        }
    }
    if hits == 0 {
        return None;
    }
    if all_bold {
        out = format!("**{out}**");
    }
    StyledText::from_markdown(&out).ok()
}

/// Where a case-blind hit of `q` starting at byte `at` of `line` ends, if there is one.
fn hit_at(line: &str, at: usize, q: &str) -> Option<usize> {
    let mut seen = String::new();
    for (i, ch) in line.get(at..)?.char_indices() {
        seen.extend(ch.to_lowercase());
        if !q.starts_with(seen.as_str()) {
            return None;
        }
        if seen.len() == q.len() {
            return Some(at + i + ch.len_utf8());
        }
    }
    None
}

/// Words made safe for Markdown: every ASCII mark escaped, so nothing in them reads as formatting.
fn escape_all(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    for c in t.chars() {
        if c.is_ascii_punctuation() {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn reader_step(win: &FilesWindow, st: &mut Ui, forward: bool) {
    let Some(r) = st.m.reader.as_mut() else {
        return;
    };
    if r.found.is_empty() {
        return;
    }
    r.at = markdown::step(r.at, r.found.len(), forward);
    let q = win.get_rd_query().trim().to_lowercase();
    mark_found(win, r, &q);
    win.set_rd_count(markdown::find_words(r.at, r.found.len()).into());
    if let Some(i) = r.found.get(r.at) {
        let total = r.plain.len().max(1);
        jump(win, *i as f32 / total as f32);
    }
}

fn reader_more(win: &FilesWindow, st: &mut Ui) {
    let Some(r) = st.m.reader.as_ref() else {
        return;
    };
    if r.parts.is_empty() {
        menu(
            win,
            st,
            "m:reader",
            vec![(w("f2_top"), "top".into(), false)],
        );
        return;
    }
    let mut items: Vec<(String, String, bool)> = r
        .parts
        .iter()
        .enumerate()
        .take(60)
        .map(|(i, (_, n))| (n.clone(), format!("part:{i}"), false))
        .collect();
    items.insert(0, (w("f2_top"), "top".into(), false));
    menu(win, st, "m:reader", items);
}

// ---------------------------------------------------------------- PDF pages

fn open_pdf(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, path: &str) -> bool {
    match phone.pdf_pages(path) {
        Ok(n) if n > 0 => {
            st.m.pdf = Some((path.to_string(), 0, n));
            let here = Place::More("pdf".into());
            if st.here != here {
                push(st, here);
            }
            show_pdf(win, st, phone);
            true
        }
        Ok(_) => false,
        Err(e) => {
            // locked with a password: asked for (0.20.4's Locked PDF), then opened unlocked
            if !crate::marks::opened_locked(win, st, path, &e) {
                say(win, Some(e));
            }
            true
        }
    }
}

pub(crate) fn show_pdf(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some((path, page, n)) = st.m.pdf.clone() else {
        return;
    };
    win.set_pv_title(crate::third::pdf_title(st, &path).into());
    win.set_pv_line(fill("f2_page_of", &[&(page + 1).to_string(), &n.to_string()]).into());
    win.set_pv_actions(tabs(&[
        ("f2_previous", "back"),
        ("f2_next", "chevron"),
        ("f2_go_to_page", "fl-text"),
        ("fn_share", "fl-share"),
        ("mv_open_with", "fl-open-with"),
        ("pdf_tools_tab", "more"),
    ]));
    win.set_screen(10);
    // drawn away from the screen's thread when the phone can (it comes in when it's ready)
    if crate::third::draw_page(win, phone, &path, page) {
        return;
    }
    let img = phone.pdf_page(&path, page, 1440).map(|(wd, ht, px)| {
        let mut rgba = Vec::with_capacity(px.len() * 4);
        for p in px {
            rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]);
        }
        Image::from_rgba8(
            slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, wd, ht),
        )
    });
    win.set_pv_has_photo(img.is_some());
    win.set_pv_photo(img.unwrap_or_default());
}

/// The picture screen's action bar, while it shows a PDF page; false when it shows a picture.
pub(crate) fn pv_action(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: i32) -> bool {
    if crate::third::pv_action(win, st, phone, i) {
        return true;
    }
    if st.here != Place::More("pdf".into()) {
        return false;
    }
    let Some((path, page, n)) = st.m.pdf.clone() else {
        return true;
    };
    match i {
        0 if page > 0 => {
            st.m.pdf = Some((path, page - 1, n));
            show_pdf(win, st, phone);
        }
        1 if page + 1 < n => {
            st.m.pdf = Some((path, page + 1, n));
            show_pdf(win, st, phone);
        }
        2 => ask_text(
            win,
            st,
            "m:pdf_page",
            &w("f2_go_to_page"),
            &fill("f2_pages_from_to", &[&n.to_string()]),
            &w("f2_page"),
            &(page + 1).to_string(),
            &w("f2_go"),
        ),
        // a changed or locked PDF goes out as a copy named as the file, its password back on (0.20.4's sealed())
        3 => {
            let out = crate::marks::outgoing(st, phone, &path);
            let _ = phone.share_paths(std::slice::from_ref(&out), "application/pdf");
        }
        4 if !phone.open_file(
            &crate::marks::outgoing(st, phone, &path),
            "application/pdf",
            true,
        ) =>
        {
            say(win, Some(w("fn_no_app")))
        }
        _ => {}
    }
    true
}

// ---------------------------------------------------------------- archives

fn open_archive(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    path: &str,
    password: Option<String>,
) {
    win.set_busy(true);
    win.set_busy_line(w("f2_looking_inside").into());
    let weak = win.as_weak();
    let p = path.to_string();
    let sc = scratch(phone, "archive");
    let _ = st;
    std::thread::spawn(move || {
        let got = archives::list(Path::new(&p), password.as_deref(), &sc);
        finish(&weak, Done::Archive(p, password, got));
    });
}

/// What's directly inside `inside`: (name, folder) each, folders first.
fn children(entries: &[Entry], inside: &str) -> Vec<(String, bool)> {
    let prefix = if inside.is_empty() {
        String::new()
    } else {
        format!("{inside}/")
    };
    let mut seen = std::collections::BTreeMap::new();
    for e in entries {
        let Some(rest) = e.path.strip_prefix(&prefix) else {
            continue;
        };
        if rest.is_empty() {
            continue;
        }
        match rest.split_once('/') {
            Some((dir, _)) => {
                seen.insert(dir.to_string(), true);
            }
            None => {
                seen.entry(rest.to_string()).or_insert(e.dir);
            }
        }
    }
    let mut out: Vec<(String, bool)> = seen.into_iter().collect();
    out.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then(a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });
    out
}

fn row(name: &str, line: String, folder: bool) -> FItem {
    let (ic, tint) = kinds::icon(name, folder);
    FItem {
        name: name.into(),
        line: line.into(),
        icon: icon(ic),
        tint: slint::Color::from_rgb_u8((tint >> 16) as u8, (tint >> 8) as u8, tint as u8),
        chosen: false,
        thumb: Image::default(),
        has_thumb: false,
    }
}

fn show_list(win: &FilesWindow, st: &mut Ui) {
    win.set_ls_busy(false);
    match st.m.list.as_mut() {
        Some(List::Archive {
            path,
            inside,
            entries,
            shown,
            ..
        }) => {
            *shown = children(entries, inside);
            let rows: Vec<FItem> = shown
                .iter()
                .map(|(n, d)| {
                    let full = if inside.is_empty() {
                        n.clone()
                    } else {
                        format!("{inside}/{n}")
                    };
                    let size = entries
                        .iter()
                        .find(|e| e.path == full)
                        .map_or(0, |e| e.size);
                    let line = if *d {
                        w("f2_folder")
                    } else {
                        files::size::words(size as i64)
                    };
                    row(n, line, *d)
                })
                .collect();
            win.set_ls_title(name_of(path).into());
            win.set_ls_line(
                if inside.is_empty() {
                    fill(
                        "f2_n_files",
                        &[&entries.iter().filter(|e| !e.dir).count().to_string()],
                    )
                } else {
                    inside.clone()
                }
                .into(),
            );
            win.set_ls_items(ModelRc::new(VecModel::from(rows)));
            win.set_ls_empty(w("c_empty_folder").into());
            win.set_ls_actions(tabs(&[("ar_extract_all", "fl-download")]));
            win.set_ls_has_more(false);
        }
        Some(List::Cloud {
            name,
            folder,
            items,
            ..
        }) => {
            let rows: Vec<FItem> = items
                .iter()
                .map(|i| {
                    row(
                        &i.name,
                        if i.folder {
                            w("f2_folder")
                        } else {
                            files::size::words(i.size as i64)
                        },
                        i.folder,
                    )
                })
                .collect();
            win.set_ls_title(name.clone().into());
            win.set_ls_line(
                if folder.trim_matches('/').is_empty() {
                    String::new()
                } else {
                    folder.trim_matches('/').to_string()
                }
                .into(),
            );
            win.set_ls_items(ModelRc::new(VecModel::from(rows)));
            win.set_ls_empty(w("c_empty_folder").into());
            win.set_ls_actions(tabs(&[
                ("f2_upload", "fl-send"),
                ("c_new_folder", "fl-folder"),
                ("f2_refresh", "sync"),
            ]));
            win.set_ls_has_more(false);
        }
        Some(List::People { people, files }) => {
            let rows: Vec<FItem> = people
                .iter()
                .map(|p| FItem {
                    name: p.name.as_str().into(),
                    line: if p.keys.is_empty() {
                        w("f2_no_phone_with_files")
                    } else {
                        String::new()
                    }
                    .into(),
                    icon: icon("person"),
                    tint: slint::Color::from_rgb_u8(0x1E, 0x6B, 0x47),
                    chosen: false,
                    thumb: Image::default(),
                    has_thumb: false,
                })
                .collect();
            win.set_ls_title(w("f2_send_to").into());
            win.set_ls_line(fill("f2_n_files", &[&files.len().to_string()]).into());
            win.set_ls_items(ModelRc::new(VecModel::from(rows)));
            win.set_ls_empty(w("f2_nobody").into());
            win.set_ls_actions(ModelRc::new(VecModel::from(Vec::<Tab>::new())));
            win.set_ls_has_more(false);
        }
        Some(List::Parcels(list)) => {
            let rows: Vec<FItem> = list
                .iter()
                .map(|(p, n)| {
                    let mut r = row(
                        n,
                        fill(
                            "f2_from",
                            &[&p.from_name, &files::size::words(p.size as i64)],
                        ),
                        false,
                    );
                    r.name = n.as_str().into();
                    r
                })
                .collect();
            win.set_ls_title(w("f2_waiting").into());
            win.set_ls_line(SharedString::new());
            win.set_ls_items(ModelRc::new(VecModel::from(rows)));
            win.set_ls_empty(w("f2_nothing_waiting").into());
            win.set_ls_actions(tabs(&[("f2_refresh", "sync")]));
            win.set_ls_has_more(false);
        }
        None => {}
    }
    win.set_screen(18);
}

fn list_busy(win: &FilesWindow, line: &str) {
    win.set_ls_busy(true);
    win.set_ls_busy_line(line.into());
}

fn extract(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    only: Option<String>,
    open_after: bool,
) {
    let Some(List::Archive { path, password, .. }) = st.m.list.as_ref() else {
        return;
    };
    let (path, password) = (path.clone(), password.clone());
    st.m.retry_extract = Some((only.clone(), open_after));
    let dest = if open_after {
        let d = scratch(phone, "open");
        let _ = std::fs::remove_dir_all(&d);
        scratch(phone, "open")
    } else {
        archives::out_folder(Path::new(&path))
    };
    let free = phone.free_space(&path);
    let sc = scratch(phone, "archive");
    win.set_busy(true);
    win.set_busy_line(w("decompressing").into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let got = archives::extract(
            Path::new(&path),
            &dest,
            only.as_deref(),
            password.as_deref(),
            &sc,
            free,
            &mut |_| true,
        )
        .map(|n| {
            let target = match &only {
                Some(o) => files::archive::target(&dest, o).unwrap_or_else(|| dest.clone()),
                None => dest.clone(),
            };
            (target, n)
        });
        finish(&weak, Done::Extracted(got, open_after));
    });
}

/// Zips the files chosen into `name` in the folder they're in, locked when a password is given.
fn zip_these(win: &FilesWindow, files: Vec<String>, name: &str, password: Option<String>) {
    let Some(dir) = files
        .first()
        .and_then(|f| Path::new(f).parent())
        .map(Path::to_path_buf)
    else {
        return;
    };
    let mut name = name.trim().to_string();
    if !name.to_lowercase().ends_with(".zip") {
        name.push_str(".zip");
    }
    let dest = archives::free_path(&dir, &name);
    win.set_busy(true);
    win.set_busy_line(w("compressing").into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let src: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        let got = archives::make_zip(&src, &dest, password.as_deref(), &mut |_| true)
            .map(|_| dest.to_string_lossy().into_owned());
        finish(&weak, Done::Zipped(got));
    });
}

pub(crate) fn ask_password(win: &FilesWindow, st: &mut Ui, what: &str, title: &str, body: &str) {
    st.m.password_for = what.into();
    win.set_pw_title(title.into());
    win.set_pw_body(body.into());
    win.set_pw_label(w("c_password").into());
    win.set_pw_problem(SharedString::new());
    win.set_pw_main(w("f2_use").into());
    win.set_pw_cancel(w("cancel").into());
    win.set_pw_text(SharedString::new());
    win.set_dialog(14);
}

/// The password dialog's answer.
pub(crate) fn password(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, text: &str) {
    win.set_dialog(0);
    let what = std::mem::take(&mut st.m.password_for);
    match what.as_str() {
        "folder_pw" => crate::othersync::folder_password(win, st, phone, text),
        "archive" => {
            let retry = st.m.retry_extract.take();
            if let (Some((only, open_after)), Some(List::Archive { password, .. })) =
                (retry, st.m.list.as_mut())
            {
                // the taking out that asked for it goes on with the password
                *password = Some(text.to_string());
                extract(win, st, phone, only, open_after);
            } else if let Some(List::Archive { path, .. }) = st.m.list.as_ref() {
                let p = path.clone();
                open_archive(win, st, phone, &p, Some(text.to_string()));
            }
        }
        p if crate::marks::password(win, st, phone, p, text) => {}
        "zip" => {
            let files = std::mem::take(&mut st.m.pending);
            let name = files.last().cloned().unwrap_or_default();
            let list: Vec<String> = files
                .iter()
                .take(files.len().saturating_sub(1))
                .cloned()
                .collect();
            if !text.is_empty() {
                zip_these(win, list, &name, Some(text.to_string()));
            }
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- clouds

/// Opens a saved cloud or share for browsing.
/// An SMB account's address as the client reads it: the server (or a whole `smb://` address), its port, and the
/// share (with any folder in it).
fn smb_address(a: &files::clouds::CloudAccount) -> String {
    let server = a
        .address
        .trim()
        .trim_start_matches("smb://")
        .trim_start_matches(r"\\");
    let server = server.trim_end_matches(['/', '\\']);
    let share = a.folder.trim().trim_matches(['/', '\\']);
    if share.is_empty() {
        return format!("smb://{server}");
    }
    let port = a.port_or_default();
    format!("smb://{server}:{port}/{share}")
}

pub(crate) fn open_cloud(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) {
    let Some(a) = st.t().cloud(id).cloned() else {
        return;
    };
    let Some(http) = phone.http() else {
        say(win, Some(w("f2_offline")));
        return;
    };
    let secret = phone.secret(&a.secret_name());
    let reach = files_logic::remote::Reach {
        known_key: st.t().state.host_keys.get(id).cloned(),
        tree: if a.kind == files::clouds::CloudType::Saf {
            phone.tree(&a.address)
        } else {
            None
        },
        smb: if a.kind == files::clouds::CloudType::Smb {
            phone.smb(&smb_address(&a), &a.user, secret.as_deref().unwrap_or(""))
        } else {
            None
        },
    };
    st.m.list = Some(List::Cloud {
        id: a.id.clone(),
        name: a.name.clone(),
        folder: String::new(),
        items: Vec::new(),
        place: None,
    });
    push(st, Place::More(format!("cloud:{id}")));
    show_list(win, st);
    list_busy(win, &w("f2_connecting"));
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let now: Arc<dyn Fn() -> i64 + Send + Sync> = Arc::new(crate::now_ms);
        let got = files_logic::remote::open_with(&a, secret, http, now, reach);
        finish(&weak, Done::Opened(a.id.clone(), got));
    });
}

fn cloud_list(win: &FilesWindow, st: &mut Ui, folder: String) {
    let Some(List::Cloud { id, place, .. }) = st.m.list.as_ref() else {
        return;
    };
    let Some(place) = place.clone() else { return };
    let id = id.clone();
    list_busy(win, &w("f2_loading"));
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let got = place.list(&folder);
        finish(&weak, Done::Listed(id, folder, got));
    });
}

fn cloud_place(st: &Ui) -> Option<(Arc<files_logic::remote::Place>, String)> {
    match st.m.list.as_ref() {
        Some(List::Cloud {
            place: Some(p),
            folder,
            ..
        }) => Some((p.clone(), folder.clone())),
        _ => None,
    }
}

/// Fetches a cloud file into the cache (to open) or the Download folder (to keep).
fn cloud_fetch(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, item: RemoteItem, keep: bool) {
    let Some((place, _)) = cloud_place(st) else {
        return;
    };
    let dir = if keep {
        PathBuf::from(format!(
            "{}/Download",
            files_logic::phone::phone_root(phone)
        ))
    } else {
        let d = scratch(phone, "clouds");
        let _ = std::fs::remove_dir_all(&d);
        scratch(phone, "clouds")
    };
    win.set_busy(true);
    win.set_busy_line(fill("f2_fetching", &[&item.name]).into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let safe = plenty_crypto::parcel::safe_name(&item.name, "file");
        let to = archives::free_path(&dir, &safe);
        let got = std::fs::File::create(&to)
            .map_err(|_| w("f2_cant_write"))
            .and_then(|mut f| place.read(&item, &mut f))
            .map(|_| to.to_string_lossy().into_owned());
        if got.is_err() {
            let _ = std::fs::remove_file(&to);
        }
        finish(&weak, Done::Fetched(got, !keep));
    });
}

fn cloud_job(
    win: &FilesWindow,
    st: &Ui,
    line: &str,
    job: impl FnOnce(&files_logic::remote::Place, &str) -> Result<String, String> + Send + 'static,
) {
    let Some((place, folder)) = cloud_place(st) else {
        return;
    };
    win.set_busy(true);
    win.set_busy_line(line.into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let got = job(&place, &folder);
        finish(&weak, Done::Worked(got));
    });
}

// ---------------------------------------------------------------- the scanner and Save scan

struct Scanning {
    photo: Picture,
    quad: Quad,
    found: bool,
    pages: Vec<Picture>,
}

static SCAN: Mutex<Option<Scanning>> = Mutex::new(None);

fn scan_lock() -> std::sync::MutexGuard<'static, Option<Scanning>> {
    SCAN.lock().unwrap_or_else(|e| e.into_inner())
}

static READER: std::sync::OnceLock<Option<plenty_ocr::TextReader>> = std::sync::OnceLock::new();

/// Starts the scanner: a photo from the camera (`from_photos`: one of the phone's photos).
pub(crate) fn scan_start(win: &FilesWindow, phone: &dyn AppPhone, from_photos: bool, keep: bool) {
    if !keep {
        *scan_lock() = None;
    }
    let weak = win.as_weak();
    if from_photos {
        phone.pick_file(
            "image/*",
            Box::new(move |got| {
                if let Some(p) = got {
                    start_scan(weak, p.bytes, keep);
                }
            }),
        );
        return;
    }
    if !phone.allowed("camera") {
        phone.ask("camera");
        say(win, Some(w("f2_camera_needed")));
        return;
    }
    phone.take_photo(Box::new(move |got| {
        if let Some(b) = got {
            start_scan(weak, b, keep);
        }
    }));
}

fn start_scan(weak: slint::Weak<FilesWindow>, bytes: Vec<u8>, keep: bool) {
    std::thread::spawn(move || {
        let got = plenty_ui::picture::decode(
            &bytes,
            &plenty_ui::picture::Read {
                max_side: 2400,
                upright: true,
            },
        );
        let result = got.map_err(|e| e.words().to_string()).map(|photo| {
            let found = scan::find_edges(&photo);
            let quad = found.unwrap_or_else(|| Quad::whole(photo.width, photo.height));
            let mut g = scan_lock();
            let pages = if keep {
                g.take().map(|s| s.pages).unwrap_or_default()
            } else {
                Vec::new()
            };
            *g = Some(Scanning {
                photo,
                quad,
                found: found.is_some(),
                pages,
            });
        });
        finish(&weak, Done::Scanned(result));
    });
}

fn picture_image(p: &Picture) -> Image {
    let px = p.to_rgba();
    Image::from_rgba8(
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&px, p.width, p.height),
    )
}

fn show_scan(win: &FilesWindow, st: &mut Ui) {
    let g = scan_lock();
    let Some(s) = g.as_ref() else { return };
    let [hint, turn, whole, add, again, keep] = scan::tool_words();
    win.set_sc_title(w("f_scan_title").into());
    win.set_sc_hint(hint.into());
    win.set_sc_turn(turn.into());
    win.set_sc_whole(whole.into());
    win.set_sc_add(add.into());
    win.set_sc_again(again.into());
    win.set_sc_keep(w("f2_save_scan").into());
    let _ = keep;
    win.set_sc_photo(picture_image(&s.photo));
    win.set_sc_width(s.photo.width as f32);
    win.set_sc_height(s.photo.height as f32);
    let c: Vec<f32> = s.quad.corners.iter().flat_map(|(x, y)| [*x, *y]).collect();
    win.set_sc_corners(ModelRc::new(VecModel::from(c)));
    let n = s.pages.len() + 1;
    win.set_sc_line(scan::title_line(n, n, s.found).into());
    win.set_sc_can_add(n < 50);
    win.set_sc_busy(false);
    drop(g);
    let here = Place::More("scan".into());
    if st.here != here {
        push(st, here);
    }
    win.set_screen(17);
}

fn scan_name() -> String {
    let t = jiff::Zoned::now();
    format!("Scan {}", t.strftime("%Y-%m-%d %H.%M"))
}

fn reader_ready(phone: &dyn AppPhone) -> bool {
    if let Some(r) = READER.get() {
        return r.is_some();
    }
    let made = match (
        phone.asset(plenty_ocr::DETECTION.name),
        phone.asset(plenty_ocr::RECOGNITION.name),
    ) {
        (Some(d), Some(r)) => plenty_ocr::TextReader::new(d, r).ok(),
        _ => None,
    };
    let ok = made.is_some();
    let _ = READER.set(made);
    ok
}

/// Saves the scan: the pages straightened and cleaned as the Scan settings say (look, format, the words too).
fn save_scan(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, name: &str) {
    let (look, format, words, folder) = {
        let t = st.t();
        (
            t.text(keys::SCAN_LOOK),
            t.text(keys::SCAN_FORMAT),
            t.on(keys::SCAN_TEXT),
            screens::scan_folder(st, phone),
        )
    };
    let read = words && reader_ready(phone);
    win.set_sc_busy(true);
    win.set_sc_busy_line(w("fs_scan_saving").into());
    let weak = win.as_weak();
    let base = if name.trim().is_empty() {
        scan_name()
    } else {
        name.trim().to_string()
    };
    std::thread::spawn(move || {
        let taken = scan_lock().take();
        let Some(s) = taken else { return };
        let grey = look == "GREY" || look == "BLACK_WHITE";
        let mut pages = s.pages;
        pages.push(scan::clean(&scan::straighten(&s.photo, &s.quad, 0), grey));
        let settings = scan::Settings {
            max_pages: 0,
            makes: if format == "pdf" || format.is_empty() {
                scan::Makes::Pdf
            } else {
                scan::Makes::JpegEach
            },
            grey,
            longest_side: 0,
            read_after: read,
            find_edges: true,
        };
        let result = scan::finish(&pages, &settings, &base).and_then(|made| {
            let dir = PathBuf::from(&folder);
            std::fs::create_dir_all(&dir).map_err(|_| w("f2_cant_write"))?;
            let mut first = String::new();
            for m in made {
                let mut name = m.name.clone();
                if format == "png" {
                    name = name.trim_end_matches(".jpg").to_string() + ".png";
                }
                let to = archives::free_path(&dir, &name);
                let bytes = if format == "png" {
                    plenty_ui::picture::decode(
                        &m.bytes,
                        &plenty_ui::picture::Read {
                            max_side: 0,
                            upright: false,
                        },
                    )
                    .ok()
                    .and_then(|p| p.to_png().ok())
                    .unwrap_or(m.bytes)
                } else {
                    m.bytes
                };
                std::fs::write(&to, bytes).map_err(|_| w("f2_cant_write"))?;
                if first.is_empty() {
                    first = to.to_string_lossy().into_owned();
                }
            }
            if read {
                if let Some(r) = READER.get().and_then(Option::as_ref) {
                    let text: Vec<String> = pages
                        .iter()
                        .filter_map(|p| {
                            let rgba = p.to_rgba();
                            r.read_rgba(&rgba, p.width, p.height, plenty_ocr::Layout::Blocks)
                                .ok()
                        })
                        .collect();
                    let to = archives::free_path(&dir, &scan::file_name(&base, "txt"));
                    let _ = std::fs::write(&to, text.join("\n\n"));
                }
            }
            Ok(first)
        });
        finish(&weak, Done::ScanSaved(result));
    });
}

// ---------------------------------------------------------------- Send through Plenty Connect, parcels

/// Send through Plenty Connect: who to send these files to.
pub(crate) fn send_to_people(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    files: Vec<String>,
) {
    let Some(c) = phone.client().filter(|c| c.is_joined()) else {
        say(win, Some(w("f2_join_first")));
        return;
    };
    let files: Vec<String> = files
        .into_iter()
        .filter(|f| Path::new(f).is_file())
        .collect();
    if files.is_empty() {
        say(win, Some(w("f2_files_only")));
        return;
    }
    st.m.list = Some(List::People {
        people: Vec::new(),
        files: files.clone(),
    });
    push(st, Place::More("people".into()));
    show_list(win, st);
    list_busy(win, &w("f2_loading"));
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let got = files_logic::parcels::people(&c);
        finish(&weak, Done::People(files, got));
    });
}

/// Parcels waiting for this phone.
pub(crate) fn show_parcels(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(c) = phone.client().filter(|c| c.is_joined()) else {
        say(win, Some(w("f2_join_first")));
        return;
    };
    if st.here != Place::More("parcels".into()) {
        st.m.list = Some(List::Parcels(Vec::new()));
        push(st, Place::More("parcels".into()));
        show_list(win, st);
    }
    list_busy(win, &w("f2_loading"));
    let k = st.k.clone();
    let weak = win.as_weak();
    // the inbox key made here, where it can be sealed; the thread only reads it
    let _ = files_logic::parcels::inbox(&mut st.t(), phone);
    let phone_secret = phone.secret(&files::clouds::secret_name(files_logic::parcels::PRIVATE));
    std::thread::spawn(move || {
        let got = files_logic::parcels::waiting(&c).map(|list| {
            let mut kept = crate::kept::lock(&k);
            let names = SecretPhone(phone_secret);
            let _ = files_logic::parcels::publish(&mut kept, &names, &c);
            list.into_iter()
                .map(|w| {
                    let n = files_logic::parcels::name_of(&mut kept, &names, &w);
                    (w, n)
                })
                .collect()
        });
        finish(&weak, Done::Parcels(got));
    });
}

/// The phone, off the screen's thread, for the inbox key only (its sealed private half read beforehand).
struct SecretPhone(Option<String>);

impl files_logic::phone::Phone for SecretPhone {
    fn now(&self) -> i64 {
        crate::now_ms()
    }
    fn zone(&self) -> String {
        "UTC".into()
    }
    fn seed(&self) -> Vec<u8> {
        Vec::new()
    }
    fn app_dir(&self) -> Option<PathBuf> {
        None
    }
    fn secret(&self, _name: &str) -> Option<String> {
        self.0.clone()
    }
}

fn pick_up(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) {
    let Some(List::Parcels(list)) = st.m.list.as_ref() else {
        return;
    };
    let Some((parcel, _)) = list.get(i).cloned() else {
        return;
    };
    let Some(c) = phone.client() else { return };
    let dest = {
        let set = st.t().text(keys::SHARE_FOLDER);
        if set.is_empty() {
            format!("{}/Download", files_logic::phone::phone_root(phone))
        } else {
            set
        }
    };
    let free = phone.free_space(&dest);
    let sc = scratch(phone, "parcels");
    let _ = files_logic::parcels::inbox(&mut st.t(), phone);
    let secret = phone.secret(&files::clouds::secret_name(files_logic::parcels::PRIVATE));
    let k = st.k.clone();
    win.set_busy(true);
    win.set_busy_line(w("ps_receiving").into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let mut kept = crate::kept::lock(&k);
        let got = files_logic::parcels::pick_up(
            &mut kept,
            &SecretPhone(secret),
            &c,
            &parcel,
            Path::new(&dest),
            &sc,
            free,
        );
        drop(kept);
        finish(&weak, Done::PickedUp(got));
    });
}

// ---------------------------------------------------------------- choosing files for another app

/// The app was opened to choose files for another app: Files opens at the right place.
pub(crate) fn start_reply(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, asked: Asked) {
    let root = files_logic::phone::phone_root(phone);
    let ringtone = asked.question == Question::Ringtone;
    let make = asked.question == Question::Make;
    st.m.reply = Some(asked);
    if make {
        st.d.choose = Some(screens::Choose::Reply);
        st.d.choose_from = st.places.len();
    }
    let wh = if ringtone {
        Where::Category(Some(kinds::Category::Audio))
    } else {
        Where::Dir(root)
    };
    push(st, Place::Folder(wh.clone()));
    screens::show_folder_at(win, st, phone, wh);
    say(
        win,
        Some(match (make, ringtone) {
            (true, _) => w("f2_reply_make"),
            (_, true) => w("f2_reply_sound"),
            _ => w("f2_reply_choose"),
        }),
    );
}

/// Whether several files may be chosen for another app (the folder's Choose button while selecting).
pub(crate) fn picking_many(st: &Ui) -> bool {
    st.m.reply
        .as_ref()
        .is_some_and(|a| a.question == Question::Choose && a.multiple)
}

/// A file tapped while another app waits for one: handed back (true), or left to open as usual (false).
pub(crate) fn reply_tapped(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    path: &str,
) -> bool {
    let Some(a) = st.m.reply.clone() else {
        return false;
    };
    if a.question == Question::Make {
        return true;
    }
    let mime = kinds::mime_of(&kinds::extension(&name_of(path)));
    if !a.takes(&mime) {
        say(win, Some(w("f2_not_this_kind")));
        return true;
    }
    if !phone.give(&[path.to_string()], &mime, false) {
        say(win, Some(w("f2_cant_give")));
    }
    true
}

/// The chosen files handed back (Choose while selecting).
pub(crate) fn reply_chosen(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    paths: Vec<String>,
) {
    let Some(a) = st.m.reply.clone() else { return };
    let files: Vec<String> = paths
        .into_iter()
        .filter(|p| Path::new(p).is_file())
        .filter(|p| a.takes(&kinds::mime_of(&kinds::extension(&name_of(p)))))
        .collect();
    if files.is_empty() {
        say(win, Some(w("f2_not_this_kind")));
        return;
    }
    let mut mimes: Vec<String> = files
        .iter()
        .map(|p| kinds::mime_of(&kinds::extension(&name_of(p))))
        .collect();
    mimes.sort();
    mimes.dedup();
    let mime = if mimes.len() == 1 {
        mimes.remove(0)
    } else {
        "*/*".into()
    };
    if !phone.give(&files, &mime, false) {
        say(win, Some(w("f2_cant_give")));
    }
}

/// A folder chosen for a new file another app asked to make: its name, then it's handed back.
pub(crate) fn reply_folder(win: &FilesWindow, st: &mut Ui, dest: String) {
    let title =
        st.m.reply
            .as_ref()
            .and_then(|a| a.title.clone())
            .unwrap_or_default();
    st.m.pending = vec![dest];
    ask_text(
        win,
        st,
        "m:reply_name",
        &w("f2_name_new_file"),
        "",
        &w("f2_name"),
        &title,
        &w("f2_save"),
    );
}

/// Back with nothing more to go back through while another app waits: it's told nothing was chosen.
pub(crate) fn reply_back(st: &Ui, phone: &dyn AppPhone) -> bool {
    if st.m.reply.is_some() && st.places.len() <= 1 {
        phone.cancel_reply();
        return true;
    }
    false
}

// ---------------------------------------------------------------- files shared into Files

/// Files shared into Files (Share from another app): save them in a folder, or send them on.
pub(crate) fn show_incoming(win: &FilesWindow, st: &mut Ui) {
    if st.m.incoming.is_empty() {
        return;
    }
    let n = st.m.incoming.len();
    menu(
        win,
        st,
        "m:incoming",
        vec![
            (fill("f2_save_n", &[&n.to_string()]), "save".into(), false),
            (w("f2_send_connect"), "connect".into(), false),
        ],
    );
}

// ---------------------------------------------------------------- the list screen's taps

fn list_tapped(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) {
    if crate::third::list_tapped(win, st, phone, i) {
        return;
    }
    match st.m.list.as_mut() {
        Some(List::Archive { inside, shown, .. }) => {
            let Some((name, dir)) = shown.get(i).cloned() else {
                return;
            };
            let full = if inside.is_empty() {
                name
            } else {
                format!("{inside}/{name}")
            };
            if dir {
                *inside = full;
                show_list(win, st);
            } else {
                extract(win, st, phone, Some(full), true);
            }
        }
        Some(List::Cloud { items, .. }) => {
            let Some(item) = items.get(i).cloned() else {
                return;
            };
            if item.folder {
                cloud_list(win, st, item.id);
            } else {
                cloud_fetch(win, st, phone, item, false);
            }
        }
        Some(List::People { people, files }) => {
            let Some(p) = people.get(i).cloned() else {
                return;
            };
            if p.keys.is_empty() {
                say(win, Some(fill("f2_no_phone_yet", &[&p.name])));
                return;
            }
            let files = files.clone();
            st.m.pending = files.clone();
            st.page_rows = vec![p.id.clone()];
            confirm(
                win,
                st,
                "m:send",
                &fill("f2_send_to_person", &[&p.name]),
                &fill("f2_send_body", &[&files.len().to_string(), &p.name]),
                &w("f2_send"),
                &w("cancel"),
                false,
            );
        }
        Some(List::Parcels(list)) => {
            let Some((_, n)) = list.get(i).cloned() else {
                return;
            };
            st.page_rows = vec![i.to_string()];
            menu(
                win,
                st,
                "m:parcel",
                vec![
                    (fill("f2_save_named", &[&n]), "save".into(), false),
                    (w("f2_turn_down"), "turn_down".into(), true),
                ],
            );
        }
        None => {}
    }
}

fn list_back(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    if crate::third::list_back(win, st, phone) {
        return;
    }
    match st.m.list.as_mut() {
        Some(List::Archive { inside, .. }) if !inside.is_empty() => {
            *inside = inside
                .rsplit_once('/')
                .map_or(String::new(), |(p, _)| p.to_string());
            show_list(win, st);
        }
        Some(List::Cloud {
            folder,
            place: Some(p),
            ..
        }) if p.up(folder).is_some() => {
            let up = p.up(folder).unwrap_or_default();
            cloud_list(win, st, up);
        }
        _ => {
            st.m.list = None;
            go_back(win, st, phone);
        }
    }
}

fn list_action(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: i32) {
    if crate::third::list_action(win, st, phone, i) {
        return;
    }
    match st.m.list.as_ref() {
        Some(List::Archive { .. }) => extract(win, st, phone, None, false),
        Some(List::Cloud { folder, .. }) => match i {
            0 => {
                let weak = win.as_weak();
                phone.pick_file(
                    "*/*",
                    Box::new(move |got| {
                        if let Some(p) = got {
                            crate::hand_in(&weak, "m:upload", vec![p]);
                        }
                    }),
                );
            }
            1 => ask_text(
                win,
                st,
                "m:cloud_folder",
                &w("c_new_folder"),
                "",
                &w("f2_name"),
                "",
                &w("f2_make"),
            ),
            _ => {
                let f = folder.clone();
                cloud_list(win, st, f);
            }
        },
        Some(List::Parcels(_)) => show_parcels(win, st, phone),
        _ => {}
    }
}

fn list_held(win: &FilesWindow, st: &mut Ui, i: usize) {
    if let Some(List::Cloud { items, .. }) = st.m.list.as_ref() {
        let Some(item) = items.get(i) else { return };
        st.page_rows = vec![i.to_string()];
        let mut m = vec![];
        if !item.folder {
            m.push((w("f2_download"), "download".to_string(), false));
        }
        m.push((w("c_rename"), "rename".into(), false));
        m.push((w("f2_delete"), "delete".into(), true));
        menu(win, st, "m:cloud_item", m);
    }
}

fn picked_row(st: &Ui) -> Option<usize> {
    st.page_rows.first().and_then(|r| r.parse().ok())
}

fn cloud_item(st: &Ui) -> Option<RemoteItem> {
    let i = picked_row(st)?;
    match st.m.list.as_ref() {
        Some(List::Cloud { items, .. }) => items.get(i).cloned(),
        _ => None,
    }
}

// ---------------------------------------------------------------- hooks from the rest of the app

/// A ⋮ item picked on one of these screens (true: handled).
pub(crate) fn menu_picked(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    if crate::marks::menu_picked(win, st, phone, what, v)
        || crate::third::menu_picked(win, st, phone, what, v)
    {
        return true;
    }
    match (what, v) {
        ("m:reader", "top") => jump(win, 0.0),
        ("m:reader", part) => {
            let Some(i) = part
                .strip_prefix("part:")
                .and_then(|i| i.parse::<usize>().ok())
            else {
                return true;
            };
            if let Some(r) = st.m.reader.as_ref() {
                let total = r.plain.len().max(1);
                if let Some((at, _)) = r.parts.get(i) {
                    jump(win, *at as f32 / total as f32);
                }
                if r.book {
                    let key = files::misc::book_key(&r.path);
                    let mut t = st.t();
                    t.state.books.insert(key, i as i64);
                    let _ = t.save_state();
                }
            }
        }
        ("m:cloud_item", "download") => {
            if let Some(item) = cloud_item(st) {
                cloud_fetch(win, st, phone, item, true);
            }
        }
        ("m:cloud_item", "rename") => {
            if let Some(item) = cloud_item(st) {
                ask_text(
                    win,
                    st,
                    "m:cloud_rename",
                    &w("c_rename"),
                    "",
                    &w("f2_name"),
                    &item.name,
                    &w("c_rename"),
                );
            }
        }
        ("m:cloud_item", "delete") => {
            if let Some(item) = cloud_item(st) {
                confirm(
                    win,
                    st,
                    "m:cloud_delete",
                    &w("f2_delete_for_good"),
                    &fill("f2_delete_cloud_body", &[&item.name]),
                    &w("f2_delete"),
                    &w("cancel"),
                    true,
                );
            }
        }
        ("m:parcel", "save") => {
            if let Some(i) = picked_row(st) {
                pick_up(win, st, phone, i);
            }
        }
        ("m:parcel", "turn_down") => {
            let Some(i) = picked_row(st) else { return true };
            let Some(List::Parcels(list)) = st.m.list.as_ref() else {
                return true;
            };
            if let (Some((p, _)), Some(c)) = (list.get(i).cloned(), phone.client()) {
                let weak = win.as_weak();
                std::thread::spawn(move || {
                    let got = files_logic::parcels::turn_down(&c, &p).map(|_| w("f2_turned_down"));
                    finish(&weak, Done::Worked(got));
                });
            }
        }
        ("m:incoming", "save") => {
            let list = st.m.incoming.clone();
            let root = files_logic::phone::phone_root(phone);
            st.d.choose = Some(screens::Choose::Save(list));
            st.d.choose_from = st.places.len();
            push(st, Place::Folder(Where::Dir(root.clone())));
            screens::show_folder_at(win, st, phone, Where::Dir(root));
        }
        ("m:incoming", "connect") => {
            let list = st.m.incoming.clone();
            send_to_people(win, st, phone, list);
        }
        ("selection", "zip") | ("selection", "zip_locked") => {
            let list = screens::chosen_paths(st);
            let first = list
                .first()
                .map(|p| {
                    let n = name_of(p);
                    n.rsplit_once('.').map_or(n.clone(), |(s, _)| s.to_string())
                })
                .unwrap_or_default();
            st.m.pending = list;
            st.d.selecting = false;
            ask_text(
                win,
                st,
                if v == "zip" { "m:zip" } else { "m:zip_locked" },
                &w("compress_as"),
                "",
                &w("f2_name"),
                &format!("{first}.zip"),
                &w("compress"),
            );
        }
        ("selection", "connect") => {
            let list = screens::chosen_paths(st);
            st.d.selecting = false;
            send_to_people(win, st, phone, list);
        }
        _ => return false,
    }
    true
}

/// A line of words given on one of these screens (true: handled).
pub(crate) fn text_done(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    text: &str,
) -> bool {
    match what {
        "m:pdf_page" => {
            win.set_dialog(0);
            if let (Some((p, _, n)), Ok(page)) = (st.m.pdf.clone(), text.trim().parse::<usize>()) {
                if (1..=n).contains(&page) {
                    st.m.pdf = Some((p, page - 1, n));
                    show_pdf(win, st, phone);
                }
            }
        }
        "m:zip" => {
            win.set_dialog(0);
            let list = std::mem::take(&mut st.m.pending);
            if !text.trim().is_empty() {
                zip_these(win, list, text, None);
            }
        }
        "m:zip_locked" => {
            win.set_dialog(0);
            let mut list = std::mem::take(&mut st.m.pending);
            list.push(text.to_string());
            st.m.pending = list;
            ask_password(win, st, "zip", &w("f2_lock_zip"), &w("f2_lock_zip_body"));
        }
        "m:scan_name" => {
            win.set_dialog(0);
            save_scan(win, st, phone, text);
        }
        "m:reply_name" => {
            let name = plenty_crypto::parcel::safe_name(text.trim(), "");
            if name.is_empty() {
                say(win, Some(w("f2_name_needed")));
                return true;
            }
            let dest = st.m.pending.first().cloned().unwrap_or_default();
            let path = archives::free_path(Path::new(&dest), &name);
            let mime =
                st.m.reply
                    .as_ref()
                    .map(Asked::new_file_type)
                    .unwrap_or_else(|| "application/octet-stream".into());
            if !phone.give(&[path.to_string_lossy().into_owned()], &mime, true) {
                say(win, Some(w("f2_cant_give")));
            }
        }
        "m:cloud_folder" => {
            win.set_dialog(0);
            let name = text.trim().to_string();
            if name.is_empty() {
                return true;
            }
            cloud_job(win, st, &w("f2_working"), move |p, folder| {
                p.make_folder(folder, &name).map(|_| String::new())
            });
        }
        "m:cloud_rename" => {
            win.set_dialog(0);
            let name = text.trim().to_string();
            if let Some(item) = cloud_item(st).filter(|_| !name.is_empty()) {
                cloud_job(win, st, &w("f2_working"), move |p, _| {
                    p.rename(&item, &name).map(|_| String::new())
                });
            }
        }
        _ => return false,
    }
    true
}

/// A question answered yes on one of these screens (true: handled).
pub(crate) fn confirmed(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) -> bool {
    match what {
        "m:cloud_delete" => {
            if let Some(item) = cloud_item(st) {
                cloud_job(win, st, &w("f2_working"), move |p, _| {
                    p.delete(&item).map(|_| String::new())
                });
            }
        }
        "m:send" => {
            let files = std::mem::take(&mut st.m.pending);
            let id = st.page_rows.first().cloned().unwrap_or_default();
            let Some(List::People { people, .. }) = st.m.list.as_ref() else {
                return true;
            };
            let Some(person) = people.iter().find(|p| p.id == id).cloned() else {
                return true;
            };
            let Some(c) = phone.client() else { return true };
            let sc = scratch(phone, "parcels");
            win.set_busy(true);
            win.set_busy_line(fill("f2_sending", &[&person.name]).into());
            let weak = win.as_weak();
            std::thread::spawn(move || {
                let mut sent = 0usize;
                let mut problem = None;
                for f in &files {
                    match files_logic::parcels::send(&c, Path::new(f), &name_of(f), &person, &sc) {
                        Ok(()) => sent += 1,
                        Err(e) => {
                            problem = Some(e);
                            break;
                        }
                    }
                }
                finish(&weak, Done::Sent(problem.map_or(Ok(sent), Err)));
            });
        }
        _ => return false,
    }
    true
}

/// Work done, or a file handed in, for these screens (true: handled).
pub(crate) fn file_in(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, tag: &str) -> bool {
    match tag {
        "m:done" => {
            let done: Vec<Done> = DONE
                .lock()
                .map(|mut q| std::mem::take(&mut *q))
                .unwrap_or_default();
            for d in done {
                done_one(win, st, phone, d);
            }
        }
        "m:move" => {
            if let Some(f) = crate::taken_in().into_iter().next() {
                bring_in(win, st, phone, &f.bytes);
            }
        }
        t if t.starts_with("m:move_code:") => {
            let code = t.trim_start_matches("m:move_code:").to_string();
            let Some(offer) = plenty_backup::lan::Offer::parse(&code) else {
                say(win, Some(w("plenty_move_failed")));
                return true;
            };
            win.set_busy(true);
            win.set_busy_line(w("f2_loading").into());
            let weak = win.as_weak();
            std::thread::spawn(move || {
                let mut got = Vec::new();
                let ok = plenty_backup::lan::receive(&offer, &mut got).is_ok();
                let got = if ok { got } else { Vec::new() };
                crate::hand_in(
                    &weak,
                    "m:move",
                    vec![crate::Picked {
                        bytes: got,
                        name: String::new(),
                        mime: String::new(),
                    }],
                );
            });
        }
        "m:upload" => {
            let got = crate::taken_in();
            let Some(f) = got.into_iter().next() else {
                return true;
            };
            let name = plenty_crypto::parcel::safe_name(
                if f.name.is_empty() { "file" } else { &f.name },
                "file",
            );
            cloud_job(
                win,
                st,
                &fill("f2_sending_up", &[&name]),
                move |p, folder| {
                    let size = f.bytes.len() as u64;
                    p.write(folder, &name, size, &mut std::io::Cursor::new(f.bytes))
                        .map(|_| String::new())
                },
            );
        }
        _ => return false,
    }
    true
}

fn done_one(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, d: Done) {
    win.set_busy(false);
    match d {
        Done::Reader(path, got) => match got {
            Ok((doc, md)) => show_reader(win, st, path, doc, md),
            Err(e) => say(win, Some(e)),
        },
        Done::Archive(path, password, got) => match got {
            Ok(entries) => {
                st.m.list = Some(List::Archive {
                    path: path.clone(),
                    inside: String::new(),
                    entries,
                    password,
                    shown: Vec::new(),
                });
                let here = Place::More(format!("archive:{path}"));
                if st.here != here {
                    push(st, here);
                }
                show_list(win, st);
            }
            Err(archives::Problem::Password) => {
                st.m.list = Some(List::Archive {
                    path,
                    inside: String::new(),
                    entries: Vec::new(),
                    password: None,
                    shown: Vec::new(),
                });
                ask_password(
                    win,
                    st,
                    "archive",
                    &w("f2_archive_locked_title"),
                    &w("f2_archive_locked"),
                );
            }
            Err(e) => say(win, Some(e.words().to_string())),
        },
        Done::Extracted(got, open_after) => match got {
            Ok((path, n)) => {
                st.m.retry_extract = None;
                let p = path.to_string_lossy().into_owned();
                if open_after {
                    screens::open_file(win, st, phone, &p);
                } else {
                    phone.media_changed(std::slice::from_ref(&p));
                    say(
                        win,
                        Some(fill("f2_taken_out", &[&n.to_string(), &name_of(&p)])),
                    );
                    screens::open_folder(win, st, phone, &p);
                }
            }
            Err(archives::Problem::Password) => {
                ask_password(
                    win,
                    st,
                    "archive",
                    &w("f2_archive_locked_title"),
                    &w("f2_archive_locked"),
                );
            }
            Err(e) => say(win, Some(e.words().to_string())),
        },
        Done::Zipped(got) => match got {
            Ok(p) => {
                phone.media_changed(std::slice::from_ref(&p));
                say(win, Some(w("compression_successful")));
                crate::refresh(win, st, phone);
            }
            Err(e) => say(win, Some(e.words().to_string())),
        },
        Done::Opened(id, got) => {
            let Some(List::Cloud {
                id: open, place, ..
            }) = st.m.list.as_mut()
            else {
                return;
            };
            if *open != id {
                return;
            }
            match got {
                Ok(p) => {
                    let root = p.root();
                    *place = Some(Arc::new(p));
                    cloud_list(win, st, root);
                }
                Err(e) => {
                    win.set_ls_busy(false);
                    if !crate::third::key_problem(win, st, phone, &id, &e) {
                        say(win, Some(e));
                    }
                }
            }
        }
        Done::Listed(id, folder, got) => {
            let Some(List::Cloud {
                id: open,
                folder: f,
                items,
                ..
            }) = st.m.list.as_mut()
            else {
                return;
            };
            if *open != id {
                return;
            }
            match got {
                Ok(mut list) => {
                    list.sort_by(|a, b| {
                        b.folder
                            .cmp(&a.folder)
                            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                    });
                    *f = folder;
                    *items = list;
                    show_list(win, st);
                }
                Err(e) => {
                    win.set_ls_busy(false);
                    say(win, Some(e));
                }
            }
        }
        Done::Fetched(got, open_after) => match got {
            Ok(p) => {
                if open_after {
                    screens::open_file(win, st, phone, &p);
                } else {
                    phone.media_changed(std::slice::from_ref(&p));
                    say(win, Some(fill("f2_saved_to_downloads", &[&name_of(&p)])));
                }
            }
            Err(e) => say(win, Some(e)),
        },
        Done::Worked(got) => match got {
            Ok(said) => {
                if !said.is_empty() {
                    say(win, Some(said));
                }
                match st.m.list.as_ref() {
                    Some(List::Cloud { folder, .. }) => {
                        let f = folder.clone();
                        cloud_list(win, st, f);
                    }
                    Some(List::Parcels(_)) => show_parcels(win, st, phone),
                    _ => {}
                }
            }
            Err(e) => say(win, Some(e)),
        },
        Done::People(files, got) => match got {
            Ok(people) => {
                st.m.list = Some(List::People { people, files });
                show_list(win, st);
            }
            Err(e) => {
                win.set_ls_busy(false);
                say(win, Some(e));
            }
        },
        Done::Parcels(got) => match got {
            Ok(list) => {
                st.m.list = Some(List::Parcels(list));
                show_list(win, st);
            }
            Err(e) => {
                win.set_ls_busy(false);
                say(win, Some(e));
            }
        },
        Done::Sent(got) => match got {
            Ok(n) => {
                say(win, Some(fill("f2_sent", &[&n.to_string()])));
                st.m.list = None;
                go_back(win, st, phone);
            }
            Err(e) => say(win, Some(e)),
        },
        Done::PickedUp(got) => match got {
            Ok(p) => {
                let s = p.to_string_lossy().into_owned();
                phone.media_changed(std::slice::from_ref(&s));
                phone.notify(7301, &w("f2_file_arrived"), &name_of(&s));
                say(win, Some(fill("f2_saved_named_to", &[&name_of(&s)])));
                show_parcels(win, st, phone);
            }
            Err(e) => say(win, Some(e)),
        },
        Done::Scanned(got) => match got {
            Ok(()) => show_scan(win, st),
            Err(e) => say(win, Some(e)),
        },
        Done::ScanSaved(got) => {
            win.set_sc_busy(false);
            match got {
                Ok(p) => {
                    phone.media_changed(std::slice::from_ref(&p));
                    say(win, Some(fill("f2_scan_saved", &[&name_of(&p)])));
                    crate::to_tabs(win, st, phone, 2);
                }
                Err(e) => say(win, Some(e)),
            }
        }
        Done::Thumbs(list) => {
            for (p, wd, ht, rgba) in list {
                let img = Image::from_rgba8(
                    slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, wd, ht),
                );
                st.m.thumbs.insert(p, img);
            }
            if win.get_screen() == 3 {
                screens::show_folder(win, st, phone);
            }
        }
    }
}

/// Shows one of these places again (Back landed on it).
pub(crate) fn show_again(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, key: &str) {
    if crate::third::show_again(win, st, phone, key) || crate::marks::show_again(win, st, key) {
        return;
    }
    if key.starts_with("reader:") && st.m.reader.is_some() {
        win.set_screen(16);
    } else if key == "pdf" && st.m.pdf.is_some() {
        show_pdf(win, st, phone);
    } else if (key.starts_with("archive:")
        || key.starts_with("cloud:")
        || key == "people"
        || key == "parcels")
        && st.m.list.is_some()
    {
        show_list(win, st);
    } else {
        go_back(win, st, phone);
    }
}

// ---------------------------------------------------------------- Transfer between devices

/// Transfer between devices' rows (Plenty Core's page): out to a file, shared, or to a phone nearby; in from a file
/// or a phone nearby's code (true: handled).
pub(crate) fn settings_action(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: &str,
) -> bool {
    match id {
        "move_save" | "move_share" => {
            let out = files_logic::data::transfer(&st.t(), phone);
            match out {
                Ok((name, bytes)) => {
                    if id == "move_share" {
                        if let Err(e) =
                            phone.share_files(&[(name, "application/zip".into(), bytes)])
                        {
                            say(win, Some(e));
                        }
                    } else {
                        let weak = win.as_weak();
                        phone.save_file(
                            &name,
                            "application/zip",
                            bytes,
                            Box::new(move |ok| {
                                let _ = slint::invoke_from_event_loop(move || {
                                    if let Some(win) = weak.upgrade() {
                                        win.set_can_undo(false);
                                        win.set_message(
                                            if ok {
                                                w("plenty_settings_saved")
                                            } else {
                                                w("plenty_move_failed")
                                            }
                                            .into(),
                                        );
                                    }
                                });
                            }),
                        );
                    }
                }
                Err(e) => say(win, Some(e)),
            }
        }
        "move_from_file" => {
            let weak = win.as_weak();
            phone.pick_file(
                "*/*",
                Box::new(move |got| {
                    if let Some(p) = got {
                        crate::hand_in(&weak, "m:move", vec![p]);
                    }
                }),
            );
        }
        "move_nearby" => {
            let Some((host, package)) = phone.nearby() else {
                say(win, Some(w("plenty_move_no_wifi")));
                return true;
            };
            let Ok((_, bytes)) = files_logic::data::transfer(&st.t(), phone) else {
                return true;
            };
            match plenty_backup::lan::send(&host, &package, "Plenty Files", bytes) {
                Ok((offer, sender)) => {
                    if let Some((wd, ht, px)) = plenty_ui::qr::rgba(&offer.link(), 6) {
                        win.set_qr(Image::from_rgba8(slint::SharedPixelBuffer::<
                            slint::Rgba8Pixel,
                        >::clone_from_slice(
                            &px, wd, ht
                        )));
                    }
                    win.set_qr_title(w("plenty_move_nearby").into());
                    win.set_qr_label(w("plenty_move_nearby_qr").into());
                    win.set_qr_hint(fill("plenty_move_nearby_hint", &["Plenty Files"]).into());
                    win.set_dialog(9);
                    let weak = win.as_weak();
                    std::thread::spawn(move || {
                        let sent = sender.join().unwrap_or(false);
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(win) = weak.upgrade() {
                                if win.get_dialog() == 9 {
                                    win.set_dialog(0);
                                }
                                if sent {
                                    win.set_message(w("plenty_move_nearby_done").into());
                                }
                            }
                        });
                    });
                }
                Err(_) => say(win, Some(w("plenty_move_no_wifi"))),
            }
        }
        "move_scan" => {
            if !phone.allowed("camera") {
                phone.ask("camera");
            }
            let weak = win.as_weak();
            phone.scan_code(
                &w("plenty_move_scan"),
                Box::new(move |code| {
                    let Some(code) = code else { return };
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = weak.upgrade() {
                            win.invoke_file_in(format!("m:move_code:{code}").into());
                        }
                    });
                }),
            );
        }
        _ => return false,
    }
    true
}

fn bring_in(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, bytes: &[u8]) {
    win.set_busy(false);
    let said = {
        let mut t = st.t();
        files_logic::data::bring_in(&mut t, phone, bytes)
    };
    say(win, Some(said.unwrap_or_else(|e| e)));
    crate::refresh(win, st, phone);
}

// ---------------------------------------------------------------- the grid's thumbnails

/// A picture's thumbnail for the grid, when made; asks for the missing ones away from the screen.
pub(crate) fn thumbs_for(
    win: &FilesWindow,
    st: &mut Ui,
    items: &[fsops::Item],
) -> Vec<Option<Image>> {
    let mut missing = Vec::new();
    let out = items
        .iter()
        .map(|i| {
            if i.is_dir
                || kinds::category(&i.name) != kinds::Category::Images
                || i.size > 40 * 1024 * 1024
            {
                return None;
            }
            let t = st.m.thumbs.get(&i.path).cloned();
            if t.is_none() && missing.len() < 60 {
                missing.push(i.path.clone());
            }
            t
        })
        .collect();
    if !missing.is_empty() {
        // keep the cache small: it's only for the folders shown lately
        if st.m.thumbs.len() > 600 {
            st.m.thumbs.clear();
        }
        for p in &missing {
            st.m.thumbs.insert(p.clone(), Image::default());
        }
        let weak = win.as_weak();
        std::thread::spawn(move || {
            let made: Vec<(String, u32, u32, Vec<u8>)> = missing
                .into_iter()
                .filter_map(|p| {
                    let b = std::fs::read(&p).ok()?;
                    let pic = plenty_ui::picture::decode(
                        &b,
                        &plenty_ui::picture::Read {
                            max_side: 256,
                            upright: true,
                        },
                    )
                    .ok()?;
                    Some((p, pic.width, pic.height, pic.to_rgba()))
                })
                .collect();
            finish(&weak, Done::Thumbs(made));
        });
    }
    out
}

// ---------------------------------------------------------------- search inside documents, and the start

/// Brings the index of documents' words up to date in the background, when search inside documents is on.
pub(crate) fn start(st: &Ui, phone: &dyn AppPhone) {
    if !st.t().on(keys::SEARCH_INSIDE) || !phone.all_files() {
        return;
    }
    let Some(data) = phone.data_dir() else { return };
    let root = PathBuf::from(files_logic::phone::phone_root(phone));
    let hidden = st.t().show_hidden();
    std::thread::spawn(move || {
        files_logic::docsearch::update(&data, &root, hidden, &|| true);
    });
}

/// Files found by what they say, for Browse's search.
pub(crate) fn found_inside(st: &Ui, phone: &dyn AppPhone, query: &str) -> Vec<fsops::Item> {
    if !st.t().on(keys::SEARCH_INSIDE) || query.trim().chars().count() < 3 {
        return Vec::new();
    }
    phone
        .data_dir()
        .map(|d| files_logic::docsearch::search(&d, query, 100))
        .unwrap_or_default()
}

// ---------------------------------------------------------------- wiring

/// Wires these screens.
pub(crate) fn wire(
    win: &FilesWindow,
    st: &std::rc::Rc<std::cell::RefCell<Ui>>,
    phone: &std::rc::Rc<dyn AppPhone>,
) {
    use crate::{on, take};
    on!(win, st, phone, on_rd_back, || {
        let mut s = take!(st);
        s.m.reader = None;
        go_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_rd_action, |i| {
        let mut s = take!(st);
        let Some(path) = s.m.reader.as_ref().map(|r| r.path.clone()) else {
            return;
        };
        let mime = kinds::mime_of(&kinds::extension(&name_of(&path)));
        match i {
            0 => {
                let _ = phone.share_paths(std::slice::from_ref(&path), &mime);
            }
            1 => {
                if !phone.open_file(&path, &mime, true) {
                    say(&win, Some(w("fn_no_app")));
                }
            }
            _ => screens::file_info(&win, &mut s, phone.as_ref(), &path),
        }
    });
    on!(win, st, phone, on_rd_more, || {
        let mut s = take!(st);
        reader_more(&win, &mut s);
    });
    on!(win, st, phone, on_rd_found, |q| {
        let mut s = take!(st);
        reader_found(&win, &mut s, &q);
    });
    on!(win, st, phone, on_rd_step, |forward| {
        let mut s = take!(st);
        reader_step(&win, &mut s, forward);
    });
    on!(win, st, phone, on_rd_link, |u| {
        let u = u.to_string();
        if u.starts_with("https://") {
            phone.open_link(&u);
        }
    });
    // the scanner
    on!(win, st, phone, on_sc_back, || {
        let mut s = take!(st);
        *scan_lock() = None;
        go_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_sc_corner, |i, x, y| {
        let mut g = scan_lock();
        let Some(s) = g.as_mut() else { return };
        s.quad = s.quad.moved(
            usize::try_from(i).unwrap_or(0),
            (x, y),
            s.photo.width,
            s.photo.height,
        );
        let c: Vec<f32> = s.quad.corners.iter().flat_map(|(x, y)| [*x, *y]).collect();
        win.set_sc_corners(ModelRc::new(VecModel::from(c)));
    });
    on!(win, st, phone, on_sc_turn_tapped, || {
        let mut s = take!(st);
        {
            let mut g = scan_lock();
            if let Some(sc) = g.as_mut() {
                sc.quad = sc.quad.turned(sc.photo.height);
                sc.photo = scan::turn(&sc.photo);
            }
        }
        show_scan(&win, &mut s);
    });
    on!(win, st, phone, on_sc_whole_tapped, || {
        let mut s = take!(st);
        {
            let mut g = scan_lock();
            if let Some(sc) = g.as_mut() {
                sc.quad = Quad::whole(sc.photo.width, sc.photo.height);
            }
        }
        show_scan(&win, &mut s);
    });
    on!(win, st, phone, on_sc_add_tapped, || {
        {
            let mut g = scan_lock();
            if let Some(sc) = g.as_mut() {
                let page = scan::clean(&scan::straighten(&sc.photo, &sc.quad, 0), false);
                sc.pages.push(page);
            }
        }
        scan_start(&win, phone.as_ref(), false, true);
    });
    on!(win, st, phone, on_sc_again_tapped, || {
        scan_start(&win, phone.as_ref(), false, true);
    });
    on!(win, st, phone, on_sc_keep_tapped, || {
        let mut s = take!(st);
        let name = scan_name();
        ask_text(
            &win,
            &mut s,
            "m:scan_name",
            &w("f2_save_scan"),
            "",
            &w("f2_name"),
            &name,
            &w("f2_save"),
        );
    });
    // the list screen
    on!(win, st, phone, on_ls_back, || {
        let mut s = take!(st);
        list_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_ls_tapped, |i| {
        let mut s = take!(st);
        list_tapped(
            &win,
            &mut s,
            phone.as_ref(),
            usize::try_from(i).unwrap_or(usize::MAX),
        );
    });
    on!(win, st, phone, on_ls_held, |i| {
        let mut s = take!(st);
        list_held(&win, &mut s, usize::try_from(i).unwrap_or(usize::MAX));
    });
    on!(win, st, phone, on_ls_action, |i| {
        let mut s = take!(st);
        list_action(&win, &mut s, phone.as_ref(), i);
    });
    on!(win, st, phone, on_ls_more, || {});
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_archives_folders_from_its_paths() {
        let e = |p: &str, dir: bool| Entry {
            path: p.into(),
            size: 1,
            dir,
            locked: false,
        };
        let entries = vec![
            e("b.txt", false),
            e("Trip/day 1/a.jpg", false),
            e("Trip", true),
            e("A.txt", false),
        ];
        assert_eq!(
            children(&entries, ""),
            vec![
                ("Trip".to_string(), true),
                ("A.txt".to_string(), false),
                ("b.txt".to_string(), false)
            ]
        );
        assert_eq!(
            children(&entries, "Trip"),
            vec![("day 1".to_string(), true)]
        );
        assert_eq!(escape("a*b_[c]"), "a\\*b\\_\\[c\\]");
    }
}
