//! Saved clouds and network shares (0.20.4's `Clouds.kt`, `FilesSync.cleanCloud`, `mergeClouds`): the kinds, one
//! saved place as 0.20.4 keeps it in `plenty_files_clouds` (`accounts`, a JSON list), the cleaning before anything
//! leaves the phone (no folders from other apps, no sign-in written into an address, only what each kind uses, every
//! field cut to its length), putting two lists together with the removed ones, and taking clouds in from a file.
//! Passwords are never in here: they stay sealed on the phone under `secret_<id>`.

use serde_json::{Map, Value};

use crate::orgjson;
use crate::words::w;

/// The most clouds kept, taken from a file or a sync.
pub const MAX_CLOUDS: usize = 200;
/// The most removed ids remembered.
pub const MAX_REMOVED: usize = 500;

/// The kinds of place you can add.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CloudType {
    /// Nextcloud.
    Nextcloud,
    /// OpenCloud.
    Opencloud,
    /// ownCloud.
    Owncloud,
    /// Seafile.
    Seafile,
    /// An SMB share.
    Smb,
    /// WebDAV.
    Webdav,
    /// SFTP.
    Sftp,
    /// FTP or FTPS.
    Ftp,
    /// S3 storage.
    S3,
    /// A folder from another app on this phone (Android's document providers).
    Saf,
}

impl CloudType {
    /// Every kind.
    pub const ALL: [CloudType; 10] = [
        CloudType::Nextcloud,
        CloudType::Opencloud,
        CloudType::Owncloud,
        CloudType::Seafile,
        CloudType::Smb,
        CloudType::Webdav,
        CloudType::Sftp,
        CloudType::Ftp,
        CloudType::S3,
        CloudType::Saf,
    ];

    /// Its key, as kept.
    pub fn key(self) -> &'static str {
        match self {
            CloudType::Nextcloud => "nextcloud",
            CloudType::Opencloud => "opencloud",
            CloudType::Owncloud => "owncloud",
            CloudType::Seafile => "seafile",
            CloudType::Smb => "smb",
            CloudType::Webdav => "webdav",
            CloudType::Sftp => "sftp",
            CloudType::Ftp => "ftp",
            CloudType::S3 => "s3",
            CloudType::Saf => "saf",
        }
    }

    /// The kind with a key.
    pub fn of(key: &str) -> Option<CloudType> {
        CloudType::ALL.into_iter().find(|t| t.key() == key)
    }

    /// Its name in words.
    pub fn label(self) -> String {
        w(match self {
            CloudType::Nextcloud => "c_nextcloud",
            CloudType::Opencloud => "c_opencloud",
            CloudType::Owncloud => "c_owncloud",
            CloudType::Seafile => "c_seafile",
            CloudType::Smb => "c_smb",
            CloudType::Webdav => "c_webdav",
            CloudType::Sftp => "c_sftp",
            CloudType::Ftp => "c_ftp",
            CloudType::S3 => "c_s3",
            CloudType::Saf => "f_other_apps_folder",
        })
    }

    /// The port it uses when none is given.
    pub fn default_port(self) -> u16 {
        match self {
            CloudType::Smb => 445,
            CloudType::Sftp => 22,
            CloudType::Ftp => 21,
            CloudType::Saf => 0,
            _ => 443,
        }
    }

    /// Whether it talks WebDAV (Nextcloud, OpenCloud, ownCloud, Seafile, WebDAV).
    pub fn is_webdav(self) -> bool {
        matches!(
            self,
            CloudType::Nextcloud
                | CloudType::Opencloud
                | CloudType::Owncloud
                | CloudType::Seafile
                | CloudType::Webdav
        )
    }

    /// Its icon: a NAS for shares, an app for another app's folder, a cloud for the rest.
    pub fn icon(self) -> &'static str {
        match self {
            CloudType::Smb | CloudType::Sftp | CloudType::Ftp => "fl-nas",
            CloudType::Saf => "fl-apps-share",
            _ => "fl-cloud",
        }
    }
}

