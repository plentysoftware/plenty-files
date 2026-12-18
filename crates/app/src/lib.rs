//! Plenty Files in Rust (design handover 1.0.0): the screens wired to Files' logic (`files-logic`), the engine
//! (`files`) and Plenty Core's pieces (`plenty-ui`, `plenty-shell`, `plenty-sync`). What's kept is shared with the
//! shell's hooks (`kept`); the phone is reached only through [`AppPhone`].
//!
//! - this file: the phone, what's on screen, going back, Settings, the dialogs, Plenty Connect, App lock and the start;
//! - [`screens`]: Browse, Clean, Scan and Share; a folder, Selecting, Sort and View; the pages (Review, Storage map,
//!   File info, Add a cloud or share); the sign-in form; the text editor; pictures.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, OnceLock};

use files_logic::keep::Kept;
use files_logic::phone::{jobs, Phone};
use files_logic::{fill, w, ACCENT, BAR};
use plenty_ui::settings::{ids, Page, Row, SyncNow, Value};
use plenty_ui::shared::{Ctx, Nav, Tapped};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

// Slint's generated code isn't held to Files' lints (it indexes and unwraps its own layout caches)
#[allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    missing_docs
)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;

plenty_ui::slint_glue!(FilesWindow, app_icon);
plenty_ui::colour_glue!(FilesWindow, 6);
plenty_ui::lock_glue!(FilesWindow);

#[cfg(target_os = "android")]
mod android;
pub mod kept;
mod more;
mod othersync;
mod screens;
pub mod third;

/// Files' own icons (`ui/icons`, from the design pack), by name.
pub(crate) fn app_icon(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "fl-apps" => include_bytes!("../ui/icons/fl-apps.svg"),
        "fl-apps-share" => include_bytes!("../ui/icons/fl-apps-share.svg"),
        "fl-archive" => include_bytes!("../ui/icons/fl-archive.svg"),
        "fl-audio" => include_bytes!("../ui/icons/fl-audio.svg"),
        "fl-bin" => include_bytes!("../ui/icons/fl-bin.svg"),
        "fl-bluetooth" => include_bytes!("../ui/icons/fl-bluetooth.svg"),
        "fl-clean" => include_bytes!("../ui/icons/fl-clean.svg"),
        "fl-cloud" => include_bytes!("../ui/icons/fl-cloud.svg"),
        "fl-cloud-add" => include_bytes!("../ui/icons/fl-cloud-add.svg"),
        "fl-copy" => include_bytes!("../ui/icons/fl-copy.svg"),
        "fl-document" => include_bytes!("../ui/icons/fl-document.svg"),
        "fl-download" => include_bytes!("../ui/icons/fl-download.svg"),
        "fl-duplicate" => include_bytes!("../ui/icons/fl-duplicate.svg"),
        "fl-folder" => include_bytes!("../ui/icons/fl-folder.svg"),
        "fl-image" => include_bytes!("../ui/icons/fl-image.svg"),
        "fl-info" => include_bytes!("../ui/icons/fl-info.svg"),
        "fl-large" => include_bytes!("../ui/icons/fl-large.svg"),
        "fl-lock" => include_bytes!("../ui/icons/fl-lock.svg"),
        "fl-nas" => include_bytes!("../ui/icons/fl-nas.svg"),
        "fl-pdf" => include_bytes!("../ui/icons/fl-pdf.svg"),
        "fl-phone" => include_bytes!("../ui/icons/fl-phone.svg"),
        "fl-qr" => include_bytes!("../ui/icons/fl-qr.svg"),
        "fl-scan" => include_bytes!("../ui/icons/fl-scan.svg"),
        "fl-screenshot" => include_bytes!("../ui/icons/fl-screenshot.svg"),
        "fl-sdcard" => include_bytes!("../ui/icons/fl-sdcard.svg"),
        "fl-send" => include_bytes!("../ui/icons/fl-send.svg"),
        "fl-share" => include_bytes!("../ui/icons/fl-share.svg"),
        "fl-star" => include_bytes!("../ui/icons/fl-star.svg"),
        "fl-storage" => include_bytes!("../ui/icons/fl-storage.svg"),
        "fl-usb" => include_bytes!("../ui/icons/fl-usb.svg"),
        "fl-video" => include_bytes!("../ui/icons/fl-video.svg"),
        "fl-open-with" => include_bytes!("../ui/icons/fl-open-with.svg"),
        "fl-text" => include_bytes!("../ui/icons/fl-text.svg"),
        "fl-receive" => include_bytes!("../ui/icons/fl-receive.svg"),
        "folder" => include_bytes!("../ui/icons/fl-folder.svg"),
        "cloud" => include_bytes!("../ui/icons/fl-cloud.svg"),
        "clean" => include_bytes!("../ui/icons/fl-clean.svg"),
        "scan" => include_bytes!("../ui/icons/fl-scan.svg"),
        "share" => include_bytes!("../ui/icons/fl-share.svg"),
        _ => return None,
    })
}

/// An icon (Files' own, else Plenty Core's) as Slint shows it.
pub(crate) fn icon(name: &str) -> slint::Image {
    app_icon(name)
        .or_else(|| plenty_ui::icons::svg(name))
        .and_then(|b| slint::Image::load_from_svg_data(b).ok())
        .unwrap_or_default()
}

/// The app's own icon, for the Settings main page's header card.
const APP_ICON: &[u8] = include_bytes!("../../../docs/icon.svg");

/// A file picked or handed in: its bytes, its name and its type.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picked {
    /// What's in it.
    pub bytes: Vec<u8>,
    /// Its name, or "".
    pub name: String,
    /// Its type, or "".
    pub mime: String,
}

/// A picked address or scanned code, or None.
pub type GotText = Box<dyn FnOnce(Option<String>) + Send>;

