//! On Android: the app's start, the shell's hooks (background sync, the family door) and the phone's side of
//! [`files_logic::phone::Phone`] and [`crate::AppPhone`], all through Plenty Core's shell.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use files_logic::phone::{jobs, Phone};
use plenty_shell::phone::Phone as ShellPhone;
use plenty_sync::{AppInfo, Client, SystemClock};

use crate::kept;
use crate::{FilesWindow, Picked};

/// The most a picked file may be (a clouds file, an rclone.conf).
const MAX_FILE: u64 = 4 * 1024 * 1024;
/// The most a file handed in to view is copied in whole.
const MAX_HANDED: u64 = 64 * 1024 * 1024;
/// The biggest file the app was built with that's read (the text reader's models).
const MAX_ASSET: usize = 64 * 1024 * 1024;
/// The channel for File arrived (0.20.4 had none of its own; new in 0.21.0).
const NOTE_CHANNEL: &str = "files_arrived";

static CLIENT: OnceLock<Option<Arc<Client>>> = OnceLock::new();

fn now() -> i64 {
    crate::now_ms()
}

fn client(p: &ShellPhone) -> Option<Arc<Client>> {
    CLIENT
        .get_or_init(|| {
            let files = p.files()?;
            let store = Arc::new(plenty_store::Store::open(&files.join("connect")).ok()?);
            if let Some(dir) = files.parent() {
                let left = plenty_store::takeover::read_left(dir, &["plenty_connect"]);
                if let Some(old) = left.prefs.get("plenty_connect") {
                    let old: std::collections::BTreeMap<String, serde_json::Value> =
                        old.iter().map(|(k, v)| (k.clone(), v.plain())).collect();
                    let n = plenty_sync::client::take_over(store.as_ref(), &old).unwrap_or(0);
                    p.log(&format!("connect: took over {n} details"));
                }
            }
            let key = plenty_shell::android::KeystoreKey::for_phone(
                p,
                &plenty_shell::key_alias(files_logic::APP),
            )
            .ok()?;
            let info = AppInfo {
                app: files_logic::APP.into(),
                version: files_logic::VERSION.into(),
                group: plenty_shell::phone::group(p),
                install: plenty_shell::phone::install(p),
            };
            Some(Arc::new(Client::new(
                info,
                Arc::new(plenty_sync::http::UreqHttp::new()),
                Arc::new(key),
                store,
                Arc::new(SystemClock),
            )))
        })
        .clone()
}

struct Android<'a>(&'a ShellPhone);
use Android as Hook;

/// 0.20.4's sealed secrets: `plenty_files_secrets`, sealed by the Keystore key of the same name.
fn sealed(name: &str) -> plenty_shell::secret::Sealed<'_> {
    plenty_shell::secret::Sealed {
        file: files::takeover::SECRETS,
        alias: files::takeover::SECRETS,
        pref: name,
    }
}

fn getrandom_fill(b: &mut [u8]) -> std::io::Result<()> {
    use std::io::Read;
    std::fs::File::open("/dev/urandom")?.read_exact(b)
}

impl Phone for Android<'_> {
    fn now(&self) -> i64 {
        now()
    }
    fn zone(&self) -> String {
        use plenty_sync::calendar_bridge::Zone as _;
        plenty_shell::zone::PhoneZone::new(self.0).id()
    }
    fn seed(&self) -> Vec<u8> {
        let mut b = [0u8; 16];
        let _ = getrandom_fill(&mut b);
        b.to_vec()
    }
    fn app_dir(&self) -> Option<PathBuf> {
        self.0.files().and_then(|f| f.parent().map(PathBuf::from))
    }
    fn places(&self) -> Vec<plenty_shell::storage::Place> {
        plenty_shell::storage::places(self.0)
    }
    fn app_drive_dirs(&self) -> Vec<String> {
        // each drive's Android/data/<package>/files, as getExternalFilesDirs names them
        let Some(pkg) = plenty_shell::phone::package(self.0) else {
            return Vec::new();
        };
        self.places()
            .iter()
            .map(|p| format!("{}/Android/data/{pkg}/files", p.path.trim_end_matches('/')))
            .collect()
    }
    fn all_files(&self) -> bool {
        plenty_shell::storage::all_files_allowed(self.0)
    }
    fn media_changed(&self, paths: &[String]) {
        plenty_shell::storage::scan(self.0, paths);
    }
    fn secret(&self, name: &str) -> Option<String> {
        sealed(name).get(self.0)
    }
    fn keep_secret(&self, name: &str, value: Option<&str>) {
        let _ = sealed(name).set(self.0, value.filter(|v| !v.is_empty()));
    }
    fn run_job(&self, job: &str, network: bool) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(0),
            network,
        );
    }
    fn http(&self) -> Option<Arc<dyn plenty_sync::http::Http>> {
        static HTTP: OnceLock<Arc<dyn plenty_sync::http::Http>> = OnceLock::new();
        Some(
            HTTP.get_or_init(|| Arc::new(plenty_sync::http::UreqHttp::new()))
                .clone(),
        )
    }
    fn log(&self, line: &str) {
        self.0.log(line);
    }
}

