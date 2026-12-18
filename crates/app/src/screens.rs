//! Files' own screens (design handover §5): Browse, Clean, Scan and Share; a folder (with the category screens,
//! Favourites, Recent files and the safe folder) with path chips, Sort, View and ⋮; Selecting with Share, Move to bin
//! and the ⋮ of handover §5.3; New; the pages (Review, Storage map, File info, Add a cloud or share, a cloud); the
//! sign-in form; the text editor; pictures with their action bar.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use files::clean::Kind;
use files::clouds::{CloudAccount, CloudType};
use files::kinds::{self, Category, Viewer};
use files::paths::{self, Root};
use files::settings as keys;
use files::sort;
use files_logic::fsops::{self, Item};
use files_logic::phone::Phone;
use files_logic::{count, fill, w};
use plenty_shell::storage::PlaceKind;
use plenty_ui::settings::{make, Section};
use slint::{Color, ComponentHandle, ModelRc, SharedString, VecModel};

use crate::{
    choose, confirm, go_back, icon, kept, menu, on, push, say, say_undo, settings_sections,
    strings, take, AppPhone, CRow, FCat, FField, FItem, FPlace, FilesWindow, Place, Tab, Ui,
};

/// What a folder screen shows.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Where {
    /// A folder on the phone.
    Dir(String),
    /// A category (None: Downloads).
    Category(Option<Category>),
    /// Favourites.
    Favourites,
    /// Recent files (family answer 69).
    Recent,
    /// The safe folder.
    Safe,
}

/// What choosing a folder is for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Choose {
    /// Copy these here.
    CopyTo(Vec<String>),
    /// Move these here.
    MoveTo(Vec<String>),
    /// A setting's folder (Home folder, Save scans to, Save received files to).
    Setting(&'static str),
    /// Files shared into Files, saved here (moved from the cache).
    Save(Vec<String>),
    /// The folder for a new file another app asked to make.
    Reply,
}

/// The folder screen's state.
#[derive(Debug, Clone, Default)]
pub(crate) struct FolderState {
    /// What's shown.
    pub wh: Option<Where>,
    /// The list.
    pub items: Vec<Item>,
    /// Which are chosen while selecting.
    pub chosen: Vec<bool>,
    /// Selecting.
    pub selecting: bool,
    /// The search box.
    pub query: String,
    /// Choosing a folder for something.
    pub choose: Option<Choose>,
    /// The path chips' folders.
    pub chips: Vec<String>,
    /// How deep the places were when choosing started.
    pub choose_from: usize,
}

/// The sign-in form (handover §5.7).
#[derive(Debug, Clone)]
pub(crate) struct CloudForm {
    /// The cloud being changed ("" for a new one).
    pub id: String,
    /// Its kind.
    pub kind: CloudType,
    /// Each field: its key, label, kind (0 words, 1 a number, 3 a switch, 11 a password) and text.
    pub fields: Vec<(&'static str, String, i32, String)>,
    /// Anything changed.
    pub changed: bool,
}

fn colour(c: u32) -> Color {
    Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
}

/// The storage places as roots for paths in words.
pub(crate) fn roots(phone: &dyn AppPhone) -> Vec<Root> {
    let mut out: Vec<Root> = phone
        .places()
        .into_iter()
        .map(|p| Root {
            name: match p.kind {
                PlaceKind::Phone => w("f_this_phone"),
                PlaceKind::SdCard => w("f_sd_card"),
                PlaceKind::Usb => w("f_usb_drive"),
            },
            path: p.path,
        })
        .collect();
    if out.is_empty() {
        out.push(Root {
            name: w("f_this_phone"),
            path: files_logic::phone::phone_root(phone),
        });
    }
    out
}

fn item_row(phone: &dyn AppPhone, i: &Item, chosen: bool) -> FItem {
    let (ic, tint) = kinds::icon(&i.name, i.is_dir);
    let day = files_logic::phone::day_words(phone, i.modified);
    FItem {
        name: i.name.clone().into(),
        line: if i.is_dir {
            files::info::folder_line(i.children, &day)
        } else {
            files::info::file_line(i.size, &day)
        }
        .into(),
        icon: icon(ic),
        tint: colour(tint),
        chosen,
        thumb: slint::Image::default(),
        has_thumb: false,
    }
}

fn items_model(phone: &dyn AppPhone, list: &[Item], chosen: &[bool]) -> ModelRc<FItem> {
    ModelRc::new(VecModel::from(
        list.iter()
            .enumerate()
            .map(|(n, i)| item_row(phone, i, chosen.get(n).copied().unwrap_or(false)))
            .collect::<Vec<_>>(),
    ))
}

// ---------------------------------------------------------------- the tabs

/// The words that don't change.
pub(crate) fn words(win: &FilesWindow) {
    win.set_b_access_title(w("f_access_title").into());
    win.set_b_access_line(w("f_access_body").into());
    win.set_b_access_allow(w("f_access_grant").into());
    win.set_b_access_later(w("f_access_later").into());
    win.set_b_cats_label(w("fn_categories").into());
    win.set_b_places_label(w("f_storage_and_clouds").into());
    win.set_b_add_cloud(w("f_add_cloud").into());
    win.set_b_found_none(w("fn_nothing_found").into());
    win.set_b_collections(strings(vec![
        w("f_favourites"),
        w("fn_recent"),
        w("f_safe_folder"),
        w("f_bin"),
    ]));
    win.set_c_map(w("f_storage_map").into());
    win.set_c_looking_line(w("f_clean_looking").into());
    win.set_c_nothing(w("f_clean_nothing").into());
    win.set_c_note(w("f_clean_note").into());
    win.set_s_title(w("f_scan_title").into());
    win.set_s_line(w("fn_scan_line").into());
    win.set_s_start(w("f_scan_start").into());
    win.set_s_photos(w("f_scan_from_photos").into());
    win.set_s_recent_label(w("f_scan_recent").into());
    win.set_s_none(w("f_scan_none").into());
    win.set_sh_send(w("f_share_send").into());
    win.set_sh_receive(w("f_share_receive").into());
    win.set_sh_nearby_label(w("sh_nearby").into());
    win.set_sh_nearby_line(w("sh_nearby_none").into());
    win.set_sh_other_label(w("f_share_other_ways").into());
    let ways = [
        ("f_share_qr", "fl-qr"),
        ("f_share_bt", "fl-bluetooth"),
        ("f_share_apps", "fl-share"),
        ("ps_title", "fl-send"),
    ];
    win.set_sh_ways(ModelRc::new(VecModel::from(
        ways.iter()
            .map(|(t, i)| CRow {
                title: w(t).into(),
                line: SharedString::new(),
                icon: icon(i),
                button: SharedString::new(),
            })
            .collect::<Vec<_>>(),
    )));
    win.set_so_sort_title(w("f_sort").into());
    win.set_so_by_label(w("fn_sort_by").into());
    win.set_so_by(strings(vec![
        w("fn_sort_name"),
        w("fn_sort_size"),
        w("fn_sort_changed"),
        w("fn_sort_type"),
    ]));
    win.set_so_order_label(w("fn_sort_order").into());
    win.set_so_order(strings(vec![w("fn_sort_up"), w("fn_sort_down")]));
    win.set_so_numeric_label(w("fn_sort_numbers").into());
    win.set_so_here_label(w("fn_only_here").into());
    win.set_so_main(w("f_sort").into());
    win.set_vw_title(w("f_view").into());
    win.set_vw_options(strings(vec![w("fn_view_list"), w("fn_view_grid")]));
    win.set_w_share(w("fn_share").into());
    win.set_w_choose(w("fn_choose").into());
}

/// Shows the tab on show.
pub(crate) fn show_main(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    win.set_back_twice(st.t().on(keys::PRESS_BACK_TWICE));
    if win.get_tab() != 3 {
        crate::third::share_hidden(st);
    }
    match win.get_tab() {
        1 => show_clean(win, st, phone),
        2 => show_scan(win, st, phone),
        3 => show_share(win, st, phone),
        _ => show_browse(win, st, phone),
    }
}

fn place_icon(kind: PlaceKind) -> &'static str {
    match kind {
        PlaceKind::Phone => "fl-phone",
        PlaceKind::SdCard => "fl-sdcard",
        PlaceKind::Usb => "fl-usb",
    }
}

fn browse_cats() -> Vec<Option<Category>> {
    vec![
        None,
        Some(Category::Images),
        Some(Category::Videos),
        Some(Category::Audio),
        Some(Category::Documents),
        Some(Category::Apps),
        Some(Category::Archives),
        Some(Category::Other),
    ]
}

