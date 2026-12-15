//! A phone for tests: a fixed time and zone, a folder of its own, and a record of what was asked.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::phone::Phone;

/// A pretend phone.
pub struct Fake {
    /// Now (ms).
    pub now: RefCell<i64>,
    /// The time zone.
    pub zone: String,
    /// The app's folder.
    pub dir: PathBuf,
    /// Secrets kept.
    pub secrets: RefCell<BTreeMap<String, String>>,
    /// Jobs asked for.
    pub jobs: RefCell<Vec<String>>,
    /// Lines logged.
    pub logged: RefCell<Vec<String>>,
}

impl Fake {
    /// A phone with its app folder at `dir`, on 15 December 2026 at noon in Brisbane.
    pub fn new(dir: PathBuf) -> Fake {
        Fake {
            now: RefCell::new(1_797_300_000_000),
            zone: "Australia/Brisbane".into(),
            dir,
            secrets: RefCell::new(BTreeMap::new()),
            jobs: RefCell::new(Vec::new()),
            logged: RefCell::new(Vec::new()),
        }
    }
}

impl Phone for Fake {
    fn now(&self) -> i64 {
        *self.now.borrow()
    }
    fn zone(&self) -> String {
        self.zone.clone()
    }
    fn seed(&self) -> Vec<u8> {
        vec![7; 32]
    }
    fn app_dir(&self) -> Option<PathBuf> {
        Some(self.dir.clone())
    }
    fn keep_secret(&self, name: &str, value: Option<&str>) {
        match value {
            Some(v) => self.secrets.borrow_mut().insert(name.into(), v.into()),
            None => self.secrets.borrow_mut().remove(name),
        };
    }
    fn places(&self) -> Vec<plenty_shell::storage::Place> {
        vec![plenty_shell::storage::Place {
            kind: plenty_shell::storage::PlaceKind::Phone,
            description: String::new(),
            path: self.dir.join("storage").to_string_lossy().into_owned(),
            volume: "external_primary".into(),
            total: 64_000_000_000,
            free: 41_200_000_000,
            read_only: false,
        }]
    }
    fn app_drive_dirs(&self) -> Vec<String> {
        vec![self
            .dir
            .join("storage/Android/data/org.plentysoftware.files/files")
            .to_string_lossy()
            .into_owned()]
    }
    fn media_changed(&self, paths: &[String]) {
        self.logged
            .borrow_mut()
            .push(format!("media {}", paths.len()));
    }
    fn secret(&self, name: &str) -> Option<String> {
        self.secrets.borrow().get(name).cloned()
    }
    fn run_job(&self, job: &str, _network: bool) {
        self.jobs.borrow_mut().push(job.into());
    }
    fn log(&self, line: &str) {
        self.logged.borrow_mut().push(line.into());
    }
}