fn read_picked(p: &ShellPhone, address: &str) -> Option<Picked> {
    let bytes = plenty_shell::files::read(p, address).ok()?;
    if bytes.len() as u64 > MAX_FILE {
        return None;
    }
    let name = plenty_shell::files::display_name(p, address)
        .unwrap_or_else(|| plenty_shell::inbound::name_from_address(address));
    Some(Picked {
        bytes,
        mime: String::new(),
        name,
    })
}

fn write_shared(p: &ShellPhone, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let path = plenty_shell::files::shared_file(p, name)
        .ok_or_else(|| files_logic::w("plenty_move_failed"))?;
    std::fs::write(&path, bytes).map_err(|_| files_logic::w("plenty_move_failed"))?;
    Ok(path)
}

impl crate::AppPhone for Android<'static> {
    fn join_host(
        &self,
        app: &str,
        joined: Box<dyn Fn() -> bool>,
        join: Box<dyn Fn(plenty_sync::link::JoinLink, bool) -> Result<(), String>>,
        syncs: Vec<String>,
    ) -> Option<Rc<dyn plenty_ui::join_start::Host>> {
        let host = plenty_shell::join::ShellJoin::new(self.0, app, joined, join).with_syncs(syncs);
        Some(Rc::new(host))
    }
    fn genuine(&self) -> Option<bool> {
        plenty_shell::privacy_round::genuine(self.0)
    }
    fn open_link(&self, url: &str) {
        let _ = plenty_shell::files::open_link(self.0, url);
    }
    fn open_system(&self, page: &str) {
        let _ = plenty_shell::files::open_system(self.0, page);
    }
    fn secure_screen(&self, on: bool) {
        let _ = plenty_shell::files::secure_screen(self.0, on);
    }
    fn watch_screenshots(&self) {
        let _ = plenty_shell::files::watch_screenshots(self.0);
    }
    fn screenshot_tried(&self) -> bool {
        plenty_shell::files::screenshot_tried(self.0)
    }
    fn can_notice_screenshots(&self) -> bool {
        plenty_shell::files::can_notice_screenshots(self.0)
    }
    fn first_day(&self, country: Option<&str>) -> Option<i32> {
        plenty_shell::phone::first_day(self.0, country)
    }
    fn phone_24(&self) -> Option<bool> {
        Some(plenty_shell::phone::uses_24_hour(self.0))
    }
    fn android(&self) -> String {
        format!("API {}", plenty_shell::phone::sdk(self.0))
    }
    fn country(&self) -> String {
        plenty_shell::phone::country(self.0).unwrap_or_else(|| "AU".into())
    }
    fn copy(&self, text: &str) {
        let _ = plenty_shell::files::copy_text(self.0, "Plenty Files", text);
    }
    fn share_text(&self, title: &str, words: &str) {
        let _ = plenty_shell::files::share_text(self.0, title, words);
    }
    fn share_files(&self, files: &[(String, String, Vec<u8>)]) -> Result<(), String> {
        let mut paths = Vec::new();
        for (name, mime, bytes) in files {
            paths.push((write_shared(self.0, name, bytes)?, mime.clone()));
        }
        plenty_shell::files::share_files(self.0, &paths, "Plenty Files")
    }
    fn share_paths(&self, paths: &[String], mime: &str) -> bool {
        // Share privately and plain file names: cleaned, plainly named copies go out (the files stay as they are)
        let files: Vec<(std::path::PathBuf, String)> = paths
            .iter()
            .map(|p| (std::path::PathBuf::from(p), mime.to_string()))
            .collect();
        let out: Vec<String> = plenty_shell::privacy_round::prepared(&files)
            .into_iter()
            .map(|(p, _)| p.to_string_lossy().to_string())
            .collect();
        plenty_shell::storage::share(self.0, &out, mime)
    }
    fn open_file(&self, path: &str, mime: &str, choose: bool) -> bool {
        plenty_shell::storage::open(self.0, path, mime, false, choose)
    }
    fn install(&self, path: &str) -> bool {
        plenty_shell::storage::install(self.0, path)
    }
    fn storage_page(&self, page: &str) -> bool {
        plenty_shell::storage::open_page(self.0, page)
    }
    fn ask_all_files(&self) {
        let _ = plenty_shell::storage::ask_all_files(self.0);
    }
    fn save_file(
        &self,
        name: &str,
        mime: &str,
        bytes: Vec<u8>,
        then: Box<dyn FnOnce(bool) + Send>,
    ) {
        let p = self.0;
        let pick = plenty_shell::files::Pick::Create(mime.into(), name.into());
        let _ = plenty_shell::files::pick(p, &pick, move |got| {
            then(
                got.is_some_and(|address| plenty_shell::files::write(p, &address, &bytes).is_ok()),
            );
        });
    }
    fn pick_file(&self, mime: &str, then: Box<dyn FnOnce(Option<Picked>) + Send>) {
        let p = self.0;
        // photos only through Android's photo picker (Plenty Core 0.32.0), never the file picker, whose Recents shows
        // people's own file names (the scanner's From photos)
        let pick = if mime.starts_with("image/") {
            plenty_shell::files::Pick::Image
        } else {
            plenty_shell::files::Pick::Open(mime.into())
        };
        let _ = plenty_shell::files::pick(p, &pick, move |got| {
            then(got.and_then(|address| read_picked(p, &address)));
        });
    }
    fn scan_code(&self, prompt: &str, then: crate::GotText) {
        let _ = plenty_shell::files::pick(
            self.0,
            &plenty_shell::files::Pick::Code(prompt.into()),
            then,
        );
    }
    fn ask_fingerprint(&self, then: Box<dyn FnOnce(i32) + Send>) {
        let title = plenty_ui::words::word("plenty_core_lock_fingerprint").to_string();
        let cancel = plenty_ui::words::word("cancel").to_string();
        let _ = plenty_shell::biometric::ask(self.0, &title, &cancel, move |a| {
            then(match a {
                plenty_shell::biometric::Answer::Yes => 1,
                plenty_shell::biometric::Answer::No => 0,
                plenty_shell::biometric::Answer::NotHere => -1,
            });
        });
    }
    fn unlock(&self, title: &str, then: Box<dyn FnOnce(i32) + Send>) {
        let _ = plenty_shell::biometric::unlock(self.0, title, "", move |a| {
            then(match a {
                plenty_shell::biometric::Unlock::Yes => 1,
                plenty_shell::biometric::Unlock::No => 0,
                plenty_shell::biometric::Unlock::NoLock => -1,
            });
        });
    }
    fn ask(&self, permission: &str) {
        let p = match permission {
            "notifications" => plenty_shell::permission::NOTIFICATIONS,
            "camera" => plenty_shell::permission::CAMERA,
            _ => return,
        };
        let _ = plenty_shell::permission::ask(self.0, &[p]);
    }
    fn allowed(&self, permission: &str) -> bool {
        match permission {
            "notifications" => plenty_shell::notify::allowed(self.0),
            "camera" => plenty_shell::permission::has(self.0, plenty_shell::permission::CAMERA),
            _ => true,
        }
    }
    fn new_opening(&self) -> Option<Option<String>> {
        plenty_shell::widget::took_new_intent(self.0).then(|| opened_place(self.0))
    }
    fn nearby(&self) -> Option<(String, String)> {
        let host = plenty_shell::net::local_address(self.0)?.to_string();
        Some((host, plenty_shell::phone::package(self.0)?))
    }
    fn device_name(&self) -> String {
        plenty_shell::phone::device_name(self.0)
    }
    fn client(&self) -> Option<Arc<Client>> {
        client(self.0)
    }
    fn joined_here(&self) -> Option<(String, plenty_sync::family::Status)> {
        plenty_shell::family::joined_here(self.0)
    }
    fn code_from(&self, package: &str) -> Result<plenty_sync::link::JoinLink, String> {
        let answer = plenty_shell::family::ask(self.0, package, "code", None, None);
        plenty_sync::family::code_from(answer.as_ref())
    }
    fn app_label(&self, package: &str) -> Option<String> {
        plenty_shell::family::app_label(self.0, package)
    }
    fn every(&self, job: &str, minutes: i64) {
        if minutes > 0 {
            let _ = plenty_shell::background::schedule(
                self.0,
                &format!("{job}_every"),
                plenty_shell::background::When::Every(minutes.max(15)),
                job == jobs::SYNC,
            );
        }
    }
    fn pin_folder(&self, path: &str, name: &str) -> bool {
        let s = plenty_shell::shortcut::Shortcut::new(
            path,
            name,
            &format!("{}{path}", crate::FOLDER_PLACE),
        );
        plenty_shell::shortcut::pin(self.0, &s)
    }
    fn asked(&self) -> Option<plenty_shell::reply::Asked> {
        plenty_shell::reply::asked(self.0)
    }
    fn give(&self, paths: &[String], mime: &str, write: bool) -> bool {
        plenty_shell::reply::give(self.0, paths, mime, write)
    }
    fn cancel_reply(&self) {
        plenty_shell::reply::cancel(self.0);
    }
    fn pdf_pages(&self, path: &str) -> Result<usize, String> {
        plenty_shell::pdf::sizes(self.0, path)
            .map(|v| v.len())
            .map_err(|e| e.words().to_string())
    }
    fn pdf_page(&self, path: &str, index: usize, width: u32) -> Option<(u32, u32, Vec<u32>)> {
        plenty_shell::pdf::page(self.0, path, index, width)
            .ok()
            .map(|p| (p.width, p.height, p.pixels))
    }
    fn print_pdf(&self, path: &std::path::Path, title: &str) -> Result<(), String> {
        plenty_shell::print::print(self.0, path, title)
    }
    fn take_photo(&self, then: Box<dyn FnOnce(Option<Vec<u8>>) + Send>) {
        let _ = plenty_shell::files::pick(self.0, &plenty_shell::files::Pick::Photo, move |got| {
            let bytes = got.as_deref().and_then(|path| {
                let b = std::fs::read(path).ok();
                let _ = std::fs::remove_file(path);
                b
            });
            then(bytes.filter(|b| !b.is_empty() && b.len() as u64 <= MAX_HANDED));
        });
    }
    fn asset(&self, name: &str) -> Option<Vec<u8>> {
        plenty_shell::files::asset(self.0, name, MAX_ASSET).ok()
    }
    fn cache_dir(&self) -> PathBuf {
        self.0
            .cache()
            .unwrap_or_else(std::env::temp_dir)
            .join("plenty")
    }
    fn free_space(&self, path: &str) -> Option<u64> {
        plenty_shell::storage::places(self.0)
            .into_iter()
            .filter(|p| path.starts_with(&p.path))
            .max_by_key(|p| p.path.len())
            .map(|p| p.free)
    }
    fn notify(&self, id: i32, title: &str, text: &str) {
        if !plenty_shell::notify::allowed(self.0) {
            return;
        }
        let _ = plenty_shell::notify::channel(self.0, NOTE_CHANNEL, "Files arriving", false);
        let _ = plenty_shell::notify::show(
            self.0,
            &plenty_shell::notify::Note {
                id,
                channel: NOTE_CHANNEL.into(),
                title: title.into(),
                text: text.into(),
                actions: Vec::new(),
            },
        );
    }
    fn wifi_lock(&self) -> Option<Box<dyn Send>> {
        use plenty_sync::phone::runner::Nearby as _;
        let wifi = plenty_shell::nearby::Wifi::new(self.0).ok()?;
        // listening under no names: only the Wi-Fi's multicast lock is held, until it's dropped
        Some(wifi.advertise(&[], 0))
    }
    fn tree(&self, address: &str) -> Option<Arc<dyn plenty_store::tree::Tree + Send + Sync>> {
        Some(Arc::new(plenty_shell::files::DocTree::new(self.0, address)))
    }
    fn smb(
        &self,
        address: &str,
        user: &str,
        password: &str,
    ) -> Option<Box<dyn files_logic::places::Backend>> {
        let address = plenty_shell::smb::Address::parse(address)?;
        Some(Box::new(SmbPlace {
            phone: self.0,
            address,
            user: user.to_string(),
            password: password.to_string(),
        }))
    }
    fn pick_folder(&self, then: crate::GotText) {
        let _ = plenty_shell::files::pick(self.0, &plenty_shell::files::Pick::Folder, then);
    }
    fn pick_big(&self, mime: &str, then: Box<dyn FnOnce(Option<Picked>) + Send>) {
        let p = self.0;
        let _ = plenty_shell::files::pick(
            p,
            &plenty_shell::files::Pick::Open(mime.into()),
            move |got| {
                then(got.and_then(|address| {
                    let bytes = plenty_shell::files::read(p, &address).ok()?;
                    (bytes.len() as u64 <= MAX_HANDED).then(|| Picked {
                        bytes,
                        mime: String::new(),
                        name: plenty_shell::files::display_name(p, &address).unwrap_or_default(),
                    })
                }));
            },
        );
    }
    fn sound(&self) -> Option<Arc<dyn crate::third::Sound>> {
        Some(Arc::new(ShellSound(self.0)))
    }
    fn pdf_drawer(&self) -> Option<crate::PdfDrawer> {
        let p = self.0;
        Some(Arc::new(move |path: &str, index: usize, width: u32| {
            plenty_shell::pdf::page(p, path, index, width)
                .ok()
                .map(|pg| (pg.width, pg.height, pg.pixels))
        }))
    }
    fn run_later(&self, job: &str, secs: i64) {
        let _ = plenty_shell::background::schedule(
            self.0,
            job,
            plenty_shell::background::When::Once(secs.max(0)),
            false,
        );
    }
    fn sync_keep(&self) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
        sync_keep(self.0)
    }
    fn has_backup_password(&self) -> bool {
        plenty_shell::secret::has_backup_password(self.0)
    }
    fn other_sync(
        &self,
        listen_ms: i64,
        manual: bool,
        then: Box<dyn FnOnce(plenty_sync::phone::runner::Ran) + Send>,
    ) {
        let p = self.0;
        std::thread::spawn(move || then(other_sync_here(p, listen_ms, manual)));
    }
    fn pair(
        &self,
        scanned: Option<String>,
        show: Box<dyn Fn(String) + Send + Sync>,
        check: Box<dyn Fn(String, String) -> bool + Send + Sync>,
        stop: Arc<std::sync::atomic::AtomicBool>,
        then: Box<dyn FnOnce(Result<String, plenty_sync::phone::runner::PairProblem>) + Send>,
    ) {
        use plenty_sync::phone::runner::{pair_scan, pair_show, PairProblem};
        let p = self.0;
        std::thread::spawn(move || {
            let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
                then(Err(PairProblem::NoWifi));
                return;
            };
            let name = plenty_shell::phone::device_name(p);
            let ask = |n: &str, c: &str| check(n.to_string(), c.to_string());
            let r = match scanned {
                Some(text) => pair_scan(
                    &keep,
                    files_logic::devices::APP,
                    &name,
                    &wifi,
                    &text,
                    &ask,
                    &now,
                ),
                None => pair_show(
                    &keep,
                    files_logic::devices::APP,
                    &name,
                    &wifi,
                    &|l| show(l.to_string()),
                    &ask,
                    &stop,
                    &now,
                ),
            };
            then(r);
        });
    }
    fn pair_offers(
        &self,
        mine: Vec<String>,
        then: Box<dyn FnOnce(Vec<plenty_sync::family::PairOffer>) + Send>,
    ) {
        let p = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_offers(p, &mine)));
    }
    fn pair_used_by(&self, id: String, then: Box<dyn FnOnce(Vec<String>) + Send>) {
        let p = self.0;
        std::thread::spawn(move || then(plenty_shell::family::pair_used_by(p, &id)));
    }
    fn unpair_everywhere(&self, id: String) {
        let p = self.0;
        std::thread::spawn(move || plenty_shell::family::unpair_everywhere(p, &id));
    }
    fn stop_folder(&self) {
        if let Some(keep) = sync_keep(self.0) {
            let tree = keep.status().folder;
            let folder = tree
                .as_deref()
                .map(|t| plenty_shell::files::TreeFolder::new(self.0, t));
            plenty_sync::phone::runner::stop_folder(
                &keep,
                files_logic::devices::APP,
                folder
                    .as_ref()
                    .map(|f| f as &dyn plenty_sync::phone::folder::Folder),
            );
        }
    }
    fn rooted(&self) -> bool {
        [
            "/system/bin/su",
            "/system/xbin/su",
            "/sbin/su",
            "/system/app/Superuser.apk",
        ]
        .iter()
        .any(|p| std::path::Path::new(p).exists())
    }
}