/// What the screens need from the phone besides what Files' logic needs (the shell on Android).
pub trait AppPhone: Phone {
    /// Is this app genuine? (About): Some(true) signed with the Plenty app key, Some(false) not, None unknown.
    fn genuine(&self) -> Option<bool> {
        None
    }
    /// Opens a link (the privacy policy, Help).
    fn open_link(&self, _url: &str) {}
    /// One of Android's own settings pages (`notifications`, `app`, `accessibility`).
    fn open_system(&self, _page: &str) {}
    /// Hide from screenshots.
    fn secure_screen(&self, _on: bool) {}
    /// Starts noticing screenshots (Android 14 and newer).
    fn watch_screenshots(&self) {}
    /// Whether a screenshot was tried since last asked.
    fn screenshot_tried(&self) -> bool {
        false
    }
    /// Whether this phone can notice screenshots.
    fn can_notice_screenshots(&self) -> bool {
        false
    }
    /// The first day of the week (1 Monday … 7 Sunday) for a country, or the phone's.
    fn first_day(&self, _country: Option<&str>) -> Option<i32> {
        None
    }
    /// Whether the phone shows 24-hour times.
    fn phone_24(&self) -> Option<bool> {
        None
    }
    /// Android's version, for Send feedback.
    fn android(&self) -> String {
        "computer".into()
    }
    /// The phone's country ("AU").
    fn country(&self) -> String {
        "AU".into()
    }
    /// Copies words.
    fn copy(&self, _text: &str) {}
    /// Shares words through Android's share sheet.
    fn share_text(&self, _title: &str, _words: &str) {}
    /// Shares files made here (name, type, bytes).
    fn share_files(&self, _files: &[(String, String, Vec<u8>)]) -> Result<(), String> {
        Err("Sharing isn't on this computer.".into())
    }
    /// Shares files on the phone, read from where they are.
    fn share_paths(&self, _paths: &[String], _mime: &str) -> bool {
        false
    }
    /// Opens a file on the phone in another app (always asking which when `choose`).
    fn open_file(&self, _path: &str, _mime: &str, _choose: bool) -> bool {
        false
    }
    /// Installs an APK.
    fn install(&self, _path: &str) -> bool {
        false
    }
    /// One of Android's storage pages: "storage", "defaults", "clear_cache".
    fn storage_page(&self, _page: &str) -> bool {
        false
    }
    /// Android's page to allow All files access.
    fn ask_all_files(&self) {}
    /// Saves a file made here where the person picks, then says whether it worked.
    fn save_file(
        &self,
        _name: &str,
        _mime: &str,
        _bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        then(false);
    }
    /// Picks a file through Android's picker.
    fn pick_file(&self, _mime: &str, then: Box<dyn FnOnce(Option<Picked>) + Send>) {
        then(None);
    }
    /// Scans a QR code.
    fn scan_code(&self, _prompt: &str, then: GotText) {
        then(None);
    }
    /// The fingerprint, for App lock: 1 yes, 0 no, -1 not on this phone.
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>) {
        then(-1);
    }
    /// The phone's screen lock, for the safe folder: 1 yes, 0 no, -1 no screen lock.
    fn unlock(&self, _title: &str, then: Box<dyn FnOnce(i32) + Send>) {
        then(1);
    }
    /// Asks for a permission ("camera", "notifications").
    fn ask(&self, _permission: &str) {}
    /// Whether a permission is allowed ("camera", "notifications").
    fn allowed(&self, _permission: &str) -> bool {
        true
    }
    /// A place the app was opened at again while open (a shortcut, a link), if any.
    fn new_opening(&self) -> Option<Option<String>> {
        None
    }
    /// This phone's address and package on the Wi-Fi (Transfer nearby).
    fn nearby(&self) -> Option<(String, String)> {
        None
    }
    /// The phone's name.
    fn device_name(&self) -> String {
        "This phone".into()
    }
    /// Plenty Connect's client.
    fn client(&self) -> Option<Arc<plenty_sync::Client>> {
        None
    }
    /// Another Plenty app here already joined: its package and status.
    fn joined_here(&self) -> Option<(String, plenty_sync::family::Status)> {
        None
    }
    /// A join code from another Plenty app here.
    fn code_from(&self, _package: &str) -> Result<plenty_sync::link::JoinLink, String> {
        Err("That app couldn't be asked.".into())
    }
    /// Another Plenty app's name.
    fn app_label(&self, _package: &str) -> Option<String> {
        None
    }
    /// Runs a background job every `minutes` (0: stops it).
    fn every(&self, _job: &str, _minutes: i64) {}
    /// Pins a folder to the home screen (0.20.4's shortcut).
    fn pin_folder(&self, _path: &str, _name: &str) -> bool {
        false
    }
    /// Whether the phone is rooted.
    fn rooted(&self) -> bool {
        false
    }
    /// What another app asked for, when it opened Files to choose files (Plenty Core's reply).
    fn asked(&self) -> Option<plenty_shell::reply::Asked> {
        None
    }
    /// Hands these files back to the app that asked, and closes (`write`: a file it asked to make).
    fn give(&self, _paths: &[String], _mime: &str, _write: bool) -> bool {
        false
    }
    /// Tells the app that asked that nothing was chosen, and closes.
    fn cancel_reply(&self) {}
    /// How many pages a PDF on the phone has (Android's own renderer).
    fn pdf_pages(&self, _path: &str) -> Result<usize, String> {
        Err("PDFs open on the phone.".into())
    }
    /// A PDF page drawn `width` pixels wide: (width, height, ARGB pixels).
    fn pdf_page(&self, _path: &str, _index: usize, _width: u32) -> Option<(u32, u32, Vec<u32>)> {
        None
    }
    /// Takes a photo with the phone's camera app (the scanner).
    fn take_photo(&self, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        then(None);
    }
    /// A file the app was built with (the text reader's models).
    fn asset(&self, _name: &str) -> Option<Vec<u8>> {
        None
    }
    /// The app's cache folder.
    fn cache_dir(&self) -> std::path::PathBuf {
        std::env::temp_dir().join("plenty-files")
    }
    /// Bytes free on the drive holding `path` (None: not known).
    fn free_space(&self, _path: &str) -> Option<u64> {
        None
    }
    /// Shows a notification (File arrived), on 0.20.4's channel.
    fn notify(&self, _id: i32, _title: &str, _text: &str) {}
    /// The Wi-Fi's multicast lock, held while it's kept (Nearby listening for phones).
    fn wifi_lock(&self) -> Option<Box<dyn Send>> {
        None
    }
    /// A folder another app shares (a picked folder's address), as a tree to browse.
    fn tree(&self, _address: &str) -> Option<Arc<dyn plenty_store::tree::Tree + Send + Sync>> {
        None
    }
    /// Picks a folder through Android's picker (another app's folder, the sync folder): its address.
    fn pick_folder(&self, then: GotText) {
        then(None);
    }
    /// Picks a file through Android's picker, up to 64 MB (a PDF to add).
    fn pick_big(&self, _mime: &str, then: Box<dyn FnOnce(Option<Picked>) + Send>) {
        then(None);
    }
    /// The phone's sound, for playing songs in Files.
    fn sound(&self) -> Option<Arc<dyn third::Sound>> {
        None
    }
    /// Draws PDF pages from any thread: (path, page, width) to (width, height, ARGB pixels).
    fn pdf_drawer(&self) -> Option<PdfDrawer> {
        None
    }
    /// Runs a background job once, `secs` from now.
    fn run_later(&self, _job: &str, _secs: i64) {}
    /// Other ways to sync's place; None on a computer.
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        None
    }
    /// Whether a backup password is set (it can lock the sync folder's files).
    fn has_backup_password(&self) -> bool {
        false
    }
    /// One sync with your other devices and the folder, away from the screen.
    fn other_sync(
        &self,
        _listen_ms: i64,
        _manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        then(plenty_sync::phone::runner::Ran::default());
    }
    /// Pairs with another device.
    fn pair(
        &self,
        _scanned: Option<String>,
        _show: Box<dyn Fn(String) + Send + Sync>,
        _check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        _stop: Arc<std::sync::atomic::AtomicBool>,
        then: Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>,
    ) {
        then(Err(plenty_sync::phone::runner::PairProblem::NoWifi));
    }
    /// Pairings in Files' sister apps on this phone that this one hasn't got.
    fn pair_offers(
        &self,
        _mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        then(Vec::new());
    }
    /// The other Plenty apps here that use the pairing `id`.
    fn pair_used_by(&self, _id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        then(Vec::new());
    }
    /// Unpairs `id` in every Plenty app here.
    fn unpair_everywhere(&self, _id: String) {}
    /// Stops syncing through the folder.
    fn stop_folder(&self) {}
}

/// Draws a PDF page from any thread: (path, page, width) to (width, height, ARGB pixels).
pub type PdfDrawer = Arc<dyn Fn(&str, usize, u32) -> Option<(u32, u32, Vec<u32>)> + Send + Sync>;

/// Where the screen is (Back goes through these).
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Place {
    Tabs,
    Folder(screens::Where),
    Page(String),
    Settings,
    Bin,
    Form,
    Editor,
    Picture(String),
    /// One of the second pass's screens (the reading view, a PDF, a list, the scanner), by its key.
    More(String),
}

/// What Undo puts back: files from the bin.
pub(crate) type Undo = Vec<String>;

/// The categories' sizes and the Download folder's, worked out away from the screen.
pub(crate) type Sizes = Arc<Mutex<Option<(Vec<(files::kinds::Category, u64)>, u64)>>>;

/// Everything on screen.
pub(crate) struct Ui {
    /// Is this app genuine? (About), asked once at the start.
    genuine: Option<bool>,
    pub(crate) k: Arc<Mutex<Kept>>,
    pub(crate) nav: Nav,
    pub(crate) places: Vec<Place>,
    pub(crate) here: Place,
    pub(crate) d: screens::FolderState,
    pub(crate) found: Vec<files_logic::fsops::Item>,
    pub(crate) cats: Sizes,
    pub(crate) clean: Arc<Mutex<Option<files_logic::cleaning::Found6>>>,
    pub(crate) looking: Arc<std::sync::atomic::AtomicBool>,
    pub(crate) review: Option<(files::clean::Kind, Vec<files::clean::Found>)>,
    pub(crate) page_rows: Vec<String>,
    pub(crate) form: Option<screens::CloudForm>,
    pub(crate) editor: Option<(String, String)>,
    pub(crate) undo: Option<Undo>,
    pub(crate) choosing: Option<(String, Vec<String>)>,
    pub(crate) confirming: Option<String>,
    pub(crate) text_for: String,
    pub(crate) menu_for: String,
    pub(crate) menu_values: Vec<String>,
    pub(crate) country: String,
    pub(crate) ss_back: i32,
    pub(crate) join_link: Option<plenty_sync::link::JoinLink>,
    pub(crate) sync_now: SyncNow,
    pub(crate) welcome: Option<(String, plenty_sync::family::Status)>,
    pub(crate) first_day: std::cell::Cell<Option<i32>>,
    pub(crate) safe_open_at: Option<i64>,
    pub(crate) away_since: Option<i64>,
    pub(crate) back_at: i64,
    pub(crate) access_later: bool,
    pub(crate) m: more::More,
    pub(crate) t3: third::Third,
}

impl Ui {
    pub(crate) fn t(&self) -> std::sync::MutexGuard<'_, Kept> {
        kept::lock(&self.k)
    }

    pub(crate) fn region(&self, phone: &dyn AppPhone) -> plenty_ui::region::Region {
        let r = plenty_ui::region::Region::new(
            self.t().state.shared.region.clone(),
            &self.country,
            None,
            phone.phone_24(),
        );
        let day = if r.follows_phone() {
            phone.first_day(None)
        } else {
            phone.first_day(Some(r.country()))
        };
        let r = r.with_phone_first_day(day);
        self.first_day.set(Some(r.defaults().first_day));
        r
    }

    pub(crate) fn joined(phone: &dyn AppPhone) -> bool {
        phone.client().is_some_and(|c| c.is_joined())
    }

    fn ctx(&self, phone: &dyn AppPhone) -> Ctx {
        let t = self.t();
        Ctx {
            app: files_logic::pages::app(phone.rooted()),
            bar: BAR,
            accent: ACCENT,
            phone_country: self.country.clone(),
            today: today(),
            licence: "GPL-3.0-only".into(),
            credits: files_logic::pages::credits(),
            internet: true,
            your_data: files_logic::pages::your_data(),
            lock: (t.state.lock.on, t.state.lock.after_ms),
            online: files_logic::pages::online(),
            phone_first_day: self.first_day.get(),
            privacy: privacy_now(self.genuine),
        }
    }
}

