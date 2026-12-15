//! What's kept, once for the whole process: the screens, files handed in and the background jobs share one copy
//! behind a lock, so a change in one is never lost to another. A hook that changes something asks the open screen
//! (if any) to show it again.

use std::cell::RefCell;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use files_logic::connect::{self, Server};
use files_logic::keep::Kept;
use files_logic::phone::Phone;
use plenty_sync::Client;
use serde_json::Value;

static KEPT: OnceLock<Arc<Mutex<Kept>>> = OnceLock::new();

/// What's kept, opened (and 0.20.4 taken over) the first time it's asked for.
pub fn kept(phone: &dyn Phone) -> Arc<Mutex<Kept>> {
    KEPT.get_or_init(|| {
        let dir = phone.data_dir().unwrap_or_else(|| {
            std::env::temp_dir()
                .join("plenty-files-computer")
                .join("files")
                .join("rust")
        });
        let mut k = match Kept::open_in(&dir) {
            Ok(k) => k,
            Err(_) => match Kept::open_in(&dir.with_extension("spare")) {
                Ok(k) => k,
                Err(_) => {
                    phone.log("kept: nothing could be opened");
                    std::process::abort();
                }
            },
        };
        if let Err(p) = files_logic::takeover::run(phone, &mut k) {
            phone.log(&format!("takeover: stopped ({} words)", p.0.len()));
        }
        Arc::new(Mutex::new(k))
    })
    .clone()
}

/// The lock (a panic elsewhere never leaves it unusable).
pub fn lock(k: &Mutex<Kept>) -> MutexGuard<'_, Kept> {
    k.lock().unwrap_or_else(|e| e.into_inner())
}

thread_local! {
    static HOOKED: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// What the open screen does when a hook changed something.
pub fn on_hooked(f: Box<dyn Fn()>) {
    HOOKED.with(|h| *h.borrow_mut() = Some(f));
}

/// Asks the open screen to show what's kept again.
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

/// Plenty Core's client as the round's server.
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
    fn person(&self) -> Option<String> {
        self.0.person_id()
    }
}

/// One round with Plenty Connect; the problem in words, if any.
pub fn sync(phone: &dyn Phone, client: &Client, k: &Arc<Mutex<Kept>>) -> Option<String> {
    if !client.is_joined() {
        return None;
    }
    let server = ClientServer(client);
    let result = {
        let mut t = lock(k);
        connect::round(&mut t, phone, &server)
    };
    let mut t = lock(k);
    let problem = result.unwrap_or_else(Some);
    t.state.own.last_problem = problem.clone();
    let _ = t.save_state();
    problem
}
