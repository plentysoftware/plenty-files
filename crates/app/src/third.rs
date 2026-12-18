//! The third pass of Files' screens:
//!
//! - **Phones nearby** (0.20.4's Share tab, Send and Receive, the LocalSend way, through `files_logic::nearby`): the
//!   phones on the Wi-Fi on the Share tab, sending chosen files to one, Receive (each sender asked about first, files
//!   into Download/Plenty Files unless Settings says otherwise), this phone's Receive QR code, and sending by
//!   scanning another phone's.
//! - **Songs** played in Files (0.20.4 played them itself), through Plenty Core's `plenty-audio` and the shell's
//!   speaker; videos still open in the phone's own player.
//! - **PDF page work** (0.20.4's Pages, Turn, Remove, Add another PDF, Split and Find, through Plenty Core's
//!   `plenty_pdf::pages`), on a working copy with Undo, saved over the file or as a copy; pages drawn away from the
//!   screen's thread.
//! - **SFTP server keys** checked the first time (and warned about when changed), and **another app's folder** added
//!   as a place.
//!
//! Work that takes a while runs on its own thread and comes back through [`finish`] (tag `t:done`).

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use files::kinds;
use files::localsend::Peer;
use files::settings as keys;
use files_logic::nearby::{self, Nearby, Outgoing, Receiving, SendProblem};
use files_logic::{fill, w};
use plenty_pdf::pages::{self as pp, Hit, Pick};
use slint::{ComponentHandle, Image, ModelRc, SharedString, VecModel};

use crate::screens;
use crate::{
    ask_text, confirm, go_back, icon, menu, push, say, AppPhone, CRow, FItem, FilesWindow, Place,
    Tab, Ui,
};

// ---------------------------------------------------------------- the screen from other threads

type Screen = (
    slint::Weak<FilesWindow>,
    std::rc::Weak<RefCell<Ui>>,
    Rc<dyn AppPhone>,
);

thread_local! {
    static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
    static TICKER: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
}

/// The open screen, for answers that come back from other threads (set once at the start).
pub(crate) fn set_screen(win: &FilesWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    SCREEN.with(|s| *s.borrow_mut() = Some((win.as_weak(), Rc::downgrade(st), phone.clone())));
}

/// Runs `f` on the screen's thread with the window, what's on screen and the phone (if the app is still open).
pub(crate) fn later(f: impl FnOnce(&FilesWindow, &mut Ui, &dyn AppPhone) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || {
        let got = SCREEN.with(|s| s.borrow().clone());
        let Some((wk, st, phone)) = got else { return };
        let (Some(win), Some(st)) = (wk.upgrade(), st.upgrade()) else {
            return;
        };
        let Ok(mut s) = st.try_borrow_mut() else {
            return;
        };
        f(&win, &mut s, phone.as_ref());
    });
}

// ---------------------------------------------------------------- what's kept while the screens are open

/// What the third pass keeps.
#[derive(Default)]
pub(crate) struct Third {
    list: Option<TList>,
    /// The phone files will go to (tapped on the Share tab, or found by its QR code).
    peer: Option<Peer>,
    /// The PDF being worked on.
    pdf: Option<PdfWork>,
    /// Files received while Receive was open.
    got: Vec<String>,
    /// The answer for a sender waiting to hear.
    asking: Option<Sender<bool>>,
    /// An SFTP server's key waiting to be trusted: the place and its fingerprint.
    trust: Option<(String, String)>,
}

enum TList {
    Peers {
        peers: Vec<Peer>,
        files: Vec<String>,
    },
    Receive,
    Pages {
        order: Vec<PageRow>,
        thumbs: HashMap<usize, Image>,
        changed: bool,
    },
    Hits(Vec<Hit>),
}

#[derive(Clone, Copy)]
struct PageRow {
    from: usize,
    turn: i64,
    chosen: bool,
}

struct PdfWork {
    original: String,
    work: String,
    history: Vec<String>,
    dirty: bool,
    /// The password it goes back out with (the one it was opened with, or one added; marks.rs's Password).
    password: Option<String>,
    /// The password was added or taken off since it was saved.
    password_changed: bool,
}

enum Done {
    Sent(Result<usize, SendProblem>, String),
    PdfChanged(Result<String, String>, usize),
    Found(String, Result<Vec<Hit>, String>),
    Made(Result<Vec<String>, String>),
    Saved(Result<String, String>),
    Thumb(usize, u32, u32, Vec<u32>),
    Page(String, usize, u32, u32, Vec<u32>),
}

static DONE: Mutex<Vec<Done>> = Mutex::new(Vec::new());

fn finish(weak: &slint::Weak<FilesWindow>, d: Done) {
    if let Ok(mut q) = DONE.lock() {
        q.push(d);
    }
    let weak = weak.clone();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(win) = weak.upgrade() {
            win.invoke_file_in("t:done".into());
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

fn row(name: &str, line: String, ic: &str) -> FItem {
    let (fi, tint) = kinds::icon(name, false);
    FItem {
        name: name.into(),
        line: line.into(),
        icon: icon(if ic.is_empty() { fi } else { ic }),
        tint: slint::Color::from_rgb_u8((tint >> 16) as u8, (tint >> 8) as u8, tint as u8),
        chosen: false,
        thumb: Image::default(),
        has_thumb: false,
    }
}

fn image_of(wd: u32, ht: u32, px: &[u32]) -> Image {
    let mut rgba = Vec::with_capacity(px.len() * 4);
    for p in px {
        rgba.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]);
    }
    Image::from_rgba8(
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, wd, ht),
    )
}

/// A QR code in the code dialog.
pub(crate) fn show_code(win: &FilesWindow, title: &str, text: &str, hint: &str) {
    let Some((wd, ht, px)) = plenty_ui::qr::rgba(text, 8) else {
        say(win, Some(w("plenty_move_failed")));
        return;
    };
    win.set_qr(Image::from_rgba8(slint::SharedPixelBuffer::<
        slint::Rgba8Pixel,
    >::clone_from_slice(&px, wd, ht)));
    win.set_qr_title(title.into());
    win.set_qr_label(title.into());
    win.set_qr_hint(hint.into());
    win.set_qr_done(w("pdf_done").into());
    win.set_dialog(9);
}

/// A picked folder's name as people see it (the end of its address: "Work" for `…/tree/primary%3ADocuments%2FWork`).
pub(crate) fn folder_name(tree: &str) -> String {
    let last = tree.rsplit('/').next().unwrap_or(tree);
    let mut out = Vec::new();
    let b = last.as_bytes();
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        if c == b'%' {
            if let Some(v) = b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    let decoded = String::from_utf8_lossy(&out).into_owned();
    decoded
        .rsplit(['/', ':'])
        .find(|s| !s.is_empty())
        .unwrap_or("Folder")
        .to_string()
}

// ---------------------------------------------------------------- phones nearby

static NEARBY: OnceLock<Option<Nearby>> = OnceLock::new();

fn receive_folder(st: &Ui, phone: &dyn AppPhone) -> PathBuf {
    let set = st.t().text(keys::SHARE_FOLDER);
    if set.is_empty() {
        PathBuf::from(format!(
            "{}/Download/Plenty Files",
            files_logic::phone::phone_root(phone)
        ))
    } else {
        PathBuf::from(set)
    }
}

fn settings_of(st: &Ui, phone: &dyn AppPhone) -> nearby::Settings {
    let t = st.t();
    let name = Some(t.text(keys::SHARE_NAME))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| phone.device_name());
    let visible = t.on(keys::SHARE_VISIBLE);
    drop(t);
    nearby::Settings {
        alias: name,
        model: "Android".into(),
        visible,
        folder: receive_folder(st, phone),
    }
}

