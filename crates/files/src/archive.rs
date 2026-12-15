//! Where an archive's entries may go (0.20.4's `ZipPaths`): inside the folder they're taken out into, and nowhere
//! else. An absolute name, a `..`, a NUL or a link pointing out is left out (a "zip slip" would otherwise land, or
//! overwrite, outside the folder you picked). The logic also refuses links in the archive before writing anything.

use std::path::{Component, Path, PathBuf};

/// Where an entry called `entry` goes inside `dest`, or None if it must not be written.
pub fn target(dest: &Path, entry: &str) -> Option<PathBuf> {
    if entry.contains('\0') {
        return None;
    }
    let normal = entry.replace('\\', "/");
    if normal.starts_with('/') || has_drive(&normal) {
        return None;
    }
    let parts: Vec<&str> = normal
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .collect();
    if parts.is_empty() || parts.contains(&"..") {
        return None;
    }
    let mut out = dest.to_path_buf();
    for p in parts {
        out.push(p);
    }
    let inside = out.components().all(|c| !matches!(c, Component::ParentDir))
        && out.starts_with(dest)
        && out != dest;
    inside.then_some(out)
}

fn has_drive(name: &str) -> bool {
    let b = name.as_bytes();
    b.len() >= 2 && b.first().is_some_and(u8::is_ascii_alphabetic) && b.get(1) == Some(&b':')
}

/// Whether a link inside an archive, at `entry` pointing to `link_to`, stays inside the folder (relative and never
/// climbing out). Links that don't are left out.
pub fn link_stays_inside(entry: &str, link_to: &str) -> bool {
    if link_to.starts_with('/') || link_to.contains('\0') || has_drive(link_to) {
        return false;
    }
    let mut depth: i64 = entry
        .replace('\\', "/")
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
        .count() as i64
        - 1;
    for p in link_to.replace('\\', "/").split('/') {
        match p {
            "" | "." => {}
            ".." => {
                depth -= 1;
                if depth < 0 {
                    return false;
                }
            }
            _ => depth += 1,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_zip_slip() {
        let d = Path::new("/sdcard/Download/x");
        assert_eq!(
            target(d, "a/b.txt"),
            Some(PathBuf::from("/sdcard/Download/x/a/b.txt"))
        );
        assert_eq!(
            target(d, "./a//b.txt"),
            Some(PathBuf::from("/sdcard/Download/x/a/b.txt"))
        );
        for bad in [
            "../../Download/x",
            "/etc/passwd",
            "a/../../b",
            "\\..\\b",
            "C:/w",
            "a\0b",
            "",
            "./",
        ] {
            assert_eq!(target(d, bad), None, "{bad:?}");
        }
        assert!(link_stays_inside("a/link", "../b"));
        assert!(!link_stays_inside("a/link", "../../b"));
        assert!(!link_stays_inside("link", "/etc"));
    }
}
