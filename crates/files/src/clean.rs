//! Clean's rules (0.20.4's `Cleaner`), with nothing deleted here: what may be looked at, what counts as junk, old
//! screenshots and downloads, large files, and duplicates (same size, then the first 64 KB, then the whole file),
//! with the oldest copy of each never ticked, so one always stays. The looking through files is the app logic's.

use std::collections::HashMap;

use crate::size;
use crate::words::{count, fill, w};

/// A day in ms.
pub const DAY: i64 = 24 * 3600 * 1000;
/// How much of a file is hashed first.
pub const START: u64 = 64 * 1024;

/// The lists Clean makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Thumbnails, leftover temp files, empty folders.
    Junk,
    /// Files saved more than once.
    Duplicates,
    /// Large files not opened in 3 months.
    Large,
    /// Old screenshots.
    Screenshots,
    /// Old downloads.
    Downloads,
    /// APKs for apps already installed.
    Apks,
}

impl Kind {
    /// Clean's rows in order (App caches is Android's own, after these).
    pub const ALL: [Kind; 6] = [
        Kind::Junk,
        Kind::Duplicates,
        Kind::Large,
        Kind::Screenshots,
        Kind::Downloads,
        Kind::Apks,
    ];

    /// Its id.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Junk => "junk",
            Kind::Duplicates => "duplicates",
            Kind::Large => "large",
            Kind::Screenshots => "screenshots",
            Kind::Downloads => "downloads",
            Kind::Apks => "apks",
        }
    }

    /// The kind with an id.
    pub fn of_id(id: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.id() == id)
    }

    /// Its title.
    pub fn title(self) -> String {
        w(match self {
            Kind::Junk => "f_clean_junk",
            Kind::Duplicates => "f_clean_duplicates",
            Kind::Large => "f_clean_large",
            Kind::Screenshots => "f_clean_screenshots",
            Kind::Downloads => "f_clean_downloads",
            Kind::Apks => "f_clean_apks",
        })
    }

    /// Its icon.
    pub fn icon(self) -> &'static str {
        match self {
            Kind::Junk => "fl-clean",
            Kind::Duplicates => "fl-duplicate",
            Kind::Large => "fl-large",
            Kind::Screenshots => "fl-screenshot",
            Kind::Downloads => "fl-download",
            Kind::Apks => "fl-apps",
        }
    }
}

/// Clean's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rules {
    /// Large file size in MB.
    pub large_mb: i64,
    /// Old screenshots after, in days.
    pub screens_days: i64,
    /// Old downloads after, in days.
    pub downloads_days: i64,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            large_mb: 100,
            screens_days: 30,
            downloads_days: 90,
        }
    }
}

/// Never inside Android/ near the top (other apps' storage), or in a hidden folder.
pub fn safe_to_touch(path: &str) -> bool {
    let parts: Vec<&str> = path.split('/').collect();
    if parts
        .iter()
        .take(5)
        .any(|p| p.eq_ignore_ascii_case("Android"))
    {
        return false;
    }
    let folders = parts.len().saturating_sub(1);
    !parts.iter().take(folders).any(|p| p.starts_with('.'))
}

/// A screenshot: in a Screenshots, Screen recordings or ScreenRecords folder.
pub fn is_screenshot(path: &str) -> bool {
    let parent = path.rsplit('/').nth(1).unwrap_or("").to_lowercase();
    matches!(
        parent.as_str(),
        "screenshots" | "screen recordings" | "screenrecords"
    )
}

/// A half-finished download left behind (.tmp, .part, .crdownload).
pub fn is_leftover(name: &str) -> bool {
    let n = name.to_lowercase();
    n.ends_with(".tmp") || n.ends_with(".part") || n.ends_with(".crdownload")
}

/// The thumbnail caches the gallery rebuilds, under the phone's storage.
pub const THUMBNAIL_FOLDERS: [&str; 3] = [
    "DCIM/.thumbnails",
    "Pictures/.thumbnails",
    "Movies/.thumbnails",
];
/// The standard folders whose empty sub-folders count as junk (never the folders themselves).
pub const STANDARD_FOLDERS: [&str; 6] = [
    "Download",
    "Documents",
    "Pictures",
    "DCIM",
    "Music",
    "Movies",
];

/// A file found on the phone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Where it is.
    pub path: String,
    /// Its size.
    pub size: u64,
    /// When it last changed, in ms.
    pub modified: i64,
}

