//! Zip and Unzip, and looking inside other archives (0.20.4's `ArchiveActivity`, `DecompressActivity` and
//! `CompressAsDialog`): what's inside a zip (locked ones too), 7z, tar, tar.gz, tar.bz2, tar.xz and tar.zst (and a
//! lone .gz, .bz2, .xz or .zst); taking one file or everything out, carefully (nothing written outside the new folder
//! — the engine's `archive::target` — links inside never followed, stopping before the phone runs out of space); and
//! making a zip, locked with a password (AES-256) when one is given. RAR, ISO and CAB aren't read here: they open in
//! another app.

use std::fs::File;
use std::io::{BufReader, Read, Seek, Write};
use std::path::{Path, PathBuf};

use files::archive::target;

/// The most entries listed from one archive.
pub const MAX_ENTRIES: usize = 100_000;

/// One entry inside an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its path inside ("Photos/a.jpg"), `/` between folders, no `/` at the end.
    pub path: String,
    /// Its size taken out.
    pub size: u64,
    /// A folder.
    pub dir: bool,
    /// Locked with a password.
    pub locked: bool,
}

/// The kinds read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A zip (and .jar, .apk's cousins aren't offered).
    Zip,
    /// 7z.
    SevenZ,
    /// A tar, plain or squeezed (gz, bz2, xz, zst).
    Tar(Squeeze),
    /// One squeezed file.
    Single(Squeeze),
}

/// How a tar or a lone file is squeezed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Squeeze {
    /// Not at all.
    None,
    /// gzip.
    Gz,
    /// bzip2.
    Bz2,
    /// xz.
    Xz,
    /// Zstandard.
    Zst,
}

/// Why it didn't work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Not one this reads (RAR, ISO…).
    NotThisKind,
    /// Damaged, or not what it says.
    Damaged,
    /// Locked: a password is needed (or the one given is wrong).
    Password,
    /// Not enough room on the phone.
    NoRoom,
    /// Stopped.
    Stopped,
    /// Couldn't read or write a file.
    Io,
}

impl Problem {
    /// In plain words.
    pub fn words(&self) -> &'static str {
        match self {
            Problem::NotThisKind => "Plenty Files can't look inside this kind of archive.",
            Problem::Damaged => "This archive couldn't be read. It may be damaged.",
            Problem::Password => "That password isn't right.",
            Problem::NoRoom => "There isn't enough room on the phone for that.",
            Problem::Stopped => "Stopped.",
            Problem::Io => "The files couldn't be written there.",
        }
    }
}

impl From<std::io::Error> for Problem {
    fn from(e: std::io::Error) -> Self {
        if e.raw_os_error() == Some(28) {
            Problem::NoRoom
        } else {
            Problem::Io
        }
    }
}

/// What a file is, by its name.
pub fn kind(name: &str) -> Option<Kind> {
    let n = name.to_ascii_lowercase();
    let tar = |s| Some(Kind::Tar(s));
    if n.ends_with(".zip") {
        Some(Kind::Zip)
    } else if n.ends_with(".7z") {
        Some(Kind::SevenZ)
    } else if n.ends_with(".tar") {
        tar(Squeeze::None)
    } else if n.ends_with(".tar.gz") || n.ends_with(".tgz") {
        tar(Squeeze::Gz)
    } else if n.ends_with(".tar.bz2") || n.ends_with(".tbz2") || n.ends_with(".tbz") {
        tar(Squeeze::Bz2)
    } else if n.ends_with(".tar.xz") || n.ends_with(".txz") {
        tar(Squeeze::Xz)
    } else if n.ends_with(".tar.zst") || n.ends_with(".tzst") {
        tar(Squeeze::Zst)
    } else if n.ends_with(".gz") {
        Some(Kind::Single(Squeeze::Gz))
    } else if n.ends_with(".bz2") {
        Some(Kind::Single(Squeeze::Bz2))
    } else if n.ends_with(".xz") {
        Some(Kind::Single(Squeeze::Xz))
    } else if n.ends_with(".zst") {
        Some(Kind::Single(Squeeze::Zst))
    } else {
        None
    }
}

/// The name of a lone squeezed file taken out ("notes.txt.gz" → "notes.txt").
pub fn single_name(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem.to_string(),
        _ => format!("{name}.out"),
    }
}

