//! Every setting Plenty Files keeps, with 0.20.4's keys and defaults (App.kt's `addDefaults`, `Config`), the rules for
//! taking one from a file or a sync (the scanner's choices, this phone's own keys), and the choices Settings offers.

use serde_json::{Map, Value};

/// Show hidden files (off).
pub const SHOW_HIDDEN: &str = "show_hidden";
/// Hidden files shown for now from a folder's ⋮ (this phone's own).
pub const TEMPORARILY_SHOW_HIDDEN: &str = "temporarily_show_hidden";
/// Press back twice to leave (on).
pub const PRESS_BACK_TWICE: &str = "press_back_twice";
/// Home folder (this phone's own; empty: This phone).
pub const HOME_FOLDER: &str = "home_folder";
/// Root access (off; rooted phones only).
pub const ENABLE_ROOT_ACCESS: &str = "enable_root_access";
/// Whether the phone was found rooted.
pub const IS_ROOT_AVAILABLE: &str = "is_root_available";
/// The text editor's zoom (1.2).
pub const EDITOR_TEXT_ZOOM: &str = "editor_text_zoom";
/// Grid columns, upright (this phone's own; 4).
pub const FILE_COLUMN_CNT: &str = "file_column_cnt";
/// Grid columns, sideways (this phone's own; 8).
pub const FILE_LANDSCAPE_COLUMN_CNT: &str = "file_landscape_column_cnt";
/// Names under pictures in the grid (on).
pub const DISPLAY_FILE_NAMES: &str = "display_file_names";
/// Favourites: a set of folder paths.
pub const FAVORITES: &str = "favorites";
/// Search inside documents (on).
pub const SEARCH_INSIDE: &str = "plenty_files_search_inside";
/// When the search-inside list was last brought up to date (this phone's own).
pub const SEARCH_INSIDE_AT: &str = "plenty_files_search_inside_at";
/// Open documents in Plenty Files (on).
pub const OPEN_OWN: &str = "plenty_files_open_own";
/// Large file size in MB (100).
pub const LARGE_MB: &str = "plenty_files_large_mb";
/// Old screenshots after, in days (30).
pub const SCREENS_DAYS: &str = "plenty_files_screens_days";
/// Old downloads after, in days (90).
pub const DOWNLOADS_DAYS: &str = "plenty_files_downloads_days";
/// Take the picture by itself (off).
pub const SCAN_AUTO: &str = "plenty_files_scan_auto";
/// The scanner's look (AUTO).
pub const SCAN_LOOK: &str = "plenty_files_scan_look";
/// Save scans as (pdf).
pub const SCAN_FORMAT: &str = "plenty_files_scan_format";
/// Make the text selectable (on).
pub const SCAN_TEXT: &str = "plenty_files_scan_text";
/// Page size (a4).
pub const SCAN_PAGE: &str = "plenty_files_scan_page";
/// Save scans to (this phone's own; empty: Documents › Scans).
pub const SCAN_FOLDER: &str = "plenty_files_scan_folder";
/// This phone's name for nearby sharing (this phone's own; empty: the phone's model).
pub const SHARE_NAME: &str = "plenty_files_share_name";
/// Visible to phones nearby (on).
pub const SHARE_VISIBLE: &str = "plenty_files_share_visible";
/// Work with LocalSend (on).
pub const SHARE_LOCALSEND: &str = "plenty_files_share_localsend";
/// Save received files to (this phone's own; empty: Download › Plenty Files).
pub const SHARE_FOLDER: &str = "plenty_files_share_folder";

/// The scanner's looks, as 0.20.4 keeps them.
pub const LOOKS: [&str; 4] = ["AUTO", "COLOUR", "GREY", "BLACK_WHITE"];
/// Save scans as.
pub const FORMATS: [&str; 3] = ["pdf", "jpg", "png"];
/// Page sizes.
pub const PAGES: [&str; 3] = ["a4", "letter", "fit"];
/// Large file sizes in MB.
pub const LARGE_CHOICES: [i64; 5] = [50, 100, 250, 500, 1024];
/// Old screenshots after, in days.
pub const SCREENS_CHOICES: [i64; 4] = [7, 30, 90, 365];
/// Old downloads after, in days.
pub const DOWNLOADS_CHOICES: [i64; 4] = [30, 90, 180, 365];

/// Every default Plenty Files adds to the shared settings file (0.20.4's `addDefaults`), in its order.
pub fn defaults() -> Map<String, Value> {
    let mut m = Map::new();
    let mut put = |k: &str, v: Value| {
        m.insert(k.to_string(), v);
    };
    put(SHOW_HIDDEN, Value::Bool(false));
    put(PRESS_BACK_TWICE, Value::Bool(true));
    put(DISPLAY_FILE_NAMES, Value::Bool(true));
    put("show_tabs", Value::from(7));
    put(EDITOR_TEXT_ZOOM, Value::from(1.2));
    put(SEARCH_INSIDE, Value::Bool(true));
    put(OPEN_OWN, Value::Bool(true));
    put(LARGE_MB, Value::from(100));
    put(SCREENS_DAYS, Value::from(30));
    put(DOWNLOADS_DAYS, Value::from(90));
    put(SCAN_AUTO, Value::Bool(false));
    put(SCAN_LOOK, Value::from("AUTO"));
    put(SCAN_FORMAT, Value::from("pdf"));
    put(SCAN_TEXT, Value::Bool(true));
    put(SCAN_PAGE, Value::from("a4"));
    put(SHARE_VISIBLE, Value::Bool(true));
    put(SHARE_LOCALSEND, Value::Bool(true));
    m
}

