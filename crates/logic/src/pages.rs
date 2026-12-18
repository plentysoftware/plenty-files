//! Files' own Settings pages (handover §6): the main page in the family order (Plenty Connect; Your data and the
//! Recycle bin, no Backups; **Files**: Accounts and clouds, Browsing, Clean, Scanner, Sharing, Safe folder;
//! Notifications; Permissions; Look and feel; Privacy and security; Advanced on a rooted phone only; Help, Send
//! feedback, About), each page with 0.20.4's keys, defaults and words.

use files::clean::mb_words;
use files::settings as s;
use plenty_ui::settings::{make, App, Need, NeedGroup, Page, Row, Section, Value};

use crate::keep::Kept;
use crate::{fill, w};

/// Accounts and clouds.
pub const ACCOUNTS: &str = "fs_accounts";
/// Browsing.
pub const BROWSING: &str = "fs_browsing";
/// Clean.
pub const CLEAN: &str = "fs_clean";
/// Scanner.
pub const SCANNER: &str = "fs_scanner";
/// Sharing.
pub const SHARING: &str = "fs_sharing";
/// Safe folder.
pub const SAFE: &str = "fs_safe";
/// Advanced (rooted phones).
pub const ADVANCED: &str = "fs_advanced";

/// What Android allows now.
#[derive(Debug, Clone, Copy, Default)]
pub struct Allowed {
    /// All files access.
    pub all_files: bool,
    /// The camera.
    pub camera: bool,
    /// Notifications.
    pub notifications: bool,
    /// A rooted phone.
    pub rooted: bool,
}

/// Files as Plenty Core's shared Settings sees it.
pub fn app(rooted: bool) -> App {
    App {
        name: "Files".into(),
        description: "How Plenty Files looks and works, your clouds, the scanner and your data"
            .into(),
        connect: true,
        other_sync: true,
        backups: false,
        bin: true,
        own: vec![make::section(
            Some("Files"),
            vec![
                make::opens(&w("fs_accounts"), "cloud", ACCOUNTS),
                make::opens(&w("fs_browsing"), "folder", BROWSING),
                make::opens(&w("fs_clean"), "clean", CLEAN),
                make::opens(&w("fs_scanner"), "scan", SCANNER),
                make::opens(&w("fs_sharing"), "share", SHARING),
                make::opens(&w("fs_safe"), "lock", SAFE),
            ],
        )],
        notifications: true,
        permissions: true,
        advanced: rooted,
        help_page: Some("https://github.com/plentysoftware/plenty-files#help".into()),
        version: crate::VERSION.into(),
        home_assistant: false,
        widgets: Vec::new(),
        bottom_bar: true,
        export: Default::default(),
    }
}

