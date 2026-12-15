//! Nearby, the LocalSend way (0.20.4's `LocalSend`, localsend.org protocol v2), so Plenty Files works with the
//! LocalSend app as well as with other Plenty Files phones: this phone's announcement, a peer read from theirs,
//! and the upload's messages (prepare, the answer with a token for each file, the upload's address checked).
//! The HTTPS server, the multicast and the files themselves are the logic's.

use serde_json::{json, Map, Value};

/// LocalSend's port.
pub const PORT: u16 = 53317;
/// LocalSend's multicast group.
pub const GROUP: &str = "224.0.0.167";
/// The API's start.
pub const API: &str = "/api/localsend/v2";
/// The most files in one send that are taken.
pub const MAX_FILES: usize = 1_000;

/// Who this phone is to others.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Me {
    /// The name others see.
    pub alias: String,
    /// The phone's maker.
    pub model: String,
    /// Its certificate's SHA-256, upper-case hex.
    pub fingerprint: String,
    /// The port it listens on.
    pub port: u16,
}

impl Me {
    /// The announcement and `/register` body (`announce`: whether others should answer it).
    pub fn info(&self, announce: Option<bool>) -> Value {
        let mut o = json!({
            "alias": self.alias,
            "version": "2.1",
            "deviceModel": self.model,
            "deviceType": "mobile",
            "fingerprint": self.fingerprint,
            "port": self.port,
            "protocol": "https",
            "download": false,
        });
        if let (Some(a), Some(m)) = (announce, o.as_object_mut()) {
            m.insert("announce".into(), Value::Bool(a));
            m.insert("announcement".into(), Value::Bool(a));
        }
        o
    }
}

/// A phone or computer nearby.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Peer {
    /// Its name.
    pub alias: String,
    /// Its maker or model.
    pub model: Option<String>,
    /// "mobile", "desktop", "web"…
    pub kind: Option<String>,
    /// Its certificate's fingerprint (how it's told apart).
    pub fingerprint: String,
    /// Where it is.
    pub host: String,
    /// Its port.
    pub port: u16,
    /// HTTPS (else plain HTTP, which LocalSend allows on a home network).
    pub https: bool,
}

fn short(v: &Value, k: &str, max: usize) -> Option<String> {
    v.get(k)
        .and_then(Value::as_str)
        .map(|s| s.chars().filter(|c| !c.is_control()).take(max).collect())
}

/// Reads an announcement or a `/register` body from `host`; None when it isn't one, or it's this phone.
pub fn read_peer(v: &Value, host: &str, mine: &str) -> Option<Peer> {
    let fingerprint = short(v, "fingerprint", 128)?;
    if fingerprint.is_empty() || fingerprint.eq_ignore_ascii_case(mine) {
        return None;
    }
    let port = v
        .get("port")
        .and_then(Value::as_u64)
        .and_then(|p| u16::try_from(p).ok())
        .unwrap_or(PORT);
    Some(Peer {
        alias: short(v, "alias", 64).filter(|a| !a.is_empty())?,
        model: short(v, "deviceModel", 64),
        kind: short(v, "deviceType", 16),
        fingerprint,
        host: host.to_string(),
        port,
        https: v.get("protocol").and_then(Value::as_str) != Some("http"),
    })
}

impl Peer {
    /// An address on it.
    pub fn url(&self, path: &str) -> String {
        let scheme = if self.https { "https" } else { "http" };
        if self.host.contains(':') {
            format!("{scheme}://[{}]:{}{API}{path}", self.host, self.port)
        } else {
            format!("{scheme}://{}:{}{API}{path}", self.host, self.port)
        }
    }
}

/// One file offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offered {
    /// Its id in this send.
    pub id: String,
    /// Its name (already made safe by the receiver before use).
    pub name: String,
    /// Its size.
    pub size: u64,
    /// Its type.
    pub mime: String,
}

/// `/prepare-upload`'s body for sending these files.
pub fn prepare(me: &Me, files: &[Offered]) -> Value {
    let mut fs = Map::new();
    for f in files {
        fs.insert(
            f.id.clone(),
            json!({ "id": f.id, "fileName": f.name, "size": f.size, "fileType": f.mime }),
        );
    }
    json!({ "info": me.info(None), "files": fs })
}

