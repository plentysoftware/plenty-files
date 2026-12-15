//! What's kept (handover §8): `files-app.json` beside Plenty Core's store holds the settings with 0.20.4's keys
//! (favourites, every folder's sort and view among them), Plenty Core's shared settings and App lock, the saved clouds
//! (never their passwords, which stay sealed where 0.20.4 kept them), the removed ones, trusted server keys, e-book
//! places and the Plenty Connect bookkeeping. The file bin's entries live in the store (kind `file`, as 0.20.4's
//! shared bin), so they go after 30 days and come back where they were. People's files are never in here.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use files::clouds::CloudAccount;
use files::settings as keys;
use files::sort;
use plenty_store::{Store, StoreError};
use plenty_ui::lock::Lock;
use plenty_ui::shared::Shared;
use serde_json::{json, Map, Value};

/// The app's state file, beside the store.
pub const STATE_FILE: &str = "files-app.json";
/// The store's collection for the file bin (0.20.4's bin kind).
pub const BIN: &str = files::bin::KIND;

/// Something that stopped keeping, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem(pub String);

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<StoreError> for Problem {
    fn from(e: StoreError) -> Problem {
        Problem(e.to_string())
    }
}

impl From<std::io::Error> for Problem {
    fn from(_: std::io::Error) -> Problem {
        Problem("The phone's storage couldn't be written. Is it full?".into())
    }
}

/// Plenty Connect's bookkeeping, this phone's own.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Own {
    /// When the last sync finished (ms).
    pub last_sync: i64,
    /// The last sync's problem, in plain words.
    pub last_problem: Option<String>,
    /// The settings record's revision last seen (0.20.4's `rev`).
    pub rev: i64,
    /// Changes waiting to be sent (0.20.4's `dirty`; a new install starts dirty).
    pub dirty: bool,
    /// Whether Files sends its settings (What this app sends).
    pub send_settings: bool,
    /// How often to sync in the background (minutes).
    pub sync_minutes: i64,
    /// Where the last pull got to.
    pub since: i64,
}

/// Everything in `files-app.json`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct State {
    /// Files' settings with 0.20.4's keys (only those changed from the defaults, plus favourites, sorts and views).
    pub settings: Map<String, Value>,
    /// Plenty Core's shared settings (look, region, screenshots, the bin).
    pub shared: Shared,
    /// App lock.
    pub lock: Lock,
    /// The saved clouds.
    pub clouds: Vec<CloudAccount>,
    /// Clouds removed here, remembered for the other phones.
    pub removed: Vec<String>,
    /// Trusted SFTP server keys by cloud id.
    pub host_keys: BTreeMap<String, String>,
    /// E-book chapters by `book:<hash>`.
    pub books: BTreeMap<String, i64>,
    /// Parcels' and LocalSend's state from 0.20.4, kept as it was.
    pub carried: Map<String, Value>,
    /// Plenty Connect's bookkeeping.
    pub own: Own,
    /// Whether the takeover ran.
    pub taken_over: bool,
    /// Whether first open was done.
    pub welcomed: bool,
    /// Whether the bin explained itself once.
    pub bin_explained: bool,
}

