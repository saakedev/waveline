//! What Waveline needs from the computer it is installed on.

#[cfg_attr(not(windows), allow(dead_code))]
pub mod away;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod backdrop;
pub mod before;
pub mod choose;
pub mod clip;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod clock;
pub mod crew;
pub mod desk;
pub mod ear;
#[cfg(windows)]
pub mod install;
pub mod lamps;
pub mod newer;
pub mod pads;
pub mod pictures;
pub mod player;
#[cfg(feature = "rehearsal")]
mod rehearsal;
pub mod store;
pub mod told;
pub mod window;

/// Opens an address in the browser somebody uses.
pub fn open(address: &str) {
    if cfg!(feature = "rehearsal") {
        println!("would open {address}");
    } else {
        let _ = std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" }).arg(address).spawn();
    }
}