fn show_browse(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    win.set_main_title(w("f_tab_browse").into());
    win.set_search_hint(w("f_search_hint").into());
    win.set_searchable(true);
    win.set_b_need_access(!phone.all_files() && !st.access_later);
    // the categories' sizes are worked out away from the screen, once
    let sizes = st.cats.lock().ok().and_then(|c| c.clone());
    if sizes.is_none() && phone.all_files() {
        let cats = st.cats.clone();
        let root = files_logic::phone::phone_root(phone);
        std::thread::spawn(move || {
            let found = fsops::category_sizes(Path::new(&root));
            if let Ok(mut c) = cats.lock() {
                *c = Some(found);
            }
            kept::refresh_ui();
        });
    }
    let all_files = phone.all_files();
    let cat_tiles: Vec<FCat> = browse_cats()
        .into_iter()
        .map(|c| {
            let (name, ic, tint) = match c {
                None => (w("f_cat_downloads"), "fl-download", 0x3AB0A0),
                Some(Category::Images) => (
                    c.map(Category::name).unwrap_or_default(),
                    "fl-image",
                    0x4A9BE0,
                ),
                Some(Category::Videos) => (
                    c.map(Category::name).unwrap_or_default(),
                    "fl-video",
                    0xB05AE0,
                ),
                Some(Category::Audio) => (
                    c.map(Category::name).unwrap_or_default(),
                    "fl-audio",
                    0xE07A3A,
                ),
                Some(Category::Documents) => (
                    c.map(Category::name).unwrap_or_default(),
                    "fl-document",
                    0x4A7BE0,
                ),
                Some(Category::Apps) => (
                    c.map(Category::name).unwrap_or_default(),
                    "fl-apps",
                    0x3AB07A,
                ),
                Some(Category::Archives) => (
                    c.map(Category::name).unwrap_or_default(),
                    "fl-archive",
                    0x9A8A6A,
                ),
                Some(Category::Other) => (
                    c.map(Category::name).unwrap_or_default(),
                    "fl-document",
                    0x8A8A8A,
                ),
            };
            let size = match (&sizes, c) {
                (Some((_, dl)), None) => files::size::words(*dl as i64),
                (Some((list, _)), Some(cat)) => list
                    .iter()
                    .find(|(x, _)| *x == cat)
                    .map(|(_, s)| files::size::words(*s as i64))
                    .unwrap_or_default(),
                // still being counted; without All files access they're never counted, so nothing is shown (the
                // tiles said "…" for ever)
                _ if all_files => "…".into(),
                _ => String::new(),
            };
            FCat {
                name: name.into(),
                size: size.into(),
                icon: icon(ic),
                tint: colour(tint),
            }
        })
        .collect();
    win.set_b_cats(ModelRc::new(VecModel::from(cat_tiles)));
    let mut places: Vec<FPlace> = phone
        .places()
        .iter()
        .map(|p| FPlace {
            title: match p.kind {
                PlaceKind::Phone => w("f_this_phone"),
                _ if !p.description.is_empty() => p.description.clone(),
                PlaceKind::SdCard => w("f_sd_card"),
                PlaceKind::Usb => w("f_usb_drive"),
            }
            .into(),
            line: fill("fn_free", &[&files::size::words(p.free as i64)]).into(),
            icon: icon(place_icon(p.kind)),
            used: if p.total > 0 {
                p.used() as f32 / p.total as f32
            } else {
                0.0
            },
            has_used: p.total > 0,
            eject: p.kind != PlaceKind::Phone,
        })
        .collect();
    for c in &st.t().state.clouds {
        places.push(FPlace {
            title: c.name.clone().into(),
            line: c.line().into(),
            icon: icon(c.kind.icon()),
            used: 0.0,
            has_used: false,
            eject: false,
        });
    }
    win.set_b_places(ModelRc::new(VecModel::from(places)));
    let q = win.get_main_search().to_string();
    if !q.trim().is_empty() {
        win.set_b_found(items_model(phone, &st.found, &[]));
    }
}

fn show_clean(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    win.set_main_title(w("f_tab_clean").into());
    win.set_searchable(false);
    let place = phone
        .places()
        .into_iter()
        .find(|p| p.kind == PlaceKind::Phone);
    if let Some(p) = &place {
        win.set_c_used(
            fill(
                "f_clean_summary",
                &[
                    &files::size::words(p.used() as i64),
                    &files::size::words(p.total as i64),
                ],
            )
            .into(),
        );
        win.set_c_used_part(if p.total > 0 {
            p.used() as f32 / p.total as f32
        } else {
            0.0
        });
    }
    let found = st.clean.lock().ok().and_then(|c| c.clone());
    let rules = clean_rules(st);
    match &found {
        None => {
            win.set_c_looking(true);
            win.set_c_can_free(SharedString::new());
            win.set_c_rows(ModelRc::new(VecModel::from(Vec::<CRow>::new())));
            if phone.all_files() && !st.looking.swap(true, Ordering::SeqCst) {
                look_through(st, phone, rules);
            }
        }
        Some(f) => {
            win.set_c_looking(false);
            let free = f.can_free();
            win.set_c_can_free(if free > 0 {
                fill("f_clean_can_free", &[&files::size::words(free as i64)]).into()
            } else {
                SharedString::new()
            });
            let mut rows: Vec<CRow> = Kind::ALL
                .iter()
                .filter(|k| !f.list(**k).is_empty())
                .map(|k| CRow {
                    title: k.title().into(),
                    line: files::clean::line(*k, f.list(*k), rules).into(),
                    icon: icon(k.icon()),
                    button: w("f_clean_review").into(),
                })
                .collect();
            rows.push(CRow {
                title: w("f_clean_cache").into(),
                line: w("f_clean_cache_body").into(),
                icon: icon("fl-apps"),
                button: w("f_clean_review").into(),
            });
            win.set_c_rows(ModelRc::new(VecModel::from(rows)));
        }
    }
}

fn clean_rules(st: &Ui) -> files::clean::Rules {
    let t = st.t();
    files::clean::Rules {
        large_mb: t.number(keys::LARGE_MB, 100),
        screens_days: t.number(keys::SCREENS_DAYS, 30),
        downloads_days: t.number(keys::DOWNLOADS_DAYS, 90),
    }
}

/// A phone for the threads (it only reads files): the places and the time.
struct Away {
    places: Vec<plenty_shell::storage::Place>,
    now: i64,
}

impl Phone for Away {
    fn now(&self) -> i64 {
        self.now
    }
    fn zone(&self) -> String {
        "UTC".into()
    }
    fn seed(&self) -> Vec<u8> {
        self.now.to_le_bytes().to_vec()
    }
    fn app_dir(&self) -> Option<std::path::PathBuf> {
        None
    }
    fn places(&self) -> Vec<plenty_shell::storage::Place> {
        self.places.clone()
    }
}

fn look_through(st: &Ui, phone: &dyn AppPhone, rules: files::clean::Rules) {
    let out = st.clean.clone();
    let looking = st.looking.clone();
    let away = Away {
        places: phone.places(),
        now: phone.now(),
    };
    std::thread::spawn(move || {
        let found = files_logic::cleaning::scan(&away, rules, &mut |_| {});
        if let Ok(mut c) = out.lock() {
            *c = Some(found);
        }
        looking.store(false, Ordering::SeqCst);
        kept::refresh_ui();
    });
}

pub(crate) fn scan_folder(st: &Ui, phone: &dyn AppPhone) -> String {
    let set = st.t().text(keys::SCAN_FOLDER);
    if set.is_empty() {
        format!("{}/Documents/Scans", files_logic::phone::phone_root(phone))
    } else {
        set
    }
}

fn show_scan(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    win.set_main_title(w("f_tab_scan").into());
    win.set_searchable(false);
    let folder = scan_folder(st, phone);
    let mut list = fsops::list(Path::new(&folder), false, sort::BY_DATE | sort::DESCENDING)
        .unwrap_or_default();
    list.retain(|i| !i.is_dir);
    list.truncate(20);
    win.set_s_recent(items_model(phone, &list, &[]));
}

fn show_share(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    win.set_main_title(w("f_tab_share").into());
    win.set_searchable(false);
    let name = Some(st.t().text(keys::SHARE_NAME))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| phone.device_name());
    win.set_sh_note(fill("fn_visible_as", &[&name]).into());
    crate::third::show_share(win, st, phone);
}

// ---------------------------------------------------------------- a folder

/// Opens a folder on the phone.
pub(crate) fn open_folder(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, path: &str) {
    if !Path::new(path).is_dir() {
        say(win, Some(w("fn_folder_gone")));
        return;
    }
    push(st, Place::Folder(Where::Dir(path.to_string())));
    show_folder_at(win, st, phone, Where::Dir(path.to_string()));
}

/// Opens the safe folder, behind the screen lock every time (handover §5.11).
pub(crate) fn open_safe(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    if st.d.choose.is_some() {
        say(win, Some(w("fn_safe_shut")));
        return;
    }
    let w3 = win.as_weak();
    phone.unlock(
        &w("f_safe_folder"),
        Box::new(move |a| {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(win) = w3.upgrade() {
                    win.invoke_file_in(format!("safe:{a}").into());
                }
            });
        }),
    );
}

/// Shows a folder screen for what it shows.
pub(crate) fn show_folder_at(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, wh: Where) {
    if st.d.wh.as_ref() != Some(&wh) {
        st.d.selecting = false;
        st.d.query.clear();
        win.set_d_search(SharedString::new());
    }
    st.d.wh = Some(wh);
    show_folder(win, st, phone);
    win.set_screen(3);
    // two columns: the folder opened beside Browse is where Back goes
    win.invoke_take_back_focus();
}

fn load(st: &Ui, phone: &dyn AppPhone, wh: &Where) -> Vec<Item> {
    let (hidden, sorting) = {
        let t = st.t();
        let path = match wh {
            Where::Dir(p) => p.clone(),
            _ => String::new(),
        };
        (
            t.show_hidden(),
            if path.is_empty() {
                t.number(sort::SORT_ORDER, sort::DEFAULT)
            } else {
                t.sort_for(&path)
            },
        )
    };
    let root = files_logic::phone::phone_root(phone);
    let mut list = match wh {
        Where::Dir(p) => {
            if !st.d.query.trim().is_empty() {
                fsops::search(Path::new(p), &st.d.query, hidden)
            } else {
                fsops::list(Path::new(p), hidden, sorting).unwrap_or_default()
            }
        }
        Where::Category(c) => fsops::category(Path::new(&root), *c, hidden),
        Where::Favourites => st
            .t()
            .favourites()
            .iter()
            .filter_map(|p| fsops::item(Path::new(p)))
            .collect(),
        Where::Recent => fsops::recent(Path::new(&root), 100),
        Where::Safe => fsops::safe_list(phone, sorting),
    };
    if !matches!(wh, Where::Dir(_)) && !st.d.query.trim().is_empty() {
        let q = st.d.query.to_lowercase();
        list.retain(|i| i.name.to_lowercase().contains(&q));
    }
    if matches!(wh, Where::Category(_)) {
        sort::sort(&mut list, sorting);
    }
    list
}

