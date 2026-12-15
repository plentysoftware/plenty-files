//! Clean's look through the phone (handover §5.5, 0.20.4's `Cleaner.scan`), with nothing deleted: the files outside
//! Android/ and hidden folders, then each list by the engine's rules. Duplicates are checked by contents (SHA-256 of
//! the first 64 KB, then of the whole file), never by name.

use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::Path;

use files::clean::{self, Entry, Found, Kind, Rules};
use sha2::{Digest, Sha256};

use crate::fsops;
use crate::phone::{self, Phone};

/// What Clean found.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Found6 {
    /// Each list.
    pub lists: HashMap<Kind, Vec<Found>>,
}

impl Found6 {
    /// One list.
    pub fn list(&self, k: Kind) -> &[Found] {
        self.lists.get(&k).map_or(&[], Vec::as_slice)
    }

    /// What can go without losing anything (the ticked ones in every list).
    pub fn can_free(&self) -> u64 {
        Kind::ALL
            .iter()
            .map(|k| clean::ticked(self.list(*k)).1)
            .sum()
    }
}

fn hash(p: &Path, limit: u64) -> Option<String> {
    let mut f = fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut left = limit;
    while left > 0 {
        let want = usize::try_from(left.min(buf.len() as u64)).unwrap_or(buf.len());
        let n = f.read(buf.get_mut(..want)?).ok()?;
        if n == 0 {
            break;
        }
        h.update(buf.get(..n)?);
        left -= n as u64;
    }
    Some(files::misc::hex(&h.finalize()))
}

/// Groups of files with identical contents.
pub fn identical(files_list: &[Entry]) -> Vec<Vec<Entry>> {
    let mut out = Vec::new();
    for same in clean::same_size(files_list) {
        let mut by_start: HashMap<String, Vec<&Entry>> = HashMap::new();
        for e in same {
            if let Some(h) = hash(Path::new(&e.path), clean::START) {
                by_start.entry(h).or_default().push(e);
            }
        }
        for start in by_start.into_values().filter(|g| g.len() > 1) {
            let mut by_whole: HashMap<String, Vec<Entry>> = HashMap::new();
            for e in start {
                let h = if e.size <= clean::START {
                    Some("same".to_string())
                } else {
                    hash(Path::new(&e.path), u64::MAX)
                };
                if let Some(h) = h {
                    by_whole.entry(h).or_default().push(e.clone());
                }
            }
            out.extend(by_whole.into_values().filter(|g| g.len() > 1));
        }
    }
    out.sort_by_key(|g| g.first().map(|e| e.path.clone()));
    out
}

/// Junk under `root`: the gallery's thumbnail caches, leftover downloads more than a day old, empty folders in the
/// standard folders.
pub fn junk(root: &Path, now: i64) -> Vec<Found> {
    let mut out = Vec::new();
    let found = |p: &Path, size: u64, modified: i64| Found {
        path: p.to_string_lossy().into_owned(),
        size,
        modified,
        ticked: true,
        group: 0,
    };
    for t in clean::THUMBNAIL_FOLDERS {
        for i in fsops::list(&root.join(t), true, files::sort::BY_NAME).unwrap_or_default() {
            if !i.is_dir {
                out.push(found(Path::new(&i.path), i.size, i.modified));
            }
        }
    }
    for i in fsops::list(&root.join("Download"), true, files::sort::BY_NAME).unwrap_or_default() {
        if !i.is_dir && clean::is_leftover(&i.name) && now - i.modified > clean::DAY {
            out.push(found(Path::new(&i.path), i.size, i.modified));
        }
    }
    fn empties(dir: &Path, depth: usize, out: &mut Vec<(String, i64)>) {
        if depth > 4 {
            return;
        }
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.filter_map(Result::ok) {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() && !name.starts_with('.') {
                if fs::read_dir(&p)
                    .map(|mut r| r.next().is_none())
                    .unwrap_or(false)
                {
                    let m = fsops::item(&p).map_or(0, |i| i.modified);
                    out.push((p.to_string_lossy().into_owned(), m));
                } else {
                    empties(&p, depth + 1, out);
                }
            }
        }
    }
    for top in clean::STANDARD_FOLDERS {
        let mut e = Vec::new();
        empties(&root.join(top), 1, &mut e);
        for (p, m) in e {
            out.push(found(Path::new(&p), 0, m));
        }
    }
    out
}

/// Looks through the phone's own storage, saying a word now and then through `progress`.
pub fn scan(phone: &dyn Phone, rules: Rules, progress: &mut dyn FnMut(&str)) -> Found6 {
    let root_s = phone::phone_root(phone);
    let root = Path::new(&root_s);
    let now = phone.now();
    let mut entries = Vec::new();
    fsops::walk(root, false, &mut |p, meta| {
        let path = p.to_string_lossy().into_owned();
        // the rule counts folders from the storage's top, as on the phone
        let rel = p
            .strip_prefix(root)
            .map(|r| r.to_string_lossy().into_owned())
            .unwrap_or_default();
        if meta.len() > 0 && clean::safe_to_touch(&format!("/storage/emulated/0/{rel}")) {
            entries.push(Entry {
                path,
                size: meta.len(),
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                    .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0)),
            });
        }
        entries.len() < 300_000
    });
    let mut lists = HashMap::new();
    progress("junk");
    lists.insert(Kind::Junk, junk(root, now));
    lists.insert(Kind::Large, clean::large(&entries, rules, now));
    lists.insert(Kind::Screenshots, clean::screenshots(&entries, rules, now));
    lists.insert(
        Kind::Downloads,
        clean::downloads(
            &entries,
            &root.join("Download").to_string_lossy(),
            rules,
            now,
        ),
    );
    progress("apks");
    let apks: Vec<Found> = entries
        .iter()
        .filter(|e| e.path.to_lowercase().ends_with(".apk") && phone.apk_installed(&e.path))
        .map(|e| Found {
            path: e.path.clone(),
            size: e.size,
            modified: e.modified,
            ticked: true,
            group: 0,
        })
        .collect();
    lists.insert(Kind::Apks, apks);
    progress("duplicates");
    lists.insert(Kind::Duplicates, clean::duplicates(&identical(&entries)));
    Found6 { lists }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    #[test]
    fn looks_through_the_phone() {
        let d = tempfile::tempdir().unwrap();
        let phone = Fake::new(d.path().to_path_buf());
        let root = d.path().join("storage");
        fs::create_dir_all(root.join("Pictures/.thumbnails")).unwrap();
        fs::create_dir_all(root.join("Documents/empty")).unwrap();
        fs::create_dir_all(root.join("Download")).unwrap();
        fs::create_dir_all(root.join("Android/data/x")).unwrap();
        fs::write(root.join("Pictures/.thumbnails/t1"), b"thumb").unwrap();
        let big = vec![9u8; 70 * 1024];
        fs::write(root.join("Download/a.bin"), &big).unwrap();
        fs::write(root.join("Pictures/a copy.bin"), &big).unwrap();
        fs::write(root.join("Android/data/x/a.bin"), &big).unwrap();
        let mut other = big.clone();
        other[69 * 1024] = 1;
        fs::write(root.join("Documents/b.bin"), &other).unwrap();
        let found = scan(&phone, Rules::default(), &mut |_| {});
        assert_eq!(found.list(Kind::Junk).len(), 2);
        let dups = found.list(Kind::Duplicates);
        assert_eq!(dups.len(), 2);
        assert_eq!(dups.iter().filter(|f| f.ticked).count(), 1);
        assert!(found.can_free() >= 70 * 1024);
    }
}
