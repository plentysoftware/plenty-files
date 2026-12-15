//! Your data (handover §6.9, §8): the settings file (every setting with 0.20.4's keys in one `Prefs`, with Plenty
//! Core's shared settings; this phone's own never in it, and only known scanner choices taken from one), the clouds
//! file both ways (exactly as 0.20.4), Transfer's parts, and What's stored. Passwords never go in any of them.

use files::clouds::CloudAccount;
use files::export;
use serde_json::{json, Map, Value};

use crate::keep::Kept;
use crate::phone::{tz, Ids, Phone};

/// The settings file's JSON: `{"plenty_settings": 1, "app": …, "Prefs": {…}}`.
pub fn settings_json(k: &Kept) -> Value {
    let mut prefs: Map<String, Value> = k.state.shared.to_prefs();
    for (key, v) in files::settings::defaults() {
        prefs.insert(key, v);
    }
    for (key, v) in &k.state.settings {
        if !files::settings::is_this_phone_only(key) {
            prefs.insert(key.clone(), v.clone());
        }
    }
    json!({"plenty_settings": 1, "app": crate::APP_ID, "Prefs": prefs})
}

/// Takes settings from a settings file or another phone (never this phone's own, only known scanner choices).
/// Returns how many were taken.
pub fn take_settings(k: &mut Kept, v: &Value) -> usize {
    let Some(p) = v.get("Prefs").and_then(Value::as_object) else {
        return 0;
    };
    let mut n = 0;
    let take = files::settings::to_take(p);
    for (key, val) in &take {
        if key == "plenty_secure_screen" || key == "plenty_screenshots_asked" {
            continue;
        }
        let value = match val {
            Value::Bool(b) => plenty_ui::settings::Value::Bool(*b),
            Value::Number(x) => plenty_ui::settings::Value::Int(x.as_i64().unwrap_or(0)),
            Value::String(s) => plenty_ui::settings::Value::Text(s.clone()),
            _ => plenty_ui::settings::Value::Text(String::new()),
        };
        if k.state.shared.set(key, &value) {
            n += 1;
            continue;
        }
        let ours = files::settings::defaults().contains_key(key)
            || key == files::settings::FAVORITES
            || key == files::sort::SORT_ORDER
            || key == files::sort::VIEW_TYPE
            || key == files::settings::DISPLAY_FILE_NAMES;
        if ours && k.state.settings.get(key) != Some(val) {
            k.state.settings.insert(key.clone(), val.clone());
            n += 1;
        }
    }
    let _ = k.save_state();
    n
}

/// The clouds file: its name and bytes, exactly as 0.20.4 writes it.
pub fn export_clouds(k: &Kept, phone: &dyn Phone) -> (String, Vec<u8>) {
    let z = jiff::Timestamp::from_millisecond(phone.now())
        .map(|t| t.to_zoned(tz(phone)))
        .ok();
    let name = match z {
        Some(z) => export::file_name(
            i32::from(z.year()),
            u32::try_from(z.month()).unwrap_or(1),
            u32::try_from(z.day()).unwrap_or(1),
            u32::try_from(z.hour()).unwrap_or(0),
            u32::try_from(z.minute()).unwrap_or(0),
        ),
        None => "plenty-files-clouds.json".into(),
    };
    (name, export::write(&k.state.clouds))
}

/// Brings clouds in from a file: the ones this phone hasn't got, each asking for its password on first open.
pub fn import_clouds(k: &mut Kept, phone: &dyn Phone, bytes: &[u8]) -> Result<String, String> {
    let ids = Ids::new(phone);
    let incoming = export::read(bytes, &mut ids.maker())?;
    let new: Vec<CloudAccount> = files::clouds::take_in(&k.state.clouds, &incoming);
    let n = new.len();
    for c in new {
        k.put_cloud(c);
    }
    let _ = k.save_state();
    Ok(export::added_words(n))
}

/// Brings remotes in from an rclone.conf (each asks for its password on first open).
pub fn import_rclone(k: &mut Kept, phone: &dyn Phone, bytes: &[u8]) -> String {
    let ids = Ids::new(phone);
    let text = if bytes.len() > files::rclone::MAX_FILE {
        String::new()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    };
    let list = files::rclone::parse(&text, &mut ids.maker());
    let n = list.len();
    for c in list {
        k.put_cloud(c);
    }
    let _ = k.save_state();
    if n == 0 {
        crate::w("c_rclone_none")
    } else {
        crate::fill("c_rclone_added", &[&n.to_string()])
    }
}

