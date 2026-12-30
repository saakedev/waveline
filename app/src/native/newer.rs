//! Looks now and then whether there is a newer Waveline, gets it ready and lets it move in when that is in nobody's way:
//! after Waveline was closed, before it opens, or while nobody is there. It asks the page where the releases are and sends
//! nothing but the name and version of this program.
//!
//! The file is compared with the number published beside it. That finds a broken download; that it comes from the right
//! place is what the encrypted connection to GitHub is for.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

const PAGE: &str = "https://github.com/saakedev/waveline/releases";
const FILE: &str = "Waveline-Setup.exe";
/// Lies beside the file and says that it is whole and may move in.
const PASS: &str = "ready";
/// Nobody has been there for so long, and nothing was heard: long enough to start again without being missed.
const ALONE: f64 = 300.0;
/// Not while everything else is starting, and then twice a day.
const FIRST: Duration = Duration::from_secs(20);
const AGAIN: Duration = Duration::from_secs(12 * 60 * 60);
/// Without an answer: a computer that was just switched on may not be online yet.
const SOON: Duration = Duration::from_secs(5 * 60);

/// A newer Waveline that is ready to move in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Newer {
    pub version: String,
    pub file: PathBuf,
}

/// What happens once a newer one has moved in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// Nothing: Waveline was closed and stays closed.
    Rest,
    /// It opens.
    Open,
    /// It goes on without a window, next to the clock.
    Quiet,
}

impl After {
    pub fn word(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Open => "open",
            Self::Quiet => "quiet",
        }
    }

    pub fn read(word: Option<&str>) -> Self {
        [Self::Open, Self::Quiet].into_iter().find(|after| Some(after.word()) == word).unwrap_or(Self::Rest)
    }
}

/// How things are, for finding a moment that is in nobody's way.
#[derive(Clone, Copy, Debug)]
pub struct Moment {
    /// Seconds since somebody last touched the computer.
    pub idle: f64,
    /// Seconds of silence while something is listened to, or nothing when nothing is.
    pub silent: Option<f64>,
    /// The window is closed, and Waveline goes on next to the clock.
    pub closed: bool,
    /// The window is there to be looked at, in its usual size.
    pub in_sight: bool,
    /// There are songs in the queue, a video is being made, or something else fills the screen.
    pub busy: bool,
}

impl Moment {
    /// Whether it could start again now, and come back as it was, without anybody noticing.
    pub fn is_free(&self) -> Option<After> {
        if self.idle < ALONE || self.busy {
            return None;
        }
        match self.silent {
            Some(silent) if self.closed && silent >= ALONE => Some(After::Quiet),
            None if self.in_sight => Some(After::Open),
            _ => None,
        }
    }
}

impl Newer {
    /// Lets it move in by itself, even when this Waveline has no chance to see to it: the next one that opens will.
    pub fn allow(&self) {
        if let (Some(folder), Ok(bytes)) = (self.file.parent(), std::fs::read(&self.file)) {
            let _ = std::fs::write(folder.join(PASS), format!("{} {}", self.version, web::sum(&bytes)));
        }
    }

    /// Takes that back.
    pub fn forbid(&self) {
        if let Some(folder) = self.file.parent() {
            let _ = std::fs::remove_file(folder.join(PASS));
        }
    }
}

/// One that was got ready earlier and did not move in yet. It is only told once: if it can't move in, the old one opens as
/// usual the next time, and a new download gets another chance.
pub fn waiting(folder: &Path) -> Option<PathBuf> {
    let pass = std::fs::read_to_string(folder.join(PASS)).ok()?;
    std::fs::remove_file(folder.join(PASS)).ok()?;
    let (version, wants) = pass.trim().split_once(' ')?;
    let file = folder.join(FILE);
    (is_newer(version) && web::sum(&std::fs::read(&file).ok()?) == wants).then_some(file)
}

pub struct Watch {
    ready: Receiver<Newer>,
    // Dropping the watch wakes the waiting thread and stops further checks.
    _enabled: Sender<()>,
}