/// The speaker, played through AAudio.
struct Out(plenty_shell::audio::Output);

impl crate::third::Speaker for Out {
    fn write(&self, pcm: &[i16], wait: std::time::Duration) -> Result<usize, String> {
        self.0.write(pcm, wait)
    }
    fn start(&self) {
        let _ = self.0.start();
    }
    fn pause(&self) {
        let _ = self.0.pause();
    }
}

/// The phone's sound, from the player's thread.
struct ShellSound(&'static ShellPhone);

impl crate::third::Sound for ShellSound {
    fn speaker(&self, rate: u32, channels: u16) -> Result<Box<dyn crate::third::Speaker>, String> {
        Ok(Box::new(Out(plenty_shell::audio::Output::open(
            rate, channels,
        )?)))
    }
    fn playing(&self, on: bool) {
        let _ = plenty_shell::audio::playing(self.0, on);
    }
}

/// Other ways to sync's place (0.20.4's `<no-backup>/plenty_sync`), made once, 0.20.4's status taken over.
fn sync_keep(p: &ShellPhone) -> Option<Arc<plenty_sync::phone::keep::Keep>> {
    static KEEP: OnceLock<Arc<plenty_sync::phone::keep::Keep>> = OnceLock::new();
    if let Some(k) = KEEP.get() {
        return Some(k.clone());
    }
    let dir = p.no_backup()?.join("plenty_sync");
    let sealer = plenty_shell::secret::KeystoreSealer::sync(p).ok()?;
    let keep = plenty_sync::phone::keep::Keep::new(dir, Box::new(sealer));
    if !keep.has_status() {
        let xml = p
            .files()
            .and_then(|f| {
                f.parent()
                    .map(|d| d.join("shared_prefs/plenty_connect_othersync.xml"))
            })
            .and_then(|f| std::fs::read_to_string(f).ok());
        let prefs: serde_json::Map<String, serde_json::Value> = xml
            .and_then(|x| plenty_store::takeover::read_prefs(&x).ok())
            .map(|m| m.iter().map(|(k, v)| (k.clone(), v.plain())).collect())
            .unwrap_or_default();
        keep.take_over(&prefs);
    }
    Some(KEEP.get_or_init(|| Arc::new(keep)).clone())
}

/// One sync with your other devices and the folder, here and now.
fn other_sync_here(
    p: &ShellPhone,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    let (Some(keep), Ok(wifi)) = (sync_keep(p), plenty_shell::nearby::Wifi::new(p)) else {
        return plenty_sync::phone::runner::Ran::default();
    };
    let phone = Hook(p);
    let k = kept::kept(&phone);
    let open = |tree: &str| -> Option<Box<dyn plenty_sync::phone::folder::Folder + '_>> {
        Some(Box::new(plenty_shell::files::TreeFolder::new(p, tree)))
    };
    let password = || plenty_shell::secret::backup_password(p);
    let name = plenty_shell::phone::device_name(p);
    let ran = files_logic::devices::run(
        &phone, &k, &keep, &wifi, &open, &password, &name, listen_ms, manual,
    );
    if ran.changed > 0 {
        kept::refresh_ui();
    }
    ran
}

