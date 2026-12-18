//! Browsing a cloud or share (0.20.4's `NetworkSources`, `WebDavSource`, `S3Source`): list a folder, fetch a file
//! into a file on the phone a piece at a time, send one up from the phone, make a folder, rename, delete. WebDAV
//! (Nextcloud, OpenCloud, ownCloud, Seafile, any WebDAV) and S3 go over Plenty Core's network; plain http only to an
//! address on your own network, checked every time (`plenty_sync::net::safe_to_connect`). Never redirected: a
//! signed request or a password is never sent on somewhere else. Call off the screen's thread.
//!
//! SFTP, FTP and FTPS, and another app's folder are `crate::places`'s, each a [`Backend`]. SMB places keep their
//! details; opening them comes in the next update (family answer 81).

use std::io::{Read, Write};
use std::sync::Arc;
use std::time::Duration;

use files::clouds::{CloudAccount, CloudType};
use files::remote::{self as r, Dav, RemoteItem, S3};
use plenty_sync::http::{Body, Http, Request};

use crate::places::{Backend, FtpPlace, SftpPlace, TreePlace};

/// What went wrong, in plain words.
pub type Problem = String;

const WAIT: Duration = Duration::from_secs(20);

/// An open place.
pub enum Place {
    /// WebDAV.
    Dav {
        /// Its address.
        base: String,
        /// "Basic …", or None.
        auth: Option<String>,
        /// The network.
        http: Arc<dyn Http>,
    },
    /// S3.
    S3 {
        /// The bucket and keys.
        s3: S3,
        /// The network.
        http: Arc<dyn Http>,
        /// The time, for signing.
        now: Arc<dyn Fn() -> i64 + Send + Sync>,
    },
    /// SFTP, FTP or another app's folder.
    Other(Box<dyn Backend>),
}

/// What opening some places needs besides the password: the SFTP server's key trusted before, and another app's
/// folder as the shell reaches it.
#[derive(Default)]
pub struct Reach {
    /// The fingerprint trusted before for this SFTP server.
    pub known_key: Option<String>,
    /// The picked folder (another app's), from the shell.
    pub tree: Option<Arc<dyn plenty_store::tree::Tree + Send + Sync>>,
    /// An SMB share, as the shell reaches it (Plenty Core 0.33.0's SMB client).
    pub smb: Option<Box<dyn Backend>>,
}

/// Words for a place that doesn't open yet.
pub const NOT_YET: &str =
    "Opening this kind of place comes in the next update. Its details are kept.";

fn guard(url: &str) -> Result<(), Problem> {
    if plenty_sync::net::safe_to_connect(url, &plenty_sync::net::system_resolve) {
        Ok(())
    } else {
        Err("Plain http only goes to a server on your own network. Use https, or check the address.".into())
    }
}

/// Opens an account's place (`secret`: its password or secret key).
pub fn open(
    a: &CloudAccount,
    secret: Option<String>,
    http: Arc<dyn Http>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
) -> Result<Place, Problem> {
    open_with(a, secret, http, now, Reach::default())
}

