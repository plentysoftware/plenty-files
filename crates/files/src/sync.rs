//! What Plenty Files keeps on Plenty Connect (0.20.4's `FilesSync`): one private `settings` record, id
//! `files-<person>`, `{"app": "org.plentysoftware.files", "values": {"settings": …, "clouds": […], "removed": […]}}`.
//! Settings without this phone's own; clouds cleaned (never passwords, never files); the clouds removed here, so the
//! other phones remove them too. Records from Plenty Files before the move (`family.plenty.files`) are ours too.

use serde_json::{Map, Value};

use crate::clouds::{self, CloudAccount, MAX_CLOUDS};
use crate::settings;

/// The collection.
pub const SETTINGS: &str = "settings";
/// The app ID in the record.
pub const APP_ID: &str = "org.plentysoftware.files";
/// Plenty Files before the move to Plenty Software (4 Dec 2026).
pub const OLD_APP_IDS: [&str; 1] = ["family.plenty.files"];

/// The record's id for a person.
pub fn record_id(person: Option<&str>) -> String {
    format!("files-{}", person.unwrap_or("me"))
}

/// Whether a record's app is this one (or Plenty Files before the move); a debug build's `.debug` is ignored.
pub fn is_mine(app: Option<&str>) -> bool {
    let Some(a) = app else {
        return false;
    };
    let a = a.strip_suffix(".debug").unwrap_or(a);
    a == APP_ID || OLD_APP_IDS.contains(&a)
}

/// The settings file's JSON as it's sent: its `Prefs` without this phone's own keys.
pub fn settings_to_send(file: &Value) -> Value {
    without_phone_keys(file)
}

/// Settings from another phone, without anything about that phone (and only known scanner choices).
pub fn settings_to_take(file: &Value) -> Value {
    let mut out = file.clone();
    if let Some(p) = file.get("Prefs").and_then(Value::as_object) {
        if let Some(o) = out.as_object_mut() {
            o.insert("Prefs".into(), Value::Object(settings::to_take(p)));
        }
    }
    out
}

fn without_phone_keys(file: &Value) -> Value {
    let mut out = file.clone();
    if let Some(p) = file.get("Prefs").and_then(Value::as_object) {
        if let Some(o) = out.as_object_mut() {
            o.insert("Prefs".into(), Value::Object(settings::to_send(p)));
        }
    }
    out
}

/// The record's data.
pub fn record(settings_file: &Value, list: &[CloudAccount], removed: &[String]) -> Value {
    let mut values = Map::new();
    values.insert("settings".into(), settings_to_send(settings_file));
    values.insert(
        "clouds".into(),
        Value::Array(
            list.iter()
                .filter_map(clouds::clean)
                .map(|a| a.to_json())
                .collect(),
        ),
    );
    values.insert(
        "removed".into(),
        Value::Array(removed.iter().map(|r| Value::from(r.clone())).collect()),
    );
    let mut o = Map::new();
    o.insert("app".into(), Value::from(APP_ID));
    o.insert("values".into(), Value::Object(values));
    Value::Object(o)
}

/// What a record from the server holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Incoming {
    /// The settings file to take (already without the other phone's own), if any.
    pub settings: Option<Value>,
    /// The clouds, cleaned (at most 200).
    pub clouds: Vec<CloudAccount>,
    /// Clouds removed on another phone.
    pub removed: Vec<String>,
}

/// Reads a record's data; None when it isn't Plenty Files'.
pub fn read(data: &Value, new_id: &mut dyn FnMut() -> String) -> Option<Incoming> {
    if !is_mine(data.get("app").and_then(Value::as_str)) {
        return None;
    }
    let values = data.get("values")?;
    let clouds = values
        .get("clouds")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .take(MAX_CLOUDS)
                .filter_map(|c| CloudAccount::from_json(c, new_id))
                .filter_map(|c| clouds::clean(&c))
                .collect()
        })
        .unwrap_or_default();
    let removed = values
        .get("removed")
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect()
        })
        .unwrap_or_default();
    Some(Incoming {
        settings: values.get("settings").map(settings_to_take),
        clouds,
        removed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_record() {
        let file = json!({"Prefs": {"show_hidden": true, "home_folder": "/x", "plenty_files_scan_format": "gif"}});
        let r = record(&file, &[], &["gone".into()]);
        assert_eq!(
            r,
            json!({"app": APP_ID, "values": {"settings": {"Prefs": {"show_hidden": true, "plenty_files_scan_format": "gif"}}, "clouds": [], "removed": ["gone"]}})
        );
        let back = read(&r, &mut String::new).unwrap();
        assert_eq!(back.removed, ["gone"]);
        assert_eq!(back.settings, Some(json!({"Prefs": {"show_hidden": true}})));
        assert!(read(
            &json!({"app": "org.plentysoftware.notes", "values": {}}),
            &mut String::new
        )
        .is_none());
        assert!(is_mine(Some("family.plenty.files")));
        assert!(is_mine(Some("org.plentysoftware.files.debug")));
        assert_eq!(record_id(Some("p1")), "files-p1");
    }
}