/// Transfer between devices' file (Plenty Core's Export everything, as 0.20.4's Move): the settings file and the
/// clouds file inside (never passwords, never files). Its name and bytes.
pub fn transfer(k: &Kept, phone: &dyn Phone) -> Result<(String, Vec<u8>), String> {
    use plenty_backup::everything::{self, Entry, Info, Part};
    let (clouds_name, clouds) = export_clouds(k, phone);
    let settings = settings_json(k).to_string().into_bytes();
    let data_name = format!("data/{clouds_name}");
    let parts = vec![
        Part::new(everything::DATA, &[everything::DATA], move || {
            Ok(Entry::bytes(&data_name, clouds))
        }),
        Part::new(everything::SETTINGS, &[everything::SETTINGS], move || {
            Ok(Entry::bytes("settings.json", settings))
        }),
    ];
    let info = Info {
        app: crate::APP_ID.into(),
        app_name: "Plenty Files".into(),
        version: Some(crate::VERSION.into()),
        made: phone.now(),
    };
    let mut out = std::io::Cursor::new(Vec::new());
    everything::write(&mut out, parts, &info).map_err(|_| crate::w("plenty_move_failed"))?;
    let day = jiff::Timestamp::from_millisecond(phone.now())
        .map(|t| t.to_zoned(tz(phone)).strftime("%Y-%m-%d").to_string())
        .unwrap_or_default();
    Ok((everything::file_name("files", &day), out.into_inner()))
}

/// Brings in a Transfer file (or a settings file, or a clouds file): settings taken by the settings rules, clouds
/// this phone hasn't got added. The words to say.
pub fn bring_in(k: &mut Kept, phone: &dyn Phone, bytes: &[u8]) -> Result<String, String> {
    if bytes.len() > 8 * 1024 * 1024 {
        return Err(crate::w("f_import_not_clouds"));
    }
    let mut data = Vec::new();
    if let Ok(Some(opened)) =
        plenty_backup::everything::open(std::io::Cursor::new(bytes), &mut data)
    {
        let mut said = Vec::new();
        if let Some(s) = opened
            .files
            .get("settings.json")
            .and_then(|b| serde_json::from_slice::<Value>(b).ok())
        {
            let n = take_settings(k, &s);
            said.push(crate::fill("f2_settings_taken", &[&n.to_string()]));
        }
        if !data.is_empty() {
            said.push(import_clouds(k, phone, &data)?);
        }
        return Ok(said.join(" "));
    }
    match serde_json::from_slice::<Value>(bytes) {
        Ok(v) if v.get("plenty_settings").is_some() => {
            let n = take_settings(k, &v);
            Ok(crate::fill("f2_settings_taken", &[&n.to_string()]))
        }
        _ => import_clouds(k, phone, bytes),
    }
}

/// What's stored on this phone, in words.
pub fn whats_stored(k: &Kept) -> String {
    let clouds = k.state.clouds.len();
    let binned = k.bin().len();
    format!(
        "{} {}, {} in the recycle bin, {} favourites. Your files stay in your phone's own folders.",
        clouds,
        if clouds == 1 {
            "saved cloud"
        } else {
            "saved clouds"
        },
        binned,
        k.favourites().len()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    #[test]
    fn settings_file_and_clouds_file() {
        let d = tempfile::tempdir().unwrap();
        let phone = Fake::new(d.path().to_path_buf());
        let mut k = Kept::open(&phone).unwrap();
        k.set(files::settings::SHOW_HIDDEN, Value::Bool(true));
        k.set(files::settings::HOME_FOLDER, Value::from("/mine"));
        let f = settings_json(&k);
        assert_eq!(f["Prefs"]["show_hidden"], true);
        assert!(f["Prefs"].get("home_folder").is_none());
        assert_eq!(f["Prefs"]["plenty_files_scan_format"], "pdf");
        let mut other = Kept::open_in(&d.path().join("other")).unwrap();
        let n = take_settings(
            &mut other,
            &json!({"Prefs": {"show_hidden": true, "home_folder": "/x", "plenty_files_scan_page": "huge"}}),
        );
        assert_eq!(n, 1);
        assert!(other.on(files::settings::SHOW_HIDDEN));
        let text = r#"{"app":"plenty-files","version":1,"clouds":[{"id":"c1","type":"webdav","name":"D","address":"https://d","user":"","folder":"","port":0,"extra":{}}]}"#;
        assert!(import_clouds(&mut k, &phone, text.as_bytes())
            .unwrap()
            .starts_with("Added 1"));
        assert_eq!(
            import_clouds(&mut k, &phone, text.as_bytes()).unwrap(),
            "Your saved clouds were already on this phone."
        );
        let (name, bytes) = export_clouds(&k, &phone);
        assert!(name.starts_with("plenty-files-clouds-2026-12-"));
        assert!(String::from_utf8(bytes).unwrap().contains("\"id\": \"c1\""));
        assert!(import_rclone(&mut k, &phone, b"[n]\ntype = sftp\nhost = h\n").contains('1'));
        // Transfer between devices: the settings and the clouds into another phone
        let (name, file) = transfer(&k, &phone).unwrap();
        assert!(name.contains("files"));
        let mut fresh = Kept::open_in(&d.path().join("fresh")).unwrap();
        let said = bring_in(&mut fresh, &phone, &file).unwrap();
        assert!(said.contains("Added"), "{said}");
        assert!(fresh.on(files::settings::SHOW_HIDDEN));
        assert_eq!(fresh.state.clouds.len(), k.state.clouds.len());
        assert!(bring_in(&mut fresh, &phone, b"junk").is_err());
    }
}
