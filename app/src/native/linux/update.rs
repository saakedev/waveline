//! Updates for the portable x86_64 archive only. Linux keeps the running program
//! mapped when its name is replaced. Nothing needs to stop or start the player.

use crate::native::newer::pause;
use flate2::bufread::GzDecoder;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs::{self, File, Metadata, Permissions};
use std::io::{self, Error, Read, Result};
use std::os::unix::fs::{FileExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};
use tempfile::NamedTempFile;

const LATEST: &str = "https://api.github.com/repos/saakedev/waveline/releases/latest";
const DOWNLOAD: &str = "https://github.com/saakedev/waveline/releases/download";
const ARCHIVE: &str = "Waveline-linux-x86_64.tar.gz";
const SUMS: &str = "SHA256SUMS";
const MARKER: &str = ".waveline-portable";
const MAX_DOWNLOAD: usize = 32 << 20;
const MAX_PROGRAM: u64 = 96 << 20;

fn require(ok: bool) -> Result<()> {
    if ok {
        Ok(())
    } else {
        Err(Error::other("unexpected Waveline release or install location"))
    }
}

#[derive(Debug)]
struct CurlUnavailable;

impl std::fmt::Display for CurlUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Automatic updates need curl at /usr/bin/curl. Install or enable curl, then choose Check now.")
    }
}

impl std::error::Error for CurlUnavailable {}

fn curl_error(error: Error) -> Error {
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied => Error::other(CurlUnavailable),
        _ => error,
    }
}

// Disable curlrc, credentials and inherited environment. No shell, API token,
// cookies or app data. Only GitHub's release CDN can receive a second request.
fn get(url: &str, limit: usize) -> Result<Vec<u8>> {
    fn request(url: &str, limit: usize) -> Result<(Vec<u8>, String)> {
        let mut curl = Command::new("/usr/bin/curl")
            .env_clear()
            .args(["-q", "-fs", "--globoff", "--proto", "=https", "--connect-timeout", "10", "--max-time", "90"])
            .args(["--user-agent", "Waveline", "--max-filesize", &limit.to_string(), "--write-out", "\n%{http_code}%{redirect_url}", "--", url])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(curl_error)?;
        let mut bytes = Vec::new();
        // Bound chunked responses too, including on older versions of curl.
        let read = curl.stdout.take().unwrap().take((limit + 8192) as u64).read_to_end(&mut bytes);
        let success = curl.wait()?.success();
        let count = read?;
        require(success && count < limit + 8192)?;
        let end = bytes.iter().rposition(|&b| b == b'\n').ok_or_else(|| Error::other("no response status"))?;
        require(end <= limit)?;
        let status = String::from_utf8(bytes.split_off(end + 1)).map_err(Error::other)?;
        bytes.truncate(end);
        Ok((bytes, status))
    }
    let (mut body, mut status) = request(url, limit)?;
    if let Some(to) = status.strip_prefix("302") {
        require(url.starts_with(DOWNLOAD) && to.starts_with("https://release-assets.githubusercontent.com/"))?;
        (body, status) = request(to, limit)?;
    }
    require(status == "200")?;
    Ok(body)
}

fn version(s: &str) -> Result<[u32; 3]> {
    let mut parts = s.split('.');
    let mut numbers = [0; 3];
    for (i, number) in numbers.iter_mut().enumerate() {
        let part = match parts.next() {
            Some(part) => part,
            None if i == 2 => break,
            None => return Err(Error::other("incomplete version")),
        };
        *number = part.parse().map_err(Error::other)?;
        require(part == number.to_string())?;
    }
    require(parts.next().is_none())?;
    Ok(numbers)
}

fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