/// Shows the folder screen again.
pub(crate) fn show_folder(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(wh) = st.d.wh.clone() else { return };
    let items = load(st, phone, &wh);
    if st.d.chosen.len() != items.len() || !st.d.selecting {
        st.d.chosen = vec![false; items.len()];
    }
    let rs = roots(phone);
    let (title, under, chips, chip_paths, hint, path) = match &wh {
        Where::Dir(p) => {
            let (t, u) = paths::title(&rs, p);
            let c = paths::chips(&rs, p);
            (
                t,
                u,
                c.iter().map(|(n, _)| n.clone()).collect::<Vec<_>>(),
                c.iter().map(|(_, p)| p.clone()).collect::<Vec<_>>(),
                paths::search_hint(&rs, p),
                p.clone(),
            )
        }
        other => {
            let t = match other {
                Where::Category(None) => w("f_cat_downloads"),
                Where::Category(Some(c)) => c.name(),
                Where::Favourites => w("f_favourites"),
                Where::Recent => w("fn_recent"),
                _ => w("f_safe_folder"),
            };
            (
                t.clone(),
                String::new(),
                Vec::new(),
                Vec::new(),
                fill("fn_search_place", &[&t]),
                String::new(),
            )
        }
    };
    win.set_d_title(title.into());
    win.set_d_subtitle(under.into());
    win.set_d_search_hint(hint.into());
    win.set_d_searchable(true);
    win.set_d_chip(chips.len() as i32 - 1);
    win.set_d_chips(strings(chips));
    st.d.chips = chip_paths;
    let (grid, cols, names) = {
        let t = st.t();
        let grid = if path.is_empty() {
            t.number(sort::VIEW_TYPE, sort::VIEW_LIST) == sort::VIEW_GRID
        } else {
            t.view_for(&path) == sort::VIEW_GRID
        };
        (
            grid,
            t.number(keys::FILE_COLUMN_CNT, 4).clamp(1, 15),
            t.on(keys::DISPLAY_FILE_NAMES),
        )
    };
    win.set_d_grid(grid);
    win.set_d_columns(cols as i32);
    win.set_d_names(names);
    if grid {
        // pictures show themselves in the grid (made away from the screen, then shown)
        let thumbs = crate::more::thumbs_for(win, st, &items);
        let rows: Vec<FItem> = items
            .iter()
            .enumerate()
            .map(|(n, i)| {
                let mut r = item_row(phone, i, st.d.chosen.get(n).copied().unwrap_or(false));
                if let Some(Some(t)) = thumbs.get(n) {
                    if t.size().width > 0 {
                        r.thumb = t.clone();
                        r.has_thumb = true;
                    }
                }
                r
            })
            .collect();
        win.set_d_items(ModelRc::new(VecModel::from(rows)));
    } else {
        win.set_d_items(items_model(phone, &items, &st.d.chosen));
    }
    win.set_d_empty(
        match &wh {
            Where::Category(Some(Category::Images)) => w("fn_no_pictures"),
            Where::Favourites => w("f_no_favourites"),
            _ => w("c_empty_folder"),
        }
        .into(),
    );
    let n = st.d.chosen.iter().filter(|c| **c).count();
    win.set_d_selecting(st.d.selecting);
    win.set_d_count(fill("fn_selected", &[&n.to_string()]).into());
    let many = st.d.selecting && crate::more::picking_many(st);
    win.set_d_choosing(st.d.choose.is_some() || many);
    win.set_d_choose_label(
        match &st.d.choose {
            _ if many => w("f2_choose"),
            Some(Choose::CopyTo(_)) => w("fn_copy_here"),
            Some(Choose::MoveTo(_)) => w("fn_move_here"),
            Some(Choose::Save(_)) | Some(Choose::Reply) => w("f2_save_here"),
            _ => w("fn_use_folder"),
        }
        .into(),
    );
    win.set_d_has_add(matches!(wh, Where::Dir(_) | Where::Safe));
    win.set_d_has_tools(matches!(
        wh,
        Where::Dir(_) | Where::Category(_) | Where::Safe
    ));
    st.d.items = items;
}

pub(crate) fn chosen_paths(st: &Ui) -> Vec<String> {
    st.d.items
        .iter()
        .zip(st.d.chosen.iter())
        .filter(|(_, c)| **c)
        .map(|(i, _)| i.path.clone())
        .collect()
}

fn here_dir(st: &Ui) -> Option<String> {
    match &st.d.wh {
        Some(Where::Dir(p)) => Some(p.clone()),
        _ => None,
    }
}

fn mime_for(paths: &[String]) -> String {
    let mut m: Vec<String> = paths
        .iter()
        .map(|p| kinds::mime_of(&kinds::extension(p)))
        .collect();
    m.sort();
    m.dedup();
    match m.as_slice() {
        [one] => one.clone(),
        _ => "*/*".into(),
    }
}

/// Opens a file: Files' own text editor and picture viewer, else another app.
pub(crate) fn open_file(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, path: &str) {
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = kinds::extension(&name);
    let own = st.t().on(keys::OPEN_OWN);
    if own && crate::more::open(win, st, phone, path) {
        return;
    }
    match kinds::viewer(&ext, None) {
        Viewer::Text | Viewer::Markdown if own => open_editor(win, st, path),
        Viewer::Image if own => open_picture(win, st, path),
        Viewer::Apk => {
            if !phone.install(path) {
                say(win, Some(w("fn_no_app")));
            }
        }
        _ => {
            if !phone.open_file(path, &kinds::mime_of(&ext), false) {
                say(win, Some(w("fn_no_app")));
            }
        }
    }
}

fn open_editor(win: &FilesWindow, st: &mut Ui, path: &str) {
    let Ok(meta) = std::fs::metadata(path) else {
        say(win, Some(w("fn_cant_open")));
        return;
    };
    if meta.len() > 4 * 1024 * 1024 {
        say(win, Some(w("fn_too_big_to_edit")));
        return;
    }
    let text = match std::fs::read(path) {
        Ok(b) => String::from_utf8_lossy(&b).into_owned(),
        Err(_) => {
            say(win, Some(w("fn_cant_open")));
            return;
        }
    };
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    win.set_te_title(name.into());
    win.set_te_text(text.clone().into());
    st.editor = Some((path.to_string(), text));
    push(st, Place::Editor);
    win.set_screen(15);
}

fn open_picture(win: &FilesWindow, st: &mut Ui, path: &str) {
    let name = Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let img = std::fs::metadata(path)
        .ok()
        .filter(|m| m.len() < 60 * 1024 * 1024)
        .and_then(|_| std::fs::read(path).ok())
        .and_then(|b| crate::picture_image(&b, 2400));
    win.set_pv_title(name.into());
    win.set_pv_has_photo(img.is_some());
    win.set_pv_photo(img.unwrap_or_default());
    let actions: Vec<Tab> = [
        ("fn_share", "fl-share"),
        ("c_file_info", "fl-info"),
        ("mv_open_with", "fl-open-with"),
    ]
    .iter()
    .map(|(l, i)| Tab {
        label: w(l).into(),
        icon: icon(i),
        action: false,
    })
    .collect();
    win.set_pv_actions(ModelRc::new(VecModel::from(actions)));
    push(st, Place::Picture(path.to_string()));
    win.set_screen(10);
}

pub(crate) fn file_info(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, path: &str) {
    let Some(i) = fsops::item(Path::new(path)) else {
        return;
    };
    let rs = roots(phone);
    let parent = Path::new(path)
        .parent()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_default();
    let changed = files_logic::phone::day_words(phone, i.modified);
    let size = if i.is_dir {
        fsops::total_size(&[Path::new(path).to_path_buf()])
    } else {
        i.size
    };
    let info = files::info::info(
        &i.name,
        i.is_dir,
        size,
        i.is_dir.then_some(i.children),
        &paths::words(&rs, &parent),
        &changed,
    );
    let rows = info
        .rows
        .iter()
        .map(|(l, v)| {
            make::action(
                l,
                None,
                if v == &w("fi_hash_tap") { "hash" } else { "" },
                Some(v),
                false,
            )
        })
        .collect();
    st.page_rows = vec![path.to_string()];
    open_page_with(
        win,
        st,
        "info",
        &info.name,
        "",
        vec![make::section(None, rows)],
        Vec::new(),
    );
}

// ---------------------------------------------------------------- pages

fn open_page_with(
    win: &FilesWindow,
    st: &mut Ui,
    key: &str,
    title: &str,
    line: &str,
    sections: Vec<Section>,
    buttons: Vec<String>,
) {
    let page = make::page(key, title, line, sections);
    win.set_pg_title(title.into());
    win.set_pg_header(SharedString::new());
    win.set_pg_line(line.into());
    win.set_pg_has_icon(false);
    win.set_pg_sections(settings_sections(&page));
    win.set_pg_buttons(strings(buttons));
    win.set_pg_note(SharedString::new());
    win.set_pg_has_more(false);
    if st.here != Place::Page(key.to_string()) {
        push(st, Place::Page(key.to_string()));
    }
    win.set_screen(11);
}

/// Shows a page again by its key.
pub(crate) fn show_page(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, key: &str) {
    match key {
        "review" => show_review(win, st),
        "map" => show_map(win, st, phone),
        "add_cloud" => show_add_cloud(win, st),
        "info" => {
            if let Some(p) = st.page_rows.first().cloned() {
                st.here = Place::Page("info".into());
                file_info(win, st, phone, &p);
            }
        }
        _ => {
            if let Some(id) = key.strip_prefix("cloud:") {
                show_cloud(win, st, id);
            } else {
                go_back(win, st, phone);
            }
        }
    }
}

