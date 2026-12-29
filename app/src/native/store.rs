//! What is remembered between two visits: the choices somebody made and the names of the
//! songs in the queue, in two small files, and nothing else.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use studio::show::Settings;

pub struct Store {
    file: Option<PathBuf>,
    kept: Settings,
    at: Instant,
}

impl Store {
    pub fn new() -> Self {
        let folder = std::env::var_os("WAVELINE_TEST_PROFILE").map(PathBuf::from).or_else(shelf).map(|folder| folder.join("saake.dev").join("Waveline"));
        let file = folder.map(|folder| folder.join("settings.json"));
        let text = file.as_ref().and_then(|file| std::fs::read_to_string(file).ok()).unwrap_or_default();
        Self { file, kept: Settings::read(&text), at: Instant::now() }
    }

    #[cfg(all(test, feature = "rehearsal"))]
    pub fn temporary() -> Self {
        Self { file: None, kept: Settings::read(""), at: Instant::now() }
    }

    pub fn settings(&self) -> Settings {
        self.kept.clone()
    }

    /// Writes down what changed, at most once a second unless it is the last chance.
    pub fn keep(&mut self, settings: &Settings, now: bool) {
        if *settings == self.kept || (!now && self.at.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.at = Instant::now();
        self.kept = settings.clone();
        let Some(file) = &self.file else { return };
        write(file, &settings.write());
    }

    /// A small file beside the settings.
    pub fn paper(&self, name: &str) -> Paper {
        Paper(self.file.as_ref().map(|file| file.with_file_name(name)))
    }
}

/// Where a computer keeps what its apps remember.
fn shelf() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join("Library").join("Application Support"))
    } else if cfg!(target_os = "linux") {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
    } else {
        std::env::var_os("APPDATA").map(PathBuf::from)
    }
}

/// A small text that is kept, if there is a place for it.
pub struct Paper(Option<PathBuf>);

impl Paper {
    #[cfg(test)]
    pub fn none() -> Self {
        Self(None)
    }

    pub fn read(&mut self, restore: impl FnOnce(&str) -> bool) -> bool {
        let Some(file) = self.0.as_ref() else { return false };
        match std::fs::read(file) {
            Ok(bytes) if std::str::from_utf8(&bytes).is_ok_and(restore) => return true,
            Ok(bytes) if keep_broken(file, &bytes).is_ok() => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            // Never replace a queue we could neither read nor back up.
            _ => self.0 = None,
        }
        false
    }

    pub fn write(&self, text: &str) {
        if let Some(file) = &self.0 {
            write(file, text);
        }
    }
}

/// A second bad save must not overwrite the first copy.
fn keep_broken(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::{ErrorKind, Write};
    let mut path = file.with_extension("broken");
    let mut n = 1;
    loop {
        match std::fs::File::create_new(&path) {
            Ok(mut backup) => {
                backup.write_all(bytes)?;
                return backup.sync_all();
            }
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                n += 1;
                path = file.with_extension(format!("broken.{n}"));
            }
            Err(error) => return Err(error),
        }
    }
}

/// Writes a small file as a whole or not at all.
fn write(file: &Path, text: &str) {
    // Written beside it first, so that losing power halfway leaves the old one.
    let beside = file.with_extension("new");
    let _ = file.parent().map(std::fs::create_dir_all);
    if std::fs::write(&beside, text).is_ok() {
        let _ = std::fs::rename(&beside, file);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_damaged_queue_is_put_aside_and_not_written_over() {
        let folder = std::env::temp_dir().join(format!("waveline-store-{}", std::process::id()));
        std::fs::create_dir(&folder).unwrap();
        let saved = folder.join("queue.json");
        let mut paper = Paper(Some(saved.clone()));
        let mut queue = studio::queue::Queue::new(Box::new(|| 0.5));
        assert!(!paper.read(|_| panic!("no file yet")));
        paper.write(r#"{"tracks":[]}"#);
        assert!(paper.read(|text| queue.read(text)));
        assert!(!folder.join("queue.broken").exists());

        let damaged: [&[u8]; 4] = [br#"{"tracks":[{"id":1,"#, b"\xff", b"", br#"{"tracks":42}"#];
        for bytes in damaged {
            std::fs::write(&saved, bytes).unwrap();
            assert!(!paper.read(|text| queue.read(text)));
            paper.write(&queue.write());
            assert!(paper.read(|text| queue.read(text)));
        }
        for (name, bytes) in ["broken", "broken.2", "broken.3", "broken.4"].into_iter().zip(damaged) {
            assert_eq!(std::fs::read(saved.with_extension(name)).unwrap(), bytes);
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
