//! Phones and computers nearby, the LocalSend way (0.20.4's `LocalSend` and `Nearby`; localsend.org protocol v2),
//! so Plenty Files works with the LocalSend app as well as with other Plenty Files phones. The messages are the
//! engine's (`files::localsend`); this is the rest:
//!
//! - **This phone's certificate** ([`identity`]), made the first time and kept in the app's own folder; others tell
//!   this phone apart by its SHA-256.
//! - **The encrypted server** ([`Nearby::start_server`]): HTTPS (rustls) on LocalSend's port (or the next two).
//!   It answers `info` and `register` while this phone is visible, and takes files only while Receive is open
//!   ([`Nearby::set_listener`]), each sender asked about first, one question at a time, each file checked against
//!   the size and SHA-256 its sender gave.
//! - **Finding each other** ([`Nearby::discover`]): announcing this phone to LocalSend's multicast group and
//!   listening there; a phone that asks who's here is answered directly over HTTPS.
//! - **Sending** ([`Nearby::send`]): the other phone is asked first, then each file goes a piece at a time. When the
//!   other phone's fingerprint is known (from the Wi-Fi or its QR code), its certificate must match it.
//!
//! Nothing goes over the internet. The app starts all this only while the Share tab, Send or Receive shows, and stops
//! it after, as 0.20.4 did.

use std::collections::{HashMap, HashSet};
use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use files::localsend::{self as ls, Me, Offered, Peer, API};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer, ServerName, UnixTime};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// How long a phone seen on the Wi-Fi stays in the list.
pub const FRESH_MS: i64 = 5 * 60 * 1000;
/// The ports the server tries, in turn.
pub const PORTS: [u16; 3] = [ls::PORT, ls::PORT + 1, ls::PORT + 2];
const MOST_AT_ONCE: usize = 16;
const PIECE: usize = 256 * 1024;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn hex_upper(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

fn random_hex(n: usize) -> String {
    use ring::rand::SecureRandom;
    let mut b = vec![0u8; n];
    let _ = ring::rand::SystemRandom::new().fill(&mut b);
    b.iter().map(|x| format!("{x:02x}")).collect()
}

// ---------------------------------------------------------------- this phone's certificate

/// This phone's certificate and key, and the fingerprint others know it by.
#[derive(Clone)]
pub struct Identity {
    cert: Vec<u8>,
    key: Vec<u8>,
    /// The certificate's SHA-256, upper-case hex (as 0.20.4 gave it).
    pub fingerprint: String,
}

const CERT_FILE: &str = "localsend-cert.der";
const KEY_FILE: &str = "localsend-key.der";

/// This phone's certificate, kept in `dir` (the app's own folder), made the first time.
///
/// 0.20.4's own (`files/localsend.p12`) is left where it is: phones nearby simply see this phone's new fingerprint.
pub fn identity(dir: &Path) -> Result<Identity, String> {
    let (cp, kp) = (dir.join(CERT_FILE), dir.join(KEY_FILE));
    if let (Ok(cert), Ok(key)) = (std::fs::read(&cp), std::fs::read(&kp)) {
        if !cert.is_empty() && !key.is_empty() {
            let fingerprint = hex_upper(&Sha256::digest(&cert));
            return Ok(Identity {
                cert,
                key,
                fingerprint,
            });
        }
    }
    let made = rcgen::generate_simple_self_signed(vec!["Plenty Files".to_string()])
        .map_err(|_| "This phone's certificate couldn't be made.".to_string())?;
    let cert = made.cert.der().to_vec();
    let key = made.signing_key.serialize_der();
    let _ = std::fs::create_dir_all(dir);
    std::fs::write(&kp, &key)
        .and_then(|_| std::fs::write(&cp, &cert))
        .map_err(|_| "This phone's certificate couldn't be kept.".to_string())?;
    let fingerprint = hex_upper(&Sha256::digest(&cert));
    Ok(Identity {
        cert,
        key,
        fingerprint,
    })
}

// ring's provider, as Plenty Core's network uses (rustls marks it old only for lacking post-quantum key exchange)
#[allow(deprecated)]
fn provider() -> Arc<rustls::crypto::CryptoProvider> {
    Arc::new(rustls::crypto::ring::default_provider())
}

fn server_config(id: &Identity) -> Result<Arc<rustls::ServerConfig>, String> {
    rustls::ServerConfig::builder_with_provider(provider())
        .with_protocol_versions(rustls::DEFAULT_VERSIONS)
        .and_then(|b| {
            b.with_no_client_auth().with_single_cert(
                vec![CertificateDer::from(id.cert.clone())],
                PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(id.key.clone())),
            )
        })
        .map(Arc::new)
        .map_err(|_| "The encrypted connection couldn't be set up.".to_string())
}

/// LocalSend's phones use their own certificates: the connection is still encrypted, and when the other phone's
/// fingerprint is known its certificate must match it, so nothing else on the Wi-Fi can pretend to be it.
#[derive(Debug)]
struct Pinned {
    expect: Option<String>,
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}