impl State {
    fn read(text: &str) -> State {
        let Ok(Value::Object(o)) = serde_json::from_str::<Value>(text) else {
            return State::default();
        };
        let obj = |k: &str| {
            o.get(k)
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default()
        };
        let b = |k: &str| o.get(k).and_then(Value::as_bool).unwrap_or(false);
        let own = obj("phone");
        let ob = |k: &str, d: bool| own.get(k).and_then(Value::as_bool).unwrap_or(d);
        let oi = |k: &str, d: i64| own.get(k).and_then(Value::as_i64).unwrap_or(d);
        let strings = |m: Map<String, Value>| -> BTreeMap<String, String> {
            m.into_iter()
                .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
                .collect()
        };
        State {
            settings: obj("settings"),
            shared: if o.contains_key("Prefs") {
                Shared::from_prefs(&obj("Prefs"))
            } else {
                Shared::default()
            },
            lock: Lock::from_prefs(&obj("lock")),
            clouds: o
                .get("clouds")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(|v| CloudAccount::from_json(v, &mut String::new))
                        .filter(|c| !c.id.is_empty())
                        .collect()
                })
                .unwrap_or_default(),
            removed: o
                .get("removed")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(String::from)
                        .collect()
                })
                .unwrap_or_default(),
            host_keys: strings(obj("hostKeys")),
            books: obj("books")
                .into_iter()
                .filter_map(|(k, v)| Some((k, v.as_i64()?)))
                .collect(),
            carried: obj("carried"),
            own: Own {
                last_sync: oi("last_sync", 0),
                last_problem: own
                    .get("last_problem")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(String::from),
                rev: oi("rev", 0),
                dirty: ob("dirty", true),
                send_settings: ob("send_settings", true),
                sync_minutes: oi("sync_minutes", 15),
                since: oi("since", 0),
            },
            taken_over: b("takenOver"),
            welcomed: b("welcomed"),
            bin_explained: b("binExplained"),
        }
    }

    fn write(&self) -> String {
        json!({
            "settings": self.settings,
            "Prefs": Value::Object(self.shared.to_prefs()),
            "lock": Value::Object(self.lock.to_prefs()),
            "clouds": self.clouds.iter().map(CloudAccount::to_json).collect::<Vec<_>>(),
            "removed": self.removed,
            "hostKeys": self.host_keys,
            "books": self.books,
            "carried": self.carried,
            "phone": {
                "last_sync": self.own.last_sync,
                "last_problem": self.own.last_problem,
                "rev": self.own.rev,
                "dirty": self.own.dirty,
                "send_settings": self.own.send_settings,
                "sync_minutes": self.own.sync_minutes,
                "since": self.own.since,
            },
            "takenOver": self.taken_over,
            "welcomed": self.welcomed,
            "binExplained": self.bin_explained,
        })
        .to_string()
    }
}

/// One thing in the file bin.
#[derive(Debug, Clone, PartialEq)]
pub struct Binned {
    /// Its id in the bin.
    pub id: String,
    /// Its name.
    pub title: String,
    /// The folder it was in.
    pub detail: String,
    /// When it went in.
    pub at: i64,
    /// Where it was and where it's held.
    pub held: files::bin::Held,
}

/// What's kept, open.
pub struct Kept {
    /// Plenty Core's store (the file bin).
    pub store: Store,
    dir: PathBuf,
    /// The state file's contents.
    pub state: State,
}

impl Kept {
    /// Opens what's kept in `dir`.
    pub fn open_in(dir: &Path) -> Result<Kept, Problem> {
        fs::create_dir_all(dir)?;
        let store = Store::open(dir)?;
        let state = fs::read_to_string(dir.join(STATE_FILE))
            .map(|t| State::read(&t))
            .unwrap_or_else(|_| State {
                own: Own {
                    dirty: true,
                    send_settings: true,
                    sync_minutes: 15,
                    ..Own::default()
                },
                ..State::default()
            });
        Ok(Kept {
            store,
            dir: dir.to_path_buf(),
            state,
        })
    }

    /// Opens what's kept on the phone.
    pub fn open(phone: &dyn crate::phone::Phone) -> Result<Kept, Problem> {
        let dir = phone
            .data_dir()
            .ok_or_else(|| Problem("The app's folder couldn't be found.".into()))?;
        Kept::open_in(&dir)
    }

    /// Writes the state file (whole, then swapped in).
    pub fn save_state(&self) -> Result<(), Problem> {
        let tmp = self.dir.join(format!("{STATE_FILE}.tmp"));
        fs::write(&tmp, self.state.write())?;
        fs::rename(&tmp, self.dir.join(STATE_FILE))?;
        Ok(())
    }

    // ------------------------------------------------------------ settings

    /// A setting's value, or its default.
    pub fn value(&self, key: &str) -> Option<Value> {
        self.state
            .settings
            .get(key)
            .cloned()
            .or_else(|| keys::defaults().get(key).cloned())
    }