fn show_review(win: &FilesWindow, st: &mut Ui) {
    let Some((kind, list)) = st.review.clone() else {
        return;
    };
    let (n, bytes) = files::clean::ticked(&list);
    let rows = list
        .iter()
        .map(|f| {
            let name = Path::new(&f.path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            make::toggle(
                &name,
                None,
                "",
                f.ticked,
                Some(&files::size::words(f.size as i64)),
            )
        })
        .collect();
    let mut sections = vec![make::section(None, rows)];
    if kind == Kind::Duplicates {
        sections.push(make::section(
            None,
            vec![make::note(&w("f_clean_keep_one"))],
        ));
    }
    open_page_with(
        win,
        st,
        "review",
        &kind.title(),
        &fill(
            "f_clean_selected",
            &[&n.to_string(), &files::size::words(bytes as i64)],
        ),
        sections,
        vec![w("f_clean_move_to_bin")],
    );
    win.set_pg_has_more(true);
}

fn show_map(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let sizes = st.cats.lock().ok().and_then(|c| c.clone());
    let mut rows = Vec::new();
    if let Some((list, dl)) = sizes {
        for (c, s) in list {
            rows.push(make::action(
                &c.name(),
                None,
                "",
                Some(&files::size::words(s as i64)),
                false,
            ));
        }
        rows.push(make::action(
            &w("f_cat_downloads"),
            None,
            "",
            Some(&files::size::words(dl as i64)),
            false,
        ));
    }
    if let Some(p) = phone
        .places()
        .into_iter()
        .find(|p| p.kind == PlaceKind::Phone)
    {
        rows.push(make::action(
            &w("fn_free_space"),
            None,
            "",
            Some(&files::size::words(p.free as i64)),
            false,
        ));
    }
    open_page_with(
        win,
        st,
        "map",
        &w("f_storage_map_title"),
        "",
        vec![make::section(None, rows)],
        vec![w("fn_free_up")],
    );
}

const SERVICES: [(CloudType, &str); 9] = [
    (CloudType::Nextcloud, "self"),
    (CloudType::Opencloud, "self"),
    (CloudType::Owncloud, "self"),
    (CloudType::Seafile, "self"),
    (CloudType::Smb, "net"),
    (CloudType::Sftp, "net"),
    (CloudType::Ftp, "net"),
    (CloudType::Webdav, "net"),
    (CloudType::S3, "net"),
];

fn show_add_cloud(win: &FilesWindow, st: &mut Ui) {
    let row = |t: CloudType| make::action(&t.label(), None, "", None, false);
    let selfh: Vec<_> = SERVICES
        .iter()
        .filter(|(_, g)| *g == "self")
        .map(|(t, _)| row(*t))
        .collect();
    let net: Vec<_> = SERVICES
        .iter()
        .filter(|(_, g)| *g == "net")
        .map(|(t, _)| row(*t))
        .collect();
    let other = vec![
        make::action(
            &w("f_other_apps_folder"),
            Some(&w("f_other_apps_folder_info")),
            "",
            None,
            false,
        ),
        make::action(&w("c_rclone"), Some(&w("c_rclone_info")), "", None, false),
    ];
    open_page_with(
        win,
        st,
        "add_cloud",
        &w("f_add_cloud"),
        &w("fn_add_cloud_line"),
        vec![
            make::section(Some(&w("c_group_self_hosted")), selfh),
            make::section(Some(&w("c_group_network")), net),
            make::section(Some(&w("c_group_other")), other),
        ],
        Vec::new(),
    );
}

fn show_cloud(win: &FilesWindow, st: &mut Ui, id: &str) {
    let Some(c) = st.t().cloud(id).cloned() else {
        return;
    };
    open_page_with(
        win,
        st,
        &format!("cloud:{id}"),
        &c.name,
        &c.line(),
        vec![make::section(
            None,
            vec![
                make::action(&w("fs_cloud_open"), None, "", None, false),
                make::action(&w("fs_cloud_edit"), None, "", None, false),
                make::action(
                    &w("fs_cloud_remove"),
                    Some(&w("fs_cloud_remove_info")),
                    "",
                    None,
                    true,
                ),
            ],
        )],
        Vec::new(),
    );
}

// ---------------------------------------------------------------- the sign-in form

fn open_form(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    kind: CloudType,
    existing: Option<CloudAccount>,
) {
    let c = existing.clone();
    let get = |f: &dyn Fn(&CloudAccount) -> String| c.as_ref().map(f).unwrap_or_default();
    let mut fields: Vec<(&'static str, String, i32, String)> = vec![
        ("name", w("c_name"), 0, get(&|c| c.name.clone())),
        ("address", w("c_address"), 0, get(&|c| c.address.clone())),
    ];
    match kind {
        CloudType::S3 => {
            fields.push(("user", w("c_access_key"), 0, get(&|c| c.user.clone())));
            fields.push(("secret", w("c_secret_key"), 11, String::new()));
            fields.push(("folder", w("c_bucket"), 0, get(&|c| c.folder.clone())));
            fields.push((
                "region",
                w("c_region"),
                0,
                get(&|c| {
                    c.extra
                        .get("region")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string()
                }),
            ));
        }
        _ => {
            fields.push(("user", w("c_user"), 0, get(&|c| c.user.clone())));
            fields.push(("secret", w("c_password"), 11, String::new()));
            if kind == CloudType::Smb {
                fields.push(("folder", w("c_share"), 0, get(&|c| c.folder.clone())));
            } else {
                fields.push(("folder", w("c_folder"), 0, get(&|c| c.folder.clone())));
            }
            if matches!(kind, CloudType::Smb | CloudType::Sftp | CloudType::Ftp) {
                fields.push((
                    "port",
                    w("c_port"),
                    1,
                    get(&|c| {
                        if c.port > 0 {
                            c.port.to_string()
                        } else {
                            String::new()
                        }
                    }),
                ));
            }
            if kind == CloudType::Ftp {
                let on = c
                    .as_ref()
                    .is_none_or(|c| files::clouds::opt_bool(&c.extra, "ftps", true));
                fields.push((
                    "ftps",
                    w("c_secure_ftp"),
                    3,
                    if on { "1".into() } else { String::new() },
                ));
            }
        }
    }
    st.form = Some(CloudForm {
        id: existing.map(|c| c.id).unwrap_or_default(),
        kind,
        fields,
        changed: false,
    });
    let _ = phone;
    win.set_f_title(kind.label().into());
    win.set_f_save_label(w("fn_check_save").into());
    show_form(win, st);
    push(st, Place::Form);
    win.set_screen(13);
}

fn show_form(win: &FilesWindow, st: &Ui) {
    let Some(f) = &st.form else { return };
    let mut list: Vec<FField> = f
        .fields
        .iter()
        .map(|(_, label, kind, text)| FField {
            kind: *kind,
            label: label.clone().into(),
            text: text.clone().into(),
            value: SharedString::new(),
            on: !text.is_empty(),
            line: SharedString::new(),
            problem: SharedString::new(),
            hint: SharedString::new(),
        })
        .collect();
    list.push(FField {
        kind: 5,
        label: w("fn_signins_note").into(),
        text: SharedString::new(),
        value: SharedString::new(),
        on: false,
        line: SharedString::new(),
        problem: SharedString::new(),
        hint: SharedString::new(),
    });
    win.set_f_fields(ModelRc::new(VecModel::from(list)));
}

fn save_form(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(f) = st.form.clone() else { return };
    let get = |k: &str| {
        f.fields
            .iter()
            .find(|(key, ..)| *key == k)
            .map(|(.., t)| t.trim().to_string())
            .unwrap_or_default()
    };
    let address = get("address");
    if address.is_empty() {
        say(win, Some(w("fn_address_needed")));
        return;
    }
    // plain http, FTP and SMB only to your own network (0.20.4's NetGuard), checked every time it connects too
    let plain = address.starts_with("http://")
        || (f.kind == CloudType::Ftp && get("ftps").is_empty())
        || f.kind == CloudType::Smb;
    if plain {
        let host = plenty_sync::net::parse_url(&if address.contains("://") {
            address.clone()
        } else {
            format!("http://{address}")
        })
        .map(|u| u.host.clone())
        .unwrap_or_default();
        if !plenty_sync::net::is_local(&host) {
            say(win, Some(w("fn_plain_http")));
            return;
        }
    }
    let ids = files_logic::phone::Ids::new(phone);
    let id = if f.id.is_empty() {
        ids.next()
    } else {
        f.id.clone()
    };
    let mut extra = serde_json::Map::new();
    if f.kind == CloudType::S3 {
        extra.insert("region".into(), serde_json::Value::from(get("region")));
    }
    if f.kind == CloudType::Ftp {
        extra.insert(
            "ftps".into(),
            serde_json::Value::Bool(!get("ftps").is_empty()),
        );
    }
    let name = Some(get("name"))
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| f.kind.label());
    let c = CloudAccount {
        id: id.clone(),
        kind: f.kind,
        name,
        address,
        user: get("user"),
        folder: get("folder"),
        port: get("port").parse().unwrap_or(0),
        extra,
    };
    let secret = get("secret");
    if !secret.is_empty() {
        phone.keep_secret(&files::clouds::secret_name(&id), Some(&secret));
    }
    {
        let mut t = st.t();
        t.put_cloud(c);
        let _ = t.save_state();
    }
    phone.run_job(files_logic::phone::jobs::SYNC, true);
    st.form = None;
    go_back(win, st, phone);
    say(win, Some(w("fn_cloud_saved")));
}

// ---------------------------------------------------------------- doing things

fn bin_these(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, list: Vec<String>) {
    if list.is_empty() {
        return;
    }
    if !st.t().state.shared.use_bin {
        st.d.chosen.clear();
        let n = list.len();
        st.page_rows = list;
        confirm(
            win,
            st,
            "delete_for_good",
            &w("f_delete_for_good"),
            &count("fn_delete_n", n as i64),
            &w("f_delete_for_good"),
            &w("cancel"),
            true,
        );
        return;
    }
    let out = {
        let mut t = st.t();
        fsops::to_bin(&mut t, phone, &list)
    };
    st.d.selecting = false;
    if let Ok(mut c) = st.cats.lock() {
        *c = None;
    }
    if !out.failed.is_empty() {
        st.page_rows = out.failed.clone();
        confirm(
            win,
            st,
            "delete_for_good",
            &w("f_cant_bin_title"),
            &w("f_cant_bin_body"),
            &w("f_delete_for_good"),
            &w("cancel"),
            true,
        );
    }
    crate::refresh(win, st, phone);
    if !out.ids.is_empty() {
        let explained = st.t().state.bin_explained;
        let words = if explained {
            w("fn_moved_to_bin")
        } else {
            w("fn_moved_to_bin_first")
        };
        if !explained {
            let mut t = st.t();
            t.state.bin_explained = true;
            let _ = t.save_state();
        }
        say_undo(win, st, &words, out.ids);
    }
}