fn download(current: &str, get: impl Fn(&str, usize) -> Result<Vec<u8>>) -> Result<Option<(String, Vec<u8>)>> {
    let release: Value = serde_json::from_slice(&get(LATEST, 1 << 20)?)?;
    require(release["draft"] == false && release["prerelease"] == false)?;
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let name = tag.strip_prefix('v').ok_or_else(|| Error::other("expected a version tag"))?;
    if version(name)? <= version(current)? {
        return Ok(None);
    }

    let assets = release["assets"].as_array().ok_or_else(|| Error::other("no release assets"))?;
    let fetch = |file: &str, limit: usize| -> Result<Vec<u8>> {
        let mut matches = assets.iter().filter(|a| a["name"] == file);
        let asset = matches.next().ok_or_else(|| Error::other("missing release asset"))?;
        let url = format!("{DOWNLOAD}/{tag}/{file}");
        let size = asset["size"].as_u64().unwrap_or(0) as usize;
        require(matches.next().is_none() && asset["browser_download_url"] == url && (1..=limit).contains(&size))?;
        let bytes = get(&url, size)?;
        require(bytes.len() == size && asset["digest"] == format!("sha256:{}", hash(&bytes)))?;
        Ok(bytes)
    };
    let sums = fetch(SUMS, 64 << 10)?;
    let sums = std::str::from_utf8(&sums).map_err(Error::other)?;
    let mut lines = sums.lines().filter(|line| line.split_ascii_whitespace().last() == Some(ARCHIVE));
    let expected = lines.next().ok_or_else(|| Error::other("missing archive checksum"))?;
    require(lines.next().is_none())?;
    let bytes = fetch(ARCHIVE, MAX_DOWNLOAD)?;
    require(expected == format!("{}  {ARCHIVE}", hash(&bytes)))?;
    Ok(Some((name.to_owned(), bytes)))
}

// Read only the short, literal names made by pack-linux.sh. Never extract to a
// path from the archive or apply its permissions. Reject links and PAX/GNU
// extension records, duplicate names, extra gzip members and trailing data.
fn stage(bytes: &[u8], name: &str, out: &File) -> Result<()> {
    let mut tar = tar::Archive::new(GzDecoder::new(bytes));
    let mut seen = HashSet::new();
    for entry in tar.entries()?.raw(true) {
        let mut entry = entry?;
        let path = entry.path_bytes().into_owned();
        require(seen.insert(path.clone()))?;
        let kind = entry.header().entry_type();
        if path == b"Waveline/" {
            require(kind.is_dir() && entry.size() == 0)?;
            continue;
        }
        require(kind.is_file())?;
        match path.as_slice() {
            b"Waveline/waveline" => {
                require((64..=MAX_PROGRAM).contains(&entry.size()) && entry.header().mode()? & 0o7100 == 0o100)?;
                require(io::copy(&mut entry, &mut &*out)? == entry.size())?;
                let mut header = [0; 64];
                out.read_exact_at(&mut header, 0)?;
                require(&header[..7] == b"\x7fELF\x02\x01\x01" && matches!(header[16], 2 | 3) && header[17..20] == [0, 62, 0])?;
            }
            b"Waveline/.waveline-portable" => {
                let [major, minor, patch] = version(name)?;
                let mut marker = String::new();
                require(entry.size() <= 64)?;
                entry.read_to_string(&mut marker)?;
                require(marker == format!("{major}.{minor}.{patch}\n"))?;
            }
            b"Waveline/waveline.png"
            | b"Waveline/Waveline.desktop"
            | b"Waveline/README.md"
            | b"Waveline/LICENSE"
            | b"Waveline/THIRD-PARTY.md"
            | b"Waveline/Mona-Sans-LICENSE.txt"
            | b"Waveline/Requirements.txt" => require(entry.size() <= 2 << 20)?,
            _ => return Err(Error::other("unknown archive member")),
        }
    }
    require(seen.contains(b"Waveline/waveline".as_slice()))?;
    if !seen.contains(b"Waveline/.waveline-portable".as_slice()) {
        return Err(Error::new(io::ErrorKind::Unsupported, "release lacks portable updates"));
    }
    // The tar reader stops at the first zero block. Drain the padding to
    // verify the gzip CRC and reject a truncated or appended archive.
    let mut gzip = tar.into_inner();
    let mut tail = Vec::new();
    (&mut gzip).take(65537).read_to_end(&mut tail)?;
    require((512..=65536).contains(&tail.len()) && tail.len().is_multiple_of(512) && tail.iter().all(|b| *b == 0) && gzip.into_inner().is_empty())
}

