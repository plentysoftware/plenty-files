//! Every kind of file Plenty Files knows (0.20.4's `Kinds`): what to call it, which of its viewers opens it, its
//! category on Browse, its Android type for other apps, and whether its words go into search inside documents.

use crate::words::{fill, w};

/// Which of Plenty Files' own viewers opens a kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    /// The PDF viewer.
    Pdf,
    /// The text editor.
    Text,
    /// The text editor, Markdown.
    Markdown,
    /// The document reading view (Word, Excel, PowerPoint, OpenDocument, RTF, CSV).
    Office,
    /// The e-book reader.
    Ebook,
    /// A web page (shown as text, nothing run).
    Web,
    /// Pictures.
    Image,
    /// Songs and sounds.
    Audio,
    /// Videos.
    Video,
    /// A zip.
    Zip,
    /// Other archives.
    Archive,
    /// An Android app.
    Apk,
    /// Another app opens it.
    None,
}

/// A category on Browse (0.20.4's `Places.Category`, plus Downloads).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    /// Pictures.
    Images,
    /// Videos.
    Videos,
    /// Songs and sounds.
    Audio,
    /// Documents.
    Documents,
    /// Android apps.
    Apps,
    /// Zip files and other archives.
    Archives,
    /// Everything else.
    Other,
}

impl Category {
    /// Every category, in Browse's order.
    pub const ALL: [Category; 7] = [
        Category::Images,
        Category::Videos,
        Category::Audio,
        Category::Documents,
        Category::Apps,
        Category::Archives,
        Category::Other,
    ];

    /// Its name on Browse.
    pub fn name(self) -> String {
        w(match self {
            Category::Images => "f_cat_images",
            Category::Videos => "f_cat_videos",
            Category::Audio => "f_cat_audio",
            Category::Documents => "f_cat_documents",
            Category::Apps => "f_cat_apps",
            Category::Archives => "f_cat_archives",
            Category::Other => "f_cat_other",
        })
    }

    /// Its id in places (`cat:images`).
    pub fn id(self) -> &'static str {
        match self {
            Category::Images => "images",
            Category::Videos => "videos",
            Category::Audio => "audio",
            Category::Documents => "documents",
            Category::Apps => "apks",
            Category::Archives => "archives",
            Category::Other => "others",
        }
    }

    /// The category with an id.
    pub fn of_id(id: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.id() == id)
    }
}

const TABLE: &[(Viewer, &str, &[&str])] = &[
    (Viewer::Pdf, "k_pdf", &["pdf"]),
    (Viewer::Markdown, "k_markdown", &["md", "markdown"]),
    (
        Viewer::Text,
        "k_text",
        &["txt", "log", "ini", "conf", "cfg", "properties", "nfo"],
    ),
    (
        Viewer::Text,
        "k_data",
        &["json", "xml", "yaml", "yml", "toml"],
    ),
    (
        Viewer::Text,
        "k_code",
        &[
            "sh", "py", "js", "kt", "java", "c", "cpp", "h", "css", "go", "rs", "rb", "php", "sql",
            "kts", "gradle",
        ],
    ),
    (Viewer::Text, "k_subtitles", &["srt", "vtt"]),
    (Viewer::Office, "k_table", &["csv", "tsv"]),
    (Viewer::Web, "k_web", &["html", "htm", "xhtml"]),
    (Viewer::Office, "k_word", &["docx", "docm", "dotx"]),
    (Viewer::Office, "k_excel", &["xlsx", "xlsm", "xltx"]),
    (Viewer::Office, "k_powerpoint", &["pptx", "pptm", "ppsx"]),
    (Viewer::Office, "k_odt", &["odt", "ott"]),
    (Viewer::Office, "k_ods", &["ods", "ots"]),
    (Viewer::Office, "k_odp", &["odp", "otp"]),
    (Viewer::Office, "k_rtf", &["rtf"]),
    (Viewer::Ebook, "k_epub", &["epub"]),
    (
        Viewer::Image,
        "k_image",
        &[
            "jpg", "jpeg", "png", "gif", "webp", "bmp", "heic", "heif", "avif", "ico",
        ],
    ),
    (Viewer::Web, "k_drawing", &["svg"]),
    (
        Viewer::Audio,
        "k_audio",
        &[
            "mp3", "m4a", "aac", "ogg", "oga", "opus", "flac", "wav", "wma", "amr", "mka", "mid",
            "midi",
        ],
    ),
    (
        Viewer::Video,
        "k_video",
        &[
            "mp4", "m4v", "mkv", "webm", "mov", "3gp", "avi", "ts", "mpg", "mpeg", "wmv",
        ],
    ),
    (Viewer::Zip, "k_zip", &["zip"]),
    (
        Viewer::Archive,
        "k_archive",
        &[
            "7z", "rar", "tar", "gz", "tgz", "bz2", "tbz2", "xz", "txz", "zst", "lz4", "cab",
            "iso", "lzma", "cpio", "jar",
        ],
    ),
    (Viewer::Apk, "k_apk", &["apk"]),
    (Viewer::None, "k_calendar", &["ics", "ical", "ifb"]),
    (Viewer::None, "k_contact", &["vcf", "vcard"]),
    (Viewer::None, "k_pass", &["pkpass", "pkpasses"]),
    (Viewer::None, "k_word_old", &["doc"]),
    (Viewer::None, "k_excel_old", &["xls"]),
    (Viewer::None, "k_powerpoint_old", &["ppt"]),
];

