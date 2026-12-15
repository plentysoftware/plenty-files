//! The clouds file both ways (0.20.4's `FilesData`): `plenty-files-clouds-YYYY-MM-DD-HHmm.json`, written exactly as
//! 0.20.4 writes it (`{"app":"plenty-files","version":1,"clouds":[…]}`, `toString(2)`), cleaned as for Plenty
//! Connect (no passwords, no other apps' folders); reading refuses anything over 2 MB, anything that isn't one, and
//! takes at most 200 clouds.

use serde_json::{Map, Value};

use crate::clouds::{self, CloudAccount, MAX_CLOUDS};
use crate::orgjson;
use crate::words::{count, w};

/// The file's own name for what's in it.
pub const APP: &str = "plenty-files";
/// The most a clouds file may be.
pub const MAX_IMPORT: usize = 2 * 1024 * 1024;

/// The file's name for a moment: `plenty-files-clouds-2026-12-16-1310.json` (local date and time).
pub fn file_name(year: i32, month: u32, day: u32, hour: u32, minute: u32) -> String {
    format!("plenty-files-clouds-{year:04}-{month:02}-{day:02}-{hour:02}{minute:02}.json")
}

/// The clouds as a file's JSON.
pub fn to_json(list: &[CloudAccount]) -> Value {
    let mut o = Map::new();
    o.insert("app".into(), Value::from(APP));
    o.insert("version".into(), Value::from(1));
    o.insert(
        "clouds".into(),
        Value::Array(
            list.iter()
                .filter_map(clouds::clean)
                .map(|a| a.to_json())
                .collect(),
        ),
    );
    Value::Object(o)
}

/// The file's bytes, as 0.20.4 writes them.
pub fn write(list: &[CloudAccount]) -> Vec<u8> {
    orgjson::pretty(&to_json(list), 2).into_bytes()
}

/// The clouds in a file, cleaned; Err with the words when it isn't one.
pub fn read(bytes: &[u8], new_id: &mut dyn FnMut() -> String) -> Result<Vec<CloudAccount>, String> {
    let not_ours = || w("f_import_not_clouds");
    if bytes.len() > MAX_IMPORT {
        return Err(not_ours());
    }
    let v: Value = std::str::from_utf8(bytes)
        .ok()
        .and_then(|t| serde_json::from_str(t).ok())
        .ok_or_else(not_ours)?;
    if v.get("app").and_then(Value::as_str) != Some(APP) {
        return Err(not_ours());
    }
    let Some(list) = v.get("clouds").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(list
        .iter()
        .take(MAX_CLOUDS)
        .filter_map(|c| CloudAccount::from_json(c, new_id))
        .filter_map(|c| clouds::clean(&c))
        .collect())
}

/// What an import says: "Added 2 saved clouds…" or "Your saved clouds were already on this phone."
pub fn added_words(n: usize) -> String {
    if n == 0 {
        w("f_clouds_none_new")
    } else {
        count("f_clouds_added", n as i64)
    }
}

/// The line under Saved clouds in Your data's tick boxes.
pub fn part_line(list: &[CloudAccount]) -> String {
    let n = list.iter().filter(|a| clouds::clean(a).is_some()).count();
    if n == 0 {
        w("f_clouds_none_saved")
    } else {
        count("f_clouds_saved", n as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clouds::CloudType;

    #[test]
    fn both_ways_as_0_20_4() {
        let a = CloudAccount {
            id: "a1".into(),
            kind: CloudType::Webdav,
            name: "Home".into(),
            address: "https://sam:pw@dav.example/x".into(),
            user: "sam".into(),
            folder: String::new(),
            port: 0,
            extra: Map::new(),
        };
        let saf = CloudAccount {
            id: "s".into(),
            kind: CloudType::Saf,
            ..a.clone()
        };
        let bytes = write(&[a, saf]);
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert_eq!(
            text,
            "{\n  \"app\": \"plenty-files\",\n  \"version\": 1,\n  \"clouds\": [\n    {\n      \"id\": \"a1\",\n      \"type\": \"webdav\",\n      \"name\": \"Home\",\n      \"address\": \"https:\\/\\/dav.example\\/x\",\n      \"user\": \"sam\",\n      \"folder\": \"\",\n      \"port\": 0,\n      \"extra\": {}\n    }\n  ]\n}"
        );
        let back = read(&bytes, &mut String::new).unwrap();
        assert_eq!(back.len(), 1);
        assert_eq!(back[0].address, "https://dav.example/x");
        assert!(read(b"{\"app\":\"plenty-notes\"}", &mut String::new).is_err());
        assert!(read(&vec![b' '; MAX_IMPORT + 1], &mut String::new).is_err());
        assert_eq!(
            read(b"{\"app\":\"plenty-files\"}", &mut String::new),
            Ok(vec![])
        );
        assert_eq!(
            added_words(0),
            "Your saved clouds were already on this phone."
        );
        assert!(added_words(2).starts_with("Added 2 saved clouds"));
        assert_eq!(
            file_name(2026, 12, 6, 9, 5),
            "plenty-files-clouds-2026-12-06-0905.json"
        );
    }
}
