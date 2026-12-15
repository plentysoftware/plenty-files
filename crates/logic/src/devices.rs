//! Sync with another device and Sync through a folder (0.20.4's `PlantsSyncSource`, handover §7.4), through Plenty
//! Core's runner: your own homes and spots, and your plants with their journals, progress and photos, in the same
//! records as 0.20.4's (photos by hash; a plant's home and parent by this phone's ids, renamed between devices by the
//! runner). Only your own: the household's come from Plenty Connect, and a phone that keeps homes or plants on
//! Plenty Connect doesn't also send them this way. Deletes go to the bin. A 0.20.4 phone and this one pair both ways.

use std::io::Read;
use std::sync::{Mutex, MutexGuard};

use plants::sync::{self as rules, HOMES, PLANTS};
use plenty_sync::phone::core::{FileRef, Records, Store as SyncStore};
use serde_json::{Map, Value};

use crate::keep::Kept;
use crate::phone::{Ids, Phone};

/// The app's name for the runner.
pub const APP: &str = "plants";
/// The background job.
pub const JOB: &str = crate::phone::jobs::OTHER;

/// Plants' records as the runner sees them.
pub struct PlantsRecords<'a> {
    kept: &'a Mutex<Kept>,
    now: i64,
    seed: Vec<u8>,
    joined: bool,
    changed: Mutex<bool>,
}

impl<'a> PlantsRecords<'a> {
    /// The records, `joined` when this phone is on Plenty Connect.
    pub fn new(kept: &'a Mutex<Kept>, phone: &dyn Phone, joined: bool) -> PlantsRecords<'a> {
        PlantsRecords {
            kept,
            now: phone.now(),
            seed: phone.seed(),
            joined,
            changed: Mutex::new(false),
        }
    }

    fn t(&self) -> MutexGuard<'_, Kept> {
        self.kept.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn mark(&self) {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner()) = true;
    }

    /// Whether anything here changed.
    pub fn did_change(&self) -> bool {
        *self.changed.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn on_server(&self, t: &Kept, collection: &str) -> bool {
        self.joined
            && match collection {
                HOMES => t.state.own.send_homes,
                _ => t.state.own.send_plants,
            }
    }

    fn new_id(&self) -> String {
        struct Seeded<'s>(&'s [u8], i64);
        impl Phone for Seeded<'_> {
            fn now(&self) -> i64 {
                self.1
            }
            fn zone(&self) -> String {
                String::new()
            }
            fn seed(&self) -> Vec<u8> {
                self.0.to_vec()
            }
            fn app_dir(&self) -> Option<std::path::PathBuf> {
                None
            }
        }
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(self.now);
        Ids::new(&Seeded(&self.seed, nanos)).next()
    }
}

impl SyncStore for PlantsRecords<'_> {
    fn records(&self, collection: &str) -> Result<Records, String> {
        let mut t = self.t();
        Ok(match collection {
            HOMES => t
                .homes
                .iter()
                .map(|h| (h.id.clone(), rules::device_home(h)))
                .collect(),
            PLANTS => {
                let plants = t.plants.clone();
                plants
                    .iter()
                    .map(|p| {
                        (
                            p.id.clone(),
                            rules::device_plant(p, &mut |n| t.photo_hash(n)),
                        )
                    })
                    .collect()
            }
            _ => Vec::new(),
        })
    }

    fn include(&self, collection: &str, local: &str, _data: &Map<String, Value>) -> bool {
        let t = self.t();
        if self.on_server(&t, collection) {
            return false;
        }
        match collection {
            HOMES => t.home(local).is_some_and(|h| h.remote.is_mine()),
            PLANTS => t
                .plant(local)
                .is_some_and(|p| p.remote.is_mine() && !p.view_only),
            _ => false,
        }
    }

    fn write(
        &self,
        collection: &str,
        local: Option<&str>,
        data: &Map<String, Value>,
    ) -> Result<Option<String>, String> {
        let mut t = self.t();
        let now = self.now;
        match collection {
            HOMES => {
                let old = local.and_then(|id| t.home(id).cloned());
                if old.as_ref().is_some_and(|h| !h.remote.is_mine()) {
                    return Ok(None);
                }
                let id = local.map(str::to_string).unwrap_or_else(|| self.new_id());
                let h = rules::home_from_device(data, &id, old.as_ref(), now);
                t.save_home(h, now).map_err(|p| p.0)?;
                self.mark();
                Ok(Some(id))
            }
            PLANTS => {
                let old = local.and_then(|id| t.plant(id).cloned());
                if old
                    .as_ref()
                    .is_some_and(|p| !p.remote.is_mine() || p.view_only)
                {
                    return Ok(None);
                }
                let id = local.map(str::to_string).unwrap_or_else(|| self.new_id());
                let p = {
                    let mut name_of =
                        |h: &str| t.photo_named(h).unwrap_or_else(|| rules::waiting_name(h));
                    rules::plant_from_device(data, &id, old.as_ref(), &mut name_of, now)
                };
                t.save_plant(p, now).map_err(|p| p.0)?;
                let _ = t.save_state();
                self.mark();
                Ok(Some(id))
            }
            _ => Ok(None),
        }
    }

    fn delete(&self, collection: &str, local: &str) -> Result<(), String> {
        let mut t = self.t();
        let now = self.now;
        match collection {
            HOMES if t.home(local).is_some_and(|h| h.remote.is_mine()) => {
                t.delete_home(local, now).map_err(|p| p.0)?;
                self.mark();
            }
            PLANTS if t.plant(local).is_some_and(|p| p.remote.is_mine()) => {
                t.delete_plant(local, now).map_err(|p| p.0)?;
                self.mark();
            }
            _ => {}
        }
        Ok(())
    }

    fn files(&self, collection: &str, data: &Map<String, Value>) -> Vec<FileRef> {
        if collection != PLANTS {
            return Vec::new();
        }
        rules::record_hashes(data)
            .into_iter()
            .map(|hash| FileRef {
                hash,
                size: -1,
                name: "image/jpeg".into(),
            })
            .collect()
    }

    fn open_file(&self, _collection: &str, file: &FileRef) -> Option<Box<dyn Read>> {
        let mut t = self.t();
        let name = t.photo_named(&file.hash)?;
        let f = std::fs::File::open(t.photo_path(&name)?).ok()?;
        Some(Box::new(f))
    }

    fn save_file(&self, _collection: &str, file: &FileRef, path: &std::path::Path) -> bool {
        let Ok(bytes) = std::fs::read(path) else {
            return false;
        };
        let mut t = self.t();
        let ok = t.keep_photo(&file.hash, &bytes).is_some();
        if ok {
            let _ = t.save_state();
            self.mark();
        }
        ok
    }
}