/// What a sender asked to send: who, and the files. None when it isn't a proper request.
pub fn read_prepare(v: &Value) -> Option<(String, Vec<Offered>)> {
    let sender = v
        .get("info")
        .and_then(|i| short(i, "alias", 64))
        .unwrap_or_else(|| "?".into());
    let files = v.get("files")?.as_object()?;
    if files.is_empty() || files.len() > MAX_FILES {
        return None;
    }
    let mut out = Vec::new();
    for (k, f) in files {
        let id = short(f, "id", 64).unwrap_or_else(|| k.clone());
        if id.is_empty()
            || !id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return None;
        }
        out.push(Offered {
            id,
            name: short(f, "fileName", 255)?,
            size: f.get("size").and_then(Value::as_u64).unwrap_or(0),
            mime: short(f, "fileType", 100).unwrap_or_default(),
        });
    }
    Some((sender, out))
}

/// The answer to `/prepare-upload`: the session and a token for each file.
pub fn prepared(session: &str, tokens: &[(String, String)]) -> Value {
    let files: Map<String, Value> = tokens
        .iter()
        .map(|(id, t)| (id.clone(), Value::String(t.clone())))
        .collect();
    json!({ "sessionId": session, "files": files })
}

/// Reads that answer: the session and each file's token.
pub fn read_prepared(v: &Value) -> Option<(String, Vec<(String, String)>)> {
    let session = short(v, "sessionId", 128)?;
    let files = v.get("files")?.as_object()?;
    Some((
        session,
        files
            .iter()
            .filter_map(|(k, t)| Some((k.clone(), t.as_str()?.to_string())))
            .collect(),
    ))
}

/// The upload's query (`?sessionId=…&fileId=…&token=…`) read; None when something's missing.
pub fn read_upload_query(query: &str) -> Option<(String, String, String)> {
    let mut s = None;
    let mut f = None;
    let mut t = None;
    for pair in query.split('&') {
        let (k, v) = pair.split_once('=')?;
        match k {
            "sessionId" => s = Some(v.to_string()),
            "fileId" => f = Some(v.to_string()),
            "token" => t = Some(v.to_string()),
            _ => {}
        }
    }
    Some((s?, f?, t?))
}

/// The upload's address for one file.
pub fn upload_path(session: &str, file: &str, token: &str) -> String {
    format!("/upload?sessionId={session}&fileId={file}&token={token}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_both_ways() {
        let me = Me {
            alias: "Sam's phone".into(),
            model: "Google".into(),
            fingerprint: "AB12".into(),
            port: PORT,
        };
        let info = me.info(Some(true));
        assert_eq!(info["version"], "2.1");
        assert_eq!(info["announce"], true);
        assert_eq!(read_peer(&info, "192.168.1.5", "ab12"), None);
        let p = read_peer(&info, "192.168.1.5", "FFFF").unwrap();
        assert_eq!(
            p.url("/register"),
            "https://192.168.1.5:53317/api/localsend/v2/register"
        );
        let files = vec![Offered {
            id: "f1".into(),
            name: "a.jpg".into(),
            size: 3,
            mime: "image/jpeg".into(),
        }];
        let body = prepare(&me, &files);
        let (who, got) = read_prepare(&body).unwrap();
        assert_eq!(who, "Sam's phone");
        assert_eq!(got, files);
        let bad = json!({ "files": { "x": { "id": "../x", "fileName": "a" } } });
        assert_eq!(read_prepare(&bad), None);
        let ans = prepared("s1", &[("f1".into(), "t1".into())]);
        assert_eq!(
            read_prepared(&ans),
            Some(("s1".into(), vec![("f1".into(), "t1".into())]))
        );
        let q = upload_path("s1", "f1", "t1");
        assert_eq!(
            read_upload_query(q.trim_start_matches("/upload?")),
            Some(("s1".into(), "f1".into(), "t1".into()))
        );
        assert_eq!(read_upload_query("sessionId=s"), None);
    }
}