/// Now, in ms.
pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

static ZONE: OnceLock<String> = OnceLock::new();

fn today() -> (i32, u32, u32) {
    let tz = ZONE
        .get()
        .and_then(|z| jiff::tz::TimeZone::get(z).ok())
        .unwrap_or_else(jiff::tz::TimeZone::system);
    let d = jiff::Timestamp::from_millisecond(now_ms())
        .map(|t| t.to_zoned(tz).date())
        .unwrap_or_default();
    (i32::from(d.year()), d.month() as u32, d.day() as u32)
}

pub(crate) fn strings(v: Vec<String>) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        v.into_iter().map(SharedString::from).collect::<Vec<_>>(),
    ))
}

pub(crate) fn say(win: &FilesWindow, text: Option<String>) {
    if let Some(t) = text.filter(|t| !t.is_empty()) {
        win.set_can_undo(false);
        win.set_message(t.into());
    }
}

pub(crate) fn say_undo(win: &FilesWindow, st: &mut Ui, text: &str, undo: Undo) {
    st.undo = Some(undo);
    win.set_can_undo(true);
    win.set_message(text.into());
}

pub(crate) fn menu(win: &FilesWindow, st: &mut Ui, what: &str, items: Vec<(String, String, bool)>) {
    let m: Vec<MenuItem> = items
        .iter()
        .map(|(t, _, danger)| MenuItem {
            title: t.clone().into(),
            line: SharedString::new(),
            ticked: false,
            danger: *danger,
        })
        .collect();
    st.menu_for = what.into();
    st.menu_values = items.into_iter().map(|(_, v, _)| v).collect();
    win.set_menu_items(ModelRc::new(VecModel::from(m)));
    win.set_menu_at_action(false);
    win.set_menu(1);
}

pub(crate) fn choose(
    win: &FilesWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    options: Vec<(String, String)>,
    now: &str,
) {
    win.set_choice_title(title.into());
    win.set_choice_index(options.iter().position(|(v, _)| v == now).unwrap_or(0) as i32);
    win.set_choice_options(strings(options.iter().map(|(_, n)| n.clone()).collect()));
    st.choosing = Some((what.into(), options.into_iter().map(|(v, _)| v).collect()));
    win.set_dialog(1);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn confirm(
    win: &FilesWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    body: &str,
    button: &str,
    cancel: &str,
    danger: bool,
) {
    st.confirming = Some(what.into());
    win.set_confirm_title(title.into());
    win.set_confirm_body(body.into());
    win.set_confirm_button(button.into());
    win.set_confirm_cancel(cancel.into());
    win.set_confirm_danger(danger);
    win.set_dialog(5);
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn ask_text(
    win: &FilesWindow,
    st: &mut Ui,
    what: &str,
    title: &str,
    body: &str,
    label: &str,
    now: &str,
    main: &str,
) {
    st.text_for = what.into();
    win.set_text_title(title.into());
    win.set_text_body(body.into());
    win.set_text_label(label.into());
    win.set_text_hint(SharedString::new());
    win.set_text_text(now.into());
    win.set_text_problem(SharedString::new());
    win.set_text_main(main.into());
    win.set_text_cancel(w("cancel").into());
    win.set_dialog(22);
}

/// A picture made ready for the screen (at most `max_side` across).
pub(crate) fn picture_image(bytes: &[u8], max_side: u32) -> Option<slint::Image> {
    let p = plenty_ui::picture::decode(
        bytes,
        &plenty_ui::picture::Read {
            max_side,
            upright: true,
        },
    )
    .ok()?;
    let rgba = p.to_rgba();
    let buf =
        slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(&rgba, p.width, p.height);
    Some(slint::Image::from_rgba8(buf))
}

// ---------------------------------------------------------------- going back

pub(crate) fn push(st: &mut Ui, next: Place) {
    let here = std::mem::replace(&mut st.here, next);
    st.places.push(here);
}

pub(crate) fn go_back(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    let place = st.places.pop().unwrap_or(Place::Tabs);
    show_place(win, st, phone, place);
}

pub(crate) fn show_place(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, place: Place) {
    st.here = place.clone();
    match place {
        Place::Tabs => {
            st.places.clear();
            screens::show_main(win, st, phone);
            win.set_screen(0);
        }
        Place::Folder(wh) => screens::show_folder_at(win, st, phone, wh),
        Place::Page(key) => screens::show_page(win, st, phone, &key),
        Place::Settings => {
            show_settings(win, st, phone);
            win.set_screen(1);
        }
        Place::Bin => {
            show_bin(win, st, phone);
            win.set_screen(5);
        }
        Place::More(key) => more::show_again(win, st, phone, &key),
        Place::Form | Place::Editor | Place::Picture(_) => go_back(win, st, phone),
    }
}

pub(crate) fn to_tabs(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, tab: i32) {
    st.places.clear();
    st.here = Place::Tabs;
    win.set_tab(tab);
    screens::show_main(win, st, phone);
    win.set_screen(0);
}

// ---------------------------------------------------------------- Settings

pub(crate) fn allowed(phone: &dyn AppPhone) -> files_logic::pages::Allowed {
    files_logic::pages::Allowed {
        all_files: phone.all_files(),
        camera: phone.allowed("camera"),
        notifications: phone.allowed("notifications"),
        rooted: phone.rooted(),
    }
}

fn own_page(st: &Ui, phone: &dyn AppPhone, id: &str) -> Option<Page> {
    let client = phone.client();
    let joined = client.as_ref().is_some_and(|c| c.is_joined());
    if let Some(p) = othersync::page(st, phone, id) {
        return Some(p);
    }
    let t = st.t();
    if let Some(p) = files_logic::pages::page(&t, id, allowed(phone), &phone.device_name()) {
        return Some(p);
    }
    match id {
        ids::CONNECT => {
            let c = client.as_ref();
            let welcome = if joined {
                None
            } else {
                st.welcome.as_ref().map(|(_, s)| {
                    (
                        s.person.clone().unwrap_or_default(),
                        s.house.clone().unwrap_or_default(),
                    )
                })
            };
            Some(plenty_ui::settings::connect(
                &plenty_ui::settings::Connect {
                    description: None,
                    note: Some(w("fs_connect_note")),
                    joined,
                    needs_rejoin: c.is_some_and(|c| c.needs_rejoin()),
                    server: c.and_then(|c| c.server_name()),
                    person: c.and_then(|c| c.person_name()),
                    device: c.and_then(|c| c.device_name()),
                    home: c.and_then(|c| c.home()),
                    away: c.and_then(|c| c.away()),
                    encrypted: match c {
                        Some(c) if c.needs_rejoin() => plenty_ui::settings::Encrypted::Rejoin,
                        Some(c) if c.is_key_checked() => plenty_ui::settings::Encrypted::Yes,
                        Some(c) if c.is_encrypted() => plenty_ui::settings::Encrypted::Unchecked,
                        _ => plenty_ui::settings::Encrypted::No,
                    },
                    last_sync: t.state.own.last_sync,
                    now: phone.now(),
                    last_problem: t.state.own.last_problem.clone(),
                    sync_now: st.sync_now.clone(),
                    waiting_for: None,
                    every: t.state.own.sync_minutes,
                    kinds: files_logic::pages::kinds(&t),
                    stays_here: Vec::new(),
                    welcome_back: welcome,
                },
            ))
        }
        _ => None,
    }
}

pub(crate) fn show_settings(win: &FilesWindow, st: &Ui, phone: &dyn AppPhone) {
    let _ = st.region(phone);
    let cx = st.ctx(phone);
    let (page, ic) = {
        let s = st.t().state.shared.clone();
        let own = |id: &str| own_page(st, phone, id);
        (
            st.nav.page(&s, &cx, &own),
            st.nav.header_icon(&s, &cx, &own),
        )
    };
    win.set_settings_title(page.title.clone().into());
    win.set_settings_header(
        if st.nav.query.trim().is_empty() {
            if st.nav.stack.is_empty() {
                "Files".to_string()
            } else {
                page.title.clone()
            }
        } else {
            String::new()
        }
        .into(),
    );
    win.set_settings_line(page.description.clone().into());
    let (img, has, is_app) = settings_header_icon(&ic, APP_ICON);
    win.set_settings_header_icon(img);
    win.set_settings_has_header_icon(has);
    win.set_settings_header_is_app(is_app);
    win.set_settings_sections(settings_sections(&page));
}

pub(crate) fn show_bin(win: &FilesWindow, st: &Ui, phone: &dyn AppPhone) {
    let now = phone.now();
    let r = st.region(phone);
    let offset = files_logic::phone::tz(phone)
        .to_offset(jiff::Timestamp::from_millisecond(now).unwrap_or(jiff::Timestamp::UNIX_EPOCH))
        .seconds()
        / 60;
    let t = st.t();
    let items: Vec<BinItem> = t
        .bin()
        .iter()
        .map(|b| BinItem {
            title: b.title.clone().into(),
            line: plenty_ui::bin::line(
                b.at,
                now,
                i64::from(offset),
                &r.date_format(),
                r.use_24_hour(),
            )
            .into(),
        })
        .collect();
    win.set_bin_items(ModelRc::new(VecModel::from(items)));
    let bw = plenty_ui::bin::words();
    win.set_bin_title(bw.title.into());
    win.set_bin_explain(bw.explain.into());
    win.set_bin_nothing(bw.nothing.into());
    win.set_bin_empty_label(bw.empty.into());
    win.set_bin_restore(bw.restore.into());
    win.set_bin_use(t.state.shared.use_bin);
    win.set_bin_use_label(bw.use_label.into());
    win.set_bin_use_info(bw.use_info.into());
    win.set_bin_export_label(bw.export.into());
}

pub(crate) fn apply_look(win: &FilesWindow, st: &Ui) {
    let t = st.t();
    let c = &t.state.shared.choices;
    apply_theme(win, c, true, BAR, ACCENT);
    win.set_long_messages(c.long_messages);
    win.set_tab_labels(c.tab_labels == 0);
    win.set_back_twice(t.on(files::settings::PRESS_BACK_TWICE));
}

fn set_value(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    key: &str,
    v: &Value,
    row: Option<&Row>,
) {
    if row.and_then(Row::sends_kind).is_some() {
        let mut t = st.t();
        let on = matches!(v, Value::Bool(true));
        t.state.own.send_settings = on;
        if on {
            t.state.own.dirty = true;
        }
        let _ = t.save_state();
        phone.run_job(jobs::SYNC, true);
        return;
    }
    {
        let mut t = st.t();
        let mut done = true;
        match (key, v) {
            ("sync_minutes", Value::Int(m)) => {
                t.state.own.sync_minutes = *m;
                phone.every(jobs::SYNC, *m);
            }
            ("unlock_timeout_duration_ms", Value::Int(ms)) => t.state.lock.after_ms = (*ms).max(0),
            _ => done = false,
        }
        if done {
            let _ = t.save_state();
            return;
        }
    }
    if key == files::settings::ENABLE_ROOT_ACCESS
        && matches!(v, Value::Bool(true))
        && !phone.rooted()
    {
        say(win, Some(w("rooted_device_only")));
        return;
    }
    let mine = {
        let mut t = st.t();
        files_logic::pages::set(&mut t, key, v)
    };
    if mine {
        apply_look(win, st);
        phone.run_job(jobs::SYNC, true);
        return;
    }
    let changed = {
        let mut t = st.t();
        let c = t.state.shared.set(key, v);
        if c && key == "plenty_secure_screen" {
            t.state.shared.screenshots_asked = true;
        }
        if c {
            t.state.own.dirty = true;
            let _ = t.save_state();
        }
        c
    };
    if changed {
        if key == "plenty_secure_screen" {
            phone.secure_screen(st.t().state.shared.hide_screens);
        }
        if key == "plenty_offline"
            || key == "plenty_proxy"
            || key.starts_with("plenty_share")
            || key == "plenty_plain_names"
        {
            let problem = apply_outside(&st.t().state.shared);
            if problem.is_some() {
                say(win, problem);
            }
        }
        apply_look(win, st);
    }
}

thread_local! {
    static FILE_IN: RefCell<Vec<Picked>> = const { RefCell::new(Vec::new()) };
}

/// Hands a picked file to the screen (from a picker's thread).
pub(crate) fn hand_in(win: &slint::Weak<FilesWindow>, tag: &str, got: Vec<Picked>) {
    let w3 = win.clone();
    let tag = tag.to_string();
    let _ = slint::invoke_from_event_loop(move || {
        if let Some(win) = w3.upgrade() {
            FILE_IN.with(|f| *f.borrow_mut() = got);
            win.invoke_file_in(tag.into());
        }
    });
}

/// What [`hand_in`] handed.
pub(crate) fn taken_in() -> Vec<Picked> {
    FILE_IN.with(|f| std::mem::take(&mut *f.borrow_mut()))
}

type Life = RefCell<Option<Box<dyn Fn(bool)>>>;

// ---------------------------------------------------------------- Plenty Connect

fn show_join(
    win: &FilesWindow,
    link: &plenty_sync::link::JoinLink,
    person: Option<&str>,
    state: &plenty_ui::join::State,
) {
    let v = plenty_ui::join::view(
        link.home.as_deref(),
        link.away.as_deref(),
        link.fingerprint.is_some(),
        person,
        state,
    );
    win.set_j_bar(w("plenty_connect").into());
    win.set_j_title(v.title.into());
    win.set_j_house(v.house.into());
    win.set_j_text(v.text.into());
    win.set_j_home_label(v.home.0.into());
    win.set_j_home(v.home.1.into());
    win.set_j_away_label(v.away.0.into());
    win.set_j_away(v.away.1.into());
    win.set_j_checked(v.checked_line.into());
    win.set_j_hint(v.name_hint.into());
    win.set_j_note(v.name_note.into());
    win.set_j_locked(v.locked_name.is_some());
    if let Some(n) = v.locked_name {
        win.set_j_name(n.into());
    }
    win.set_j_show_name(v.show_name);
    win.set_j_button(v.button.into());
    win.set_j_enabled(v.enabled);
    win.set_j_busy(matches!(
        state,
        plenty_ui::join::State::Joining | plenty_ui::join::State::Checking
    ));
    win.set_j_status(v.status.into());
}

fn start_join(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, text: &str) {
    let Some(link) = plenty_sync::link::JoinLink::parse(text.trim()) else {
        say(win, Some(w("plenty_connect_bad_link")));
        return;
    };
    st.join_link = Some(link.clone());
    show_join(win, &link, None, &plenty_ui::join::State::Checking);
    win.set_screen(7);
    let Some(c) = phone.client() else { return };
    let weak = win.as_weak();
    std::thread::spawn(move || {
        let preview = c.preview(&link).ok().flatten();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let person = preview.as_ref().and_then(|v| v.person.clone());
                show_join(
                    &win,
                    &link,
                    person.as_deref(),
                    &plenty_ui::join::State::Ready {
                        house: preview.map(|v| v.house),
                    },
                );
            }
        });
    });
}

