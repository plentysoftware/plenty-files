//! Plenty Files' engine (design handover 1.0.0): the facts and rules of a file manager with no phone, tested on a
//! computer, exactly as 0.20.4 does them where 0.20.4 did them.
//!
//! - [`sort`]: sorting and views (folders first; Name, Size, Last changed, Type; numbers in names in order).
//! - [`paths`]: where a file is in words, path chips, titles, the search hint, going up, free names.
//! - [`kinds`]: every kind of file, its viewer, category, Android type and icon.
//! - [`size`]: sizes in words. [`info`]: File info.
//! - [`settings`]: every setting's key, default and rules. [`sync`]: the Plenty Connect record.
//! - [`clouds`]: saved clouds and their cleaning. [`export`]: the clouds file. [`rclone`]: rclone's config.
//! - [`clean`]: Clean's rules. [`archive`]: archive path safety. [`bin`]: the file bin's entries.
//! - [`office`]: the reading view's documents (Word, Excel, PowerPoint, OpenDocument, EPUB, RTF, CSV).
//! - [`remote`]: browsing clouds (WebDAV and S3 requests and answers).
//! - [`docindex`]: search inside documents. [`localsend`]: Nearby's messages (LocalSend v2).
//! - [`misc`]: server keys, e-book places, checksums. [`takeover`]: 0.20.4's files. [`orgjson`]: 0.20.4's JSON.
//! - [`words`]: 0.20.4's words, the handover's changes and the new ones.

#![cfg_attr(
    test,
    allow(
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::panic,
        clippy::indexing_slicing
    )
)]

pub mod archive;
pub mod bin;
pub mod clean;
pub mod clouds;
pub mod docindex;
pub mod export;
pub mod info;
pub mod kinds;
pub mod localsend;
pub mod misc;
pub mod office;
pub mod orgjson;
pub mod paths;
pub mod rclone;
pub mod remote;
pub mod settings;
pub mod size;
pub mod sort;
pub mod sync;
pub mod takeover;
pub mod words;

/// The engine's sources, for the test that every word asked for is there.
#[cfg(test)]
pub(crate) const SOURCES: [&str; 21] = [
    include_str!("archive.rs"),
    include_str!("bin.rs"),
    include_str!("clean.rs"),
    include_str!("clouds.rs"),
    include_str!("docindex.rs"),
    include_str!("export.rs"),
    include_str!("info.rs"),
    include_str!("kinds.rs"),
    include_str!("localsend.rs"),
    include_str!("misc.rs"),
    include_str!("office.rs"),
    include_str!("orgjson.rs"),
    include_str!("paths.rs"),
    include_str!("rclone.rs"),
    include_str!("remote.rs"),
    include_str!("settings.rs"),
    include_str!("size.rs"),
    include_str!("sort.rs"),
    include_str!("sync.rs"),
    include_str!("takeover.rs"),
    include_str!("lib.rs"),
];
