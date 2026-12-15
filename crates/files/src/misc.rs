//! Small things 0.20.4 keeps on the phone: trusted SFTP server keys (`plenty_files_host_keys`: the cloud's id →
//! "SHA256:" + base64 of the key, without padding), where you're up to in each e-book (`plenty_files_books`:
//! "book:" + Java's `hashCode` of the file's path → the chapter), and File info's checksum.

use base64::Engine;
use sha2::{Digest, Sha256};

/// An SSH server key's fingerprint as 0.20.4 shows and keeps it: "SHA256:" + base64 (no padding) of the SHA-256 of
/// the key's encoded bytes.
pub fn fingerprint(key: &[u8]) -> String {
    format!(
        "SHA256:{}",
        base64::engine::general_purpose::STANDARD_NO_PAD.encode(Sha256::digest(key))
    )
}

/// What a server key check says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyCheck {
    /// The key trusted before.
    Known,
    /// Never seen: ask, showing the fingerprint.
    New(String),
    /// Different from the one trusted before: warn, showing the fingerprint.
    Changed(String),
}

/// Checks a server's key against the one trusted for that cloud.
pub fn check_key(known: Option<&str>, key: &[u8]) -> KeyCheck {
    let fp = fingerprint(key);
    match known {
        Some(k) if k == fp => KeyCheck::Known,
        Some(_) => KeyCheck::Changed(fp),
        None => KeyCheck::New(fp),
    }
}

/// Java's `String.hashCode` (over UTF-16 units).
pub fn java_hash(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, c| h.wrapping_mul(31).wrapping_add(i32::from(c)))
}

/// The key an e-book's chapter is kept under.
pub fn book_key(path: &str) -> String {
    format!("book:{}", java_hash(path))
}

/// A SHA-256 as File info shows it (lower-case hex).
pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn as_0_20_4() {
        assert_eq!(java_hash(""), 0);
        assert_eq!(java_hash("hello"), 99162322);
        assert_eq!(java_hash("/storage/emulated/0/Books/a.epub"), -851668252);
        assert_eq!(book_key("hello"), "book:99162322");
        let fp = fingerprint(b"key");
        assert!(fp.starts_with("SHA256:") && !fp.ends_with('='));
        assert_eq!(check_key(Some(&fp), b"key"), KeyCheck::Known);
        assert!(matches!(
            check_key(Some("SHA256:x"), b"key"),
            KeyCheck::Changed(_)
        ));
        assert!(matches!(check_key(None, b"key"), KeyCheck::New(_)));
        assert_eq!(hex(&[0, 255]), "00ff");
    }
}