/// A file name's extension, in lower case ("" for none).
pub fn extension(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((base, e)) if !base.is_empty() || !e.is_empty() => e.to_lowercase(),
        _ => String::new(),
    }
}

/// The viewer and the word key for an extension, when it's known.
pub fn of(ext: &str) -> Option<(Viewer, &'static str)> {
    let e = ext.to_lowercase();
    TABLE
        .iter()
        .find(|(_, _, exts)| exts.contains(&e.as_str()))
        .map(|(v, k, _)| (*v, *k))
}

/// "Word document (.docx)", ".abc file" for something not known, or "File" with no extension.
pub fn describe(ext: &str) -> String {
    if ext.is_empty() {
        return w("k_unknown_plain");
    }
    let e = ext.to_lowercase();
    match of(&e) {
        Some((_, k)) => format!("{} (.{e})", w(k)),
        None => fill("k_unknown", &[&e]),
    }
}

/// The kind's plain name ("Word document"), for a viewer's line under the title.
pub fn kind_name(ext: &str) -> String {
    of(ext).map_or_else(|| w("k_unknown_plain"), |(_, k)| w(k))
}

const OFFICE_TYPES: &[&str] = &[
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.oasis.opendocument.text",
    "application/vnd.oasis.opendocument.spreadsheet",
    "application/vnd.oasis.opendocument.presentation",
    "application/rtf",
    "text/rtf",
];

const ARCHIVE_TYPES: &[&str] = &[
    "application/x-7z-compressed",
    "application/x-rar-compressed",
    "application/vnd.rar",
    "application/x-tar",
    "application/gzip",
    "application/x-gzip",
    "application/x-bzip2",
    "application/x-xz",
    "application/zstd",
    "application/x-iso9660-image",
    "application/java-archive",
];

/// Which viewer: by the extension first, the type Android gave second.
pub fn viewer(ext: &str, mime: Option<&str>) -> Viewer {
    if let Some((v, _)) = of(ext) {
        return v;
    }
    let Some(m) = mime else {
        return Viewer::None;
    };
    match m {
        "application/pdf" => Viewer::Pdf,
        "text/markdown" => Viewer::Markdown,
        "text/html" => Viewer::Web,
        "text/csv" => Viewer::Office,
        "application/epub+zip" => Viewer::Ebook,
        "application/zip" | "application/x-zip-compressed" => Viewer::Zip,
        "application/vnd.android.package-archive" => Viewer::Apk,
        m if m.starts_with("text/") => Viewer::Text,
        m if m.starts_with("image/") => Viewer::Image,
        m if m.starts_with("audio/") => Viewer::Audio,
        m if m.starts_with("video/") => Viewer::Video,
        m if ARCHIVE_TYPES.contains(&m) => Viewer::Archive,
        m if OFFICE_TYPES.contains(&m) => Viewer::Office,
        _ => Viewer::None,
    }
}

/// The extension for an Android type (a file from another app with no name).
pub fn ext_for(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => "docx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => "xlsx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => "pptx",
        "application/vnd.oasis.opendocument.text" => "odt",
        "application/vnd.oasis.opendocument.spreadsheet" => "ods",
        "application/vnd.oasis.opendocument.presentation" => "odp",
        "application/rtf" | "text/rtf" => "rtf",
        "text/csv" => "csv",
        "text/tab-separated-values" => "tsv",
        "text/markdown" => "md",
        "application/epub+zip" => "epub",
        "application/x-7z-compressed" => "7z",
        "application/x-rar-compressed" | "application/vnd.rar" => "rar",
        "application/x-tar" => "tar",
        "application/gzip" | "application/x-gzip" => "gz",
        "application/x-bzip2" => "bz2",
        "application/x-xz" => "xz",
        "application/pdf" => "pdf",
        _ => return None,
    })
}