fn copy_or_move(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    list: Vec<String>,
    dest: String,
    moving: bool,
) {
    let total = fsops::total_size(
        &list
            .iter()
            .map(std::path::PathBuf::from)
            .collect::<Vec<_>>(),
    );
    win.set_busy(true);
    win.set_busy_line(
        fill(
            if moving { "fn_moving" } else { "fn_copying" },
            &[&list.len().to_string()],
        )
        .into(),
    );
    let weak = win.as_weak();
    let k = st.k.clone();
    let favourites_from: Vec<String> = list.clone();
    let _ = phone;
    std::thread::spawn(move || {
        let never = AtomicBool::new(false);
        let mut done: u64 = 0;
        let mut last_said = 0u64;
        let mut moved = Vec::new();
        let mut problem = None;
        for p in &list {
            let mut progress = |n: u64| {
                done += n;
                if done - last_said > 8 * 1024 * 1024 {
                    last_said = done;
                    let left = total.saturating_sub(done);
                    let w4 = weak.clone();
                    let line = fill("fn_left", &[&files::size::words(left as i64)]);
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = w4.upgrade() {
                            win.set_busy_line(line.into());
                        }
                    });
                }
            };
            let r = if moving {
                fsops::move_into(Path::new(p), Path::new(&dest), &mut progress, &never)
            } else {
                fsops::copy_into(Path::new(p), Path::new(&dest), &mut progress, &never)
            };
            match r {
                Ok(to) => moved.push((p.clone(), to.to_string_lossy().into_owned())),
                Err(e) => {
                    problem = Some(e);
                    break;
                }
            }
        }
        if moving {
            let mut t = kept::lock(&k);
            for (from, to) in &moved {
                if favourites_from.contains(from) {
                    t.move_favourite(from, to);
                }
            }
            let _ = t.save_state();
        }
        let n = moved.len();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                win.set_busy(false);
                win.set_can_undo(false);
                win.set_message(
                    problem
                        .unwrap_or_else(|| {
                            fill(
                                if moving { "fn_moved_n" } else { "fn_copied_n" },
                                &[&n.to_string()],
                            )
                        })
                        .into(),
                );
                win.invoke_tick();
            }
        });
    });
}

fn selection_menu(win: &FilesWindow, st: &mut Ui) {
    let list = chosen_paths(st);
    let one = list.len() == 1;
    let one_dir = one && list.first().is_some_and(|p| Path::new(p).is_dir());
    let mut items = vec![
        (w("fn_copy_to"), "copy_to".to_string(), false),
        (w("fn_move_to"), "move_to".into(), false),
    ];
    if one {
        items.push((w("c_rename"), "rename".into(), false));
    }
    if !matches!(st.d.wh, Some(Where::Safe)) {
        items.push((w("f_safe_move"), "to_safe".into(), false));
    }
    if one && !one_dir {
        items.push((w("mv_open_with"), "open_with".into(), false));
    }
    items.push((w("compress"), "zip".into(), false));
    items.push((w("f2_compress_locked"), "zip_locked".into(), false));
    if crate::third::can_send_nearby(st) {
        items.push((w("f3_send_nearby"), "nearby".into(), false));
    }
    items.push((w("f2_send_connect"), "connect".into(), false));
    items.push((w("c_file_info"), "info".into(), false));
    items.push((w("fn_copy_where"), "copy_where".into(), false));
    if one_dir {
        items.push((w("fn_add_shortcut"), "shortcut".into(), false));
    }
    items.push((w("fn_select_all"), "select_all".into(), false));
    menu(win, st, "selection", items);
}

fn folder_menu(win: &FilesWindow, st: &mut Ui) {
    let Some(dir) = here_dir(st) else {
        let items = vec![(
            if st.t().show_hidden() {
                w("f_hide_hidden")
            } else {
                w("f_show_hidden")
            },
            "hidden".to_string(),
            false,
        )];
        menu(win, st, "folder", items);
        return;
    };
    let fav = st.t().favourites().contains(&dir);
    let grid = st.t().view_for(&dir) == sort::VIEW_GRID;
    let mut items = vec![
        (
            if fav {
                w("f_remove_favourite")
            } else {
                w("f_add_favourite")
            },
            "favourite".to_string(),
            false,
        ),
        (
            if st.t().show_hidden() {
                w("f_hide_hidden")
            } else {
                w("f_show_hidden")
            },
            "hidden".into(),
            false,
        ),
        (w("set_as_home_folder"), "set_home".into(), false),
        (w("go_to_home_folder"), "go_home".into(), false),
        (w("fn_go_favourite"), "go_favourite".into(), false),
    ];
    if grid {
        items.push((w("fn_columns"), "columns".into(), false));
    }
    menu(win, st, "folder", items);
}

/// A ⋮ item picked.
pub(crate) fn menu_picked(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    v: &str,
) {
    if crate::more::menu_picked(win, st, phone, what, v) {
        return;
    }
    match (what, v) {
        ("selection", "copy_to") | ("selection", "move_to") => {
            let list = chosen_paths(st);
            st.d.selecting = false;
            st.d.choose = Some(if v == "copy_to" {
                Choose::CopyTo(list)
            } else {
                Choose::MoveTo(list)
            });
            st.d.choose_from = st.places.len();
            let start = here_dir(st).unwrap_or_else(|| files_logic::phone::phone_root(phone));
            st.d.wh = None;
            open_folder(win, st, phone, &start);
        }
        ("selection", "rename") => {
            let Some(p) = chosen_paths(st).into_iter().next() else {
                return;
            };
            let name = Path::new(&p)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            st.page_rows = vec![p];
            crate::ask_text(
                win,
                st,
                "rename",
                &w("c_rename"),
                "",
                &w("c_name"),
                &name,
                &w("c_rename"),
            );
        }
        ("selection", "to_safe") => {
            let list = chosen_paths(st);
            let n = fsops::to_safe(phone, &list);
            st.d.selecting = false;
            show_folder(win, st, phone);
            say(win, Some(fill("f_safe_moved", &[&n.to_string()])));
        }
        ("selection", "open_with") => {
            if let Some(p) = chosen_paths(st).first() {
                if !phone.open_file(p, &kinds::mime_of(&kinds::extension(p)), true) {
                    say(win, Some(w("fn_no_app")));
                }
            }
        }
        ("selection", "info") => {
            if let Some(p) = chosen_paths(st).first().cloned() {
                file_info(win, st, phone, &p);
            }
        }
        ("selection", "copy_where") => {
            let list = chosen_paths(st).join("\n");
            phone.copy(&list);
            say(win, Some(w("plenty_crash_copied")));
        }
        ("selection", "shortcut") => {
            if let Some(p) = chosen_paths(st).first() {
                let name = Path::new(p)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !phone.pin_folder(p, &name) {
                    say(win, Some(w("fn_no_shortcut")));
                }
            }
        }
        ("selection", "select_all") => {
            st.d.chosen = vec![true; st.d.items.len()];
            show_folder(win, st, phone);
        }
        ("folder", "favourite") => {
            if let Some(d) = here_dir(st) {
                let mut t = st.t();
                let on = !t.favourites().contains(&d);
                t.set_favourite(&d, on);
                let _ = t.save_state();
            }
        }
        ("folder", "hidden") => {
            let mut t = st.t();
            let now = t.show_hidden();
            t.set(keys::TEMPORARILY_SHOW_HIDDEN, serde_json::Value::Bool(!now));
            if now {
                t.set(keys::SHOW_HIDDEN, serde_json::Value::Bool(false));
            }
            let _ = t.save_state();
            drop(t);
            show_folder(win, st, phone);
        }
        ("folder", "set_home") => {
            if let Some(d) = here_dir(st) {
                let mut t = st.t();
                t.set(keys::HOME_FOLDER, serde_json::Value::from(d));
                let _ = t.save_state();
                drop(t);
                say(win, Some(w("fn_home_set")));
            }
        }
        ("folder", "go_home") => {
            let home = st
                .t()
                .home_folder()
                .unwrap_or_else(|| files_logic::phone::phone_root(phone));
            open_folder(win, st, phone, &home);
        }
        ("folder", "go_favourite") => {
            let favs = st.t().favourites();
            if favs.is_empty() {
                say(win, Some(w("f_no_favourites")));
                return;
            }
            let rs = roots(phone);
            let opts = favs
                .iter()
                .map(|f| (f.clone(), paths::words(&rs, f)))
                .collect();
            choose(win, st, "go_favourite", &w("f_favourites"), opts, "");
        }
        ("folder", "columns") => {
            let now = st.t().number(keys::FILE_COLUMN_CNT, 4).to_string();
            let opts = (1..=8).map(|n| (n.to_string(), n.to_string())).collect();
            choose(win, st, "columns", &w("fn_columns"), opts, &now);
        }
        ("new", kind) => {
            st.page_rows = vec![kind.to_string()];
            let title = if kind == "folder" {
                w("c_new_folder")
            } else {
                w("fn_new_file")
            };
            crate::ask_text(win, st, "new", &title, "", &w("c_name"), "", &w("fn_make"));
        }
        ("place", "remove") => {
            if let Some(id) = st.page_rows.first().cloned() {
                let name = st
                    .t()
                    .cloud(&id)
                    .map(|c| c.name.clone())
                    .unwrap_or_default();
                confirm(
                    win,
                    st,
                    "remove_cloud",
                    &w("f_remove_place"),
                    &fill("f_remove_place_sure", &[&name]),
                    &w("f_remove_place"),
                    &w("cancel"),
                    true,
                );
            }
        }
        ("editor", "save_as") => {
            if let Some((path, _)) = st.editor.clone() {
                let name = Path::new(&path)
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                crate::ask_text(
                    win,
                    st,
                    "save_as",
                    &w("fn_save_as"),
                    "",
                    &w("c_name"),
                    &name,
                    &w("fn_save"),
                );
            }
        }
        ("editor", "open_with") => {
            if let Some((path, _)) = st.editor.clone() {
                let _ = phone.open_file(&path, &kinds::mime_of(&kinds::extension(&path)), true);
            }
        }
        ("editor", "share") => {
            if let Some((path, _)) = st.editor.clone() {
                let _ = phone.share_paths(
                    std::slice::from_ref(&path),
                    &kinds::mime_of(&kinds::extension(&path)),
                );
            }
        }
        ("review", "all") | ("review", "none") => {
            if let Some((_, list)) = st.review.as_mut() {
                for f in list.iter_mut() {
                    f.ticked = v == "all";
                }
            }
            show_review(win, st);
        }
        _ => {}
    }
}

/// A choice picked.
pub(crate) fn chose(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str, v: &str) {
    match what {
        "go_favourite" => open_folder(win, st, phone, v),
        "columns" => {
            let mut t = st.t();
            t.set(
                keys::FILE_COLUMN_CNT,
                serde_json::Value::from(v.parse::<i64>().unwrap_or(4)),
            );
            let _ = t.save_state();
            drop(t);
            show_folder(win, st, phone);
        }
        _ => {}
    }
}

