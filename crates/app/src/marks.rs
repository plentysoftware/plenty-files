//! Marking up a PDF (0.20.4's Tools › Mark it up and More: `PdfActivity`, `PdfMarkActivity`, `MarkView`,
//! `Signatures`, `PdfFormDialog`), on the working copy [`crate::third`] keeps, with Undo and Save as before, through
//! `files_logic::pdfedit`:
//!
//! - **Draw, Highlight, Text, Sign**: one page, full screen, its tools on the bottom bar and their colours and sizes
//!   above it. A line follows the finger; a highlight is dragged across; Text and Sign go where you tap (words typed
//!   in, a signature picked or drawn); words and signatures can be dragged, a signature resized by its dot, words
//!   tapped to change or remove. Done writes them into the PDF.
//! - **Signatures**: drawn on a pad with a finger, black or blue, kept on this phone for next time (0.20.4's
//!   `files/signatures`, never backed up or synced) unless the switch is off; forgotten one by one.
//! - **Fill in**: the PDF's own form as a list of questions (words, switches, choices), with "Lock the answers in".
//! - **Make it smaller** (Smaller or Smallest: the pages drawn again as pictures), **Password** (on when it's saved
//!   or shared, or taken off), **Save pages as pictures** (a PNG each, in a new folder), **Print** (Android's print
//!   screen, Plenty Core's `plenty_shell::print`).
//! - A PDF locked with a password asks for it, and opens unlocked as the working copy; the password goes back on
//!   when it's saved or shared.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use files_logic::pdfedit::{self as pe, Field, FieldKind, Mark};
use files_logic::{fill, w};
use plenty_ui::picture::Picture;
use slint::{Color, ComponentHandle, Image, ModelRc, SharedString, VecModel};

use crate::{
    ask_text, confirm, go_back, icon, menu, push, say, AppPhone, FField, FilesWindow, PMark, Place,
    PmRow, Tab, Ui,
};

/// 0.20.4's inks: black, navy, red, green.
const INKS: [u32; 4] = [0x000000, 0x1A3A8A, 0xC62828, 0x1E6B47];
/// 0.20.4's highlighters: yellow, green, pink, blue.
const MARKERS: [u32; 4] = [0xFFE14D, 0x8EF0A0, 0xFF9EC7, 0x8FD3FF];
/// Thin, Medium, Thick (fractions of the page's width).
const THICKNESS: [f32; 3] = [0.0025, 0.004, 0.008];
/// Small, Medium, Large (fractions of the page's width).
const TEXT_SIZES: [f32; 3] = [0.018, 0.024, 0.034];
/// How far a finger moves before it's a drag, not a tap (a fraction of the page).
const SLOP: f32 = 0.012;
/// How wide a signature goes on (a fraction of the page's width).
const SIGNATURE_WIDTH: f32 = 0.32;
/// How many pixels across the signature pad is drawn at.
const PAD_PIXELS: u32 = 1200;

/// The mark-up screen's place.
const HERE: &str = "mk";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tool {
    #[default]
    Draw,
    Highlight,
    Text,
    Sign,
}

impl Tool {
    fn index(self) -> i32 {
        match self {
            Tool::Draw => 0,
            Tool::Highlight => 1,
            Tool::Text => 2,
            Tool::Sign => 3,
        }
    }

    fn at(i: i32) -> Tool {
        match i {
            1 => Tool::Highlight,
            2 => Tool::Text,
            3 => Tool::Sign,
            _ => Tool::Draw,
        }
    }

    fn of(key: &str) -> Option<Tool> {
        Some(match key {
            "draw" => Tool::Draw,
            "highlight" => Tool::Highlight,
            "text" => Tool::Text,
            "sign" => Tool::Sign,
            _ => return None,
        })
    }
}

/// What dialog 41 is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Choosing {
    #[default]
    Nothing,
    Shrink,
    Signatures,
    Leave,
}

/// A mark being moved, or a signature resized.
#[derive(Debug, Clone, Copy)]
struct Drag {
    index: usize,
    resizing: bool,
    last: (f32, f32),
}

/// One page being marked up.
struct Markup {
    path: String,
    page: usize,
    n: usize,
    /// The page's height over its width.
    ratio: f32,
    picture: Option<Image>,
    tool: Tool,
    ink: usize,
    marker: usize,
    thick: usize,
    text_size: usize,
    marks: Vec<Mark>,
    stroke: Option<Vec<(f32, f32)>>,
    boxing: Option<(f32, f32, f32, f32)>,
    drag: Option<Drag>,
    selected: Option<usize>,
    /// Where the finger went down, and whether it's moved since.
    down: (f32, f32),
    moved: bool,
    /// Words being changed.
    editing: Option<usize>,
}

/// The PDF's form, being filled in.
struct FormFill {
    path: String,
    page: usize,
    fields: Vec<Field>,
    values: Vec<String>,
    changed: Vec<bool>,
    lock: bool,
    choosing: Option<usize>,
}

/// What marking up keeps while its screens are open.
#[derive(Default)]
pub(crate) struct Marks {
    mark: Option<Markup>,
    form: Option<FormFill>,
    /// The signature pad's lines, and its ink.
    pad: Vec<Vec<(f32, f32)>>,
    blue: bool,
    /// The signatures listed, and the one asked about forgetting.
    sigs: Vec<PathBuf>,
    forget: Option<PathBuf>,
    /// A PDF that asked for its password.
    locked: Option<String>,
    /// A new password, typed once.
    first: Option<String>,
    choosing: Choosing,
}

// ---------------------------------------------------------------- small pieces

fn colour(c: u32) -> Color {
    Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

fn picture_image(p: &Picture) -> Image {
    Image::from_rgba8(
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
            &p.to_rgba(),
            p.width,
            p.height,
        ),
    )
}

fn page_image(wd: u32, ht: u32, px: &[u32]) -> Image {
    let mut rgba = Vec::with_capacity(px.len() * 4);
    for p in px {
        rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]);
    }
    Image::from_rgba8(
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, wd, ht),
    )
}

/// A line's points as a path, 0 to 1000 across and down.
fn path_of(points: &[(f32, f32)]) -> String {
    let mut s = String::new();
    for (i, (x, y)) in points.iter().enumerate() {
        s.push_str(&format!(
            "{} {:.1} {:.1} ",
            if i == 0 { "M" } else { "L" },
            x * 1000.0,
            y * 1000.0
        ));
    }
    if let [(x, y)] = points {
        // a dot
        s.push_str(&format!("L {:.1} {:.1}", x * 1000.0 + 0.5, y * 1000.0));
    }
    s
}

/// Drops points too close together to matter, which keeps the PDF small (0.20.4's `simplify`).
fn simplify(points: Vec<(f32, f32)>) -> Vec<(f32, f32)> {
    if points.len() < 3 {
        return points;
    }
    let last = points.last().copied();
    let mut out: Vec<(f32, f32)> = Vec::with_capacity(points.len());
    for p in points {
        let far = out
            .last()
            .is_none_or(|l| (p.0 - l.0).hypot(p.1 - l.1) >= 0.0015);
        if far {
            out.push(p);
        }
    }
    if let Some(l) = last {
        if out.last() != Some(&l) {
            out.push(l);
        }
    }
    out
}