impl Watch {
    /// `folder` is where the file goes. It is looked after here: what lies there from last time goes away.
    pub fn new(folder: PathBuf) -> Option<Self> {
        // A test brings a page of its own. It must never ask the real one.
        let test = std::env::var("WAVELINE_TEST_NEWER").ok();
        let (page, first) = match test {
            _ if !cfg!(feature = "rehearsal") => (PAGE.to_string(), FIRST),
            Some(page) => (page, Duration::ZERO),
            None => return None,
        };
        let (tell, told) = channel();
        let (enabled, stop) = channel();
        std::thread::Builder::new()
            .name("newer".into())
            .spawn(move || {
                let _ = std::fs::remove_dir_all(&folder);
                let mut wait = first;
                let mut failures = 0u32;
                while matches!(stop.recv_timeout(wait), Err(RecvTimeoutError::Timeout)) {
                    match look(&page, &folder) {
                        // Once it is there, there is nothing left to look for until it has moved in.
                        Ok(Some(newer)) => return drop(tell.send(newer)),
                        Ok(None) => failures = 0,
                        Err(why) => {
                            failures = failures.saturating_add(1);
                            eprintln!("no word about a newer Waveline: {why}");
                        }
                    }
                    wait = pause(failures);
                }
            })
            .ok()?;
        Some(Self { ready: told, _enabled: enabled })
    }

    pub fn ready(&self) -> Option<Newer> {
        self.ready.try_recv().ok()
    }
}

/// How long until it looks again after so many times in a row without an answer: twice as long each time, so that nobody
/// is asked over and over for something that stays broken.
pub fn pause(failures: u32) -> Duration {
    match failures {
        0 => AGAIN,
        _ => (SOON * 2u32.pow((failures - 1).min(10))).min(AGAIN),
    }
}

/// This Waveline, as numbers.
pub fn here() -> [i32; 3] {
    numbers(env!("CARGO_PKG_VERSION")).unwrap_or_default().map(|number| number as i32)
}

/// A version as numbers: `v1.2` is 1, 2 and 0.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut all = [0; 3];
    let mut parts = version.trim_start_matches('v').split('.');
    for (i, number) in all.iter_mut().enumerate() {
        match parts.next() {
            Some(part) => *number = part.parse().ok()?,
            None if i > 0 => {}
            None => return None,
        }
    }
    parts.next().is_none().then_some(all)
}

fn is_newer(tag: &str) -> bool {
    numbers(tag).zip(numbers(env!("CARGO_PKG_VERSION"))).is_some_and(|(there, here)| there > here)
}

fn look(page: &str, folder: &std::path::Path) -> Result<Option<Newer>, String> {
    // The page of the latest release sends everybody on to the page of its version.
    let (_, to) = web::get(&format!("{page}/latest"), false)?;
    let to = to.ok_or("it says nothing about a latest version")?;
    let tag = to.rsplit('/').next().unwrap_or_default();
    if !is_newer(tag) {
        return Ok(None);
    }
    let (said, _) = web::get(&format!("{page}/download/{tag}/{FILE}.sha256"), true)?;
    let wants = String::from_utf8_lossy(&said).split_whitespace().next().unwrap_or_default().to_ascii_lowercase();
    let (bytes, _) = web::get(&format!("{page}/download/{tag}/{FILE}"), true)?;
    if wants.len() != 64 || web::sum(&bytes) != wants {
        return Err("the download is not whole".into());
    }
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let file = folder.join(FILE);
    std::fs::write(&file, bytes).map_err(|error| error.to_string())?;
    Ok(Some(Newer { version: tag.trim_start_matches('v').to_string(), file }))
}

