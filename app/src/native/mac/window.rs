//! The window on a Mac: the three lights every window has there instead of buttons of its own, colours as they are
//! meant, and a Mac that stays awake while somebody watches.

use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAlert, NSApplication, NSColor, NSColorSpace, NSScreen, NSView, NSWindow, NSWindowButton, NSWindowCollectionBehavior, NSWindowOcclusionState,
};
use objc2_foundation::{ns_string, NSActivityOptions, NSPoint, NSProcessInfo, NSString, NSUserDefaults};
use std::cell::{Cell, RefCell};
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

/// A window as a Mac has it: its own lights in the corner, and the picture all the way up behind them. The other
/// window is one of these too: asked only to be dark, a Mac kept the bar above its picture white.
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

/// Whether the Mac says, right now, that some of the window can be seen.
pub fn seen(window: &Window) -> bool {
    let seen = of(window).is_some_and(|window| window.occlusionState().contains(NSWindowOcclusionState::Visible));
    // A test says each time the answer changes, since it is only asked about a window that was said to be covered.
    #[cfg(feature = "rehearsal")]
    {
        static SAID: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(2);
        if SAID.swap(u8::from(seen), std::sync::atomic::Ordering::Relaxed) != u8::from(seen) {
            println!("said to be covered, and the Mac says it can be seen: {seen}");
        }
    }
    seen
}

/// What the Mac says about the window, for a test that wants to know why nothing was drawn.
#[cfg(feature = "rehearsal")]
pub fn sight(window: &Window) -> String {
    let Some(window) = of(window) else { return "the Mac knows no such window".into() };
    let front = MainThreadMarker::new().map(|main| NSApplication::sharedApplication(main).isActive());
    format!(
        "the Mac says: in sight {}, takes the keys {}, on the screen in use {}, Waveline in front {front:?}",
        window.occlusionState().contains(NSWindowOcclusionState::Visible),
        window.isKeyWindow(),
        window.isOnActiveSpace(),
    )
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
/// are now, and says where they end, counted from the left. Nothing when they are not there, as in full screen and in
/// the small player, which has no room for them and its own two buttons.
///
/// The Mac puts them back where it wants them whenever the window changes, so this is asked before every picture.
pub fn lights(window: &Window, line: f64, strength: f32, tiny: bool) -> f32 {
    let Some(mac) = of(window) else { return 0.0 };
    let all = [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton].map(|light| mac.standardWindowButton(light));
    let [Some(close), Some(small), Some(zoom)] = all else { return 0.0 };
    for light in [&close, &small, &zoom] {
        if light.isHidden() != tiny {
            light.setHidden(tiny);
        }
    }
    if tiny {
        return 0.0;
    }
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

thread_local! {
    /// How the window was with the desktops and with apps that fill the screen, before it became the small player.
    static USUAL: Cell<Option<NSWindowCollectionBehavior>> = const { Cell::new(None) };
}

/// The small player stays in sight wherever somebody goes: on every desktop, and over an app that fills the screen.
pub fn floats(window: &Window, small: bool) {
    let Some(window) = of(window) else { return };
    if small {
        USUAL.set(Some(window.collectionBehavior()));
        window.setCollectionBehavior(NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::FullScreenAuxiliary);
    } else if let Some(usual) = USUAL.take() {
        window.setCollectionBehavior(usual);
    }
}

/// The part of the screen at `at` that windows can use, without the menus at the top and the Dock: left, top, right
/// and bottom, counted in dots from the top left of the first screen, the way the place of a window is. Nothing when
/// no screen is there.
pub fn room([x, y]: [i32; 2]) -> Option<[i32; 4]> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    // A Mac counts upwards, from the bottom of its first screen.
    let top = screens.firstObject()?.frame().size.height;
    screens.iter().find_map(|screen| {
        let (whole, free, dots) = (screen.frame(), screen.visibleFrame(), screen.backingScaleFactor());
        let (across, down) = (f64::from(x) / dots, top - f64::from(y) / dots);
        let inside =
            across >= whole.origin.x && across < whole.origin.x + whole.size.width && down > whole.origin.y && down <= whole.origin.y + whole.size.height;
        let area = [free.origin.x, top - free.origin.y - free.size.height, free.origin.x + free.size.width, top - free.origin.y];
        inside.then(|| area.map(|side| (side * dots).round() as i32))
    })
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