fn schedule_other(p: &ShellPhone, phone: &dyn Phone, minutes: i64) {
    if let Some(keep) = sync_keep(p) {
        if let Some(secs) = files_logic::devices::next_in(phone, &keep, minutes) {
            let _ = plenty_shell::background::schedule(
                p,
                files_logic::devices::JOB,
                plenty_shell::background::When::Once(secs.max(0)),
                false,
            );
        }
    }
}

fn background_hook(job: &str, p: &ShellPhone) -> bool {
    // offline mode, the proxy and What this app sent hold for a job run without the app open too
    plenty_shell::privacy_round::start(p.files(), crate::privacy_pieces());
    let _ = plenty_shell::privacy_round::apply(&kept::lock(&kept::kept(&Hook(p))).state.shared);
    let phone = Hook(p);
    if job.starts_with(jobs::SYNC) {
        let k = kept::kept(&phone);
        if let Some(c) = client(p).filter(|c| c.is_joined()) {
            kept::sync(&phone, &c, &k);
        }
        if sync_keep(p).is_some_and(|keep| keep.is_set_up(now())) {
            other_sync_here(p, plenty_sync::phone::runner::QUICK_MS, false);
        }
        kept::refresh_ui();
    } else if job == files_logic::devices::JOB {
        other_sync_here(p, plenty_sync::phone::runner::BACKGROUND_MS, false);
        let k = kept::kept(&phone);
        let minutes = kept::lock(&k).state.own.sync_minutes;
        schedule_other(p, &phone, minutes);
    }
    true
}

