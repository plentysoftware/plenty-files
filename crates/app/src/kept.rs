//! What's kept, once for the whole process: the screens, the daily reminder and its buttons, the widget, files handed
//! in and the background jobs all share one copy behind a lock, so a change in one is never lost to another. A hook
//! that changes something asks the open screen (if any) to show it again.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use plants_logic::connect::{self, Server};
use plants_logic::keep::Kept;
use plants_logic::phone::Phone;
use plenty_sync::Client;
use serde_json::Value;

static KEPT: OnceLock<Arc<Mutex<Kept>>> = OnceLock::new();

/// The process's copy of what's kept (`files/rust`, beside 0.20.4's files, which stay untouched), opened and taken
/// over from 0.20.4 the first time.
pub fn kept(phone: &dyn Phone) -> Arc<Mutex<Kept>> {
    KEPT.get_or_init(|| {
        let dir = phone.data_dir().unwrap_or_else(|| {
            std::env::temp_dir()
                .join("plenty-plants-computer")
                .join("files")
                .join("rust")
        });
        let ids = plants_logic::phone::Ids::new(phone);
        let mut k = match Kept::open_in(&dir, phone.now(), &ids) {
            Ok(k) => k,
            Err(_) => {
                // a store that can't be opened (a full phone): a fresh one beside it, the old one left alone
                match Kept::open_in(&dir.with_extension("spare"), phone.now(), &ids) {
                    Ok(k) => k,
                    Err(_) => {
                        phone.log("kept: nothing could be opened");
                        std::process::abort();
                    }
                }
            }
        };
        if let Err(p) = plants_logic::takeover::run(phone, &mut k) {
            phone.log(&format!("takeover: stopped ({} words)", p.0.len()));
        }
        Arc::new(Mutex::new(k))
    })
    .clone()
}

/// Locks it (a lock poisoned by a crash elsewhere is still used: what's in it is whole).
pub fn lock(k: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    k.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    static HOOKED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// The open screen's way of showing what a hook changed (set by `run`).
pub fn on_hooked(f: Box<dyn Fn()>) {
    HOOKED.with(|h| *h.borrow_mut() = Some(f));
}

/// Something changed away from the screen: show it again, if the app is open.
pub fn refresh_ui() {
    let _ = slint::invoke_from_event_loop(|| {
        HOOKED.with(|h| {
            if let Ok(h) = h.try_borrow() {
                if let Some(f) = h.as_ref() {
                    f();
                }
            }
        });
    });
}

/// A phone for work away from the screen that needs only the time (leaving the server).
pub struct Quiet {
    /// The phone's zone.
    pub zone: String,
    /// Now (ms).
    pub now: i64,
}

impl Phone for Quiet {
    fn now(&self) -> i64 {
        self.now
    }
    fn zone(&self) -> String {
        self.zone.clone()
    }
    fn seed(&self) -> Vec<u8> {
        self.now.to_le_bytes().to_vec()
    }
    fn app_dir(&self) -> Option<PathBuf> {
        None
    }
}

/// plenty-sync's client as a round's server. A server's refusal keeps its code in front (`unknown-collection: …`).
pub struct ClientServer<'a>(pub &'a Client);

fn said(e: plenty_sync::error::SyncError) -> String {
    if e.code.is_empty() {
        e.message
    } else {
        format!("{}: {}", e.code, e.message)
    }
}

impl Server for ClientServer<'_> {
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
        self.0.call(method, path, body).map_err(said)
    }
    fn upload(&self, bytes: &[u8], mime: &str) -> Result<String, String> {
        let v = self.0.upload("/api/v1/files", bytes, mime).map_err(said)?;
        Ok(v.get("hash")
            .and_then(Value::as_str)
            .map(str::to_string)
            .unwrap_or_else(|| plants::sync::hash_of(bytes)))
    }
    fn download(&self, path: &str) -> Result<Vec<u8>, String> {
        self.0.download(path).map_err(said)
    }
    fn person(&self) -> Option<String> {
        self.0.person_id()
    }
    fn hello(&self) -> Option<Value> {
        self.0.hello().ok()
    }
    fn prefix(&self) -> Option<String> {
        self.0.prefix()
    }
    fn people(&self) -> Vec<(String, String)> {
        self.0.people()
    }
    fn person_name(&self) -> Option<String> {
        self.0.person_name()
    }
}

/// Plants' settings as the settings copy on Plenty Connect sees them.
struct SettingsCopy(Arc<Mutex<Kept>>);

impl plenty_sync::settings_copy::SettingsFile for SettingsCopy {
    fn settings_json(&self) -> Value {
        plants_logic::data::settings_json(&lock(&self.0))
    }
    fn take_copy(&self, settings: &Value) {
        let mut t = lock(&self.0);
        plants_logic::data::take_settings(&mut t, settings);
    }
}

/// One whole sync with Plenty Connect: the round, the soil sensors, the settings copy, then the widget and the
/// reminder. Returns the problem in words, if any.
pub fn sync(phone: &dyn Phone, client: &Client, k: &Arc<Mutex<Kept>>) -> Option<String> {
    if !client.is_joined() {
        return None;
    }
    let server = ClientServer(client);
    let result = {
        let mut t = lock(k);
        connect::round(&mut t, phone, &server)
    };
    {
        let mut t = lock(k);
        if t.plants.iter().any(|p| !p.sensor.is_empty()) {
            let _ = plants_logic::outside::fetch_sensors(&mut t, phone, &server, false);
        }
    }
    if result.is_ok() && lock(k).state.own.send_settings {
        let copy = SettingsCopy(k.clone());
        let _ = client.settings_copy(&copy);
    }
    let mut t = lock(k);
    let problem = result.unwrap_or_else(Some);
    t.state.own.last_problem = problem.clone();
    let _ = t.save_state();
    plants_logic::remind::plan(&t, phone, crate::lib());
    drop(t);
    plants_logic::widgets::changed(phone);
    problem
}
