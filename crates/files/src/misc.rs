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

/// A fingerprint for reading on a small screen: "SHA256:" then the rest in groups of four, so it wraps instead of
/// running off the edge and is easy to check against the server's, group by group. Only for showing; the kept one
/// stays as [`fingerprint`] makes it.
pub fn fingerprint_grouped(fp: &str) -> String {
    let (head, rest) = match fp.split_once(':') {
        Some((h, r)) => (format!("{h}: "), r),
        None => (String::new(), fp),
    };
    let groups: Vec<String> = rest
        .chars()
        .collect::<Vec<_>>()
        .chunks(4)
        .map(|g| g.iter().collect())
        .collect();
    format!("{head}{}", groups.join(" "))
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

fn der_len(n: usize) -> Vec<u8> {
    if n < 0x80 {
        vec![n as u8]
    } else {
        let b: Vec<u8> = n
            .to_be_bytes()
            .iter()
            .copied()
            .skip_while(|x| *x == 0)
            .collect();
        let mut out = vec![0x80 | b.len() as u8];
        out.extend(b);
        out
    }
}

fn der(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    out.extend(der_len(body.len()));
    out.extend_from_slice(body);
    out
}

fn der_int(mpint: &[u8]) -> Vec<u8> {
    // a positive integer: no extra leading zeros, one zero byte when the top bit is set
    let mut v: Vec<u8> = mpint.iter().copied().skip_while(|x| *x == 0).collect();
    if v.first().is_none_or(|b| b & 0x80 != 0) {
        v.insert(0, 0);
    }
    der(0x02, &v)
}

/// An SSH server key as Java's `PublicKey.getEncoded()` gave it to 0.20.4 (X.509 SubjectPublicKeyInfo), so the
/// fingerprints 0.20.4 trusted still match: what [`fingerprint`] is worked out over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SshKey<'a> {
    /// Ed25519: its 32 bytes.
    Ed25519(&'a [u8]),
    /// ECDSA on NIST P-256, P-384 or P-521 (256, 384 or 521): its uncompressed point.
    Ecdsa(u16, &'a [u8]),
    /// RSA: the modulus and exponent (big-endian, as SSH carries them).
    Rsa {
        /// The modulus.
        n: &'a [u8],
        /// The public exponent.
        e: &'a [u8],
    },
}

impl SshKey<'_> {
    /// Its SubjectPublicKeyInfo (DER).
    pub fn spki(&self) -> Vec<u8> {
        let (alg, key) = match self {
            SshKey::Ed25519(k) => (der(0x30, &[0x06, 0x03, 0x2B, 0x65, 0x70]), k.to_vec()),
            SshKey::Ecdsa(bits, point) => {
                let curve: &[u8] = match bits {
                    384 => &[0x06, 0x05, 0x2B, 0x81, 0x04, 0x00, 0x22],
                    521 => &[0x06, 0x05, 0x2B, 0x81, 0x04, 0x00, 0x23],
                    _ => &[0x06, 0x08, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07],
                };
                let mut a = vec![0x06, 0x07, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x02, 0x01];
                a.extend_from_slice(curve);
                (der(0x30, &a), point.to_vec())
            }
            SshKey::Rsa { n, e } => {
                let mut ints = der_int(n);
                ints.extend(der_int(e));
                (
                    der(
                        0x30,
                        &[
                            0x06, 0x09, 0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x01, 0x05,
                            0x00,
                        ],
                    ),
                    der(0x30, &ints),
                )
            }
        };
        let mut bits = vec![0];
        bits.extend(key);
        let mut body = alg;
        body.extend(der(0x03, &bits));
        der(0x30, &body)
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
    fn a_fingerprint_is_shown_in_groups_of_four() {
        assert_eq!(
            fingerprint_grouped("SHA256:abcdefghij"),
            "SHA256: abcd efgh ij"
        );
        assert_eq!(fingerprint_grouped("abcdefgh"), "abcd efgh");
        let fp = fingerprint(b"key");
        let shown = fingerprint_grouped(&fp);
        assert!(shown.split(' ').all(|g| g.chars().count() <= 7));
        assert_eq!(shown.replace(' ', ""), fp);
    }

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

    fn unhex(s: &str) -> Vec<u8> {
        (0..s.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
            .collect()
    }

    #[test]
    fn ssh_keys_as_java_encoded_them() {
        // from ssh-keygen and `ssh-keygen -e -m PKCS8`
        let n = unhex("00e22a20ad8ea71ea20e094b25cdc9173543bf91a91ca6b1f4c64d3876d4aac058ba77cce2912a494437cddb512f9ada2b1a6b95084b7a5f41899a7687c98d660b1e286f28a420c902a83ff76f882d66f2fe15091da7d9ccb5b50e6799207aa34f1286dadab5367bfd2d3b2c3880593d8a4010995768aa8ad475301615c1c61edd");
        let rsa = SshKey::Rsa {
            n: &n,
            e: &[1, 0, 1],
        }
        .spki();
        assert_eq!(hex(&rsa), "30819f300d06092a864886f70d010101050003818d0030818902818100e22a20ad8ea71ea20e094b25cdc9173543bf91a91ca6b1f4c64d3876d4aac058ba77cce2912a494437cddb512f9ada2b1a6b95084b7a5f41899a7687c98d660b1e286f28a420c902a83ff76f882d66f2fe15091da7d9ccb5b50e6799207aa34f1286dadab5367bfd2d3b2c3880593d8a4010995768aa8ad475301615c1c61edd0203010001");
        let q = unhex("041f0b5da68046a551703cef52ff79db305ced8b7a5f144ec380bc618730f909eb1263962ce46272c004d73de50fcae03444a36fdfcdf59410474efa822f2ee1c5");
        assert_eq!(
            hex(&SshKey::Ecdsa(256, &q).spki()),
            format!(
                "3059301306072a8648ce3d020106082a8648ce3d030107034200{}",
                hex(&q)
            )
        );
        let ed = unhex("8b4ca37cf53241044e7f5ad72e3510c07c7b1c0793a038e651be832a44967965");
        assert_eq!(
            hex(&SshKey::Ed25519(&ed).spki()),
            format!("302a300506032b6570032100{}", hex(&ed))
        );
    }
}
