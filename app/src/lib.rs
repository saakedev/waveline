//! Waveline with its controls, wherever it runs: as an app on a computer or as a page.

/// Waveline is a page. A page has no window to move or close, and can't see which apps there are.
const WEB: bool = cfg!(target_arch = "wasm32");

mod app;
mod icons;
mod keys;
mod pad;
mod playing;
mod songs;
pub mod sound;
mod theme;
mod ui;

#[cfg(not(target_arch = "wasm32"))]
pub mod native;
#[cfg(not(target_arch = "wasm32"))]
use native as here;

#[cfg(target_arch = "wasm32")]
pub mod web;
#[cfg(target_arch = "wasm32")]
use web as here;