/// Nearby, when it's turned on (Settings › Sharing).
fn nearby(st: &Ui, phone: &dyn AppPhone) -> Option<Nearby> {
    if !st.t().on(keys::SHARE_LOCALSEND) {
        return None;
    }
    let n = NEARBY
        .get_or_init(|| {
            let dir = phone.data_dir()?;
            let id = nearby::identity(&dir).ok()?;
            Some(Nearby::new(id, settings_of(st, phone)))
        })
        .clone()?;
    n.set_settings(settings_of(st, phone));
    Some(n)
}

fn peer_rows(peers: &[Peer]) -> Vec<CRow> {
    peers
        .iter()
        .map(|p| CRow {
            title: p.alias.as_str().into(),
            line: p.model.clone().unwrap_or_else(|| "LocalSend".into()).into(),
            icon: icon(if p.kind.as_deref() == Some("desktop") {
                "fl-storage"
            } else {
                "fl-phone"
            }),
            button: SharedString::new(),
        })
        .collect()
}

/// The Share tab is showing: phones nearby are looked for, and listed.
pub(crate) fn show_share(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(n) = nearby(st, phone) else {
        win.set_sh_peers(ModelRc::new(VecModel::from(Vec::<CRow>::new())));
        win.set_sh_nearby_line(w("f3_nearby_off").into());
        return;
    };
    let weak = win.as_weak();
    n.on_change(Some(Arc::new(move || {
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                win.invoke_file_in("t:peers".into());
            }
        });
    })));
    n.discover(phone.wifi_lock());
    draw_peers(win, &n);
}

fn draw_peers(win: &FilesWindow, n: &Nearby) {
    let peers = n.peers();
    win.set_sh_nearby_line(w("sh_nearby_none").into());
    win.set_sh_peers(ModelRc::new(VecModel::from(peer_rows(&peers))));
}

/// Another tab is showing: listening on the Wi-Fi stops (unless Receive is open).
pub(crate) fn share_hidden(st: &Ui) {
    if st.here == Place::More("t:receive".into()) {
        return;
    }
    if let Some(Some(n)) = NEARBY.get() {
        n.on_change(None);
        n.stop();
    }
}

/// A phone on the Share tab was tapped: files chosen next go to it.
pub(crate) fn peer_tapped(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) {
    let Some(n) = nearby(st, phone) else { return };
    let Some(p) = n.peers().get(i).cloned() else {
        return;
    };
    choose_files_for(win, st, phone, p);
}

fn choose_files_for(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, p: Peer) {
    let name = p.alias.clone();
    st.t3.peer = Some(p);
    let root = files_logic::phone::phone_root(phone);
    st.d.wh = None;
    screens::open_folder(win, st, phone, &root);
    say(win, Some(fill("f3_hold_nearby", &[&name])));
}

/// The QR code way: scan the code on the other phone's Receive screen, then choose the files.
pub(crate) fn qr_send(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    if nearby(st, phone).is_none() {
        say(win, Some(w("f3_nearby_off")));
        return;
    }
    phone.scan_code(
        &w("f_share_qr_body"),
        Box::new(move |code| {
            let Some(code) = code else { return };
            later(
                move |win, st, phone| match files::localsend::read_code(&code) {
                    Some(p) => choose_files_for(win, st, phone, p),
                    None => say(win, Some(w("f3_not_code"))),
                },
            );
        }),
    );
}

/// Whether the selection menu offers "Send to a phone nearby".
pub(crate) fn can_send_nearby(st: &Ui) -> bool {
    st.t().on(keys::SHARE_LOCALSEND)
}

fn send_to(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, p: Peer, files: Vec<String>) {
    let Some(n) = nearby(st, phone) else { return };
    let out: Vec<Outgoing> = files
        .iter()
        .filter_map(|f| {
            let m = std::fs::metadata(f).ok().filter(|m| m.is_file())?;
            Some(Outgoing {
                name: name_of(f),
                size: m.len(),
                mime: kinds::mime_of(&kinds::extension(&name_of(f))),
                path: PathBuf::from(f),
            })
        })
        .collect();
    if out.is_empty() {
        say(win, Some(w("f3_only_files")));
        return;
    }
    let name = p.alias.clone();
    win.set_busy(true);
    win.set_busy_line(fill("f3_sending_to", &[&name]).into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let total: u64 = out.iter().map(|o| o.size).sum();
        let sizes: Vec<u64> = out.iter().map(|o| o.size).collect();
        let w2 = weak.clone();
        let who = name.clone();
        let got = n
            .send(&p, &out, &mut |i, sent| {
                let before: u64 = sizes.iter().take(i).sum();
                let pc = ((before + sent) * 100).checked_div(total).unwrap_or(100);
                let line = format!("{} {pc}%", fill("f3_sending_to", &[&who]));
                let w3 = w2.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = w3.upgrade() {
                        win.set_busy_line(line.into());
                    }
                });
            })
            .map(|_| out.len());
        finish(&weak, Done::Sent(got, name));
    });
}

fn show_peers_list(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, files: Vec<String>) {
    let Some(n) = nearby(st, phone) else {
        say(win, Some(w("f3_nearby_off")));
        return;
    };
    n.discover(phone.wifi_lock());
    let weak = win.as_weak();
    n.on_change(Some(Arc::new(move || {
        let weak = weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                win.invoke_file_in("t:peers".into());
            }
        });
    })));
    st.t3.list = Some(TList::Peers {
        peers: n.peers(),
        files,
    });
    if st.here != Place::More("t:peers".into()) {
        push(st, Place::More("t:peers".into()));
    }
    show_list(win, st, phone);
}

/// Receive: phones nearby may send to this phone while it's open.
pub(crate) fn open_receive(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(n) = nearby(st, phone) else {
        crate::more::show_parcels(win, st, phone);
        return;
    };
    n.set_listener(Some(Arc::new(Asker)));
    n.discover(phone.wifi_lock());
    if let Err(e) = n.start_server(&nearby::PORTS) {
        say(win, Some(e));
    }
    st.t3.got.clear();
    st.t3.list = Some(TList::Receive);
    push(st, Place::More("t:receive".into()));
    show_list(win, st, phone);
}

struct Asker;

impl Receiving for Asker {
    fn ask(&self, sender: &str, files: &[files::localsend::Offered]) -> bool {
        let (tx, rx): (Sender<bool>, Receiver<bool>) = channel();
        let sender = sender.to_string();
        let total: u64 = files.iter().map(|f| f.size).sum();
        let mut list: Vec<String> = files.iter().take(8).map(|f| f.name.clone()).collect();
        if files.len() > 8 {
            list.push("…".into());
        }
        let body = format!(
            "{}\n\n{}",
            list.join("\n"),
            files::size::words(total as i64)
        );
        later(move |win, st, _phone| {
            st.t3.asking = Some(tx);
            confirm(
                win,
                st,
                "t:take",
                &fill("f3_take_title", &[&sender]),
                &body,
                &w("f3_take"),
                &w("f3_no_thanks"),
                false,
            );
        });
        rx.recv_timeout(Duration::from_secs(60)).unwrap_or(false)
    }