/// The Android type for an extension, for handing a file to another app ("*/*" when not known).
pub fn mime_of(ext: &str) -> String {
    let e = ext.to_lowercase();
    let m = match e.as_str() {
        "pdf" => "application/pdf",
        "txt" | "log" | "ini" | "conf" | "cfg" | "properties" | "nfo" => "text/plain",
        "md" | "markdown" => "text/markdown",
        "json" => "application/json",
        "xml" => "text/xml",
        "html" | "htm" | "xhtml" => "text/html",
        "csv" => "text/csv",
        "tsv" => "text/tab-separated-values",
        "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        "odt" => "application/vnd.oasis.opendocument.text",
        "ods" => "application/vnd.oasis.opendocument.spreadsheet",
        "odp" => "application/vnd.oasis.opendocument.presentation",
        "rtf" => "application/rtf",
        "doc" => "application/msword",
        "xls" => "application/vnd.ms-excel",
        "ppt" => "application/vnd.ms-powerpoint",
        "epub" => "application/epub+zip",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "heic" => "image/heic",
        "heif" => "image/heif",
        "avif" => "image/avif",
        "svg" => "image/svg+xml",
        "mp3" => "audio/mpeg",
        "m4a" | "aac" => "audio/mp4",
        "ogg" | "oga" => "audio/ogg",
        "opus" => "audio/opus",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "amr" => "audio/amr",
        "mid" | "midi" => "audio/midi",
        "mp4" | "m4v" => "video/mp4",
        "mkv" => "video/x-matroska",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "3gp" => "video/3gpp",
        "avi" => "video/x-msvideo",
        "zip" => "application/zip",
        "7z" => "application/x-7z-compressed",
        "rar" => "application/vnd.rar",
        "tar" => "application/x-tar",
        "gz" | "tgz" => "application/gzip",
        "apk" => "application/vnd.android.package-archive",
        "ics" | "ical" => "text/calendar",
        "vcf" | "vcard" => "text/x-vcard",
        "pkpass" => "application/vnd.apple.pkpass",
        _ => "*/*",
    };
    m.to_string()
}

/// Its category on Browse.
pub fn category(name: &str) -> Category {
    match viewer(&extension(name), None) {
        Viewer::Image => Category::Images,
        Viewer::Video => Category::Videos,
        Viewer::Audio => Category::Audio,
        Viewer::Pdf
        | Viewer::Text
        | Viewer::Markdown
        | Viewer::Office
        | Viewer::Ebook
        | Viewer::Web => Category::Documents,
        Viewer::Zip | Viewer::Archive => Category::Archives,
        Viewer::Apk => Category::Apps,
        Viewer::None => match extension(name).as_str() {
            "doc" | "xls" | "ppt" => Category::Documents,
            _ => Category::Other,
        },
    }
}

/// Kinds whose words go into search inside documents.
pub fn searchable(ext: &str) -> bool {
    matches!(
        of(ext).map(|(v, _)| v),
        Some(
            Viewer::Pdf
                | Viewer::Text
                | Viewer::Markdown
                | Viewer::Office
                | Viewer::Ebook
                | Viewer::Web
        )
    )
}

/// The icon and its colour for a row, by kind (the design's coloured squares): an icon name and a colour.
pub fn icon(name: &str, is_dir: bool) -> (&'static str, u32) {
    if is_dir {
        return ("fl-folder", 0xE0A040);
    }
    match viewer(&extension(name), None) {
        Viewer::Pdf => ("fl-pdf", 0xE0524A),
        Viewer::Image => ("fl-image", 0x4A9BE0),
        Viewer::Video => ("fl-video", 0xB05AE0),
        Viewer::Audio => ("fl-audio", 0xE07A3A),
        Viewer::Zip | Viewer::Archive => ("fl-archive", 0x9A8A6A),
        Viewer::Apk => ("fl-apps", 0x3AB07A),
        Viewer::Office | Viewer::Ebook | Viewer::Text | Viewer::Markdown | Viewer::Web => {
            ("fl-document", 0x4A7BE0)
        }
        Viewer::None => ("fl-document", 0x8A8A8A),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_as_0_20_4() {
        assert_eq!(describe("DOCX"), "Word document (.docx)");
        assert_eq!(describe("abc"), ".abc file");
        assert_eq!(describe(""), "File");
        assert_eq!(viewer("", Some("text/x-foo")), Viewer::Text);
        assert_eq!(
            viewer("bin", Some("application/x-7z-compressed")),
            Viewer::Archive
        );
        assert_eq!(viewer("doc", None), Viewer::None);
        assert!(searchable("epub"));
        assert!(!searchable("png"));
        assert_eq!(ext_for("application/vnd.rar"), Some("rar"));
    }

    #[test]
    fn categories() {
        assert_eq!(category("a.JPG"), Category::Images);
        assert_eq!(category("song.flac"), Category::Audio);
        assert_eq!(category("x.apk"), Category::Apps);
        assert_eq!(category("x.tar.gz"), Category::Archives);
        assert_eq!(category("old.doc"), Category::Documents);
        assert_eq!(category("README"), Category::Other);
        assert_eq!(extension(".bashrc"), "bashrc");
        assert_eq!(mime_of("PDF"), "application/pdf");
        for c in Category::ALL {
            assert_eq!(Category::of_id(c.id()), Some(c));
        }
    }
}