fn join(
    win: &FilesWindow,
    phone: &dyn AppPhone,
    link: plenty_sync::link::JoinLink,
    name: Option<String>,
    first_open: bool,
) {
    let Some(c) = phone.client() else {
        say(win, Some(w("plenty_move_failed")));
        return;
    };
    let device = phone.device_name();
    let weak = win.as_weak();
    let shown_link = link.clone();
    std::thread::spawn(move || {
        let result = c
            .join(&link, &device, name.as_deref())
            .and_then(|_| c.hello())
            .map(|_| c.server_name().unwrap_or_default())
            .map_err(|e| e.message);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(win) = weak.upgrade() {
                let state = match result {
                    Ok(house) => {
                        win.invoke_synced();
                        plenty_ui::join::State::Joined { house }
                    }
                    Err(e) => plenty_ui::join::State::Failed(e),
                };
                if first_open {
                    win.set_screen(7);
                }
                show_join(&win, &shown_link, None, &state);
            }
        });
    });
}

// ---------------------------------------------------------------- start

/// Wires a callback with the window, the screen's state and the phone.
macro_rules! on {
    ($win:ident, $st:ident, $phone:ident, $set:ident, || $body:block) => {
        on!($win, $st, $phone, $set, | | $body)
    };
    ($win:ident, $st:ident, $phone:ident, $set:ident, |$($arg:pat_param),*| $body:block) => {{
        let w2 = $win.as_weak();
        let $st = $st.clone();
        let $phone = $phone.clone();
        $win.$set(move |$($arg),*| {
            let Some($win) = w2.upgrade() else { return };
            let _ = (&$win, &$st, &$phone);
            $body
        });
    }};
}
pub(crate) use on;

/// The screen's state, or nothing when it's already borrowed (a callback within a callback: never crash).
macro_rules! take {
    ($st:ident) => {
        match $st.try_borrow_mut() {
            Ok(s) => s,
            Err(_) => return,
        }
    };
}
pub(crate) use take;

thread_local! {
    static LIFE: Life = const { RefCell::new(None) };
}

/// Android's start and stop.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub(crate) fn lifecycle(back: bool) {
    LIFE.with(|l| {
        if let Ok(l) = l.try_borrow() {
            if let Some(f) = l.as_ref() {
                f(back);
            }
        }
    });
}

/// Where the app opens: Settings (Android's app-settings button).
pub const SETTINGS_PLACE: &str = "settings";
/// A plentyconnect://join link.
pub const JOIN_PLACE: &str = "join_link:";
/// A folder (a home-screen shortcut, 0.20.4's `plenty_files_open_path`).
pub const FOLDER_PLACE: &str = "path:";
/// A file handed to open (VIEW).
pub const OPEN_PLACE: &str = "open:";
/// Opened by another app to choose files for it (Plenty Core's reply).
pub const REPLY_PLACE: &str = "reply";
/// Files shared into Files (Share from another app), copied into the cache: their paths, a line each.
pub const SEND_PLACE: &str = "send:";
/// The safe folder (0.20.4's `plenty_files_open_safe`).
pub const SAFE_PLACE: &str = "safe";