    fn received(&self, path: &Path) {
        let p = path.to_string_lossy().into_owned();
        later(move |win, st, phone| {
            phone.media_changed(std::slice::from_ref(&p));
            say(win, Some(fill("f3_received", &[&name_of(&p)])));
            st.t3.got.push(p);
            if st.here == Place::More("t:receive".into()) {
                show_list(win, st, phone);
            }
        });
    }

    fn failed(&self, name: &str) {
        let name = name.to_string();
        later(move |win, _st, _phone| say(win, Some(fill("f3_failed", &[&name]))));
    }
}

// ---------------------------------------------------------------- the list screen, for these

fn show_list(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    win.set_ls_busy(false);
    win.set_ls_has_more(false);
    let folder = receive_folder(st, phone);
    let name = settings_of(st, phone).alias;
    match st.t3.list.as_ref() {
        Some(TList::Peers { peers, files }) => {
            let rows: Vec<FItem> = peers
                .iter()
                .map(|p| {
                    row(
                        &p.alias,
                        p.model.clone().unwrap_or_else(|| "LocalSend".into()),
                        "fl-phone",
                    )
                })
                .collect();
            win.set_ls_title(w("f3_send_nearby").into());
            win.set_ls_line(fill("f2_n_files", &[&files.len().to_string()]).into());
            win.set_ls_items(ModelRc::new(VecModel::from(rows)));
            win.set_ls_empty(w("f3_no_phones").into());
            win.set_ls_actions(tabs(&[("f2_refresh", "sync"), ("f_share_qr", "fl-qr")]));
        }
        Some(TList::Receive) => {
            let rows: Vec<FItem> = st
                .t3
                .got
                .iter()
                .rev()
                .map(|p| {
                    let size = std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
                    row(&name_of(p), files::size::words(size as i64), "")
                })
                .collect();
            win.set_ls_title(w("f_share_receive").into());
            win.set_ls_line(fill("f3_receive_line", &[&name]).into());
            win.set_ls_items(ModelRc::new(VecModel::from(rows)));
            win.set_ls_empty(fill("f3_got_none", &[&name_of(&folder.to_string_lossy())]).into());
            win.set_ls_actions(tabs(&[
                ("f3_show_code", "fl-qr"),
                ("f2_waiting", "fl-receive"),
                ("f3_open_folder", "fl-folder"),
            ]));
        }
        Some(TList::Pages { order, thumbs, .. }) => {
            let rows: Vec<FItem> = order
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let mut it = row(
                        &fill("pdf_page_n", &[&(i + 1).to_string()]),
                        match r.turn.rem_euclid(360) {
                            90 => w("pdf_turn_right"),
                            180 => w("f3_upside_down"),
                            270 => w("pdf_turn_left"),
                            _ if r.from != i => fill("f3_was_page", &[&(r.from + 1).to_string()]),
                            _ => String::new(),
                        },
                        "fl-pdf",
                    );
                    it.chosen = r.chosen;
                    if let Some(t) = thumbs.get(&r.from) {
                        it.thumb = t.clone();
                        it.has_thumb = true;
                    }
                    it
                })
                .collect();
            let picked = order.iter().filter(|r| r.chosen).count();
            win.set_ls_title(w("pdf_pages").into());
            win.set_ls_line(
                if picked > 0 {
                    fill("pdf_n_picked", &[&picked.to_string()])
                } else {
                    w("f3_pages_help")
                }
                .into(),
            );
            win.set_ls_items(ModelRc::new(VecModel::from(rows)));
            win.set_ls_empty(SharedString::new());
            win.set_ls_actions(tabs(&[
                ("pdf_turn_left", "turn"),
                ("pdf_turn_right", "turn"),
                ("f3_earlier", "back"),
                ("f3_later", "chevron"),
                ("pdf_remove", "fl-bin"),
                ("pdf_done", "check"),
            ]));
        }
        Some(TList::Hits(hits)) => {
            let rows: Vec<FItem> = hits
                .iter()
                .map(|h| {
                    row(
                        &fill("pdf_page_n", &[&(h.page + 1).to_string()]),
                        h.snippet.clone(),
                        "search",
                    )
                })
                .collect();
            win.set_ls_title(w("pdf_find").into());
            win.set_ls_line(SharedString::new());
            win.set_ls_items(ModelRc::new(VecModel::from(rows)));
            win.set_ls_empty(SharedString::new());
            win.set_ls_actions(ModelRc::new(VecModel::from(Vec::<Tab>::new())));
        }
        None => {}
    }
    win.set_screen(18);
}

fn mine(st: &Ui) -> bool {
    matches!(&st.here, Place::More(k) if k.starts_with("t:")) && st.t3.list.is_some()
}

/// Shows one of these screens again (Back came to it). False when it isn't one of them.
pub(crate) fn show_again(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, key: &str) -> bool {
    if key == "t:song" {
        show_song(win, st);
        return true;
    }
    if !key.starts_with("t:") {
        return false;
    }
    if st.t3.list.is_some() {
        show_list(win, st, phone);
    } else {
        go_back(win, st, phone);
    }
    true
}

/// A row tapped on these screens (true: handled).
pub(crate) fn list_tapped(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) -> bool {
    if !mine(st) {
        return false;
    }
    match st.t3.list.as_mut() {
        Some(TList::Peers { peers, files }) => {
            if let Some(p) = peers.get(i).cloned() {
                let files = files.clone();
                st.t3.list = None;
                go_back(win, st, phone);
                send_to(win, st, phone, p, files);
            }
        }
        Some(TList::Receive) => {
            if let Some(p) = st.t3.got.iter().rev().nth(i).cloned() {
                screens::open_file(win, st, phone, &p);
            }
        }
        Some(TList::Pages { order, .. }) => {
            if let Some(r) = order.get_mut(i) {
                r.chosen = !r.chosen;
            }
            show_list(win, st, phone);
        }
        Some(TList::Hits(hits)) => {
            if let Some(h) = hits.get(i).cloned() {
                st.t3.list = None;
                go_back(win, st, phone);
                if let Some((p, _, n)) = st.m.pdf.clone() {
                    st.m.pdf = Some((p, h.page.min(n.saturating_sub(1)), n));
                    crate::more::show_pdf(win, st, phone);
                }
            }
        }
        None => {}
    }
    true
}

/// Back on these screens (true: handled).
pub(crate) fn list_back(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) -> bool {
    if !mine(st) {
        return false;
    }
    match st.t3.list.as_ref() {
        Some(TList::Receive) => {
            if let Some(Some(n)) = NEARBY.get() {
                n.set_listener(None);
            }
        }
        Some(TList::Pages { changed: true, .. }) => {
            confirm(
                win,
                st,
                "t:pages_keep",
                &w("pdf_unsaved_title"),
                &w("pdf_pages_unsaved"),
                &w("pdf_done"),
                &w("pdf_discard"),
                false,
            );
            return true;
        }
        _ => {}
    }
    st.t3.list = None;
    go_back(win, st, phone);
    true
}