/// About how much room words take, as fractions of the page (width, height).
fn text_box(text: &str, size: f32, ratio: f32) -> (f32, f32) {
    let lines: Vec<&str> = text.split('\n').collect();
    let longest = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0) as f32;
    (
        (longest * size * 0.55).max(size),
        size * (0.25 + lines.len() as f32 * 1.2) / ratio.max(0.05),
    )
}

/// A mark's box on the page (fractions), for words and pictures.
fn bounds(m: &Mark, ratio: f32) -> Option<(f32, f32, f32, f32)> {
    match m {
        Mark::Text {
            x, y, text, size, ..
        } => {
            let (w, h) = text_box(text, *size, ratio);
            Some((*x, *y, w, h))
        }
        Mark::Picture { x, y, w, picture } => Some((
            *x,
            *y,
            *w,
            pe::picture_height(*w, picture) / ratio.max(0.05),
        )),
        _ => None,
    }
}

fn hit(m: &Markup, x: f32, y: f32) -> Option<usize> {
    let slop = 0.02;
    m.marks.iter().enumerate().rev().find_map(|(i, mk)| {
        let (bx, by, bw, bh) = bounds(mk, m.ratio)?;
        ((bx - slop..=bx + bw + slop).contains(&x) && (by - slop..=by + bh + slop).contains(&y))
            .then_some(i)
    })
}

