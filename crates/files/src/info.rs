//! File info (handover §5.10): Type · Inside · Size · Where it is · Last changed · Checksum ("Tap to work it out").

use crate::kinds;
use crate::size;
use crate::words::{count, w};

/// What File info shows for one file or folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    /// Its name.
    pub name: String,
    /// Rows: label and value.
    pub rows: Vec<(String, String)>,
}

/// File info for a file or folder: `inside` is a folder's count of things (None for a file), `where_words` its
/// place in words ("This phone › Download"), `changed` the day and time in words.
pub fn info(
    name: &str,
    is_dir: bool,
    bytes: u64,
    inside: Option<usize>,
    where_words: &str,
    changed: &str,
) -> Info {
    let mut rows = Vec::new();
    let kind = if is_dir {
        w("fn_folder")
    } else {
        kinds::describe(&kinds::extension(name))
    };
    rows.push((w("fi_type"), kind));
    if let Some(n) = inside {
        rows.push((w("fi_items"), count("fn_items", n as i64)));
    }
    rows.push((w("fi_size"), size::words(bytes as i64)));
    rows.push((w("fi_where"), where_words.to_string()));
    rows.push((w("fi_changed"), changed.to_string()));
    if !is_dir {
        rows.push((w("fi_hash"), w("fi_hash_tap")));
    }
    Info {
        name: name.to_string(),
        rows,
    }
}

/// A folder's line in a list: "4 items · 11 December".
pub fn folder_line(items: usize, day: &str) -> String {
    format!("{} · {day}", count("fn_items", items as i64))
}

/// A file's line in a list: "1.2 MB · 11 December".
pub fn file_line(bytes: u64, day: &str) -> String {
    format!("{} · {day}", size::words(bytes as i64))
}