/// One place you added. Its password isn't here: it's sealed on the phone under `secret_<id>`.
#[derive(Debug, Clone, PartialEq)]
pub struct CloudAccount {
    /// Its id (a UUID).
    pub id: String,
    /// What it is.
    pub kind: CloudType,
    /// Its name.
    pub name: String,
    /// The server's address, or the folder's content address.
    pub address: String,
    /// The username.
    pub user: String,
    /// Where to start: a share name, a folder, a bucket.
    pub folder: String,
    /// The port (0: the kind's own).
    pub port: i64,
    /// Anything else the kind needs (S3's `region`, FTP's `ftps`), in its order.
    pub extra: Map<String, Value>,
}

fn opt_str(o: &Map<String, Value>, k: &str) -> String {
    match o.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

fn opt_int(o: &Map<String, Value>, k: &str) -> i64 {
    match o.get(k) {
        Some(Value::Number(n)) => n
            .as_i64()
            .or_else(|| n.as_f64().map(|f| f as i64))
            .unwrap_or(0),
        Some(Value::String(s)) => s.trim().parse::<f64>().map(|f| f as i64).unwrap_or(0),
        _ => 0,
    }
}

/// org.json's `optBoolean(k, fallback)`: true, false, or "true"/"false" in any case.
pub fn opt_bool(o: &Map<String, Value>, k: &str, fallback: bool) -> bool {
    match o.get(k) {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) if s.eq_ignore_ascii_case("true") => true,
        Some(Value::String(s)) if s.eq_ignore_ascii_case("false") => false,
        _ => fallback,
    }
}

/// The first `n` UTF-16 units of `s` (Kotlin's `take`), never splitting a letter.
pub fn take(s: &str, n: usize) -> String {
    let mut units = 0;
    let mut out = String::new();
    for c in s.chars() {
        units += c.len_utf16();
        if units > n {
            break;
        }
        out.push(c);
    }
    out
}

impl CloudAccount {
    /// As 0.20.4 keeps and sends it: id, type, name, address, user, folder, port, extra, in that order.
    pub fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("id".into(), Value::from(self.id.clone()));
        o.insert("type".into(), Value::from(self.kind.key()));
        o.insert("name".into(), Value::from(self.name.clone()));
        o.insert("address".into(), Value::from(self.address.clone()));
        o.insert("user".into(), Value::from(self.user.clone()));
        o.insert("folder".into(), Value::from(self.folder.clone()));
        o.insert("port".into(), Value::from(self.port));
        o.insert("extra".into(), Value::Object(self.extra.clone()));
        Value::Object(o)
    }

    /// One read from 0.20.4's JSON (None for a kind it doesn't know); an empty id gets a new one from `new_id`.
    pub fn from_json(v: &Value, new_id: &mut dyn FnMut() -> String) -> Option<CloudAccount> {
        let o = v.as_object()?;
        let kind = CloudType::of(&opt_str(o, "type"))?;
        let id = opt_str(o, "id");
        Some(CloudAccount {
            id: if id.is_empty() { new_id() } else { id },
            kind,
            name: opt_str(o, "name"),
            address: opt_str(o, "address"),
            user: opt_str(o, "user"),
            folder: opt_str(o, "folder"),
            port: opt_int(o, "port"),
            extra: o
                .get("extra")
                .and_then(Value::as_object)
                .cloned()
                .unwrap_or_default(),
        })
    }

    /// The port to use.
    pub fn port_or_default(&self) -> u16 {
        u16::try_from(self.port)
            .ok()
            .filter(|p| *p > 0)
            .unwrap_or_else(|| self.kind.default_port())
    }

    /// The line under its name: "Nextcloud · sam", or "A folder from another app".
    pub fn line(&self) -> String {
        if self.kind == CloudType::Saf || self.user.is_empty() {
            self.kind.label()
        } else {
            format!("{} · {}", self.kind.label(), self.user)
        }
    }

    /// Its sealed password's entry (`plenty_files_secrets`).
    pub fn secret_name(&self) -> String {
        secret_name(&self.id)
    }
}

/// A cloud's sealed password's entry in `plenty_files_secrets`.
pub fn secret_name(id: &str) -> String {
    format!("secret_{id}")
}

/// Reads 0.20.4's `accounts` list (a broken list is an empty one, as 0.20.4).
pub fn read_list(text: &str, new_id: &mut dyn FnMut() -> String) -> Vec<CloudAccount> {
    match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(a)) => a
            .iter()
            .filter_map(|v| CloudAccount::from_json(v, new_id))
            .collect(),
        _ => Vec::new(),
    }
}