fn open_at(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, place: &str) {
    match place {
        "browse" | "0" => to_tabs(win, st, phone, 0),
        "clean" | "1" => to_tabs(win, st, phone, 1),
        "scan" | "2" => to_tabs(win, st, phone, 2),
        "share" | "3" => to_tabs(win, st, phone, 3),
        SAFE_PLACE => {
            to_tabs(win, st, phone, 0);
            screens::open_safe(win, st, phone);
        }
        SETTINGS_PLACE => {
            st.nav = Nav::default();
            push(st, Place::Settings);
            show_settings(win, st, phone);
            win.set_screen(1);
        }
        _ => {
            if let Some(path) = place.strip_prefix(FOLDER_PLACE) {
                to_tabs(win, st, phone, 0);
                screens::open_folder(win, st, phone, path);
            } else if let Some(path) = place.strip_prefix(OPEN_PLACE) {
                screens::open_file(win, st, phone, path);
            } else if place == REPLY_PLACE {
                if let Some(asked) = phone.asked() {
                    to_tabs(win, st, phone, 0);
                    more::start_reply(win, st, phone, asked);
                }
            } else if let Some(list) = place.strip_prefix(SEND_PLACE) {
                st.m.incoming = list
                    .lines()
                    .map(str::to_string)
                    .filter(|l| !l.is_empty())
                    .collect();
                to_tabs(win, st, phone, 0);
                more::show_incoming(win, st);
            }
        }
    }
}

/// Starts the screens: the takeover, first open or Browse, the jobs, App lock.
pub fn run(win: &FilesWindow, phone: Rc<dyn AppPhone>, opened_at: Option<String>) {
    phone.log("start");
    let _ = ZONE.set(phone.zone());
    let k = kept::kept(phone.as_ref());
    let st = Rc::new(RefCell::new(Ui {
        genuine: phone.genuine(),
        k: k.clone(),
        nav: Nav::default(),
        places: Vec::new(),
        here: Place::Tabs,
        d: screens::FolderState::default(),
        found: Vec::new(),
        cats: Arc::new(Mutex::new(None)),
        clean: Arc::new(Mutex::new(None)),
        looking: Arc::new(std::sync::atomic::AtomicBool::new(false)),
        review: None,
        page_rows: Vec::new(),
        form: None,
        editor: None,
        undo: None,
        choosing: None,
        confirming: None,
        text_for: String::new(),
        menu_for: String::new(),
        menu_values: Vec::new(),
        country: phone.country(),
        ss_back: 0,
        join_link: None,
        sync_now: SyncNow::Idle,
        welcome: None,
        first_day: std::cell::Cell::new(None),
        safe_open_at: None,
        away_since: None,
        back_at: 0,
        access_later: false,
        m: more::More::default(),
        t3: third::Third::default(),
    }));
    // offline mode, the proxy, What this app sent and the sharing switches, from the start
    let _ = apply_outside(&st.borrow().t().state.shared);
    {
        let mut t = kept::lock(&k);
        files_logic::fsops::sweep(&mut t, phone.as_ref(), phone.now(), false);
    }
    let first = !kept::lock(&k).state.welcomed;
    {
        let s = st.borrow();
        apply_look(win, &s);
        if Ui::joined(phone.as_ref()) {
            phone.every(jobs::SYNC, s.t().state.own.sync_minutes);
            phone.run_job(jobs::SYNC, true);
        }
    }
    words(win);
    phone.watch_screenshots();
    if st.borrow().t().state.shared.hide_screens {
        phone.secure_screen(true);
    }
    welcome_words(win);
    if first {
        let here = phone.joined_here().filter(|_| !Ui::joined(phone.as_ref()));
        if let Some((pkg, status)) = here {
            let jh = plenty_ui::first_open::JoinedHere {
                app: phone
                    .app_label(&pkg)
                    .unwrap_or_else(|| "Plenty Connect".into()),
                house: status.house.clone().unwrap_or_default(),
                person: status.person.clone(),
            };
            let syncs = vec!["Settings and saved clouds".to_string()];
            let uc = plenty_ui::first_open::use_connect(&jh, "Files", &syncs);
            win.set_fo_title(uc.title.into());
            win.set_fo_body(uc.body.into());
            win.set_fo_tagline(uc.tagline.into());
            win.set_fo_main(uc.main.into());
            win.set_fo_second(uc.second.into());
            win.set_fo_card_title(uc.card_title.into());
            win.set_fo_card_lines(strings(uc.card_lines));
            st.borrow_mut().welcome = Some((pkg, status));
            win.set_screen(8);
        } else {
            win.set_screen(2);
        }
    } else {
        let mut s = st.borrow_mut();
        to_tabs(win, &mut s, phone.as_ref(), 0);
    }
    wire(win, &st, &phone);
    third::set_screen(win, &st, &phone);
    othersync::schedule(phone.as_ref(), st.borrow().t().state.own.sync_minutes);
    more::start(&st.borrow(), phone.as_ref());
    handle_opened(
        win,
        &mut st.borrow_mut(),
        phone.as_ref(),
        opened_at.as_deref(),
        first,
    );
    let lock = st.borrow().t().state.lock.clone();
    if lock.locks(now_ms()) {
        open_lock(win, plenty_ui::lock::Purpose::Open, &lock);
    }
}

fn welcome_words(win: &FilesWindow) {
    let fo = plenty_ui::first_open::one_screen_join(
        "Plenty Files",
        "Your files stay on this phone and in the clouds you add. Nothing goes anywhere you didn't send it, and there are no ads or tracking.",
    );
    win.set_fo_title(fo.title.into());
    win.set_fo_body(fo.body.into());
    win.set_fo_tagline(SharedString::new());
    win.set_fo_main(fo.main.into());
    win.set_fo_second(fo.second.into());
    win.set_fo_third(fo.third.into());
    win.set_fo_link(fo.link.into());
}

fn handle_opened(
    win: &FilesWindow,
    st: &mut Ui,
    phone: &dyn AppPhone,
    opened_at: Option<&str>,
    first: bool,
) {
    if let Some(link) = opened_at.and_then(|p| p.strip_prefix(JOIN_PLACE)) {
        start_join(win, st, phone, link);
    } else if !first {
        if let Some(place) = opened_at {
            open_at(win, st, phone, place);
        }
    }
}

fn opened_again(win: &FilesWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    let Some(opened) = phone.new_opening() else {
        return;
    };
    let Ok(mut s) = st.try_borrow_mut() else {
        return;
    };
    let first = !s.t().state.welcomed;
    handle_opened(win, &mut s, phone.as_ref(), opened.as_deref(), first);
}

fn words(win: &FilesWindow) {
    win.set_w_settings("Settings".into());
    win.set_w_more("More options".into());
    win.set_w_back(w("plenty_core_back").into());
    win.set_w_use(w("plenty_sync_offer_use").into());
    let (save_title, save, _, dont) = plenty_ui::form::save_changes();
    win.set_w_save_title(save_title.into());
    win.set_w_save(save.into());
    win.set_w_dont_save(dont.into());
    win.set_w_cancel(w("cancel").into());
    win.set_w_sort(w("f_sort").into());
    win.set_w_view(w("f_view").into());
    win.set_w_new(w("f_new").into());
    win.set_w_bin(w("f_move_to_bin").into());
    win.set_w_eject(w("fn_eject").into());
    win.set_confirm_cancel(w("cancel").into());
    win.set_qr_done(w("plenty_done").into());
    win.set_ss_title(w("plenty_core_screenshots_blocked_title").into());
    win.set_ss_body(fill("plenty_core_screenshots_blocked_body", &["Plenty Files"]).into());
    win.set_ss_question(fill("plenty_core_screenshots_allow_title", &["Plenty Files"]).into());
    win.set_ss_question_body(w("plenty_core_screenshots_allow_body").into());
    win.set_ss_allow(w("plenty_core_screenshots_allow").into());
    win.set_ss_keep_off(w("plenty_core_screenshots_keep_off").into());
    let tabs: Vec<Tab> = [
        ("f_tab_clean", "fl-clean"),
        ("f_tab_browse", "fl-folder"),
        ("f_tab_scan", "fl-scan"),
        ("f_tab_share", "fl-share"),
    ]
    .iter()
    .map(|(label, i)| Tab {
        label: w(label).into(),
        icon: icon(i),
        action: false,
    })
    .collect();
    win.set_tabs(ModelRc::new(VecModel::from(tabs)));
    screens::words(win);
}

/// Shows the screen on show again (after a change elsewhere).
pub(crate) fn refresh(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone) {
    match win.get_screen() {
        0 => screens::show_main(win, st, phone),
        3 => screens::show_folder(win, st, phone),
        11 => {
            if let Place::Page(key) = st.here.clone() {
                screens::show_page(win, st, phone, &key);
            }
        }
        1 => show_settings(win, st, phone),
        5 => show_bin(win, st, phone),
        _ => {}
    }
}

fn wire(win: &FilesWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    screens::wire(win, st, phone);
    more::wire(win, st, phone);
    wire_dialogs(win, st, phone);
    wire_settings(win, st, phone);
    wire_start(win, st, phone);
    {
        let w2 = win.as_weak();
        let st2 = st.clone();
        let phone2 = phone.clone();
        kept::on_hooked(Box::new(move || {
            let Some(win) = w2.upgrade() else { return };
            let Ok(mut s) = st2.try_borrow_mut() else {
                return;
            };
            if s.sync_now == SyncNow::Syncing {
                let problem = s.t().state.own.last_problem.clone();
                s.sync_now = match problem {
                    Some(p) => SyncNow::Failed(p),
                    None => SyncNow::Synced,
                };
            }
            if win.get_dialog() == 0 && win.get_menu() == 0 && !win.get_f_asking() {
                refresh(&win, &mut s, phone2.as_ref());
            }
        }));
    }
}

