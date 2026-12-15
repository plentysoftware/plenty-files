//! Search inside documents (handover §5.2, 0.20.4's `DocIndex`): the words of every document on the phone (Word,
//! Excel, PowerPoint, OpenDocument, e-books, RTF, CSV, web pages, text and Markdown) kept in the engine's index in
//! the app's own folder, brought up to date in the background (only new or changed files are read again), so a
//! search on Browse also finds files by what they say. PDFs are found by their names for now.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use files::docindex::{Index, MAX_FILE};
use files::kinds;

use crate::fsops::{self, Item};

/// The index's file in the app's data folder.
pub const FILE: &str = "words.json";

/// Reads the kept index (empty when there's none).
pub fn load(data: &Path) -> Index {
    std::fs::read_to_string(data.join(FILE))
        .map(|t| Index::from_json(&t))
        .unwrap_or_default()
}

/// A file's words, for the index (None: not a kind read for its words, or unreadable).
pub fn text_of(path: &Path) -> Option<String> {
    let name = path.file_name()?.to_string_lossy().into_owned();
    let ext = kinds::extension(&name);
    if !kinds::searchable(&ext) || ext == "pdf" {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    match files::office::read(&ext, &bytes) {
        Ok(doc) => Some(files::office::plain_text(&doc)),
        Err(files::office::Problem::NotThisKind) => {
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
        Err(_) => None,
    }
}

/// Brings the index up to date with what's under `root`, and keeps it; how many files were read. Stops (keeping
/// what's done) when `go_on` says so.
pub fn update(data: &Path, root: &Path, show_hidden: bool, go_on: &dyn Fn() -> bool) -> usize {
    let mut index = load(data);
    let mut present = BTreeSet::new();
    let mut read = 0usize;
    let mut stopped = false;
    fsops::walk(root, show_hidden, &mut |p, meta| {
        if !go_on() {
            stopped = true;
            return false;
        }
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = kinds::extension(&name);
        if !kinds::searchable(&ext) || ext == "pdf" || meta.len() > MAX_FILE {
            return true;
        }
        let path = p.to_string_lossy().into_owned();
        let modified = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_millis() as i64);
        present.insert(path.clone());
        if index.stale(&path, meta.len(), modified) {
            let text = text_of(p).unwrap_or_default();
            index.put(&path, meta.len(), modified, &text);
            read += 1;
        }
        true
    });
    if !stopped {
        index.keep_only(&present);
    }
    let _ = std::fs::create_dir_all(data);
    let _ = std::fs::write(data.join(FILE), index.to_json());
    read
}

/// The files whose words match, as items (files no longer there left out), at most `max`.
pub fn search(data: &Path, query: &str, max: usize) -> Vec<Item> {
    load(data)
        .search(query)
        .into_iter()
        .filter_map(|p| fsops::item(&PathBuf::from(p)))
        .take(max)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_files_by_their_words() {
        let d = tempfile::tempdir().unwrap();
        let root = d.path().join("phone");
        std::fs::create_dir_all(root.join("Documents")).unwrap();
        std::fs::write(root.join("Documents/plan.txt"), "Kitchen renovation budget").unwrap();
        std::fs::write(root.join("Documents/list.csv"), "tiles,grout\n").unwrap();
        std::fs::write(root.join("Documents/photo.jpg"), "budget").unwrap();
        let data = d.path().join("data");
        assert_eq!(update(&data, &root, false, &|| true), 2);
        assert_eq!(update(&data, &root, false, &|| true), 0);
        let found = search(&data, "budget", 10);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "plan.txt");
        assert_eq!(search(&data, "grout", 10)[0].name, "list.csv");
        std::fs::remove_file(root.join("Documents/plan.txt")).unwrap();
        update(&data, &root, false, &|| true);
        assert!(search(&data, "budget", 10).is_empty());
    }
}