/// Writes the `accounts` list as 0.20.4 does (`JSONArray.toString()`).
pub fn write_list(list: &[CloudAccount]) -> String {
    orgjson::compact(&Value::Array(
        list.iter().map(CloudAccount::to_json).collect(),
    ))
}

/// An address with any sign-in written into it taken out: `https://sam:secret@host` → `https://host`,
/// `sam:secret@192.168.1.10` → `192.168.1.10`.
pub fn without_sign_in(address: &str) -> String {
    // a scheme: letters, then letters, digits, + . -, then ://
    if let Some(at) = address.find("://") {
        let scheme = address.get(..at).unwrap_or("");
        let mut cs = scheme.chars();
        let good = cs.next().is_some_and(|c| c.is_ascii_alphabetic())
            && cs.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
        if good {
            let rest = address.get(at + 3..).unwrap_or("");
            let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
            let host_part = rest.get(..end).unwrap_or("");
            if let Some(last_at) = host_part.rfind('@') {
                return format!(
                    "{}{}",
                    address.get(..at + 3).unwrap_or(""),
                    rest.get(last_at + 1..).unwrap_or("")
                );
            }
            return address.to_string();
        }
    }
    // no scheme: "user:pass@host"
    let end = address.find(['/', '?', '#']).unwrap_or(address.len());
    let head = address.get(..end).unwrap_or("");
    if let Some(colon) = head.find(':') {
        let before = head.get(..colon).unwrap_or("");
        if !before.contains('@') {
            if let Some(last_at) = head.rfind('@') {
                if last_at > colon {
                    return address.get(last_at + 1..).unwrap_or("").to_string();
                }
            }
        }
    }
    address.to_string()
}

/// A cloud as it goes to (or comes from) the server or a file: None for another app's folder or a bad id; nothing
/// secret; only what each kind uses; every field cut to its length.
pub fn clean(a: &CloudAccount) -> Option<CloudAccount> {
    if a.kind == CloudType::Saf || a.id.trim().is_empty() || a.id.encode_utf16().count() > 100 {
        return None;
    }
    let mut extra = Map::new();
    if a.kind == CloudType::S3 {
        let region = take(&opt_str(&a.extra, "region"), 40);
        if !region.is_empty() {
            extra.insert("region".into(), Value::from(region));
        }
    }
    if a.kind == CloudType::Ftp {
        extra.insert("ftps".into(), Value::Bool(opt_bool(&a.extra, "ftps", true)));
    }
    Some(CloudAccount {
        id: a.id.clone(),
        kind: a.kind,
        name: take(&a.name, 100),
        address: take(&without_sign_in(&a.address), 500),
        user: take(&a.user, 200),
        folder: take(&a.folder, 500),
        port: if (0..=65535).contains(&a.port) {
            a.port
        } else {
            0
        },
        extra,
    })
}

/// Clouds here and on the server put together: every cloud either has, minus any removed on either. One on both keeps
/// this phone's version when it has changes not sent yet (`local_wins`), else the server's; another app's folder here
/// is always kept as it is.
pub fn merge(
    local: &[CloudAccount],
    remote: &[CloudAccount],
    removed: &[String],
    local_wins: bool,
) -> Vec<CloudAccount> {
    let mut out: Vec<CloudAccount> = Vec::new();
    for a in local {
        if let Some(i) = out.iter().position(|x| x.id == a.id) {
            if let Some(slot) = out.get_mut(i) {
                *slot = a.clone();
            }
        } else {
            out.push(a.clone());
        }
    }
    for r in remote {
        match out.iter().position(|x| x.id == r.id) {
            None => out.push(r.clone()),
            Some(i) => {
                if let Some(here) = out.get_mut(i) {
                    if !local_wins && here.kind != CloudType::Saf {
                        *here = r.clone();
                    }
                }
            }
        }
    }
    out.retain(|a| !removed.contains(&a.id));
    out
}

/// Clouds from a file or Transfer: the ones this phone hasn't got, without passwords (asked for on first open). Other
/// apps' folders never come in.
pub fn take_in(have: &[CloudAccount], incoming: &[CloudAccount]) -> Vec<CloudAccount> {
    let mut new: Vec<CloudAccount> = Vec::new();
    for a in incoming {
        if a.kind != CloudType::Saf
            && !have.iter().any(|h| h.id == a.id)
            && !new.iter().any(|n| n.id == a.id)
        {
            new.push(a.clone());
        }
    }
    new
}