/// The credits in About (handover §4 #20): the LocalSend protocol and each crate. No Fossify: none of its code is
/// in the rewrite.
pub fn credits() -> Vec<String> {
    [
        "LocalSend (its open sharing protocol)",
        "Slint (GPL-3.0)",
        "serde_json (MIT or Apache-2.0)",
        "sha2 and base64 (MIT or Apache-2.0)",
        "unicode-normalization (MIT or Apache-2.0)",
        "jiff (MIT or Unlicense)",
        "rusqlite and SQLite (MIT; public domain)",
        "ureq and rustls (MIT or Apache-2.0)",
        "ocrs and rten, with the ocrs models (MIT or Apache-2.0; models CC BY-SA 4.0)",
        "image (MIT or Apache-2.0)",
        "qrcode (MIT or Apache-2.0)",
        "zxing-android-embedded (Apache-2.0)",
        "zip, flate2, tar, lzma-rs and ruzstd (MIT or Apache-2.0)",
        "sevenz-rust2 (Apache-2.0); bzip2 with libbz2-rs-sys (MIT or Apache-2.0; bzip2 licence)",
        "quick-xml (MIT) and csv (MIT or Unlicense)",
        "pulldown-cmark and pdf-writer (MIT or Apache-2.0)",
        "lopdf (MIT)",
        "russh and russh-sftp (Apache-2.0), with tokio (MIT)",
        "suppaftp (MIT or Apache-2.0) and webpki-roots (CDLA-Permissive-2.0 or MPL-2.0)",
        "rcgen and socket2 (MIT or Apache-2.0), ring (ISC and others)",
        "symphonia (MPL-2.0), for playing songs",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect()
}

/// Your data's own section.
pub fn your_data() -> Vec<Section> {
    vec![make::section(
        Some("Other apps and files"),
        vec![
            make::chooser_row(
                "Saved clouds as a file",
                "Names, addresses and usernames, never passwords",
                "export",
                "export_clouds",
            ),
            make::chooser_row(
                "Bring in saved clouds",
                "From a Plenty Files clouds file",
                "import",
                "import_clouds",
            ),
            make::chooser_row(
                &w("c_rclone"),
                &w("c_rclone_info"),
                "import",
                "import_rclone",
            ),
            make::note(&w("fs_data_note")),
        ],
    )]
}

/// What this app sends to Plenty Connect.
pub fn kinds(k: &Kept) -> Vec<(String, String, bool)> {
    vec![(
        "settings".into(),
        "Settings and saved clouds".into(),
        k.state.own.send_settings,
    )]
}

fn folder_words(path: &str, fallback: &str) -> String {
    if path.is_empty() {
        fallback.to_string()
    } else {
        path.replace("/storage/emulated/0", "This phone")
            .replace('/', " › ")
    }
}

fn accounts(k: &Kept) -> Page {
    let mut rows: Vec<Row> = k
        .state
        .clouds
        .iter()
        .map(|c| Row::Page {
            title: c.name.clone(),
            icon: "cloud",
            page: format!("cloud:{}", c.id),
            summary: Some(c.kind.label()),
        })
        .collect();
    rows.push(make::action(
        &w("f_add_cloud"),
        None,
        "add_cloud",
        None,
        false,
    ));
    make::page(
        ACCOUNTS,
        &w("fs_accounts"),
        &w("fs_accounts_desc"),
        vec![
            make::section(None, rows),
            make::section(None, vec![make::note(&w("fs_accounts_note"))]),
        ],
    )
}

fn browsing(k: &Kept) -> Page {
    make::page(
        BROWSING,
        &w("fs_browsing"),
        &w("fs_browsing_desc"),
        vec![
            make::section(
                Some(&w("fs_in_folders")),
                vec![
                    make::toggle(
                        &w("fs_show_hidden"),
                        Some(&w("fs_show_hidden_info")),
                        s::SHOW_HIDDEN,
                        k.on(s::SHOW_HIDDEN),
                        None,
                    ),
                    make::action(
                        &w("fs_home_folder"),
                        Some(&w("fs_home_folder_info")),
                        "home_folder",
                        Some(&folder_words(&k.text(s::HOME_FOLDER), &w("f_this_phone"))),
                        false,
                    ),
                    make::toggle(
                        &w("fs_back_twice"),
                        None,
                        s::PRESS_BACK_TWICE,
                        k.on(s::PRESS_BACK_TWICE),
                        None,
                    ),
                    make::toggle(
                        &w("ix_setting"),
                        Some(&w("ix_setting_info")),
                        s::SEARCH_INSIDE,
                        k.on(s::SEARCH_INSIDE),
                        None,
                    ),
                ],
            ),
            make::section(
                Some(&w("fs_opening")),
                vec![
                    make::toggle(
                        &w("fs_open_as"),
                        Some(&w("fs_open_as_info")),
                        s::OPEN_OWN,
                        k.on(s::OPEN_OWN),
                        None,
                    ),
                    make::action(
                        &w("fs_default_apps"),
                        Some(&w("fs_default_apps_info")),
                        "defaults",
                        None,
                        false,
                    ),
                ],
            ),
        ],
    )
}

fn clean(k: &Kept) -> Page {
    let opts = |list: &[i64], words: &dyn Fn(i64) -> String| -> Vec<(Value, String)> {
        list.iter().map(|v| (Value::Int(*v), words(*v))).collect()
    };
    let days = |d: i64| fill("fs_days", &[&d.to_string()]);
    make::page(
        CLEAN,
        &w("fs_clean"),
        &w("fs_clean_desc"),
        vec![
            make::section(
                None,
                vec![
                    make::choice(
                        &w("fs_clean_large_size"),
                        Some(&w("fs_clean_large_info")),
                        s::LARGE_MB,
                        opts(&s::LARGE_CHOICES, &mb_words),
                        Value::Int(k.number(s::LARGE_MB, 100)),
                    ),
                    make::choice(
                        &w("fs_clean_old_screens"),
                        Some(&w("fs_clean_old_screens_info")),
                        s::SCREENS_DAYS,
                        opts(&s::SCREENS_CHOICES, &days),
                        Value::Int(k.number(s::SCREENS_DAYS, 30)),
                    ),
                    make::choice(
                        &w("fs_clean_old_downloads"),
                        Some(&w("fs_clean_old_downloads_info")),
                        s::DOWNLOADS_DAYS,
                        opts(&s::DOWNLOADS_CHOICES, &days),
                        Value::Int(k.number(s::DOWNLOADS_DAYS, 90)),
                    ),
                ],
            ),
            make::section(None, vec![make::note(&w("fs_clean_promise"))]),
        ],
    )
}

fn scanner(k: &Kept) -> Page {
    let text_opts = |list: &[(&str, String)]| -> Vec<(Value, String)> {
        list.iter()
            .map(|(v, n)| (Value::Text((*v).to_string()), n.clone()))
            .collect()
    };
    let looks: Vec<(&str, String)> = s::LOOKS.iter().map(|l| (*l, w(s::look_word(l)))).collect();
    let formats = vec![
        ("pdf", w("s_as_pdf")),
        ("jpg", w("s_as_jpg")),
        ("png", w("s_as_png")),
    ];
    let pages = vec![
        ("a4", "A4".to_string()),
        ("letter", "US Letter".to_string()),
        ("fit", w("fs_scan_page_fit")),
    ];
    make::page(
        SCANNER,
        &w("fs_scanner"),
        &w("fs_scanner_desc"),
        vec![
            make::section(
                Some(&w("fs_scan_taking")),
                vec![
                    make::toggle(
                        &w("fs_scan_auto"),
                        Some(&w("fs_scan_auto_info")),
                        s::SCAN_AUTO,
                        k.on(s::SCAN_AUTO),
                        None,
                    ),
                    make::choice(
                        &w("fs_scan_look"),
                        None,
                        s::SCAN_LOOK,
                        text_opts(&looks),
                        Value::Text(k.text(s::SCAN_LOOK)),
                    ),
                ],
            ),
            make::section(
                Some(&w("fs_scan_saving")),
                vec![
                    make::choice(
                        &w("fs_scan_format"),
                        None,
                        s::SCAN_FORMAT,
                        text_opts(&formats),
                        Value::Text(k.text(s::SCAN_FORMAT)),
                    ),
                    make::toggle(
                        &w("fs_scan_text"),
                        Some(&w("fs_scan_text_info")),
                        s::SCAN_TEXT,
                        k.on(s::SCAN_TEXT),
                        None,
                    ),
                    make::choice(
                        &w("fs_scan_page"),
                        Some(&w("fs_scan_page_info")),
                        s::SCAN_PAGE,
                        text_opts(&pages),
                        Value::Text(k.text(s::SCAN_PAGE)),
                    ),
                    make::action(
                        &w("fs_scan_folder"),
                        None,
                        "scan_folder",
                        Some(&folder_words(
                            &k.text(s::SCAN_FOLDER),
                            "This phone › Documents › Scans",
                        )),
                        false,
                    ),
                ],
            ),
        ],
    )
}

fn sharing(k: &Kept, phone_name: &str) -> Page {
    let name = Some(k.text(s::SHARE_NAME))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| phone_name.to_string());
    make::page(
        SHARING,
        &w("fs_sharing"),
        &w("fs_sharing_desc"),
        vec![
            make::section(
                None,
                vec![
                    make::action(
                        &w("fs_device_name"),
                        Some(&w("fs_device_name_info")),
                        "share_name",
                        Some(&name),
                        false,
                    ),
                    make::toggle(
                        &w("fs_visible"),
                        Some(&w("fs_visible_info")),
                        s::SHARE_VISIBLE,
                        k.on(s::SHARE_VISIBLE),
                        None,
                    ),
                    make::toggle(
                        &w("fs_localsend"),
                        Some(&w("fs_localsend_info")),
                        s::SHARE_LOCALSEND,
                        k.on(s::SHARE_LOCALSEND),
                        None,
                    ),
                    make::action(
                        &w("fs_save_received"),
                        None,
                        "share_folder",
                        Some(&folder_words(
                            &k.text(s::SHARE_FOLDER),
                            "This phone › Download › Plenty Files",
                        )),
                        false,
                    ),
                ],
            ),
            make::section(None, vec![make::note(&w("fs_sharing_note"))]),
        ],
    )
}