#[cfg(windows)]
mod web {
    use std::ffi::c_void;
    use windows::core::{w, HSTRING, PCWSTR, PWSTR};
    use windows::Win32::Networking::WinHttp::*;
    use windows::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};

    /// More than this is not a Waveline.
    const MOST: usize = 128 << 20;

    /// Something of WinHTTP that has to be given back.
    struct Held(*mut c_void);

    impl Held {
        fn new(what: *mut c_void) -> Result<Self, String> {
            if what.is_null() {
                Err(windows::core::Error::from_thread().to_string())
            } else {
                Ok(Self(what))
            }
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            // SAFETY: it is ours and used nowhere else.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    /// Fetches something, or finds out where it sends one on to.
    pub fn get(url: &str, on: bool) -> Result<(Vec<u8>, Option<String>), String> {
        let (safe, rest) = match url.split_once("://") {
            Some(("https", rest)) => (true, rest),
            // Only ever a test.
            Some(("http", rest)) if cfg!(feature = "rehearsal") => (false, rest),
            _ => return Err("only over a safe connection".into()),
        };
        let (host, path) = rest.split_once('/').ok_or("no such place")?;
        let (host, port) = host.split_once(':').map_or((host, if safe { 443 } else { 80 }), |(host, port)| (host, port.parse().unwrap_or(80)));
        let words = |error: windows::core::Error| error.to_string();
        let name = concat!("Waveline/", env!("CARGO_PKG_VERSION"));
        // SAFETY: every text outlives the call it is given to, and nothing is read past what was asked for.
        unsafe {
            let open = Held::new(WinHttpOpen(&HSTRING::from(name), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0))?;
            WinHttpSetTimeouts(open.0, 10_000, 10_000, 20_000, 30_000).map_err(words)?;
            let line = Held::new(WinHttpConnect(open.0, &HSTRING::from(host), port, 0))?;
            let flags = if safe { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
            let path = HSTRING::from(format!("/{path}"));
            let ask = Held::new(WinHttpOpenRequest(line.0, w!("GET"), &path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags))?;
            if !on {
                WinHttpSetOption(Some(ask.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&WINHTTP_DISABLE_REDIRECTS.to_le_bytes())).map_err(words)?;
            }
            WinHttpSendRequest(ask.0, None, None, 0, 0, 0).map_err(words)?;
            WinHttpReceiveResponse(ask.0, std::ptr::null_mut()).map_err(words)?;
            let (mut status, mut long) = (0u32, 4u32);
            let what = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
            WinHttpQueryHeaders(ask.0, what, PCWSTR::null(), Some((&raw mut status).cast()), &raw mut long, std::ptr::null_mut()).map_err(words)?;
            if !on {
                let mut to = [0u16; 1024];
                let mut long = (to.len() * 2) as u32;
                let to_there =
                    WinHttpQueryHeaders(ask.0, WINHTTP_QUERY_LOCATION, PCWSTR::null(), Some(to.as_mut_ptr().cast()), &raw mut long, std::ptr::null_mut());
                let to = to_there.is_ok().then(|| PWSTR(to.as_mut_ptr()).to_string().ok()).flatten();
                return Ok((vec![], to));
            }
            if status != 200 {
                return Err(format!("the answer was {status}"));
            }
            let mut all = vec![];
            loop {
                let (mut piece, mut read) = (vec![0u8; 64 << 10], 0);
                WinHttpReadData(ask.0, piece.as_mut_ptr().cast(), piece.len() as u32, &raw mut read).map_err(words)?;
                if read == 0 {
                    return Ok((all, None));
                }
                all.extend_from_slice(&piece[..read as usize]);
                if all.len() > MOST {
                    return Err("far too much".into());
                }
            }
        }
    }

    /// The SHA-256 of something, the way it is written down.
    pub fn sum(bytes: &[u8]) -> String {
        let mut sum = [0u8; 32];
        // SAFETY: reads the one and fills the other.
        let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, bytes, &mut sum) };
        sum.iter().map(|byte| format!("{byte:02x}")).collect()
    }
}

