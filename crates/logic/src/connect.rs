//! Plenty Connect for Files (0.20.4's `FilesSync`): one private `settings` record, `files-<person>`, holding the
//! settings (without this phone's own) and the saved clouds (never passwords, never files) with the removed ones. It
//! always takes in what's on the server before it sends, so a reinstall or a new phone gets the clouds back instead
//! of sending an empty list over them; a cloud removed on one phone goes from the others; this phone's unsent change
//! wins over the server's. Protocol v1, unchanged.

use files::clouds::{self, CloudType};
use files::sync;
use serde_json::{json, Value};

use crate::keep::Kept;
use crate::phone::{Ids, Phone};

/// The server, as the round needs it (the app wraps Plenty Core's client; tests use a fake).
pub trait Server {
    /// One request: method, path and JSON body; the answer's JSON, or the problem in plain words.
    fn call(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String>;
    /// The person this phone is joined as.
    fn person(&self) -> Option<String>;
}

/// The most pages pulled in one round.
pub const MAX_PAGES: usize = 50;

/// One round: take in, then send if anything waits. Ok(None) when all went well, Ok(Some(words)) when the server
/// turned the record down, Err when the server couldn't be reached.
pub fn round(
    k: &mut Kept,
    phone: &dyn Phone,
    server: &dyn Server,
) -> Result<Option<String>, String> {
    if !k.state.own.send_settings {
        return Ok(None);
    }
    let id = sync::record_id(server.person().as_deref());
    let ids = Ids::new(phone);
    let fresh = k.state.own.rev == 0;
    for _ in 0..MAX_PAGES {
        let since = k.state.own.since;
        let answer = server.call(
            "GET",
            &format!("/api/v1/sync?c={}&since={since}&limit=500", sync::SETTINGS),
            None,
        )?;
        for ch in answer
            .get("changes")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
        {
            if ch.get("id").and_then(Value::as_str) != Some(id.as_str())
                || ch.get("deleted").and_then(Value::as_bool) == Some(true)
            {
                continue;
            }
            let rev = ch.get("rev").and_then(Value::as_i64).unwrap_or(0);
            if rev <= k.state.own.rev {
                continue;
            }
            let Some(incoming) = ch.get("data").and_then(|d| sync::read(d, &mut ids.maker()))
            else {
                continue;
            };
            let dirty = k.state.own.dirty && k.state.own.rev != 0;
            if !dirty {
                if let Some(s) = &incoming.settings {
                    crate::data::take_settings(k, s);
                }
            }
            let mut removed = k.state.removed.clone();
            for r in &incoming.removed {
                if !removed.contains(r) {
                    removed.push(r.clone());
                }
            }
            let local = k.state.clouds.clone();
            let merged = clouds::merge(&local, &incoming.clouds, &removed, dirty);
            for gone in local
                .iter()
                .filter(|l| !merged.iter().any(|m| m.id == l.id))
            {
                phone.keep_secret(&gone.secret_name(), None);
            }
            let mut next: Vec<_> = local
                .iter()
                .filter(|c| c.kind == CloudType::Saf)
                .cloned()
                .collect();
            for c in merged.into_iter().filter(|c| c.kind != CloudType::Saf) {
                if !next.iter().any(|n| n.id == c.id) {
                    next.push(c);
                }
            }
            let remote_n = incoming.clouds.len();
            let saved = next.iter().filter(|c| c.kind != CloudType::Saf).count();
            k.state.clouds = next;
            let skip = removed.len().saturating_sub(clouds::MAX_REMOVED);
            k.state.removed = removed.into_iter().skip(skip).collect();
            k.state.own.rev = rev;
            k.state.own.dirty = dirty || fresh || saved != remote_n;
        }
        let until = answer.get("until").and_then(Value::as_i64).unwrap_or(since);
        k.state.own.since = until;
        let more = answer.get("more").and_then(Value::as_bool) == Some(true) && until > since;
        if !more {
            break;
        }
    }
    let mut refused = None;
    if k.state.own.dirty {
        let data = sync::record(
            &crate::data::settings_json(k),
            &k.state.clouds,
            &k.state.removed,
        );
        let body = json!({"lastWins": true, "changes": [{
            "c": sync::SETTINGS, "id": id, "base": k.state.own.rev, "share": "private", "deleted": false, "data": data,
        }]});
        let answer = server.call("POST", "/api/v1/sync", Some(&body))?;
        let r = answer
            .get("results")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .cloned();
        if r.as_ref()
            .and_then(|r| r.get("ok"))
            .and_then(Value::as_bool)
            == Some(true)
        {
            k.state.own.dirty = false;
            k.state.own.rev = r
                .as_ref()
                .and_then(|r| r.get("rev"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
        } else {
            let code = r
                .as_ref()
                .and_then(|r| r.get("error"))
                .and_then(Value::as_str)
                .unwrap_or("");
            refused = Some(format!(
                "Plenty Files' setup wasn't kept: {}.",
                match code {
                    "full" => "the server is full",
                    "too-big" => "it's too big for the server",
                    _ => "the server turned it down",
                }
            ));
        }
    }
    k.state.own.last_sync = phone.now();
    k.state.own.last_problem = refused.clone();
    let _ = k.save_state();
    phone.log("sync: done");
    Ok(refused)
}

/// Leaving Plenty Connect keeps the clouds and settings here; only what it knew about the server goes.
pub fn left(k: &mut Kept) {
    k.state.own.rev = 0;
    k.state.own.since = 0;
    k.state.own.dirty = true;
    k.state.own.last_sync = 0;
    k.state.own.last_problem = None;
    let _ = k.save_state();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;
    use std::cell::RefCell;

    struct FakeServer {
        posted: RefCell<Vec<Value>>,
        record: Value,
    }

    impl Server for FakeServer {
        fn call(&self, method: &str, _path: &str, body: Option<&Value>) -> Result<Value, String> {
            if method == "POST" {
                self.posted
                    .borrow_mut()
                    .push(body.cloned().unwrap_or_default());
                return Ok(json!({"results": [{"ok": true, "rev": 9}]}));
            }
            Ok(json!({"changes": [
                {"id": "files-p1", "rev": 5, "data": self.record},
                {"id": "notes-p1", "rev": 6, "data": {"app": "org.plentysoftware.notes"}}
            ], "until": 7}))
        }
        fn person(&self) -> Option<String> {
            Some("p1".into())
        }
    }

    #[test]
    fn takes_in_then_sends() {
        let d = tempfile::tempdir().unwrap();
        let phone = Fake::new(d.path().to_path_buf());
        let mut k = Kept::open(&phone).unwrap();
        k.put_cloud(files::clouds::CloudAccount {
            id: "here".into(),
            kind: CloudType::Webdav,
            name: "Mine".into(),
            address: "https://dav.example".into(),
            user: String::new(),
            folder: String::new(),
            port: 0,
            extra: serde_json::Map::new(),
        });
        phone.keep_secret("secret_gone", Some("pw"));
        let record = json!({"app": "org.plentysoftware.files", "values": {
            "settings": {"Prefs": {"show_hidden": true, "home_folder": "/theirs"}},
            "clouds": [{"id": "theirs", "type": "sftp", "name": "NAS", "address": "nas.local", "user": "sam", "folder": "", "port": 22, "extra": {}}],
            "removed": ["gone"]}});
        let s = FakeServer {
            posted: RefCell::new(Vec::new()),
            record,
        };
        assert_eq!(round(&mut k, &phone, &s).unwrap(), None);
        let ids: Vec<&str> = k.state.clouds.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["here", "theirs"]);
        // a new install takes the settings, never the other phone's own
        assert!(k.on(files::settings::SHOW_HIDDEN));
        assert_eq!(k.text(files::settings::HOME_FOLDER), "");
        let posted = s.posted.borrow();
        assert_eq!(posted.len(), 1);
        let ch = &posted[0]["changes"][0];
        assert_eq!(ch["id"], "files-p1");
        assert_eq!(ch["share"], "private");
        assert_eq!(ch["data"]["values"]["clouds"].as_array().unwrap().len(), 2);
        assert_eq!(
            (k.state.own.rev, k.state.own.dirty, k.state.own.since),
            (9, false, 7)
        );
        left(&mut k);
        assert_eq!(k.state.clouds.len(), 2);
        assert!(k.state.own.dirty);
    }
}