/// The folder everything is taken out into: beside the archive, named after it, a free name.
pub fn out_folder(archive: &Path) -> PathBuf {
    let name = archive
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut stem = name.clone();
    for e in [
        ".tar.gz", ".tar.bz2", ".tar.xz", ".tar.zst", ".zip", ".7z", ".tar", ".tgz", ".tbz2",
        ".txz", ".tzst",
    ] {
        if stem.to_ascii_lowercase().ends_with(e) {
            stem.truncate(stem.len() - e.len());
            break;
        }
    }
    if stem.is_empty() {
        stem = "Archive".into();
    }
    let dir = archive.parent().unwrap_or(Path::new("/"));
    free_path(dir, &stem)
}

/// A name not yet taken in `dir`: "name", "name (1)", "name (2)"…
pub fn free_path(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (1..10_000)
        .map(|i| dir.join(format!("{stem} ({i}){ext}")))
        .find(|p| !p.exists())
        .unwrap_or(first)
}

fn squeezed(s: Squeeze, f: File, scratch: &Path) -> Result<Box<dyn Read>, Problem> {
    Ok(match s {
        Squeeze::None => Box::new(BufReader::new(f)),
        Squeeze::Gz => Box::new(flate2::read::MultiGzDecoder::new(BufReader::new(f))),
        Squeeze::Bz2 => Box::new(bzip2::read::MultiBzDecoder::new(BufReader::new(f))),
        Squeeze::Zst => Box::new(
            ruzstd::decoding::StreamingDecoder::new(BufReader::new(f))
                .map_err(|_| Problem::Damaged)?,
        ),
        Squeeze::Xz => {
            // xz is read whole into a file in the scratch folder first (lzma-rs has no xz stream reader)
            let tmp = scratch.join(format!("xz-{}", std::process::id()));
            {
                let mut out = std::io::BufWriter::new(File::create(&tmp)?);
                lzma_rs::xz_decompress(&mut BufReader::new(f), &mut out)
                    .map_err(|_| Problem::Damaged)?;
                out.flush()?;
            }
            let opened = File::open(&tmp)?;
            let _ = std::fs::remove_file(&tmp);
            Box::new(BufReader::new(opened))
        }
    })
}

fn clean_path(p: &str) -> String {
    p.replace('\\', "/").trim_matches('/').to_string()
}

/// What's inside. `scratch`: a folder for working files (the app's cache).
pub fn list(path: &Path, password: Option<&str>, scratch: &Path) -> Result<Vec<Entry>, Problem> {
    let name = path.to_string_lossy();
    let k = kind(&name).ok_or(Problem::NotThisKind)?;
    let f = File::open(path)?;
    let mut out = Vec::new();
    match k {
        Kind::Zip => {
            let z = zip::ZipArchive::new(BufReader::new(f)).map_err(|_| Problem::Damaged)?;
            let mut z = z;
            for i in 0..z.len().min(MAX_ENTRIES) {
                let e = z.by_index_raw(i).map_err(|_| Problem::Damaged)?;
                out.push(Entry {
                    path: clean_path(&e.name().map_err(|_| Problem::Damaged)?),
                    size: e.size(),
                    dir: e.is_dir(),
                    locked: e.encrypted(),
                });
            }
            let _ = password;
        }
        Kind::SevenZ => {
            let pw =
                password.map_or_else(sevenz_rust2::Password::empty, sevenz_rust2::Password::new);
            let r = sevenz_rust2::ArchiveReader::new(f, pw).map_err(seven_problem)?;
            for e in r.archive().files.iter().take(MAX_ENTRIES) {
                out.push(Entry {
                    path: clean_path(e.name()),
                    size: e.size(),
                    dir: e.is_directory(),
                    locked: false,
                });
            }
        }
        Kind::Tar(s) => {
            let mut t = tar::Archive::new(squeezed(s, f, scratch)?);
            for e in t.entries().map_err(|_| Problem::Damaged)? {
                let e = e.map_err(|_| Problem::Damaged)?;
                let ty = e.header().entry_type();
                if !(ty.is_file() || ty.is_dir()) {
                    continue;
                }
                let p = e.path().map_err(|_| Problem::Damaged)?;
                out.push(Entry {
                    path: clean_path(&p.to_string_lossy()),
                    size: e.size(),
                    dir: ty.is_dir(),
                    locked: false,
                });
                if out.len() >= MAX_ENTRIES {
                    break;
                }
            }
        }
        Kind::Single(_) => {
            let n = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            out.push(Entry {
                path: single_name(&n),
                size: 0,
                dir: false,
                locked: false,
            });
        }
    }
    out.retain(|e| !e.path.is_empty());
    Ok(out)
}

