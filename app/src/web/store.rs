//! What is remembered between two visits: the choices somebody made and the names of the songs in the queue. Both stay
//! in this browser.

use super::js;
use studio::show::Settings;
use web_sys::Storage;
use web_time::{Duration, Instant};

pub struct Store {
    kept: Settings,
    at: Instant,
}

/// A browser that keeps nothing, such as a private window, may refuse even to be asked.
fn storage() -> Option<Storage> {
    js::window().local_storage().ok().flatten()
}

pub fn read(name: &str) -> Option<String> {
    storage()?.get_item(&format!("waveline.{name}")).ok()?
}

pub fn write(name: &str, text: &str) {
    if let Some(storage) = storage() {
        let _ = storage.set_item(&format!("waveline.{name}"), text);
    }
}

pub fn forget(name: &str) {
    if let Some(storage) = storage() {
        let _ = storage.remove_item(&format!("waveline.{name}"));
    }
}

impl Store {
    pub fn new() -> Self {
        Self { kept: Settings::read(&read("stage").unwrap_or_default()), at: Instant::now() }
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
        write("stage", &settings.write());
    }

    pub fn paper(&self, name: &'static str) -> Paper {
        Paper(name)
    }
}

/// A small text that is kept, if there is a place for it.
pub struct Paper(&'static str);

impl Paper {
    pub fn read(&mut self, restore: impl FnOnce(&str) -> bool) -> bool {
        read(self.0).as_deref().is_some_and(restore)
    }

    pub fn write(&self, text: &str) {
        write(self.0, text);
    }
}
