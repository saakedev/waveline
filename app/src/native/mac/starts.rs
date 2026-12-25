//! Opening when somebody signs in to the Mac. The Mac keeps the list of what does, in System Settings under General
//! and Login Items, and an app asks to be put on it or taken off. So far only a test asks, on a Mac of GitHub's, to see
//! what a Mac says to an app that is signed for nobody in particular.

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2_foundation::NSError;

#[link(name = "ServiceManagement", kind = "framework")]
extern "C" {}

/// The one that stands for this app on the Mac's list.
fn this() -> Option<Retained<AnyObject>> {
    let kind = AnyClass::get(c"SMAppService")?;
    // SAFETY: the Mac hands out the one for the app that asks, and keeps it.
    unsafe { msg_send![kind, mainAppService] }
}

/// What the Mac says about it: 0 is not on the list, 1 on it, 2 on it once somebody allows it, 3 not to be found.
pub fn status() -> Option<isize> {
    let this = this()?;
    // SAFETY: it answers with one of those numbers.
    Some(unsafe { msg_send![&*this, status] })
}

/// Asks to be put on the list, or taken off. What the Mac has against it comes back in its own words.
pub fn set(on: bool) -> Result<(), String> {
    let this = this().ok_or("this Mac keeps no such list")?;
    // SAFETY: both say yes or no, and why not.
    let done: Result<(), Retained<NSError>> = unsafe {
        if on {
            msg_send![&*this, registerAndReturnError: _]
        } else {
            msg_send![&*this, unregisterAndReturnError: _]
        }
    };
    done.map_err(|why| format!("{} ({} {})", why.localizedDescription(), why.domain(), why.code()))
}

/// A test asks, and says what came of it. It asks only where it is told to, on a Mac nobody sits at: anywhere else it
/// says what the Mac thinks now and changes nothing.
pub fn tried(on: bool) {
    let real = std::env::var_os("CI").is_some() && std::env::var_os("WAVELINE_TEST_SIGN_IN").is_some_and(|how| how == "real");
    if real {
        println!("sign-in: asked to be {}: {:?}", if on { "put on the list" } else { "taken off" }, set(on));
    }
    println!("sign-in: the Mac says {:?}", status());
}
