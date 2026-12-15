//! 0.20.4's own files, read once when the rewrite first opens (same app ID, so the same folder), never changed:
//! `shared_prefs/Prefs.xml` (every setting, favourites, sorts and views; Plenty Core's shared settings take their
//! own part), `plenty_files_clouds.xml` (`accounts`), `plenty_files_sync.xml` (`removed`, `rev`, `dirty`),
//! `plenty_files_host_keys.xml`, `plenty_files_books.xml` and `plenty_files_parcels.xml`. The cloud passwords
//! (`plenty_files_secrets.xml`), the bin, signatures and the safe folder stay where they are and are used as they are.

use std::collections::BTreeMap;
use std::path::Path;

use plenty_store::takeover::{read_prefs, Pref, MAX_BYTES};
use serde_json::Value;

use crate::clouds::{self, CloudAccount};

/// The preference files Plenty Files 0.20.4 kept.
pub const CLOUDS: &str = "plenty_files_clouds";
/// Sync's state.
pub const SYNC: &str = "plenty_files_sync";
/// Trusted SFTP keys.
pub const HOST_KEYS: &str = "plenty_files_host_keys";
/// E-book places.
pub const BOOKS: &str = "plenty_files_books";
/// Parcels' state.
pub const PARCELS: &str = "plenty_files_parcels";
/// LocalSend's own state (its certificate's passphrase).
pub const LOCALSEND: &str = "plenty_files_localsend";
/// The sealed passwords (left where they are).
pub const SECRETS: &str = "plenty_files_secrets";

/// What 0.20.4 left.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Old {
    /// The main settings (`Prefs.xml`), every key.
    pub prefs: BTreeMap<String, Pref>,
    /// The saved clouds.
    pub clouds: Vec<CloudAccount>,
    /// Clouds removed here (remembered for the other phones).
    pub removed: Vec<String>,
    /// The Plenty Connect record's revision last seen.
    pub rev: i64,
    /// Whether changes waited to be sent.
    pub dirty: bool,
    /// Trusted SFTP keys by cloud id.
    pub host_keys: BTreeMap<String, String>,
    /// E-book chapters by `book:<hash>`.
    pub books: BTreeMap<String, i64>,
    /// Parcels' state, every key as it was.
    pub parcels: BTreeMap<String, Pref>,
    /// LocalSend's state, every key as it was.
    pub localsend: BTreeMap<String, Pref>,
    /// Whether 0.20.4 was here at all (a Prefs file or saved clouds).
    pub found: bool,
}

fn file(dir: &Path, name: &str) -> Option<BTreeMap<String, Pref>> {
    let p = dir.join("shared_prefs").join(format!("{name}.xml"));
    let meta = std::fs::metadata(&p).ok()?;
    if meta.len() as usize > MAX_BYTES {
        return None;
    }
    let text = std::fs::read_to_string(&p).ok()?;
    read_prefs(&text).ok()
}

fn text(m: &BTreeMap<String, Pref>, k: &str) -> Option<String> {
    match m.get(k) {
        Some(Pref::Text(s)) => Some(s.clone()),
        _ => None,
    }
}

fn number(m: &BTreeMap<String, Pref>, k: &str) -> Option<i64> {
    match m.get(k) {
        Some(Pref::Int(i)) => Some(i64::from(*i)),
        Some(Pref::Long(l)) => Some(*l),
        _ => None,
    }
}

/// Reads what 0.20.4 left in the app's folder (the one holding `shared_prefs/`).
pub fn read(app_dir: &Path, new_id: &mut dyn FnMut() -> String) -> Old {
    let mut old = Old::default();
    if let Some(p) = file(app_dir, plenty_store::takeover::MAIN_PREFS) {
        old.found = true;
        old.prefs = p;
    }
    if let Some(c) = file(app_dir, CLOUDS) {
        old.clouds = text(&c, "accounts")
            .map(|t| clouds::read_list(&t, new_id))
            .unwrap_or_default();
        old.found = true;
    }
    if let Some(s) = file(app_dir, SYNC) {
        old.removed = text(&s, "removed")
            .and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .and_then(|v| v.as_array().cloned())
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default();
        old.rev = number(&s, "rev").unwrap_or(0);
        old.dirty = matches!(s.get("dirty"), Some(Pref::Bool(true)));
    }
    if let Some(h) = file(app_dir, HOST_KEYS) {
        old.host_keys = h
            .into_iter()
            .filter_map(|(k, v)| match v {
                Pref::Text(t) => Some((k, t)),
                _ => None,
            })
            .collect();
    }
    if let Some(b) = file(app_dir, BOOKS) {
        old.books = b
            .keys()
            .filter_map(|k| number(&b, k).map(|n| (k.clone(), n)))
            .collect();
    }
    old.parcels = file(app_dir, PARCELS).unwrap_or_default();
    old.localsend = file(app_dir, LOCALSEND).unwrap_or_default();
    old
}

/// The favourites in 0.20.4's settings.
pub fn favourites(prefs: &BTreeMap<String, Pref>) -> Vec<String> {
    match prefs.get(crate::settings::FAVORITES) {
        Some(Pref::Texts(v)) => v.clone(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("files-takeover-{}", std::process::id()));
        let sp = d.join("shared_prefs");
        std::fs::create_dir_all(&sp).unwrap();
        std::fs::write(sp.join("Prefs.xml"), include_str!("../testdata/Prefs.xml")).unwrap();
        std::fs::write(
            sp.join("plenty_files_clouds.xml"),
            include_str!("../testdata/plenty_files_clouds.xml"),
        )
        .unwrap();
        std::fs::write(
            sp.join("plenty_files_sync.xml"),
            include_str!("../testdata/plenty_files_sync.xml"),
        )
        .unwrap();
        std::fs::write(
            sp.join("plenty_files_host_keys.xml"),
            include_str!("../testdata/plenty_files_host_keys.xml"),
        )
        .unwrap();
        std::fs::write(
            sp.join("plenty_files_books.xml"),
            include_str!("../testdata/plenty_files_books.xml"),
        )
        .unwrap();
        d
    }

    #[test]
    fn reads_0_20_4s_files() {
        let d = dir();
        let old = read(&d, &mut String::new);
        assert!(old.found);
        assert_eq!(old.clouds.len(), 2);
        assert_eq!(old.clouds[0].address, "https://cloud.example.com");
        assert_eq!(old.clouds[1].extra.get("ftps"), Some(&Value::Bool(false)));
        assert_eq!(old.removed, ["gone-1", "gone-2"]);
        assert_eq!((old.rev, old.dirty), (41, true));
        assert_eq!(
            old.host_keys.get("b2").map(String::as_str),
            Some("SHA256:abcDEF123")
        );
        assert_eq!(old.books.get("book:-851668252"), Some(&3));
        assert_eq!(
            favourites(&old.prefs),
            ["/storage/emulated/0/DCIM", "/storage/emulated/0/Download"]
        );
        assert_eq!(old.prefs.get("sort_order"), Some(&Pref::Int(32769)));
        // the clouds are written back exactly as 0.20.4 kept them
        let kept = text(&file(&d, CLOUDS).unwrap(), "accounts").unwrap();
        assert_eq!(clouds::write_list(&old.clouds), kept);
        std::fs::remove_dir_all(&d).ok();
        assert!(!read(Path::new("/nowhere"), &mut String::new).found);
    }
}