fn rgba_rows(rows: Vec<PmRow>) -> ModelRc<PmRow> {
    ModelRc::new(VecModel::from(rows))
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

fn signatures_dir(phone: &dyn AppPhone) -> Option<PathBuf> {
    phone.app_dir().map(|d| pe::signatures_dir(&d))
}

fn busy(win: &FilesWindow) {
    win.set_busy(true);
    win.set_busy_line(w("pdf_working").into());
}

fn name_of(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

// ---------------------------------------------------------------- the Tools menu

/// Mark it up: the first of the PDF's Tools (0.20.4's order).
pub(crate) fn mark_items() -> Vec<(String, String, bool)> {
    vec![
        (w("pdf_draw"), "draw".into(), false),
        (w("pdf_highlight"), "highlight".into(), false),
        (w("pdf_text"), "text".into(), false),
        (w("pdf_sign"), "sign".into(), false),
        (w("pdf_form"), "form".into(), false),
    ]
}

/// What makes a new file or takes the PDF elsewhere (0.20.4's More).
pub(crate) fn more_items(st: &Ui) -> Vec<(String, String, bool)> {
    let locked = crate::third::pdf_password(st).is_some();
    vec![
        (w("pdf_shrink"), "shrink".into(), false),
        (
            w(if locked {
                "pdf_password_remove_body"
            } else {
                "pdf_password"
            }),
            "password".into(),
            false,
        ),
        (w("pdf_images"), "images".into(), false),
        (w("pdf_print"), "print".into(), false),
    ]
}

/// A menu choice for marking up (true: handled).
pub(crate) fn menu_picked(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    match (what, v) {
        ("t:pdf", "form") => fill_in(win, st),
        ("t:pdf", "shrink") => shrink_choice(win, st),
        ("t:pdf", "password") => password_tool(win, st),
        ("t:pdf", "images") => pictures(win, st, phone),
        ("t:pdf", "print") => print(win, st, phone),
        ("t:pdf", tool) if Tool::of(tool).is_some() => {
            open_markup(win, st, phone, Tool::of(tool).unwrap_or_default());
        }
        ("mk:text", "edit") => {
            let now = st
                .pm
                .mark
                .as_ref()
                .and_then(|m| m.editing.and_then(|i| m.marks.get(i)))
                .and_then(|mk| match mk {
                    Mark::Text { text, .. } => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            ask_words(win, st, &now);
        }
        ("mk:text", "remove") => {
            if let Some(m) = st.pm.mark.as_mut() {
                if let Some(i) = m.editing.take() {
                    if i < m.marks.len() {
                        m.marks.remove(i);
                    }
                    m.selected = None;
                }
            }
            show_markup(win, st);
        }
        ("mk:choice", v) => {
            if let Some(f) = st.pm.form.as_mut() {
                if let (Some(i), Ok(o)) = (f.choosing.take(), v.parse::<usize>()) {
                    let opt = f.fields.get(i).and_then(|x| x.options.get(o)).cloned();
                    if let (Some(opt), Some(val), Some(ch)) =
                        (opt, f.values.get_mut(i), f.changed.get_mut(i))
                    {
                        *val = opt;
                        *ch = true;
                    }
                }
            }
            show_form(win, st);
        }
        _ => return false,
    }
    true
}

// ---------------------------------------------------------------- marking up a page

fn open_markup(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, tool: Tool) {
    let Some((path, page, n)) = crate::third::work_now(st) else {
        return;
    };
    st.pm.mark = Some(Markup {
        path: path.clone(),
        page,
        n,
        ratio: 1.414,
        picture: None,
        tool,
        ink: 0,
        marker: 0,
        thick: 1,
        text_size: 1,
        marks: Vec::new(),
        stroke: None,
        boxing: None,
        drag: None,
        selected: None,
        down: (0.0, 0.0),
        moved: false,
        editing: None,
    });
    // the page's shape before its picture comes, so it doesn't jump
    if let Some((wd, ht)) = std::fs::read(&path)
        .ok()
        .and_then(|b| pe::shown_sizes(&b).ok())
        .and_then(|s| s.get(page).copied())
    {
        if let Some(m) = st.pm.mark.as_mut() {
            m.ratio = ht / wd.max(1.0);
        }
    }
    if st.here != Place::More(HERE.into()) {
        push(st, Place::More(HERE.into()));
    }
    win.set_mk_has_page(false);
    show_markup(win, st);
    win.set_screen(19);
    // the page, drawn away from the screen's thread
    if let Some(d) = phone.pdf_drawer() {
        std::thread::spawn(move || {
            if let Some((wd, ht, px)) = d(path.as_str(), page, 1600) {
                crate::third::later(move |win, st, _| {
                    let Some(m) = st.pm.mark.as_mut() else { return };
                    if m.path != path || m.page != page {
                        return;
                    }
                    m.ratio = ht as f32 / wd.max(1) as f32;
                    let img = page_image(wd, ht, &px);
                    m.picture = Some(img.clone());
                    win.set_mk_ratio(m.ratio);
                    win.set_mk_page(img);
                    win.set_mk_has_page(true);
                    draw_marks(win, m);
                });
            }
        });
    }
}

fn draw_marks(win: &FilesWindow, m: &Markup) {
    let list: Vec<PMark> = m
        .marks
        .iter()
        .enumerate()
        .map(|(i, mk)| {
            let mut p = PMark {
                kind: 0,
                x: 0.0,
                y: 0.0,
                w: 0.0,
                h: 0.0,
                colour: Color::default(),
                path: SharedString::new(),
                stroke: 0.0,
                text: SharedString::new(),
                size: 0.0,
                picture: Image::default(),
                chosen: m.selected == Some(i),
            };
            match mk {
                Mark::Ink {
                    points,
                    colour: c,
                    width,
                } => {
                    p.path = path_of(points).into();
                    p.colour = colour(*c);
                    p.stroke = *width;
                }
                Mark::Highlight {
                    left,
                    top,
                    right,
                    bottom,
                    colour: c,
                } => {
                    p.kind = 1;
                    p.x = *left;
                    p.y = *top;
                    p.w = right - left;
                    p.h = bottom - top;
                    p.colour = colour(*c);
                }
                Mark::Text {
                    text,
                    size,
                    colour: c,
                    ..
                } => {
                    p.kind = 2;
                    p.text = text.as_str().into();
                    p.size = *size;
                    p.colour = colour(*c);
                }
                Mark::Picture { picture, .. } => {
                    p.kind = 3;
                    p.picture = picture_image(picture);
                }
            }
            if let Some((x, y, bw, bh)) = bounds(mk, m.ratio) {
                p.x = x;
                p.y = y;
                p.w = bw;
                p.h = bh;
            }
            p
        })
        .collect();
    win.set_mk_marks(ModelRc::new(VecModel::from(list)));
    win.set_mk_can_undo(!m.marks.is_empty());
}

fn show_markup(win: &FilesWindow, st: &Ui) {
    let Some(m) = st.pm.mark.as_ref() else {
        return;
    };
    let title = fill(
        "pdf_page_of",
        &[&(m.page + 1).to_string(), &m.n.to_string()],
    );
    win.set_mk_title(title.clone().into());
    win.set_mk_page_label(title.into());
    win.set_mk_ratio(m.ratio);
    if let Some(img) = m.picture.clone() {
        win.set_mk_page(img);
        win.set_mk_has_page(true);
    }
    win.set_mk_tools(tabs(&[
        ("pdf_draw", "fl-draw"),
        ("pdf_highlight", "fl-highlight"),
        ("pdf_text", "fl-text"),
        ("pdf_sign", "fl-sign"),
    ]));
    win.set_mk_tool(m.tool.index());
    let (colours, chosen): (&[u32], usize) = match m.tool {
        Tool::Draw | Tool::Text => (&INKS, m.ink),
        Tool::Highlight => (&MARKERS, m.marker),
        Tool::Sign => (&[], 0),
    };
    win.set_mk_colours(ModelRc::new(VecModel::from(
        colours.iter().map(|c| colour(*c)).collect::<Vec<_>>(),
    )));
    win.set_mk_colour(chosen as i32);
    let (sizes, size): (Vec<String>, usize) = match m.tool {
        Tool::Draw => (
            vec![w("pdf_thin"), w("pdf_medium"), w("pdf_thick")],
            m.thick,
        ),
        Tool::Text => (
            vec![w("pdf_small"), w("pdf_medium"), w("pdf_large")],
            m.text_size,
        ),
        _ => (Vec::new(), 0),
    };
    win.set_mk_sizes(crate::strings(sizes));
    win.set_mk_size(size as i32);
    win.set_mk_note(
        match m.tool {
            Tool::Draw => String::new(),
            Tool::Highlight => w("pdf_drag_to_highlight"),
            Tool::Text => w("pdf_tap_to_type"),
            Tool::Sign => w("pdf_sign_note"),
        }
        .into(),
    );
    win.set_mk_undo_label(w("pdf_undo").into());
    win.set_mk_done_label(w("pdf_done").into());
    win.set_mk_colour_label(w("pdf_colour").into());
    win.set_mk_live(SharedString::new());
    win.set_mk_boxing(false);
    draw_marks(win, m);
}

/// What a finger's lift asks for next, once the page is let go of.
enum Next {
    Nothing,
    Words,
    Change(usize),
    Sign,
}

fn touch(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, kind: i32, x: f32, y: f32) {
    let (x, y) = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
    let Some(m) = st.pm.mark.as_mut() else {
        return;
    };
    let mut next = Next::Nothing;
    match kind {
        0 => {
            m.drag = None;
            m.down = (x, y);
            m.moved = false;
            // the chosen signature's dot: resizing it
            if let Some(i) = m.selected {
                if let Some((bx, by, bw, bh)) = m.marks.get(i).and_then(|mk| match mk {
                    Mark::Picture { .. } => bounds(mk, m.ratio),
                    _ => None,
                }) {
                    let (cx, cy) = (bx + bw, by + bh);
                    if (x - cx).abs() < 0.05 && ((y - cy) * m.ratio).abs() < 0.05 {
                        m.drag = Some(Drag {
                            index: i,
                            resizing: true,
                            last: (x, y),
                        });
                        return;
                    }
                }
            }
            if let Some(i) = hit(m, x, y) {
                m.selected = Some(i);
                m.drag = Some(Drag {
                    index: i,
                    resizing: false,
                    last: (x, y),
                });
                draw_marks(win, m);
                return;
            }
            let was = m.selected.take().is_some();
            match m.tool {
                Tool::Draw => {
                    let s = vec![(x, y)];
                    win.set_mk_live(path_of(&s).into());
                    win.set_mk_live_colour(colour(INKS.get(m.ink).copied().unwrap_or(0)));
                    win.set_mk_live_stroke(THICKNESS.get(m.thick).copied().unwrap_or(0.004));
                    m.stroke = Some(s);
                }
                Tool::Highlight => {
                    m.boxing = Some((x, y, x, y));
                    win.set_mk_live_colour(colour(MARKERS.get(m.marker).copied().unwrap_or(0)));
                }
                _ => {}
            }
            if was {
                draw_marks(win, m);
            }
        }
        1 => {
            if (x - m.down.0).abs() > SLOP || (y - m.down.1).abs() > SLOP {
                m.moved = true;
            }
            if let Some(d) = m.drag.as_mut() {
                let (dx, dy) = (x - d.last.0, y - d.last.1);
                d.last = (x, y);
                let resizing = d.resizing;
                if let Some(mk) = m.marks.get_mut(d.index) {
                    match mk {
                        Mark::Picture { x: px, w, .. } if resizing => {
                            *w = (x - *px).clamp(0.05, 1.0);
                        }
                        Mark::Picture { x: px, y: py, .. } => {
                            *px = (*px + dx).clamp(-0.2, 0.98);
                            *py = (*py + dy).clamp(-0.1, 0.98);
                        }
                        Mark::Text { x: px, y: py, .. } => {
                            *px = (*px + dx).clamp(0.0, 0.98);
                            *py = (*py + dy).clamp(0.0, 0.98);
                        }
                        _ => {}
                    }
                }
                draw_marks(win, m);
            } else if let Some(s) = m.stroke.as_mut() {
                s.push((x, y));
                win.set_mk_live(path_of(s).into());
            } else if let Some(b) = m.boxing.as_mut() {
                b.2 = x;
                b.3 = y;
                win.set_mk_boxing(true);
                win.set_mk_bx(b.0.min(b.2));
                win.set_mk_by(b.1.min(b.3));
                win.set_mk_bw((b.2 - b.0).abs());
                win.set_mk_bh((b.3 - b.1).abs());
            }
        }
        2 => {
            if let Some(d) = m.drag.take() {
                if !m.moved
                    && !d.resizing
                    && matches!(m.marks.get(d.index), Some(Mark::Text { .. }))
                {
                    next = Next::Change(d.index);
                }
                draw_marks(win, m);
            } else {
                if let Some(mut s) = m.stroke.take() {
                    s.push((x, y));
                    m.marks.push(Mark::Ink {
                        points: simplify(s),
                        colour: INKS.get(m.ink).copied().unwrap_or(0),
                        width: THICKNESS.get(m.thick).copied().unwrap_or(0.004),
                    });
                    win.set_mk_live(SharedString::new());
                }
                if let Some((x0, y0, _, _)) = m.boxing.take() {
                    win.set_mk_boxing(false);
                    if (x - x0).abs() > 0.015 && (y - y0).abs() > 0.006 {
                        m.marks.push(Mark::Highlight {
                            left: x0.min(x),
                            top: y0.min(y),
                            right: x0.max(x),
                            bottom: y0.max(y),
                            colour: MARKERS.get(m.marker).copied().unwrap_or(0xFFE14D),
                        });
                    }
                }
                if !m.moved {
                    match m.tool {
                        Tool::Text => next = Next::Words,
                        Tool::Sign => next = Next::Sign,
                        _ => {}
                    }
                }
                draw_marks(win, m);
            }
        }
        _ => {
            // a second finger, or the system took the touch: nothing is drawn
            m.stroke = None;
            m.boxing = None;
            m.drag = None;
            win.set_mk_live(SharedString::new());
            win.set_mk_boxing(false);
        }
    }
    match next {
        Next::Nothing => {}
        Next::Words => {
            if let Some(m) = st.pm.mark.as_mut() {
                m.editing = None;
            }
            ask_words(win, st, "");
        }
        Next::Change(i) => {
            if let Some(m) = st.pm.mark.as_mut() {
                m.editing = Some(i);
            }
            menu(
                win,
                st,
                "mk:text",
                vec![
                    (w("pdf_text"), "edit".into(), false),
                    (w("pdf_remove"), "remove".into(), true),
                ],
            );
        }
        Next::Sign => sign_here(win, st, phone),
    }
}

fn ask_words(win: &FilesWindow, st: &mut Ui, now: &str) {
    ask_text(
        win,
        st,
        "mk:text",
        &w("pdf_text"),
        "",
        &w("pdf_text_hint"),
        now,
        &w("ok"),
    );
}

/// Words typed: put where the finger went, or in place of the ones changed.
fn words_typed(win: &FilesWindow, st: &mut Ui, text: &str) {
    let text = text.trim_end().to_string();
    let Some(m) = st.pm.mark.as_mut() else {
        return;
    };
    if text.trim().is_empty() {
        m.editing = None;
        return;
    }
    let size = TEXT_SIZES.get(m.text_size).copied().unwrap_or(0.024);
    let ink = INKS.get(m.ink).copied().unwrap_or(0);
    match m.editing.take() {
        Some(i) => {
            if let Some(Mark::Text { text: t, .. }) = m.marks.get_mut(i) {
                *t = text;
            }
            m.selected = Some(i);
        }
        None => {
            let (x, y) = m.down;
            m.marks.push(Mark::Text {
                x,
                y: (y - size * 0.6 / m.ratio.max(0.05)).max(0.0),
                text,
                size,
                colour: ink,
            });
            m.selected = Some(m.marks.len() - 1);
        }
    }
    draw_marks(win, m);
}

fn mk_back(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    if st.pm.mark.as_ref().is_some_and(|m| !m.marks.is_empty()) {
        st.pm.choosing = Choosing::Leave;
        win.set_pm_title(w("pdf_unsaved_title").into());
        win.set_pm_body(SharedString::new());
        win.set_pm_main(SharedString::new());
        win.set_pm_rows(rgba_rows(vec![
            PmRow {
                title: w("pdf_keep_marks").into(),
                line: SharedString::new(),
                picture: Image::default(),
                has_picture: false,
                forget: false,
            },
            PmRow {
                title: w("pdf_discard").into(),
                line: SharedString::new(),
                picture: Image::default(),
                has_picture: false,
                forget: false,
            },
        ]));
        win.set_dialog(41);
        return;
    }
    st.pm.mark = None;
    go_back(win, st, phone);
}

/// Done: the marks written into the PDF, away from the screen; the result is the new working copy (Undo has it).
fn mk_done(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(m) = st.pm.mark.take() else {
        return;
    };
    go_back(win, st, phone);
    if m.marks.is_empty() {
        return;
    }
    let (path, page, marks) = (m.path, m.page, m.marks);
    let out = crate::third::scratch(phone);
    busy(win);
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let needs_font = marks
            .iter()
            .any(|m| matches!(m, Mark::Text { text, .. } if !pe::western(text)));
        let font = if needs_font { pe::phone_font() } else { None };
        let got = std::fs::read(&path)
            .map_err(|_| w("pdf_cant_open"))
            .and_then(|b| pe::draw_marks(&b, page, &marks, font.as_deref()).map_err(|e| w(e.key())))
            .and_then(|b| std::fs::write(&out, b).map_err(|_| w("pdf_change_failed")))
            .map(|_| out.to_string_lossy().into_owned());
        crate::third::changed(&weak, got, page);
    });
}

// ---------------------------------------------------------------- signatures

fn sign_here(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    st.pm.sigs = signatures_dir(phone)
        .map(|d| pe::saved_signatures(&d))
        .unwrap_or_default();
    if st.pm.sigs.is_empty() {
        open_pad(win, st);
    } else {
        show_signatures(win, st);
    }
}

fn show_signatures(win: &FilesWindow, st: &mut Ui) {
    let rows: Vec<PmRow> = st
        .pm
        .sigs
        .iter()
        .map(|p| {
            let pic = pe::load_signature(p);
            PmRow {
                title: w("pdf_signature").into(),
                line: SharedString::new(),
                has_picture: pic.is_some(),
                picture: pic.as_ref().map(picture_image).unwrap_or_default(),
                forget: true,
            }
        })
        .collect();
    st.pm.choosing = Choosing::Signatures;
    win.set_pm_title(w("pdf_sign").into());
    win.set_pm_body(SharedString::new());
    win.set_pm_main(w("pdf_signature_new").into());
    win.set_pm_forget_label(w("pdf_signature_forget").into());
    win.set_pm_rows(rgba_rows(rows));
    win.set_dialog(41);
}

fn open_pad(win: &FilesWindow, st: &mut Ui) {
    st.pm.pad.clear();
    st.pm.blue = false;
    win.set_sg_title(w("pdf_signature_new").into());
    win.set_sg_hint(w("pdf_signature_hint").into());
    win.set_sg_path(SharedString::new());
    win.set_sg_ink(colour(0));
    win.set_sg_ink_label(w("pdf_ink_black").into());
    win.set_sg_clear_label(w("pdf_clear").into());
    win.set_sg_keep_label(w("pdf_signature_keep").into());
    win.set_sg_keep(true);
    win.set_sg_use_label(w("pdf_use").into());
    win.set_dialog(40);
}

fn pad_path(pad: &[Vec<(f32, f32)>]) -> String {
    pad.iter()
        .map(|s| path_of(s.as_slice()))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A signature put on the page where the finger went, centred there (0.20.4's).
fn place(win: &FilesWindow, st: &mut Ui, picture: Picture) {
    let Some(m) = st.pm.mark.as_mut() else {
        return;
    };
    let h = pe::picture_height(SIGNATURE_WIDTH, &picture) / m.ratio.max(0.05);
    let (x, y) = m.down;
    m.marks.push(Mark::Picture {
        x: (x - SIGNATURE_WIDTH / 2.0).clamp(0.0, 1.0 - SIGNATURE_WIDTH),
        y: (y - h / 2.0).max(0.0),
        w: SIGNATURE_WIDTH,
        picture,
    });
    m.selected = Some(m.marks.len() - 1);
    draw_marks(win, m);
    say(win, Some(w("pdf_sign_move")));
}

fn pad_used(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, aspect: f32) {
    win.set_dialog(0);
    let ink = if st.pm.blue { pe::INK_BLUE } else { 0 };
    let Some(pic) = pe::signature(&st.pm.pad, aspect, ink, PAD_PIXELS) else {
        return;
    };
    if win.get_sg_keep() {
        if let Some(d) = signatures_dir(phone) {
            let _ = pe::keep_signature(&d, &pic, crate::now_ms());
        }
    }
    st.pm.pad.clear();
    place(win, st, pic);
}

// ---------------------------------------------------------------- dialog 41

fn pm_row(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) {
    win.set_dialog(0);
    match std::mem::take(&mut st.pm.choosing) {
        Choosing::Signatures => {
            if let Some(pic) = st
                .pm
                .sigs
                .get(i)
                .and_then(|p| pe::load_signature(p.as_path()))
            {
                place(win, st, pic);
            }
        }
        Choosing::Shrink => shrink(
            win,
            st,
            phone,
            if i == 0 { pe::SMALLER } else { pe::SMALLEST },
        ),
        Choosing::Leave => {
            if i == 0 {
                mk_done(win, st, phone);
            } else {
                st.pm.mark = None;
                go_back(win, st, phone);
            }
        }
        Choosing::Nothing => {}
    }
}

fn pm_forget(win: &FilesWindow, st: &mut Ui, i: usize) {
    if st.pm.choosing != Choosing::Signatures {
        return;
    }
    st.pm.forget = st.pm.sigs.get(i).cloned();
    confirm(
        win,
        st,
        "mk:forget",
        &w("pdf_signature_forget"),
        &w("pdf_signature_forget_body"),
        &w("pdf_forget"),
        &w("cancel"),
        true,
    );
}

// ---------------------------------------------------------------- Fill in

fn fill_in(win: &FilesWindow, st: &mut Ui) {
    let Some((path, page, _)) = crate::third::work_now(st) else {
        return;
    };
    busy(win);
    std::thread::spawn(move || {
        let got = std::fs::read(&path)
            .map_err(|_| w("pdf_cant_open"))
            .and_then(|b| pe::fields(&b).map_err(|e| w(e.key())));
        crate::third::later(move |win, st, _| {
            win.set_busy(false);
            match got {
                Ok(f) if f.iter().any(|x| !x.read_only) => open_form(win, st, path, page, f),
                Ok(_) => confirm(
                    win,
                    st,
                    "mk:no_form",
                    &w("pdf_form"),
                    &w("pdf_no_form"),
                    &w("pdf_add_text_instead"),
                    &w("cancel"),
                    false,
                ),
                Err(e) => say(win, Some(e)),
            }
        });
    });
}

fn open_form(win: &FilesWindow, st: &mut Ui, path: String, page: usize, all: Vec<Field>) {
    let fields: Vec<Field> = all.into_iter().filter(|f| !f.read_only).collect();
    let values = fields.iter().map(|f| f.value.clone()).collect();
    let changed = vec![false; fields.len()];
    st.pm.form = Some(FormFill {
        path,
        page,
        fields,
        values,
        changed,
        lock: false,
        choosing: None,
    });
    win.set_f_title(w("pdf_form").into());
    win.set_f_save_label(w("pdf_done").into());
    show_form(win, st);
    push(st, Place::Form);
    win.set_screen(13);
}

fn field(kind: i32, label: String, text: String, value: String, on: bool) -> FField {
    FField {
        kind,
        label: label.into(),
        text: text.into(),
        value: value.into(),
        on,
        line: SharedString::new(),
        problem: SharedString::new(),
        hint: SharedString::new(),
    }
}

fn show_form(win: &FilesWindow, st: &Ui) {
    let Some(f) = st.pm.form.as_ref() else {
        return;
    };
    let mut list: Vec<FField> = f
        .fields
        .iter()
        .zip(&f.values)
        .map(|(x, v)| match x.kind {
            FieldKind::Text => field(0, x.label.clone(), v.clone(), String::new(), false),
            FieldKind::Check => field(
                3,
                x.label.clone(),
                String::new(),
                String::new(),
                !v.is_empty(),
            ),
            FieldKind::Choice => field(
                2,
                x.label.clone(),
                String::new(),
                if v.is_empty() {
                    w("pdf_form_choose")
                } else {
                    v.clone()
                },
                false,
            ),
        })
        .collect();
    list.push(field(
        3,
        w("pdf_form_flatten"),
        String::new(),
        String::new(),
        f.lock,
    ));
    win.set_f_fields(ModelRc::new(VecModel::from(list)));
}

fn close_form(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    st.pm.form = None;
    go_back(win, st, phone);
}

/// The form's Done: the answers changed (and the lock) written into the PDF, as the new working copy.
fn form_done(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(f) = st.pm.form.take() else { return };
    go_back(win, st, phone);
    let values: Vec<(String, String)> = f
        .fields
        .iter()
        .zip(f.values.iter().zip(&f.changed))
        .filter(|(_, (_, c))| **c)
        .map(|(x, (v, _))| (x.name.clone(), v.clone()))
        .collect();
    if values.is_empty() && !f.lock {
        return;
    }
    let (path, page, lock) = (f.path, f.page, f.lock);
    let out = crate::third::scratch(phone);
    busy(win);
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let needs_font = values.iter().any(|(_, v)| !pe::western(v));
        let font = if needs_font { pe::phone_font() } else { None };
        let got = std::fs::read(&path)
            .map_err(|_| w("pdf_cant_open"))
            .and_then(|b| pe::fill(&b, &values, lock, font.as_deref()).map_err(|e| w(e.key())))
            .and_then(|b| std::fs::write(&out, b).map_err(|_| w("pdf_change_failed")))
            .map(|_| out.to_string_lossy().into_owned());
        crate::third::changed(&weak, got, page);
    });
}

/// The form screen's Back (true: it was the PDF's form).
pub(crate) fn form_back(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) -> bool {
    let Some(f) = st.pm.form.as_ref() else {
        return false;
    };
    if f.changed.iter().any(|c| *c) {
        win.set_f_asking(true);
    } else {
        close_form(win, st, phone);
    }
    true
}

/// The form's answers thrown away (true: it was the PDF's form).
pub(crate) fn form_thrown(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) -> bool {
    if st.pm.form.is_none() {
        return false;
    }
    close_form(win, st, phone);
    true
}

/// The form's Done (true: it was the PDF's form).
pub(crate) fn form_save(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) -> bool {
    if st.pm.form.is_none() {
        return false;
    }
    form_done(win, st, phone);
    true
}

/// Words typed in a box (true: it was the PDF's form).
pub(crate) fn form_edited(st: &mut Ui, i: i32, text: &str) -> bool {
    let Some(f) = st.pm.form.as_mut() else {
        return false;
    };
    let i = usize::try_from(i).unwrap_or(usize::MAX);
    if let (Some(v), Some(c)) = (f.values.get_mut(i), f.changed.get_mut(i)) {
        *v = text.to_string();
        *c = true;
    }
    true
}

/// A switch on the form (true: it was the PDF's form).
pub(crate) fn form_toggled(win: &FilesWindow, st: &mut Ui, i: i32, on: bool) -> bool {
    let Some(f) = st.pm.form.as_mut() else {
        return false;
    };
    let i = usize::try_from(i).unwrap_or(usize::MAX);
    if i == f.fields.len() {
        f.lock = on;
    } else if let (Some(v), Some(c)) = (f.values.get_mut(i), f.changed.get_mut(i)) {
        *v = if on { "yes".into() } else { String::new() };
        *c = true;
    }
    let _ = win;
    true
}

/// A choice on the form tapped: its options (true: it was the PDF's form).
pub(crate) fn form_row(win: &FilesWindow, st: &mut Ui, i: i32) -> bool {
    let Some(f) = st.pm.form.as_mut() else {
        return false;
    };
    let i = usize::try_from(i).unwrap_or(usize::MAX);
    let Some(x) = f.fields.get(i) else {
        return true;
    };
    let items: Vec<(String, String, bool)> = x
        .options
        .iter()
        .enumerate()
        .map(|(k, o)| (o.clone(), k.to_string(), false))
        .collect();
    f.choosing = Some(i);
    if !items.is_empty() {
        menu(win, st, "mk:choice", items);
    }
    true
}

// ---------------------------------------------------------------- More: smaller, password, pictures, print

fn shrink_choice(win: &FilesWindow, st: &mut Ui) {
    let Some((path, _, _)) = crate::third::work_now(st) else {
        return;
    };
    let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let row = |t: &str, l: &str| PmRow {
        title: w(t).into(),
        line: w(l).into(),
        picture: Image::default(),
        has_picture: false,
        forget: false,
    };
    st.pm.choosing = Choosing::Shrink;
    win.set_pm_title(w("pdf_shrink").into());
    win.set_pm_body(fill("pdf_shrink_note", &[&files::size::words(size as i64)]).into());
    win.set_pm_main(SharedString::new());
    win.set_pm_rows(rgba_rows(vec![
        row("pdf_shrink_medium", "pdf_shrink_medium_body"),
        row("pdf_shrink_small", "pdf_shrink_small_body"),
    ]));
    win.set_dialog(41);
}

/// What a smaller copy came to: (its file, the size before, the size after), or None when it was no smaller.
type Smaller = Result<Option<(String, u64, u64)>, String>;

/// A smaller copy beside the original: every page drawn again as a picture (0.20.4's Make it smaller).
fn shrink(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, how: pe::Shrink) {
    let Some((path, _, n)) = crate::third::work_now(st) else {
        return;
    };
    let Some(d) = phone.pdf_drawer() else {
        say(win, Some(w("pdf_change_failed")));
        return;
    };
    let dir = crate::third::out_dir(st, phone);
    let out = files_logic::archives::free_path(
        &dir,
        &format!("{} (smaller).pdf", crate::third::base_name(st)),
    );
    busy(win);
    std::thread::spawn(move || {
        let got: Smaller = std::fs::read(&path)
            .map_err(|_| w("pdf_cant_open"))
            .and_then(|b| {
                let sizes = pe::shown_sizes(&b).unwrap_or_else(|_| vec![(595.0, 842.0); n]);
                let mut sheets = Vec::new();
                for (i, (sw, _)) in sizes.iter().enumerate() {
                    let (wd, ht, px) = d(path.as_str(), i, pe::pixels_across(*sw, how.dpi))
                        .ok_or_else(|| w("pdf_change_failed"))?;
                    let jpeg = Picture::from_argb(wd, ht, px)
                        .and_then(|p| p.to_jpeg(how.quality).ok())
                        .ok_or_else(|| w("pdf_change_failed"))?;
                    sheets.push(pe::Sheet {
                        jpeg,
                        width: wd,
                        height: ht,
                        points: sw.round().max(1.0) as u32,
                    });
                }
                let small = pe::from_pictures(&sheets).map_err(|e| w(e.key()))?;
                if small.len() >= b.len() {
                    return Ok(None);
                }
                if let Some(p) = out.parent() {
                    let _ = std::fs::create_dir_all(p);
                }
                std::fs::write(&out, &small).map_err(|_| w("pdf_change_failed"))?;
                Ok(Some((
                    out.to_string_lossy().into_owned(),
                    b.len() as u64,
                    small.len() as u64,
                )))
            });
        crate::third::later(move |win, _, phone| {
            win.set_busy(false);
            match got {
                Ok(None) => say(win, Some(w("pdf_shrink_no_gain"))),
                Ok(Some((file, before, after))) => {
                    phone.media_changed(std::slice::from_ref(&file));
                    let folder = Path::new(&file)
                        .parent()
                        .map(|p| name_of(&p.to_string_lossy()))
                        .unwrap_or_default();
                    say(
                        win,
                        Some(format!(
                            "{} · {}",
                            fill("pdf_made_one", &[&name_of(&file), &folder]),
                            fill(
                                "pdf_shrunk",
                                &[
                                    &files::size::words(before as i64),
                                    &files::size::words(after as i64)
                                ]
                            )
                        )),
                    );
                }
                Err(e) => say(win, Some(e)),
            }
        });
    });
}

fn password_tool(win: &FilesWindow, st: &mut Ui) {
    if crate::third::pdf_password(st).is_some() {
        confirm(
            win,
            st,
            "mk:unlock",
            &w("pdf_password"),
            &w("pdf_unlock_question"),
            &w("pdf_unlock"),
            &w("cancel"),
            true,
        );
    } else {
        st.pm.first = None;
        crate::more::ask_password(
            win,
            st,
            "pdf_lock",
            &w("pdf_password"),
            &w("pdf_password_note"),
        );
    }
}

/// A password typed for a PDF: opening a locked one, or a new one twice (true: it was for a PDF).
pub(crate) fn password(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    text: &str,
) -> bool {
    match what {
        "pdf_open" => open_locked(win, st, phone, text),
        "pdf_lock" => {
            if text.chars().count() < pe::SHORTEST_PASSWORD {
                say(win, Some(w("pdf_password_short")));
            } else {
                st.pm.first = Some(text.to_string());
                crate::more::ask_password(win, st, "pdf_lock_again", &w("pdf_password_again"), "");
            }
        }
        "pdf_lock_again" => {
            if st.pm.first.take().as_deref() == Some(text) {
                crate::third::set_pdf_password(st, Some(text.to_string()));
                crate::more::show_pdf(win, st, phone);
                say(win, Some(w("pdf_locked_note")));
            } else {
                say(win, Some(w("pdf_password_mismatch")));
            }
        }
        _ => return false,
    }
    true
}

/// A PDF Android couldn't open (`problem` is what it said): when it's locked with a password, asks for it (true:
/// it asked).
pub(crate) fn opened_locked(win: &FilesWindow, st: &mut Ui, path: &str, problem: &str) -> bool {
    let locked = problem == plenty_shell::pdf::Problem::Locked.words()
        || std::fs::read(path).is_ok_and(|b| pe::needs_password(&b));
    if !locked {
        return false;
    }
    st.pm.locked = Some(path.to_string());
    crate::more::ask_password(
        win,
        st,
        "pdf_open",
        &w("pdf_locked_title"),
        &w("pdf_locked_body"),
    );
    true
}

fn open_locked(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, pw: &str) {
    let Some(original) = st.pm.locked.clone() else {
        return;
    };
    let out = crate::third::scratch(phone);
    let pw = pw.to_string();
    busy(win);
    std::thread::spawn(move || {
        let got = std::fs::read(&original)
            .map_err(|_| pe::Problem::Unreadable)
            .and_then(|b| pe::unlock(&b, &pw))
            .and_then(|b| std::fs::write(&out, b).map_err(|_| pe::Problem::Unwritable))
            .map(|_| out.to_string_lossy().into_owned());
        crate::third::later(move |win, st, phone| {
            win.set_busy(false);
            match got {
                Ok(work) => match phone.pdf_pages(&work) {
                    Ok(n) if n > 0 => {
                        st.pm.locked = None;
                        st.m.pdf = Some((work.clone(), 0, n));
                        crate::third::start_work(st, &original, &work, Some(pw));
                        let here = Place::More("pdf".into());
                        if st.here != here {
                            push(st, here);
                        }
                        crate::more::show_pdf(win, st, phone);
                    }
                    _ => say(win, Some(w("pdf_cant_open"))),
                },
                Err(pe::Problem::WrongPassword) => crate::more::ask_password(
                    win,
                    st,
                    "pdf_open",
                    &w("pdf_locked_title"),
                    &w("pdf_wrong_password"),
                ),
                Err(e) => say(win, Some(w(e.key()))),
            }
        });
    });
}

/// Each page saved as a PNG in a new folder beside the PDF (0.20.4's Save pages as pictures).
fn pictures(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some((path, _, n)) = crate::third::work_now(st) else {
        return;
    };
    let Some(d) = phone.pdf_drawer() else {
        say(win, Some(w("pdf_change_failed")));
        return;
    };
    let base = crate::third::base_name(st);
    let folder = files_logic::archives::free_path(
        &crate::third::out_dir(st, phone),
        &format!("{base} pages"),
    );
    busy(win);
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let got = std::fs::read(&path)
            .map_err(|_| w("pdf_cant_open"))
            .and_then(|b| {
                let sizes = pe::shown_sizes(&b).unwrap_or_else(|_| vec![(595.0, 842.0); n]);
                std::fs::create_dir_all(&folder).map_err(|_| w("pdf_change_failed"))?;
                let mut made = Vec::new();
                for (i, (sw, _)) in sizes.iter().enumerate() {
                    let (wd, ht, px) = d(path.as_str(), i, pe::pixels_across(*sw, pe::PICTURE_DPI))
                        .ok_or_else(|| w("pdf_change_failed"))?;
                    let png = Picture::from_argb(wd, ht, px)
                        .and_then(|p| p.to_png().ok())
                        .ok_or_else(|| w("pdf_change_failed"))?;
                    let to = folder.join(pe::picture_name(&base, i));
                    std::fs::write(&to, png).map_err(|_| w("pdf_change_failed"))?;
                    made.push(to.to_string_lossy().into_owned());
                }
                Ok(made)
            });
        crate::third::made(&weak, got);
    });
}