fn wire_dialogs(win: &FilesWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_dialog_back, || {
        if let Ok(mut s) = st.try_borrow_mut() {
            let d = win.get_dialog();
            if d == 5 {
                let was = s.confirming.take();
                win.set_dialog(0);
                if !third::cancelled(&win, &mut s, phone.as_ref(), was.as_deref()) {
                    othersync::cancelled(was.as_deref());
                }
            }
            if d == 9 {
                othersync::code_closed();
            }
            if d == 1 {
                s.choosing = None;
            }
        }
        win.set_dialog(0);
    });
    on!(win, st, phone, on_menu_picked, |i| {
        win.set_menu(0);
        let mut s = take!(st);
        let what = std::mem::take(&mut s.menu_for);
        let values = std::mem::take(&mut s.menu_values);
        let Some(v) = usize::try_from(i).ok().and_then(|i| values.get(i)).cloned() else {
            return;
        };
        screens::menu_picked(&win, &mut s, phone.as_ref(), &what, &v);
    });
    on!(win, st, phone, on_chose, |i| {
        let mut s = take!(st);
        if let Some((what, values)) = s.choosing.take() {
            let Some(v) = usize::try_from(i).ok().and_then(|i| values.get(i)).cloned() else {
                return;
            };
            if !othersync::chose(&win, &mut s, phone.as_ref(), &what, &v) {
                screens::chose(&win, &mut s, phone.as_ref(), &what, &v);
            }
            return;
        }
        let picked = s.nav.chose(usize::try_from(i).ok());
        if let Some((key, v)) = picked {
            set_value(&win, &mut s, phone.as_ref(), &key, &v, None);
            show_settings(&win, &s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_confirmed, || {
        let mut s = take!(st);
        let what = s.confirming.take().unwrap_or_default();
        confirmed(&win, &mut s, phone.as_ref(), &what);
    });
    on!(win, st, phone, on_confirm_cancelled, || {
        let mut s = take!(st);
        let was = s.confirming.take();
        if !third::cancelled(&win, &mut s, phone.as_ref(), was.as_deref()) {
            othersync::cancelled(was.as_deref());
        }
    });
    on!(win, st, phone, on_qr_closed, || {
        othersync::code_closed();
    });
    on!(win, st, phone, on_text_done, |text| {
        let mut s = take!(st);
        let what = std::mem::take(&mut s.text_for);
        text_done(&win, &mut s, phone.as_ref(), &what, &text);
    });
    on!(win, st, phone, on_text_cancelled, || {
        take!(st).text_for.clear();
    });
    on!(win, st, phone, on_so_another_way, || {
        win.set_dialog(0);
    });
    on!(win, st, phone, on_so_closed, || {});
    on!(win, st, phone, on_pw_done, |text| {
        let mut s = take!(st);
        more::password(&win, &mut s, phone.as_ref(), &text);
    });
    on!(win, st, phone, on_pw_cancelled, || {});
    on!(win, st, phone, on_undo, || {
        let mut s = take!(st);
        let Some(list) = s.undo.take() else { return };
        {
            let mut t = s.t();
            for id in &list {
                let _ = files_logic::fsops::restore(&mut t, phone.as_ref(), id);
            }
        }
        win.set_message(SharedString::new());
        refresh(&win, &mut s, phone.as_ref());
    });
}

fn text_done(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str, text: &str) {
    win.set_dialog(0);
    if what == "join" {
        start_join(win, st, phone, text);
        return;
    }
    if third::text_done(win, st, phone, what, text) || more::text_done(win, st, phone, what, text) {
        return;
    }
    screens::text_done(win, st, phone, what, text);
}

fn confirmed(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, what: &str) {
    if third::confirmed(win, st, phone, what)
        || othersync::confirmed(win, st, phone, what)
        || more::confirmed(win, st, phone, what)
        || screens::confirmed(win, st, phone, what)
    {
        return;
    }
    match what {
        "leave" | "leave_all" => {
            let Some(c) = phone.client() else { return };
            let all = what == "leave_all";
            let k = st.k.clone();
            let weak = win.as_weak();
            std::thread::spawn(move || {
                let r = c.leave(all).map_err(|e| e.message);
                if r.is_ok() {
                    let mut t = kept::lock(&k);
                    files_logic::connect::left(&mut t);
                }
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(win) = weak.upgrade() {
                        win.set_message(
                            r.map(|_| w("plenty_connect_left_keep"))
                                .unwrap_or_else(|e| e)
                                .into(),
                        );
                        win.invoke_tick();
                    }
                });
            });
            phone.every(jobs::SYNC, 0);
        }
        "bin_off" => {
            let mut t = st.t();
            t.state.shared.use_bin = false;
            let _ = t.save_state();
            drop(t);
            show_bin(win, st, phone);
        }
        "empty_bin" => {
            {
                let mut t = st.t();
                files_logic::fsops::sweep(&mut t, phone, phone.now(), true);
            }
            show_bin(win, st, phone);
        }
        "" => {}
        other => {
            let app = st.ctx(phone).app;
            if let Some(d) = plenty_ui::actions::action(other, &app, &phone.android()) {
                do_action(win, st, phone, d);
            }
        }
    }
}

fn do_action(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, d: plenty_ui::actions::Do) {
    use plenty_ui::actions::{Do, System};
    match d {
        Do::Open(url) => phone.open_link(&url),
        Do::Copy(text) => {
            phone.copy(&text);
            say(win, Some(w("plenty_crash_copied")));
        }
        Do::System(s) => phone.open_system(match s {
            System::Accessibility => "accessibility",
            System::Notifications => "notifications",
            System::AppDetails => "app",
        }),
        Do::Confirm {
            title,
            body,
            button,
            danger,
            then,
        } => {
            confirm(win, st, &then, &title, &body, &button, &w("cancel"), danger);
        }
        Do::ResetSettings => {
            {
                let mut t = st.t();
                t.state
                    .settings
                    .retain(|k, _| files::settings::is_this_phone_only(k));
                t.state.shared = plenty_ui::shared::Shared::default();
                t.state.own.dirty = true;
                let _ = t.save_state();
            }
            apply_look(win, st);
            phone.secure_screen(st.t().state.shared.hide_screens);
            show_settings(win, st, phone);
        }
    }
}

fn settings_action(win: &FilesWindow, st: &mut Ui, phone: &dyn AppPhone, id: &str) {
    if id == plenty_ui::privacy::CLEAR_SENT {
        clear_sent();
        return;
    }
    if othersync::action(win, st, phone, id)
        || more::settings_action(win, st, phone, id)
        || screens::settings_action(win, st, phone, id)
    {
        return;
    }
    match id {
        "scan" | "connect_scan" => {
            let w3 = win.as_weak();
            phone.scan_code(
                &w("plenty_scan_join_prompt"),
                Box::new(move |code| {
                    let Some(code) = code else { return };
                    let _ = slint::invoke_from_event_loop(move || {
                        if let Some(win) = w3.upgrade() {
                            win.invoke_file_in(format!("join:{code}").into());
                        }
                    });
                }),
            );
        }
        "paste" => ask_text(
            win,
            st,
            "join",
            &w("plenty_connect_paste"),
            "",
            &w("plenty_connect_paste"),
            "",
            &w("plenty_sync_offer_use"),
        ),
        "connect_this" => {
            if let Some((pkg, _)) = st.welcome.clone() {
                match phone.code_from(&pkg) {
                    Ok(link) => join(win, phone, link, None, false),
                    Err(e) => say(win, Some(e)),
                }
            }
        }
        "sync_now" => {
            st.sync_now = SyncNow::Syncing;
            phone.run_job(jobs::SYNC, true);
        }
        "leave" => confirm(
            win,
            st,
            "leave",
            &w("plenty_connect_leave"),
            &w("plenty_connect_leave_one_confirm").replace("%1$s", &w("plenty_connect")),
            &w("plenty_connect_leave"),
            &w("cancel"),
            true,
        ),
        "leave_all" => confirm(
            win,
            st,
            "leave_all",
            &w("plenty_connect_leave_all"),
            &w("plenty_connect_leave_all_info"),
            &w("plenty_connect_leave_all"),
            &w("cancel"),
            true,
        ),
        "whats_stored" => {
            let body = files_logic::data::whats_stored(&st.t());
            confirm(
                win,
                st,
                "",
                &w("plenty_whats_stored"),
                &body,
                &w("ok"),
                "",
                false,
            );
        }
        "notifications" => {
            if phone.allowed("notifications") {
                phone.open_system("notifications");
            } else {
                phone.ask("notifications");
            }
        }
        "camera" => {
            if phone.allowed("camera") {
                phone.open_system("app");
            } else {
                phone.ask("camera");
            }
        }
        "all_files" => phone.ask_all_files(),
        "android_permissions" => phone.open_system("app"),
        "app_lock" => {
            let lock = st.t().state.lock.clone();
            let purpose = if lock.on {
                plenty_ui::lock::Purpose::TurnOff
            } else {
                plenty_ui::lock::Purpose::TurnOn
            };
            open_lock(win, purpose, &lock);
        }
        "bin" => {
            push(st, Place::Bin);
            show_bin(win, st, phone);
            win.set_screen(5);
        }
        other => {
            let app = st.ctx(phone).app;
            if let Some(d) = plenty_ui::actions::action(other, &app, &phone.android()) {
                do_action(win, st, phone, d);
            }
        }
    }
}

