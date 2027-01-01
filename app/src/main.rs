//! Waveline as an app: a window, the stage in it, and the controls over it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use waveline_app::native::window;
    #[cfg(windows)]
    match waveline_app::native::install::asked() {
        Ok(true) => return,
        Ok(false) => {}
        // Nobody sits there to read it, so what started it gets to know.
        Err(error) if std::env::args().nth(1).as_deref() == Some(waveline_app::native::install::SILENT) => {
            eprintln!("Waveline could not be installed. {}", error.message());
            std::process::exit(1);
        }
        Err(error) => return window::excuse(&format!("Waveline could not be installed. {}", error.message())),
    }
    // Without an icon beside the clock there would be no way to a window that is not shown.
    let quiet = waveline_app::native::CAN.stays && std::env::args().any(|word| word == "--quiet");
    let given = std::env::args_os().skip(1).map(std::path::PathBuf::from).filter(|place| place.exists());
    // The queue is read again from another folder, where `song.mp3` alone says nothing.
    let given: Vec<_> = given.map(|place| std::path::absolute(&place).unwrap_or(place)).collect();
    // A second one only brings up the first.
    if waveline_app::native::clock::already(&given, quiet) {
        return;
    }
    // A newer one that found no moment to move in does so now, and opens instead of this one.
    #[cfg(windows)]
    if given.is_empty() && waveline_app::native::install::catch_up(quiet) {
        return;
    }
    if let Err(error) = window::run(given, quiet) {
        let needs = if cfg!(target_os = "macos") {
            "It needs a Mac with Apple silicon and macOS 14.2 or newer."
        } else {
            "It needs a graphics driver with OpenGL ES 3. Updating the driver usually helps."
        };
        window::excuse(&format!("Waveline could not start: {error}.\n\n{needs}"));
    }
}

/// On the web there is a page instead: see `web/`.
#[cfg(target_arch = "wasm32")]
fn main() {}