/// Opens an account's place, with what SFTP and another app's folder need.
pub fn open_with(
    a: &CloudAccount,
    secret: Option<String>,
    http: Arc<dyn Http>,
    now: Arc<dyn Fn() -> i64 + Send + Sync>,
    reach: Reach,
) -> Result<Place, Problem> {
    let port = a.port_or_default();
    let password = secret.clone().unwrap_or_default();
    let dav = |kind| {
        let base = r::dav_base(kind, &a.address, &a.user);
        guard(&base)?;
        Ok(Place::Dav {
            base,
            auth: (!a.user.is_empty()).then(|| r::basic(&a.user, secret.as_deref().unwrap_or(""))),
            http: http.clone(),
        })
    };
    match a.kind {
        CloudType::Nextcloud => dav(Dav::Nextcloud),
        CloudType::Owncloud | CloudType::Opencloud => dav(Dav::Owncloud),
        CloudType::Seafile => dav(Dav::Seafile),
        CloudType::Webdav => dav(Dav::Plain),
        CloudType::S3 => {
            let region = a
                .extra
                .get("region")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let s3 = S3::new(
                &a.address,
                &a.folder,
                &a.user,
                secret.as_deref().unwrap_or(""),
                &region,
            );
            guard(&s3.endpoint)?;
            Ok(Place::S3 { s3, http, now })
        }
        CloudType::Sftp => SftpPlace::connect(
            &a.address,
            port,
            &a.user,
            &password,
            &a.folder,
            reach.known_key,
        )
        .map(|p| Place::Other(Box::new(p))),
        CloudType::Ftp => {
            let secure = files::clouds::opt_bool(&a.extra, "ftps", false);
            FtpPlace::connect(&a.address, port, &a.user, &password, secure, &a.folder)
                .map(|p| Place::Other(Box::new(p)))
        }
        CloudType::Saf => reach
            .tree
            .map(|t| Place::Other(Box::new(TreePlace::new(t))))
            .ok_or_else(|| {
                "Files may no longer use that folder. Remove it and add it again.".into()
            }),
        CloudType::Smb => reach
            .smb
            .map(Place::Other)
            .ok_or_else(|| "SMB shares open on the phone.".into()),
    }
}

fn net(e: plenty_sync::http::NetError) -> Problem {
    match e {
        plenty_sync::http::NetError::Unreachable => {
            "The server couldn't be reached. Check the address and that you're online.".into()
        }
        _ => "The connection stopped part of the way. Try again.".into(),
    }
}

impl Place {
    /// Where browsing starts.
    pub fn root(&self) -> String {
        match self {
            Place::Dav { .. } => "/".into(),
            Place::S3 { .. } => String::new(),
            Place::Other(b) => b.root(),
        }
    }

    /// The folder above `folder`, or None at the place's top.
    pub fn up(&self, folder: &str) -> Option<String> {
        if folder.trim_end_matches('/') == self.root().trim_end_matches('/') {
            return None;
        }
        r::parent_of(folder)
    }

    fn dav_send<'b>(
        &self,
        method: &'b str,
        path: &str,
        folder: bool,
        mut headers: Vec<(&'static str, String)>,
        body: Body<'b>,
        sink: Option<&mut dyn Write>,
    ) -> Result<plenty_sync::http::Response, Problem> {
        let Place::Dav { base, auth, http } = self else {
            return Err("Not a WebDAV place.".into());
        };
        if let Some(a) = auth {
            headers.push(("Authorization", a.clone()));
        }
        http.send(
            Request {
                method,
                url: r::dav_url(base, path, folder),
                headers,
                body,
                connect_timeout: WAIT,
            },
            sink,
        )
        .map_err(net)
    }