/// Android's print screen for the PDF as it is now (0.20.4's Print).
fn print(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some((path, _, _)) = crate::third::work_now(st) else {
        return;
    };
    let base = crate::third::base_name(st);
    let dir = phone.cache_dir().join("pdfprint");
    let _ = std::fs::create_dir_all(&dir);
    let to = dir.join(format!(
        "{}.pdf",
        if base.is_empty() {
            "Document"
        } else {
            base.as_str()
        }
    ));
    let got = std::fs::copy(&path, &to)
        .map_err(|_| w("pdf_change_failed"))
        .and_then(|_| phone.print_pdf(&to, &base));
    if let Err(e) = got {
        say(win, Some(e));
    }
}

/// The PDF to share or open in another app: the file itself when it's unchanged and has no password to put back,
/// else a copy named as the original, locked again if it was (or a password was added), as 0.20.4's `sealed()`.
/// Copies a day old are cleared away (the other app may still be reading the newest).
pub(crate) fn outgoing(st: &Ui, phone: &dyn AppPhone, path: &str) -> String {
    let Some((original, work, pw)) = crate::third::pdf_parts(st) else {
        return path.to_string();
    };
    if work != path || (original == work && pw.is_none()) {
        return path.to_string();
    }
    let top = phone.cache_dir().join("pdfshare");
    if let Ok(list) = std::fs::read_dir(&top) {
        let day = std::time::Duration::from_secs(24 * 3600);
        for e in list.flatten() {
            let old = e
                .metadata()
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|age| age > day);
            if old {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    let dir = top.join(crate::now_ms().to_string());
    let name = Some(name_of(&original))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "Document.pdf".into());
    let to = dir.join(name);
    let made = std::fs::create_dir_all(&dir)
        .ok()
        .and_then(|_| std::fs::read(path).ok())
        .and_then(|b| match pw.as_deref() {
            Some(p) => pe::protect(&b, p).ok(),
            None => Some(b),
        })
        .and_then(|b| std::fs::write(&to, b).ok());
    if made.is_some() {
        to.to_string_lossy().into_owned()
    } else {
        path.to_string()
    }
}

// ---------------------------------------------------------------- answers from the rest of the app

/// A line typed for marking up (true: handled).
pub(crate) fn text_done(win: &FilesWindow, st: &mut Ui, what: &str, text: &str) -> bool {
    if what != "mk:text" {
        return false;
    }
    words_typed(win, st, text);
    true
}

/// A confirm dialog's main button (true: handled).
pub(crate) fn confirmed(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) -> bool {
    match what {
        "mk:no_form" => open_markup(win, st, phone, Tool::Text),
        "mk:unlock" => {
            crate::third::set_pdf_password(st, None);
            crate::more::show_pdf(win, st, phone);
            say(win, Some(w("pdf_unlocked_note")));
        }
        "mk:forget" => {
            if let Some(p) = st.pm.forget.take() {
                let _ = std::fs::remove_file(p);
            }
            sign_here(win, st, phone);
        }
        _ => return false,
    }
    true
}

/// Shows the mark-up screen again (true: it was that screen).
pub(crate) fn show_again(win: &FilesWindow, st: &mut Ui, key: &str) -> bool {
    if key != HERE {
        return false;
    }
    show_markup(win, st);
    win.set_screen(19);
    true
}

/// Wires the mark-up screen, the signature pad and the PDF dialog.
pub(crate) fn wire(win: &FilesWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    use crate::{on, take};
    on!(win, st, phone, on_mk_back, || {
        let mut s = take!(st);
        mk_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_mk_done, || {
        let mut s = take!(st);
        mk_done(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_mk_undo, || {
        let mut s = take!(st);
        if let Some(m) = s.pm.mark.as_mut() {
            m.marks.pop();
            m.selected = None;
            m.editing = None;
            draw_marks(&win, m);
        }
    });
    on!(win, st, phone, on_mk_tool_chosen, |i| {
        let mut s = take!(st);
        if let Some(m) = s.pm.mark.as_mut() {
            m.tool = Tool::at(i);
            m.selected = None;
        }
        show_markup(&win, &s);
    });
    on!(win, st, phone, on_mk_colour_chosen, |i| {
        let mut s = take!(st);
        let i = usize::try_from(i).unwrap_or(0);
        if let Some(m) = s.pm.mark.as_mut() {
            if m.tool == Tool::Highlight {
                m.marker = i.min(MARKERS.len() - 1);
            } else {
                m.ink = i.min(INKS.len() - 1);
            }
        }
        show_markup(&win, &s);
    });
    on!(win, st, phone, on_mk_size_chosen, |i| {
        let mut s = take!(st);
        let i = usize::try_from(i).unwrap_or(1);
        if let Some(m) = s.pm.mark.as_mut() {
            if m.tool == Tool::Text {
                m.text_size = i.min(TEXT_SIZES.len() - 1);
            } else {
                m.thick = i.min(THICKNESS.len() - 1);
            }
        }
        show_markup(&win, &s);
    });
    on!(win, st, phone, on_mk_touch, |kind, x, y| {
        let mut s = take!(st);
        touch(&win, &mut s, phone.as_ref(), kind, x, y);
    });
    on!(win, st, phone, on_sg_touch, |kind, x, y| {
        let mut s = take!(st);
        let p = (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0));
        if kind == 0 {
            s.pm.pad.push(vec![p]);
        } else if let Some(line) = s.pm.pad.last_mut() {
            line.push(p);
        }
        win.set_sg_path(pad_path(&s.pm.pad).into());
    });
    on!(win, st, phone, on_sg_ink_tapped, || {
        let mut s = take!(st);
        s.pm.blue = !s.pm.blue;
        let blue = s.pm.blue;
        win.set_sg_ink(colour(if blue { pe::INK_BLUE } else { 0 }));
        win.set_sg_ink_label(
            w(if blue {
                "pdf_ink_blue"
            } else {
                "pdf_ink_black"
            })
            .into(),
        );
    });
    on!(win, st, phone, on_sg_clear_tapped, || {
        let mut s = take!(st);
        s.pm.pad.clear();
        win.set_sg_path(SharedString::new());
    });
    on!(win, st, phone, on_sg_used, |aspect| {
        let mut s = take!(st);
        pad_used(&win, &mut s, phone.as_ref(), aspect);
    });
    on!(win, st, phone, on_pm_row, |i| {
        let mut s = take!(st);
        pm_row(
            &win,
            &mut s,
            phone.as_ref(),
            usize::try_from(i).unwrap_or(usize::MAX),
        );
    });
    on!(win, st, phone, on_pm_forget, |i| {
        let mut s = take!(st);
        pm_forget(&win, &mut s, usize::try_from(i).unwrap_or(usize::MAX));
    });
    on!(win, st, phone, on_pm_main_tapped, || {
        let mut s = take!(st);
        if s.pm.choosing == Choosing::Signatures {
            s.pm.choosing = Choosing::Nothing;
            open_pad(&win, &mut s);
        } else {
            win.set_dialog(0);
        }
    });
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;

    #[test]
    fn lines_as_paths() {
        assert_eq!(path_of(&[]), "");
        assert_eq!(path_of(&[(0.5, 0.25)]), "M 500.0 250.0 L 500.5 250.0");
        assert_eq!(
            path_of(&[(0.0, 0.0), (0.1, 0.2)]),
            "M 0.0 0.0 L 100.0 200.0 "
        );
    }

    #[test]
    fn close_points_dropped_ends_kept() {
        let s = simplify(vec![
            (0.0, 0.0),
            (0.0001, 0.0),
            (0.0002, 0.0),
            (0.5, 0.5),
            (0.5001, 0.5),
        ]);
        assert_eq!(s, vec![(0.0, 0.0), (0.5, 0.5), (0.5001, 0.5)]);
        assert_eq!(simplify(vec![(0.1, 0.1)]), vec![(0.1, 0.1)]);
    }

    #[test]
    fn words_and_signatures_found_under_a_finger() {
        let mut m = Markup {
            path: String::new(),
            page: 0,
            n: 1,
            ratio: 1.0,
            picture: None,
            tool: Tool::Draw,
            ink: 0,
            marker: 0,
            thick: 1,
            text_size: 1,
            marks: vec![Mark::Text {
                x: 0.2,
                y: 0.2,
                text: "Hello".into(),
                size: 0.05,
                colour: 0,
            }],
            stroke: None,
            boxing: None,
            drag: None,
            selected: None,
            down: (0.0, 0.0),
            moved: false,
            editing: None,
        };
        assert_eq!(hit(&m, 0.25, 0.22), Some(0));
        assert_eq!(hit(&m, 0.9, 0.9), None);
        m.marks.push(Mark::Highlight {
            left: 0.0,
            top: 0.0,
            right: 1.0,
            bottom: 1.0,
            colour: 0,
        });
        // highlights can't be picked up
        assert_eq!(hit(&m, 0.9, 0.9), None);
        assert_eq!(Tool::of("sign"), Some(Tool::Sign));
        assert_eq!(Tool::at(Tool::Highlight.index()), Tool::Highlight);
    }
}