fn row_at(s: &Ui, phone: &dyn AppPhone, sec: i32, r: i32) -> Option<Row> {
    let cx = s.ctx(phone);
    let sh = s.t().state.shared.clone();
    s.nav.row(
        &sh,
        &cx,
        &|id| own_page(s, phone, id),
        usize::try_from(sec).unwrap_or(usize::MAX),
        usize::try_from(r).unwrap_or(usize::MAX),
    )
}

fn wire_settings(win: &FilesWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_open_settings, || {
        let mut s = take!(st);
        s.nav = Nav::default();
        push(&mut s, Place::Settings);
        show_settings(&win, &s, phone.as_ref());
        win.set_screen(1);
    });
    on!(win, st, phone, on_settings_back, || {
        let mut s = take!(st);
        if s.nav.back() {
            show_settings(&win, &s, phone.as_ref());
        } else {
            go_back(&win, &mut s, phone.as_ref());
        }
    });
    on!(win, st, phone, on_settings_searched, |q| {
        let mut s = take!(st);
        s.nav.query = q.to_string();
        show_settings(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_settings_toggled, |sec, r, _on| {
        let mut s = take!(st);
        if let Some(row) = row_at(&s, phone.as_ref(), sec, r) {
            if let Tapped::Set(k, v) = s.nav.tap(&row) {
                set_value(&win, &mut s, phone.as_ref(), &k, &v, Some(&row));
            }
        }
        show_settings(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_settings_tapped, |sec, r| {
        let mut s = take!(st);
        let Some(row) = row_at(&s, phone.as_ref(), sec, r) else {
            return;
        };
        match s.nav.tap(&row) {
            Tapped::Opened => {
                let privacy = s.nav.stack.last().map(String::as_str) == Some(ids::PRIVACY);
                if privacy
                    && s.t().state.shared.ask_about_screenshots()
                    && !phone.can_notice_screenshots()
                {
                    s.ss_back = 1;
                    win.set_screen(9);
                }
            }
            Tapped::Choose {
                title,
                options,
                chosen,
            } => {
                win.set_choice_title(title.into());
                win.set_choice_index(chosen as i32);
                win.set_choice_options(strings(options));
                win.set_dialog(1);
            }
            Tapped::Set(k, v) => set_value(&win, &mut s, phone.as_ref(), &k, &v, Some(&row)),
            Tapped::Action(id) => {
                let r = usize::try_from(r).unwrap_or(usize::MAX);
                if !othersync::row_action(&win, &mut s, phone.as_ref(), &id, r) {
                    settings_action(&win, &mut s, phone.as_ref(), &id);
                }
            }
            Tapped::Colour => {
                if let Row::Colour {
                    title,
                    key,
                    palette,
                    chosen,
                    ..
                } = row.base().clone()
                {
                    open_colour(&win, &title, key, &palette, chosen);
                }
            }
            // Transfer between devices' buttons and What's stored (Plenty Core 0.32.0): Files' answers
            Tapped::Move(m) => settings_action(&win, &mut s, phone.as_ref(), m.id()),
            // Help and About's links (Plenty Software, Help, the privacy policy)
            Tapped::Open(url) => phone.open_link(&url),
            Tapped::Nothing => {}
        }
        if win.get_screen() == 1 {
            show_settings(&win, &s, phone.as_ref());
        }
    });
    {
        let w2 = win.as_weak();
        let st2 = st.clone();
        let phone2 = phone.clone();
        wire_colour(win, move |key, c| {
            if let Some(win) = w2.upgrade() {
                let Ok(mut s) = st2.try_borrow_mut() else {
                    return;
                };
                set_value(
                    &win,
                    &mut s,
                    phone2.as_ref(),
                    key,
                    &Value::Int(i64::from(c)),
                    None,
                );
                show_settings(&win, &s, phone2.as_ref());
            }
        });
    }
    on!(win, st, phone, on_bin_restored, |i| {
        let s = take!(st);
        let id = s
            .t()
            .bin()
            .get(usize::try_from(i).unwrap_or(usize::MAX))
            .map(|b| b.id.clone());
        if let Some(id) = id {
            let r = {
                let mut t = s.t();
                files_logic::fsops::restore(&mut t, phone.as_ref(), &id)
            };
            if r.is_err() {
                say(&win, Some(w("plenty_bin_restore_failed")));
            }
        }
        show_bin(&win, &s, phone.as_ref());
    });
    on!(win, st, phone, on_bin_emptied, || {
        let mut s = take!(st);
        confirm(
            &win,
            &mut s,
            "empty_bin",
            &w("plenty_bin_empty"),
            &w("plenty_bin_empty_sure"),
            &w("plenty_bin_empty"),
            &w("cancel"),
            true,
        );
    });
    on!(win, st, phone, on_bin_use_toggled, |on| {
        let mut s = take!(st);
        if on {
            let mut t = s.t();
            t.state.shared.use_bin = true;
            let _ = t.save_state();
            drop(t);
            show_bin(&win, &s, phone.as_ref());
        } else {
            let (title, body, button, cancel) = plenty_ui::bin::turn_off();
            confirm(
                &win, &mut s, "bin_off", &title, &body, &button, &cancel, true,
            );
            win.set_bin_use(true);
        }
    });
    on!(win, st, phone, on_bin_export, || {
        let s = take!(st);
        let text = serde_json::Value::Array(
            s.t()
                .bin()
                .iter()
                .map(|b| serde_json::json!({"id": b.id, "title": b.title, "from": b.held.from, "at": b.at}))
                .collect(),
        )
        .to_string();
        phone.save_file(
            "plenty-files-bin.json",
            "application/json",
            text.into_bytes(),
            Box::new(|_| {}),
        );
    });
    on!(win, st, phone, on_file_in, |tag| {
        let mut s = take!(st);
        let tag = tag.to_string();
        if let Some(code) = tag.strip_prefix("join:") {
            start_join(&win, &mut s, phone.as_ref(), code);
            return;
        }
        screens::file_in(&win, &mut s, phone.as_ref(), &tag);
    });
}

fn wire_start(win: &FilesWindow, st: &Rc<RefCell<Ui>>, phone: &Rc<dyn AppPhone>) {
    on!(win, st, phone, on_fo_start, || {
        let mut s = take!(st);
        {
            let mut t = s.t();
            t.state.welcomed = true;
            let _ = t.save_state();
        }
        to_tabs(&win, &mut s, phone.as_ref(), 0);
    });
    on!(win, st, phone, on_fo_backup, || {
        let w3 = win.as_weak();
        phone.pick_file(
            "*/*",
            Box::new(move |got| {
                if let Some(got) = got {
                    hand_in(&w3, "first:", vec![got]);
                }
            }),
        );
    });
    on!(win, st, phone, on_fo_join, || {
        let mut s = take!(st);
        settings_action(&win, &mut s, phone.as_ref(), "scan");
    });
    on!(win, st, phone, on_fo_link_pressed, || {
        phone.open_link(plenty_ui::first_open::PRIVACY_URL);
    });
    on!(win, st, phone, on_uc_yes, || {
        let mut s = take!(st);
        let Some((pkg, _)) = s.welcome.clone() else {
            return;
        };
        match phone.code_from(&pkg) {
            Ok(link) => {
                s.join_link = Some(link.clone());
                join(&win, phone.as_ref(), link, None, true);
            }
            Err(e) => {
                say(&win, Some(e));
                welcome_words(&win);
                win.set_screen(2);
            }
        }
    });
    on!(win, st, phone, on_uc_no, || {
        welcome_words(&win);
        win.set_screen(2);
    });
    on!(win, st, phone, on_join_back, || {
        let mut s = take!(st);
        let welcomed = s.t().state.welcomed;
        if welcomed {
            s.nav = Nav::default();
            s.nav.open(ids::CONNECT);
            show_settings(&win, &s, phone.as_ref());
            win.set_screen(1);
        } else {
            win.set_screen(2);
        }
    });
    on!(win, st, phone, on_join_pressed, || {
        let mut s = take!(st);
        let Some(link) = s.join_link.clone() else {
            return;
        };
        if win.get_j_button() == plenty_ui::words::word("plenty_got_it") {
            let welcomed = s.t().state.welcomed;
            if welcomed {
                s.nav = Nav::default();
                s.nav.open(ids::CONNECT);
                show_settings(&win, &s, phone.as_ref());
                win.set_screen(1);
            } else {
                {
                    let mut t = s.t();
                    t.state.welcomed = true;
                    let _ = t.save_state();
                }
                to_tabs(&win, &mut s, phone.as_ref(), 0);
            }
            return;
        }
        let name = win.get_j_name().trim().to_string();
        let given = if win.get_j_locked() || name.is_empty() {
            None
        } else {
            Some(name)
        };
        show_join(&win, &link, None, &plenty_ui::join::State::Joining);
        join(&win, phone.as_ref(), link, given, false);
    });
    on!(win, st, phone, on_synced, || {
        let s = take!(st);
        let m = s.t().state.own.sync_minutes;
        phone.every(jobs::SYNC, m);
        phone.run_job(jobs::SYNC, true);
    });
    on!(win, st, phone, on_tick, || {
        if let Ok(mut s) = st.try_borrow_mut() {
            if win.get_menu() == 0 && win.get_dialog() == 0 && !win.get_f_asking() {
                refresh(&win, &mut s, phone.as_ref());
            }
        }
    });
    on!(win, st, phone, on_leave_pressed, || {
        let mut s = take!(st);
        // Back once says so and steps aside, so the second press leaves (it took three: the second only cleared
        // the setting's step); after 2.5 seconds Back asks again
        s.back_at = now_ms();
        win.set_back_twice(false);
        say(&win, Some(w("press_back_again")));
        let w3 = win.as_weak();
        let st3 = st.clone();
        slint::Timer::single_shot(std::time::Duration::from_millis(2500), move || {
            let Some(win) = w3.upgrade() else { return };
            let Ok(s) = st3.try_borrow() else { return };
            win.set_back_twice(s.t().on(files::settings::PRESS_BACK_TWICE));
        });
    });
    // App lock
    {
        let st_get = st.clone();
        let st_put = st.clone();
        let w2 = win.as_weak();
        let phone2 = phone.clone();
        let phone3 = phone.clone();
        wire_lock(
            win,
            move || {
                st_get
                    .try_borrow()
                    .map(|s| s.t().state.lock.clone())
                    .unwrap_or_default()
            },
            move |lock, outcome| {
                let Ok(s) = st_put.try_borrow() else { return };
                {
                    let mut t = s.t();
                    t.state.lock = lock;
                    let _ = t.save_state();
                }
                if let Some(win) = w2.upgrade() {
                    if let Some(plenty_ui::lock::Outcome::On(said)) = outcome {
                        win.set_message(said.as_str().into());
                    }
                    if win.get_screen() == 1 {
                        show_settings(&win, &s, phone3.as_ref());
                    }
                }
            },
            move |then| phone2.ask_fingerprint(Box::new(move |a| then(a == 1))),
        );
    }
    {
        let w2 = win.as_weak();
        let st_life = st.clone();
        let phone2 = phone.clone();
        LIFE.with(|l| {
            *l.borrow_mut() = Some(Box::new(move |back| {
                let Some(win) = w2.upgrade() else { return };
                let now = now_ms();
                let Ok(mut s) = st_life.try_borrow_mut() else {
                    return;
                };
                if back {
                    let lock = s.t().state.lock.clone();
                    if !win.get_lock_shown() && lock.locks(now) {
                        open_lock(&win, plenty_ui::lock::Purpose::Open, &lock);
                        return;
                    }
                    screens::came_back(&win, &mut s, phone2.as_ref(), now);
                    if win.get_dialog() == 0 && win.get_menu() == 0 && !win.get_f_asking() {
                        refresh(&win, &mut s, phone2.as_ref());
                    }
                    drop(s);
                    opened_again(&win, &st_life, &phone2);
                } else {
                    s.away_since = Some(now);
                    if !win.get_lock_shown() {
                        let mut t = s.t();
                        t.state.lock.left(now);
                        let _ = t.save_state();
                    }
                }
            }));
        });
    }
    on!(win, st, phone, on_check_screenshot, || {
        let Ok(s) = st.try_borrow() else { return };
        let ask = s.t().state.shared.ask_about_screenshots();
        drop(s);
        if !ask || !phone.screenshot_tried() {
            return;
        }
        if let Ok(mut s) = st.try_borrow_mut() {
            s.ss_back = win.get_screen();
        }
        win.set_screen(9);
    });
    for allow in [true, false] {
        let w2 = win.as_weak();
        let st = st.clone();
        let phone = phone.clone();
        let answer = move || {
            let Some(win) = w2.upgrade() else { return };
            let Ok(s) = st.try_borrow() else { return };
            let hide = {
                let mut t = s.t();
                t.state.shared.answer_screenshots(allow);
                let _ = t.save_state();
                t.state.shared.hide_screens
            };
            phone.secure_screen(hide);
            win.set_screen(s.ss_back);
            if s.ss_back == 1 {
                show_settings(&win, &s, phone.as_ref());
            }
        };
        if allow {
            win.on_ss_allowed(answer);
        } else {
            win.on_ss_kept_off(answer);
        }
    }
    on!(win, st, phone, on_screen_back, || {
        let mut s = take!(st);
        go_back(&win, &mut s, phone.as_ref());
    });
}

// ---------------------------------------------------------------- the privacy round

/// What this app sent's list, in the app's files folder (never synced or sent).
const SENT_FILE: &str = "privacy-sent.json";
static SENT_DIR: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
/// Share privately and plain file names, as last set (read where files are shared).
static SHARE_SWITCHES: std::sync::Mutex<(bool, bool)> = std::sync::Mutex::new((true, true));

/// Where What this app sent's list is kept: the app's files folder (from the phone, once).
pub(crate) fn sent_dir(dir: Option<std::path::PathBuf>) {
    if let Some(d) = dir {
        let _ = SENT_DIR.set(d);
    }
}

/// Offline mode and the proxy from the settings, What this app sent's recorder, and the sharing switches: at the
/// start, when they change, and before a background job. A proxy that can't be used is refused and said.
pub(crate) fn apply_outside(shared: &plenty_ui::shared::Shared) -> Option<String> {
    if let Ok(mut s) = SHARE_SWITCHES.lock() {
        *s = (shared.share_privately, shared.plain_names);
    }
    let problem = plenty_sync::outside::set(shared.offline, &shared.proxy)
        .err()
        .map(|e| e.to_string());
    plenty_sync::outside::set_recorder(SENT_DIR.get().map(|d| {
        let p = d.join(SENT_FILE);
        Box::new(move |address: &str| {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
                .unwrap_or(0);
            let _ = plenty_privacy::sent::record_in(&p, address, now);
        }) as Box<dyn Fn(&str) + Send + Sync>
    }));
    problem
}

/// (Share privately, plain file names), as last set.
#[allow(dead_code)]
pub(crate) fn share_switches() -> (bool, bool) {
    SHARE_SWITCHES.lock().map(|s| *s).unwrap_or((true, true))
}

/// What this app sent's Clear this list.
fn clear_sent() {
    if let Some(d) = SENT_DIR.get() {
        let _ = std::fs::remove_file(d.join(SENT_FILE));
    }
}

/// The privacy round's pieces this app turns on (Plenty Core's docs/PRIVACY-ROUND.md), Is this app genuine? and
/// What this app sent: Files goes online for your clouds and Plenty Connect; it shares files.
fn privacy_now(genuine: Option<bool>) -> plenty_ui::privacy::Privacy {
    let sent = SENT_DIR
        .get()
        .map(|d| plenty_privacy::sent::SentLog::load(&d.join(SENT_FILE)).summary())
        .unwrap_or_default()
        .into_iter()
        .map(|x| plenty_ui::privacy::SentLine {
            host: x.host,
            times: x.times,
            last: x.last,
        })
        .collect();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(0))
        .unwrap_or(0);
    let offset = jiff::Timestamp::from_millisecond(now)
        .ok()
        .and_then(|t| {
            zone_name()
                .and_then(|z| jiff::tz::TimeZone::get(&z).ok())
                .map(|tz| t.to_zoned(tz))
        })
        .map(|z| i64::from(z.offset().seconds()) * 1000)
        .unwrap_or(0);
    plenty_ui::privacy::Privacy {
        pieces: plenty_ui::privacy::Pieces {
            offline: true,
            proxy: true,
            sent: true,
            share_privately: true,
            plain_names: true,
            ..Default::default()
        },
        genuine,
        sent,
        now: (now, offset),
    }
}

#[allow(non_snake_case)]
fn zone_name() -> Option<String> {
    None
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests {
    #[test]
    fn every_word_asked_for_is_there() {
        let sources = [
            include_str!("lib.rs"),
            include_str!("screens.rs"),
            include_str!("more.rs"),
            include_str!("../../logic/src/pages.rs"),
        ];
        let mut missing = Vec::new();
        for s in sources {
            for call in ["w(\"", "fill(\"", "word(\""] {
                for (at, _) in s.match_indices(call) {
                    let before = s.get(..at).and_then(|b| b.chars().last());
                    if before.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
                        continue;
                    }
                    let part = s.get(at + call.len()..).unwrap_or("");
                    let key: String = part
                        .chars()
                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                        .collect();
                    let known = plenty_ui::words::has(&key)
                        || files::words::has(&key)
                        || key.starts_with("app_");
                    if !key.is_empty() && !known {
                        missing.push(key);
                    }
                }
            }
        }
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "missing words: {missing:?}");
    }

    #[test]
    fn icons() {
        for n in [
            "fl-folder",
            "fl-pdf",
            "fl-image",
            "fl-video",
            "fl-audio",
            "fl-archive",
            "fl-apps",
            "fl-document",
            "fl-nas",
            "fl-cloud",
            "fl-apps-share",
        ] {
            assert!(super::app_icon(n).is_some(), "{n}");
        }
    }
}