/// The action bar on these screens (true: handled).
pub(crate) fn list_action(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: i32) -> bool {
    if !mine(st) {
        return false;
    }
    match st.t3.list.as_mut() {
        Some(TList::Peers { files, .. }) => {
            if i == 0 {
                let files = files.clone();
                if let Some(n) = nearby(st, phone) {
                    n.announce();
                }
                show_peers_list(win, st, phone, files);
            } else {
                let files = files.clone();
                phone.scan_code(
                    &w("f_share_qr_body"),
                    Box::new(move |code| {
                        let Some(code) = code else { return };
                        later(
                            move |win, st, phone| match files::localsend::read_code(&code) {
                                Some(p) => {
                                    st.t3.list = None;
                                    go_back(win, st, phone);
                                    send_to(win, st, phone, p, files);
                                }
                                None => say(win, Some(w("f3_not_code"))),
                            },
                        );
                    }),
                );
            }
        }
        Some(TList::Receive) => match i {
            0 => {
                let Some(n) = nearby(st, phone) else {
                    return true;
                };
                match phone.nearby() {
                    Some((host, _)) => match n.receive_code(&host) {
                        Ok(code) => show_code(win, &w("f3_code_title"), &code, &w("f3_code_hint")),
                        Err(e) => say(win, Some(e)),
                    },
                    None => say(win, Some(w("f3_no_wifi"))),
                }
            }
            1 => crate::more::show_parcels(win, st, phone),
            _ => {
                let f = receive_folder(st, phone);
                let _ = std::fs::create_dir_all(&f);
                screens::open_folder(win, st, phone, &f.to_string_lossy());
            }
        },
        Some(TList::Pages { order, changed, .. }) => {
            let any = order.iter().any(|r| r.chosen);
            match i {
                0 | 1 if any => {
                    for r in order.iter_mut().filter(|r| r.chosen) {
                        r.turn += if i == 0 { -90 } else { 90 };
                    }
                    *changed = true;
                }
                2 if any => {
                    for k in 1..order.len() {
                        let up = order.get(k).is_some_and(|r| r.chosen)
                            && order.get(k - 1).is_some_and(|r| !r.chosen);
                        if up {
                            order.swap(k, k - 1);
                        }
                    }
                    *changed = true;
                }
                3 if any => {
                    for k in (0..order.len().saturating_sub(1)).rev() {
                        let down = order.get(k).is_some_and(|r| r.chosen)
                            && order.get(k + 1).is_some_and(|r| !r.chosen);
                        if down {
                            order.swap(k, k + 1);
                        }
                    }
                    *changed = true;
                }
                4 if any => {
                    if order.iter().all(|r| r.chosen) {
                        say(win, Some(w("pdf_last_page")));
                    } else {
                        order.retain(|r| !r.chosen);
                        *changed = true;
                    }
                }
                5 => {
                    pages_done(win, st, phone);
                    return true;
                }
                _ => say(win, Some(w("f3_pick_pages"))),
            }
            show_list(win, st, phone);
        }
        _ => {}
    }
    true
}

// ---------------------------------------------------------------- songs

/// Something sound is played through: the shell's speaker.
pub trait Speaker {
    /// Plays `pcm` (whole frames), waiting at most `wait` for room; the samples taken.
    fn write(&self, pcm: &[i16], wait: Duration) -> Result<usize, String>;
    /// Starts playing.
    fn start(&self);
    /// Pauses.
    fn pause(&self);
}

/// The phone's sound, from any thread.
pub trait Sound: Send + Sync {
    /// Opens the speaker for sound at `rate` with `channels`.
    fn speaker(&self, rate: u32, channels: u16) -> Result<Box<dyn Speaker>, String>;
    /// Playing starts (audio focus asked for) or stops.
    fn playing(&self, on: bool);
}

#[derive(Clone, Default)]
struct PlayView {
    path: String,
    playing: bool,
    at: u64,
    of: u64,
    problem: String,
}

enum Cmd {
    Load(String),
    Toggle,
    Skip(i64),
    Stop,
}

static PLAY: Mutex<Option<PlayView>> = Mutex::new(None);
static PLAYER: OnceLock<Sender<Cmd>> = OnceLock::new();

fn play_view() -> PlayView {
    PLAY.lock().ok().and_then(|p| p.clone()).unwrap_or_default()
}

fn set_view(f: impl FnOnce(&mut PlayView)) {
    if let Ok(mut p) = PLAY.lock() {
        f(p.get_or_insert_with(PlayView::default));
    }
}

fn player_thread(sound: Arc<dyn Sound>, rx: Receiver<Cmd>) {
    let mut dec: Option<plenty_audio::decode::Decoder> = None;
    let mut spk: Option<Box<dyn Speaker>> = None;
    let mut playing = false;
    let mut at_ms: u64 = 0;
    let mut frames: u64 = 0;
    loop {
        let cmd = if playing {
            rx.try_recv().ok()
        } else {
            match rx.recv_timeout(Duration::from_millis(500)) {
                Ok(c) => Some(c),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => None,
            }
        };
        match cmd {
            Some(Cmd::Load(path)) => {
                if let Some(s) = &spk {
                    s.pause();
                }
                spk = None;
                dec = None;
                match plenty_audio::decode::Decoder::open(Path::new(&path)) {
                    Ok(d) => {
                        match sound.speaker(d.rate(), u16::try_from(d.channels()).unwrap_or(2)) {
                            Ok(s) => {
                                let of = d.ms().unwrap_or(0);
                                s.start();
                                sound.playing(true);
                                spk = Some(s);
                                dec = Some(d);
                                playing = true;
                                at_ms = 0;
                                frames = 0;
                                set_view(|v| {
                                    *v = PlayView {
                                        path,
                                        playing: true,
                                        at: 0,
                                        of,
                                        problem: String::new(),
                                    }
                                });
                            }
                            Err(e) => set_view(|v| v.problem = e),
                        }
                    }
                    Err(_) => set_view(|v| v.problem = w("f3_cant_play")),
                }
            }
            Some(Cmd::Toggle) => {
                if dec.is_some() {
                    playing = !playing;
                    if let Some(s) = &spk {
                        if playing {
                            s.start();
                        } else {
                            s.pause();
                        }
                    }
                    sound.playing(playing);
                    set_view(|v| v.playing = playing);
                }
            }
            Some(Cmd::Skip(by)) => {
                if let Some(d) = dec.as_mut() {
                    let rate = u64::from(d.rate().max(1));
                    let now = at_ms + frames * 1000 / rate;
                    let to = (now as i64 + by).max(0) as u64;
                    if d.seek_ms(to).is_ok() {
                        at_ms = to;
                        frames = 0;
                        set_view(|v| v.at = to);
                    }
                }
            }
            Some(Cmd::Stop) => {
                if let Some(s) = &spk {
                    s.pause();
                }
                spk = None;
                dec = None;
                playing = false;
                sound.playing(false);
                if let Ok(mut p) = PLAY.lock() {
                    *p = None;
                }
            }
            None => {}
        }
        if !playing {
            continue;
        }
        let (Some(d), Some(s)) = (dec.as_mut(), spk.as_ref()) else {
            playing = false;
            continue;
        };
        match d.next_piece() {
            Ok(Some(pcm)) => {
                let ch = d.channels().max(1);
                let mut done = 0;
                while done < pcm.len() {
                    match s.write(pcm.get(done..).unwrap_or(&[]), Duration::from_millis(400)) {
                        Ok(0) | Err(_) => break,
                        Ok(n) => done += n,
                    }
                }
                frames += (pcm.len() / ch) as u64;
                let rate = u64::from(d.rate().max(1));
                let pos = at_ms + frames * 1000 / rate;
                set_view(|v| v.at = pos);
            }
            _ => {
                playing = false;
                std::thread::sleep(Duration::from_millis(250));
                s.pause();
                sound.playing(false);
                let _ = d.seek_ms(0);
                at_ms = 0;
                frames = 0;
                set_view(|v| {
                    v.playing = false;
                    v.at = 0;
                });
            }
        }
    }
}

