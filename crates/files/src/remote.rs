//! Browsing clouds and shares (0.20.4's `Source`, `WebDavSource` and `S3Source`): what a file or folder somewhere
//! else is, WebDAV's addresses for each kind (Nextcloud, ownCloud and OpenCloud, Seafile), its PROPFIND and the
//! answer read, S3's signed requests (Signature V4, path style: endpoint/bucket/key, which every S3-compatible server
//! takes) and its listing read, and the server's answers in plain words. The network itself is the logic's.
//!
//! Paths are kept plain (not encoded) under the place's start ("/Photos/2026" for WebDAV, "Photos/2026" for S3);
//! they're encoded only when a request is made.

use quick_xml::events::Event;
use quick_xml::Reader;
use sha2::{Digest, Sha256};

/// A file or folder in a cloud or share.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteItem {
    /// Where it is, in the place's own terms (a path or a key).
    pub id: String,
    /// Its name.
    pub name: String,
    /// A folder.
    pub folder: bool,
    /// Its size in bytes.
    pub size: u64,
    /// Last changed, in ms since 1970 (0: not known).
    pub modified: i64,
}

/// The name at the end of a path.
pub fn name_of(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or("")
        .to_string()
}

/// The folder a path is in ("" or "/" at the top: None).
pub fn parent_of(path: &str) -> Option<String> {
    let t = path.trim_end_matches('/');
    if t.trim_start_matches('/').is_empty() {
        return None;
    }
    let lead = if path.starts_with('/') { "/" } else { "" };
    Some(match t.rsplit_once('/') {
        Some((p, _)) if !p.is_empty() => p.to_string(),
        _ => lead.to_string(),
    })
}

/// A path inside a folder.
pub fn join(folder: &str, name: &str) -> String {
    let f = folder.trim_end_matches('/');
    if f.is_empty() && !folder.starts_with('/') {
        name.to_string()
    } else {
        format!("{f}/{name}")
    }
}

