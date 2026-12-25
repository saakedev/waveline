//! A second screen that is not there, for tests on a Mac that has only one. It is as real to the Mac as one that is
//! plugged in: windows go to it, and it can be as sharp as the screen of a MacBook. Never in what people download.

use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSSize, NSString};
use std::ffi::{c_void, CStr};

extern "C" {
    /// Where the Mac does what belongs to the windows.
    static _dispatch_main_q: c_void;
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    /// Asks for every way a screen can be set, the sharp ones as well.
    static kCGDisplayShowDuplicateLowResolutionModes: *const NSString;
    fn CGDisplayCopyAllDisplayModes(screen: u32, how: *const c_void) -> *const c_void;
    fn CGDisplayModeGetWidth(way: *const c_void) -> usize;
    fn CGDisplayModeGetPixelWidth(way: *const c_void) -> usize;
    fn CGDisplaySetDisplayMode(screen: u32, way: *const c_void, how: *const c_void) -> i32;
    fn CGBeginDisplayConfiguration(plan: *mut *mut c_void) -> i32;
    fn CGConfigureDisplayWithDisplayMode(plan: *mut c_void, screen: u32, way: *const c_void, how: *const c_void) -> i32;
    fn CGCompleteDisplayConfiguration(plan: *mut c_void, how_long: u32) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFArrayGetCount(list: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(list: *const c_void, at: isize) -> *const c_void;
    fn CFRelease(what: *const c_void);
}

/// Makes one of so many dots, `1280x720`, and with `sharp` after it one that has four dots for each of them.
pub fn screen(with: &str) {
    match make(with) {
        Ok((number, taken, sharp, ways)) => {
            println!("another screen, {with}: number {number}, settings taken {taken}, four dots for one {sharp}");
            if !ways.is_empty() {
                println!("the ways it can be set, points over dots: {ways}");
            }
        }
        Err(why) => println!("another screen, {with}: {why}"),
    }
}

/// Sets a screen to the way that is so many points wide with four dots for every point. Left alone, a Mac begins a
/// new screen with as many points as it has dots.
unsafe fn sharpen(screen: u32, wide: usize) -> (bool, String) {
    let yes = NSNumber::numberWithBool(true);
    let every: Retained<NSDictionary<NSString, NSNumber>> = NSDictionary::from_slices(&[&*kCGDisplayShowDuplicateLowResolutionModes], &[&*yes]);
    let ways = CGDisplayCopyAllDisplayModes(screen, Retained::as_ptr(&every).cast());
    if ways.is_null() {
        return (false, "none".into());
    }
    let all: Vec<*const c_void> = (0..CFArrayGetCount(ways)).map(|at| CFArrayGetValueAtIndex(ways, at)).collect();
    let mut said: Vec<String> = all.iter().map(|way| format!("{}/{}", CGDisplayModeGetWidth(*way), CGDisplayModeGetPixelWidth(*way))).collect();
    let way = all.iter().find(|way| CGDisplayModeGetWidth(**way) == wide && CGDisplayModeGetPixelWidth(**way) == wide * 2);
    let mut set = false;
    if let Some(way) = way {
        // The short way first, and then the way that is meant for more than one screen at a time.
        let short = CGDisplaySetDisplayMode(screen, *way, std::ptr::null());
        said.push(format!("set at once {short}"));
        set = short == 0;
        if !set {
            let mut plan = std::ptr::null_mut();
            let long = [
                CGBeginDisplayConfiguration(&raw mut plan),
                CGConfigureDisplayWithDisplayMode(plan, screen, *way, std::ptr::null()),
                CGCompleteDisplayConfiguration(plan, 0),
            ];
            said.push(format!("set with a plan {long:?}"));
            set = long == [0, 0, 0];
        }
    }
    CFRelease(ways);
    (set, said.join(" "))
}

fn make(with: &str) -> Result<(u32, bool, bool, String), &'static str> {
    let mut words = with.split_whitespace();
    let size = words.next().and_then(|size| size.split_once('x'));
    let (wide, high) = size.and_then(|(wide, high)| Some((wide.parse::<u32>().ok()?, high.parse::<u32>().ok()?))).ok_or("it needs a size")?;
    let sharp = words.next() == Some("sharp");
    let kind = |name: &CStr| AnyClass::get(name).ok_or("this Mac cannot make one up");
    // SAFETY: these are the Mac's own, asked the way the programs that share a screen ask them. What is made is kept
    // until Waveline ends, because the screen goes when it is let go.
    unsafe {
        let about: Retained<AnyObject> = msg_send![kind(c"CGVirtualDisplayDescriptor")?, new];
        let _: () = msg_send![&*about, setDispatchQueue: (&raw const _dispatch_main_q).cast::<AnyObject>()];
        let _: () = msg_send![&*about, setName: &*NSString::from_str("Another screen")];
        let _: () = msg_send![&*about, setMaxPixelsWide: wide * 2];
        let _: () = msg_send![&*about, setMaxPixelsHigh: high * 2];
        let _: () = msg_send![&*about, setSizeInMillimeters: NSSize::new(600.0, 600.0 * f64::from(high) / f64::from(wide))];
        let _: () = msg_send![&*about, setVendorID: 0x5741u32];
        let _: () = msg_send![&*about, setProductID: 0x4c31u32];
        let _: () = msg_send![&*about, setSerialNum: 1u32];
        let empty: Allocated<AnyObject> = msg_send![kind(c"CGVirtualDisplay")?, alloc];
        let screen: Option<Retained<AnyObject>> = msg_send![empty, initWithDescriptor: &*about];
        let screen = screen.ok_or("the Mac would not make one")?;
        let empty: Allocated<AnyObject> = msg_send![kind(c"CGVirtualDisplayMode")?, alloc];
        let mode: Option<Retained<AnyObject>> = msg_send![empty, initWithWidth: wide as usize, height: high as usize, refreshRate: 60.0f64];
        let mode = mode.ok_or("the Mac would not make one of that size")?;
        let settings: Retained<AnyObject> = msg_send![kind(c"CGVirtualDisplaySettings")?, new];
        let _: () = msg_send![&*settings, setHiDPI: u32::from(sharp)];
        let _: () = msg_send![&*settings, setModes: &*NSArray::from_retained_slice(&[mode])];
        let taken: Bool = msg_send![&*screen, applySettings: &*settings];
        let number: u32 = msg_send![&*screen, displayID];
        std::mem::forget(screen);
        // The ways it can be set are there a moment after it is.
        let (mut twice, mut ways) = (false, String::new());
        for _ in 0..if sharp { 10 } else { 0 } {
            std::thread::sleep(std::time::Duration::from_millis(50));
            (twice, ways) = sharpen(number, wide as usize);
            if twice {
                break;
            }
        }
        Ok((number, taken.as_bool(), twice, ways))
    }
}