fn notification_hook(_action: &str, _note: i32, _p: &ShellPhone) {}

struct FilesDoor<'a>(&'a ShellPhone);

impl plenty_sync::family::Door for FilesDoor<'_> {
    fn status(&self) -> plenty_sync::family::Status {
        let c = client(self.0);
        let k = kept::kept(&Hook(self.0));
        let t = kept::lock(&k);
        plenty_sync::family::Status {
            joined: c.as_ref().is_some_and(|c| c.is_joined()),
            server: c.as_ref().and_then(|c| c.server_id()),
            house: c.as_ref().and_then(|c| c.server_name()),
            person: c.as_ref().and_then(|c| c.person_name()),
            device: c.as_ref().and_then(|c| c.device_name()),
            last_sync: t.state.own.last_sync,
            problem: t.state.own.last_problem.clone(),
            can: Vec::new(),
            group: plenty_shell::phone::group(self.0),
        }
    }
    fn can_sync_now(&self) -> bool {
        true
    }
    fn sync(&self, resync: bool) {
        if resync {
            let k = kept::kept(&Hook(self.0));
            let mut t = kept::lock(&k);
            t.state.own.since = 0;
            t.state.own.dirty = true;
            let _ = t.save_state();
        }
        Hook(self.0).run_job(jobs::SYNC, true);
    }
    fn code(&self, app: &str) -> Result<Option<String>, String> {
        let c = client(self.0).ok_or_else(|| "not joined".to_string())?;
        let codes = c.join_codes(&[app]).map_err(|e| e.message)?;
        Ok(codes.into_iter().find(|(a, _)| a == app).map(|(_, l)| l))
    }
    fn join(
        &self,
        link: &plenty_sync::link::JoinLink,
        device: &str,
        interval: Option<i32>,
    ) -> Result<(), String> {
        let c = client(self.0).ok_or_else(|| "no client".to_string())?;
        let name = if device.is_empty() {
            plenty_shell::phone::device_name(self.0)
        } else {
            device.to_string()
        };
        c.join(link, &name, None).map_err(|e| e.message)?;
        if let Some(m) = interval {
            self.interval(m);
        }
        Hook(self.0).run_job(jobs::SYNC, true);
        Ok(())
    }
    fn leave(&self) {
        if let Some(c) = client(self.0) {
            let _ = c.leave(false);
        }
        let k = kept::kept(&Hook(self.0));
        let mut t = kept::lock(&k);
        files_logic::connect::left(&mut t);
        kept::refresh_ui();
    }
    fn pairings(&self) -> Vec<plenty_sync::family::Pairing> {
        sync_keep(self.0)
            .map(|k| plenty_sync::phone::runner::pairings(&k, now()))
            .unwrap_or_default()
    }
    fn unpair(&self, id: &str) -> bool {
        sync_keep(self.0)
            .and_then(|k| k.remove_pair(id, true, now()))
            .is_some()
    }
    fn interval(&self, minutes: i32) {
        let k = kept::kept(&Hook(self.0));
        let mut t = kept::lock(&k);
        t.state.own.sync_minutes = i64::from(minutes);
        let _ = t.save_state();
        drop(t);
        let _ = plenty_shell::background::schedule(
            self.0,
            &format!("{}_every", jobs::SYNC),
            plenty_shell::background::When::Every(i64::from(minutes).max(15)),
            true,
        );
    }
}