fn seven_problem(e: sevenz_rust2::Error) -> Problem {
    match e {
        sevenz_rust2::Error::PasswordRequired | sevenz_rust2::Error::MaybeBadPassword(_) => {
            Problem::Password
        }
        _ => Problem::Damaged,
    }
}

/// Copies `from` into a new file at `to`, a piece at a time, telling `step` the bytes so far (false: stop).
fn copy_out(
    from: &mut dyn Read,
    to: &Path,
    done: &mut u64,
    step: &mut dyn FnMut(u64) -> bool,
) -> Result<(), Problem> {
    if let Some(p) = to.parent() {
        std::fs::create_dir_all(p)?;
    }
    let mut out = File::create(to)?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = match from.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == std::io::ErrorKind::InvalidData => {
                drop(out);
                let _ = std::fs::remove_file(to);
                return Err(Problem::Damaged);
            }
            Err(e) => return Err(e.into()),
        };
        if let Err(e) = out.write_all(buf.get(..n).unwrap_or(&[])) {
            drop(out);
            let _ = std::fs::remove_file(to);
            return Err(e.into());
        }
        *done += n as u64;
        if !step(*done) {
            drop(out);
            let _ = std::fs::remove_file(to);
            return Err(Problem::Stopped);
        }
    }
    Ok(())
}

fn zip_problem(e: zip::result::ZipError) -> Problem {
    match e {
        zip::result::ZipError::InvalidPassword => Problem::Password,
        zip::result::ZipError::UnsupportedArchive(m) if m.contains("assword") => Problem::Password,
        _ => Problem::Damaged,
    }
}

/// Takes out everything (or only `only`, one entry's path) into `dest`; how many files. Free space is checked
/// first against `free` (bytes free on that drive, None: not checked).
pub fn extract(
    path: &Path,
    dest: &Path,
    only: Option<&str>,
    password: Option<&str>,
    scratch: &Path,
    free: Option<u64>,
    step: &mut dyn FnMut(u64) -> bool,
) -> Result<usize, Problem> {
    let name = path.to_string_lossy().into_owned();
    let k = kind(&name).ok_or(Problem::NotThisKind)?;
    if let Some(free) = free {
        let need: u64 = list(path, password, scratch)
            .map(|l| {
                l.iter()
                    .filter(|e| only.is_none_or(|o| e.path == o))
                    .map(|e| e.size)
                    .sum()
            })
            .unwrap_or(0);
        if need > free {
            return Err(Problem::NoRoom);
        }
    }
    std::fs::create_dir_all(dest)?;
    let wanted = |p: &str| only.is_none_or(|o| clean_path(p) == o);
    let mut done = 0u64;
    let mut count = 0usize;
    let f = File::open(path)?;
    match k {
        Kind::Zip => {
            let mut z = zip::ZipArchive::new(BufReader::new(f)).map_err(|_| Problem::Damaged)?;
            for i in 0..z.len().min(MAX_ENTRIES) {
                let (ename, dir, link, locked) = {
                    let e = z.by_index_raw(i).map_err(|_| Problem::Damaged)?;
                    (
                        e.name().map_err(|_| Problem::Damaged)?.into_owned(),
                        e.is_dir(),
                        e.is_symlink(),
                        e.encrypted(),
                    )
                };
                if link || !wanted(&ename) {
                    continue;
                }
                let Some(to) = target(dest, &ename) else {
                    continue;
                };
                if dir {
                    std::fs::create_dir_all(&to)?;
                    continue;
                }
                let mut e = if locked {
                    let pw = password.ok_or(Problem::Password)?;
                    z.by_index_decrypt(i, pw.as_bytes()).map_err(zip_problem)?
                } else {
                    z.by_index(i).map_err(zip_problem)?
                };
                match copy_out(&mut e, &to, &mut done, step) {
                    // a wrong password shows as damaged data with zip's old locking
                    Err(Problem::Damaged) if locked => return Err(Problem::Password),
                    r => r?,
                }
                count += 1;
            }
        }
        Kind::SevenZ => {
            let pw =
                password.map_or_else(sevenz_rust2::Password::empty, sevenz_rust2::Password::new);
            let mut r = sevenz_rust2::ArchiveReader::new(f, pw).map_err(seven_problem)?;
            let mut failed: Option<Problem> = None;
            r.for_each_entries(|e, rd| {
                if e.is_anti_item() || !wanted(e.name()) {
                    return Ok(true);
                }
                let Some(to) = target(dest, e.name()) else {
                    return Ok(true);
                };
                if e.is_directory() {
                    if let Err(x) = std::fs::create_dir_all(&to) {
                        failed = Some(x.into());
                        return Ok(false);
                    }
                    return Ok(true);
                }
                match copy_out(rd, &to, &mut done, step) {
                    Ok(()) => {
                        count += 1;
                        Ok(true)
                    }
                    Err(p) => {
                        failed = Some(p);
                        Ok(false)
                    }
                }
            })
            .map_err(seven_problem)?;
            if let Some(p) = failed {
                return Err(p);
            }
        }
        Kind::Tar(s) => {
            let mut t = tar::Archive::new(squeezed(s, f, scratch)?);
            for e in t.entries().map_err(|_| Problem::Damaged)? {
                let mut e = e.map_err(|_| Problem::Damaged)?;
                let ty = e.header().entry_type();
                let p = e
                    .path()
                    .map_err(|_| Problem::Damaged)?
                    .to_string_lossy()
                    .into_owned();
                if !wanted(&p) {
                    continue;
                }
                let Some(to) = target(dest, &p) else {
                    continue;
                };
                if ty.is_dir() {
                    std::fs::create_dir_all(&to)?;
                } else if ty.is_file() {
                    copy_out(&mut e, &to, &mut done, step)?;
                    count += 1;
                }
            }
        }
        Kind::Single(s) => {
            let n = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let to = free_path(dest, &single_name(&n));
            copy_out(&mut squeezed(s, f, scratch)?, &to, &mut done, step)?;
            count = 1;
        }
    }
    Ok(count)
}

