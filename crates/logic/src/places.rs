//! The places 0.20.4 browsed that aren't WebDAV or S3 (its `SftpSource`, `FtpSource` and `SafSource`): an SFTP
//! server, an FTP or FTPS server, and a folder another app shares through Android's file picker. Each is a
//! [`Backend`], opened by [`crate::remote::open_with`]; call it all off the screen's thread.
//!
//! - **SFTP** (russh and russh-sftp, on a small runtime of its own): everything encrypted. The first time, the
//!   server's key is shown so the person can check it ([`NEW_KEY`]); after that a different key stops the
//!   connection ([`CHANGED_KEY`]) until they say it's fine.
//! - **FTP and FTPS** (suppaftp): plain FTP only to a server on your own network; anything else must use FTPS,
//!   checked against the usual certificate authorities.
//! - **Another app's folder** (the shell's `DocTree` on the phone): the other app does any signing in; Files only
//!   sees the one folder picked.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use files::remote::{self as r, RemoteItem};
use plenty_store::tree::Tree;

use crate::remote::Problem;

/// The start of the problem words when an SFTP server's key hasn't been trusted yet; its fingerprint follows.
pub const NEW_KEY: &str = "new-key:";
/// The start of the problem words when an SFTP server's key isn't the one trusted before; its fingerprint follows.
pub const CHANGED_KEY: &str = "changed-key:";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// One kind of place: list, fetch, send up, make a folder, delete, rename.
pub trait Backend: Send + Sync {
    /// Where browsing starts.
    fn root(&self) -> String;
    /// What's in a folder.
    fn list(&self, folder: &str) -> Result<Vec<RemoteItem>, Problem>;
    /// Fetches a file into `out`; its size.
    fn read(&self, item: &RemoteItem, out: &mut dyn Write) -> Result<u64, Problem>;
    /// Sends a file up into `folder` as `name`.
    fn write(
        &self,
        folder: &str,
        name: &str,
        size: u64,
        input: &mut (dyn Read + Send),
    ) -> Result<(), Problem>;
    /// Makes a folder.
    fn make_folder(&self, parent: &str, name: &str) -> Result<(), Problem>;
    /// Deletes a file, or a folder with everything in it.
    fn delete(&self, item: &RemoteItem) -> Result<(), Problem>;
    /// Renames in place.
    fn rename(&self, item: &RemoteItem, new_name: &str) -> Result<(), Problem>;
}

fn sorted(mut v: Vec<RemoteItem>) -> Vec<RemoteItem> {
    v.retain(|i| i.name != "." && i.name != ".." && !i.name.is_empty());
    v
}

// ---------------------------------------------------------------- another app's folder

/// A folder another app shares (its tree, from the shell).
pub struct TreePlace {
    tree: Arc<dyn Tree + Send + Sync>,
}

impl TreePlace {
    /// The place for a picked folder's tree.
    pub fn new(tree: Arc<dyn Tree + Send + Sync>) -> TreePlace {
        TreePlace { tree }
    }
}

fn io_words(e: &std::io::Error) -> Problem {
    match e.kind() {
        std::io::ErrorKind::NotFound => "It isn't there any more.".into(),
        std::io::ErrorKind::PermissionDenied => {
            "Files may no longer use that folder. Remove it and add it again.".into()
        }
        _ => "That didn't work. Try again.".into(),
    }
}

impl Backend for TreePlace {
    fn root(&self) -> String {
        String::new()
    }

    fn list(&self, folder: &str) -> Result<Vec<RemoteItem>, Problem> {
        let list = self.tree.list(folder).map_err(|e| io_words(&e))?;
        Ok(sorted(
            list.into_iter()
                .map(|e| RemoteItem {
                    id: r::join(folder, &e.name),
                    name: e.name,
                    folder: e.dir,
                    size: e.size,
                    modified: e.modified,
                })
                .collect(),
        ))
    }