#[cfg(not(windows))]
mod web {
    pub fn get(_: &str, _: bool) -> Result<(Vec<u8>, Option<String>), String> {
        Err("not here yet".into())
    }
    pub fn sum(_: &[u8]) -> String {
        String::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_newer() {
        assert_eq!((numbers("v1"), numbers("1.2.3")), (Some([1, 0, 0]), Some([1, 2, 3])));
        assert!(["", "v", "vx", "1.2.3.4", "1.-2", "1.2-beta", "latest"].iter().all(|wrong| numbers(wrong).is_none()));
        assert!(is_newer("v999.0") && !is_newer(concat!("v", env!("CARGO_PKG_VERSION"))) && !is_newer("v0.9.9") && !is_newer("releases"));
    }

    #[test]
    fn a_computer_that_was_not_online_yet_is_asked_again_soon() {
        let minutes = |failures| pause(failures).as_secs() / 60;
        assert_eq!([minutes(0), minutes(1), minutes(2), minutes(3)], [720, 5, 10, 20]);
        assert!((1..100).all(|failures| pause(failures) <= pause(failures + 1)));
        assert_eq!(pause(u32::MAX), AGAIN);
    }

    #[test]
    fn turning_off_interrupts_the_wait_before_another_check() {
        let (_tell, ready) = channel();
        let (enabled, stop) = channel();
        let watch = Watch { ready, _enabled: enabled };
        assert_eq!(stop.recv_timeout(Duration::ZERO), Err(RecvTimeoutError::Timeout));
        drop(watch);
        assert_eq!(stop.recv_timeout(Duration::ZERO), Err(RecvTimeoutError::Disconnected));
    }

    #[cfg(windows)]
    #[test]
    fn it_only_moves_in_by_itself_when_nobody_would_notice() {
        let free = Moment { idle: 900.0, silent: None, closed: false, in_sight: true, busy: false };
        assert_eq!(free.is_free(), Some(After::Open));
        let behind = Moment { silent: Some(900.0), closed: true, in_sight: false, ..free };
        assert_eq!(behind.is_free(), Some(After::Quiet));
        for (why, not) in [
            ("somebody is there", Moment { idle: 20.0, ..free }),
            ("a game or a video is on", Moment { busy: true, ..free }),
            ("music is on in the window", Moment { silent: Some(0.0), ..free }),
            ("the window listens and would forget that", Moment { silent: Some(900.0), ..free }),
            ("music is on without the window", Moment { silent: Some(3.0), ..behind }),
            ("it was told to stop listening", Moment { silent: None, ..behind }),
        ] {
            assert_eq!(not.is_free(), None, "{why}");
        }
        assert!([After::Rest, After::Open, After::Quiet].iter().all(|after| After::read(Some(after.word())) == *after));
        assert_eq!(After::read(None), After::Rest);
    }

    #[test]
    #[cfg(windows)]
    fn one_that_waits_gets_one_chance_and_only_when_it_is_whole() {
        let folder = std::env::temp_dir().join(format!("waveline-waits-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let newer = |version: &str| Newer { version: version.into(), file: folder.join(FILE) };
        std::fs::write(folder.join(FILE), b"the newer one").unwrap();
        assert_eq!(waiting(&folder), None, "nobody allowed it");
        newer("999.0").allow();
        assert_eq!((waiting(&folder), waiting(&folder)), (Some(folder.join(FILE)), None));
        newer("999.0").allow();
        newer("999.0").forbid();
        assert_eq!(waiting(&folder), None, "it was taken back");
        newer(env!("CARGO_PKG_VERSION")).allow();
        assert_eq!(waiting(&folder), None, "it is no newer");
        newer("999.0").allow();
        std::fs::write(folder.join(FILE), b"something else").unwrap();
        assert_eq!(waiting(&folder), None, "it is not what was allowed");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    #[cfg(windows)]
    fn it_takes_a_whole_download_and_refuses_a_broken_one() {
        use std::io::{Read, Write};
        let body = b"a newer one".repeat(20_000);
        for broken in [false, true] {
            let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let page = format!("http://127.0.0.1:{}", door.local_addr().unwrap().port());
            let (here, sum, body) = (page.clone(), web::sum(&body), body.clone());
            std::thread::spawn(move || {
                for line in door.incoming() {
                    let (mut line, mut asked) = (line.unwrap(), [0; 2048]);
                    let long = line.read(&mut asked).unwrap();
                    let asked = String::from_utf8_lossy(&asked[..long]).into_owned();
                    let path = asked.split(' ').nth(1).unwrap_or_default().to_string();
                    let (head, body) = match path.as_str() {
                        "/latest" => (format!("302 Found\r\nLocation: {here}/tag/v999.1"), vec![]),
                        path if path.ends_with(".sha256") => ("200 OK".into(), format!("{sum}  {FILE}\n").into_bytes()),
                        _ => ("200 OK".into(), if broken { body[1..].to_vec() } else { body.clone() }),
                    };
                    let _ = write!(line, "HTTP/1.1 {head}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = line.write_all(&body);
                }
            });
            let folder = std::env::temp_dir().join(format!("waveline-newer-{}-{broken}", std::process::id()));
            let found = look(&page, &folder);
            if broken {
                assert!(found.is_err() && !folder.exists());
            } else {
                let newer = found.unwrap().unwrap();
                assert_eq!((newer.version.as_str(), std::fs::read(&newer.file).unwrap().len()), ("999.1", body_len()));
                std::fs::remove_dir_all(folder).unwrap();
            }
        }
    }

    #[cfg(windows)]
    fn body_len() -> usize {
        11 * 20_000
    }
}
