//! The window on a Mac: the three lights every window has there instead of buttons of its own, colours as they are
//! meant, and a Mac that stays awake while somebody watches.

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSAlert, NSApplication, NSColor, NSColorSpace, NSView, NSWindow, NSWindowButton};
use objc2_foundation::{ns_string, NSActivityOptions, NSPoint, NSProcessInfo, NSString, NSUserDefaults};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use winit::event_loop::EventLoopBuilder;
use winit::platform::macos::{EventLoopBuilderExtMacOS, WindowAttributesExtMacOS};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Theme, Window, WindowAttributes};

/// How far the first of the window's three lights is from the left of the window, in points.
const LEFT: f64 = 20.0;

/// Waveline brings its own menus, so the ones the window library would put up are not wanted.
pub fn prepare<T>(events: &mut EventLoopBuilder<T>) {
    events.with_default_menu(false);
}

/// A window as a Mac has it: its own lights in the corner, and the picture all the way up behind them.
pub fn looks(looks: WindowAttributes) -> WindowAttributes {
    looks.with_decorations(true).with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true).with_theme(Some(Theme::Dark))
}

/// The window as the Mac knows it.
fn of(window: &Window) -> Option<Retained<NSWindow>> {
    let Ok(RawWindowHandle::AppKit(handle)) = window.window_handle().map(|handle| handle.as_raw()) else { return None };
    // SAFETY: the view belongs to a window that is open, and is only asked which window that is.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    view.window()
}

/// What a new window has to be told once.
pub fn settle(window: &Window) {
    let Some(window) = of(window) else { return };
    // Every colour here is meant the way most screens show it. A Mac's screen can show stronger ones, and would make
    // everything stronger than it was judged to be unless it knows.
    window.setColorSpace(Some(&NSColorSpace::sRGBColorSpace()));
    window.setBackgroundColor(Some(&NSColor::blackColor()));
}

/// Puts the window's three lights on the line the name stands on, `line` points below the top, as faint as the controls
/// are now, and says where they end, counted from the left. Nothing when they are not there, as in full screen.
///
/// The Mac puts them back where it wants them whenever the window changes, so this is asked before every picture.
pub fn lights(window: &Window, line: f64, strength: f32) -> f32 {
    let Some(mac) = of(window) else { return 0.0 };
    let all = [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton].map(|light| mac.standardWindowButton(light));
    let [Some(close), Some(small), Some(zoom)] = all else { return 0.0 };
    let (first, size) = (close.frame(), zoom.frame().size);
    let step = small.frame().origin.x - first.origin.x;
    // Before the window has been up once the Mac has not laid them out, and they are where they are on every Mac.
    if step <= 0.0 || size.width <= 0.0 {
        return (LEFT + 20.0 * 2.0 + 14.0) as f32;
    }
    // The row they stand in, and the strip at the top of the window that row lies in. Both belong to the Mac. If it
    // ever builds its windows another way, the lights stay where it puts them and only their place is told.
    // SAFETY: only asks which view they are in.
    let strip = unsafe { close.superview().and_then(|row| row.superview()) };
    // Over the whole screen the Mac shows them itself, when the pointer goes to the top.
    let full = window.fullscreen().is_some();
    // They go when the controls do, the way the top of a film's window does.
    let strength = if full { 1.0 } else { f64::from(strength) };
    if let Some(strip) = strip.as_ref().filter(|strip| (strip.alphaValue() - strength).abs() > 0.004) {
        strip.setAlphaValue(strength);
    }
    if full {
        return 0.0;
    }
    let Some(strip) = strip.filter(|_| line * 2.0 >= size.height) else {
        return (zoom.frame().origin.x + size.width) as f32;
    };
    // They stand in the middle of their strip, so the strip is made twice as high as they should be low.
    let high = line * 2.0;
    let mut place = strip.frame();
    let whole = mac.frame().size.height;
    if (place.size.height - high).abs() > 0.5 || (place.origin.y - (whole - high)).abs() > 0.5 {
        (place.size.height, place.origin.y) = (high, whole - high);
        strip.setFrame(place);
    }
    for (at, light) in [close, small, zoom].iter().enumerate() {
        let wanted = NSPoint::new(LEFT + step * at as f64, (high - size.height) / 2.0);
        let now = light.frame().origin;
        if (now.x - wanted.x).abs() > 0.5 || (now.y - wanted.y).abs() > 0.5 {
            light.setFrameOrigin(wanted);
        }
    }
    (LEFT + step * 2.0 + size.width) as f32
}

/// The top of the window was pressed twice. What that does is for whoever owns the Mac to say: make the window fill
/// what it can, put it away, or nothing.
pub fn bar(window: &Window) {
    let Some(window) = of(window) else { return };
    let wish = NSUserDefaults::standardUserDefaults().stringForKey(ns_string!("AppleActionOnDoubleClick")).map(|wish| wish.to_string());
    match wish.as_deref() {
        Some("None") => {}
        Some("Minimize") => window.performMiniaturize(None),
        _ => window.performZoom(None),
    }
}

/// Says why it could not start, in a box of its own, because there is no window to say it in.
pub fn excuse(words: &str) {
    eprintln!("{words}");
    // A test has nobody to press the button.
    let Some(main) = MainThreadMarker::new().filter(|_| !cfg!(feature = "rehearsal")) else { return };
    let _ = NSApplication::sharedApplication(main);
    let alert = NSAlert::new(main);
    alert.setMessageText(ns_string!("Waveline"));
    alert.setInformativeText(&NSString::from_str(words));
    alert.runModal();
}

thread_local! {
    /// What the Mac was asked for, for as long as it should not sleep.
    static AWAKE: RefCell<Option<Retained<ProtocolObject<dyn NSObjectProtocol>>>> = const { RefCell::new(None) };
}

/// Nobody touches the computer while they watch, so it must not go to sleep over it.
pub fn awake(dark: bool) {
    AWAKE.with_borrow_mut(|held| {
        if dark == held.is_some() {
            return;
        }
        let about = NSProcessInfo::processInfo();
        match held.take() {
            // SAFETY: it is what the same call handed out.
            Some(asked) => unsafe { about.endActivity(&asked) },
            None => {
                let wish = NSActivityOptions::IdleDisplaySleepDisabled | NSActivityOptions::IdleSystemSleepDisabled;
                *held = Some(about.beginActivityWithOptions_reason(wish, ns_string!("Music is on the whole screen")));
            }
        }
    });
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOPSCopyPowerSourcesInfo() -> *const c_void;
    fn IOPSGetProvidingPowerSourceType(all: *const c_void) -> *const c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(what: *const c_void);
}

/// The Mac runs on its battery. Looked up now and then, because the answer rarely changes.
pub fn sips() -> bool {
    static LAST: Mutex<Option<(Instant, bool)>> = Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some((_, sips)) = last.filter(|(when, _)| when.elapsed() < Duration::from_secs(5)) {
        return sips;
    }
    // SAFETY: the list is given back once the name has been read, and the name belongs to the system.
    let sips = unsafe {
        let all = IOPSCopyPowerSourcesInfo();
        if all.is_null() {
            false
        } else {
            let kind = IOPSGetProvidingPowerSourceType(all);
            let battery = !kind.is_null() && (*kind.cast::<NSString>()).to_string() == "Battery Power";
            CFRelease(all);
            battery
        }
    };
    *last = Some((Instant::now(), sips));
    sips
}