    fn read(&self, item: &RemoteItem, out: &mut dyn Write) -> Result<u64, Problem> {
        let mut src = self.tree.read(&item.id).map_err(|e| io_words(&e))?;
        std::io::copy(&mut src, out).map_err(|e| io_words(&e))
    }

    fn write(
        &self,
        folder: &str,
        name: &str,
        _size: u64,
        input: &mut (dyn Read + Send),
    ) -> Result<(), Problem> {
        let mut dst = self
            .tree
            .write(&r::join(folder, name))
            .map_err(|e| io_words(&e))?;
        std::io::copy(input, &mut dst).map_err(|e| io_words(&e))?;
        dst.flush().map_err(|e| io_words(&e))
    }

    fn make_folder(&self, parent: &str, name: &str) -> Result<(), Problem> {
        self.tree
            .make_dir(&r::join(parent, name))
            .map_err(|e| io_words(&e))
    }

    fn delete(&self, item: &RemoteItem) -> Result<(), Problem> {
        if item.folder {
            self.tree.remove_dir(&item.id)
        } else {
            self.tree.remove(&item.id)
        }
        .map_err(|e| io_words(&e))
    }

    fn rename(&self, item: &RemoteItem, new_name: &str) -> Result<(), Problem> {
        let to = r::join(&r::parent_of(&item.id).unwrap_or_default(), new_name);
        self.tree.rename(&item.id, &to).map_err(|e| io_words(&e))
    }
}

// ---------------------------------------------------------------- FTP and FTPS

enum Ftp {
    Plain(suppaftp::FtpStream),
    Secure(suppaftp::RustlsFtpStream),
}

/// An FTP or FTPS server, one connection used a step at a time.
pub struct FtpPlace {
    ftp: Mutex<Ftp>,
    root: String,
}

fn ftp_words(e: &suppaftp::FtpError) -> Problem {
    use suppaftp::FtpError;
    match e {
        FtpError::ConnectionError(_) => {
            "The server couldn't be reached. Check the address and that you're online.".into()
        }
        FtpError::UnexpectedResponse(r) => match r.status.code() {
            530 => "The username or password wasn't accepted.".into(),
            550 => "It isn't there, or Files may not use it.".into(),
            _ => "The server said no. Try again.".into(),
        },
        FtpError::SecureError(_) => "The server's certificate couldn't be checked.".into(),
        _ => "The connection stopped part of the way. Try again.".into(),
    }
}

macro_rules! with_ftp {
    ($self:expr, $f:ident => $body:expr) => {{
        let mut g = lock(&$self.ftp);
        match &mut *g {
            Ftp::Plain($f) => $body,
            Ftp::Secure($f) => $body,
        }
    }};
}

impl FtpPlace {
    /// Connects and signs in (`secure`: FTPS, explicit, as 0.20.4 used).
    pub fn connect(
        host: &str,
        port: u16,
        user: &str,
        password: &str,
        secure: bool,
        start: &str,
    ) -> Result<FtpPlace, Problem> {
        let host = host.trim();
        if !secure && !plenty_sync::net::is_local(host) {
            return Err(
                "Plain FTP isn't encrypted, so it's only for servers on your own network. Turn on FTPS.".into(),
            );
        }
        let addr = std::net::ToSocketAddrs::to_socket_addrs(&(host, port))
            .ok()
            .and_then(|mut a| a.next())
            .ok_or_else(|| Problem::from("The server couldn't be found. Check the address."))?;
        let plain = suppaftp::FtpStream::connect_timeout(addr, Duration::from_secs(20))
            .map_err(|e| ftp_words(&e))?;
        let mut ftp = if secure {
            let mut roots = rustls::RootCertStore::empty();
            roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
            #[allow(deprecated)]
            let provider = Arc::new(rustls::crypto::ring::default_provider());
            let cfg = rustls::ClientConfig::builder_with_provider(provider)
                .with_protocol_versions(rustls::DEFAULT_VERSIONS)
                .map_err(|_| Problem::from("The encrypted connection couldn't be set up."))?
                .with_root_certificates(roots)
                .with_no_client_auth();
            let s = suppaftp::RustlsFtpStream::connect_timeout(addr, Duration::from_secs(20))
                .map_err(|e| ftp_words(&e))?;
            drop(plain);
            Ftp::Secure(
                s.into_secure(suppaftp::RustlsConnector::from(Arc::new(cfg)), host)
                    .map_err(|e| ftp_words(&e))?,
            )
        } else {
            Ftp::Plain(plain)
        };
        let user = if user.is_empty() { "anonymous" } else { user };
        match &mut ftp {
            Ftp::Plain(f) => {
                f.login(user, password).map_err(|e| ftp_words(&e))?;
                let _ = f.transfer_type(suppaftp::types::FileType::Binary);
            }
            Ftp::Secure(f) => {
                f.login(user, password).map_err(|e| ftp_words(&e))?;
                let _ = f.transfer_type(suppaftp::types::FileType::Binary);
            }
        }
        let root = if start.trim().is_empty() {
            "/".to_string()
        } else {
            start.trim().to_string()
        };
        Ok(FtpPlace {
            ftp: Mutex::new(ftp),
            root,
        })
    }
}