    #[allow(clippy::too_many_arguments)]
    fn s3_send<'b>(
        &self,
        method: &'b str,
        key: &str,
        query: &[(&str, &str)],
        extra: &[(&'static str, String)],
        payload: &str,
        body: Body<'b>,
        sink: Option<&mut dyn Write>,
        what: &str,
    ) -> Result<plenty_sync::http::Response, Problem> {
        let Place::S3 { s3, http, now } = self else {
            return Err("Not an S3 place.".into());
        };
        let ex: Vec<(&str, &str)> = extra.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let (url, headers) = s3.sign(method, key, query, &ex, payload, now());
        let headers: Vec<(&'static str, String)> = headers
            .into_iter()
            .filter_map(|(k, v)| Some((static_header(&k)?, v)))
            .collect();
        let resp = http
            .send(
                Request {
                    method,
                    url,
                    headers,
                    body,
                    connect_timeout: WAIT,
                },
                sink,
            )
            .map_err(net)?;
        match s3.problem(resp.status, &String::from_utf8_lossy(&resp.body), what) {
            Some(p) => Err(p),
            None => Ok(resp),
        }
    }

    /// What's in a folder.
    pub fn list(&self, folder: &str) -> Result<Vec<RemoteItem>, Problem> {
        match self {
            Place::Dav { base, .. } => {
                let resp = self.dav_send(
                    "PROPFIND",
                    folder,
                    true,
                    vec![
                        ("Depth", "1".into()),
                        ("Content-Type", "application/xml; charset=utf-8".into()),
                    ],
                    Body::Bytes(r::PROPFIND.as_bytes()),
                    None,
                )?;
                if let Some(p) = r::dav_problem(resp.status, &r::name_of(folder)) {
                    return Err(p);
                }
                Ok(r::read_propfind(
                    &String::from_utf8_lossy(&resp.body),
                    base,
                    folder,
                ))
            }
            Place::Other(b) => b.list(folder),
            Place::S3 { .. } => {
                let prefix = S3::prefix(folder);
                let mut out = Vec::new();
                let mut token: Option<String> = None;
                for _ in 0..1000 {
                    let mut q = vec![
                        ("list-type", "2"),
                        ("delimiter", "/"),
                        ("prefix", prefix.as_str()),
                    ];
                    if let Some(t) = &token {
                        q.push(("continuation-token", t.as_str()));
                    }
                    let resp = self.s3_send(
                        "GET",
                        "",
                        &q,
                        &[],
                        &S3::empty_payload(),
                        Body::Bytes(&[]),
                        None,
                        folder,
                    )?;
                    let (mut items, next) =
                        r::read_s3_list(&String::from_utf8_lossy(&resp.body), &prefix);
                    out.append(&mut items);
                    token = next;
                    if token.is_none() {
                        break;
                    }
                }
                Ok(out)
            }
        }
    }

    /// Fetches a file into `out`, a piece at a time; its size.
    pub fn read(&self, item: &RemoteItem, out: &mut dyn Write) -> Result<u64, Problem> {
        match self {
            Place::Dav { .. } => {
                let resp = self.dav_send(
                    "GET",
                    &item.id,
                    false,
                    Vec::new(),
                    Body::Bytes(&[]),
                    Some(out),
                )?;
                if let Some(p) = r::dav_problem(resp.status, &item.name) {
                    return Err(p);
                }
                Ok(resp.streamed)
            }
            Place::Other(b) => b.read(item, out),
            Place::S3 { .. } => {
                let resp = self.s3_send(
                    "GET",
                    &item.id,
                    &[],
                    &[],
                    &S3::empty_payload(),
                    Body::Bytes(&[]),
                    Some(out),
                    &item.name,
                )?;
                Ok(resp.streamed)
            }
        }
    }

    /// Sends a file up into `folder` as `name`.
    pub fn write(
        &self,
        folder: &str,
        name: &str,
        size: u64,
        input: &mut (dyn Read + Send),
    ) -> Result<(), Problem> {
        let path = r::join(folder, name);
        match self {
            Place::Dav { .. } => {
                let resp = self.dav_send(
                    "PUT",
                    &path,
                    false,
                    vec![("Content-Type", "application/octet-stream".into())],
                    Body::Stream(input, size),
                    None,
                )?;
                r::dav_problem(resp.status, name).map_or(Ok(()), Err)
            }
            Place::Other(b) => b.write(folder, name, size, input),
            Place::S3 { .. } => self
                .s3_send(
                    "PUT",
                    &path,
                    &[],
                    &[],
                    r::UNSIGNED,
                    Body::Stream(input, size),
                    None,
                    name,
                )
                .map(|_| ()),
        }
    }

    /// Makes a folder.
    pub fn make_folder(&self, parent: &str, name: &str) -> Result<(), Problem> {
        let path = r::join(parent, name);
        match self {
            Place::Dav { .. } => {
                let resp =
                    self.dav_send("MKCOL", &path, true, Vec::new(), Body::Bytes(&[]), None)?;
                r::dav_problem(resp.status, name).map_or(Ok(()), Err)
            }
            Place::Other(b) => b.make_folder(parent, name),
            Place::S3 { .. } => self
                .s3_send(
                    "PUT",
                    &format!("{path}/"),
                    &[],
                    &[],
                    r::UNSIGNED,
                    Body::Bytes(&[]),
                    None,
                    name,
                )
                .map(|_| ()),
        }
    }

    /// Deletes a file or folder (a folder with everything in it).
    pub fn delete(&self, item: &RemoteItem) -> Result<(), Problem> {
        match self {
            Place::Dav { .. } => {
                let resp = self.dav_send(
                    "DELETE",
                    &item.id,
                    item.folder,
                    Vec::new(),
                    Body::Bytes(&[]),
                    None,
                )?;
                r::dav_problem(resp.status, &item.name).map_or(Ok(()), Err)
            }
            Place::Other(b) => b.delete(item),
            Place::S3 { .. } => {
                if item.folder {
                    for inside in self.list(&item.id)? {
                        self.delete(&inside)?;
                    }
                    let _ = self.s3_send(
                        "DELETE",
                        &format!("{}/", item.id.trim_end_matches('/')),
                        &[],
                        &[],
                        &S3::empty_payload(),
                        Body::Bytes(&[]),
                        None,
                        &item.name,
                    );
                    Ok(())
                } else {
                    self.s3_send(
                        "DELETE",
                        &item.id,
                        &[],
                        &[],
                        &S3::empty_payload(),
                        Body::Bytes(&[]),
                        None,
                        &item.name,
                    )
                    .map(|_| ())
                }
            }
        }
    }

    /// Renames a file or folder in place.
    pub fn rename(&self, item: &RemoteItem, new_name: &str) -> Result<(), Problem> {
        let parent = r::parent_of(&item.id).unwrap_or_default();
        let to = r::join(&parent, new_name);
        match self {
            Place::Dav { base, .. } => {
                let resp = self.dav_send(
                    "MOVE",
                    &item.id,
                    item.folder,
                    vec![
                        ("Destination", r::dav_url(base, &to, item.folder)),
                        ("Overwrite", "F".into()),
                    ],
                    Body::Bytes(&[]),
                    None,
                )?;
                if resp.status == 412 {
                    return Err("There's already something with that name.".into());
                }
                r::dav_problem(resp.status, &item.name).map_or(Ok(()), Err)
            }
            Place::Other(b) => b.rename(item, new_name),
            Place::S3 { s3, .. } => {
                if item.folder {
                    return Err(
                        "S3 can't rename folders. Make a new one and move things into it.".into(),
                    );
                }
                let source = format!(
                    "/{}/{}",
                    r::encode(&s3.bucket, false),
                    r::encode(&item.id, true)
                );
                self.s3_send(
                    "PUT",
                    &to,
                    &[],
                    &[("x-amz-copy-source", source)],
                    r::UNSIGNED,
                    Body::Bytes(&[]),
                    None,
                    &item.name,
                )?;
                self.s3_send(
                    "DELETE",
                    &item.id,
                    &[],
                    &[],
                    &S3::empty_payload(),
                    Body::Bytes(&[]),
                    None,
                    &item.name,
                )
                .map(|_| ())
            }
        }
    }

    /// The name of a folder for the top bar.
    pub fn folder_name(&self, folder: &str, place_name: &str) -> String {
        let n = r::name_of(folder);
        if n.is_empty() {
            place_name.to_string()
        } else {
            n
        }
    }
}

/// Core's network takes header names known when it's built.
fn static_header(name: &str) -> Option<&'static str> {
    Some(match name {
        "authorization" => "Authorization",
        "x-amz-content-sha256" => "x-amz-content-sha256",
        "x-amz-date" => "x-amz-date",
        "x-amz-copy-source" => "x-amz-copy-source",
        "content-type" => "Content-Type",
        "range" => "Range",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_sync::http::{NetError, Response};
    use std::sync::Mutex;

    type Sent = Vec<(String, String, Vec<(&'static str, String)>)>;

    struct Answers(Mutex<Sent>, Vec<u8>, u16);

    impl Http for Answers {
        fn send(
            &self,
            req: Request<'_>,
            sink: Option<&mut dyn Write>,
        ) -> Result<Response, NetError> {
            if let Ok(mut l) = self.0.lock() {
                l.push((req.method.to_string(), req.url.clone(), req.headers.clone()));
            }
            let mut out = Response {
                status: self.2,
                ..Response::default()
            };
            match sink {
                Some(s) => {
                    s.write_all(&self.1).map_err(|_| NetError::Sink)?;
                    out.streamed = self.1.len() as u64;
                }
                None => out.body = self.1.clone(),
            }
            Ok(out)
        }
    }

    fn account(kind: CloudType, address: &str) -> CloudAccount {
        CloudAccount {
            id: "c1".into(),
            kind,
            name: "Home".into(),
            address: address.into(),
            user: "sam".into(),
            folder: "photos".into(),
            port: 0,
            extra: serde_json::Map::new(),
        }
    }

    #[test]
    fn webdav_lists_reads_and_renames() {
        let xml = r#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/remote.php/dav/files/sam/a.txt</d:href><d:propstat><d:prop><d:getcontentlength>3</d:getcontentlength></d:prop></d:propstat></d:response></d:multistatus>"#;
        let http = Arc::new(Answers(
            Mutex::new(Vec::new()),
            xml.as_bytes().to_vec(),
            207,
        ));
        let p = open(
            &account(CloudType::Nextcloud, "192.168.1.9"),
            Some("pw".into()),
            http.clone(),
            Arc::new(|| 0),
        )
        .unwrap();
        let items = p.list("/").unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, "/a.txt");
        let mut got = Vec::new();
        assert_eq!(p.read(&items[0], &mut got).unwrap(), xml.len() as u64);
        p.rename(&items[0], "b c.txt").unwrap();
        let sent = http.0.lock().unwrap().clone();
        assert_eq!(sent[0].0, "PROPFIND");
        assert_eq!(sent[0].1, "https://192.168.1.9/remote.php/dav/files/sam/");
        assert!(sent[0]
            .2
            .iter()
            .any(|(k, v)| *k == "Authorization" && v.starts_with("Basic ")));
        assert_eq!(sent[2].0, "MOVE");
        assert!(sent[2]
            .2
            .iter()
            .any(|(k, v)| *k == "Destination" && v.ends_with("/files/sam/b%20c.txt")));
        // plain http to the internet: refused before anything is sent
        assert!(open(
            &account(CloudType::Webdav, "http://8.8.8.8/dav"),
            None,
            http.clone(),
            Arc::new(|| 0)
        )
        .is_err());
        assert_eq!(
            open(&account(CloudType::Smb, "x"), None, http, Arc::new(|| 0))
                .err()
                .as_deref(),
            Some("SMB shares open on the phone.")
        );
    }

    #[test]
    fn s3_signs_each_request() {
        let xml = "<ListBucketResult><Contents><Key>a.jpg</Key><Size>2</Size></Contents></ListBucketResult>";
        let http = Arc::new(Answers(
            Mutex::new(Vec::new()),
            xml.as_bytes().to_vec(),
            200,
        ));
        let p = open(
            &account(CloudType::S3, "s3.example.org"),
            Some("secret".into()),
            http.clone(),
            Arc::new(|| 1_797_327_000_000),
        )
        .unwrap();
        let items = p.list("").unwrap();
        assert_eq!(items[0].name, "a.jpg");
        let sent = http.0.lock().unwrap().clone();
        assert!(sent[0]
            .1
            .starts_with("https://s3.example.org/photos?delimiter=%2F&list-type=2"));
        assert!(sent[0]
            .2
            .iter()
            .any(|(k, v)| *k == "Authorization"
                && v.contains("Credential=sam/20261215/us-east-1/s3")));
        let bad = Arc::new(Answers(
            Mutex::new(Vec::new()),
            b"<Error><Code>NoSuchBucket</Code></Error>".to_vec(),
            404,
        ));
        let p = open(
            &account(CloudType::S3, "s3.example.org"),
            None,
            bad,
            Arc::new(|| 0),
        )
        .unwrap();
        assert_eq!(
            p.list("").err().as_deref(),
            Some("There's no bucket called \"photos\".")
        );
    }
}