fn safe() -> Page {
    make::page(
        SAFE,
        &w("fs_safe"),
        &w("fs_safe_desc"),
        vec![make::section(
            None,
            vec![
                make::note(&w("fs_safe_note")),
                make::action(&w("fs_safe_open"), None, "open_safe", None, false),
            ],
        )],
    )
}

fn advanced(k: &Kept) -> Page {
    make::page(
        ADVANCED,
        &w("fs_advanced"),
        "",
        vec![make::section(
            None,
            vec![make::toggle(
                &w("fs_root"),
                Some(&w("fs_root_info")),
                s::ENABLE_ROOT_ACCESS,
                k.on(s::ENABLE_ROOT_ACCESS),
                None,
            )],
        )],
    )
}

fn cloud_page(k: &Kept, id: &str) -> Option<Page> {
    let c = k.cloud(id)?;
    Some(make::page(
        &format!("cloud:{id}"),
        &c.name,
        &c.line(),
        vec![make::section(
            None,
            vec![
                make::action(&w("fs_cloud_open"), None, "cloud_open", None, false),
                make::action(&w("fs_cloud_edit"), None, "cloud_edit", None, false),
                make::action(
                    &w("fs_cloud_remove"),
                    Some(&w("fs_cloud_remove_info")),
                    "cloud_remove",
                    None,
                    true,
                ),
            ],
        )],
    ))
}