fn ftp_item(folder: &str, line: &str) -> Option<RemoteItem> {
    let f: suppaftp::list::File = line.parse().ok()?;
    let modified = f
        .modified()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    Some(RemoteItem {
        id: r::join(folder, f.name()),
        name: f.name().to_string(),
        folder: f.is_directory(),
        size: f.size() as u64,
        modified,
    })
}

impl Backend for FtpPlace {
    fn root(&self) -> String {
        self.root.clone()
    }

    fn list(&self, folder: &str) -> Result<Vec<RemoteItem>, Problem> {
        let lines = with_ftp!(self, f => f.list(Some(folder))).map_err(|e| ftp_words(&e))?;
        Ok(sorted(
            lines.iter().filter_map(|l| ftp_item(folder, l)).collect(),
        ))
    }

    fn read(&self, item: &RemoteItem, out: &mut dyn Write) -> Result<u64, Problem> {
        with_ftp!(self, f => f.retr(&item.id, |s| {
            std::io::copy(s, out).map_err(suppaftp::FtpError::ConnectionError)
        }))
        .map_err(|e| ftp_words(&e))
    }

    fn write(
        &self,
        folder: &str,
        name: &str,
        _size: u64,
        input: &mut (dyn Read + Send),
    ) -> Result<(), Problem> {
        let path = r::join(folder, name);
        with_ftp!(self, f => f.put_file(&path, &mut &mut *input))
            .map(|_| ())
            .map_err(|e| ftp_words(&e))
    }

    fn make_folder(&self, parent: &str, name: &str) -> Result<(), Problem> {
        let path = r::join(parent, name);
        with_ftp!(self, f => f.mkdir(&path)).map_err(|e| ftp_words(&e))
    }

    fn delete(&self, item: &RemoteItem) -> Result<(), Problem> {
        if item.folder {
            for inside in self.list(&item.id)? {
                self.delete(&inside)?;
            }
            with_ftp!(self, f => f.rmdir(&item.id)).map_err(|e| ftp_words(&e))
        } else {
            with_ftp!(self, f => f.rm(&item.id)).map_err(|e| ftp_words(&e))
        }
    }

    fn rename(&self, item: &RemoteItem, new_name: &str) -> Result<(), Problem> {
        let to = r::join(&r::parent_of(&item.id).unwrap_or_default(), new_name);
        with_ftp!(self, f => f.rename(&item.id, &to)).map_err(|e| ftp_words(&e))
    }
}

// ---------------------------------------------------------------- SFTP

struct KeyCheck {
    known: Option<String>,
    seen: Arc<Mutex<Option<String>>>,
}

impl russh::client::Handler for KeyCheck {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        key: &russh::keys::PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fp = java_fingerprint(&key.public_key());
        let ok = self.known.as_deref() == Some(fp.as_str());
        *lock(&self.seen) = Some(fp);
        Ok(ok)
    }
}

