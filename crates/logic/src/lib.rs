//! Plenty Files' app logic, with no screens: what the Slint app (`crates/app`) and the shell's hooks use, all
//! testable on a computer through the Phone trait.
//!
//! - [`phone::Phone`]: everything the logic asks of the phone (the shell on Android, `fake` in tests).
//! - [`keep`]: what's kept (the settings, favourites, sorts and views, saved clouds, the sync bookkeeping, the file
//!   bin in Plenty Core's store), beside 0.20.4's own folders, which are never moved.
//! - [`takeover`]: 0.20.4's files read once and moved in; the old files are only read.
//! - [`fsops`]: folders listed, sorted and searched; categories and recent files; copying and moving a piece at a
//!   time; rename, new, the file bin with Undo; the safe folder.
//! - [`cleaning`]: Clean's look through the phone.
//! - [`connect`]: Plenty Connect's one `settings` record (settings and saved clouds, never passwords or files).
//! - [`data`]: Your data (the settings file, the clouds file both ways), What's stored.
//! - [`pages`]: Files' own Settings pages.
//! - [`archives`]: Zip and Unzip, and looking inside other archives. [`remote`]: browsing clouds (WebDAV, S3).
//! - [`parcels`]: Send through Plenty Connect and parcels waiting. [`docsearch`]: search inside documents.
//! - [`pdfedit`]: marking up a PDF (drawing, highlighting, typing, signing), its form, a password, a smaller copy.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod archives;
pub mod cleaning;
pub mod connect;
pub mod data;
pub mod devices;
pub mod docsearch;
pub mod fake;
pub mod fsops;
pub mod keep;
pub mod nearby;
pub mod pages;
pub mod parcels;
pub mod pdfedit;
pub mod phone;
pub mod places;
pub mod remote;
pub mod takeover;

/// The app colour (handover §3).
pub const BAR: u32 = 0x8A5A14;
/// The accent.
pub const ACCENT: u32 = 0x1E6B47;
/// The app's name in the Keystore and files.
pub const APP: &str = "files";
/// The app's ID.
pub const APP_ID: &str = "org.plentysoftware.files";
/// The version.
pub const VERSION: &str = "0.22.0";

/// A word: Files' own (0.20.4's, the handover's changes, the new ones), else Plenty Core's.
pub fn w(key: &str) -> String {
    match key {
        "app_name" | "app_launcher_name" => "Plenty Files".into(),
        "app_home_name" => "Files".into(),
        _ if files::words::has(key) => files::words::w(key),
        _ => plenty_ui::words::word(key).to_string(),
    }
}

/// A word with its blanks filled (`%s`, `%1$s`, `%d`).
pub fn fill(key: &str, args: &[&str]) -> String {
    files::words::fill_text(&w(key), args)
}

/// A counted word (`key#one`, `key#other`).
pub fn count(key: &str, n: i64) -> String {
    files::words::count(key, n)
}
