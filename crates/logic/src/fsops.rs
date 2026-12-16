//! Files on the phone (handover §12 step 3): folders listed and sorted as 0.20.4, hidden files, searching by name,
//! the categories and recent files, copying and moving a piece at a time (never holding a big file whole; a move on
//! the same drive is a rename), rename and new, the file bin (moved, not copied, into the app's own folder on the same
//! drive, then listed in the bin as kind `file`), Bring it back, and the safe folder. Android's media index is told
//! of every change.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use files::bin::{self, Held};
use files::kinds::{self, Category};
use files::paths;
use files::sort::{self, Sortable};

use crate::keep::{Kept, Problem};
use crate::phone::{Ids, Phone};

/// A piece read or written at a time while copying.
pub const PIECE: usize = 1024 * 1024;
/// The most a walk through the phone lists (search, categories, recent files).
pub const MAX_FOUND: usize = 2000;

/// A file or folder in a list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Its name.
    pub name: String,
    /// Where it is.
    pub path: String,
    /// A folder.
    pub is_dir: bool,
    /// Its size (a folder's is 0).
    pub size: u64,
    /// When it last changed, in ms.
    pub modified: i64,
    /// How many things a folder holds.
    pub children: usize,
}

impl Sortable for Item {
    fn name(&self) -> &str {
        &self.name
    }
    fn is_dir(&self) -> bool {
        self.is_dir
    }
    fn size(&self) -> i64 {
        i64::try_from(self.size).unwrap_or(i64::MAX)
    }
    fn modified(&self) -> i64 {
        self.modified
    }
}

fn ms(t: std::io::Result<std::time::SystemTime>) -> i64 {
    t.ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(0))
}

/// One file or folder as an [`Item`].
pub fn item(path: &Path) -> Option<Item> {
    let meta = fs::metadata(path).ok()?;
    let name = path.file_name()?.to_string_lossy().into_owned();
    let children = if meta.is_dir() {
        fs::read_dir(path).map(|r| r.count()).unwrap_or(0)
    } else {
        0
    };
    Some(Item {
        name,
        path: path.to_string_lossy().into_owned(),
        is_dir: meta.is_dir(),
        size: if meta.is_dir() { 0 } else { meta.len() },
        modified: ms(meta.modified()),
        children,
    })
}

/// A folder's contents, sorted (folders first), hidden ones left out unless asked for.
pub fn list(dir: &Path, show_hidden: bool, sorting: i64) -> Result<Vec<Item>, String> {
    let rd = fs::read_dir(dir).map_err(|_| "That folder couldn't be opened.".to_string())?;
    let mut out: Vec<Item> = rd
        .filter_map(Result::ok)
        .filter(|e| show_hidden || !e.file_name().to_string_lossy().starts_with('.'))
        .filter_map(|e| item(&e.path()))
        .collect();
    sort::sort(&mut out, sorting);
    Ok(out)
}

/// Walks under `root` (never into Android/data or Android/obb, never into hidden folders unless asked), handing each
/// file to `f` until it says stop. Folders deeper than 12 are left.
pub fn walk(root: &Path, show_hidden: bool, f: &mut dyn FnMut(&Path, &fs::Metadata) -> bool) {
    fn go(
        dir: &Path,
        depth: usize,
        show_hidden: bool,
        f: &mut dyn FnMut(&Path, &fs::Metadata) -> bool,
    ) -> bool {
        if depth > 12 {
            return true;
        }
        let Ok(rd) = fs::read_dir(dir) else {
            return true;
        };
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            if !show_hidden && name.starts_with('.') {
                continue;
            }
            let p = e.path();
            let Ok(meta) = fs::symlink_metadata(&p) else {
                continue;
            };
            if meta.file_type().is_symlink() {
                continue;
            }
            if meta.is_dir() {
                if name == "Android" && depth == 0 {
                    continue;
                }
                if !go(&p, depth + 1, show_hidden, f) {
                    return false;
                }
            } else if !f(&p, &meta) {
                return false;
            }
        }
        true
    }
    go(root, 0, show_hidden, f);
}