/// One sync with your other devices and the folder.
#[allow(clippy::too_many_arguments)]
pub fn run<'f>(
    phone: &dyn Phone,
    kept: &Mutex<Kept>,
    keep: &plenty_sync::phone::keep::Keep,
    nearby: &dyn plenty_sync::phone::runner::Nearby,
    open_folder: &dyn Fn(&str) -> Option<Box<dyn plenty_sync::phone::folder::Folder + 'f>>,
    backup_password: &dyn Fn() -> Option<String>,
    name: &str,
    joined: bool,
    listen_ms: i64,
    manual: bool,
) -> plenty_sync::phone::runner::Ran {
    use plenty_sync::phone::runner::{self, App};
    let now = phone.now();
    let store = PlantsRecords::new(kept, phone, joined);
    let app = App {
        app: APP,
        name,
        collections: vec![HOMES.to_string(), PLANTS.to_string()],
        store: &store,
        phone: true,
        folder: true,
        files: true,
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
    if ran.changed > 0 || store.did_change() {
        crate::widgets::changed(phone);
        if joined {
            phone.run_job(crate::phone::jobs::SYNC, true);
        }
    }
    phone.log(&format!("other sync: {} changed", ran.changed));
    ran
}

/// Plans the next sync with your other devices.
pub fn schedule(phone: &dyn Phone, keep: &plenty_sync::phone::keep::Keep, minutes: i64) {
    if keep.is_set_up(phone.now()) {
        let ms = plenty_sync::phone::runner::delay_to_slot(phone.now(), minutes.max(15));
        phone.run_later(JOB, ms / 1000);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::act;
    use crate::fake::Fake;
    use plants::library::Library;

    #[test]
    fn homes_and_plants_go_to_the_other_device() {
        let ta = tempfile::tempdir().unwrap();
        let tb = tempfile::tempdir().unwrap();
        let fa = Fake::new(ta.path().to_path_buf());
        let fb = Fake::new(tb.path().to_path_buf());
        let mut a = Kept::open(&fa).unwrap();
        let lib = Library::built_in();
        let h = act::add_home(&mut a, &fa, "Home").unwrap();
        act::add_plant(
            &mut a,
            &fa,
            &lib,
            act::NewPlant {
                name: "Basil".into(),
                home: h,
                ..Default::default()
            },
            "",
        )
        .unwrap();
        let a = Mutex::new(a);
        let b = Mutex::new(Kept::open(&fb).unwrap());
        let ra = PlantsRecords::new(&a, &fa, false);
        let rb = PlantsRecords::new(&b, &fb, false);
        for c in [HOMES, PLANTS] {
            for (id, data) in ra.records(c).unwrap() {
                assert!(ra.include(c, &id, &data));
                assert_eq!(
                    rb.write(c, Some(&id), &data).unwrap().as_deref(),
                    Some(id.as_str())
                );
            }
        }
        assert_eq!(b.lock().unwrap().plants[0].name, "Basil");
        assert!(rb.did_change());
        let id = b.lock().unwrap().plants[0].id.clone();
        rb.delete(PLANTS, &id).unwrap();
        assert!(b.lock().unwrap().plants.is_empty());
        // on Plenty Connect: nothing goes this way
        let ra2 = PlantsRecords::new(&a, &fa, true);
        let (id, data) = ra2.records(PLANTS).unwrap().remove(0);
        assert!(!ra2.include(PLANTS, &id, &data));
    }
}