/// Makes a zip at `dest` of these files and folders (folders with everything in them), locked with AES-256 when
/// `password` is given. Stops (and takes the half-made zip away) when `step` says so or anything fails.
pub fn make_zip(
    sources: &[PathBuf],
    dest: &Path,
    password: Option<&str>,
    step: &mut dyn FnMut(u64) -> bool,
) -> Result<usize, Problem> {
    let r = write_zip(sources, dest, password, step);
    if r.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    r
}

fn write_zip(
    sources: &[PathBuf],
    dest: &Path,
    password: Option<&str>,
    step: &mut dyn FnMut(u64) -> bool,
) -> Result<usize, Problem> {
    use zip::write::SimpleFileOptions;
    let mut z = zip::ZipWriter::new(File::create(dest)?);
    let mut opts =
        SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let pw = password.filter(|p| !p.is_empty()).map(str::to_string);
    if let Some(p) = &pw {
        opts = opts.with_aes_encryption(zip::AesMode::Aes256, p);
    }
    let mut done = 0u64;
    let mut count = 0usize;
    let mut todo: Vec<(PathBuf, String)> = sources
        .iter()
        .filter_map(|s| Some((s.clone(), s.file_name()?.to_string_lossy().into_owned())))
        .collect();
    while let Some((path, inside)) = todo.pop() {
        if path == dest {
            continue;
        }
        let meta = std::fs::symlink_metadata(&path)?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            z.add_directory(format!("{inside}/"), opts)
                .map_err(|_| Problem::Io)?;
            for e in std::fs::read_dir(&path)?.flatten() {
                let n = e.file_name().to_string_lossy().into_owned();
                todo.push((e.path(), format!("{inside}/{n}")));
            }
            continue;
        }
        z.start_file(inside.as_str(), opts)
            .map_err(|_| Problem::Io)?;
        let mut f = File::open(&path)?;
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = f.read(&mut buf)?;
            if n == 0 {
                break;
            }
            z.write_all(buf.get(..n).unwrap_or(&[]))?;
            done += n as u64;
            if !step(done) {
                return Err(Problem::Stopped);
            }
        }
        count += 1;
    }
    let mut inner = z.finish().map_err(|_| Problem::Io)?;
    inner.flush()?;
    let _ = inner.stream_position();
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp() -> tempfile::TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn zip_both_ways_with_and_without_a_password() {
        let d = tmp();
        let src = d.path().join("Trip");
        std::fs::create_dir_all(src.join("day 1")).unwrap();
        std::fs::write(src.join("day 1/a.txt"), b"hello").unwrap();
        std::fs::write(d.path().join("b.txt"), vec![7u8; 300_000]).unwrap();
        for pw in [None, Some("pass word")] {
            let z = d.path().join(if pw.is_some() {
                "locked.zip"
            } else {
                "Trip.zip"
            });
            let n = make_zip(&[src.clone(), d.path().join("b.txt")], &z, pw, &mut |_| {
                true
            })
            .unwrap();
            assert_eq!(n, 2);
            let l = list(&z, None, d.path()).unwrap();
            let a = l.iter().find(|e| e.path == "Trip/day 1/a.txt").unwrap();
            assert_eq!(a.size, 5);
            assert_eq!(a.locked, pw.is_some());
            let out = out_folder(&z);
            if pw.is_some() {
                assert_eq!(
                    extract(&z, &out, None, None, d.path(), None, &mut |_| true),
                    Err(Problem::Password)
                );
                assert_eq!(
                    extract(&z, &out, None, Some("wrong"), d.path(), None, &mut |_| true),
                    Err(Problem::Password)
                );
            }
            let n = extract(&z, &out, None, pw, d.path(), Some(u64::MAX), &mut |_| true).unwrap();
            assert_eq!(n, 2);
            assert_eq!(
                std::fs::read(out.join("Trip/day 1/a.txt")).unwrap(),
                b"hello"
            );
            assert_eq!(std::fs::read(out.join("b.txt")).unwrap().len(), 300_000);
            assert_eq!(
                extract(&z, &out, None, pw, d.path(), Some(10), &mut |_| true),
                Err(Problem::NoRoom)
            );
        }
        assert_eq!(
            out_folder(&d.path().join("Trip.zip")),
            d.path().join("Trip (2)")
        );
        let stopped = make_zip(
            &[d.path().join("b.txt")],
            &d.path().join("s.zip"),
            None,
            &mut |_| false,
        );
        assert_eq!(stopped, Err(Problem::Stopped));
        assert!(!d.path().join("s.zip").exists());
    }

    #[test]
    fn no_zip_slip_and_tar_kinds() {
        let d = tmp();
        // a zip with a "../" entry: left out
        let z = d.path().join("bad.zip");
        {
            let mut w = zip::ZipWriter::new(File::create(&z).unwrap());
            let o = zip::write::SimpleFileOptions::default();
            w.start_file("../escape.txt", o).unwrap();
            w.write_all(b"x").unwrap();
            w.start_file("ok.txt", o).unwrap();
            w.write_all(b"y").unwrap();
            w.finish().unwrap();
        }
        let out = d.path().join("out");
        assert_eq!(
            extract(&z, &out, None, None, d.path(), None, &mut |_| true),
            Ok(1)
        );
        assert!(!d.path().join("escape.txt").exists());
        // tar.gz
        let tgz = d.path().join("t.tar.gz");
        {
            let gz = flate2::write::GzEncoder::new(
                File::create(&tgz).unwrap(),
                flate2::Compression::fast(),
            );
            let mut b = tar::Builder::new(gz);
            let mut h = tar::Header::new_gnu();
            h.set_size(3);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, "docs/n.txt", &b"abc"[..]).unwrap();
            b.into_inner().unwrap().finish().unwrap();
        }
        let l = list(&tgz, None, d.path()).unwrap();
        assert_eq!(
            l,
            vec![Entry {
                path: "docs/n.txt".into(),
                size: 3,
                dir: false,
                locked: false
            }]
        );
        let o2 = d.path().join("o2");
        assert_eq!(
            extract(
                &tgz,
                &o2,
                Some("docs/n.txt"),
                None,
                d.path(),
                None,
                &mut |_| true
            ),
            Ok(1)
        );
        assert_eq!(std::fs::read(o2.join("docs/n.txt")).unwrap(), b"abc");
        // a lone .gz
        let gz = d.path().join("notes.txt.gz");
        {
            let mut e = flate2::write::GzEncoder::new(
                File::create(&gz).unwrap(),
                flate2::Compression::fast(),
            );
            e.write_all(b"lone").unwrap();
            e.finish().unwrap();
        }
        assert_eq!(
            extract(
                &gz,
                &d.path().join("o3"),
                None,
                None,
                d.path(),
                None,
                &mut |_| true
            ),
            Ok(1)
        );
        assert_eq!(
            std::fs::read(d.path().join("o3/notes.txt")).unwrap(),
            b"lone"
        );
        assert_eq!(kind("a.rar"), None);
        assert_eq!(kind("A.TAR.XZ"), Some(Kind::Tar(Squeeze::Xz)));
        assert_eq!(
            list(&d.path().join("x.rar"), None, d.path()),
            Err(Problem::NotThisKind)
        );
    }
}
