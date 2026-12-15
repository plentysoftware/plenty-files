//! The takeover of 0.20.4 (handover §8), once, the first time the Rust app opens: its settings (with favourites and
//! every folder's sort and view), Plenty Core's shared settings and App lock, the saved clouds, the removed ones and
//! the sync's place, trusted server keys, e-book places, parcels' and LocalSend's state, and the shared bin's `file`
//! entries with the day they really went in. Cloud passwords, the bin's files, signatures and the safe folder stay
//! exactly where they are. The old files are only read. Nothing personal is logged: counts only.

use plenty_store::takeover::{read_bin, Pref, BIN_FILE};
use plenty_store::TakenIn;
use serde_json::{json, Map, Value};

use crate::keep::{Kept, Problem, BIN};
use crate::phone::{Ids, Phone};

/// What the takeover brought in (counts only).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    /// Settings taken.
    pub settings: usize,
    /// Saved clouds.
    pub clouds: usize,
    /// Files in the bin.
    pub binned: usize,
    /// Whether 0.20.4 was here at all.
    pub found: bool,
}

fn is_files_key(k: &str) -> bool {
    use files::settings as s;
    files::settings::defaults().contains_key(k)
        || s::PHONE_ONLY.contains(&k)
        || [
            s::FAVORITES,
            s::ENABLE_ROOT_ACCESS,
            s::IS_ROOT_AVAILABLE,
            files::sort::SORT_ORDER,
            files::sort::VIEW_TYPE,
        ]
        .contains(&k)
        || k.starts_with(files::sort::SORT_FOLDER_PREFIX)
        || k.starts_with(files::sort::VIEW_FOLDER_PREFIX)
}

fn plain_map(m: &std::collections::BTreeMap<String, Pref>) -> Map<String, Value> {
    m.iter().map(|(k, v)| (k.clone(), v.plain())).collect()
}

/// Runs the takeover if it hasn't run.
pub fn run(phone: &dyn Phone, k: &mut Kept) -> Result<Report, Problem> {
    let mut r = Report::default();
    if k.state.taken_over {
        return Ok(r);
    }
    let Some(app) = phone.app_dir() else {
        return Ok(r);
    };
    let ids = Ids::new(phone);
    let old = files::takeover::read(&app, &mut ids.maker());
    r.found = old.found;
    let plain = plain_map(&old.prefs);
    if !plain.is_empty() {
        k.state.shared = plenty_ui::shared::Shared::from_prefs(&plain);
        k.state.lock = plenty_ui::lock::Lock::from_prefs(&plain);
    }
    for (key, v) in &plain {
        if is_files_key(key) {
            k.state.settings.insert(key.clone(), v.clone());
            r.settings += 1;
        }
    }
    r.clouds = old.clouds.len();
    k.state.clouds = old.clouds;
    k.state.removed = old.removed;
    k.state.own.rev = old.rev;
    // 0.20.4 sent nothing yet for a phone that never synced (rev 0): everything waits to be sent, as 0.20.4
    k.state.own.dirty = old.dirty || old.rev == 0;
    k.state.host_keys = old.host_keys;
    k.state.books = old.books;
    k.state
        .carried
        .insert("parcels".into(), Value::Object(plain_map(&old.parcels)));
    k.state
        .carried
        .insert("localsend".into(), Value::Object(plain_map(&old.localsend)));
    // the bin: 0.20.4's files, with the day they went in
    if let Ok(text) = std::fs::read_to_string(app.join("files").join(BIN_FILE)) {
        if let Ok(entries) = read_bin(&text) {
            for e in entries.into_iter().filter(|e| e.kind == files::bin::KIND) {
                k.store.take_in(&TakenIn {
                    collection: BIN.into(),
                    id: e.id.clone(),
                    rev: 0,
                    deleted: true,
                    deleted_at: Some(e.at),
                    waiting: false,
                    data: json!({"title": e.title, "detail": e.detail, "data": e.data, "at": e.at}),
                })?;
                r.binned += 1;
            }
        }
    }
    k.state.welcomed = r.found;
    k.state.taken_over = true;
    k.save_state()?;
    phone.log(&format!(
        "takeover: {} settings, {} clouds, {} in the bin",
        r.settings, r.clouds, r.binned
    ));
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;
    use std::fs;

    #[test]
    fn takes_over_0_20_4() {
        let d = tempfile::tempdir().unwrap();
        let sp = d.path().join("shared_prefs");
        fs::create_dir_all(&sp).unwrap();
        let td = concat!(env!("CARGO_MANIFEST_DIR"), "/../files/testdata/");
        for f in [
            "Prefs.xml",
            "plenty_files_clouds.xml",
            "plenty_files_sync.xml",
            "plenty_files_host_keys.xml",
            "plenty_files_books.xml",
        ] {
            fs::copy(format!("{td}{f}"), sp.join(f)).unwrap();
        }
        fs::create_dir_all(d.path().join("files")).unwrap();
        fs::write(
            d.path().join("files/plenty_recycle_bin.json"),
            r#"[{"id":"b1","kind":"file","title":"a.pdf","detail":"/storage/emulated/0/Download","at":1797000000000,"data":"{\"from\":\"\\/storage\\/emulated\\/0\\/Download\\/a.pdf\",\"held\":\"\\/x\\/bin\\/b1\\/a.pdf\",\"dir\":false}"},{"id":"n1","kind":"note","title":"x","detail":"","at":1,"data":"{}"}]"#,
        )
        .unwrap();
        let phone = Fake::new(d.path().to_path_buf());
        let mut k = Kept::open(&phone).unwrap();
        let r = run(&phone, &mut k).unwrap();
        assert!(r.found);
        assert_eq!(r.clouds, 2);
        assert_eq!(r.binned, 1);
        assert!(k.on(files::settings::SHOW_HIDDEN));
        assert!(!k.on(files::settings::PRESS_BACK_TWICE));
        assert_eq!(k.number(files::settings::LARGE_MB, 0), 250);
        assert_eq!(k.text(files::settings::SCAN_LOOK), "GREY");
        assert_eq!(k.sort_for("/storage/emulated/0/Download"), 1028);
        assert_eq!(k.sort_for("/elsewhere"), 32769);
        assert_eq!(k.favourites().len(), 2);
        let b = k.bin();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].held.from, "/storage/emulated/0/Download/a.pdf");
        assert_eq!(b[0].at, 1797000000000);
        assert!(k.state.welcomed);
        // once only
        assert_eq!(run(&phone, &mut k).unwrap(), Report::default());
        let again = Kept::open(&phone).unwrap();
        assert!(again.state.taken_over);
        assert_eq!(again.state.clouds.len(), 2);
    }
}