/// The keys that are this phone's own (0.20.4's `phoneOnly`): never in a settings file, Transfer or a sync.
pub const PHONE_ONLY: [&str; 8] = [
    HOME_FOLDER,
    SCAN_FOLDER,
    SHARE_FOLDER,
    SHARE_NAME,
    FILE_COLUMN_CNT,
    FILE_LANDSCAPE_COLUMN_CNT,
    TEMPORARILY_SHOW_HIDDEN,
    SEARCH_INSIDE_AT,
];

/// Whether a key is about this phone rather than the person (0.20.4's `FilesSync.THIS_PHONE_ONLY` pattern, case
/// ignored): root, path, uri, tree, folder, otg, starting sd_, volume, external, internal_storage, device,
/// share_name, starting was_ or last_, temporarily, protected, column, ending _cnt, starting plenty_connect or
/// plenty_welcome. Never sent, never taken from another phone or a file.
pub fn is_this_phone_only(key: &str) -> bool {
    let k = key.to_lowercase();
    const ANYWHERE: [&str; 13] = [
        "root",
        "path",
        "uri",
        "tree",
        "folder",
        "otg",
        "volume",
        "external",
        "internal_storage",
        "device",
        "share_name",
        "temporarily",
        "protected",
    ];
    ANYWHERE.iter().any(|p| k.contains(p))
        || k.contains("column")
        || k.starts_with("sd_")
        || k.starts_with("was_")
        || k.starts_with("last_")
        || k.ends_with("_cnt")
        || k.starts_with("plenty_connect")
        || k.starts_with("plenty_welcome")
        || PHONE_ONLY.contains(&key)
}

/// Whether a text setting's value is one Plenty Files knows (0.20.4's `appTextRules`). Other keys pass.
pub fn text_ok(key: &str, value: &str) -> bool {
    match key {
        SCAN_FORMAT => FORMATS.contains(&value),
        SCAN_PAGE => PAGES.contains(&value),
        SCAN_LOOK => LOOKS.contains(&value),
        _ => true,
    }
}

/// The settings in `values` (a settings file's `Prefs`, or a sync's) that may be taken here: nothing of this
/// phone's own, and only known scanner choices.
pub fn to_take(values: &Map<String, Value>) -> Map<String, Value> {
    values
        .iter()
        .filter(|(k, v)| !is_this_phone_only(k) && v.as_str().is_none_or(|s| text_ok(k, s)))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// The settings that go out (to Plenty Connect): nothing of this phone's own.
pub fn to_send(values: &Map<String, Value>) -> Map<String, Value> {
    values
        .iter()
        .filter(|(k, _)| !is_this_phone_only(k))
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// The scanner's look in words.
pub fn look_word(v: &str) -> &'static str {
    match v {
        "COLOUR" => "s_look_colour",
        "GREY" => "s_look_grey",
        "BLACK_WHITE" => "s_look_bw",
        _ => "s_look_auto",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn this_phone_only_as_0_20_4() {
        for k in [
            HOME_FOLDER,
            SCAN_FOLDER,
            SHARE_NAME,
            FILE_COLUMN_CNT,
            "enable_root_access",
            "is_root_available",
            "otg_tree_uri",
            "sd_card_path",
            "was_storage_analysis_tab_added",
            "last_sync",
            "temporarily_show_hidden",
            "plenty_connect_joined",
            SEARCH_INSIDE_AT,
        ] {
            assert!(is_this_phone_only(k), "{k}");
        }
        for k in [
            SHOW_HIDDEN,
            SCAN_FORMAT,
            LARGE_MB,
            "sort_order",
            FAVORITES,
            "plenty_theme",
        ] {
            assert!(!is_this_phone_only(k), "{k}");
        }
        // a folder's own sort holds its path: never sent (its key says "folder")
        assert!(is_this_phone_only(
            "sort_folder_/storage/emulated/0/download"
        ));
    }

    #[test]
    fn scanner_rules() {
        let mut m = Map::new();
        m.insert(SCAN_FORMAT.into(), Value::from("gif"));
        m.insert(SCAN_PAGE.into(), Value::from("letter"));
        m.insert(HOME_FOLDER.into(), Value::from("/x"));
        m.insert(SHOW_HIDDEN.into(), Value::Bool(true));
        let t = to_take(&m);
        assert_eq!(t.len(), 2);
        assert!(t.contains_key(SCAN_PAGE) && t.contains_key(SHOW_HIDDEN));
        assert_eq!(defaults().len(), 17);
    }
}