/// The removed list after a cloud is removed here (the newest 500 kept).
pub fn removed_after(removed: &[String], id: &str) -> Vec<String> {
    let mut out: Vec<String> = removed.iter().filter(|r| *r != id).cloned().collect();
    out.push(id.to_string());
    let skip = out.len().saturating_sub(MAX_REMOVED);
    out.into_iter().skip(skip).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acc(id: &str, kind: CloudType, address: &str) -> CloudAccount {
        CloudAccount {
            id: id.into(),
            kind,
            name: format!("n{id}"),
            address: address.into(),
            user: "sam".into(),
            folder: String::new(),
            port: 0,
            extra: Map::new(),
        }
    }

    #[test]
    fn kept_as_0_20_4() {
        let text = r#"[{"id":"a1","type":"nextcloud","name":"Home","address":"https:\/\/cloud.example","user":"sam","folder":"","port":0,"extra":{}},{"id":"b2","type":"ftp","name":"NAS","address":"192.168.1.10","user":"","folder":"\/pub","port":"2121","extra":{"ftps":false}},{"type":"gopher"}]"#;
        let mut n = 0;
        let list = read_list(text, &mut || {
            n += 1;
            format!("new{n}")
        });
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].port, 2121);
        assert_eq!(list[0].line(), "Nextcloud · sam");
        let again = write_list(&list[..1]);
        assert_eq!(
            again,
            r#"[{"id":"a1","type":"nextcloud","name":"Home","address":"https:\/\/cloud.example","user":"sam","folder":"","port":0,"extra":{}}]"#
        );
        assert!(read_list("nonsense", &mut String::new).is_empty());
    }

    #[test]
    fn sign_ins_taken_out() {
        assert_eq!(
            without_sign_in("https://sam:secret@cloud.example/dav"),
            "https://cloud.example/dav"
        );
        assert_eq!(without_sign_in("sam:secret@192.168.1.10"), "192.168.1.10");
        assert_eq!(
            without_sign_in("https://cloud.example/a@b"),
            "https://cloud.example/a@b"
        );
        assert_eq!(without_sign_in("192.168.1.10:445"), "192.168.1.10:445");
        assert_eq!(without_sign_in("sftp://u@h:22"), "sftp://h:22");
    }

    #[test]
    fn cleaned_before_leaving() {
        let mut s3 = acc("s", CloudType::S3, "https://k:v@s3.example");
        s3.extra
            .insert("region".into(), Value::from("ap-southeast-2"));
        s3.extra.insert("secret".into(), Value::from("x"));
        let c = clean(&s3).unwrap();
        assert_eq!(c.address, "https://s3.example");
        assert_eq!(
            Value::Object(c.extra.clone()),
            serde_json::json!({"region":"ap-southeast-2"})
        );
        let ftp = clean(&acc("f", CloudType::Ftp, "h")).unwrap();
        assert_eq!(ftp.extra.get("ftps"), Some(&Value::Bool(true)));
        assert!(clean(&acc("x", CloudType::Saf, "content://x")).is_none());
        assert!(clean(&acc("", CloudType::Webdav, "h")).is_none());
        let mut long = acc("l", CloudType::Webdav, "h");
        long.port = 70000;
        long.name = "x".repeat(150);
        let l = clean(&long).unwrap();
        assert_eq!((l.port, l.name.len()), (0, 100));
    }

    #[test]
    fn merged_with_removed() {
        let local = vec![
            acc("a", CloudType::Webdav, "here"),
            acc("s", CloudType::Saf, "content://"),
        ];
        let mut ra = acc("a", CloudType::Webdav, "there");
        ra.name = "server".into();
        let remote = vec![
            ra,
            acc("b", CloudType::Sftp, "h"),
            acc("c", CloudType::Ftp, "h"),
        ];
        let m = merge(&local, &remote, &["c".into()], false);
        let ids: Vec<&str> = m.iter().map(|a| a.id.as_str()).collect();
        assert_eq!(ids, ["a", "s", "b"]);
        assert_eq!(m[0].address, "there");
        assert_eq!(merge(&local, &remote, &[], true)[0].address, "here");
        let new = take_in(&local, &remote);
        assert_eq!(new.len(), 2);
        let r = removed_after(&["a".into(), "b".into()], "a");
        assert_eq!(r, ["b", "a"]);
    }
}