    /// A switch.
    pub fn on(&self, key: &str) -> bool {
        self.value(key).and_then(|v| v.as_bool()).unwrap_or(false)
    }

    /// A number.
    pub fn number(&self, key: &str, default: i64) -> i64 {
        self.value(key).and_then(|v| v.as_i64()).unwrap_or(default)
    }

    /// Words.
    pub fn text(&self, key: &str) -> String {
        self.value(key)
            .and_then(|v| v.as_str().map(String::from))
            .unwrap_or_default()
    }

    /// Changes a setting (and marks the settings to be sent when it travels).
    pub fn set(&mut self, key: &str, v: Value) {
        self.state.settings.insert(key.to_string(), v);
        if !keys::is_this_phone_only(key) {
            self.state.own.dirty = true;
        }
    }

    /// Forgets a setting (back to its default).
    pub fn unset(&mut self, key: &str) {
        if self.state.settings.remove(key).is_some() && !keys::is_this_phone_only(key) {
            self.state.own.dirty = true;
        }
    }

    /// Hidden files shown (the setting, or for now from a folder's ⋮).
    pub fn show_hidden(&self) -> bool {
        self.on(keys::SHOW_HIDDEN) || self.on(keys::TEMPORARILY_SHOW_HIDDEN)
    }

    /// A folder's sort: its own, else every folder's.
    pub fn sort_for(&self, path: &str) -> i64 {
        self.state
            .settings
            .get(&sort::folder_sort_key(path))
            .and_then(Value::as_i64)
            .unwrap_or_else(|| self.number(sort::SORT_ORDER, sort::DEFAULT))
    }

    /// Whether a folder has its own sort.
    pub fn has_own_sort(&self, path: &str) -> bool {
        self.state
            .settings
            .contains_key(&sort::folder_sort_key(path))
    }

    /// Keeps a sort for one folder or for every folder.
    pub fn set_sort(&mut self, path: &str, value: i64, only_here: bool) {
        if only_here {
            self.set(&sort::folder_sort_key(path), Value::from(value));
        } else {
            self.unset(&sort::folder_sort_key(path));
            self.set(sort::SORT_ORDER, Value::from(value));
        }
    }

    /// A folder's view: grid or list.
    pub fn view_for(&self, path: &str) -> i64 {
        self.state
            .settings
            .get(&sort::folder_view_key(path))
            .and_then(Value::as_i64)
            .unwrap_or_else(|| self.number(sort::VIEW_TYPE, sort::VIEW_LIST))
    }

    /// Whether a folder has its own view.
    pub fn has_own_view(&self, path: &str) -> bool {
        self.state
            .settings
            .contains_key(&sort::folder_view_key(path))
    }

    /// Keeps a view for one folder or for every folder.
    pub fn set_view(&mut self, path: &str, value: i64, only_here: bool) {
        if only_here {
            self.set(&sort::folder_view_key(path), Value::from(value));
        } else {
            self.unset(&sort::folder_view_key(path));
            self.set(sort::VIEW_TYPE, Value::from(value));
        }
    }

    /// The favourites, sorted.
    pub fn favourites(&self) -> Vec<String> {
        let mut f: Vec<String> = self
            .state
            .settings
            .get(keys::FAVORITES)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        f.sort();
        f.dedup();
        f
    }

    /// Adds or removes a favourite.
    pub fn set_favourite(&mut self, path: &str, on: bool) {
        let mut f = self.favourites();
        f.retain(|p| p != path);
        if on {
            f.push(path.to_string());
            f.sort();
        }
        self.set(keys::FAVORITES, json!(f));
    }

    /// A favourite moved or renamed (0.20.4's `moveFavorite`).
    pub fn move_favourite(&mut self, from: &str, to: &str) {
        if self.favourites().iter().any(|p| p == from) {
            self.set_favourite(from, false);
            self.set_favourite(to, true);
        }
    }

    /// The home folder, or None for This phone.
    pub fn home_folder(&self) -> Option<String> {
        Some(self.text(keys::HOME_FOLDER)).filter(|p| !p.is_empty() && Path::new(p).is_dir())
    }

