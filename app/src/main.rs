//! Waveline as an app: a window, the stage in it, and the controls over it.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use waveline_app::native::window;
    #[cfg(windows)]
    match waveline_app::native::install::asked() {
        Ok(true) => return,
        Ok(false) => {}
        Err(error) => return window::excuse(&format!("Waveline could not be installed. {}", error.message())),
    }
    if let Err(error) = window::run() {
        window::excuse(&format!("Waveline could not start: {error}.\n\nIt needs a graphics driver with OpenGL ES 3. Updating the driver usually helps."));
    }
}

/// On the web there is a page instead: see `web/`.
#[cfg(target_arch = "wasm32")]
fn main() {}
