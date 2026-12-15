//! Send through Plenty Connect, and parcels waiting (0.20.4's `ParcelClient`, on Plenty Core's
//! `plenty_sync::parcels` and `plenty_crypto::parcel`): this phone's inbox key (0.20.4's, taken over: the private
//! half sealed in `plenty_files_secrets` as `secret_parcel_inbox_private`, the public half in the parcels' state),
//! given to the server once per server and join; sealing a file straight from the phone into a sealed copy in the
//! cache (no plain copy) and sending it to each of a person's phones; picking one up, a piece at a time, opened into
//! the folder chosen for received files under its own (made safe) name.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, Write};
use std::path::{Path, PathBuf};

use plenty_crypto::encoding::{b64u, unb64u};
use plenty_crypto::{keys, parcel};
use plenty_sync::client::Client;
use plenty_sync::parcels::{Person, Waiting};
use serde_json::Value;

use crate::keep::Kept;
use crate::phone::Phone;

/// The inbox key's private half in `plenty_files_secrets`.
pub const PRIVATE: &str = "parcel_inbox_private";
const PUBLIC: &str = "parcel_inbox_public";
const PUBLISHED_TO: &str = "published_to";
/// The app's name for the inbox key.
pub const APP: &str = "files";

fn get(k: &Kept, key: &str) -> Option<String> {
    k.state
        .carried
        .get("parcels")
        .and_then(|p| p.get(key))
        .and_then(Value::as_str)
        .map(str::to_string)
}

fn put(k: &mut Kept, key: &str, value: Option<String>) {
    let e = k
        .state
        .carried
        .entry("parcels")
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    if !e.is_object() {
        *e = Value::Object(serde_json::Map::new());
    }
    if let Some(m) = e.as_object_mut() {
        match value {
            Some(v) => m.insert(key.into(), Value::String(v)),
            None => m.remove(key),
        };
    }
}

fn secret_name() -> String {
    files::clouds::secret_name(PRIVATE)
}

/// This phone's inbox key pair: (private, public SPKI), made the first time.
pub fn inbox(k: &mut Kept, phone: &dyn Phone) -> Result<(p256::SecretKey, Vec<u8>), String> {
    let public = get(k, PUBLIC).and_then(|p| unb64u(&p).ok());
    if let (Some(private), Some(public)) = (phone.secret(&secret_name()), public) {
        if let Ok(sk) = unb64u(&private)
            .map_err(|_| ())
            .and_then(|b| keys::secret_from_pkcs8(&b).map_err(|_| ()))
        {
            return Ok((sk, public));
        }
    }
    let sk = keys::new_secret();
    let spki = keys::spki(&sk.public_key());
    let pkcs8 = keys::pkcs8(&sk).map_err(|_| "The inbox key couldn't be made.".to_string())?;
    phone.keep_secret(&secret_name(), Some(&b64u(&pkcs8)));
    put(k, PUBLIC, Some(b64u(&spki)));
    put(k, PUBLISHED_TO, None);
    let _ = k.save_state();
    Ok((sk, spki))
}

fn where_joined(c: &Client) -> String {
    format!(
        "{}/{}",
        c.server_id().unwrap_or_default(),
        c.device_id().unwrap_or_default()
    )
}

/// Gives the server this phone's inbox key (once per server and join).
pub fn publish(k: &mut Kept, phone: &dyn Phone, c: &Client) -> Result<(), String> {
    let (_, spki) = inbox(k, phone)?;
    let here = where_joined(c);
    if get(k, PUBLISHED_TO).as_deref() == Some(here.as_str()) {
        return Ok(());
    }
    c.publish_inbox_key(&b64u(&spki), APP)
        .map_err(|e| e.message)?;
    put(k, PUBLISHED_TO, Some(here));
    let _ = k.save_state();
    Ok(())
}

/// Left the server: the key is given again after the next join.
pub fn forget(k: &mut Kept) {
    for key in [PUBLISHED_TO, "publish_tried", "server_has_parcels"] {
        put(k, key, None);
    }
    let _ = k.save_state();
}

/// Everyone else on the server who can take files (people without a phone with Plenty Files left out).
pub fn people(c: &Client) -> Result<Vec<Person>, String> {
    if !c.has_feature(plenty_sync::parcels::FEATURE) {
        return Err(needs_update());
    }
    let mut p = c.parcel_people(APP).map_err(|e| e.message)?;
    p.sort_by_key(|x| x.name.to_lowercase());
    Ok(p)
}

/// The server can't take parcels yet.
pub fn needs_update() -> String {
    "Your Plenty Connect server needs updating before it can carry files.".into()
}

