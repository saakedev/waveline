//! Waveline with its controls, wherever it runs: as an app on a computer or as a page.

/// Waveline is a page. A page has no window to move or close, and can't see which apps there are.
const WEB: bool = cfg!(target_arch = "wasm32");
/// Waveline is an app on a Mac, whose windows bring their own three buttons and whose menus are at the top of the screen.
const MAC: bool = cfg!(target_os = "macos");
/// What people call the thing Waveline runs on.
const COMPUTER: &str = if MAC { "Mac" } else { "computer" };

mod app;
mod icons;
mod keys;
mod pad;
mod playing;
mod songs;
pub mod sound;
pub use stage::lead;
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