/// Files whose names hold `query` (any case), under `root`.
pub fn search(root: &Path, query: &str, show_hidden: bool) -> Vec<Item> {
    let q = query.trim().to_lowercase();
    let mut out = Vec::new();
    if q.is_empty() {
        return out;
    }
    walk(root, show_hidden, &mut |p, _| {
        if p.file_name()
            .is_some_and(|n| n.to_string_lossy().to_lowercase().contains(&q))
        {
            if let Some(i) = item(p) {
                out.push(i);
            }
        }
        out.len() < MAX_FOUND
    });
    out
}

/// Every file of a category under `root` (Downloads: the Download folder's), newest first.
pub fn category(root: &Path, cat: Option<Category>, show_hidden: bool) -> Vec<Item> {
    let mut out = Vec::new();
    let (base, cat) = match cat {
        Some(c) => (root.to_path_buf(), Some(c)),
        None => (root.join("Download"), None),
    };
    walk(&base, show_hidden, &mut |p, _| {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if cat.is_none_or(|c| kinds::category(&name) == c) {
            if let Some(i) = item(p) {
                out.push(i);
            }
        }
        out.len() < MAX_FOUND
    });
    out.sort_by_key(|i| std::cmp::Reverse(i.modified));
    out
}

/// How much each category takes up under `root`, and the Download folder's total.
pub fn category_sizes(root: &Path) -> (Vec<(Category, u64)>, u64) {
    let mut sizes: Vec<(Category, u64)> = Category::ALL.iter().map(|c| (*c, 0)).collect();
    let dl = root.join("Download");
    let mut downloads = 0;
    let mut seen = 0usize;
    walk(root, false, &mut |p, meta| {
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let c = kinds::category(&name);
        if let Some(s) = sizes.iter_mut().find(|(x, _)| *x == c) {
            s.1 += meta.len();
        }
        if p.starts_with(&dl) {
            downloads += meta.len();
        }
        seen += 1;
        seen < 500_000
    });
    (sizes, downloads)
}

/// The newest files under `root` (Recent files, family answer 69), newest first.
pub fn recent(root: &Path, limit: usize) -> Vec<Item> {
    let mut all: Vec<(i64, PathBuf)> = Vec::new();
    walk(root, false, &mut |p, meta| {
        all.push((ms(meta.modified()), p.to_path_buf()));
        all.len() < 200_000
    });
    all.sort_by_key(|(m, _)| std::cmp::Reverse(*m));
    all.into_iter()
        .take(limit)
        .filter_map(|(_, p)| item(&p))
        .collect()
}

/// A name for `name` that isn't taken in `dir`.
fn free_in(dir: &Path, name: &str) -> PathBuf {
    dir.join(paths::free_name(name, |n| dir.join(n).exists()))
}

/// Copies one file a piece at a time, calling `progress(bytes)` after each piece; stops when `cancel` is set (the
/// half-made copy is removed).
fn copy_file(
    from: &Path,
    to: &Path,
    progress: &mut dyn FnMut(u64),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let mut r = fs::File::open(from).map_err(|_| "A file couldn't be read.".to_string())?;
    let mut w =
        fs::File::create(to).map_err(|_| "A file couldn't be written there.".to_string())?;
    let mut buf = vec![0u8; PIECE];
    loop {
        if cancel.load(Ordering::Relaxed) {
            drop(w);
            let _ = fs::remove_file(to);
            return Err("Stopped.".into());
        }
        let n = r
            .read(&mut buf)
            .map_err(|_| "A file couldn't be read.".to_string())?;
        if n == 0 {
            break;
        }
        w.write_all(buf.get(..n).unwrap_or(&[]))
            .map_err(|_| "The phone's storage is full.".to_string())?;
        progress(n as u64);
    }
    w.sync_all().ok();
    if let Ok(m) = fs::metadata(from).and_then(|m| m.modified()) {
        let _ = w.set_modified(m);
    }
    Ok(())
}

