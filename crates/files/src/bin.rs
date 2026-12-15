//! The file bin as 0.20.4 keeps it (`FileBin`): a deleted file is moved, not copied, into Plenty Files' own folder on
//! the same drive (`<drive>/Android/data/org.plentysoftware.files/files/bin/<id>/<name>`) and listed in the shared
//! recycle bin as kind `file` with `{"from": …, "held": …, "dir": …}`. Bring it back puts it where it was, or beside
//! it as "name (restored)" when something new has the name.

use serde_json::{Map, Value};

use crate::orgjson;

/// The bin entries' kind.
pub const KIND: &str = "file";
/// The bin's folder under each drive's app folder.
pub const DIR: &str = "bin";

/// A file in the bin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// Where it was.
    pub from: String,
    /// Where it's held.
    pub held: String,
    /// Whether it's a folder.
    pub dir: bool,
}

impl Held {
    /// The bin entry's data, as 0.20.4 writes it.
    pub fn data(&self) -> String {
        let mut o = Map::new();
        o.insert("from".into(), Value::from(self.from.clone()));
        o.insert("held".into(), Value::from(self.held.clone()));
        o.insert("dir".into(), Value::Bool(self.dir));
        orgjson::compact(&Value::Object(o))
    }

    /// One read from a bin entry's data.
    pub fn read(data: &str) -> Option<Held> {
        let v: Value = serde_json::from_str(data).ok()?;
        let held = v.get("held")?.as_str()?.to_string();
        Some(Held {
            from: v
                .get("from")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            held,
            dir: v.get("dir").and_then(Value::as_bool).unwrap_or(false),
        })
    }

    /// The holder folder (`…/bin/<id>`) that's emptied for good with it.
    pub fn holder(&self) -> String {
        self.held
            .rsplit_once('/')
            .map_or_else(String::new, |(d, _)| d.to_string())
    }
}

/// The bin folder on the same drive as `path`, from the app's own folders on each drive (Android's
/// `getExternalFilesDirs`), or None when the drive has none (the file can't go in the bin).
pub fn bin_for(path: &str, app_dirs: &[String]) -> Option<String> {
    app_dirs.iter().find_map(|d| {
        let root = d.split("/Android/data/").next().unwrap_or(d);
        path.starts_with(&format!("{root}/"))
            .then(|| format!("{}/{DIR}", d.trim_end_matches('/')))
    })
}

/// Where a file goes in the bin: `<bin>/<id>/<name>`.
pub fn held_path(bin: &str, id: &str, name: &str) -> String {
    format!("{bin}/{id}/{name}")
}

/// Where Bring it back puts a file: where it was, or "name (restored).ext", "name (restored 2).ext"… beside it when
/// something new has the name (`exists` says whether a path is taken).
pub fn restore_to(from: &str, exists: impl Fn(&str) -> bool) -> String {
    if !exists(from) {
        return from.to_string();
    }
    let (dir, name) = from.rsplit_once('/').unwrap_or(("", from));
    // Kotlin's nameWithoutExtension and extension: around the last dot
    let (base, ext) = match name.rsplit_once('.') {
        Some((b, e)) => (b.to_string(), format!(".{e}")),
        None => (name.to_string(), String::new()),
    };
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            format!("{dir}/{base} (restored){ext}")
        } else {
            format!("{dir}/{base} (restored {n}){ext}")
        };
        if !exists(&candidate) || n > 10_000 {
            return candidate;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_0_20_4() {
        let h = Held {
            from: "/storage/emulated/0/Download/a.pdf".into(),
            held: "/storage/emulated/0/Android/data/org.plentysoftware.files/files/bin/u1/a.pdf"
                .into(),
            dir: false,
        };
        assert_eq!(
            h.data(),
            r#"{"from":"\/storage\/emulated\/0\/Download\/a.pdf","held":"\/storage\/emulated\/0\/Android\/data\/org.plentysoftware.files\/files\/bin\/u1\/a.pdf","dir":false}"#
        );
        assert_eq!(Held::read(&h.data()), Some(h.clone()));
        assert!(h.holder().ends_with("/bin/u1"));
        let dirs = vec![
            "/storage/emulated/0/Android/data/org.plentysoftware.files/files".to_string(),
            "/storage/1234-ABCD/Android/data/org.plentysoftware.files/files".to_string(),
        ];
        assert_eq!(
            bin_for("/storage/1234-ABCD/DCIM/x.jpg", &dirs).as_deref(),
            Some("/storage/1234-ABCD/Android/data/org.plentysoftware.files/files/bin")
        );
        assert_eq!(bin_for("/mnt/usb/x", &dirs), None);
    }

    #[test]
    fn restored_names() {
        let taken = ["/d/a.txt", "/d/a (restored).txt"];
        assert_eq!(
            restore_to("/d/a.txt", |p| taken.contains(&p)),
            "/d/a (restored 2).txt"
        );
        assert_eq!(restore_to("/d/b.txt", |p| taken.contains(&p)), "/d/b.txt");
        assert_eq!(restore_to("/d/.rc", |p| p == "/d/.rc"), "/d/ (restored).rc");
    }
}