/// A file on one of Clean's lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Where it is.
    pub path: String,
    /// Its size.
    pub size: u64,
    /// When it last changed.
    pub modified: i64,
    /// Ticked to start with.
    pub ticked: bool,
    /// Its duplicate group (0 for none).
    pub group: u32,
}

impl Found {
    fn of(e: &Entry, ticked: bool, group: u32) -> Found {
        Found {
            path: e.path.clone(),
            size: e.size,
            modified: e.modified,
            ticked,
            group,
        }
    }
}

/// Large files (none ticked): at least the size, not changed in 90 days, biggest first.
pub fn large(files: &[Entry], rules: Rules, now: i64) -> Vec<Found> {
    let min = rules.large_mb.max(1) as u64 * 1024 * 1024;
    let mut l: Vec<&Entry> = files
        .iter()
        .filter(|e| e.size >= min && now - e.modified > 90 * DAY)
        .collect();
    l.sort_by_key(|e| std::cmp::Reverse(e.size));
    l.into_iter().map(|e| Found::of(e, false, 0)).collect()
}

/// Old screenshots (ticked), oldest first.
pub fn screenshots(files: &[Entry], rules: Rules, now: i64) -> Vec<Found> {
    let cut = now - rules.screens_days * DAY;
    let mut l: Vec<&Entry> = files
        .iter()
        .filter(|e| is_screenshot(&e.path) && e.modified < cut)
        .collect();
    l.sort_by_key(|e| e.modified);
    l.into_iter().map(|e| Found::of(e, true, 0)).collect()
}

/// Old downloads (none ticked), oldest first.
pub fn downloads(files: &[Entry], downloads_dir: &str, rules: Rules, now: i64) -> Vec<Found> {
    let dir = format!("{}/", downloads_dir.trim_end_matches('/').to_lowercase());
    let cut = now - rules.downloads_days * DAY;
    let mut l: Vec<&Entry> = files
        .iter()
        .filter(|e| e.path.to_lowercase().starts_with(&dir) && e.modified < cut)
        .collect();
    l.sort_by_key(|e| e.modified);
    l.into_iter().map(|e| Found::of(e, false, 0)).collect()
}

/// Files that could be duplicates: at least 1 KB, sharing their size with another. The logic hashes these.
pub fn same_size(files: &[Entry]) -> Vec<Vec<&Entry>> {
    let mut by: HashMap<u64, Vec<&Entry>> = HashMap::new();
    for e in files.iter().filter(|e| e.size >= 1024) {
        by.entry(e.size).or_default().push(e);
    }
    let mut groups: Vec<Vec<&Entry>> = by.into_values().filter(|g| g.len() > 1).collect();
    groups.sort_by_key(|g| g.first().map(|e| e.path.clone()));
    groups
}

/// Duplicates from files already grouped by identical contents: each group's oldest copy unticked, the rest ticked.
pub fn duplicates(groups: &[Vec<Entry>]) -> Vec<Found> {
    let mut out = Vec::new();
    let mut n = 0;
    for g in groups.iter().filter(|g| g.len() > 1) {
        n += 1;
        let mut copies: Vec<&Entry> = g.iter().collect();
        copies.sort_by_key(|e| e.modified);
        for (i, e) in copies.into_iter().enumerate() {
            out.push(Found::of(e, i > 0, n));
        }
    }
    out
}

/// Whether a choice keeps at least one copy of every duplicate group (Move to bin is refused otherwise).
pub fn keeps_one_of_each(list: &[Found]) -> bool {
    let mut groups: HashMap<u32, (usize, usize)> = HashMap::new();
    for f in list.iter().filter(|f| f.group > 0) {
        let g = groups.entry(f.group).or_default();
        g.0 += 1;
        if f.ticked {
            g.1 += 1;
        }
    }
    groups.values().all(|(all, ticked)| ticked < all)
}

/// The ticked total size and count.
pub fn ticked(list: &[Found]) -> (usize, u64) {
    list.iter()
        .filter(|f| f.ticked)
        .fold((0, 0), |(n, s), f| (n + 1, s + f.size))
}