/// Percent-encodes a path's bytes as S3 and WebDAV need (unreserved letters kept; `/` kept when `slash`).
pub fn encode(s: &str, slash: bool) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        let c = char::from(b);
        if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~') || (slash && c == '/') {
            out.push(c);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b.get(i).copied().unwrap_or(0);
        if c == b'%' {
            if let Some(h) = s
                .get(i + 1..i + 3)
                .and_then(|h| u8::from_str_radix(h, 16).ok())
            {
                out.push(h);
                i += 3;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---------------------------------------------------------------------------------------------- WebDAV

/// The kinds of WebDAV place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dav {
    /// Nextcloud.
    Nextcloud,
    /// ownCloud or OpenCloud.
    Owncloud,
    /// Seafile (SeafDAV).
    Seafile,
    /// Any other WebDAV server.
    Plain,
}

/// The WebDAV address for an account, as 0.20.4's `baseFor`.
pub fn dav_base(kind: Dav, address: &str, user: &str) -> String {
    let a = address.trim().trim_end_matches('/');
    let a = if a.starts_with("http://") || a.starts_with("https://") {
        a.to_string()
    } else {
        format!("https://{a}")
    };
    match kind {
        Dav::Nextcloud if !a.contains("/remote.php/") => {
            format!("{a}/remote.php/dav/files/{}", encode(user, false))
        }
        Dav::Owncloud if !a.contains("/remote.php/") && !a.contains("/dav/") => {
            format!("{a}/remote.php/webdav")
        }
        Dav::Seafile if !a.ends_with("/seafdav") => format!("{a}/seafdav"),
        _ => a,
    }
}

/// The address of a path under a WebDAV base (each part encoded; a folder ends with `/`).
pub fn dav_url(base: &str, path: &str, folder: bool) -> String {
    let parts: Vec<String> = path
        .split('/')
        .filter(|p| !p.is_empty())
        .map(|p| encode(p, false))
        .collect();
    let mut u = format!("{}/{}", base.trim_end_matches('/'), parts.join("/"));
    if folder && !u.ends_with('/') {
        u.push('/');
    }
    u
}

/// What PROPFIND asks for.
pub const PROPFIND: &str = r#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:displayname/><d:getcontentlength/><d:getlastmodified/><d:resourcetype/><d:getcontenttype/></d:prop></d:propfind>"#;

/// HTTP Basic sign-in.
pub fn basic(user: &str, password: &str) -> String {
    use base64::Engine;
    format!(
        "Basic {}",
        base64::engine::general_purpose::STANDARD.encode(format!("{user}:{password}"))
    )
}

/// Reads a PROPFIND answer: what's in `folder` (the folder itself left out), paths relative to `base`.
pub fn read_propfind(xml: &str, base: &str, folder: &str) -> Vec<RemoteItem> {
    let base_path = {
        let after = base
            .split_once("://")
            .map_or(base, |(_, r)| r)
            .split_once('/')
            .map_or("", |(_, p)| p);
        let p = decode(after);
        format!("/{}", p.trim_matches('/'))
    };
    let base_path = base_path.trim_end_matches('/').to_string();
    let mut out = Vec::new();
    let mut r = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut text = String::new();
    let (mut href, mut size, mut modified, mut collection) = (String::new(), 0u64, 0i64, false);
    let here = format!("/{}", folder.trim_matches('/'));
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                text.clear();
                match e.local_name().as_ref() {
                    b"response" => {
                        href.clear();
                        size = 0;
                        modified = 0;
                        collection = false;
                    }
                    b"collection" => collection = true,
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) if e.local_name().as_ref() == b"collection" => collection = true,
            Ok(Event::Text(t)) => {
                text.push_str(&t.unescape().map(|c| c.into_owned()).unwrap_or_default())
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"href" => href = text.trim().to_string(),
                b"getcontentlength" => size = text.trim().parse().unwrap_or(0),
                b"getlastmodified" => modified = http_date(text.trim()).unwrap_or(0),
                b"response" => {
                    let mut path = decode(&href);
                    if let Some((_, rest)) = path.split_once("://") {
                        path = rest.split_once('/').map_or("/", |(_, p)| p).to_string();
                        path.insert(0, '/');
                    }
                    let rel = path
                        .strip_prefix(&base_path)
                        .map(str::to_string)
                        .unwrap_or(path);
                    let rel = format!("/{}", rel.trim_matches('/'));
                    let name = name_of(&rel);
                    if rel != here && !name.is_empty() {
                        out.push(RemoteItem {
                            id: rel,
                            name,
                            folder: collection,
                            size,
                            modified,
                        });
                    }
                }
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    out
}

/// An HTTP date ("Tue, 15 Dec 2026 09:30:00 GMT") in ms since 1970.
pub fn http_date(s: &str) -> Option<i64> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    let [_, day, month, year, time, ..] = parts.as_slice() else {
        return None;
    };
    let months = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let m = months.iter().position(|x| x.eq_ignore_ascii_case(month))? as i64 + 1;
    let hms: Vec<i64> = time.split(':').filter_map(|p| p.parse().ok()).collect();
    let [h, mi, se] = hms.as_slice() else {
        return None;
    };
    Some(
        (days_from_civil(year.parse().ok()?, m, day.parse().ok()?) * 86_400
            + h * 3600
            + mi * 60
            + se)
            * 1000,
    )
}

/// ISO 8601 ("2026-12-15T09:30:00.000Z") in ms since 1970.
pub fn iso_date(s: &str) -> Option<i64> {
    let d = s.get(..10)?;
    let t = s.get(11..19)?;
    let ymd: Vec<i64> = d.split('-').filter_map(|p| p.parse().ok()).collect();
    let hms: Vec<i64> = t.split(':').filter_map(|p| p.parse().ok()).collect();
    let ([y, m, dd], [h, mi, se]) = (ymd.as_slice(), hms.as_slice()) else {
        return None;
    };
    Some((days_from_civil(*y, *m, *dd) * 86_400 + h * 3600 + mi * 60 + se) * 1000)
}

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// The server's answer in plain words (None: it worked).
pub fn dav_problem(status: u16, what: &str) -> Option<String> {
    Some(match status {
        200..=299 => return None,
        401 => "The username or password wasn't accepted.".into(),
        403 => "The server won't let this account do that.".into(),
        404 => format!("{what} isn't there any more."),
        507 => "The server is out of space.".into(),
        300..=399 => {
            format!("The server sent Plenty Files somewhere else ({status}). Check the address.")
        }
        _ => format!("The server answered {status}."),
    })
}

// ---------------------------------------------------------------------------------------------- S3

/// An S3 place: its endpoint (https:// added when missing), bucket, keys and region ("us-east-1" when empty).
#[derive(Debug, Clone)]
pub struct S3 {
    /// The endpoint, with its scheme, no `/` at the end.
    pub endpoint: String,
    /// The bucket.
    pub bucket: String,
    /// The access key.
    pub access: String,
    /// The secret key.
    pub secret: String,
    /// The region.
    pub region: String,
}

/// The payload hash of a request whose body isn't hashed (an upload).
pub const UNSIGNED: &str = "UNSIGNED-PAYLOAD";

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn hmac(key: &[u8], data: &[u8]) -> Vec<u8> {
    let mut k = if key.len() > 64 {
        Sha256::digest(key).to_vec()
    } else {
        key.to_vec()
    };
    k.resize(64, 0);
    let ipad: Vec<u8> = k.iter().map(|b| b ^ 0x36).collect();
    let opad: Vec<u8> = k.iter().map(|b| b ^ 0x5c).collect();
    let inner = Sha256::new()
        .chain_update(&ipad)
        .chain_update(data)
        .finalize();
    Sha256::new()
        .chain_update(&opad)
        .chain_update(inner)
        .finalize()
        .to_vec()
}

impl S3 {
    /// A place from an account's fields.
    pub fn new(endpoint: &str, bucket: &str, access: &str, secret: &str, region: &str) -> S3 {
        let e = endpoint.trim().trim_end_matches('/');
        S3 {
            endpoint: if e.starts_with("http") {
                e.to_string()
            } else {
                format!("https://{e}")
            },
            bucket: bucket.trim().to_string(),
            access: access.to_string(),
            secret: secret.to_string(),
            region: if region.trim().is_empty() {
                "us-east-1".into()
            } else {
                region.trim().to_string()
            },
        }
    }

    fn host(&self) -> String {
        let after = self
            .endpoint
            .split_once("://")
            .map_or(self.endpoint.as_str(), |(_, r)| r);
        after.split('/').next().unwrap_or("").to_string()
    }

    /// A signed request for `key` (empty: the bucket): its address and the headers to send (lower-case names).
    /// `payload` is the body's SHA-256 in hex, or [`UNSIGNED`]; `now_ms` the time.
    pub fn sign(
        &self,
        method: &str,
        key: &str,
        query: &[(&str, &str)],
        extra: &[(&str, &str)],
        payload: &str,
        now_ms: i64,
    ) -> (String, Vec<(String, String)>) {
        let secs = now_ms.div_euclid(1000);
        let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
        let t = secs.rem_euclid(86_400);
        let day = format!("{y:04}{m:02}{d:02}");
        let amz = format!("{day}T{:02}{:02}{:02}Z", t / 3600, t / 60 % 60, t % 60);
        let path = if key.is_empty() {
            format!("/{}", encode(&self.bucket, false))
        } else {
            format!("/{}/{}", encode(&self.bucket, false), encode(key, true))
        };
        let mut q: Vec<(String, String)> = query
            .iter()
            .map(|(k, v)| (encode(k, false), encode(v, false)))
            .collect();
        q.sort();
        let cq = q
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");
        let mut headers: Vec<(String, String)> = vec![
            ("host".into(), self.host()),
            ("x-amz-content-sha256".into(), payload.into()),
            ("x-amz-date".into(), amz.clone()),
        ];
        for (k, v) in extra {
            headers.push((k.to_ascii_lowercase(), (*v).to_string()));
        }
        headers.sort();
        let signed_names = headers
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>()
            .join(";");
        let canon_headers: String = headers
            .iter()
            .map(|(k, v)| format!("{k}:{}\n", v.trim()))
            .collect();
        let canonical =
            format!("{method}\n{path}\n{cq}\n{canon_headers}\n{signed_names}\n{payload}");
        let scope = format!("{day}/{}/s3/aws4_request", self.region);
        let to_sign = format!(
            "AWS4-HMAC-SHA256\n{amz}\n{scope}\n{}",
            hex(&Sha256::digest(canonical.as_bytes()))
        );
        let mut k = hmac(format!("AWS4{}", self.secret).as_bytes(), day.as_bytes());
        for part in [self.region.as_str(), "s3", "aws4_request"] {
            k = hmac(&k, part.as_bytes());
        }
        let sig = hex(&hmac(&k, to_sign.as_bytes()));
        let url = if cq.is_empty() {
            format!("{}{path}", self.endpoint)
        } else {
            format!("{}{path}?{cq}", self.endpoint)
        };
        headers.retain(|(k, _)| k != "host");
        headers.push((
            "authorization".into(),
            format!(
                "AWS4-HMAC-SHA256 Credential={}/{scope}, SignedHeaders={signed_names}, Signature={sig}",
                self.access
            ),
        ));
        (url, headers)
    }

    /// The SHA-256 of an empty body, in hex.
    pub fn empty_payload() -> String {
        hex(&Sha256::digest(b""))
    }

    /// The listing's query for a folder (and the next page's token).
    pub fn prefix(folder: &str) -> String {
        let f = folder.trim_matches('/');
        if f.is_empty() {
            String::new()
        } else {
            format!("{f}/")
        }
    }

    /// The name for the top bar.
    pub fn folder_name(&self, folder: &str) -> String {
        let n = name_of(folder.trim_matches('/'));
        if n.is_empty() {
            self.bucket.clone()
        } else {
            n
        }
    }

    /// The server's refusal in plain words (from its `<Code>`).
    pub fn problem(&self, status: u16, body: &str, what: &str) -> Option<String> {
        if (200..300).contains(&status) {
            return None;
        }
        let code = body
            .split_once("<Code>")
            .and_then(|(_, r)| r.split_once("</Code>"))
            .map(|(c, _)| c.to_string());
        Some(match code.as_deref() {
            Some("InvalidAccessKeyId") | Some("SignatureDoesNotMatch") => {
                "The access key or secret key wasn't accepted.".into()
            }
            Some("NoSuchBucket") => format!("There's no bucket called \"{}\".", self.bucket),
            Some("AccessDenied") => "This key isn't allowed to do that.".into(),
            Some("NoSuchKey") => format!("{what} isn't there any more."),
            Some(c) => format!("The server answered {status} ({c})."),
            None => format!("The server answered {status}."),
        })
    }
}

/// One page of an S3 listing: what's in the folder, and the next page's token.
pub fn read_s3_list(xml: &str, prefix: &str) -> (Vec<RemoteItem>, Option<String>) {
    let mut out = Vec::new();
    let mut r = Reader::from_str(xml);
    let mut buf = Vec::new();
    let mut text = String::new();
    let (mut key, mut size, mut modified) = (String::new(), 0u64, 0i64);
    let (mut in_prefix, mut truncated, mut next) = (false, false, None);
    loop {
        match r.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                text.clear();
                match e.local_name().as_ref() {
                    b"Contents" => {
                        key.clear();
                        size = 0;
                        modified = 0;
                    }
                    b"CommonPrefixes" => in_prefix = true,
                    _ => {}
                }
            }
            Ok(Event::Text(t)) => {
                text.push_str(&t.unescape().map(|c| c.into_owned()).unwrap_or_default())
            }
            Ok(Event::End(e)) => match e.local_name().as_ref() {
                b"Key" => key = text.clone(),
                b"Size" => size = text.trim().parse().unwrap_or(0),
                b"LastModified" => modified = iso_date(text.trim()).unwrap_or(0),
                b"Prefix" if in_prefix => {
                    let pf = text.trim_end_matches('/').to_string();
                    if !pf.is_empty() && format!("{pf}/") != prefix {
                        out.push(RemoteItem {
                            name: name_of(&pf),
                            id: pf,
                            folder: true,
                            size: 0,
                            modified: 0,
                        });
                    }
                }
                b"CommonPrefixes" => in_prefix = false,
                b"Contents" => {
                    if key != prefix && !key.ends_with('/') {
                        out.push(RemoteItem {
                            name: name_of(&key),
                            id: key.clone(),
                            folder: false,
                            size,
                            modified,
                        });
                    }
                }
                b"IsTruncated" => truncated = text.trim() == "true",
                b"NextContinuationToken" => next = Some(text.trim().to_string()),
                _ => {}
            },
            Ok(Event::Eof) | Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    (out, if truncated { next } else { None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn webdav_as_0_20_4() {
        assert_eq!(
            dav_base(Dav::Nextcloud, "cloud.example.org/", "sam lee"),
            "https://cloud.example.org/remote.php/dav/files/sam%20lee"
        );
        assert_eq!(
            dav_base(Dav::Owncloud, "http://nas.local", "x"),
            "http://nas.local/remote.php/webdav"
        );
        assert_eq!(
            dav_base(Dav::Seafile, "https://s.org/seafdav", "x"),
            "https://s.org/seafdav"
        );
        assert_eq!(
            dav_url("https://h/dav/", "/Photos/2026 trip", true),
            "https://h/dav/Photos/2026%20trip/"
        );
        let xml = r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:">
<d:response><d:href>/remote.php/dav/files/sam/Photos/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
<d:response><d:href>/remote.php/dav/files/sam/Photos/Beach%20day/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop></d:propstat></d:response>
<d:response><d:href>https://h/remote.php/dav/files/sam/Photos/a%26b.jpg</d:href><d:propstat><d:prop><d:getcontentlength>1234</d:getcontentlength><d:getlastmodified>Tue, 15 Dec 2026 09:30:00 GMT</d:getlastmodified><d:resourcetype/></d:prop></d:propstat></d:response>
</d:multistatus>"#;
        let got = read_propfind(xml, "https://h/remote.php/dav/files/sam", "/Photos");
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].id, "/Photos/Beach day");
        assert!(got[0].folder);
        assert_eq!(got[1].name, "a&b.jpg");
        assert_eq!(got[1].size, 1234);
        assert_eq!(got[1].modified, 1_797_327_000_000);
        assert_eq!(
            dav_problem(401, "x").unwrap(),
            "The username or password wasn't accepted."
        );
        assert_eq!(parent_of("/Photos/2026"), Some("/Photos".into()));
        assert_eq!(parent_of("/Photos"), Some("/".into()));
        assert_eq!(parent_of("/"), None);
        assert_eq!(parent_of("a/b"), Some("a".into()));
        assert_eq!(parent_of("a"), Some("".into()));
        assert_eq!(join("/", "x"), "/x");
        assert_eq!(join("", "x"), "x");
        assert_eq!(join("a", "x"), "a/x");
        assert_eq!(
            basic("Aladdin", "open sesame"),
            "Basic QWxhZGRpbjpvcGVuIHNlc2FtZQ=="
        );
    }

    #[test]
    fn s3_signature_v4() {
        // AWS's documented GET Object example (examplebucket, 24 May 2013), path style
        let s = S3::new(
            "https://s3.amazonaws.com",
            "examplebucket",
            "AKIAIOSFODNN7EXAMPLE",
            "wJalrXUtnFEMI/K7MDENG/bPxRfiCYEXAMPLEKEY",
            "",
        );
        let now = (days_from_civil(2013, 5, 24) * 86_400) * 1000;
        let (url, headers) = s.sign(
            "GET",
            "test.txt",
            &[],
            &[("Range", "bytes=0-9")],
            &S3::empty_payload(),
            now,
        );
        assert_eq!(url, "https://s3.amazonaws.com/examplebucket/test.txt");
        let auth = &headers
            .iter()
            .find(|(k, _)| k == "authorization")
            .unwrap()
            .1;
        assert!(auth.starts_with("AWS4-HMAC-SHA256 Credential=AKIAIOSFODNN7EXAMPLE/20130524/us-east-1/s3/aws4_request, SignedHeaders=host;range;x-amz-content-sha256;x-amz-date, Signature="));
        assert!(headers
            .iter()
            .any(|(k, v)| k == "x-amz-date" && v == "20130524T000000Z"));
        // RFC 4231 test case 2
        assert_eq!(
            hex(&hmac(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
        let (url, _) = s.sign(
            "GET",
            "",
            &[("prefix", "a b/"), ("list-type", "2")],
            &[],
            UNSIGNED,
            now,
        );
        assert_eq!(
            url,
            "https://s3.amazonaws.com/examplebucket?list-type=2&prefix=a%20b%2F"
        );
        let xml = r#"<ListBucketResult><IsTruncated>true</IsTruncated><NextContinuationToken>t1</NextContinuationToken>
<Contents><Key>Photos/a.jpg</Key><Size>5</Size><LastModified>2026-12-15T09:30:00.000Z</LastModified></Contents>
<Contents><Key>Photos/</Key><Size>0</Size></Contents>
<CommonPrefixes><Prefix>Photos/2026/</Prefix></CommonPrefixes></ListBucketResult>"#;
        let (items, next) = read_s3_list(xml, "Photos/");
        assert_eq!(next.as_deref(), Some("t1"));
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].modified, 1_797_327_000_000);
        assert!(items[1].folder && items[1].name == "2026");
        assert_eq!(
            s.problem(403, "<Error><Code>AccessDenied</Code></Error>", "x")
                .unwrap(),
            "This key isn't allowed to do that."
        );
        assert_eq!(
            civil_from_days(days_from_civil(2026, 12, 16)),
            (2026, 12, 16)
        );
    }
}
