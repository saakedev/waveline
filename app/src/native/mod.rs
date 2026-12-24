//! What Waveline needs from the computer it is installed on.

pub mod choose;
pub mod clip;
pub mod crew;
pub mod desk;
pub mod ear;
#[cfg(windows)]
pub mod install;
pub mod pads;
pub mod pictures;
pub mod player;
#[cfg(feature = "rehearsal")]
mod rehearsal;
pub mod store;
pub mod told;
pub mod window;
