//! What Files' logic asks of the phone. On Android the app answers through Plenty Core's shell; in tests, [`Fake`]
//! answers and remembers what was asked. Everything has a harmless default.
//!
//! [`Fake`]: crate::fake::Fake

use std::cell::Cell;
use std::path::PathBuf;

use plenty_shell::storage::{Place, PlaceKind};
use sha2::{Digest, Sha256};

/// The phone, as Files' logic sees it.
pub trait Phone {
    /// Now, in ms since 1970.
    fn now(&self) -> i64;
    /// The phone's time zone (an IANA name, "Australia/Brisbane").
    fn zone(&self) -> String;
    /// Random bytes for new ids.
    fn seed(&self) -> Vec<u8>;
    /// The app's own folder (holding 0.20.4's `files/` and `shared_prefs/`), or None on a computer.
    fn app_dir(&self) -> Option<PathBuf>;
    /// Where the Rust app keeps its store (`files/rust` in the app's folder).
    fn data_dir(&self) -> Option<PathBuf> {
        self.app_dir().map(|d| d.join("files").join("rust"))
    }
    /// The safe folder (0.20.4's `files/Safe folder`, left exactly where it is).
    fn safe_dir(&self) -> Option<PathBuf> {
        self.app_dir().map(|d| d.join("files").join("Safe folder"))
    }
    /// The storage places mounted now, this phone first.
    fn places(&self) -> Vec<Place> {
        Vec::new()
    }
    /// The app's own folder on each drive (Android's `getExternalFilesDirs`), where the bin is kept.
    fn app_drive_dirs(&self) -> Vec<String> {
        Vec::new()
    }
    /// Whether All files access is allowed.
    fn all_files(&self) -> bool {
        true
    }
    /// Tells Android's media index these files changed or went.
    fn media_changed(&self, _paths: &[String]) {}
    /// Whether an APK on the phone is for an app already installed at the same or a newer version.
    fn apk_installed(&self, _path: &str) -> bool {
        false
    }
    /// A sealed secret in 0.20.4's `plenty_files_secrets` (a cloud's password under `secret_<id>`).
    fn secret(&self, _name: &str) -> Option<String> {
        None
    }
    /// Keeps (or forgets, with None) a sealed secret in `plenty_files_secrets`.
    fn keep_secret(&self, _name: &str, _value: Option<&str>) {}
    /// Runs a background job soon (a sync after a change), on a network when `network`.
    fn run_job(&self, _job: &str, _network: bool) {}
    /// The network (None on a computer without one).
    fn http(&self) -> Option<std::sync::Arc<dyn plenty_sync::http::Http>> {
        None
    }
    /// A line in the phone's log: ids and counts only, never a file's name.
    fn log(&self, _line: &str) {}
}

/// This phone's own storage (the first place, or Android's usual path).
pub fn phone_root(phone: &dyn Phone) -> String {
    phone
        .places()
        .into_iter()
        .find(|p| p.kind == PlaceKind::Phone)
        .map_or_else(|| "/storage/emulated/0".to_string(), |p| p.path)
}

/// The phone's time zone, as jiff knows it (UTC when the name isn't known).
pub fn tz(phone: &dyn Phone) -> jiff::tz::TimeZone {
    jiff::tz::TimeZone::get(&phone.zone()).unwrap_or(jiff::tz::TimeZone::UTC)
}

static RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// New ids (UUIDs, as 0.20.4's) from the phone's random source.
pub struct Ids {
    seed: Vec<u8>,
    now: i64,
    n: Cell<u64>,
}

impl Ids {
    /// Ids for this moment.
    pub fn new(phone: &dyn Phone) -> Ids {
        Ids {
            seed: phone.seed(),
            now: phone.now(),
            n: Cell::new(0),
        }
    }

    /// The next id, as a version-4 UUID.
    pub fn next(&self) -> String {
        let n = self.n.get();
        self.n.set(n + 1);
        let run = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut h = Sha256::new();
        h.update(&self.seed);
        h.update(self.now.to_le_bytes());
        h.update(n.to_le_bytes());
        h.update(run.to_le_bytes());
        let mut b: [u8; 16] = [0; 16];
        b.copy_from_slice(h.finalize().get(..16).unwrap_or(&[0; 16]));
        b[6] = (b[6] & 0x0F) | 0x40;
        b[8] = (b[8] & 0x3F) | 0x80;
        let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
        format!(
            "{}-{}-{}-{}-{}",
            hex.get(0..8).unwrap_or(""),
            hex.get(8..12).unwrap_or(""),
            hex.get(12..16).unwrap_or(""),
            hex.get(16..20).unwrap_or(""),
            hex.get(20..32).unwrap_or("")
        )
    }

    /// A closure handing out ids.
    pub fn maker(&self) -> impl FnMut() -> String + '_ {
        move || self.next()
    }
}

/// The background jobs.
pub mod jobs {
    /// Plenty Connect's sync.
    pub const SYNC: &str = "sync";
    /// Sync with your other devices and through a folder (0.20.4's "plenty-other-sync").
    pub const OTHER: &str = "other_sync";
}

/// A day and time in words for lists ("11 December", or "11 December 2025" in another year).
pub fn day_words(phone: &dyn Phone, ms: i64) -> String {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let z = tz(phone);
    let (Ok(t), Ok(now)) = (
        jiff::Timestamp::from_millisecond(ms),
        jiff::Timestamp::from_millisecond(phone.now()),
    ) else {
        return String::new();
    };
    let d = t.to_zoned(z.clone()).date();
    let this_year = now.to_zoned(z).date().year();
    let month = MONTHS
        .get(usize::try_from(d.month() - 1).unwrap_or(0))
        .copied()
        .unwrap_or("");
    if d.year() == this_year {
        format!("{} {month}", d.day())
    } else {
        format!("{} {month} {}", d.day(), d.year())
    }
}
