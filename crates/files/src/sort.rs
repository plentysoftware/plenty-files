//! Sorting and views exactly as 0.20.4 (Fossify's `FileDirItem.compareTo`, `AlphanumericComparator` and
//! `BaseConfig`): folders first, then by name, size, last changed or type, either way; "Numbers in names in order (2
//! before 10)"; remembered for every folder (`sort_order`, `view_type`) or for one folder only
//! (`sort_folder_<path in lower case>`, `view_type_folder_<path in lower case>`). The stored values don't change.

use std::cmp::Ordering;

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// By name.
pub const BY_NAME: i64 = 1;
/// By last changed.
pub const BY_DATE: i64 = 2;
/// By size.
pub const BY_SIZE: i64 = 4;
/// By type (the extension).
pub const BY_TYPE: i64 = 16;
/// Z to A, biggest or newest first.
pub const DESCENDING: i64 = 1024;
/// Numbers in names in order.
pub const NUMERIC: i64 = 32768;
/// The default (0.20.4's `default_sorting`): by name, A to Z.
pub const DEFAULT: i64 = BY_NAME;

/// The key every folder's sort is kept under.
pub const SORT_ORDER: &str = "sort_order";
/// The prefix for one folder's sort.
pub const SORT_FOLDER_PREFIX: &str = "sort_folder_";
/// The key every folder's view is kept under.
pub const VIEW_TYPE: &str = "view_type";
/// The prefix for one folder's view.
pub const VIEW_FOLDER_PREFIX: &str = "view_type_folder_";
/// Grid view.
pub const VIEW_GRID: i64 = 1;
/// List view (the default).
pub const VIEW_LIST: i64 = 2;

/// One folder's sort key.
pub fn folder_sort_key(path: &str) -> String {
    format!("{SORT_FOLDER_PREFIX}{}", path.to_lowercase())
}

/// One folder's view key.
pub fn folder_view_key(path: &str) -> String {
    format!("{VIEW_FOLDER_PREFIX}{}", path.to_lowercase())
}

/// What the Sort dialog shows: By (0 Name, 1 Size, 2 Last changed, 3 Type), Z to A, numbers in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choice {
    /// 0 Name, 1 Size, 2 Last changed, 3 Type.
    pub by: usize,
    /// Z to A, biggest or newest first.
    pub descending: bool,
    /// Numbers in names in order (2 before 10).
    pub numeric: bool,
}

impl Choice {
    /// The dialog's choices for a stored value.
    pub fn from_value(v: i64) -> Choice {
        let by = if v & BY_NAME != 0 {
            0
        } else if v & BY_SIZE != 0 {
            1
        } else if v & BY_DATE != 0 {
            2
        } else {
            3
        };
        Choice {
            by,
            descending: v & DESCENDING != 0,
            numeric: v & NUMERIC != 0,
        }
    }

    /// The stored value.
    pub fn value(&self) -> i64 {
        let mut v = match self.by {
            0 => BY_NAME,
            1 => BY_SIZE,
            2 => BY_DATE,
            _ => BY_TYPE,
        };
        if self.descending {
            v |= DESCENDING;
        }
        if self.numeric && self.by == 0 {
            v |= NUMERIC;
        }
        v
    }
}

/// What's sorted: a file or folder's name, path, size and last changed time.
pub trait Sortable {
    /// Its name.
    fn name(&self) -> &str;
    /// Whether it's a folder.
    fn is_dir(&self) -> bool;
    /// Its size in bytes.
    fn size(&self) -> i64;
    /// When it last changed, in ms.
    fn modified(&self) -> i64;
}

/// A name without accents, in lower case (Fossify's `normalizeString().lowercase()`), as UTF-16 like Java compares.
fn key(name: &str) -> Vec<u16> {
    let plain: String = name.nfd().filter(|c| !is_combining_mark(*c)).collect();
    plain.to_lowercase().encode_utf16().collect()
}

/// The extension (a folder's whole name, as Fossify).
fn ext(item: &dyn Sortable) -> Vec<u16> {
    let n = item.name();
    let e = if item.is_dir() {
        n
    } else {
        n.rsplit_once('.').map_or("", |(_, e)| e)
    };
    e.to_lowercase().encode_utf16().collect()
}

fn is_digit(c: u16) -> bool {
    (u16::from(b'0')..=u16::from(b'9')).contains(&c)
}

fn chunk(s: &[u16], from: usize) -> &[u16] {
    let Some(first) = s.get(from) else {
        return &[];
    };
    let digits = is_digit(*first);
    let mut end = from + 1;
    while s.get(end).is_some_and(|c| is_digit(*c) == digits) {
        end += 1;
    }
    s.get(from..end).unwrap_or(&[])
}

