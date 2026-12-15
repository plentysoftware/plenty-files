//! Where a file is, in words (handover §4 #5, #6 and §5.2): "This phone › Download › Plenty Files", the path chips
//! under a folder's bar, its title and the line under it, the search box's hint, and going up a folder without leaving
//! its storage place.

use crate::words::fill;

/// A storage place's root: where its files are, and its name ("This phone", "SD card", "USB drive", a cloud's name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Root {
    /// Where its files are ("/storage/emulated/0").
    pub path: String,
    /// Its name in words.
    pub name: String,
}

fn trim(p: &str) -> &str {
    if p.len() > 1 {
        p.trim_end_matches('/')
    } else {
        p
    }
}

/// Whether `path` is `folder` or inside it.
pub fn is_inside(folder: &str, path: &str) -> bool {
    let f = trim(folder);
    let p = trim(path);
    p == f || (p.starts_with(f) && (f.ends_with('/') || p.as_bytes().get(f.len()) == Some(&b'/')))
}

/// The root a path is on (the longest that holds it).
pub fn root_of<'a>(roots: &'a [Root], path: &str) -> Option<&'a Root> {
    roots
        .iter()
        .filter(|r| is_inside(&r.path, path))
        .max_by_key(|r| r.path.len())
}

/// The folders from the root down to `path`: (name, path) each, the root first under its own name.
pub fn chips(roots: &[Root], path: &str) -> Vec<(String, String)> {
    let Some(root) = root_of(roots, path) else {
        let name = path.rsplit('/').find(|s| !s.is_empty()).unwrap_or("/");
        return vec![(name.to_string(), path.to_string())];
    };
    let base = trim(&root.path).to_string();
    let mut out = vec![(root.name.clone(), base.clone())];
    let rest = trim(path).get(base.len()..).unwrap_or("");
    let mut at = base;
    for part in rest.split('/').filter(|s| !s.is_empty()) {
        at = if at.ends_with('/') {
            format!("{at}{part}")
        } else {
            format!("{at}/{part}")
        };
        out.push((part.to_string(), at.clone()));
    }
    out
}

/// "This phone › Download › Plenty Files".
pub fn words(roots: &[Root], path: &str) -> String {
    chips(roots, path)
        .into_iter()
        .map(|(n, _)| n)
        .collect::<Vec<_>>()
        .join(" › ")
}

/// A folder's title (its name, or the root's) and the line under it (the root's name).
pub fn title(roots: &[Root], path: &str) -> (String, String) {
    let c = chips(roots, path);
    let title = c.last().map(|(n, _)| n.clone()).unwrap_or_default();
    let under = root_of(roots, path)
        .map(|r| r.name.clone())
        .unwrap_or_default();
    (title, under)
}

/// The search box's hint: "Search This phone" at a root, "Search in Download" inside one.
pub fn search_hint(roots: &[Root], path: &str) -> String {
    let c = chips(roots, path);
    match c.as_slice() {
        [(root, _)] => fill("fn_search_place", &[root]),
        _ => fill(
            "f_search_in",
            &[&c.last().map(|(n, _)| n.clone()).unwrap_or_default()],
        ),
    }
}

/// The folder above, never past the root (None at the root: Back leaves the folder).
pub fn parent(roots: &[Root], path: &str) -> Option<String> {
    let root = root_of(roots, path)?;
    let p = trim(path);
    if p == trim(&root.path) {
        return None;
    }
    let (up, _) = p.rsplit_once('/')?;
    Some(if up.is_empty() {
        "/".into()
    } else {
        up.to_string()
    })
}

/// A name for something new that isn't taken: "name", then "name (2)"… (`taken` says whether a name is in use).
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let (base, ext) = match name.rsplit_once('.') {
        Some((b, e)) if !b.is_empty() => (b.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (2..10_000)
        .map(|n| format!("{base} ({n}){ext}"))
        .find(|n| !taken(n))
        .unwrap_or_else(|| format!("{base} (copy){ext}"))
}

/// Whether a name can be a file's name here: not empty, not "." or "..", no "/" or NUL, at most 255 bytes.
pub fn good_name(name: &str) -> bool {
    let n = name.trim();
    !n.is_empty()
        && n != "."
        && n != ".."
        && !n.contains('/')
        && !n.contains('\0')
        && n.len() <= 255
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots() -> Vec<Root> {
        vec![
            Root {
                path: "/storage/emulated/0".into(),
                name: "This phone".into(),
            },
            Root {
                path: "/storage/1234-ABCD".into(),
                name: "SD card".into(),
            },
        ]
    }

    #[test]
    fn in_words() {
        let r = roots();
        let p = "/storage/emulated/0/Download/Plenty Files";
        assert_eq!(words(&r, p), "This phone › Download › Plenty Files");
        assert_eq!(
            chips(&r, p).get(1).map(|c| c.1.as_str()),
            Some("/storage/emulated/0/Download")
        );
        assert_eq!(title(&r, p), ("Plenty Files".into(), "This phone".into()));
        assert_eq!(
            title(&r, "/storage/1234-ABCD/"),
            ("SD card".into(), "SD card".into())
        );
        assert_eq!(search_hint(&r, "/storage/emulated/0"), "Search This phone");
        assert_eq!(
            search_hint(&r, "/storage/emulated/0/Download"),
            "Search in Download"
        );
    }

    #[test]
    fn going_up() {
        let r = roots();
        assert_eq!(
            parent(&r, "/storage/emulated/0/Download/"),
            Some("/storage/emulated/0".into())
        );
        assert_eq!(parent(&r, "/storage/emulated/0"), None);
        assert!(!is_inside("/storage/emulated/0", "/storage/emulated/01"));
        assert!(is_inside("/", "/x"));
    }

    #[test]
    fn names() {
        let have = ["a.txt", "a (2).txt", "Folder"];
        assert_eq!(free_name("a.txt", |n| have.contains(&n)), "a (3).txt");
        assert_eq!(free_name("Folder", |n| have.contains(&n)), "Folder (2)");
        assert_eq!(free_name("b", |n| have.contains(&n)), "b");
        assert!(good_name("Notes 2026.md"));
        assert!(!good_name(".."));
        assert!(!good_name("a/b"));
    }
}