fn notifications(a: Allowed) -> Page {
    let mut rows = Vec::new();
    if !a.notifications {
        rows.push(make::action(
            plenty_ui::words::word("plenty_core_allow_notifications"),
            Some(&w("fs_why_notifications")),
            "notifications",
            None,
            false,
        ));
    }
    rows.push(make::toggle(
        "Copying and moving",
        None,
        "notify_copying",
        true,
        Some("How a long copy or move is going"),
    ));
    rows.push(make::toggle(
        "File arrived",
        None,
        "notify_arrived",
        true,
        Some("When someone sends you files, through Plenty Connect or from a phone nearby"),
    ));
    plenty_ui::settings::notifications(vec![make::section(None, rows)], true)
}

fn permissions(a: Allowed) -> Page {
    plenty_ui::settings::permissions_grouped(
        &[NeedGroup {
            label: "Files".into(),
            needs: vec![
                Need {
                    id: "all_files",
                    title: "All files".into(),
                    why: w("fs_why_all_files"),
                    allowed: a.all_files,
                },
                Need {
                    id: "camera",
                    title: plenty_ui::words::word("plenty_perm_camera").to_string(),
                    why: w("fs_why_camera"),
                    allowed: a.camera,
                },
                Need {
                    id: "notifications",
                    title: plenty_ui::words::word("plenty_perm_notifications").to_string(),
                    why: w("fs_why_notifications"),
                    allowed: a.notifications,
                },
            ],
        }],
        None,
    )
}

/// One of Files' pages, or None for a shared one.
pub fn page(k: &Kept, id: &str, a: Allowed, phone_name: &str) -> Option<Page> {
    match id {
        ACCOUNTS => Some(accounts(k)),
        BROWSING => Some(browsing(k)),
        CLEAN => Some(clean(k)),
        SCANNER => Some(scanner(k)),
        SHARING => Some(sharing(k, phone_name)),
        SAFE => Some(safe()),
        ADVANCED => Some(advanced(k)),
        plenty_ui::settings::ids::NOTIFICATIONS => Some(notifications(a)),
        plenty_ui::settings::ids::PERMISSIONS => Some(permissions(a)),
        _ => id.strip_prefix("cloud:").and_then(|c| cloud_page(k, c)),
    }
}

/// A setting changed on one of Files' pages. Whether it was Files'.
pub fn set(k: &mut Kept, key: &str, v: &Value) -> bool {
    let known = s::defaults().contains_key(key) || key == s::ENABLE_ROOT_ACCESS;
    if !known {
        return false;
    }
    let value = match v {
        Value::Bool(b) => serde_json::Value::Bool(*b),
        Value::Int(i) => serde_json::Value::from(*i),
        Value::Text(t) => {
            if !s::text_ok(key, t) {
                return true;
            }
            serde_json::Value::from(t.clone())
        }
    };
    k.set(key, value);
    let _ = k.save_state();
    true
}

/// Privacy and security's "Going online": every place Files can reach, and what for.
pub fn online() -> Vec<Row> {
    vec![
        make::note(&w("f3_online_clouds")),
        make::note(&w("f3_online_nearby")),
        make::note(&w("f3_online_connect")),
        make::note(&w("f3_online_ocr")),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_have_0_20_4s_keys() {
        let (_d, mut k) = crate::keep::temp();
        let p = page(&k, BROWSING, Allowed::default(), "Pixel 9a").unwrap();
        assert_eq!(p.title, "Browsing");
        assert!(page(&k, SCANNER, Allowed::default(), "").is_some());
        assert!(page(&k, "nope", Allowed::default(), "").is_none());
        assert!(set(&mut k, s::LARGE_MB, &Value::Int(250)));
        assert_eq!(k.number(s::LARGE_MB, 0), 250);
        assert!(set(&mut k, s::SCAN_FORMAT, &Value::Text("gif".into())));
        assert_eq!(k.text(s::SCAN_FORMAT), "pdf");
        assert!(!set(&mut k, "plenty_theme", &Value::Int(1)));
        assert_eq!(app(false).own.len(), 1);
    }
}
