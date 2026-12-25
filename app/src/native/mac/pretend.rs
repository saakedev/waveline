//! A second screen that is not there, for tests on a Mac that has only one. It is as real to the Mac as one that is
//! plugged in: windows go to it, and it can be as sharp as the screen of a MacBook. Never in what people download.

use objc2::msg_send;
use objc2::rc::{Allocated, Retained};
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::{NSArray, NSSize, NSString};
use std::ffi::{c_void, CStr};

extern "C" {
    /// Where the Mac does what belongs to the windows.
    static _dispatch_main_q: c_void;
}

/// Makes one of so many dots, `1280x720`, and with `sharp` after it one that has four dots for each of them.
pub fn screen(with: &str) {
    match make(with) {
        Ok((number, taken)) => println!("another screen, {with}: number {number}, settings taken {taken}"),
        Err(why) => println!("another screen, {with}: {why}"),
    }
}

fn make(with: &str) -> Result<(u32, bool), &'static str> {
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
        Ok((number, taken.as_bool()))
    }
}
