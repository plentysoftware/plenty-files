//! Bring in the remotes from an rclone.conf (0.20.4's `RcloneImport`): WebDAV, SMB, SFTP, FTP and S3. Addresses,
//! usernames and folders come across; passwords never do (rclone hides them in a way not meant to be undone), so each
//! asks for its password the first time it's opened. Files over 1 MB aren't read.

use serde_json::{Map, Value};

use crate::clouds::{CloudAccount, CloudType};

/// The most an rclone.conf may be.
pub const MAX_FILE: usize = 1024 * 1024;

/// The places in an rclone.conf, in its order; each gets a new id.
pub fn parse(text: &str, new_id: &mut dyn FnMut() -> String) -> Vec<CloudAccount> {
    let mut sections: Vec<(String, Vec<(String, String)>)> = Vec::new();
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            sections.push((
                line.trim_matches(|c| c == '[' || c == ']').to_string(),
                Vec::new(),
            ));
        } else if let Some((k, v)) = line.split_once('=') {
            if let Some((_, s)) = sections.last_mut() {
                let key = k.trim().to_lowercase();
                s.retain(|(x, _)| *x != key);
                s.push((key, v.trim().to_string()));
            }
        }
    }
    sections
        .into_iter()
        .filter_map(|(name, s)| {
            let get = |k: &str| s.iter().find(|(x, _)| x == k).map(|(_, v)| v.clone());
            let port = || get("port").and_then(|p| p.parse::<i64>().ok()).unwrap_or(0);
            let base = |kind: CloudType, address: String, user: String, port: i64| CloudAccount {
                id: String::new(),
                kind,
                name: name.clone(),
                address,
                user,
                folder: String::new(),
                port,
                extra: Map::new(),
            };
            let mut a = match get("type")?.as_str() {
                "webdav" => base(
                    CloudType::Webdav,
                    get("url")?,
                    get("user").unwrap_or_default(),
                    0,
                ),
                "smb" => base(
                    CloudType::Smb,
                    get("host")?,
                    get("user").unwrap_or_default(),
                    port(),
                ),
                "sftp" => base(
                    CloudType::Sftp,
                    get("host")?,
                    get("user").unwrap_or_default(),
                    port(),
                ),
                "ftp" => {
                    let mut a = base(
                        CloudType::Ftp,
                        get("host")?,
                        get("user").unwrap_or_default(),
                        port(),
                    );
                    let tls = get("explicit_tls").as_deref() == Some("true")
                        || get("tls").as_deref() == Some("true");
                    a.extra.insert("ftps".into(), Value::Bool(tls));
                    a
                }
                "s3" => {
                    let mut a = base(
                        CloudType::S3,
                        get("endpoint").unwrap_or_else(|| "https://s3.amazonaws.com".into()),
                        get("access_key_id").unwrap_or_default(),
                        0,
                    );
                    a.extra.insert(
                        "region".into(),
                        Value::from(get("region").unwrap_or_default()),
                    );
                    a
                }
                _ => return None,
            };
            a.id = new_id();
            Some(a)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remotes() {
        let conf = "# mine\n[home]\ntype = webdav\nurl = https://cloud.example/remote.php/dav/files/sam\nuser = sam\npass = hidden\n\n[nas]\ntype = sftp\nhost = 192.168.1.10\nport = 2222\n[box]\ntype = ftp\nhost = ftp.example\nexplicit_tls = true\n[b2]\ntype = b2\n[s]\ntype = s3\nregion = ap-southeast-2\naccess_key_id = AK\n";
        let mut n = 0;
        let l = parse(conf, &mut || {
            n += 1;
            n.to_string()
        });
        let names: Vec<&str> = l.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["home", "nas", "box", "s"]);
        assert_eq!(l[1].port, 2222);
        assert_eq!(l[2].extra.get("ftps"), Some(&Value::Bool(true)));
        assert_eq!(l[3].address, "https://s3.amazonaws.com");
        assert_eq!(l[3].user, "AK");
        assert!(l.iter().all(|a| !a.id.is_empty()));
    }
}
