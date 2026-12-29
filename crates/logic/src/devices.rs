//! Sync with another device and through a folder (0.20.4's `PlentySync.settingsSource()`), through Plenty Core's
//! runner (`plenty_sync::phone::runner`): collection `settings` holds one record, `settings`, the settings file
//! (exactly [`crate::data::settings_json`]), the same id on every device, so the newest change wins. This phone's
//! own settings never go, and settings are never deleted by another device. Saved clouds and files don't travel
//! this way (as 0.20.4). A Kotlin 0.20.4 phone and this one pair both ways.

use std::sync::{Mutex, MutexGuard};

use plenty_sync::phone::core::{Records, Store as SyncStore};
use serde_json::{Map, Value};

use crate::keep::Kept;
use crate::phone::Phone;

/// The app's key, as other devices know it (0.20.4's `Connect.appKey`).
pub const APP: &str = crate::APP;
/// The one collection, and the one record's id.
pub const SETTINGS: &str = "settings";
/// The background job.
pub const JOB: &str = crate::phone::jobs::OTHER;

/// Files' one record for the runner.
pub struct FilesRecords<'a> {
    kept: &'a Mutex<Kept>,
    changed: Mutex<bool>,
}

impl<'a> FilesRecords<'a> {
    /// The record now.
    pub fn new(kept: &'a Mutex<Kept>) -> FilesRecords<'a> {
        FilesRecords {
            kept,
            changed: Mutex::new(false),
        }
    }

    fn t(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether another device changed anything here.
    pub fn did_change(&self) -> bool {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl SyncStore for FilesRecords<'_> {
    fn records(&self, collection: &str) -> Result<Records, String> {
        if collection != SETTINGS {
            return Ok(Vec::new());
        }
        let v = crate::data::settings_json(&self.t());
        let data = v.as_object().cloned().unwrap_or_default();
        Ok(vec![(SETTINGS.to_string(), data)])
    }

    fn shared_id_of(
        &self,
        _collection: &str,
        _local: &str,
        _data: &Map<String, Value>,
    ) -> Option<String> {
        Some(SETTINGS.to_string())
    }

    fn write(
        &self,
        collection: &str,
        _local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String> {
        if collection != SETTINGS {
            return Ok(None);
        }
        let n = crate::data::take_settings(&mut self.t(), &Value::Object(data.clone()));
        if n > 0 {
            *self.changed.lock().unwrap_or_else(|e| e.into_inner()) = true;
        }
        Ok(Some(SETTINGS.to_string()))
    }

    /// Settings are never deleted: the next change on either device sends them again.
    fn delete(&self, _collection: &str, _local: &str) -> Result<(), String> {
        Ok(())
    }
}

/// Files' side of one sync with your other devices and the folder, away from the screen.
#[allow(clippy::too_many_arguments)]
pub fn run<'f>(
    phone: &dyn Phone,
    kept: &Mutex<Kept>,
    keep: &plenty_sync::phone::keep::Keep,
    nearby: &dyn plenty_sync::phone::runner::Nearby,
    open_folder: &dyn Fn(&str) -> Option<Box<dyn plenty_sync::phone::folder::Folder + 'f>>,
    backup_password: &dyn Fn() -> Option<String>,
    name: &str,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    use plenty_sync::phone::runner::{self, App};
    let now = phone.now();
    let store = FilesRecords::new(kept);
    let app = App {
        app: APP,
        name,
        collections: vec![SETTINGS.to_string()],
        store: &store,
        phone: true,
        folder: true,
        files: false,
    };
    let clock = || {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| i64::try_from(d.as_millis()).unwrap_or(now))
            .unwrap_or(now)
    };
    let ran = runner::run(
        keep,
        &app,
        nearby,
        open_folder,
        backup_password,
        listen_ms,
        manual,
        &clock,
    );
    phone.log(&format!(
        "other sync: {} changed",
        ran.changed + usize::from(store.did_change())
    ));
    ran
}

/// When the next background round should run, in seconds from now (at the next whole interval on the clock, so
/// paired devices meet), if anything is set up.
pub fn next_in(
    phone: &dyn Phone,
    keep: &plenty_sync::phone::keep::Keep,
    minutes: i64,
) -> Option<i64> {
    keep.is_set_up(phone.now())
        .then_some(plenty_sync::phone::runner::delay_to_slot(phone.now(), minutes.max(15)) / 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_settings_record_both_ways() {
        let (ad, bd) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let mut a = Kept::open_in(ad.path()).unwrap();
        a.set(files::settings::SHOW_HIDDEN, Value::Bool(true));
        a.set(
            files::settings::SHARE_NAME,
            Value::String("Sam's phone".into()),
        );
        let a = Mutex::new(a);
        let b = Mutex::new(Kept::open_in(bd.path()).unwrap());
        let (ra, rb) = (FilesRecords::new(&a), FilesRecords::new(&b));
        let recs = ra.records(SETTINGS).unwrap();
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].0, SETTINGS);
        assert_eq!(
            ra.shared_id_of(SETTINGS, "settings", &recs[0].1),
            Some(SETTINGS.into())
        );
        assert!(ra.records("other").unwrap().is_empty());
        assert_eq!(
            rb.write(SETTINGS, None, &recs[0].1).unwrap(),
            Some(SETTINGS.into())
        );
        assert!(rb.did_change());
        let bk = b.lock().unwrap();
        assert!(bk.on(files::settings::SHOW_HIDDEN));
        // this phone's own name stays here
        assert_ne!(bk.text(files::settings::SHARE_NAME), "Sam's phone");
        drop(bk);
        rb.delete(SETTINGS, SETTINGS).unwrap();
        assert_eq!(rb.records(SETTINGS).unwrap().len(), 1);
    }
}