/// The key's fingerprint as 0.20.4 showed and kept it (over Java's encoding of the key), so the servers it
/// trusted are still trusted; the usual OpenSSH fingerprint for a kind Java didn't know.
fn java_fingerprint(key: &russh::keys::PublicKey) -> String {
    use files::misc::SshKey;
    use russh::keys::ssh_key::public::KeyData;
    let spki = match key.key_data() {
        KeyData::Ed25519(k) => Some(SshKey::Ed25519(&k.0).spki()),
        KeyData::Ecdsa(k) => {
            let bits = match k.curve() {
                russh::keys::EcdsaCurve::NistP384 => 384,
                russh::keys::EcdsaCurve::NistP521 => 521,
                _ => 256,
            };
            Some(SshKey::Ecdsa(bits, k.as_sec1_bytes()).spki())
        }
        KeyData::Rsa(k) => Some(
            SshKey::Rsa {
                n: k.n().as_bytes(),
                e: k.e().as_bytes(),
            }
            .spki(),
        ),
        _ => None,
    };
    match spki {
        Some(b) => files::misc::fingerprint(&b),
        None => key.fingerprint(russh::keys::HashAlg::Sha256).to_string(),
    }
}

/// An SFTP server: its connection, kept open while it's browsed.
pub struct SftpPlace {
    rt: tokio::runtime::Runtime,
    sftp: russh_sftp::client::SftpSession,
    _ssh: russh::client::Handle<KeyCheck>,
    root: String,
}

fn sftp_words(e: &russh_sftp::client::error::Error) -> Problem {
    let s = e.to_string().to_lowercase();
    if s.contains("no such file") {
        "It isn't there any more.".into()
    } else if s.contains("permission") {
        "The server didn't allow that.".into()
    } else {
        "The connection stopped part of the way. Try again.".into()
    }
}

impl SftpPlace {
    /// Connects, checks the server's key against `known` (the fingerprint trusted before) and signs in.
    pub fn connect(
        host: &str,
        port: u16,
        user: &str,
        password: &str,
        start: &str,
        known: Option<String>,
    ) -> Result<SftpPlace, Problem> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| Problem::from("The connection couldn't be started."))?;
        let seen = Arc::new(Mutex::new(None));
        let had = known.clone();
        let handler = KeyCheck {
            known,
            seen: seen.clone(),
        };
        let config = Arc::new(russh::client::Config {
            inactivity_timeout: Some(Duration::from_secs(300)),
            ..Default::default()
        });
        let host = host.trim().to_string();
        let got = rt.block_on(async {
            let connect = russh::client::connect(config, (host.as_str(), port), handler);
            tokio::time::timeout(Duration::from_secs(20), connect).await
        });
        let mut ssh = match got {
            Ok(Ok(h)) => h,
            Ok(Err(_)) => {
                let fp = lock(&seen).clone();
                return Err(match (fp, had) {
                    (Some(fp), Some(_)) => format!("{CHANGED_KEY}{fp}"),
                    (Some(fp), None) => format!("{NEW_KEY}{fp}"),
                    (None, _) => "The server didn't answer on that port.".into(),
                });
            }
            Err(_) => return Err("The server didn't answer in time.".into()),
        };
        let signed = rt
            .block_on(ssh.authenticate_password(user, password))
            .map(|a| a.success())
            .unwrap_or(false);
        if !signed {
            return Err("The username or password wasn't accepted.".into());
        }
        let sftp = rt
            .block_on(async {
                let ch = ssh.channel_open_session().await.ok()?;
                ch.request_subsystem(true, "sftp").await.ok()?;
                russh_sftp::client::SftpSession::new(ch.into_stream())
                    .await
                    .ok()
            })
            .ok_or_else(|| Problem::from("The server doesn't offer SFTP."))?;
        sftp.set_timeout(60);
        let start = if start.trim().is_empty() {
            "."
        } else {
            start.trim()
        };
        let root = rt
            .block_on(sftp.canonicalize(start))
            .map(|p| p.to_string())
            .unwrap_or_else(|_| start.to_string());
        Ok(SftpPlace {
            rt,
            sftp,
            _ssh: ssh,
            root,
        })
    }
}