/// A file another app handed in to view: copied into the cache (as 0.20.4's viewers read it), then opened.
fn handed_place(p: &ShellPhone) -> Option<String> {
    let h = plenty_shell::inbound::handed(p).into_iter().next()?;
    let bytes = plenty_shell::inbound::read_handed(p, &h, MAX_HANDED).ok()?;
    let name = plenty_crypto::parcel::safe_name(&h.name, "file");
    let path = write_shared(p, &name, &bytes).ok()?;
    Some(format!("{}{}", crate::OPEN_PLACE, path.to_string_lossy()))
}

fn opened_place(phone: &ShellPhone) -> Option<String> {
    plenty_shell::widget::opened_at(phone, &["plenty_files_tab", "plenty_files_open_path"])
        .map(|v| {
            if v.starts_with('/') {
                format!("{}{v}", crate::FOLDER_PLACE)
            } else {
                v
            }
        })
        .or_else(|| {
            // 0.20.4's pinned folder shortcuts: VIEW with file://<folder>
            plenty_shell::widget::opened_link(phone, "file")
                .and_then(|l| l.strip_prefix("file://").map(str::to_string))
                .map(|path| format!("{}{path}", crate::FOLDER_PLACE))
        })
        .or_else(|| {
            plenty_shell::widget::opened_link(phone, "plentyconnect")
                .map(|l| format!("{}{l}", crate::JOIN_PLACE))
        })
        .or_else(|| {
            (plenty_shell::widget::opened_action(phone).as_deref()
                == Some(plenty_shell::widget::SETTINGS_ACTION))
            .then(|| crate::SETTINGS_PLACE.to_string())
        })
        .or_else(|| plenty_shell::reply::asked(phone).map(|_| crate::REPLY_PLACE.to_string()))
        .or_else(|| sent_place(phone))
        .or_else(|| handed_place(phone))
}