/// Words typed in a dialog.
pub(crate) fn text_done(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    what: &str,
    text: &str,
) {
    match what {
        "rename" => {
            let Some(p) = st.page_rows.first().cloned() else {
                return;
            };
            match fsops::rename(Path::new(&p), text) {
                Ok(to) => {
                    let mut t = st.t();
                    t.move_favourite(&p, &to.to_string_lossy());
                    let _ = t.save_state();
                    drop(t);
                    phone.media_changed(&[p, to.to_string_lossy().into_owned()]);
                    st.d.selecting = false;
                    show_folder(win, st, phone);
                }
                Err(e) => say(win, Some(e)),
            }
        }
        "new" => {
            let folder = st.page_rows.first().map(String::as_str) == Some("folder");
            let dir = match &st.d.wh {
                Some(Where::Dir(p)) => Some(p.clone()),
                Some(Where::Safe) => phone.safe_dir().map(|d| d.to_string_lossy().into_owned()),
                _ => None,
            }
            .or_else(|| st.t().home_folder())
            .unwrap_or_else(|| files_logic::phone::phone_root(phone));
            match fsops::make_new(Path::new(&dir), text, folder) {
                Ok(_) => {
                    if win.get_screen() == 3 {
                        show_folder(win, st, phone);
                    } else {
                        open_folder(win, st, phone, &dir);
                    }
                }
                Err(e) => say(win, Some(e)),
            }
        }
        "share_name" => {
            let name: String = text.trim().chars().take(60).collect();
            let mut t = st.t();
            t.set(keys::SHARE_NAME, serde_json::Value::from(name));
            let _ = t.save_state();
            drop(t);
            crate::show_settings(win, st, phone);
        }
        "save_as" => {
            let Some((path, _)) = st.editor.clone() else {
                return;
            };
            let dir = Path::new(&path)
                .parent()
                .map(Path::to_path_buf)
                .unwrap_or_default();
            if !paths::good_name(text) || dir.join(text.trim()).exists() {
                say(win, Some(w("fn_name_taken")));
                return;
            }
            let to = dir.join(text.trim());
            match std::fs::write(&to, win.get_te_text().as_bytes()) {
                Ok(()) => {
                    let p = to.to_string_lossy().into_owned();
                    st.editor = Some((p.clone(), win.get_te_text().to_string()));
                    win.set_te_title(text.trim().into());
                    phone.media_changed(&[p]);
                    say(win, Some(w("fn_saved")));
                }
                Err(_) => say(win, Some(w("fn_cant_save"))),
            }
        }
        _ => {}
    }
}

/// A question answered yes. Whether it was Files'.
pub(crate) fn confirmed(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) -> bool {
    match what {
        "delete_for_good" => {
            let list = std::mem::take(&mut st.page_rows);
            for p in &list {
                let _ = fsops::remove(Path::new(p));
            }
            phone.media_changed(&list);
            st.d.selecting = false;
            crate::refresh(win, st, phone);
            true
        }
        "remove_cloud" => {
            if let Some(id) = st.page_rows.first().cloned() {
                {
                    let mut t = st.t();
                    t.remove_cloud(&id);
                    let _ = t.save_state();
                }
                phone.keep_secret(&files::clouds::secret_name(&id), None);
                phone.run_job(files_logic::phone::jobs::SYNC, true);
                if matches!(st.here, Place::Page(_)) {
                    go_back(win, st, phone);
                }
                crate::refresh(win, st, phone);
            }
            true
        }
        "editor_leave" => {
            st.editor = None;
            go_back(win, st, phone);
            true
        }
        _ => false,
    }
}

/// A Settings action Files handles. Whether it was Files'.
pub(crate) fn settings_action(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    id: &str,
) -> bool {
    match id {
        "add_cloud" => {
            show_add_cloud(win, st);
            true
        }
        "home_folder" | "scan_folder" | "share_folder" => {
            st.d.choose = Some(Choose::Setting(match id {
                "home_folder" => keys::HOME_FOLDER,
                "scan_folder" => keys::SCAN_FOLDER,
                _ => keys::SHARE_FOLDER,
            }));
            st.d.choose_from = st.places.len();
            st.d.wh = None;
            let root = files_logic::phone::phone_root(phone);
            open_folder(win, st, phone, &root);
            true
        }
        "share_name" => {
            let now = st.t().text(keys::SHARE_NAME);
            crate::ask_text(
                win,
                st,
                "share_name",
                &w("fs_device_name"),
                &w("fs_device_name_info"),
                &w("c_name"),
                &now,
                &w("fn_save"),
            );
            st.text_for = "share_name".into();
            true
        }
        "defaults" => {
            if !phone.storage_page("defaults") {
                say(win, Some(w("fs_default_apps_info")));
            }
            true
        }
        "open_safe" => {
            open_safe(win, st, phone);
            true
        }
        "export_clouds" => {
            let (name, bytes) = files_logic::data::export_clouds(&st.t(), phone);
            let w3 = win.as_weak();
            phone.save_file(
                &name,
                "application/json",
                bytes,
                Box::new(move |ok| {
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = w3.upgrade() {
                            win.set_message(
                                if ok {
                                    w("plenty_settings_saved")
                                } else {
                                    w("fn_cant_save")
                                }
                                .into(),
                            );
                        }
                    });
                }),
            );
            true
        }
        "import_clouds" | "import_rclone" => {
            let w3 = win.as_weak();
            let tag = format!("{id}:");
            phone.pick_file(
                "*/*",
                Box::new(move |got| {
                    if let Some(got) = got {
                        crate::hand_in(&w3, &tag, vec![got]);
                    }
                }),
            );
            true
        }
        "cloud_open" | "cloud_edit" | "cloud_remove" => {
            let Some(cid) = st
                .nav
                .stack
                .last()
                .and_then(|p| p.strip_prefix("cloud:"))
                .map(String::from)
            else {
                return false;
            };
            cloud_action(win, st, phone, &cid, id);
            true
        }
        _ => false,
    }
}

fn cloud_action(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str, what: &str) {
    let Some(c) = st.t().cloud(id).cloned() else {
        return;
    };
    match what {
        "cloud_edit" => open_form(win, st, phone, c.kind, Some(c)),
        "cloud_remove" => {
            st.page_rows = vec![id.to_string()];
            menu_picked(win, st, phone, "place", "remove");
        }
        _ => crate::more::open_cloud(win, st, phone, id),
    }
}

/// A file handed back from a picker, or an answer from the phone.
pub(crate) fn file_in(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, tag: &str) {
    if crate::third::file_in(win, st, phone, tag) || crate::more::file_in(win, st, phone, tag) {
        return;
    }
    if let Some(a) = tag.strip_prefix("safe:") {
        match a {
            "1" => {
                st.safe_open_at = Some(phone.now());
                st.away_since = None;
                push(st, Place::Folder(Where::Safe));
                show_folder_at(win, st, phone, Where::Safe);
            }
            "-1" => say(win, Some(w("f_safe_needs_lock"))),
            _ => {}
        }
        return;
    }
    let got = crate::taken_in();
    let Some(f) = got.into_iter().next() else {
        return;
    };
    let said = {
        let mut t = st.t();
        match tag {
            "import_clouds:" | "first:" => Some(
                files_logic::data::import_clouds(&mut t, phone, &f.bytes).unwrap_or_else(|e| e),
            ),
            "import_rclone:" => Some(files_logic::data::import_rclone(&mut t, phone, &f.bytes)),
            _ => None,
        }
    };
    if tag == "first:" {
        {
            let mut t = st.t();
            t.state.welcomed = true;
            let _ = t.save_state();
        }
        crate::to_tabs(win, st, phone, 0);
    }
    say(win, said);
}

/// The app came back to the screen: the safe folder locks again after 2 minutes away.
pub(crate) fn came_back(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, now: i64) {
    if !files_logic::fsops::safe_still_open(st.safe_open_at, st.away_since, now) {
        st.safe_open_at = None;
        if matches!(st.d.wh, Some(Where::Safe)) && win.get_screen() == 3 {
            crate::to_tabs(win, st, phone, 0);
        }
    }
    st.away_since = None;
}

fn tapped_item(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, i: usize) {
    if st.d.selecting {
        if let Some(c) = st.d.chosen.get_mut(i) {
            *c = !*c;
        }
        if !st.d.chosen.iter().any(|c| *c) {
            st.d.selecting = false;
        }
        show_folder(win, st, phone);
        return;
    }
    let Some(item) = st.d.items.get(i).cloned() else {
        return;
    };
    if item.is_dir {
        open_folder(win, st, phone, &item.path);
    } else if crate::more::reply_tapped(win, st, phone, &item.path) {
    } else if st.d.choose.is_none() {
        open_file(win, st, phone, &item.path);
    }
}

fn chose_folder(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let Some(dest) = here_dir(st) else { return };
    let Some(choice) = st.d.choose.take() else {
        return;
    };
    // back to where the choosing started
    st.places.truncate(st.d.choose_from + 1);
    match choice {
        Choose::CopyTo(list) => {
            go_back(win, st, phone);
            copy_or_move(win, st, phone, list, dest, false);
        }
        Choose::MoveTo(list) => {
            go_back(win, st, phone);
            copy_or_move(win, st, phone, list, dest, true);
        }
        Choose::Setting(key) => {
            {
                let mut t = st.t();
                t.set(key, serde_json::Value::from(dest));
                let _ = t.save_state();
            }
            go_back(win, st, phone);
        }
        Choose::Save(list) => {
            st.m.incoming.clear();
            go_back(win, st, phone);
            copy_or_move(win, st, phone, list, dest, true);
        }
        Choose::Reply => {
            st.d.choose = Some(Choose::Reply);
            crate::more::reply_folder(win, st, dest);
        }
    }
}