impl Backend for SftpPlace {
    fn root(&self) -> String {
        self.root.clone()
    }

    fn list(&self, folder: &str) -> Result<Vec<RemoteItem>, Problem> {
        let dir = self
            .rt
            .block_on(self.sftp.read_dir(folder))
            .map_err(|e| sftp_words(&e))?;
        Ok(sorted(
            dir.map(|e| {
                let name = e.file_name().to_string();
                let m = e.metadata();
                RemoteItem {
                    id: r::join(folder, &name),
                    name,
                    folder: e.file_type().is_dir(),
                    size: m.size.unwrap_or(0),
                    modified: i64::from(m.mtime.unwrap_or(0)) * 1000,
                }
            })
            .collect(),
        ))
    }

    fn read(&self, item: &RemoteItem, out: &mut dyn Write) -> Result<u64, Problem> {
        use tokio::io::AsyncReadExt;
        self.rt.block_on(async {
            let mut f = self
                .sftp
                .open(item.id.as_str())
                .await
                .map_err(|e| sftp_words(&e))?;
            let mut buf = vec![0u8; 256 * 1024];
            let mut done = 0u64;
            loop {
                let n = f.read(&mut buf).await.map_err(|_| {
                    Problem::from("The connection stopped part of the way. Try again.")
                })?;
                if n == 0 {
                    return Ok(done);
                }
                out.write_all(buf.get(..n).unwrap_or(&[]))
                    .map_err(|_| Problem::from("It couldn't be saved on this phone."))?;
                done += n as u64;
            }
        })
    }

    fn write(
        &self,
        folder: &str,
        name: &str,
        _size: u64,
        input: &mut (dyn Read + Send),
    ) -> Result<(), Problem> {
        use tokio::io::AsyncWriteExt;
        let path = r::join(folder, name);
        self.rt.block_on(async {
            let mut f = self
                .sftp
                .create(path.as_str())
                .await
                .map_err(|e| sftp_words(&e))?;
            let mut buf = vec![0u8; 256 * 1024];
            loop {
                let n = input
                    .read(&mut buf)
                    .map_err(|_| Problem::from("It couldn't be read on this phone."))?;
                if n == 0 {
                    break;
                }
                f.write_all(buf.get(..n).unwrap_or(&[]))
                    .await
                    .map_err(|_| {
                        Problem::from("The connection stopped part of the way. Try again.")
                    })?;
            }
            f.shutdown()
                .await
                .map_err(|_| Problem::from("The connection stopped part of the way. Try again."))
        })
    }

    fn make_folder(&self, parent: &str, name: &str) -> Result<(), Problem> {
        let path = r::join(parent, name);
        self.rt
            .block_on(self.sftp.create_dir(path))
            .map_err(|e| sftp_words(&e))
    }

    fn delete(&self, item: &RemoteItem) -> Result<(), Problem> {
        if item.folder {
            for inside in self.list(&item.id)? {
                self.delete(&inside)?;
            }
            self.rt
                .block_on(self.sftp.remove_dir(item.id.as_str()))
                .map_err(|e| sftp_words(&e))
        } else {
            self.rt
                .block_on(self.sftp.remove_file(item.id.as_str()))
                .map_err(|e| sftp_words(&e))
        }
    }

    fn rename(&self, item: &RemoteItem, new_name: &str) -> Result<(), Problem> {
        let to = r::join(&r::parent_of(&item.id).unwrap_or_default(), new_name);
        self.rt
            .block_on(self.sftp.rename(item.id.as_str(), to.as_str()))
            .map_err(|e| sftp_words(&e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plenty_store::tree::Entry;
    use std::collections::BTreeMap;
    use std::io;

    /// A folder in memory, as a picked folder behaves.
    #[derive(Default)]
    struct Memory(Mutex<BTreeMap<String, Option<Vec<u8>>>>);

    struct Saving<'a>(&'a Memory, String, Vec<u8>);
    impl Write for Saving<'_> {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            self.2.extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            lock(&self.0 .0).insert(self.1.clone(), Some(self.2.clone()));
            Ok(())
        }
    }

