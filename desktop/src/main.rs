// Waveline as an app. The picture is the same page as on the web; everything a page cannot do is done here:
// hearing the whole computer (sound.rs) and knowing which song that is (playing.rs).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod playing;
mod sound;

use tauri::webview::NewWindowResponse;
use tauri::{Url, WebviewUrl, WebviewWindowBuilder};

/// The stage is worth the fast graphics card in a laptop that has two, and it may be showing on a TV while another
/// window covers this one, so it never slows down out of sight.
const BROWSER: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion \
    --autoplay-policy=no-user-gesture-required --force_high_performance_gpu --disable-backgrounding-occluded-windows \
    --disable-background-timer-throttling --disable-renderer-backgrounding";

fn main() {
    // Tests run muted and off the screen.
    let test = std::env::var_os("WAVELINE_TEST").is_some();
    tauri::Builder::default()
        .manage(sound::Ear::default())
        .manage(playing::Buttons::default())
        .invoke_handler(tauri::generate_handler![sound::listen, sound::deafen, playing::press, playing::now_playing])
        .setup(move |app| {
            let flags = if test { format!("{BROWSER} --mute-audio {}", std::env::var("WAVELINE_TEST_FLAGS").unwrap_or_default()) } else { BROWSER.to_string() };
            let mut window = WebviewWindowBuilder::new(app, "main", WebviewUrl::default())
                .title("Waveline")
                .inner_size(1440.0, 900.0)
                .min_inner_size(380.0, 480.0)
                .decorations(false)
                .shadow(true)
                .background_color(tauri::window::Color(0, 0, 0, 255))
                .use_https_scheme(true)
                .additional_browser_args(&flags)
                .initialization_script(include_str!("bridge.js"))
                .on_navigation(at_home)
                .on_new_window(|address, _| {
                    // The page opens one window itself, empty, for the TV. Every other one is a link to a website.
                    if address.as_str() == "about:blank" {
                        return NewWindowResponse::Allow;
                    }
                    if address.scheme() == "https" {
                        open_in_browser(&address);
                    }
                    NewWindowResponse::Deny
                });
            window = if test { window.position(-6000.0, 0.0).skip_taskbar(true).focused(false) } else { window.center() };
            if let Some(folder) = std::env::var_os("WAVELINE_TEST_PROFILE").filter(|_| test) {
                window = window.data_directory(folder.into());
            }
            window.build()?;
            playing::watch(app.handle().clone());
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("Waveline could not start");
}

/// The window only ever shows Waveline's own page.
fn at_home(address: &Url) -> bool {
    let home = matches!(address.host_str(), Some("tauri.localhost")) || (cfg!(debug_assertions) && address.host_str() == Some("localhost"));
    if !home && address.scheme() == "https" {
        open_in_browser(address);
    }
    home || address.as_str() == "about:blank"
}

#[cfg(windows)]
fn open_in_browser(address: &Url) {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let address = HSTRING::from(address.as_str());
    // SAFETY: both strings outlive the call, and the address is known to be a plain https one.
    unsafe { ShellExecuteW(None, w!("open"), &address, None, None, SW_SHOWNORMAL) };
}

#[cfg(not(windows))]
fn open_in_browser(_: &Url) {}