fn player(phone: &dyn AppPhone) -> Option<&'static Sender<Cmd>> {
    if PLAYER.get().is_none() {
        let sound = phone.sound()?;
        let (tx, rx) = channel();
        if PLAYER.set(tx).is_ok() {
            std::thread::spawn(move || player_thread(sound, rx));
        }
    }
    PLAYER.get()
}

/// Plays a song in Files (false when this phone can't: it opens in another app).
pub(crate) fn open_song(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, path: &str) -> bool {
    let Some(tx) = player(phone) else {
        return false;
    };
    set_view(|v| {
        *v = PlayView {
            path: path.to_string(),
            ..PlayView::default()
        }
    });
    let _ = tx.send(Cmd::Load(path.to_string()));
    if st.here != Place::More("t:song".into()) {
        push(st, Place::More("t:song".into()));
    }
    show_song(win, st);
    let weak = win.as_weak();
    TICKER.with(|t| {
        let timer = slint::Timer::default();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(500),
            move || {
                if let Some(win) = weak.upgrade() {
                    win.invoke_file_in("t:tick".into());
                }
            },
        );
        *t.borrow_mut() = Some(timer);
    });
    true
}

fn clock(ms: u64) -> String {
    let s = ms / 1000;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, (s / 60) % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn show_song(win: &FilesWindow, st: &Ui) {
    let _ = st;
    let v = play_view();
    win.set_pv_title(name_of(&v.path).into());
    win.set_pv_line(
        if !v.problem.is_empty() {
            v.problem.clone()
        } else if v.of > 0 {
            fill("f3_at", &[&clock(v.at), &clock(v.of)])
        } else {
            clock(v.at)
        }
        .into(),
    );
    win.set_pv_has_photo(false);
    win.set_pv_actions(tabs(&[
        (
            if v.playing { "f3_pause" } else { "f3_play" },
            if v.playing { "pause" } else { "play" },
        ),
        ("f3_back10", "back-10"),
        ("f3_ahead10", "forward-10"),
        ("fn_share", "fl-share"),
        ("mv_open_with", "fl-open-with"),
    ]));
    win.set_screen(10);
}

fn stop_song() {
    if let Some(tx) = PLAYER.get() {
        let _ = tx.send(Cmd::Stop);
    }
    TICKER.with(|t| *t.borrow_mut() = None);
}

/// The picture screen's action bar while a song or a PDF shows (true: handled).
pub(crate) fn pv_action(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: i32) -> bool {
    if st.here == Place::More("t:song".into()) {
        let v = play_view();
        let tx = PLAYER.get();
        match i {
            0 => {
                if let Some(tx) = tx {
                    if v.playing || (!v.path.is_empty() && v.problem.is_empty()) {
                        let _ = tx.send(Cmd::Toggle);
                        set_view(|x| x.playing = !x.playing);
                    }
                }
            }
            1 | 2 => {
                if let Some(tx) = tx {
                    let _ = tx.send(Cmd::Skip(if i == 1 { -10_000 } else { 10_000 }));
                }
            }
            3 => {
                let mime = kinds::mime_of(&kinds::extension(&name_of(&v.path)));
                let _ = phone.share_paths(std::slice::from_ref(&v.path), &mime);
            }
            _ => {
                let mime = kinds::mime_of(&kinds::extension(&name_of(&v.path)));
                if !phone.open_file(&v.path, &mime, true) {
                    say(win, Some(w("fn_no_app")));
                }
            }
        }
        show_song(win, st);
        return true;
    }
    if st.here == Place::More("pdf".into()) && i == 5 {
        pdf_tools(win, st);
        return true;
    }
    false
}

/// Back on the picture screen (true: handled here).
pub(crate) fn pv_back(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) -> bool {
    if st.here == Place::More("t:song".into()) {
        stop_song();
        go_back(win, st, phone);
        return true;
    }
    if st.here == Place::More("pdf".into()) && st.t3.pdf.as_ref().is_some_and(|p| p.dirty) {
        confirm(
            win,
            st,
            "t:pdf_leave",
            &w("pdf_unsaved_title"),
            &w("pdf_unsaved_body"),
            &w("pdf_save"),
            &w("pdf_discard"),
            false,
        );
        return true;
    }
    if st.here == Place::More("pdf".into()) {
        st.t3.pdf = None;
    }
    false
}

// ---------------------------------------------------------------- PDF pages

/// The PDF's title: the file opened, also while its working copy shows.
pub(crate) fn pdf_title(st: &Ui, shown: &str) -> String {
    match st.t3.pdf.as_ref() {
        Some(p) if p.work == shown => {
            let n = name_of(&p.original);
            if p.dirty {
                format!("{n} · {}", w("pdf_unsaved"))
            } else {
                n
            }
        }
        _ => name_of(shown),
    }
}

/// Draws the PDF page away from the screen's thread, when the phone can (true: it will come in `t:done`).
pub(crate) fn draw_page(win: &FilesWindow, phone: &dyn AppPhone, path: &str, page: usize) -> bool {
    let Some(d) = phone.pdf_drawer() else {
        return false;
    };
    let weak = win.as_weak();
    let p = path.to_string();
    std::thread::spawn(move || {
        if let Some((wd, ht, px)) = d(p.as_str(), page, 1440) {
            finish(&weak, Done::Page(p, page, wd, ht, px));
        }
    });
    true
}

fn work_of(st: &mut Ui) -> Option<(String, usize, usize)> {
    let (path, page, n) = st.m.pdf.clone()?;
    if st.t3.pdf.as_ref().is_none_or(|p| p.work != path) {
        st.t3.pdf = Some(PdfWork {
            original: path.clone(),
            work: path.clone(),
            history: Vec::new(),
            dirty: false,
            password: None,
            password_changed: false,
        });
    }
    Some((path, page, n))
}

/// The PDF being worked on: its working copy, the page shown and how many (marks.rs).
pub(crate) fn work_now(st: &mut Ui) -> Option<(String, usize, usize)> {
    work_of(st)
}

/// A PDF opened unlocked from `original` (it had a password): `work` is its working copy, `password` goes back on
/// when it's saved or shared.
pub(crate) fn start_work(st: &mut Ui, original: &str, work: &str, password: Option<String>) {
    st.t3.pdf = Some(PdfWork {
        original: original.to_string(),
        work: work.to_string(),
        history: Vec::new(),
        dirty: false,
        password,
        password_changed: false,
    });
}

/// The PDF's file, its working copy and its password.
pub(crate) fn pdf_parts(st: &Ui) -> Option<(String, String, Option<String>)> {
    st.t3
        .pdf
        .as_ref()
        .map(|p| (p.original.clone(), p.work.clone(), p.password.clone()))
}

/// The password the PDF goes out with.
pub(crate) fn pdf_password(st: &Ui) -> Option<String> {
    st.t3.pdf.as_ref().and_then(|p| p.password.clone())
}

/// A password added to the PDF, or taken off (None): a change to save.
pub(crate) fn set_pdf_password(st: &mut Ui, password: Option<String>) {
    if work_of(st).is_none() {
        return;
    }
    if let Some(p) = st.t3.pdf.as_mut() {
        p.password = password;
        p.password_changed = true;
        p.dirty = true;
    }
}

/// A new working copy made away from the screen (marks, a filled form): kept, with the old one for Undo.
pub(crate) fn changed(weak: &slint::Weak<FilesWindow>, got: Result<String, String>, page: usize) {
    finish(weak, Done::PdfChanged(got, page));
}

/// New files made from the PDF (pages as pictures): said, and the phone's gallery told.
pub(crate) fn made(weak: &slint::Weak<FilesWindow>, got: Result<Vec<String>, String>) {
    finish(weak, Done::Made(got));
}

/// A new working copy's file.
pub(crate) fn scratch(phone: &dyn AppPhone) -> PathBuf {
    scratch_pdf(phone)
}

fn pdf_tools(win: &FilesWindow, st: &mut Ui) {
    let Some(_) = work_of(st) else { return };
    let (undo, dirty) = st
        .t3
        .pdf
        .as_ref()
        .map_or((false, false), |p| (!p.history.is_empty(), p.dirty));
    // 0.20.4's Tools (Mark it up, Text, Pages), then its More
    let mut items = crate::marks::mark_items();
    items.extend([
        (w("pdf_find"), "find".to_string(), false),
        (w("pdf_pages"), "pages".into(), false),
        (w("pdf_rotate_page"), "turn".into(), false),
        (w("pdf_remove_page"), "remove".into(), true),
        (w("pdf_merge"), "merge".into(), false),
        (w("pdf_split"), "split".into(), false),
    ]);
    items.extend(crate::marks::more_items(st));
    if undo {
        items.push((w("pdf_undo"), "undo".into(), false));
    }
    if dirty {
        items.push((w("pdf_save_over"), "save".into(), false));
        items.push((w("pdf_save_copy"), "save_copy".into(), false));
    }
    menu(win, st, "t:pdf", items);
}

fn scratch_pdf(phone: &dyn AppPhone) -> PathBuf {
    let d = phone.cache_dir().join("pdfwork");
    let _ = std::fs::create_dir_all(&d);
    d.join(format!("work-{}.pdf", crate::now_ms()))
}

/// Runs a change on the PDF away from the screen; its result becomes the working copy.
fn pdf_change(
    win: &FilesWindow,
    phone: &dyn AppPhone,
    path: String,
    page: usize,
    job: impl FnOnce(&[u8]) -> Result<Vec<u8>, pp::PageProblem> + Send + 'static,
) {
    let out = scratch_pdf(phone);
    win.set_busy(true);
    win.set_busy_line(w("pdf_working").into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let got = std::fs::read(&path)
            .map_err(|_| w("pdf_cant_open"))
            .and_then(|b| job(&b).map_err(|e| e.words().to_string()))
            .and_then(|b| std::fs::write(&out, b).map_err(|_| w("pdf_change_failed")))
            .map(|_| out.to_string_lossy().into_owned());
        finish(&weak, Done::PdfChanged(got, page));
    });
}