/// The total size of files and folders (for progress).
pub fn total_size(list: &[PathBuf]) -> u64 {
    let mut total = 0;
    for p in list {
        if p.is_dir() {
            walk(p, true, &mut |_, m| {
                total += m.len();
                true
            });
        } else {
            total += fs::metadata(p).map(|m| m.len()).unwrap_or(0);
        }
    }
    total
}

/// Copies a file or a folder (and everything in it) into `dest_dir`, under a free name. Returns where it went.
pub fn copy_into(
    from: &Path,
    dest_dir: &Path,
    progress: &mut dyn FnMut(u64),
    cancel: &AtomicBool,
) -> Result<PathBuf, String> {
    let name = from
        .file_name()
        .ok_or("That has no name.")?
        .to_string_lossy()
        .into_owned();
    if from.is_dir() && dest_dir.starts_with(from) {
        return Err("A folder can't go inside itself.".into());
    }
    let to = free_in(dest_dir, &name);
    copy_to(from, &to, progress, cancel)?;
    Ok(to)
}

fn copy_to(
    from: &Path,
    to: &Path,
    progress: &mut dyn FnMut(u64),
    cancel: &AtomicBool,
) -> Result<(), String> {
    let meta = fs::symlink_metadata(from).map_err(|_| "A file couldn't be read.".to_string())?;
    if meta.file_type().is_symlink() {
        return Ok(());
    }
    if meta.is_dir() {
        fs::create_dir_all(to).map_err(|_| "A folder couldn't be made there.".to_string())?;
        for e in fs::read_dir(from)
            .map_err(|_| "A folder couldn't be read.".to_string())?
            .filter_map(Result::ok)
        {
            copy_to(&e.path(), &to.join(e.file_name()), progress, cancel)?;
        }
        Ok(())
    } else {
        copy_file(from, to, progress, cancel)
    }
}

/// Puts `from` at exactly `to`: a rename, else (Android keeps each app's own `Android/data` on a separate mount, so
/// the bin's rename can fail across it) a copy and then the original removed.
fn put_at(from: &Path, to: &Path) -> Result<(), String> {
    if fs::rename(from, to).is_ok() {
        return Ok(());
    }
    let never = AtomicBool::new(false);
    if let Err(e) = copy_to(from, to, &mut |_| {}, &never) {
        let _ = remove(to);
        return Err(e);
    }
    remove(from).map_err(|_| "The original couldn't be removed after copying.".to_string())
}

/// Moves a file or folder into `dest_dir`: a rename on the same drive, else a copy then the original removed.
pub fn move_into(
    from: &Path,
    dest_dir: &Path,
    progress: &mut dyn FnMut(u64),
    cancel: &AtomicBool,
) -> Result<PathBuf, String> {
    let name = from
        .file_name()
        .ok_or("That has no name.")?
        .to_string_lossy()
        .into_owned();
    if from.parent() == Some(dest_dir) {
        return Ok(from.to_path_buf());
    }
    if from.is_dir() && dest_dir.starts_with(from) {
        return Err("A folder can't go inside itself.".into());
    }
    let to = free_in(dest_dir, &name);
    if fs::rename(from, &to).is_ok() {
        return Ok(to);
    }
    copy_to(from, &to, progress, cancel)?;
    remove(from).map_err(|_| "The original couldn't be removed after copying.".to_string())?;
    Ok(to)
}

/// A file's SHA-256 in lower-case hex, as 0.20.4's File info shows it (read a piece at a time).
pub fn sha256_hex(p: &Path) -> Option<String> {
    use sha2::{Digest, Sha256};
    let mut f = fs::File::open(p).ok()?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; PIECE];
    loop {
        let n = f.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        h.update(buf.get(..n)?);
    }
    Some(files::misc::hex(&h.finalize()))
}

