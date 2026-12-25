//! The picture behind the icons of a Mac's desktop, on every screen.
//!
//! A Mac has a door for this. Every window lies on a level, and the level of the desktop is in front of the wallpaper
//! the Mac draws itself and behind the icons of the Finder. A window there for each screen is all it takes, and the Mac
//! says by itself whether anything of it can be seen.

use super::{Area, LOOK};
use glutin::config::Config;
use glutin::context::{PossiblyCurrentContext, PossiblyCurrentGlContext};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSColor, NSColorSpace, NSScreen, NSWindow, NSWindowAnimationBehavior, NSWindowCollectionBehavior, NSWindowOcclusionState,
    NSWindowStyleMask,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::error::Error;
use std::num::NonZeroU32;
use std::ptr::NonNull;
use std::time::Instant;
use winit::raw_window_handle::{AppKitWindowHandle, RawWindowHandle};

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    /// The level the Mac keeps for what a name stands for.
    fn CGWindowLevelForKey(name: i32) -> i32;
}

/// The name of the level of the desktop: in front of the Mac's own wallpaper, behind the icons.
const DESKTOP: i32 = 2;

/// A screen as far as it matters here.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Screen {
    /// Left, bottom, width and height in points, counted upwards from the first screen as a Mac does.
    place: [f64; 4],
    /// How many dots wide and high it is.
    dots: [i32; 2],
}

fn screens(main: MainThreadMarker) -> Vec<Screen> {
    let all = NSScreen::screens(main);
    all.iter()
        .map(|screen| {
            let (place, sharp) = (screen.frame(), screen.backingScaleFactor());
            let dots = [place.size.width, place.size.height].map(|side| ((side * sharp).round() as i32).max(1));
            Screen { place: [place.origin.x, place.origin.y, place.size.width, place.size.height], dots }
        })
        .collect()
}

/// One screen of it. What is drawn on goes before the window it is in.
struct Sheet {
    surface: Surface<WindowSurface>,
    window: Retained<NSWindow>,
    screen: Screen,
    hidden: bool,
}

pub struct Backdrop {
    sheets: Vec<Sheet>,
    looked: Instant,
}

impl Backdrop {
    pub fn new(config: &Config, _: &PossiblyCurrentContext) -> Result<Self, Box<dyn Error>> {
        let main = MainThreadMarker::new().ok_or("windows are made where the app runs")?;
        // SAFETY: only asks for a number.
        let level = unsafe { CGWindowLevelForKey(DESKTOP) } as isize;
        let mut sheets = vec![];
        for screen in screens(main) {
            let [left, bottom, wide, high] = screen.place;
            let place = NSRect::new(NSPoint::new(left, bottom), NSSize::new(wide, high));
            // SAFETY: a window without a frame, kept here until it is closed here. A window made this way would let
            // itself go when it is closed unless it is told not to.
            let window = unsafe {
                let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(main),
                    place,
                    NSWindowStyleMask::Borderless,
                    NSBackingStoreType::Buffered,
                    false,
                );
                window.setReleasedWhenClosed(false);
                window
            };
            window.setLevel(level);
            // On every desktop, and it stays where it is when the windows fly apart to be looked over.
            window.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces | NSWindowCollectionBehavior::Stationary | NSWindowCollectionBehavior::IgnoresCycle,
            );
            // Whatever is pressed there is meant for the icons.
            window.setIgnoresMouseEvents(true);
            window.setOpaque(true);
            window.setHasShadow(false);
            window.setBackgroundColor(Some(&NSColor::blackColor()));
            window.setColorSpace(Some(&NSColorSpace::sRGBColorSpace()));
            window.setAnimationBehavior(NSWindowAnimationBehavior::None);
            // It is no window to anybody: not in the list of windows, not put away with the app, not kept for next time.
            window.setExcludedFromWindowsMenu(true);
            window.setCanHide(false);
            window.setRestorable(false);
            window.setFrame_display(place, false);
            let view = window.contentView().ok_or("a window with nothing in it")?;
            let handle = RawWindowHandle::AppKit(AppKitWindowHandle::new(NonNull::from(&*view).cast()));
            let side = |i: usize| NonZeroU32::new(screen.dots[i] as u32).unwrap_or(NonZeroU32::MIN);
            // SAFETY: the view stays for as long as its window, which goes after the surface.
            let surface =
                unsafe { config.display().create_window_surface(config, &SurfaceAttributesBuilder::<WindowSurface>::new().build(handle, side(0), side(1)))? };
            // Behind whatever else lies on this level. Nothing takes the place of the window that has the keys.
            window.orderBack(None);
            sheets.push(Sheet { surface, window, screen, hidden: false });
        }
        if sheets.is_empty() {
            return Err("no screen".into());
        }
        Ok(Self { sheets, looked: Instant::now() })
    }

    /// The size of the largest screen.
    pub fn size(&self) -> [f64; 2] {
        let all = self.sheets.iter().map(|sheet| sheet.screen.dots.map(f64::from));
        all.max_by(|a, b| (a[0] * a[1]).total_cmp(&(b[0] * b[1]))).unwrap_or([1920.0, 1080.0])
    }

    /// Looks after it now and then. False when the screens are no longer the ones it was hung on.
    pub fn tend(&mut self) -> bool {
        if self.looked.elapsed() < LOOK {
            return true;
        }
        self.looked = Instant::now();
        let Some(main) = MainThreadMarker::new() else { return false };
        if screens(main) != self.sheets.iter().map(|sheet| sheet.screen).collect::<Vec<_>>() {
            return false;
        }
        for sheet in &mut self.sheets {
            // The Mac knows whether anything of a window can be seen: nothing under a window that covers the screen,
            // nothing where an app fills it, nothing while the screen is off.
            sheet.hidden = !sheet.window.occlusionState().contains(NSWindowOcclusionState::Visible);
        }
        true
    }

    /// Whether any of it can be seen.
    pub fn seen(&self) -> bool {
        self.sheets.iter().any(|sheet| !sheet.hidden)
    }

    /// Draws on every screen that can be seen. `lay` puts the picture in a place of this size.
    pub fn draw(&self, context: &PossiblyCurrentContext, mut lay: impl FnMut([i32; 2])) {
        let mut drawn = None;
        for sheet in self.sheets.iter().filter(|sheet| !sheet.hidden) {
            if context.make_current(&sheet.surface).is_ok() {
                // On a Mac the waiting belongs to what draws and not to the window. Nothing here waits for a screen.
                let _ = sheet.surface.set_swap_interval(context, SwapInterval::DontWait);
                lay(sheet.screen.dots);
                let _ = sheet.surface.swap_buffers(context);
                drawn = Some(sheet);
            }
        }
        // The window does, when it is drawn after this.
        if let Some(sheet) = drawn {
            let _ = sheet.surface.set_swap_interval(context, SwapInterval::Wait(NonZeroU32::MIN));
        }
    }
}

impl Drop for Backdrop {
    fn drop(&mut self) {
        for sheet in &self.sheets {
            sheet.window.orderOut(None);
            sheet.window.close();
        }
    }
}

/// Whatever fills a screen on a Mac has a desktop of its own, where the wallpaper is not, and the Mac says that it
/// can't be seen. So there is nothing more to ask.
pub fn busy() -> bool {
    false
}

/// A Mac knows how much of a screen is free, wallpaper or not.
pub fn room(at: [i32; 2]) -> Option<Area> {
    super::super::mac::window::room(at)
}
