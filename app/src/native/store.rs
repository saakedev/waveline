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

    pub fn read(&self) -> Option<String> {
        std::fs::read_to_string(self.0.as_ref()?).ok()
    }

    pub fn write(&self, text: &str) {
        if let Some(file) = &self.0 {
            write(file, text);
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