    // ------------------------------------------------------------ clouds

    /// A saved cloud.
    pub fn cloud(&self, id: &str) -> Option<&CloudAccount> {
        self.state.clouds.iter().find(|c| c.id == id)
    }

    /// Saves a cloud (new or changed): no longer remembered as removed.
    pub fn put_cloud(&mut self, c: CloudAccount) {
        self.state.removed.retain(|r| *r != c.id);
        match self.state.clouds.iter_mut().find(|x| x.id == c.id) {
            Some(x) => *x = c,
            None => self.state.clouds.push(c),
        }
        self.state.own.dirty = true;
    }

    /// Removes a cloud from Plenty Files (nothing in it is touched); remembered so the other phones remove it too.
    pub fn remove_cloud(&mut self, id: &str) -> Option<CloudAccount> {
        let i = self.state.clouds.iter().position(|c| c.id == id)?;
        let c = self.state.clouds.remove(i);
        if c.kind != files::clouds::CloudType::Saf {
            self.state.removed = files::clouds::removed_after(&self.state.removed, id);
        }
        self.state.host_keys.remove(id);
        self.state.own.dirty = true;
        Some(c)
    }

    // ------------------------------------------------------------ the file bin

    /// Lists a file moved to the bin.
    pub fn bin_put(
        &mut self,
        id: &str,
        title: &str,
        detail: &str,
        held: &files::bin::Held,
        now: i64,
    ) -> Result<(), Problem> {
        self.store.put(
            BIN,
            id,
            json!({"title": title, "detail": detail, "data": held.data(), "at": now}),
            now,
        )?;
        self.store.delete(BIN, id, now)?;
        Ok(())
    }

    /// The bin's files, newest first.
    pub fn bin(&self) -> Vec<Binned> {
        self.store
            .bin(BIN)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|s| {
                let held = files::bin::Held::read(s.data.get("data")?.as_str()?)?;
                Some(Binned {
                    id: s.id.clone(),
                    title: s
                        .data
                        .get("title")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    detail: s
                        .data
                        .get("detail")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    at: s.deleted_at.unwrap_or(0),
                    held,
                })
            })
            .collect()
    }

    /// Takes an entry off the bin's list (it was put back, or deleted for good).
    pub fn bin_forget(&mut self, id: &str) -> Result<(), Problem> {
        self.store.forget(BIN, id)?;
        Ok(())
    }
}

/// The store's folder for a test.
#[cfg(test)]
pub fn temp() -> (tempfile::TempDir, Kept) {
    let d = tempfile::tempdir().unwrap();
    let k = Kept::open_in(d.path()).unwrap();
    (d, k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_sorts_views_and_favourites() {
        let (d, mut k) = temp();
        assert!(!k.on(keys::SHOW_HIDDEN));
        assert!(k.on(keys::PRESS_BACK_TWICE));
        assert_eq!(k.number(keys::LARGE_MB, 0), 100);
        k.set_sort("/s/Download", sort::BY_SIZE, true);
        assert_eq!(k.sort_for("/S/download"), sort::BY_SIZE);
        assert_eq!(k.sort_for("/s/DCIM"), sort::BY_NAME);
        k.set_sort("/s/DCIM", sort::BY_DATE | sort::DESCENDING, false);
        assert_eq!(k.sort_for("/s/Music"), sort::BY_DATE | sort::DESCENDING);
        k.set_view("/s/DCIM", sort::VIEW_GRID, true);
        assert_eq!(k.view_for("/s/dcim"), sort::VIEW_GRID);
        k.set_favourite("/s/b", true);
        k.set_favourite("/s/a", true);
        k.move_favourite("/s/b", "/s/c");
        assert_eq!(k.favourites(), ["/s/a", "/s/c"]);
        k.save_state().unwrap();
        let again = Kept::open_in(d.path()).unwrap();
        assert_eq!(again.state.settings, k.state.settings);
        assert!(again.state.own.dirty);
    }
}
