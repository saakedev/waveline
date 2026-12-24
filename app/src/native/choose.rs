//! The window of the system in which somebody picks songs or a folder.

use super::crew::Place;
use std::sync::mpsc::Sender;

pub fn choose(folder: bool, to: &Sender<Vec<Place>>) {
    // A test must never open a window of the system.
    if cfg!(feature = "rehearsal") {
        println!("asked for {}", if folder { "a folder" } else { "songs" });
        return;
    }
    let to = to.clone();
    let _ = std::thread::Builder::new().name("choose".into()).spawn(move || {
        let window = rfd::FileDialog::new().set_title("Open your music");
        let places = if folder { window.pick_folders() } else { window.add_filter("Songs", &studio::reel::ENDINGS).pick_files() };
        let _ = to.send(places.unwrap_or_default());
    });
}