/// Seals a file on the phone for `to`'s phones and sends it (`scratch`: the cache, for the sealed copy, taken away
/// after).
pub fn send(
    c: &Client,
    path: &Path,
    name: &str,
    to: &Person,
    scratch: &Path,
) -> Result<(), String> {
    if to.keys.is_empty() {
        return Err(format!("{} has no phone with Plenty Files yet.", to.name));
    }
    let file_key = parcel::new_file_key();
    let sealed = scratch.join(format!("parcel-out-{}", std::process::id()));
    let result = (|| {
        let sha = {
            let mut input = BufReader::new(
                File::open(path).map_err(|_| "That file couldn't be read.".to_string())?,
            );
            let mut out = BufWriter::new(
                File::create(&sealed)
                    .map_err(|_| "There isn't room to get it ready.".to_string())?,
            );
            let sha = parcel::seal_body(&file_key, &mut input, &mut out)
                .map_err(|_| "That file couldn't be sealed.".to_string())?;
            out.flush()
                .map_err(|_| "There isn't room to get it ready.".to_string())?;
            sha
        };
        let mut wrapped = BTreeMap::new();
        for (dev, key) in &to.keys {
            let spki = unb64u(key).map_err(|_| "A phone's key is damaged.".to_string())?;
            wrapped.insert(
                dev.clone(),
                parcel::wrap(&file_key, &spki)
                    .map_err(|_| "A phone's key is damaged.".to_string())?,
            );
        }
        let sealed_name = parcel::seal_name(&file_key, name)
            .map_err(|_| "That name couldn't be sealed.".to_string())?;
        let size = std::fs::metadata(&sealed).map(|m| m.len()).unwrap_or(0);
        let mut body =
            File::open(&sealed).map_err(|_| "That file couldn't be read.".to_string())?;
        c.send_parcel(&to.id, &wrapped, &sealed_name, &mut body, size, &sha)
            .map_err(|e| e.message)?;
        Ok(())
    })();
    let _ = std::fs::remove_file(&sealed);
    result
}

/// The parcels waiting for this phone.
pub fn waiting(c: &Client) -> Result<Vec<Waiting>, String> {
    if !c.has_feature(plenty_sync::parcels::FEATURE) {
        return Err(needs_update());
    }
    c.waiting_parcels().map_err(|e| e.message)
}

/// A waiting parcel's name, opened with this phone's inbox key ("A file" when it can't be).
pub fn name_of(k: &mut Kept, phone: &dyn Phone, w: &Waiting) -> String {
    inbox(k, phone)
        .ok()
        .and_then(|(sk, spki)| parcel::unwrap(&w.key, &sk, &spki).ok())
        .and_then(|fk| parcel::open_name(&fk, &w.name).ok())
        .map(|n| parcel::safe_name(&n, "file"))
        .unwrap_or_else(|| "A file".into())
}

/// Picks a parcel up into `dest` (fetched sealed into the cache a piece at a time, then opened), takes it off the
/// server, and gives where it went. `free`: bytes free on that drive (None: not checked).
pub fn pick_up(
    k: &mut Kept,
    phone: &dyn Phone,
    c: &Client,
    w: &Waiting,
    dest: &Path,
    scratch: &Path,
    free: Option<u64>,
) -> Result<PathBuf, String> {
    if free.is_some_and(|f| f < w.size.saturating_mul(2)) {
        return Err("There isn't enough room on the phone for that.".into());
    }
    let (sk, spki) = inbox(k, phone)?;
    let fk = parcel::unwrap(&w.key, &sk, &spki)
        .map_err(|_| "This parcel wasn't sealed for this phone.".to_string())?;
    let name = parcel::open_name(&fk, &w.name)
        .map(|n| parcel::safe_name(&n, "file"))
        .unwrap_or_else(|_| "file".into());
    let sealed = scratch.join(format!("parcel-in-{}", std::process::id()));
    let result = (|| {
        {
            let mut out = BufWriter::new(
                File::create(&sealed).map_err(|_| "There isn't room to fetch it.".to_string())?,
            );
            c.parcel_body(&w.id, &mut out).map_err(|e| e.message)?;
            out.flush()
                .map_err(|_| "There isn't room to fetch it.".to_string())?;
        }
        std::fs::create_dir_all(dest)
            .map_err(|_| "That folder can't be written to.".to_string())?;
        let to = crate::archives::free_path(dest, &name);
        {
            let mut input = BufReader::new(
                File::open(&sealed).map_err(|_| "It couldn't be read.".to_string())?,
            );
            let mut out = BufWriter::new(
                File::create(&to).map_err(|_| "That folder can't be written to.".to_string())?,
            );
            if parcel::open_body(&fk, &mut input, &mut out).is_err() || out.flush().is_err() {
                drop(out);
                let _ = std::fs::remove_file(&to);
                return Err("This parcel was damaged on the way, so it wasn't saved.".to_string());
            }
        }
        let _ = c.finish_parcel(&w.id);
        Ok(to)
    })();
    let _ = std::fs::remove_file(&sealed);
    result
}

/// Turns a parcel down (it's taken off the server).
pub fn turn_down(c: &Client, w: &Waiting) -> Result<(), String> {
    c.finish_parcel(&w.id).map_err(|e| e.message)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake::Fake;

    #[test]
    fn the_inbox_key_is_made_once_and_kept() {
        let (_d, mut k) = crate::keep::temp();
        let phone = Fake::new(_d.path().to_path_buf());
        let (a, pa) = inbox(&mut k, &phone).unwrap();
        let (b, pb) = inbox(&mut k, &phone).unwrap();
        assert_eq!(pa, pb);
        assert_eq!(a.to_bytes(), b.to_bytes());
        // a parcel sealed for this key opens with it
        let fk = parcel::new_file_key();
        let w = Waiting {
            id: "pcl_0123456789abcdef".into(),
            from: "per_x".into(),
            from_name: "Sam".into(),
            size: 1,
            sent: 0,
            expires: 0,
            key: parcel::wrap(&fk, &pa).unwrap(),
            name: parcel::seal_name(&fk, "../../holiday.jpg").unwrap(),
        };
        // never a path: the name made safe as 0.20.4 does
        assert_eq!(name_of(&mut k, &phone, &w), "_.._holiday.jpg");
        forget(&mut k);
        assert!(get(&k, PUBLISHED_TO).is_none());
    }
}