impl rustls::client::danger::ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        match &self.expect {
            Some(fp)
                if !hex_upper(&Sha256::digest(end_entity.as_ref())).eq_ignore_ascii_case(fp) =>
            {
                Err(rustls::Error::InvalidCertificate(
                    rustls::CertificateError::ApplicationVerificationFailure,
                ))
            }
            _ => Ok(rustls::client::danger::ServerCertVerified::assertion()),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

fn client_config(expect: Option<String>) -> Result<Arc<rustls::ClientConfig>, String> {
    let p = provider();
    let algorithms = p.signature_verification_algorithms;
    rustls::ClientConfig::builder_with_provider(p)
        .with_protocol_versions(rustls::DEFAULT_VERSIONS)
        .map(|b| {
            Arc::new(
                b.dangerous()
                    .with_custom_certificate_verifier(Arc::new(Pinned { expect, algorithms }))
                    .with_no_client_auth(),
            )
        })
        .map_err(|_| "The encrypted connection couldn't be set up.".to_string())
}

// ---------------------------------------------------------------- HTTP, just enough

/// A connection read a line or a body at a time.
struct Conn<S> {
    s: S,
    buf: Vec<u8>,
    at: usize,
}

impl<S: Read + Write> Conn<S> {
    fn new(s: S) -> Conn<S> {
        Conn {
            s,
            buf: Vec::new(),
            at: 0,
        }
    }

    fn fill(&mut self) -> io::Result<bool> {
        if self.at < self.buf.len() {
            return Ok(true);
        }
        let mut b = vec![0u8; 16 * 1024];
        let n = self.s.read(&mut b)?;
        b.truncate(n);
        self.buf = b;
        self.at = 0;
        Ok(n > 0)
    }

    fn byte(&mut self) -> io::Result<Option<u8>> {
        if !self.fill()? {
            return Ok(None);
        }
        let b = self.buf.get(self.at).copied();
        self.at += 1;
        Ok(b)
    }

    /// A line without its end; None at the end of the stream.
    fn line(&mut self) -> io::Result<Option<String>> {
        let mut out = Vec::new();
        loop {
            match self.byte()? {
                None if out.is_empty() => return Ok(None),
                None | Some(b'\n') => break,
                Some(b'\r') => {}
                Some(c) => out.push(c),
            }
            if out.len() > 8192 {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "line too long"));
            }
        }
        Ok(Some(String::from_utf8_lossy(&out).into_owned()))
    }

    fn read_some(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if !self.fill()? {
            return Ok(0);
        }
        let have = self.buf.get(self.at..).unwrap_or(&[]);
        let n = have.len().min(out.len());
        if let (Some(dst), Some(src)) = (out.get_mut(..n), have.get(..n)) {
            dst.copy_from_slice(src);
        }
        self.at += n;
        Ok(n)
    }

    fn headers(&mut self) -> io::Result<HashMap<String, String>> {
        let mut h = HashMap::new();
        while let Some(l) = self.line()? {
            if l.is_empty() {
                return Ok(h);
            }
            if let Some((k, v)) = l.split_once(':') {
                h.insert(k.trim().to_lowercase(), v.trim().to_string());
            }
            if h.len() > 64 {
                break;
            }
        }
        Err(io::Error::new(io::ErrorKind::InvalidData, "bad headers"))
    }
}

/// A body: so many bytes, or chunked.
enum Body {
    Length(u64),
    Chunked { left: u64, done: bool },
}

impl Body {
    fn of(h: &HashMap<String, String>) -> Body {
        if h.get("transfer-encoding")
            .is_some_and(|t| t.to_lowercase().contains("chunked"))
        {
            Body::Chunked {
                left: 0,
                done: false,
            }
        } else {
            Body::Length(
                h.get("content-length")
                    .and_then(|l| l.parse().ok())
                    .unwrap_or(0),
            )
        }
    }

    fn read<S: Read + Write>(&mut self, c: &mut Conn<S>, out: &mut [u8]) -> io::Result<usize> {
        match self {
            Body::Length(left) => {
                if *left == 0 {
                    return Ok(0);
                }
                let want = out.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
                let n = c.read_some(out.get_mut(..want).unwrap_or(&mut []))?;
                if n == 0 {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "cut short"));
                }
                *left -= n as u64;
                Ok(n)
            }
            Body::Chunked { left, done } => {
                if *done {
                    return Ok(0);
                }
                if *left == 0 {
                    let mut line = String::new();
                    while line.is_empty() {
                        line = c
                            .line()?
                            .ok_or_else(|| io::Error::from(io::ErrorKind::UnexpectedEof))?;
                        line = line.trim().to_string();
                    }
                    let size = line.split(';').next().unwrap_or("");
                    *left = u64::from_str_radix(size.trim(), 16)
                        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "bad chunk"))?;
                    if *left == 0 {
                        *done = true;
                        return Ok(0);
                    }
                }
                let want = out.len().min(usize::try_from(*left).unwrap_or(usize::MAX));
                let n = c.read_some(out.get_mut(..want).unwrap_or(&mut []))?;
                if n == 0 {
                    return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "cut short"));
                }
                *left -= n as u64;
                if *left == 0 {
                    let _ = c.line();
                }
                Ok(n)
            }
        }
    }

    fn all<S: Read + Write>(&mut self, c: &mut Conn<S>, max: usize) -> io::Result<Vec<u8>> {
        let mut out = Vec::new();
        let mut b = vec![0u8; 8192];
        loop {
            let n = self.read(c, &mut b)?;
            if n == 0 {
                return Ok(out);
            }
            out.extend_from_slice(b.get(..n).unwrap_or(&[]));
            if out.len() > max {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "too big"));
            }
        }
    }
}