/// Files shared into Files (Share, `SEND` and `SEND_MULTIPLE`): each copied into the cache, a piece at a time
/// up to [`MAX_HANDED`], and their paths handed to the screens.
fn sent_place(p: &ShellPhone) -> Option<String> {
    let action = plenty_shell::widget::opened_action(p)?;
    if action != "android.intent.action.SEND" && action != "android.intent.action.SEND_MULTIPLE" {
        return None;
    }
    let mut paths = Vec::new();
    for h in plenty_shell::inbound::handed(p).into_iter().take(500) {
        let Ok(bytes) = plenty_shell::inbound::read_handed(p, &h, MAX_HANDED) else {
            continue;
        };
        let name = plenty_crypto::parcel::safe_name(&h.name, "file");
        if let Ok(path) = write_shared(p, &name, &bytes) {
            paths.push(path.to_string_lossy().into_owned());
        }
    }
    (!paths.is_empty()).then(|| format!("{}{}", crate::SEND_PLACE, paths.join("\n")))
}

fn door_hook(p: &ShellPhone) -> Option<Box<dyn plenty_sync::family::Door + '_>> {
    Some(Box::new(FilesDoor(p)))
}

// The name android-activity's NativeActivity looks for (reviewed: it only starts the app).
#[allow(unsafe_code)]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    let app2 = app.clone();
    let listened = slint::android::init_with_event_listener(app, |e| {
        use slint::android::android_activity::{MainEvent, PollEvent};
        match e {
            PollEvent::Main(MainEvent::Stop) => crate::lifecycle(false),
            PollEvent::Main(MainEvent::Start) | PollEvent::Main(MainEvent::Resume { .. }) => {
                crate::lifecycle(true)
            }
            _ => {}
        }
    });
    if listened.is_err() {
        return;
    }
    let Ok(phone) = ShellPhone::kept(&app2) else {
        return;
    };
    plenty_shell::privacy_round::start(phone.files(), crate::privacy_pieces());
    let opened = opened_place(phone);
    if let Ok(w) = FilesWindow::new() {
        crate::run(&w, Rc::new(Android(phone)), opened);
        let _ = slint::ComponentHandle::run(&w);
    }
}