fn pages_done(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(TList::Pages { order, .. }) = st.t3.list.take() else {
        return;
    };
    go_back(win, st, phone);
    let Some((path, page, _)) = work_of(st) else {
        return;
    };
    let picks: Vec<Pick> = order
        .iter()
        .map(|r| Pick {
            from: r.from,
            turn: r.turn,
        })
        .collect();
    pdf_change(win, phone, path, page, move |b| pp::arrange(b, &picks));
}

fn open_pages(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some((path, _, n)) = work_of(st) else {
        return;
    };
    st.t3.list = Some(TList::Pages {
        order: (0..n)
            .map(|from| PageRow {
                from,
                turn: 0,
                chosen: false,
            })
            .collect(),
        thumbs: HashMap::new(),
        changed: false,
    });
    push(st, Place::More("t:pages".into()));
    show_list(win, st, phone);
    // the thumbnails, a page at a time, away from the screen
    if let Some(d) = phone.pdf_drawer() {
        let weak = win.as_weak();
        std::thread::spawn(move || {
            for i in 0..n.min(500) {
                if let Some((wd, ht, px)) = d(path.as_str(), i, 120) {
                    finish(&weak, Done::Thumb(i, wd, ht, px));
                }
            }
        });
    }
}

/// A menu choice on these screens (true: handled).
pub(crate) fn menu_picked(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) -> bool {
    match (what, v) {
        ("selection", "nearby") => {
            let list = screens::chosen_paths(st);
            st.d.selecting = false;
            match st.t3.peer.take() {
                Some(p) => send_to(win, st, phone, p, list),
                None => show_peers_list(win, st, phone, list),
            }
        }
        ("t:pdf", "find") => ask_text(
            win,
            st,
            "t:pdf_find",
            &w("pdf_find"),
            "",
            &w("pdf_find_hint"),
            "",
            &w("pdf_find"),
        ),
        ("t:pdf", "pages") => open_pages(win, st, phone),
        ("t:pdf", "turn") | ("t:pdf", "remove") => {
            let Some((path, page, n)) = work_of(st) else {
                return true;
            };
            if v == "remove" && n <= 1 {
                say(win, Some(w("pdf_last_page")));
                return true;
            }
            let picks: Vec<Pick> = (0..n)
                .filter(|i| v == "turn" || *i != page)
                .map(|i| Pick {
                    from: i,
                    turn: if v == "turn" && i == page { 90 } else { 0 },
                })
                .collect();
            pdf_change(win, phone, path, page, move |b| pp::arrange(b, &picks));
        }
        ("t:pdf", "merge") => {
            let Some((path, page, _)) = work_of(st) else {
                return true;
            };
            let out = scratch_pdf(phone);
            let weak = win.as_weak();
            phone.pick_big(
                "application/pdf",
                Box::new(move |got| {
                    let Some(other) = got else { return };
                    let w2 = weak.clone();
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = w2.upgrade() {
                            win.set_busy(true);
                            win.set_busy_line(w("pdf_working").into());
                        }
                    });
                    let got = std::fs::read(&path)
                        .map_err(|_| w("pdf_cant_open"))
                        .and_then(|b| {
                            pp::merge(&b, &[other.bytes.as_slice()])
                                .map_err(|e| e.words().to_string())
                        })
                        .and_then(|b| std::fs::write(&out, b).map_err(|_| w("pdf_change_failed")))
                        .map(|_| out.to_string_lossy().into_owned());
                    finish(&weak, Done::PdfChanged(got, page));
                }),
            );
        }
        ("t:pdf", "split") => {
            let Some((_, _, n)) = work_of(st) else {
                return true;
            };
            if n < 2 {
                say(win, Some(w("pdf_one_page")));
                return true;
            }
            menu(
                win,
                st,
                "t:split",
                vec![
                    (w("pdf_split_each"), "each".into(), false),
                    (w("pdf_split_range"), "range".into(), false),
                ],
            );
        }
        ("t:split", "each") => split(win, st, phone, None),
        ("t:split", "range") => {
            let n = st.m.pdf.as_ref().map_or(0, |p| p.2);
            ask_text(
                win,
                st,
                "t:split_range",
                &w("pdf_split_range"),
                &w("pdf_split_range_note"),
                &fill("pdf_split_range_body", &[&n.to_string()]),
                &format!("1-{n}"),
                &w("pdf_split"),
            );
        }
        ("t:pdf", "undo") => {
            let back = st.t3.pdf.as_mut().and_then(|p| {
                let b = p.history.pop()?;
                p.work = b.clone();
                p.dirty = !p.history.is_empty() || p.password_changed;
                Some(b)
            });
            if let (Some(b), Some((_, page, _))) = (back, st.m.pdf.clone()) {
                show_work(win, st, phone, b, page);
            }
        }
        ("t:pdf", "save") | ("t:pdf", "save_copy") => save_pdf(win, st, phone, v == "save_copy"),
        _ => return false,
    }
    true
}