/// Deletes for good (a file, or a folder and everything in it).
pub fn remove(p: &Path) -> std::io::Result<()> {
    if fs::symlink_metadata(p)?.is_dir() {
        fs::remove_dir_all(p)
    } else {
        fs::remove_file(p)
    }
}

/// Renames a file or folder in place; Err with the words when the name won't do or is taken.
pub fn rename(p: &Path, new_name: &str) -> Result<PathBuf, String> {
    let n = new_name.trim();
    if !paths::good_name(n) {
        return Err("That name can't be used.".into());
    }
    let to = p.with_file_name(n);
    if to == p {
        return Ok(to);
    }
    if to.exists() {
        return Err("Something with that name is already there.".into());
    }
    fs::rename(p, &to).map_err(|_| "It couldn't be renamed.".to_string())?;
    Ok(to)
}

/// Makes a new folder or empty file.
pub fn make_new(dir: &Path, name: &str, folder: bool) -> Result<PathBuf, String> {
    let n = name.trim();
    if !paths::good_name(n) {
        return Err("That name can't be used.".into());
    }
    let p = dir.join(n);
    if p.exists() {
        return Err("Something with that name is already there.".into());
    }
    if folder {
        fs::create_dir(&p).map_err(|_| "The folder couldn't be made.".to_string())?;
    } else {
        fs::File::create(&p).map_err(|_| "The file couldn't be made.".to_string())?;
    }
    Ok(p)
}

/// What moving to the bin did: the bin ids (for Undo), and what couldn't go (a drive without a bin).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Binned {
    /// Bin ids of what went in.
    pub ids: Vec<String>,
    /// What couldn't go in the bin.
    pub failed: Vec<String>,
}

/// Moves files to the bin, as 0.20.4: into `<drive's app folder>/bin/<id>/<name>`, listed in the bin as kind `file`.
pub fn to_bin(k: &mut Kept, phone: &dyn Phone, list: &[String]) -> Binned {
    let mut out = Binned::default();
    let dirs = phone.app_drive_dirs();
    let ids = Ids::new(phone);
    let now = phone.now();
    let mut changed = Vec::new();
    for path in list {
        let p = Path::new(path);
        if !p.exists() {
            continue;
        }
        let Some(binf) = bin::bin_for(path, &dirs) else {
            out.failed.push(path.clone());
            continue;
        };
        let id = ids.next();
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let held = bin::held_path(&binf, &id, &name);
        let holder = Path::new(&held)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        let is_dir = p.is_dir();
        if fs::create_dir_all(&holder).is_err() || put_at(p, Path::new(&held)).is_err() {
            let _ = fs::remove_dir(&holder);
            out.failed.push(path.clone());
            continue;
        }
        let h = Held {
            from: path.clone(),
            held,
            dir: is_dir,
        };
        let parent = p
            .parent()
            .map(|x| x.to_string_lossy().into_owned())
            .unwrap_or_default();
        if k.bin_put(&id, &name, &parent, &h, now).is_ok() {
            out.ids.push(id);
            changed.push(path.clone());
        }
    }
    phone.media_changed(&changed);
    phone.log(&format!(
        "bin: {} in, {} refused",
        out.ids.len(),
        out.failed.len()
    ));
    out
}

/// Puts a file from the bin back where it was (or beside it as "name (restored)").
pub fn restore(k: &mut Kept, phone: &dyn Phone, id: &str) -> Result<String, Problem> {
    let Some(b) = k.bin().into_iter().find(|b| b.id == id) else {
        return Err(Problem("That isn't in the bin any more.".into()));
    };
    if !Path::new(&b.held.held).exists() {
        k.bin_forget(id)?;
        return Err(Problem("That file is gone from the bin.".into()));
    }
    let to = bin::restore_to(&b.held.from, |p| Path::new(p).exists());
    if let Some(parent) = Path::new(&to).parent() {
        let _ = fs::create_dir_all(parent);
    }
    put_at(Path::new(&b.held.held), Path::new(&to))
        .map_err(|_| Problem("It couldn't be put back.".into()))?;
    let _ = fs::remove_dir(b.held.holder());
    k.bin_forget(id)?;
    phone.media_changed(std::slice::from_ref(&to));
    Ok(to)
}