fn respond<S: Write>(s: &mut S, code: u16, json: Option<&Value>) -> io::Result<()> {
    let body = json.map(|j| j.to_string()).unwrap_or_default();
    let text = match code {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        409 => "Conflict",
        422 => "Unprocessable",
        _ => "Error",
    };
    write!(
        s,
        "HTTP/1.1 {code} {text}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    s.flush()
}

// ---------------------------------------------------------------- receiving

/// Receive's screen: asked about each send, and told as files arrive. Called on the server's threads.
pub trait Receiving: Send + Sync {
    /// Whether to take these files from `sender` (waits for the person, at most about a minute).
    fn ask(&self, sender: &str, files: &[Offered]) -> bool;
    /// A file came in and was saved here.
    fn received(&self, path: &Path);
    /// A file didn't come in.
    fn failed(&self, name: &str);
}

struct Session {
    files: Vec<(Offered, String)>,
}

/// What this phone is to others, and what it does with what they send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The name others see.
    pub alias: String,
    /// The phone's maker.
    pub model: String,
    /// Phones nearby can see this phone.
    pub visible: bool,
    /// Where files received go (Download/Plenty Files unless Settings says otherwise).
    pub folder: PathBuf,
}

struct Inner {
    id: Identity,
    settings: Mutex<Settings>,
    port: Mutex<u16>,
    peers: Mutex<HashMap<String, (Peer, i64)>>,
    listener: Mutex<Option<Arc<dyn Receiving>>>,
    sessions: Mutex<HashMap<String, Session>>,
    used: Mutex<HashSet<String>>,
    asking: AtomicBool,
    open: AtomicUsize,
    server_stop: Mutex<Option<Arc<AtomicBool>>>,
    listen_stop: Mutex<Option<Arc<AtomicBool>>>,
    wifi_lock: Mutex<Option<Box<dyn Send>>>,
    changed: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
}

/// Phones nearby: this phone's server, finding others, sending to them.
#[derive(Clone)]
pub struct Nearby {
    inner: Arc<Inner>,
}

impl Nearby {
    /// Nearby for this phone.
    pub fn new(id: Identity, settings: Settings) -> Nearby {
        Nearby {
            inner: Arc::new(Inner {
                id,
                settings: Mutex::new(settings),
                port: Mutex::new(ls::PORT),
                peers: Mutex::new(HashMap::new()),
                listener: Mutex::new(None),
                sessions: Mutex::new(HashMap::new()),
                used: Mutex::new(HashSet::new()),
                asking: AtomicBool::new(false),
                open: AtomicUsize::new(0),
                server_stop: Mutex::new(None),
                listen_stop: Mutex::new(None),
                wifi_lock: Mutex::new(None),
                changed: Mutex::new(None),
            }),
        }
    }

    /// This phone's fingerprint.
    pub fn fingerprint(&self) -> String {
        self.inner.id.fingerprint.clone()
    }

    /// The settings changed (a new name, visible or not, another folder).
    pub fn set_settings(&self, s: Settings) {
        *lock(&self.inner.settings) = s;
    }

    /// Who this phone is to others now.
    pub fn me(&self) -> Me {
        let s = lock(&self.inner.settings).clone();
        Me {
            alias: s.alias,
            model: s.model,
            fingerprint: self.inner.id.fingerprint.clone(),
            port: *lock(&self.inner.port),
        }
    }

    /// The port the server listens on.
    pub fn port(&self) -> u16 {
        *lock(&self.inner.port)
    }

    /// Called whenever the phones nearby change (the Share tab redraws).
    pub fn on_change(&self, f: Option<Arc<dyn Fn() + Send + Sync>>) {
        *lock(&self.inner.changed) = f;
    }

    fn told(&self) {
        let f = lock(&self.inner.changed).clone();
        if let Some(f) = f {
            f();
        }
    }

    /// Receive is open (files may come in, each sender asked about), or closed (None: nothing comes in).
    pub fn set_listener(&self, l: Option<Arc<dyn Receiving>>) {
        *lock(&self.inner.listener) = l;
    }

    /// The phones seen in the last five minutes, by name.
    pub fn peers(&self) -> Vec<Peer> {
        let now = now_ms();
        let mut v: Vec<Peer> = lock(&self.inner.peers)
            .values()
            .filter(|(_, seen)| now - seen < FRESH_MS)
            .map(|(p, _)| p.clone())
            .collect();
        v.sort_by_key(|p| p.alias.to_lowercase());
        v
    }

    /// A phone by its fingerprint, if it's been seen.
    pub fn peer(&self, fingerprint: &str) -> Option<Peer> {
        lock(&self.inner.peers)
            .get(fingerprint)
            .map(|(p, _)| p.clone())
    }