fn show_work(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, path: String, page: usize) {
    match phone.pdf_pages(&path) {
        Ok(n) if n > 0 => {
            st.m.pdf = Some((path, page.min(n - 1), n));
            crate::more::show_pdf(win, st, phone);
        }
        _ => say(win, Some(w("pdf_change_failed"))),
    }
}

pub(crate) fn out_dir(st: &Ui, phone: &dyn AppPhone) -> PathBuf {
    let original = st
        .t3
        .pdf
        .as_ref()
        .map(|p| p.original.clone())
        .or_else(|| st.m.pdf.as_ref().map(|p| p.0.clone()))
        .unwrap_or_default();
    let cache = phone.cache_dir();
    match Path::new(&original).parent() {
        Some(d) if !d.starts_with(&cache) && d.is_dir() => d.to_path_buf(),
        _ => PathBuf::from(format!(
            "{}/Download/Plenty Files",
            files_logic::phone::phone_root(phone)
        )),
    }
}

pub(crate) fn base_name(st: &Ui) -> String {
    let original = st
        .t3
        .pdf
        .as_ref()
        .map(|p| p.original.clone())
        .or_else(|| st.m.pdf.as_ref().map(|p| p.0.clone()))
        .unwrap_or_default();
    let n = name_of(&original);
    n.strip_suffix(".pdf")
        .or_else(|| n.strip_suffix(".PDF"))
        .unwrap_or(&n)
        .to_string()
}

fn split(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    ranges: Option<Vec<(usize, usize)>>,
) {
    let Some((path, _, n)) = work_of(st) else {
        return;
    };
    let base = base_name(st);
    let dir = out_dir(st, phone);
    win.set_busy(true);
    win.set_busy_line(w("pdf_working").into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let got = std::fs::read(&path)
            .map_err(|_| w("pdf_cant_open"))
            .and_then(|b| {
                let mut made = Vec::new();
                let (folder, parts): (PathBuf, Vec<(usize, usize, String)>) = match ranges {
                    None => {
                        let folder = files_logic::archives::free_path(&dir, &base);
                        let _ = std::fs::create_dir_all(&folder);
                        let parts = (0..n)
                            .map(|i| (i, i, format!("{base} - {}.pdf", i + 1)))
                            .collect();
                        (folder, parts)
                    }
                    Some(rs) => {
                        let _ = std::fs::create_dir_all(&dir);
                        let parts = rs
                            .into_iter()
                            .map(|(a, z)| {
                                let label = if a == z {
                                    format!("{}", a + 1)
                                } else {
                                    format!("{}-{}", a + 1, z + 1)
                                };
                                (a, z, format!("{base} ({label}).pdf"))
                            })
                            .collect();
                        (dir.clone(), parts)
                    }
                };
                for (a, z, name) in parts {
                    let bytes = pp::extract(&b, a, z).map_err(|e| e.words().to_string())?;
                    let to = files_logic::archives::free_path(&folder, &name);
                    std::fs::write(&to, bytes).map_err(|_| w("pdf_change_failed"))?;
                    made.push(to.to_string_lossy().into_owned());
                }
                Ok(made)
            });
        finish(&weak, Done::Made(got));
    });
}

fn save_pdf(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, copy: bool) {
    let Some(p) = st.t3.pdf.as_ref() else { return };
    let (work, original, password) = (p.work.clone(), p.original.clone(), p.password.clone());
    let to = if copy {
        let dir = Path::new(&original)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        files_logic::archives::free_path(&dir, &format!("{} (edited).pdf", base_name(st)))
    } else {
        PathBuf::from(&original)
    };
    // the old version goes to the bin, as 0.20.4 did (where the drive has one)
    if !copy && st.t().state.shared.use_bin {
        let mut t = st.t();
        let _ = files_logic::fsops::to_bin(&mut t, phone, std::slice::from_ref(&original));
    }
    win.set_busy(true);
    win.set_busy_line(w("pdf_working").into());
    let weak = win.as_weak();
    std::thread::spawn(move || {
        // written beside it first, then put in its place, so a failed save never leaves half a file
        let tmp = to.with_extension("pdf.part");
        // locked again when it was, or a password was added (0.20.4's sealed())
        let got = std::fs::read(&work)
            .and_then(|b| match password.as_deref() {
                Some(pw) => files_logic::pdfedit::protect(&b, pw)
                    .map_err(|_| std::io::Error::other("locking")),
                None => Ok(b),
            })
            .and_then(|b| std::fs::write(&tmp, b))
            .and_then(|_| std::fs::rename(&tmp, &to))
            .map(|_| to.to_string_lossy().into_owned())
            .map_err(|_| {
                let _ = std::fs::remove_file(&tmp);
                w("pdf_save_failed")
            });
        finish(&weak, Done::Saved(got));
    });
}

// ---------------------------------------------------------------- SFTP keys and another app's folder

/// An SFTP place didn't open because its key isn't trusted yet (or changed): asks (true: it was that).
pub(crate) fn key_problem(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: &str,
    e: &str,
) -> bool {
    use files_logic::places::{CHANGED_KEY, NEW_KEY};
    let (fp, changed) = if let Some(f) = e.strip_prefix(NEW_KEY) {
        (f.to_string(), false)
    } else if let Some(f) = e.strip_prefix(CHANGED_KEY) {
        (f.to_string(), true)
    } else {
        return false;
    };
    let name = st.t().cloud(id).map(|c| c.name.clone()).unwrap_or_default();
    st.m.list = None;
    go_back(win, st, phone);
    st.t3.trust = Some((id.to_string(), fp.clone()));
    // in groups, so a long fingerprint wraps instead of running off the dialog's edge
    let shown = files::misc::fingerprint_grouped(&fp);
    if changed {
        confirm(
            win,
            st,
            "t:trust",
            &w("f3_changed_title"),
            &fill("f3_changed_body", &[&name, &shown]),
            &w("f3_trust"),
            &w("cancel"),
            true,
        );
    } else {
        confirm(
            win,
            st,
            "t:trust",
            &w("f3_trust_title"),
            &fill("f3_trust_body", &[&name, &shown]),
            &w("f3_trust"),
            &w("cancel"),
            false,
        );
    }
    true
}

/// Add a cloud › Another app's folder: Android's folder picker, then it's a place like any other.
pub(crate) fn add_other_apps_folder(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let _ = (win, st);
    phone.pick_folder(Box::new(move |tree| {
        let Some(tree) = tree else { return };
        later(move |win, st, phone| {
            let id = files_logic::phone::Ids::new(phone).next();
            let name = folder_name(&tree);
            let c = files::clouds::CloudAccount {
                id,
                kind: files::clouds::CloudType::Saf,
                name: name.clone(),
                address: tree,
                user: String::new(),
                folder: String::new(),
                port: 0,
                extra: serde_json::Map::new(),
            };
            {
                let mut t = st.t();
                t.put_cloud(c);
                let _ = t.save_state();
            }
            go_back(win, st, phone);
            say(win, Some(fill("f3_folder_added", &[&name])));
        });
    }));
}