/// A row's line, with the person's numbers ("12 files over 100 MB you haven't opened in 3 months (1.2 GB).").
pub fn line(kind: Kind, list: &[Found], rules: Rules) -> String {
    let n = list.len();
    let total: u64 = list.iter().map(|f| f.size).sum();
    let s = size::words(total as i64);
    let n_s = n.to_string();
    match kind {
        Kind::Junk => fill("f_clean_junk_body", &[&s]),
        Kind::Duplicates => fill("f_clean_duplicates_body", &[&n_s, &s]),
        Kind::Large => fill(
            "fn_clean_large_body",
            &[&n_s, &mb_words(rules.large_mb), &s],
        ),
        Kind::Screenshots => fill(
            "fn_clean_screens_body",
            &[&n_s, &rules.screens_days.to_string(), &s],
        ),
        Kind::Downloads => fill(
            "fn_clean_downloads_body",
            &[&n_s, &rules.downloads_days.to_string(), &s],
        ),
        Kind::Apks => fill("f_clean_apks_body", &[&n_s, &s]),
    }
}

/// A large file size as Settings shows it: "100 MB", "1 GB".
pub fn mb_words(mb: i64) -> String {
    if mb >= 1024 && mb % 1024 == 0 {
        format!("{} GB", mb / 1024)
    } else {
        format!("{mb} MB")
    }
}

/// "Moved 14 files to the bin (620 MB)."
pub fn done_words(n: usize, bytes: u64) -> String {
    fill(
        "f_clean_done",
        &[&n.to_string(), &size::words(bytes as i64)],
    )
}

/// "3 copies", for a duplicate group.
pub fn copies_words(n: usize) -> String {
    count("fn_copies", n as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(path: &str, size: u64, modified: i64) -> Entry {
        Entry {
            path: path.into(),
            size,
            modified,
        }
    }

    #[test]
    fn where_clean_looks() {
        assert!(!safe_to_touch("/storage/emulated/0/Android/data/x/f"));
        assert!(!safe_to_touch("/storage/emulated/0/.hidden/f"));
        assert!(safe_to_touch("/storage/emulated/0/Download/.f"));
        assert!(safe_to_touch("/storage/emulated/0/a/b/c/d/Android/x"));
        assert!(is_screenshot("/s/DCIM/Screenshots/a.png"));
        assert!(!is_screenshot("/s/DCIM/Camera/a.png"));
        assert!(is_leftover("film.CRDOWNLOAD"));
    }

    #[test]
    fn lists() {
        let now = 400 * DAY;
        let files = vec![
            e("/s/Pictures/Screenshots/old.png", 10, 0),
            e("/s/Pictures/Screenshots/new.png", 10, now),
            e("/s/Download/big.iso", 200 * 1024 * 1024, DAY),
            e("/s/Download/bigger.iso", 300 * 1024 * 1024, DAY),
            e("/s/Movies/big.mp4", 300 * 1024 * 1024, now),
        ];
        let r = Rules::default();
        assert_eq!(screenshots(&files, r, now).len(), 1);
        let l = large(&files, r, now);
        assert_eq!(
            l.iter().map(|f| f.path.as_str()).collect::<Vec<_>>(),
            ["/s/Download/bigger.iso", "/s/Download/big.iso"]
        );
        assert!(l.iter().all(|f| !f.ticked));
        assert_eq!(downloads(&files, "/s/Download/", r, now).len(), 2);
        assert!(line(Kind::Large, &l, r).starts_with("2 files over 100 MB"));
        assert_eq!(
            line(
                Kind::Screenshots,
                &l[..1],
                Rules {
                    screens_days: 7,
                    ..r
                }
            ),
            "1 screenshots older than 7 days (314.6 MB)."
        );
    }

    #[test]
    fn one_copy_always_stays() {
        let g = vec![vec![e("/a", 2000, 5), e("/b", 2000, 1), e("/c", 2000, 9)]];
        let d = duplicates(&g);
        assert_eq!(
            d.iter()
                .filter(|f| !f.ticked)
                .map(|f| f.path.as_str())
                .collect::<Vec<_>>(),
            ["/b"]
        );
        assert!(keeps_one_of_each(&d));
        let mut all = d.clone();
        all.iter_mut().for_each(|f| f.ticked = true);
        assert!(!keeps_one_of_each(&all));
        assert_eq!(ticked(&d), (2, 4000));
        let files = [
            e("/x", 2000, 0),
            e("/y", 2000, 0),
            e("/z", 10, 0),
            e("/w", 10, 0),
        ];
        assert_eq!(same_size(&files).len(), 1);
    }
}