    fn remember(&self, v: &Value, host: &str) {
        if let Some(p) = ls::read_peer(v, host, &self.inner.id.fingerprint) {
            lock(&self.inner.peers).insert(p.fingerprint.clone(), (p, now_ms()));
            self.told();
        }
    }

    /// Starts the encrypted server on the first of `ports` that's free (0: any), if it isn't running. Gives the port.
    pub fn start_server(&self, ports: &[u16]) -> Result<u16, String> {
        if lock(&self.inner.server_stop).is_some() {
            return Ok(self.port());
        }
        let config = server_config(&self.inner.id)?;
        let listener = ports
            .iter()
            .find_map(|p| TcpListener::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, *p))).ok())
            .ok_or_else(|| "Nearby couldn't start: its port is taken.".to_string())?;
        let port = listener.local_addr().map(|a| a.port()).unwrap_or(ls::PORT);
        listener
            .set_nonblocking(true)
            .map_err(|_| "Nearby couldn't start.".to_string())?;
        *lock(&self.inner.port) = port;
        let stop = Arc::new(AtomicBool::new(false));
        *lock(&self.inner.server_stop) = Some(stop.clone());
        let me = self.clone();
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((tcp, from)) => {
                        if me.inner.open.load(Ordering::Relaxed) >= MOST_AT_ONCE {
                            continue;
                        }
                        me.inner.open.fetch_add(1, Ordering::Relaxed);
                        let (me2, cfg) = (me.clone(), config.clone());
                        std::thread::spawn(move || {
                            let _ = me2.serve(tcp, from.ip(), cfg);
                            me2.inner.open.fetch_sub(1, Ordering::Relaxed);
                        });
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(120));
                    }
                    Err(_) => std::thread::sleep(Duration::from_millis(250)),
                }
            }
        });
        Ok(port)
    }

    /// Stops the server: nothing on the Wi-Fi can reach this phone any more.
    pub fn stop_server(&self) {
        if let Some(s) = lock(&self.inner.server_stop).take() {
            s.store(true, Ordering::Relaxed);
        }
        lock(&self.inner.sessions).clear();
    }

    fn serve(
        &self,
        tcp: TcpStream,
        from: IpAddr,
        config: Arc<rustls::ServerConfig>,
    ) -> io::Result<()> {
        tcp.set_nonblocking(false)?;
        tcp.set_read_timeout(Some(Duration::from_secs(60)))?;
        tcp.set_write_timeout(Some(Duration::from_secs(60)))?;
        let conn = rustls::ServerConnection::new(config).map_err(io::Error::other)?;
        let mut c = Conn::new(rustls::StreamOwned::new(conn, tcp));
        let r = self.handle(&mut c, &from.to_string());
        let _ = c.s.flush();
        c.s.conn.send_close_notify();
        let _ = c.s.flush();
        r
    }

    fn handle<S: Read + Write>(&self, c: &mut Conn<S>, from: &str) -> io::Result<()> {
        let Some(first) = c.line()? else {
            return Ok(());
        };
        let mut parts = first.split(' ');
        let (method, target) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let h = c.headers()?;
        let mut body = Body::of(&h);
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let visible = lock(&self.inner.settings).visible;
        let listening = lock(&self.inner.listener).clone();
        let route = path.strip_prefix(API).unwrap_or("");
        match (method, route) {
            ("GET", "/info") => {
                if !visible && listening.is_none() {
                    return respond(&mut c.s, 403, None);
                }
                respond(&mut c.s, 200, Some(&self.me().info(None)))
            }
            ("POST", "/register") => {
                let b = body.all(c, 64 * 1024)?;
                if let Ok(v) = serde_json::from_slice::<Value>(&b) {
                    self.remember(&v, from);
                }
                if !visible {
                    return respond(&mut c.s, 403, None);
                }
                respond(&mut c.s, 200, Some(&self.me().info(None)))
            }
            ("POST", "/prepare-upload") => {
                let Some(l) = listening else {
                    return respond(&mut c.s, 403, None);
                };
                let b = body.all(c, 1024 * 1024)?;
                let Some((sender, files)) = serde_json::from_slice::<Value>(&b)
                    .ok()
                    .and_then(|v| ls::read_prepare(&v))
                else {
                    return respond(&mut c.s, 400, None);
                };
                let files: Vec<Offered> = files
                    .into_iter()
                    .map(|mut f| {
                        f.name = plenty_crypto::parcel::safe_name(&f.name, "file");
                        f
                    })
                    .collect();
                // one question on screen at a time: anyone else sending meanwhile is told this phone is busy
                if self
                    .inner
                    .asking
                    .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
                    .is_err()
                {
                    return respond(&mut c.s, 409, None);
                }
                let yes = l.ask(&sender, &files);
                self.inner.asking.store(false, Ordering::SeqCst);
                if !yes {
                    return respond(&mut c.s, 403, None);
                }
                let session = random_hex(16);
                let tokens: Vec<(String, String)> = files
                    .iter()
                    .map(|f| (f.id.clone(), random_hex(16)))
                    .collect();
                let s = Session {
                    files: files
                        .into_iter()
                        .zip(tokens.iter().map(|(_, t)| t.clone()))
                        .collect(),
                };
                lock(&self.inner.sessions).insert(session.clone(), s);
                respond(&mut c.s, 200, Some(&ls::prepared(&session, &tokens)))
            }
            ("POST", "/upload") => {
                let Some((sid, fid, token)) = ls::read_upload_query(query) else {
                    return respond(&mut c.s, 400, None);
                };
                let (sid, fid, token) = (
                    ls::form_decode(&sid).unwrap_or_default(),
                    ls::form_decode(&fid).unwrap_or_default(),
                    ls::form_decode(&token).unwrap_or_default(),
                );
                let file = lock(&self.inner.sessions).get(&sid).and_then(|s| {
                    s.files
                        .iter()
                        .find(|(f, t)| f.id == fid && *t == token)
                        .map(|(f, _)| f.clone())
                });
                let Some(file) = file else {
                    return respond(&mut c.s, 403, None);
                };
                if !lock(&self.inner.used).insert(token) {
                    return respond(&mut c.s, 403, None);
                }
                let Some(l) = listening else {
                    return respond(&mut c.s, 403, None);
                };
                let folder = lock(&self.inner.settings).folder.clone();
                match take_file(c, &mut body, &folder, &file) {
                    Ok(Some(path)) => {
                        l.received(&path);
                        respond(&mut c.s, 200, None)
                    }
                    Ok(None) => {
                        l.failed(&file.name);
                        respond(&mut c.s, 422, None)
                    }
                    Err(_) => {
                        l.failed(&file.name);
                        respond(&mut c.s, 500, None)
                    }
                }
            }
            ("POST", "/cancel") => {
                let sid = query
                    .split('&')
                    .find_map(|p| p.strip_prefix("sessionId="))
                    .unwrap_or("");
                lock(&self.inner.sessions).remove(sid);
                respond(&mut c.s, 200, None)
            }
            _ => respond(&mut c.s, 404, None),
        }
    }

    // ------------------------------------------------------------ finding each other

    /// Starts listening for phones nearby on LocalSend's multicast group (holding `wifi_lock`, the Wi-Fi's multicast
    /// lock, while it does), and tells them this phone is here if it's visible.
    pub fn discover(&self, wifi_lock: Option<Box<dyn Send>>) {
        if lock(&self.inner.listen_stop).is_none() {
            if let Ok(sock) = multicast_socket() {
                *lock(&self.inner.wifi_lock) = wifi_lock;
                let stop = Arc::new(AtomicBool::new(false));
                *lock(&self.inner.listen_stop) = Some(stop.clone());
                let me = self.clone();
                std::thread::spawn(move || me.listen(&sock, &stop));
            }
        }
        self.announce();
    }

    /// Stops listening on the Wi-Fi, and lets the Wi-Fi's multicast lock go.
    pub fn stop_discovery(&self) {
        if let Some(s) = lock(&self.inner.listen_stop).take() {
            s.store(true, Ordering::Relaxed);
        }
        *lock(&self.inner.wifi_lock) = None;
    }

    /// Everything stops (the last screen that needed it went).
    pub fn stop(&self) {
        self.stop_discovery();
        self.stop_server();
        self.set_listener(None);
    }

    /// Tells phones nearby this one is here (only when it's visible), starting the server for their answers.
    pub fn announce(&self) {
        if !lock(&self.inner.settings).visible {
            return;
        }
        let _ = self.start_server(&PORTS);
        let msg = self.me().info(Some(true)).to_string();
        if let Ok(s) = UdpSocket::bind(SocketAddr::from((Ipv4Addr::UNSPECIFIED, 0))) {
            let to = SocketAddr::from((
                ls::GROUP
                    .parse::<Ipv4Addr>()
                    .unwrap_or(Ipv4Addr::UNSPECIFIED),
                ls::PORT,
            ));
            let _ = s.set_multicast_ttl_v4(1);
            let _ = s.send_to(msg.as_bytes(), to);
        }
    }

    fn listen(&self, sock: &UdpSocket, stop: &AtomicBool) {
        let mut buf = vec![0u8; 8192];
        while !stop.load(Ordering::Relaxed) {
            let Ok((n, from)) = sock.recv_from(&mut buf) else {
                continue;
            };
            let Ok(v) = serde_json::from_slice::<Value>(buf.get(..n).unwrap_or(&[])) else {
                continue;
            };
            let host = from.ip().to_string();
            let before = lock(&self.inner.peers).len();
            self.remember(&v, &host);
            let asked = v.get("announce").and_then(Value::as_bool).unwrap_or(false)
                || v.get("announcement")
                    .and_then(Value::as_bool)
                    .unwrap_or(false);
            // they asked who's here: answer them directly, if this phone is visible
            if asked
                && lock(&self.inner.settings).visible
                && lock(&self.inner.peers).len() >= before
            {
                if let Some(p) = ls::read_peer(&v, &host, &self.inner.id.fingerprint) {
                    let me = self.clone();
                    std::thread::spawn(move || me.register(&p));
                }
            }
        }
    }

    fn register(&self, p: &Peer) {
        let body = self.me().info(None).to_string().into_bytes();
        if let Ok((200..=299, answer)) = request(p, "POST", "/register", &body, "application/json")
        {
            if let Ok(v) = serde_json::from_slice::<Value>(&answer) {
                self.remember(&v, &p.host);
            }
        }
    }

    // ------------------------------------------------------------ sending

    /// Sends files to a phone nearby: asks them first, then sends each file. `progress` gets the file's place in
    /// the list and the bytes sent of it so far.
    pub fn send(
        &self,
        peer: &Peer,
        files: &[Outgoing],
        progress: &mut dyn FnMut(usize, u64),
    ) -> Result<(), SendProblem> {
        let offered: Vec<Offered> = files
            .iter()
            .enumerate()
            .map(|(i, f)| Offered {
                id: format!("f{i}"),
                name: f.name.clone(),
                size: f.size,
                mime: f.mime.clone(),
                sha256: None,
            })
            .collect();
        let body = ls::prepare(&self.me(), &offered).to_string().into_bytes();
        let (code, answer) = request(peer, "POST", "/prepare-upload", &body, "application/json")
            .map_err(|e| SendProblem::from_io(&e))?;
        match code {
            200 => {}
            204 => return Ok(()),
            401 => return Err(SendProblem::Pin),
            403 => return Err(SendProblem::Declined),
            409 => return Err(SendProblem::Busy),
            _ => return Err(SendProblem::Failed),
        }
        let (session, tokens) = serde_json::from_slice::<Value>(&answer)
            .ok()
            .and_then(|v| ls::read_prepared(&v))
            .ok_or(SendProblem::Failed)?;
        for (i, (f, o)) in files.iter().zip(&offered).enumerate() {
            let Some((_, token)) = tokens.iter().find(|(id, _)| *id == o.id) else {
                continue;
            };
            let path = ls::upload_path(&ls::form_encode(&session), &o.id, &ls::form_encode(token));
            let mut src = std::fs::File::open(&f.path).map_err(|_| SendProblem::Unreadable)?;
            let (code, _) = stream(
                peer,
                "POST",
                &path,
                f.size,
                "application/octet-stream",
                &mut |w| {
                    let mut buf = vec![0u8; PIECE];
                    let mut sent = 0u64;
                    let mut told = Instant::now();
                    loop {
                        let n = src.read(&mut buf)?;
                        if n == 0 || sent >= f.size {
                            break;
                        }
                        let n = n.min(usize::try_from(f.size - sent).unwrap_or(n));
                        w.write_all(buf.get(..n).unwrap_or(&[]))?;
                        sent += n as u64;
                        if told.elapsed() > Duration::from_millis(300) {
                            progress(i, sent);
                            told = Instant::now();
                        }
                    }
                    progress(i, sent);
                    Ok(())
                },
            )
            .map_err(|e| SendProblem::from_io(&e))?;
            if !(200..300).contains(&code) {
                return Err(SendProblem::Failed);
            }
        }
        Ok(())
    }

    /// The text of this phone's Receive QR code, for its Wi-Fi address (the server started for it).
    pub fn receive_code(&self, ip: &str) -> Result<String, String> {
        let port = self.start_server(&PORTS)?;
        let alias = lock(&self.inner.settings).alias.clone();
        Ok(ls::receive_code(
            ip,
            port,
            &self.inner.id.fingerprint,
            &alias,
        ))
    }
}