fn portable(exe: &Path, home: &Path) -> Result<Metadata> {
    let uid = rustix::process::geteuid().as_raw();
    require(uid != 0 && home.is_absolute() && exe.ends_with("waveline"))?;
    // Linux reports the resolved executable path even when HOME is a link.
    let home = home.canonicalize()?;
    let folder = exe.parent().unwrap();
    require(folder.starts_with(&home) && exe.canonicalize()? == exe)?;
    let owned = |path: &Path| -> Result<Metadata> {
        let m = fs::symlink_metadata(path)?;
        require(m.uid() == uid && m.mode() & 0o6022 == 0)?;
        Ok(m)
    };
    for dir in folder.ancestors().take_while(|dir| dir.starts_with(&home)) {
        let m = owned(dir)?;
        require(m.is_dir() && m.mode() & 0o100 != 0)?;
    }
    let marker = owned(&folder.join(MARKER))?;
    let program = owned(exe)?;
    require(marker.is_file() && marker.nlink() == 1 && marker.len() <= 64)?;
    require(program.is_file() && program.nlink() == 1 && program.mode() & 0o100 != 0 && program.len() <= MAX_PROGRAM)?;
    Ok(program)
}

fn update(exe: &Path, home: &Path, current: &str, get: impl Fn(&str, usize) -> Result<Vec<u8>>, enabled: &AtomicBool) -> Result<Option<String>> {
    let check = || require(enabled.load(Ordering::Acquire));
    check()?;
    let original = portable(exe, home)?;
    let folder = exe.parent().unwrap();
    let dir = File::open(folder)?;
    dir.try_lock()?;
    let same = || -> Result<()> {
        check()?;
        let now = portable(exe, home)?;
        require((now.dev(), now.ino(), now.ctime(), now.ctime_nsec()) == (original.dev(), original.ino(), original.ctime(), original.ctime_nsec()))
    };
    let Some((name, bytes)) = download(current, |url, limit| {
        check()?;
        get(url, limit)
    })?
    else {
        return Ok(None);
    };
    same()?;
    let next = NamedTempFile::new_in(folder)?;
    stage(&bytes, &name, next.as_file())?;
    let previous = folder.join("waveline.previous");
    match fs::symlink_metadata(&previous) {
        Ok(m) => require(m.is_file() && m.uid() == original.uid() && m.nlink() == 1 && m.mode() & 0o6022 == 0)?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut backup = NamedTempFile::new_in(folder)?;
    require(io::copy(&mut File::open(exe)?.take(MAX_PROGRAM + 1), &mut backup)? == original.len())?;
    for file in [&next, &backup] {
        file.as_file().set_permissions(Permissions::from_mode(original.mode() & 0o755))?;
        file.as_file().sync_all()?;
    }
    same()?;
    backup.into_temp_path().persist(&previous)?;
    dir.sync_all()?;
    same()?;
    // Close the writable descriptor before rename so a concurrent launch
    // cannot see ETXTBSY. Until this rename the original is untouched.
    next.into_temp_path().persist(exe)?;
    if let Err(error) = dir.sync_all() {
        fs::rename(previous, exe)?;
        return Err(error);
    }
    Ok(Some(name))
}

pub struct Watch {
    exe: PathBuf,
    home: PathBuf,
    next: Instant,
    failures: u32,
    worker: Option<(Arc<AtomicBool>, mpsc::Receiver<Result<Option<String>>>)>,
}

impl Watch {
    pub fn new(status: &mut String) -> Option<Self> {
        if cfg!(feature = "rehearsal") {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        let home = PathBuf::from(std::env::var_os("HOME")?);
        Self::at(exe, home, status)
    }

    fn at(exe: PathBuf, home: PathBuf, status: &mut String) -> Option<Self> {
        if portable(&exe, &home).is_err() {
            // A package installation has no marker and is updated by the package manager.
            if exe.ends_with("waveline") && fs::symlink_metadata(exe.with_file_name(MARKER)).is_ok_and(|m| m.is_file()) {
                *status = "Automatic updates are unavailable here. Unpack the full archive under your home folder. Only you should have write access to the files and folders.".into();
            }
            return None;
        }
        Some(Self { exe, home, next: Instant::now() + Duration::from_secs(20), failures: 0, worker: None })
    }

    /// Only a user click reaches here. Replacing this process releases its bus
    /// name and audio connections before the new program starts.
    pub fn restart(&self, resume: Option<(u64, f64, bool)>) -> Result<()> {
        use std::os::unix::process::CommandExt;
        let installed = portable(&self.exe, &self.home)?;
        let running = fs::metadata("/proc/self/exe")?;
        require((installed.dev(), installed.ino()) != (running.dev(), running.ino()))?;
        let mut command = Command::new(&self.exe);
        command.env_remove("WAVELINE_RESUME");
        if let Some((id, at, play)) = resume {
            command.env("WAVELINE_RESUME", format!("{id},{at},{play}"));
        }
        Err(command.exec())
    }

    // Called from the frame loop. Never wait for the network or the disk.
    pub fn poll(&mut self, on: bool, now: bool, status: &mut String, installed: &mut Option<String>) {
        if installed.is_some() {
            return;
        }
        if let Some((enabled, receiver)) = &self.worker {
            if !on {
                enabled.store(false, Ordering::Release);
                status.clear();
            }
            let result = match receiver.try_recv() {
                Ok(result) => result,
                Err(mpsc::TryRecvError::Empty) => return,
                Err(_) => Err(Error::other("update worker stopped")),
            };
            let cancelled = !enabled.load(Ordering::Acquire);
            self.worker = None;
            let previous = std::mem::take(&mut self.failures);
            *status = match result {
                Ok(Some(name)) => {
                    let text = format!("Waveline {name} is ready. Restart when you like.");
                    *installed = Some(name);
                    text
                }
                _ if cancelled => String::new(),
                Ok(None) => "Waveline is up to date.".into(),
                Err(e) if e.kind() == io::ErrorKind::Unsupported => "A newer release needs a manual download from GitHub.".into(),
                Err(e) if e.get_ref().is_some_and(|why| why.is::<CurlUnavailable>()) => e.to_string(),
                Err(_) => {
                    self.failures = previous.saturating_add(1);
                    "Couldn’t check or install the update. Waveline will try again automatically.".into()
                }
            };
            self.next = if cancelled { Instant::now() } else { Instant::now() + pause(self.failures) };
            return;
        }
        if !on {
            status.clear();
            self.failures = 0;
            self.next = Instant::now();
            return;
        }
        if !now && Instant::now() < self.next {
            return;
        }
        let (exe, home) = (self.exe.clone(), self.home.clone());
        let (send, receive) = mpsc::channel();
        let enabled = Arc::new(AtomicBool::new(true));
        let active = enabled.clone();
        self.worker = Some((enabled, receive));
        *status = "Checking GitHub for updates…".into();
        let _ = std::thread::Builder::new().name("portable update".into()).spawn(move || {
            let result = update(
                &exe,
                &home,
                env!("CARGO_PKG_VERSION"),
                |url, limit| {
                    // Another instance may already have replaced this process's executable.
                    require(std::env::current_exe()? == exe)?;
                    get(url, limit)
                },
                &active,
            );
            let _ = send.send(result);
        });
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        if let Some((enabled, _)) = &self.worker {
            enabled.store(false, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{write::GzEncoder, Compression};
    use serde_json::json;
    use std::os::unix::fs::symlink;
    use tar::EntryType;

    fn archive(extra: Option<(&str, EntryType)>, marker: bool) -> Vec<u8> {
        let mut tar = tar::Builder::new(GzEncoder::new(Vec::new(), Compression::fast()));
        let mut add = |path: &str, kind, bytes: &[u8]| {
            let mut h = tar::Header::new_gnu();
            h.set_path(path).unwrap();
            h.set_mode(0o755);
            h.set_size(bytes.len() as u64);
            h.set_entry_type(kind);
            h.set_cksum();
            tar.append(&h, bytes).unwrap();
        };
        let mut elf = [0; 4096];
        File::open("/proc/self/exe").unwrap().read_exact(&mut elf).unwrap();
        add("Waveline/waveline", EntryType::Regular, &elf);
        if marker {
            add("Waveline/.waveline-portable", EntryType::Regular, b"1.10.0\n");
        }
        if let Some((path, kind)) = extra {
            add(path, kind, b"");
        }
        tar.into_inner().unwrap().finish().unwrap()
    }

    fn fixture(bytes: &[u8], sums: &[u8]) -> impl Fn(&str, usize) -> Result<Vec<u8>> {
        let asset = |name: &str, data: &[u8]| {
            json!({"name": name, "size": data.len(), "digest": format!("sha256:{}", hash(data)),
                   "browser_download_url": format!("{DOWNLOAD}/v1.10/{name}")})
        };
        let metadata = json!({"tag_name":"v1.10","prerelease":false,"draft":false,"assets":[asset(ARCHIVE, bytes),asset(SUMS,sums)]});
        let (bytes, sums) = (bytes.to_vec(), sums.to_vec());
        move |url, limit| {
            let data = match url {
                LATEST => metadata.to_string().into_bytes(),
                url if url.ends_with(SUMS) => sums.clone(),
                url if url.ends_with(ARCHIVE) => bytes.clone(),
                _ => panic!("unexpected request"),
            };
            assert!(data.len() <= limit);
            Ok(data)
        }
    }

    #[test]
    fn only_newer_stable_numeric_tags() {
        for bad in ["1", "", "+1.2", "1.2.3.4", "1.02", "1.6-beta", "1.6/other", "1.6.", "1.4294967296"] {
            assert!(version(bad).is_err());
        }
        for (tag, draft, pre, valid) in
            [("v1.6", false, false, true), ("v1.5.9", false, false, true), ("v2.0", true, false, false), ("v2.0", false, true, false)]
        {
            let found = download("1.6.0", |url, _| {
                assert_eq!(url, LATEST);
                Ok(json!({"tag_name":tag, "draft":draft, "prerelease":pre}).to_string().into_bytes())
            });
            assert_eq!(matches!(found, Ok(None)), valid);
        }
    }

    #[test]
    fn checks_both_github_digests_and_the_manifest() {
        let bytes = archive(None, true);
        let sums = format!("{}  {ARCHIVE}\n", hash(&bytes));
        let fetch = fixture(&bytes, sums.as_bytes());
        for name in [SUMS, ARCHIVE] {
            assert!(download("1.9.9", |url, limit| {
                let mut data = fetch(url, limit)?;
                if url.ends_with(name) {
                    data[0] ^= 1;
                }
                Ok(data)
            })
            .is_err());
        }
        for invalid in [sums.repeat(2), format!("{}  {ARCHIVE}\n", hash(b"wrong"))] {
            assert!(download("1.9.9", fixture(&bytes, invalid.as_bytes())).is_err());
        }
    }

    #[test]
    fn an_archive_cannot_choose_paths_or_install_an_unmarked_build() {
        let mut truncated = archive(None, true);
        truncated.pop();
        for bytes in [
            truncated,
            archive(None, false),
            archive(Some(("Waveline/waveline", EntryType::Regular)), true),
            archive(Some(("Waveline/LICENSE", EntryType::Symlink)), true),
            archive(Some(("elsewhere", EntryType::Regular)), true),
            [archive(None, true), archive(None, true)].concat(),
        ] {
            assert!(stage(&bytes, "1.10", &tempfile::tempfile().unwrap()).is_err());
        }
        assert!(stage(&archive(None, true), "1.11", &tempfile::tempfile().unwrap()).is_err());
    }

    #[test]
    fn a_linked_home_must_still_contain_the_real_portable_install() {
        if rustix::process::geteuid().is_root() {
            return;
        }
        let root = tempfile::tempdir().unwrap();
        let home = root.path().join("home");
        let real = root.path().canonicalize().unwrap().join("user");
        let folder = real.join("player");
        fs::create_dir_all(&folder).unwrap();
        fs::set_permissions(&real, Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(&folder, Permissions::from_mode(0o700)).unwrap();
        let exe = folder.join("waveline");
        fs::write(&exe, b"original").unwrap();
        fs::set_permissions(&exe, Permissions::from_mode(0o700)).unwrap();
        fs::write(folder.join(MARKER), b"1.6.1\n").unwrap();
        fs::set_permissions(folder.join(MARKER), Permissions::from_mode(0o600)).unwrap();
        symlink(&real, &home).unwrap();

        assert!(portable(&exe, &home).is_ok());
        assert!(portable(&home.join("player/waveline"), &home).is_err());
        assert!(portable(&exe, &exe).is_err());
        fs::set_permissions(&real, Permissions::from_mode(0o777)).unwrap();
        assert!(portable(&exe, &home).is_err());
        fs::set_permissions(&real, Permissions::from_mode(0o700)).unwrap();
        fs::remove_file(&home).unwrap();
        fs::create_dir(&home).unwrap();
        assert!(portable(&exe, &home).is_err());
    }

    #[test]
    fn only_replace_the_same_owned_portable_file_and_keep_a_backup() {
        if rustix::process::geteuid().is_root() {
            return;
        }
        let home = tempfile::tempdir().unwrap();
        let folder = home.path();
        let exe = folder.join("waveline");
        let marker = folder.join(MARKER);
        let backup = folder.join("waveline.previous");
        fs::write(&exe, b"original").unwrap();
        fs::set_permissions(&exe, Permissions::from_mode(0o700)).unwrap();
        let enabled = AtomicBool::new(true);
        let refuse = || assert!(update(&exe, folder, "1.6.0", |_, _| panic!("must not ask GitHub"), &enabled).is_err());
        refuse();
        symlink(&exe, &marker).unwrap();
        refuse();
        fs::remove_file(&marker).unwrap();
        fs::write(&marker, b"").unwrap();
        fs::hard_link(&exe, &backup).unwrap();
        refuse();
        fs::remove_file(&backup).unwrap();
        let archive = archive(None, true);
        let fetch = fixture(&archive, format!("{}  {ARCHIVE}\n", hash(&archive)).as_bytes());
        let install = || update(&exe, folder, "1.6.0", &fetch, &enabled);
        symlink(&exe, &backup).unwrap();
        assert!(install().is_err());
        fs::remove_file(&backup).unwrap();
        assert!(update(
            &exe,
            folder,
            "1.6.0",
            |url, limit| {
                if url.ends_with(ARCHIVE) {
                    enabled.store(false, Ordering::Release);
                }
                fetch(url, limit)
            },
            &enabled
        )
        .is_err());
        assert!(!backup.exists());
        enabled.store(true, Ordering::Release);
        let running = File::open(&exe).unwrap();
        assert_eq!(install().unwrap().as_deref(), Some("1.10"));
        assert_eq!(fs::read(&backup).unwrap(), b"original");
        assert_ne!(running.metadata().unwrap().ino(), exe.metadata().unwrap().ino());
        assert_eq!(exe.metadata().unwrap().mode() & 0o777, 0o700);
        assert_eq!(fs::read_dir(folder).unwrap().count(), 3);
    }

    fn watch_for_test() -> Watch {
        Watch { exe: PathBuf::new(), home: PathBuf::new(), next: Instant::now(), failures: 0, worker: None }
    }

    fn finish(watch: &mut Watch, answer: Result<Option<String>>, minutes: u64) -> String {
        let (send, receive) = mpsc::channel();
        watch.worker = Some((Arc::new(AtomicBool::new(true)), receive));
        send.send(answer).unwrap();
        let (mut status, mut installed) = (String::new(), None);
        let start = Instant::now();
        watch.poll(true, false, &mut status, &mut installed);
        let wait = Duration::from_secs(minutes * 60);
        assert!(watch.next >= start + wait && watch.next <= Instant::now() + wait, "expected {minutes} minutes");
        assert!(watch.worker.is_none());
        watch.poll(true, false, &mut status, &mut installed);
        assert!(watch.worker.is_none(), "no second check before its time");
        status
    }

    #[test]
    fn offline_retries_after_five_minutes_and_resets_on_success() {
        let mut watch = watch_for_test();
        let offline = || Err(Error::from(io::ErrorKind::NetworkUnreachable));
        for minutes in [5, 10, 20, 40, 80, 160, 320, 640, 720, 720] {
            assert!(finish(&mut watch, offline(), minutes).contains("try again"));
        }
        assert!(finish(&mut watch, Ok(None), 720).contains("up to date"));
        finish(&mut watch, offline(), 5);
        watch.failures = u32::MAX;
        finish(&mut watch, offline(), 720);
        assert!(finish(&mut watch, Err(Error::from(io::ErrorKind::Unsupported)), 720).contains("manual"));
        assert_eq!(watch.failures, 0);
    }

    #[test]
    fn missing_curl_names_the_tool_only_for_a_launch_error() {
        let mut watch = watch_for_test();
        for kind in [io::ErrorKind::NotFound, io::ErrorKind::PermissionDenied] {
            let message = finish(&mut watch, Err(curl_error(Error::from(kind))), 720);
            assert!(message.contains("/usr/bin/curl") && message.contains("Check now"));
            assert!(!finish(&mut watch, Err(Error::from(kind)), 5).contains("curl"));
        }
    }

    #[test]
    fn only_a_marked_unsafe_portable_install_needs_instructions() {
        if rustix::process::geteuid().is_root() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().canonicalize().unwrap();
        let folder = home.join("player");
        fs::create_dir(&folder).unwrap();
        fs::set_permissions(&home, Permissions::from_mode(0o700)).unwrap();
        fs::set_permissions(&folder, Permissions::from_mode(0o775)).unwrap();
        let exe = folder.join("waveline");
        fs::write(&exe, b"original").unwrap();
        fs::set_permissions(&exe, Permissions::from_mode(0o700)).unwrap();
        let probe = |status: &mut String| Watch::at(exe.clone(), home.clone(), status);
        let mut status = String::new();
        assert!(probe(&mut status).is_none() && status.is_empty());
        let marker = folder.join(MARKER);
        symlink(&exe, &marker).unwrap();
        assert!(probe(&mut status).is_none() && status.is_empty());
        fs::remove_file(&marker).unwrap();
        fs::write(&marker, b"1.6.1\n").unwrap();
        fs::set_permissions(&marker, Permissions::from_mode(0o600)).unwrap();
        assert!(probe(&mut status).is_none() && status.contains("write access"));
        assert_eq!(folder.metadata().unwrap().mode() & 0o777, 0o775);
        status.clear();
        fs::set_permissions(&folder, Permissions::from_mode(0o755)).unwrap();
        let start = Instant::now();
        let watch = probe(&mut status).unwrap();
        assert!(status.is_empty());
        assert!(watch.next >= start + Duration::from_secs(20) && watch.next <= Instant::now() + Duration::from_secs(20));
        fs::set_permissions(&home, Permissions::from_mode(0o775)).unwrap();
        assert!(probe(&mut status).is_none() && status.contains("write access"));
    }

    #[test]
    fn a_manual_check_skips_the_wait_but_never_runs_when_off() {
        let mut watch = watch_for_test();
        let (mut status, mut installed) = (String::new(), None);
        watch.next = Instant::now() + Duration::from_secs(12 * 3600);
        watch.poll(false, true, &mut status, &mut installed);
        assert!(watch.worker.is_none());
        watch.next = Instant::now() + Duration::from_secs(12 * 3600);
        // The empty paths fail the location check before any network access.
        watch.poll(true, true, &mut status, &mut installed);
        assert!(watch.worker.is_some());
        let (_, receiver) = watch.worker.take().unwrap();
        assert!(receiver.recv_timeout(Duration::from_secs(3)).unwrap().is_err());
    }

    #[test]
    fn turning_off_cancels_the_worker_and_discards_late_errors() {
        let (send, receive) = mpsc::channel();
        let enabled = Arc::new(AtomicBool::new(true));
        let mut watch = Watch { exe: PathBuf::new(), home: PathBuf::new(), next: Instant::now(), failures: 3, worker: Some((enabled.clone(), receive)) };
        let (mut status, mut installed) = ("Checking".into(), None);
        watch.poll(false, false, &mut status, &mut installed);
        assert!(!enabled.load(Ordering::Acquire));
        send.send(Err(Error::other("cancelled"))).unwrap();
        watch.poll(false, false, &mut status, &mut installed);
        assert!(watch.worker.is_none() && status.is_empty() && installed.is_none());
        assert_eq!(watch.failures, 0);
        assert!(watch.next <= Instant::now());
    }
}