// ---------------------------------------------------------------- answers

/// A line typed for these screens (true: handled).
pub(crate) fn text_done(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    text: &str,
) -> bool {
    match what {
        "t:pdf_find" => {
            let q = text.trim().to_string();
            if q.is_empty() {
                return true;
            }
            let Some((path, _, _)) = work_of(st) else {
                return true;
            };
            win.set_busy(true);
            win.set_busy_line(w("pdf_working").into());
            let weak = win.as_weak();
            std::thread::spawn(move || {
                let got = std::fs::read(&path)
                    .map_err(|_| w("pdf_cant_open"))
                    .and_then(|b| pp::find(&b, &q).map_err(|e| e.words().to_string()));
                finish(&weak, Done::Found(q, got));
            });
        }
        "t:split_range" => {
            let n = st.m.pdf.as_ref().map_or(0, |p| p.2);
            let rs = pp::ranges(text, n);
            if rs.is_empty() {
                say(win, Some(w("pdf_bad_range")));
            } else {
                split(win, st, phone, Some(rs));
            }
        }
        _ => return false,
    }
    true
}

/// A confirm dialog's main button (true: handled).
pub(crate) fn confirmed(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) -> bool {
    match what {
        "t:take" => {
            if let Some(tx) = st.t3.asking.take() {
                let _ = tx.send(true);
            }
        }
        "t:trust" => {
            if let Some((id, fp)) = st.t3.trust.take() {
                {
                    let mut t = st.t();
                    t.state.host_keys.insert(id.clone(), fp);
                    let _ = t.save_state();
                }
                crate::more::open_cloud(win, st, phone, &id);
            }
        }
        "t:pages_keep" => pages_done(win, st, phone),
        "t:pdf_leave" => {
            // saved away from the screen with what it needs; the PDF closes now
            save_pdf(win, st, phone, false);
            st.t3.pdf = None;
            go_back(win, st, phone);
        }
        _ => return false,
    }
    true
}

/// A confirm dialog's other button, or Back (true: handled).
pub(crate) fn cancelled(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: Option<&str>,
) -> bool {
    match what {
        Some("t:take") => {
            if let Some(tx) = st.t3.asking.take() {
                let _ = tx.send(false);
            }
        }
        Some("t:trust") => st.t3.trust = None,
        Some("t:pages_keep") => {
            st.t3.list = None;
            go_back(win, st, phone);
        }
        Some("t:pdf_leave") => {
            st.t3.pdf = None;
            go_back(win, st, phone);
        }
        _ => return false,
    }
    true
}

/// Work done away from the screen, and the phones nearby changing (true: handled).
pub(crate) fn file_in(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, tag: &str) -> bool {
    match tag {
        "t:peers" => {
            let Some(Some(n)) = NEARBY.get() else {
                return true;
            };
            if let Some(TList::Peers { peers, .. }) = st.t3.list.as_mut() {
                *peers = n.peers();
                if st.here == Place::More("t:peers".into()) {
                    show_list(win, st, phone);
                }
            }
            if win.get_screen() == 0 && win.get_tab() == 3 {
                draw_peers(win, n);
            }
        }
        "t:tick" => {
            if st.here == Place::More("t:song".into())
                && win.get_dialog() == 0
                && win.get_menu() == 0
            {
                show_song(win, st);
            } else if st.here != Place::More("t:song".into()) {
                stop_song();
            }
        }
        "t:done" => {
            let done: Vec<Done> = DONE
                .lock()
                .map(|mut q| std::mem::take(&mut *q))
                .unwrap_or_default();
            for d in done {
                done_one(win, st, phone, d);
            }
        }
        _ => return false,
    }
    true
}

fn done_one(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, d: Done) {
    match d {
        Done::Thumb(i, wd, ht, px) => {
            if let Some(TList::Pages { thumbs, .. }) = st.t3.list.as_mut() {
                thumbs.insert(i, image_of(wd, ht, &px));
                if st.here == Place::More("t:pages".into()) && win.get_screen() == 18 {
                    show_list(win, st, phone);
                }
            }
            return;
        }
        Done::Page(path, page, wd, ht, px) => {
            if st.here == Place::More("pdf".into())
                && st
                    .m
                    .pdf
                    .as_ref()
                    .is_some_and(|(p, at, _)| *p == path && *at == page)
            {
                win.set_pv_photo(image_of(wd, ht, &px));
                win.set_pv_has_photo(true);
            }
            return;
        }
        _ => {}
    }
    win.set_busy(false);
    match d {
        Done::Sent(got, name) => match got {
            Ok(n) => {
                say(win, Some(fill("f3_sent", &[&n.to_string(), &name])));
                st.t3.peer = None;
                screens::show_folder(win, st, phone);
            }
            Err(p) => say(win, Some(w(p.key()))),
        },
        Done::PdfChanged(got, page) => match got {
            Ok(new) => {
                if let Some(p) = st.t3.pdf.as_mut() {
                    let old = std::mem::replace(&mut p.work, new.clone());
                    p.history.push(old);
                    p.dirty = true;
                }
                show_work(win, st, phone, new, page);
            }
            Err(e) => say(win, Some(e)),
        },
        Done::Found(q, got) => match got {
            Ok(hits) if hits.is_empty() => say(win, Some(fill("pdf_find_none", &[&q]))),
            Ok(hits) => {
                st.t3.list = Some(TList::Hits(hits));
                push(st, Place::More("t:hits".into()));
                show_list(win, st, phone);
            }
            Err(e) => say(win, Some(e)),
        },
        Done::Made(got) => match got {
            Ok(made) => {
                phone.media_changed(&made);
                let folder = made
                    .first()
                    .and_then(|f| Path::new(f).parent())
                    .map(|p| name_of(&p.to_string_lossy()))
                    .unwrap_or_default();
                say(
                    win,
                    Some(if let [one] = made.as_slice() {
                        fill("pdf_made_one", &[&name_of(one), &folder])
                    } else {
                        fill("pdf_made_many", &[&made.len().to_string(), &folder])
                    }),
                );
            }
            Err(e) => say(win, Some(e)),
        },
        Done::Saved(got) => match got {
            Ok(path) => {
                phone.media_changed(std::slice::from_ref(&path));
                let leaving = st.here == Place::More("pdf".into()) && win.get_screen() == 10;
                if let Some(p) = st.t3.pdf.as_mut() {
                    p.dirty = false;
                    p.history.clear();
                    p.password_changed = false;
                }
                say(win, Some(fill("pdf_saved_as", &[&name_of(&path)])));
                if leaving {
                    crate::more::show_pdf(win, st, phone);
                }
            }
            Err(e) => say(win, Some(e)),
        },
        Done::Thumb(..) | Done::Page(..) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_from_addresses() {
        assert_eq!(
            folder_name(
                "content://com.android.externalstorage.documents/tree/primary%3ADocuments%2FWork"
            ),
            "Work"
        );
        assert_eq!(folder_name("content://x/tree/primary%3A"), "primary");
        assert_eq!(clock(83_000), "1:23");
        assert_eq!(clock(3_723_000), "1:02:03");
    }
}