/// Saves an upload into `folder` under a free name: kept only when it's no bigger than its sender said and its
/// SHA-256 matches the one given. Some(path) when kept, None when it didn't check out.
fn take_file<S: Read + Write>(
    c: &mut Conn<S>,
    body: &mut Body,
    folder: &Path,
    f: &Offered,
) -> io::Result<Option<PathBuf>> {
    std::fs::create_dir_all(folder)?;
    let target = free_name(folder, &f.name);
    let part = target.with_file_name(format!(
        "{}.part",
        target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default()
    ));
    let mut out = std::fs::File::create(&part)?;
    let mut hash = Sha256::new();
    let mut done = 0u64;
    let mut buf = vec![0u8; PIECE];
    let got = loop {
        let n = match body.read(c, &mut buf) {
            Ok(n) => n,
            Err(e) => break Err(e),
        };
        if n == 0 {
            break Ok(());
        }
        // never more than the sender said it would send
        if f.size > 0 && done + n as u64 > f.size {
            break Err(io::Error::new(io::ErrorKind::InvalidData, "too large"));
        }
        let piece = buf.get(..n).unwrap_or(&[]);
        if let Err(e) = out.write_all(piece) {
            break Err(e);
        }
        hash.update(piece);
        done += n as u64;
    };
    drop(out);
    if let Err(e) = got {
        let _ = std::fs::remove_file(&part);
        return Err(e);
    }
    let sum: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let expected = f.sha256.as_deref().filter(|s| !s.is_empty());
    if expected.is_some_and(|e| !e.eq_ignore_ascii_case(&sum)) {
        let _ = std::fs::remove_file(&part);
        return Ok(None);
    }
    std::fs::rename(&part, &target)?;
    Ok(Some(target))
}