    impl Tree for Memory {
        fn list(&self, dir: &str) -> io::Result<Vec<Entry>> {
            let prefix = if dir.is_empty() {
                String::new()
            } else {
                format!("{dir}/")
            };
            Ok(lock(&self.0)
                .iter()
                .filter_map(|(k, v)| {
                    let rest = k.strip_prefix(&prefix)?;
                    (!rest.contains('/')).then(|| Entry {
                        name: rest.to_string(),
                        dir: v.is_none(),
                        size: v.as_ref().map_or(0, |b| b.len() as u64),
                        modified: 0,
                    })
                })
                .collect())
        }
        fn info(&self, path: &str) -> Option<Entry> {
            lock(&self.0).get(path).map(|v| Entry {
                name: r::name_of(path),
                dir: v.is_none(),
                size: 0,
                modified: 0,
            })
        }
        fn read(&self, path: &str) -> io::Result<Box<dyn Read + '_>> {
            match lock(&self.0).get(path) {
                Some(Some(b)) => Ok(Box::new(io::Cursor::new(b.clone()))),
                _ => Err(io::ErrorKind::NotFound.into()),
            }
        }
        fn write(&self, path: &str) -> io::Result<Box<dyn Write + '_>> {
            Ok(Box::new(Saving(self, path.to_string(), Vec::new())))
        }
        fn remove(&self, path: &str) -> io::Result<()> {
            lock(&self.0).remove(path);
            Ok(())
        }
        fn remove_dir(&self, path: &str) -> io::Result<()> {
            lock(&self.0).retain(|k, _| k != path && !k.starts_with(&format!("{path}/")));
            Ok(())
        }
        fn make_dir(&self, path: &str) -> io::Result<()> {
            lock(&self.0).insert(path.to_string(), None);
            Ok(())
        }
        fn rename(&self, from: &str, to: &str) -> io::Result<()> {
            let mut m = lock(&self.0);
            let v = m.remove(from).ok_or(io::ErrorKind::NotFound)?;
            m.insert(to.to_string(), v);
            Ok(())
        }
    }

    #[test]
    fn another_apps_folder() {
        let p = TreePlace::new(Arc::new(Memory::default()));
        assert_eq!(p.root(), "");
        p.make_folder("", "Trip").unwrap();
        p.write("Trip", "a.txt", 5, &mut io::Cursor::new(b"hello".to_vec()))
            .unwrap();
        let top = p.list("").unwrap();
        assert_eq!((top[0].name.as_str(), top[0].folder), ("Trip", true));
        let inside = p.list("Trip").unwrap();
        assert_eq!(inside[0].id, "Trip/a.txt");
        let mut got = Vec::new();
        assert_eq!(p.read(&inside[0], &mut got).unwrap(), 5);
        assert_eq!(got, b"hello");
        p.rename(&inside[0], "b.txt").unwrap();
        assert_eq!(p.list("Trip").unwrap()[0].id, "Trip/b.txt");
        p.delete(&top[0]).unwrap();
        assert!(p.list("").unwrap().is_empty());
    }

    #[test]
    fn ftp_lines_and_plain_ftp_only_at_home() {
        let i = ftp_item("/pub", "-rw-r--r-- 1 sam sam 1024 Dec 16 09:30 notes.txt").unwrap();
        assert_eq!(
            (i.id.as_str(), i.size, i.folder),
            ("/pub/notes.txt", 1024, false)
        );
        let d = ftp_item("/", "drwxr-xr-x 2 sam sam 4096 Dec 16 09:30 Photos").unwrap();
        assert_eq!((d.id.as_str(), d.folder), ("/Photos", true));
        let far = FtpPlace::connect("example.com", 21, "", "", false, "");
        assert!(far.err().unwrap().contains("FTPS"));
    }
}