/// Wires Files' screens.
pub(crate) fn wire(win: &FilesWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_tab_chosen, |_i| {
        let mut s = take!(st);
        show_main(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_main_searched, |q| {
        let mut s = take!(st);
        let q = q.to_string();
        let root = files_logic::phone::phone_root(phone.as_ref());
        let hidden = s.t().show_hidden();
        s.found = if q.trim().chars().count() >= 2 {
            fsops::search(Path::new(&root), &q, hidden)
        } else {
            Vec::new()
        };
        // and files found by what they say (search inside documents)
        for i in crate::more::found_inside(&s, phone.as_ref(), &q) {
            if !s.found.iter().any(|f| f.path == i.path) {
                s.found.push(i);
            }
        }
        win.set_b_found(items_model(phone.as_ref(), &s.found, &[]));
    });
    on!(win, st, phone, on_b_found_tapped, |i| {
        let mut s = take!(st);
        let Some(item) = s
            .found
            .get(usize::try_from(i).unwrap_or(usize::MAX))
            .cloned()
        else {
            return;
        };
        if item.is_dir {
            open_folder(&win, &mut s, phone.as_ref(), &item.path);
        } else {
            open_file(&win, &mut s, phone.as_ref(), &item.path);
        }
    });
    on!(win, st, phone, on_b_allow, || {
        phone.ask_all_files();
    });
    on!(win, st, phone, on_b_later, || {
        let mut s = take!(st);
        s.access_later = true;
        show_main(&win, &mut s, phone.as_ref());
        say(&win, Some(w("f_access_needed")));
    });
    on!(win, st, phone, on_b_cat, |i| {
        let mut s = take!(st);
        let Some(c) = browse_cats()
            .get(usize::try_from(i).unwrap_or(usize::MAX))
            .copied()
        else {
            return;
        };
        let wh = Where::Category(c);
        push(&mut s, Place::Folder(wh.clone()));
        show_folder_at(&win, &mut s, phone.as_ref(), wh);
    });
    on!(win, st, phone, on_b_collection, |i| {
        let mut s = take!(st);
        match i {
            0 => {
                push(&mut s, Place::Folder(Where::Favourites));
                show_folder_at(&win, &mut s, phone.as_ref(), Where::Favourites);
            }
            1 => {
                push(&mut s, Place::Folder(Where::Recent));
                show_folder_at(&win, &mut s, phone.as_ref(), Where::Recent);
            }
            2 => open_safe(&win, &mut s, phone.as_ref()),
            _ => {
                push(&mut s, Place::Bin);
                crate::show_bin(&win, &s, phone.as_ref());
                win.set_screen(5);
            }
        }
    });
    on!(win, st, phone, on_b_place, |i| {
        let mut s = take!(st);
        let places = phone.places();
        let i = usize::try_from(i).unwrap_or(usize::MAX);
        if let Some(p) = places.get(i) {
            let start = if p.kind == PlaceKind::Phone {
                s.t().home_folder().unwrap_or_else(|| p.path.clone())
            } else {
                p.path.clone()
            };
            open_folder(&win, &mut s, phone.as_ref(), &start);
            return;
        }
        let cloud = s.t().state.clouds.get(i - places.len()).cloned();
        if let Some(c) = cloud {
            show_cloud(&win, &mut s, &c.id);
        }
    });
    on!(win, st, phone, on_b_place_held, |i| {
        let mut s = take!(st);
        let n = phone.places().len();
        let i = usize::try_from(i).unwrap_or(usize::MAX);
        if i < n {
            return;
        }
        let id = s.t().state.clouds.get(i - n).map(|c| c.id.clone());
        if let Some(id) = id {
            s.page_rows = vec![id];
            menu(
                &win,
                &mut s,
                "place",
                vec![(w("f_remove_place"), "remove".into(), true)],
            );
        }
    });
    on!(win, st, phone, on_b_eject, |_i| {
        say(&win, Some(w("fn_eject_line")));
        let _ = phone.storage_page("storage");
    });
    on!(win, st, phone, on_b_add_cloud_tapped, || {
        let mut s = take!(st);
        show_add_cloud(&win, &mut s);
    });
    on!(win, st, phone, on_add_tapped, || {
        let mut s = take!(st);
        menu(
            &win,
            &mut s,
            "new",
            vec![
                (w("c_new_folder"), "folder".into(), false),
                (w("fn_new_file"), "file".into(), false),
            ],
        );
    });
    on!(win, st, phone, on_c_map_tapped, || {
        let mut s = take!(st);
        show_map(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_c_review, |i| {
        let mut s = take!(st);
        let found = s.clean.lock().ok().and_then(|c| c.clone());
        let Some(f) = found else { return };
        let kinds_shown: Vec<Kind> = Kind::ALL
            .iter()
            .copied()
            .filter(|k| !f.list(*k).is_empty())
            .collect();
        match kinds_shown.get(usize::try_from(i).unwrap_or(usize::MAX)) {
            Some(k) => {
                s.review = Some((*k, f.list(*k).to_vec()));
                show_review(&win, &mut s);
            }
            None => {
                if !phone.storage_page("clear_cache") {
                    say(&win, Some(w("fn_no_cache_page")));
                }
            }
        }
    });
    on!(win, st, phone, on_s_start_tapped, || {
        crate::more::scan_start(&win, phone.as_ref(), false, false);
    });
    on!(win, st, phone, on_s_photos_tapped, || {
        crate::more::scan_start(&win, phone.as_ref(), true, false);
    });
    on!(win, st, phone, on_s_recent_tapped, |i| {
        let mut s = take!(st);
        let folder = scan_folder(&s, phone.as_ref());
        let mut list = fsops::list(Path::new(&folder), false, sort::BY_DATE | sort::DESCENDING)
            .unwrap_or_default();
        list.retain(|i| !i.is_dir);
        if let Some(item) = list.get(usize::try_from(i).unwrap_or(usize::MAX)) {
            let p = item.path.clone();
            open_file(&win, &mut s, phone.as_ref(), &p);
        }
    });
    on!(win, st, phone, on_sh_send_tapped, || {
        let mut s = take!(st);
        let root = files_logic::phone::phone_root(phone.as_ref());
        s.d.wh = None;
        open_folder(&win, &mut s, phone.as_ref(), &root);
        say(&win, Some(w("fn_hold_to_send")));
    });
    on!(win, st, phone, on_sh_receive_tapped, || {
        let mut s = take!(st);
        crate::third::open_receive(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_sh_peer, |i| {
        let mut s = take!(st);
        crate::third::peer_tapped(
            &win,
            &mut s,
            phone.as_ref(),
            usize::try_from(i).unwrap_or(usize::MAX),
        );
    });
    on!(win, st, phone, on_sh_way, |i| {
        let mut s = take!(st);
        match i {
            1 | 2 => {
                let root = files_logic::phone::phone_root(phone.as_ref());
                s.d.wh = None;
                open_folder(&win, &mut s, phone.as_ref(), &root);
                say(&win, Some(w("fn_hold_to_send")));
            }
            3 => {
                let root = files_logic::phone::phone_root(phone.as_ref());
                s.d.wh = None;
                open_folder(&win, &mut s, phone.as_ref(), &root);
                say(&win, Some(w("f2_hold_connect")));
            }
            _ => crate::third::qr_send(&win, &mut s, phone.as_ref()),
        }
    });
    // a folder
    on!(win, st, phone, on_d_back, || {
        let mut s = take!(st);
        if s.d.selecting {
            s.d.selecting = false;
            show_folder(&win, &mut s, phone.as_ref());
            return;
        }
        if crate::more::reply_back(&s, phone.as_ref()) {
            return;
        }
        if s.d.choose.is_some() && !matches!(s.places.last(), Some(Place::Folder(_))) {
            s.d.choose = None;
        }
        go_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_d_chip_chosen, |i| {
        let mut s = take!(st);
        let Some(p) =
            s.d.chips
                .get(usize::try_from(i).unwrap_or(usize::MAX))
                .cloned()
        else {
            return;
        };
        if Some(&p) == here_dir(&s).as_ref() {
            return;
        }
        s.here = Place::Folder(Where::Dir(p.clone()));
        show_folder_at(&win, &mut s, phone.as_ref(), Where::Dir(p));
    });
    on!(win, st, phone, on_d_searched, |q| {
        let mut s = take!(st);
        s.d.query = q.to_string();
        show_folder(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_d_tapped, |i| {
        let mut s = take!(st);
        tapped_item(
            &win,
            &mut s,
            phone.as_ref(),
            usize::try_from(i).unwrap_or(usize::MAX),
        );
    });
    on!(win, st, phone, on_d_held, |i| {
        let mut s = take!(st);
        if s.d.choose.is_some() {
            return;
        }
        let i = usize::try_from(i).unwrap_or(usize::MAX);
        if !s.d.selecting {
            s.d.selecting = true;
            s.d.chosen = vec![false; s.d.items.len()];
        }
        if let Some(c) = s.d.chosen.get_mut(i) {
            *c = true;
        }
        show_folder(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_d_sort, || {
        let s = take!(st);
        let path = here_dir(&s).unwrap_or_default();
        let (v, own) = {
            let t = s.t();
            (t.sort_for(&path), t.has_own_sort(&path))
        };
        let c = sort::Choice::from_value(v);
        win.set_so_by_index(c.by as i32);
        win.set_so_order_index(i32::from(c.descending));
        win.set_so_numeric(c.numeric);
        win.set_so_here(own);
        win.set_dialog(30);
    });
    on!(win, st, phone, on_sort_chosen, || {
        let mut s = take!(st);
        let c = sort::Choice {
            by: usize::try_from(win.get_so_by_index()).unwrap_or(0),
            descending: win.get_so_order_index() == 1,
            numeric: win.get_so_numeric(),
        };
        let path = here_dir(&s).unwrap_or_default();
        {
            let mut t = s.t();
            t.set_sort(&path, c.value(), win.get_so_here() && !path.is_empty());
            let _ = t.save_state();
        }
        show_folder(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_d_view, || {
        let s = take!(st);
        let path = here_dir(&s).unwrap_or_default();
        let (grid, own) = {
            let t = s.t();
            (t.view_for(&path) == sort::VIEW_GRID, t.has_own_view(&path))
        };
        win.set_vw_index(i32::from(grid));
        win.set_so_here(own);
        win.set_dialog(31);
    });
    on!(win, st, phone, on_view_chosen, || {
        let mut s = take!(st);
        let path = here_dir(&s).unwrap_or_default();
        let v = if win.get_vw_index() == 1 {
            sort::VIEW_GRID
        } else {
            sort::VIEW_LIST
        };
        {
            let mut t = s.t();
            t.set_view(&path, v, win.get_so_here() && !path.is_empty());
            let _ = t.save_state();
        }
        show_folder(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_d_more, || {
        let mut s = take!(st);
        folder_menu(&win, &mut s);
    });
    on!(win, st, phone, on_d_add, || {
        let mut s = take!(st);
        menu(
            &win,
            &mut s,
            "new",
            vec![
                (w("c_new_folder"), "folder".into(), false),
                (w("fn_new_file"), "file".into(), false),
            ],
        );
    });
    on!(win, st, phone, on_d_close_selecting, || {
        let mut s = take!(st);
        s.d.selecting = false;
        show_folder(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_d_share, || {
        let s = take!(st);
        let list: Vec<String> = chosen_paths(&s)
            .into_iter()
            .filter(|p| Path::new(p).is_file())
            .collect();
        if list.is_empty() || !phone.share_paths(&list, &mime_for(&list)) {
            say(&win, Some(w("fn_cant_share")));
        }
    });
    on!(win, st, phone, on_d_bin, || {
        let mut s = take!(st);
        let list = chosen_paths(&s);
        bin_these(&win, &mut s, phone.as_ref(), list);
    });
    on!(win, st, phone, on_d_sel_more, || {
        let mut s = take!(st);
        selection_menu(&win, &mut s);
    });
    on!(win, st, phone, on_d_choose, || {
        let mut s = take!(st);
        if s.d.selecting && crate::more::picking_many(&s) {
            let list = chosen_paths(&s);
            crate::more::reply_chosen(&win, &mut s, phone.as_ref(), list);
            return;
        }
        chose_folder(&win, &mut s, phone.as_ref());
    });
    // pages
    on!(win, st, phone, on_pg_back, || {
        let mut s = take!(st);
        go_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_pg_more, || {
        let mut s = take!(st);
        if matches!(s.here, Place::Page(ref k) if k == "review") {
            menu(
                &win,
                &mut s,
                "review",
                vec![
                    (w("f_clean_select_all"), "all".into(), false),
                    (w("f_clean_select_none"), "none".into(), false),
                ],
            );
        }
    });
    on!(win, st, phone, on_pg_toggled, |_sec, r, on| {
        let mut s = take!(st);
        if let Some((_, list)) = s.review.as_mut() {
            if let Some(f) = list.get_mut(usize::try_from(r).unwrap_or(usize::MAX)) {
                f.ticked = on;
            }
        }
        show_review(&win, &mut s);
    });
    on!(win, st, phone, on_pg_tapped, |sec, r| {
        let mut s = take!(st);
        let key = match &s.here {
            Place::Page(k) => k.clone(),
            _ => return,
        };
        let r = usize::try_from(r).unwrap_or(usize::MAX);
        match key.as_str() {
            "add_cloud" => {
                let list: Vec<CloudType> = match sec {
                    0 => SERVICES
                        .iter()
                        .filter(|(_, g)| *g == "self")
                        .map(|(t, _)| *t)
                        .collect(),
                    1 => SERVICES
                        .iter()
                        .filter(|(_, g)| *g == "net")
                        .map(|(t, _)| *t)
                        .collect(),
                    _ => Vec::new(),
                };
                if let Some(t) = list.get(r) {
                    open_form(&win, &mut s, phone.as_ref(), *t, None);
                } else if sec == 2 && r == 1 {
                    settings_action(&win, &mut s, phone.as_ref(), "import_rclone");
                } else if sec == 2 {
                    crate::third::add_other_apps_folder(&win, &mut s, phone.as_ref());
                }
            }
            "info" => {
                let Some(p) = s.page_rows.first().cloned() else {
                    return;
                };
                if Path::new(&p).is_file() {
                    win.set_busy(true);
                    win.set_busy_line(w("fi_hash_working").into());
                    let weak = win.as_weak();
                    std::thread::spawn(move || {
                        let h = fsops::sha256_hex(Path::new(&p)).ok_or_else(|| w("fi_hash_failed"));
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(win) = weak.upgrade() {
                                win.set_busy(false);
                                win.set_message(h.unwrap_or_else(|e| e).into());
                            }
                        });
                    });
                }
            }
            k if k.starts_with("cloud:") => {
                let id = k.trim_start_matches("cloud:").to_string();
                let what = ["cloud_open", "cloud_edit", "cloud_remove"]
                    .get(r)
                    .copied()
                    .unwrap_or("");
                cloud_action(&win, &mut s, phone.as_ref(), &id, what);
            }
            _ => {}
        }
    });
    on!(win, st, phone, on_pg_button, |_i| {
        let mut s = take!(st);
        let key = match &s.here {
            Place::Page(k) => k.clone(),
            _ => return,
        };
        match key.as_str() {
            "review" => {
                let Some((_, list)) = s.review.clone() else {
                    return;
                };
                if !files::clean::keeps_one_of_each(&list) {
                    say(&win, Some(w("f_clean_keep_one")));
                    return;
                }
                let (n, bytes) = files::clean::ticked(&list);
                let paths: Vec<String> = list
                    .iter()
                    .filter(|f| f.ticked)
                    .map(|f| f.path.clone())
                    .collect();
                let out = {
                    let mut t = s.t();
                    fsops::to_bin(&mut t, phone.as_ref(), &paths)
                };
                if let Ok(mut c) = s.clean.lock() {
                    *c = None;
                }
                if let Ok(mut c) = s.cats.lock() {
                    *c = None;
                }
                s.review = None;
                go_back(&win, &mut s, phone.as_ref());
                let _ = n;
                say_undo(
                    &win,
                    &mut s,
                    &files::clean::done_words(out.ids.len(), bytes),
                    out.ids,
                );
            }
            "map" => crate::to_tabs(&win, &mut s, phone.as_ref(), 1),
            _ => {}
        }
    });
    // the sign-in form
    on!(win, st, phone, on_f_back, || {
        let mut s = take!(st);
        // the PDF's form (marks.rs's Fill in)
        if crate::marks::form_back(&win, &mut s, phone.as_ref()) {
            return;
        }
        if s.form.as_ref().is_some_and(|f| f.changed) {
            win.set_f_asking(true);
            return;
        }
        s.form = None;
        go_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_form_thrown, || {
        let mut s = take!(st);
        if crate::marks::form_thrown(&win, &mut s, phone.as_ref()) {
            return;
        }
        s.form = None;
        go_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_f_save, || {
        let mut s = take!(st);
        if crate::marks::form_save(&win, &mut s, phone.as_ref()) {
            return;
        }
        save_form(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_f_edited, |i, t| {
        let mut s = take!(st);
        if crate::marks::form_edited(&mut s, i, &t) {
            return;
        }
        if let Some(f) = s.form.as_mut() {
            if let Some(field) = f.fields.get_mut(usize::try_from(i).unwrap_or(usize::MAX)) {
                field.3 = t.to_string();
                f.changed = true;
            }
        }
    });
    on!(win, st, phone, on_f_toggled, |i, on| {
        let mut s = take!(st);
        if crate::marks::form_toggled(&win, &mut s, i, on) {
            return;
        }
        if let Some(f) = s.form.as_mut() {
            if let Some(field) = f.fields.get_mut(usize::try_from(i).unwrap_or(usize::MAX)) {
                field.3 = if on { "1".into() } else { String::new() };
                f.changed = true;
            }
        }
    });
    on!(win, st, phone, on_f_row, |i| {
        let mut s = take!(st);
        crate::marks::form_row(&win, &mut s, i);
    });
    // the text editor
    on!(win, st, phone, on_te_edited, |_t| {});
    on!(win, st, phone, on_te_save, || {
        let mut s = take!(st);
        let Some((path, _)) = s.editor.clone() else {
            return;
        };
        let text = win.get_te_text().to_string();
        match std::fs::write(&path, text.as_bytes()) {
            Ok(()) => {
                s.editor = Some((path.clone(), text));
                phone.media_changed(&[path]);
                say(&win, Some(w("fn_saved")));
            }
            Err(_) => say(&win, Some(w("fn_cant_save"))),
        }
    });
    on!(win, st, phone, on_te_more, || {
        let mut s = take!(st);
        menu(
            &win,
            &mut s,
            "editor",
            vec![
                (w("fn_save_as"), "save_as".into(), false),
                (w("fn_share"), "share".into(), false),
                (w("mv_open_with"), "open_with".into(), false),
            ],
        );
    });
    on!(win, st, phone, on_te_back, || {
        let mut s = take!(st);
        let changed = s
            .editor
            .as_ref()
            .is_some_and(|(_, was)| win.get_te_text().as_str() != was);
        if changed {
            let (title, save, _, dont) = plenty_ui::form::save_changes();
            let _ = save;
            confirm(
                &win,
                &mut s,
                "editor_leave",
                &title,
                &w("fn_unsaved_body"),
                &dont,
                &w("cancel"),
                true,
            );
            return;
        }
        s.editor = None;
        go_back(&win, &mut s, phone.as_ref());
    });
    // a picture
    on!(win, st, phone, on_pv_back, || {
        let mut s = take!(st);
        if crate::third::pv_back(&win, &mut s, phone.as_ref()) {
            return;
        }
        go_back(&win, &mut s, phone.as_ref());
    });
    on!(win, st, phone, on_pv_action, |i| {
        let mut s = take!(st);
        if crate::more::pv_action(&win, &mut s, phone.as_ref(), i) {
            return;
        }
        let Place::Picture(path) = s.here.clone() else {
            return;
        };
        match i {
            0 => {
                let _ = phone.share_paths(
                    std::slice::from_ref(&path),
                    &kinds::mime_of(&kinds::extension(&path)),
                );
            }
            1 => file_info(&win, &mut s, phone.as_ref(), &path),
            _ => {
                if !phone.open_file(&path, &kinds::mime_of(&kinds::extension(&path)), true) {
                    say(&win, Some(w("fn_no_app")));
                }
            }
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
    fn categories_on_browse() {
        assert_eq!(browse_cats().len(), 8);
        assert_eq!(
            mime_for(&["a.pdf".into(), "b.pdf".into()]),
            "application/pdf"
        );
        assert_eq!(mime_for(&["a.pdf".into(), "b.png".into()]), "*/*");
    }
}