/// A free name in `folder`, as 0.20.4's Receive gave it: "trip.txt", then "trip (2).txt", "trip (3).txt"…
fn free_name(folder: &Path, name: &str) -> PathBuf {
    let first = folder.join(name);
    if !first.exists() && !folder.join(format!("{name}.part")).exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (2..10_000)
        .map(|n| folder.join(format!("{stem} ({n}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

fn multicast_socket() -> io::Result<UdpSocket> {
    use socket2::{Domain, Protocol, Socket, Type};
    let s = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    s.set_reuse_address(true)?;
    s.bind(&SocketAddr::from((Ipv4Addr::UNSPECIFIED, ls::PORT)).into())?;
    let group: Ipv4Addr = ls::GROUP
        .parse()
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    s.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED)?;
    s.set_read_timeout(Some(Duration::from_millis(500)))?;
    Ok(s.into())
}

/// A file to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outgoing {
    /// Its name.
    pub name: String,
    /// Its size.
    pub size: u64,
    /// Its type.
    pub mime: String,
    /// Where it is on the phone.
    pub path: PathBuf,
}

/// Why sending didn't work.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendProblem {
    /// They said no.
    Declined,
    /// They're answering someone else.
    Busy,
    /// They want a PIN (LocalSend's setting).
    Pin,
    /// They couldn't be reached.
    Unreachable,
    /// The phone answering isn't the one it says it is.
    NotThem,
    /// A file couldn't be read here.
    Unreadable,
    /// It stopped part of the way.
    Failed,
}

impl SendProblem {
    fn from_io(e: &io::Error) -> SendProblem {
        let s = e.to_string();
        if s.contains("ApplicationVerificationFailure") || s.contains("invalid peer certificate") {
            SendProblem::NotThem
        } else if matches!(
            e.kind(),
            io::ErrorKind::ConnectionRefused | io::ErrorKind::TimedOut | io::ErrorKind::NotFound
        ) {
            SendProblem::Unreachable
        } else {
            SendProblem::Failed
        }
    }

    /// The words's key.
    pub fn key(self) -> &'static str {
        match self {
            SendProblem::Declined => "f3_declined",
            SendProblem::Busy => "f3_busy",
            SendProblem::Pin => "f3_pin",
            SendProblem::Unreachable => "f3_unreachable",
            SendProblem::NotThem => "f3_not_them",
            SendProblem::Unreadable => "f3_unreadable",
            SendProblem::Failed => "f3_send_failed",
        }
    }
}