/// Deletes for good whatever the bin no longer lists (after 30 days, Empty bin), in every drive's bin folder.
pub fn sweep(k: &mut Kept, phone: &dyn Phone, now: i64, all: bool) {
    let _ = k.store.empty_bin(now, all);
    let listed: Vec<String> = k.bin().iter().map(|b| b.held.holder()).collect();
    for d in phone.app_drive_dirs() {
        let binf = Path::new(&d).join(bin::DIR);
        let Ok(rd) = fs::read_dir(&binf) else {
            continue;
        };
        for e in rd.filter_map(Result::ok) {
            let p = e.path().to_string_lossy().into_owned();
            if !listed.contains(&p) {
                let _ = remove(&e.path());
            }
        }
    }
}

/// The safe folder's files (made the first time it's opened).
pub fn safe_list(phone: &dyn Phone, sorting: i64) -> Vec<Item> {
    let Some(d) = phone.safe_dir() else {
        return Vec::new();
    };
    let _ = fs::create_dir_all(&d);
    list(&d, true, sorting).unwrap_or_default()
}

/// Moves files into the safe folder (handover §5.11). Returns how many went.
pub fn to_safe(phone: &dyn Phone, list: &[String]) -> usize {
    let Some(d) = phone.safe_dir() else {
        return 0;
    };
    let _ = fs::create_dir_all(&d);
    let never = AtomicBool::new(false);
    let moved: Vec<String> = list
        .iter()
        .filter(|p| move_into(Path::new(p), &d, &mut |_| {}, &never).is_ok())
        .cloned()
        .collect();
    phone.media_changed(&moved);
    moved.len()
}

