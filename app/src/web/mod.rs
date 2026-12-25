//! What Waveline needs from the browser it runs in.

pub mod choose;
pub mod clip;
pub mod crew;
pub mod desk;
pub mod ear;
mod js;
mod letters;
mod mirror;
mod models;
mod music;
mod notes;
pub mod pads;
mod page;
pub mod pictures;
pub mod player;
mod shelf;
mod spotify;
pub mod store;
pub mod told;
mod wall;
mod window;
mod work;

pub use window::start;
pub use work::work;

/// A page stays in its tab. It can save a video of itself, and that is all.
pub const CAN: crate::app::Can = crate::app::Can { starts: false, stays: false, backdrop: false, away: false, small: false, clip: true, lamps: false };

/// Opens an address in another tab.
pub fn open(address: &str) {
    let _ = js::window().open_with_url_and_target_and_features(address, "_blank", "noopener");
}