trait Duplex: Read + Write + Send {}
impl<T: Read + Write + Send> Duplex for T {}

fn connect(peer: &Peer) -> io::Result<Box<dyn Duplex>> {
    let addr = (peer.host.as_str(), peer.port)
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(8))?;
    tcp.set_read_timeout(Some(Duration::from_secs(60)))?;
    tcp.set_write_timeout(Some(Duration::from_secs(60)))?;
    if !peer.https {
        return Ok(Box::new(tcp));
    }
    let fp = peer.fingerprint.trim();
    let expect =
        (fp.len() == 64 && fp.chars().all(|c| c.is_ascii_hexdigit())).then(|| fp.to_string());
    let cfg = client_config(expect).map_err(io::Error::other)?;
    let name = ServerName::try_from(peer.host.clone()).map_err(io::Error::other)?;
    let conn = rustls::ClientConnection::new(cfg, name).map_err(io::Error::other)?;
    Ok(Box::new(rustls::StreamOwned::new(conn, tcp)))
}

/// One request with the body written by `write`. Gives the status and the answer's body.
fn stream(
    peer: &Peer,
    method: &str,
    path: &str,
    length: u64,
    kind: &str,
    write: &mut dyn FnMut(&mut dyn Write) -> io::Result<()>,
) -> io::Result<(u16, Vec<u8>)> {
    let mut s = connect(peer)?;
    let host = if peer.host.contains(':') {
        format!("[{}]", peer.host)
    } else {
        peer.host.clone()
    };
    write!(
        s,
        "{method} {API}{path} HTTP/1.1\r\nHost: {host}:{}\r\nContent-Type: {kind}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n",
        peer.port
    )?;
    write(&mut s)?;
    s.flush()?;
    let mut c = Conn::new(s);
    let status = c
        .line()?
        .and_then(|l| l.split(' ').nth(1).and_then(|n| n.parse().ok()))
        .unwrap_or(0);
    let h = c.headers()?;
    let mut body = if h.contains_key("content-length") || h.contains_key("transfer-encoding") {
        Body::of(&h)
    } else {
        Body::Length(0)
    };
    let answer = body.all(&mut c, 1024 * 1024).unwrap_or_default();
    Ok((status, answer))
}