/// Whether the safe folder is still open: it locks again after 2 minutes away (handover §5.11).
pub fn safe_still_open(unlocked_at: Option<i64>, away_since: Option<i64>, now: i64) -> bool {
    match (unlocked_at, away_since) {
        (None, _) => false,
        (Some(_), Some(away)) => now - away < 2 * 60 * 1000,
        (Some(_), None) => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    fn setup() -> (tempfile::TempDir, Fake, Kept, PathBuf) {
        let d = tempfile::tempdir().unwrap();
        let phone = Fake::new(d.path().to_path_buf());
        let k = Kept::open(&phone).unwrap();
        let root = d.path().join("storage");
        fs::create_dir_all(root.join("Download/sub")).unwrap();
        fs::write(root.join("Download/IMG_10.jpg"), b"ten").unwrap();
        fs::write(root.join("Download/IMG_2.jpg"), b"two!").unwrap();
        fs::write(root.join("Download/.hidden"), b"h").unwrap();
        fs::write(root.join("Download/sub/a.pdf"), vec![1u8; 3 * PIECE + 5]).unwrap();
        (d, phone, k, root)
    }

    #[test]
    fn listing_and_finding() {
        let (_d, _p, _k, root) = setup();
        let l = list(&root.join("Download"), false, sort::BY_NAME | sort::NUMERIC).unwrap();
        let names: Vec<&str> = l.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["sub", "IMG_2.jpg", "IMG_10.jpg"]);
        assert_eq!(l[0].children, 1);
        assert_eq!(
            list(&root.join("Download"), true, sort::BY_NAME)
                .unwrap()
                .len(),
            4
        );
        assert_eq!(search(&root, "img", false).len(), 2);
        assert_eq!(category(&root, Some(Category::Documents), false).len(), 1);
        assert_eq!(category(&root, None, false).len(), 3);
        let (sizes, dl) = category_sizes(&root);
        assert_eq!(
            sizes
                .iter()
                .find(|(c, _)| *c == Category::Images)
                .map(|x| x.1),
            Some(7)
        );
        assert_eq!(dl, 3 * PIECE as u64 + 12);
        assert_eq!(recent(&root, 2).len(), 2);
    }

    #[test]
    fn copy_move_rename_new() {
        let (_d, _p, _k, root) = setup();
        let never = AtomicBool::new(false);
        let mut done = 0u64;
        let to = copy_into(
            &root.join("Download/sub"),
            &root,
            &mut |n| done += n,
            &never,
        )
        .unwrap();
        assert_eq!(done, 3 * PIECE as u64 + 5);
        assert!(to.join("a.pdf").exists());
        let again = copy_into(&root.join("Download/sub"), &root, &mut |_| {}, &never).unwrap();
        assert!(again.ends_with("sub (2)"));
        assert!(copy_into(
            &root.join("Download"),
            &root.join("Download/sub"),
            &mut |_| {},
            &never
        )
        .is_err());
        let m = move_into(&root.join("Download/IMG_2.jpg"), &root, &mut |_| {}, &never).unwrap();
        assert!(m.exists() && !root.join("Download/IMG_2.jpg").exists());
        let r = rename(&m, "two.jpg").unwrap();
        assert!(r.ends_with("two.jpg"));
        assert!(rename(&r, "sub").is_err());
        assert!(rename(&r, "a/b").is_err());
        assert_eq!(
            sha256_hex(&r).unwrap(),
            "a97b629a5b1da759586c3353a9bc284bf673970d8eca56e11e556b715c329614"
        );
        assert!(make_new(&root, "New folder", true).unwrap().is_dir());
        assert!(make_new(&root, "New folder", false).is_err());
        let stop = AtomicBool::new(true);
        assert!(copy_into(&root.join("Download/sub/a.pdf"), &root, &mut |_| {}, &stop).is_err());
        assert!(!root.join("a.pdf").exists());
    }

    #[test]
    fn the_bin_as_0_20_4() {
        let (_d, phone, mut k, root) = setup();
        let f = root
            .join("Download/IMG_10.jpg")
            .to_string_lossy()
            .into_owned();
        let out = to_bin(&mut k, &phone, &[f.clone(), "/elsewhere/x".into()]);
        assert_eq!(out.ids.len(), 1);
        assert!(!Path::new(&f).exists());
        let b = k.bin();
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].title, "IMG_10.jpg");
        assert!(b[0]
            .held
            .held
            .contains("/Android/data/org.plentysoftware.files/files/bin/"));
        // something new took the name meanwhile
        fs::write(&f, b"new").unwrap();
        let back = restore(&mut k, &phone, &out.ids[0]).unwrap();
        assert!(back.ends_with("IMG_10 (restored).jpg"));
        assert!(k.bin().is_empty());
        let out = to_bin(&mut k, &phone, std::slice::from_ref(&f));
        assert_eq!(out.ids.len(), 1);
        sweep(&mut k, &phone, phone.now(), true);
        assert!(k.bin().is_empty());
        let binf = Path::new(&phone.app_drive_dirs()[0]).join("bin");
        assert_eq!(fs::read_dir(binf).unwrap().count(), 0);
    }

    #[test]
    fn the_safe_folder() {
        let (_d, phone, _k, root) = setup();
        let f = root
            .join("Download/IMG_2.jpg")
            .to_string_lossy()
            .into_owned();
        assert_eq!(to_safe(&phone, &[f]), 1);
        assert_eq!(safe_list(&phone, sort::BY_NAME).len(), 1);
        assert!(safe_still_open(Some(0), None, 10));
        assert!(safe_still_open(Some(0), Some(0), 119_000));
        assert!(!safe_still_open(Some(0), Some(0), 121_000));
        assert!(!safe_still_open(None, None, 0));
    }
}