plenty_shell::app_hooks! {
    background: background_hook,
    door: door_hook,
    notification: notification_hook,
}

/// An SMB share as one of Files' places (Plenty Core 0.33.0's SMB client): opened for each call, so nothing is held
/// between them; every call blocks on the network and runs off the screen's thread, as the other places do.
struct SmbPlace {
    phone: &'static ShellPhone,
    address: plenty_shell::smb::Address,
    user: String,
    password: String,
}

impl SmbPlace {
    fn share(&self) -> Result<plenty_shell::smb::Share<'static>, String> {
        plenty_shell::smb::Share::open(self.phone, &self.address, &self.user, &self.password, false)
            .map_err(|e| e.words().to_string())
    }
}

fn smb_join(folder: &str, name: &str) -> String {
    let f = folder.trim_matches('/');
    if f.is_empty() {
        name.to_string()
    } else {
        format!("{f}/{name}")
    }
}

impl files_logic::places::Backend for SmbPlace {
    fn root(&self) -> String {
        self.address.folder.clone()
    }
    fn list(&self, folder: &str) -> Result<Vec<files::remote::RemoteItem>, String> {
        let items = self
            .share()?
            .list(folder)
            .map_err(|e| e.words().to_string())?;
        Ok(items
            .into_iter()
            .map(|i| files::remote::RemoteItem {
                id: i.path,
                name: i.name,
                folder: i.folder,
                size: i.size,
                modified: i.modified,
            })
            .collect())
    }
    fn read(
        &self,
        item: &files::remote::RemoteItem,
        out: &mut dyn std::io::Write,
    ) -> Result<u64, String> {
        let share = self.share()?;
        let mut done: u64 = 0;
        loop {
            let chunk = share
                .read(&item.id, done, 1 << 20)
                .map_err(|e| e.words().to_string())?;
            if chunk.is_empty() {
                break;
            }
            out.write_all(&chunk).map_err(|e| e.to_string())?;
            done += chunk.len() as u64;
            if chunk.len() < 1 << 20 {
                break;
            }
        }
        Ok(done)
    }
    fn write(
        &self,
        folder: &str,
        name: &str,
        _size: u64,
        input: &mut (dyn std::io::Read + Send),
    ) -> Result<(), String> {
        // through a file in the app's cache, as the client sends from a file
        let dir = self
            .phone
            .cache()
            .ok_or_else(|| "There's no room to send it from.".to_string())?;
        let local = dir.join(format!("smb-up-{}", now()));
        let mut f = std::fs::File::create(&local).map_err(|e| e.to_string())?;
        std::io::copy(input, &mut f).map_err(|e| e.to_string())?;
        drop(f);
        let r = self.share().and_then(|s| {
            s.upload(&local, &smb_join(folder, name))
                .map_err(|e| e.words().to_string())
        });
        let _ = std::fs::remove_file(&local);
        r
    }
    fn make_folder(&self, parent: &str, name: &str) -> Result<(), String> {
        self.share()?
            .make_folder(&smb_join(parent, name))
            .map_err(|e| e.words().to_string())
    }
    fn delete(&self, item: &files::remote::RemoteItem) -> Result<(), String> {
        self.share()?
            .delete(&item.id, item.folder)
            .map_err(|e| e.words().to_string())
    }
    fn rename(&self, item: &files::remote::RemoteItem, new_name: &str) -> Result<(), String> {
        let parent = item.id.rsplit_once('/').map(|(p, _)| p).unwrap_or("");
        self.share()?
            .rename(&item.id, &smb_join(parent, new_name), item.folder)
            .map_err(|e| e.words().to_string())
    }
}