fn request(
    peer: &Peer,
    method: &str,
    path: &str,
    body: &[u8],
    kind: &str,
) -> io::Result<(u16, Vec<u8>)> {
    stream(peer, method, path, body.len() as u64, kind, &mut |w| {
        w.write_all(body)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    struct Answering {
        yes: bool,
        got: mpsc::Sender<PathBuf>,
        asked: Mutex<Vec<(String, usize)>>,
    }

    impl Receiving for Answering {
        fn ask(&self, sender: &str, files: &[Offered]) -> bool {
            lock(&self.asked).push((sender.to_string(), files.len()));
            self.yes
        }
        fn received(&self, path: &Path) {
            let _ = self.got.send(path.to_path_buf());
        }
        fn failed(&self, _name: &str) {}
    }

    fn phone(name: &str, dir: &Path) -> Nearby {
        let id = identity(&dir.join("id")).unwrap();
        Nearby::new(
            id,
            Settings {
                alias: name.into(),
                model: "Google".into(),
                visible: true,
                folder: dir.join("in"),
            },
        )
    }

    fn peer_of(n: &Nearby) -> Peer {
        Peer {
            alias: n.me().alias,
            model: None,
            kind: None,
            fingerprint: n.fingerprint(),
            host: "127.0.0.1".into(),
            port: n.port(),
            https: true,
        }
    }

    #[test]
    fn the_certificate_is_kept() {
        let d = tempfile::tempdir().unwrap();
        let a = identity(d.path()).unwrap();
        let b = identity(d.path()).unwrap();
        assert_eq!(a.fingerprint, b.fingerprint);
        assert_eq!(a.fingerprint.len(), 64);
    }

    #[test]
    fn sends_to_a_phone_that_says_yes() {
        let d = tempfile::tempdir().unwrap();
        let (sam, alex) = (
            phone("Sam", &d.path().join("s")),
            phone("Alex", &d.path().join("a")),
        );
        alex.start_server(&[0]).unwrap();
        let (tx, rx) = mpsc::channel();
        let l = Arc::new(Answering {
            yes: true,
            got: tx,
            asked: Mutex::new(Vec::new()),
        });
        alex.set_listener(Some(l.clone()));
        let src = d.path().join("trip.txt");
        std::fs::write(&src, b"a day at the beach").unwrap();
        let out = Outgoing {
            name: "trip.txt".into(),
            size: 18,
            mime: "text/plain".into(),
            path: src.clone(),
        };
        let mut seen = 0;
        sam.send(&peer_of(&alex), &[out.clone(), out], &mut |_, n| seen = n)
            .unwrap();
        assert_eq!(seen, 18);
        let first = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        let second = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(std::fs::read(&first).unwrap(), b"a day at the beach");
        assert_eq!(second.file_name().unwrap(), "trip (2).txt");
        assert_eq!(lock(&l.asked).as_slice(), &[("Sam".to_string(), 2)]);
        // Sam told Alex who it was, so Alex can send back without looking
        let body = sam.me().info(None).to_string().into_bytes();
        let (code, answer) = request(
            &peer_of(&alex),
            "POST",
            "/register",
            &body,
            "application/json",
        )
        .unwrap();
        assert_eq!(code, 200);
        let v: Value = serde_json::from_slice(&answer).unwrap();
        assert_eq!(v["alias"], "Alex");
        assert_eq!(alex.peers().len(), 1);
        alex.stop();
    }

    #[test]
    fn no_and_the_wrong_phone_and_closed() {
        let d = tempfile::tempdir().unwrap();
        let (sam, alex) = (
            phone("Sam", &d.path().join("s")),
            phone("Alex", &d.path().join("a")),
        );
        alex.start_server(&[0]).unwrap();
        let src = d.path().join("a.txt");
        std::fs::write(&src, b"x").unwrap();
        let out = [Outgoing {
            name: "a.txt".into(),
            size: 1,
            mime: String::new(),
            path: src,
        }];
        // Receive isn't open: nothing comes in
        assert_eq!(
            sam.send(&peer_of(&alex), &out, &mut |_, _| {}),
            Err(SendProblem::Declined)
        );
        let (tx, _rx) = mpsc::channel();
        alex.set_listener(Some(Arc::new(Answering {
            yes: false,
            got: tx,
            asked: Mutex::new(Vec::new()),
        })));
        assert_eq!(
            sam.send(&peer_of(&alex), &out, &mut |_, _| {}),
            Err(SendProblem::Declined)
        );
        // someone pretending to be Alex
        let mut fake = peer_of(&alex);
        fake.fingerprint = "A".repeat(64);
        assert_eq!(
            sam.send(&fake, &out, &mut |_, _| {}),
            Err(SendProblem::NotThem)
        );
        alex.stop();
        std::thread::sleep(Duration::from_millis(300));
        assert!(sam.send(&peer_of(&alex), &out, &mut |_, _| {}).is_err());
    }

    #[test]
    fn the_receive_code_finds_the_phone() {
        let d = tempfile::tempdir().unwrap();
        let alex = phone("Alex", d.path());
        let code = alex.receive_code("127.0.0.1").unwrap();
        let p = ls::read_code(&code).unwrap();
        assert_eq!(
            (p.alias.as_str(), p.fingerprint.clone()),
            ("Alex", alex.fingerprint())
        );
        assert_eq!(p.port, alex.port());
        alex.stop();
    }
}