/// Fossify's `AlphanumericComparator`: numbers in names compared as numbers ("IMG_5" before "IMG_10").
pub fn alphanumeric(a: &[u16], b: &[u16]) -> Ordering {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let x = chunk(a, i);
        i += x.len();
        let y = chunk(b, j);
        j += y.len();
        let r = match (x.first(), y.first()) {
            (Some(p), Some(q)) if is_digit(*p) && is_digit(*q) => {
                x.len().cmp(&y.len()).then_with(|| x.cmp(y))
            }
            _ => x.cmp(y),
        };
        if r != Ordering::Equal {
            return r;
        }
    }
    a.len().cmp(&b.len())
}

/// How two items compare under a stored sort value (folders always first).
pub fn compare(a: &dyn Sortable, b: &dyn Sortable, sorting: i64) -> Ordering {
    match (a.is_dir(), b.is_dir()) {
        (true, false) => return Ordering::Less,
        (false, true) => return Ordering::Greater,
        _ => {}
    }
    let r = if sorting & BY_NAME != 0 {
        if sorting & NUMERIC != 0 {
            alphanumeric(&key(a.name()), &key(b.name()))
        } else {
            key(a.name()).cmp(&key(b.name()))
        }
    } else if sorting & BY_SIZE != 0 {
        a.size().cmp(&b.size())
    } else if sorting & BY_DATE != 0 {
        a.modified().cmp(&b.modified())
    } else {
        ext(a).cmp(&ext(b))
    };
    if sorting & DESCENDING != 0 {
        r.reverse()
    } else {
        r
    }
}

/// Sorts a list in place (stable, as Java's).
pub fn sort<T: Sortable>(list: &mut [T], sorting: i64) {
    list.sort_by(|a, b| compare(a, b, sorting));
}

#[cfg(test)]
mod tests {
    use super::*;

    struct I(&'static str, bool, i64, i64);
    impl Sortable for I {
        fn name(&self) -> &str {
            self.0
        }
        fn is_dir(&self) -> bool {
            self.1
        }
        fn size(&self) -> i64 {
            self.2
        }
        fn modified(&self) -> i64 {
            self.3
        }
    }

    fn names(l: &[I]) -> Vec<&str> {
        l.iter().map(|i| i.0).collect()
    }

    #[test]
    fn folders_first_then_names() {
        let mut l = vec![
            I("IMG_10.jpg", false, 5, 1),
            I("b", true, 0, 0),
            I("IMG_2.jpg", false, 9, 3),
            I("Élan.txt", false, 1, 2),
            I("a", true, 0, 0),
        ];
        sort(&mut l, BY_NAME);
        assert_eq!(names(&l), ["a", "b", "Élan.txt", "IMG_10.jpg", "IMG_2.jpg"]);
        sort(&mut l, BY_NAME | NUMERIC);
        assert_eq!(names(&l), ["a", "b", "Élan.txt", "IMG_2.jpg", "IMG_10.jpg"]);
        sort(&mut l, BY_SIZE | DESCENDING);
        assert_eq!(names(&l), ["a", "b", "IMG_2.jpg", "IMG_10.jpg", "Élan.txt"]);
        sort(&mut l, BY_DATE);
        assert_eq!(names(&l), ["a", "b", "IMG_10.jpg", "Élan.txt", "IMG_2.jpg"]);
        sort(&mut l, BY_TYPE);
        assert_eq!(&names(&l)[2..], ["IMG_10.jpg", "IMG_2.jpg", "Élan.txt"]);
    }

    #[test]
    fn alphanumeric_as_fossify() {
        let k = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        assert_eq!(alphanumeric(&k("a2"), &k("a10")), Ordering::Less);
        assert_eq!(alphanumeric(&k("a02"), &k("a2")), Ordering::Greater);
        assert_eq!(alphanumeric(&k("a"), &k("ab")), Ordering::Less);
        assert_eq!(alphanumeric(&k("x1y"), &k("x1y")), Ordering::Equal);
    }

    #[test]
    fn dialog_values() {
        for v in [1, 2, 4, 16, 1 | 1024, 1 | 32768, 4 | 1024] {
            assert_eq!(Choice::from_value(v).value(), v);
        }
        assert_eq!(
            folder_sort_key("/storage/emulated/0/Download"),
            "sort_folder_/storage/emulated/0/download"
        );
        assert_eq!(folder_view_key("/A"), "view_type_folder_/a");
    }
}
