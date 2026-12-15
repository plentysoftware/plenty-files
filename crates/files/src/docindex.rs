//! Search inside documents (0.20.4's `DocIndex`, rebuilt in the background rather than taken over): each document's
//! words, lower-cased with accents taken off, kept once per file with the file's size and time so only changed
//! files are read again. A search finds the files holding every word typed (each as the start of a word).
//!
//! The index is kept as one JSON file in the app's own folder; it's only ever a copy of what the files say, so a
//! damaged one is simply built again.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{json, Value};
use unicode_normalization::UnicodeNormalization;

/// The most words kept for one file.
pub const MAX_WORDS: usize = 20_000;
/// The biggest file read for its words (25 MB).
pub const MAX_FILE: u64 = 25 * 1024 * 1024;

/// One file's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its size when read.
    pub size: u64,
    /// Last changed when read.
    pub modified: i64,
    /// Its words, sorted, each once.
    pub words: Vec<String>,
}

/// Every document's words.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Index {
    /// By path.
    pub files: BTreeMap<String, Entry>,
}

/// A word as it's kept and searched: lower case, accents off ("Café" → "cafe").
pub fn fold(word: &str) -> String {
    word.nfd()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .flat_map(char::to_lowercase)
        .collect()
}

/// The words of some text, each once (letters and digits; one-letter words left out).
pub fn words(text: &str) -> Vec<String> {
    let mut set = BTreeSet::new();
    for w in text.split(|c: char| !c.is_alphanumeric()) {
        if w.chars().count() < 2 || w.len() > 40 {
            continue;
        }
        set.insert(fold(w));
        if set.len() >= MAX_WORDS {
            break;
        }
    }
    set.into_iter().collect()
}

impl Index {
    /// Whether a file needs reading again.
    pub fn stale(&self, path: &str, size: u64, modified: i64) -> bool {
        self.files
            .get(path)
            .is_none_or(|e| e.size != size || e.modified != modified)
    }

    /// Keeps a file's words.
    pub fn put(&mut self, path: &str, size: u64, modified: i64, text: &str) {
        self.files.insert(
            path.to_string(),
            Entry {
                size,
                modified,
                words: words(text),
            },
        );
    }

    /// Forgets files no longer there.
    pub fn keep_only(&mut self, present: &BTreeSet<String>) {
        self.files.retain(|p, _| present.contains(p));
    }

    /// The files holding every word of `query` (each typed word the start of one of the file's words).
    pub fn search(&self, query: &str) -> Vec<String> {
        let wanted: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(fold)
            .collect();
        if wanted.is_empty() {
            return Vec::new();
        }
        self.files
            .iter()
            .filter(|(_, e)| {
                wanted.iter().all(|q| {
                    let at = e.words.partition_point(|w| w.as_str() < q.as_str());
                    e.words.get(at).is_some_and(|w| w.starts_with(q.as_str()))
                })
            })
            .map(|(p, _)| p.clone())
            .collect()
    }

    /// As kept.
    pub fn to_json(&self) -> String {
        let files: serde_json::Map<String, Value> = self
            .files
            .iter()
            .map(|(p, e)| {
                (
                    p.clone(),
                    json!({ "size": e.size, "modified": e.modified, "words": e.words.join(" ") }),
                )
            })
            .collect();
        json!({ "version": 1, "files": files }).to_string()
    }

    /// Read back (empty when damaged).
    pub fn from_json(text: &str) -> Index {
        let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let mut out = Index::default();
        if let Some(files) = v.get("files").and_then(Value::as_object) {
            for (p, e) in files {
                let words: Vec<String> = e
                    .get("words")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .split(' ')
                    .filter(|w| !w.is_empty())
                    .map(str::to_string)
                    .collect();
                out.files.insert(
                    p.clone(),
                    Entry {
                        size: e.get("size").and_then(Value::as_u64).unwrap_or(0),
                        modified: e.get("modified").and_then(Value::as_i64).unwrap_or(0),
                        words,
                    },
                );
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_every_word() {
        let mut i = Index::default();
        i.put("/a.docx", 10, 1, "The Café on Smith Street, 2026 budget");
        i.put("/b.pdf", 5, 2, "Smithers and the cafeteria");
        assert_eq!(i.search("cafe smith"), vec!["/a.docx", "/b.pdf"]);
        assert_eq!(i.search("café 2026"), vec!["/a.docx"]);
        assert!(i.search("budgets").is_empty());
        assert!(i.search("  ").is_empty());
        assert!(!i.stale("/a.docx", 10, 1) && i.stale("/a.docx", 11, 1) && i.stale("/c", 0, 0));
        let back = Index::from_json(&i.to_json());
        assert_eq!(back, i);
        i.keep_only(&["/b.pdf".to_string()].into_iter().collect());
        assert_eq!(i.files.len(), 1);
        assert_eq!(Index::from_json("junk"), Index::default());
        assert_eq!(words("a I x ok OK"), vec!["ok"]);
    }
}
