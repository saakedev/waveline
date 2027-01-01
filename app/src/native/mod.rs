//! What Waveline needs from the computer it is installed on.

#[cfg_attr(not(windows), allow(dead_code))]
pub mod away;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod backdrop;
#[cfg_attr(not(windows), allow(dead_code, unused_imports))]
pub mod before;
#[cfg(target_os = "linux")]
#[path = "linux/bus.rs"]
pub mod bus;
pub mod choose;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod clip;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod clock;
pub mod crew;
#[cfg_attr(not(windows), allow(dead_code))]
pub mod desk;
#[cfg(target_os = "linux")]
#[path = "linux/drop.rs"]
mod drop;
pub mod ear;
#[cfg(feature = "rehearsal")]
pub mod faces;
#[cfg(target_os = "linux")]
#[path = "linux/front.rs"]
mod front;
#[cfg(windows)]
pub mod install;
pub mod lamps;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod newer;
#[cfg_attr(not(windows), allow(unused_imports))]
pub mod pads;
pub mod pictures;
pub mod player;
#[cfg(feature = "rehearsal")]
#[cfg_attr(not(windows), allow(dead_code))]
mod rehearsal;
pub mod store;
pub mod told;
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[path = "linux/update.rs"]
mod update;
pub mod window;

/// On a Mac some of it is still to come.
/// A Waveline to try beside the one that is installed: built with `WAVELINE_TRIAL=1`, it has its own settings and its own
/// window, and neither of the two takes the other for itself.
pub const TRIAL: bool = option_env!("WAVELINE_TRIAL").is_some();

pub const CAN: crate::app::Can = crate::app::Can {
    starts: cfg!(windows),
    stays: cfg!(windows),
    backdrop: cfg!(any(windows, target_os = "macos")),
    away: cfg!(windows),
    small: cfg!(any(windows, target_os = "macos")),
    clip: cfg!(windows),
    lamps: cfg!(windows),
};

/// Opens an address in the browser somebody uses.
pub fn open(address: &str) {
    if cfg!(feature = "rehearsal") {
        println!("would open {address}");
    } else {
        let with = if cfg!(windows) {
            "explorer"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let _ = std::process::Command::new(with).arg(address).spawn();
    }
}
