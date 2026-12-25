//! A Mac's other way to draw. Its own OpenGL is the kind for desktops, which Apple has not looked after since 2018.
//! ANGLE is two libraries that take the OpenGL for phones, which everything here is written in, and turn it into Metal,
//! Apple's own graphics system. A browser on a Mac draws its pages through them. `--through` says which folder they
//! lie in, or names one library that is both, as the one is that a Mac keeps for its own browser.

use std::error::Error;
use std::ffi::{c_char, c_void, CStr, CString};
use std::mem::size_of;

// Numbers from EGL's own list.
const NONE: i32 = 0x3038;
const SURFACE_TYPE: i32 = 0x3033;
const PBUFFER_BIT: i32 = 0x0001;
const RENDERABLE_TYPE: i32 = 0x3040;
const OPENGL_ES3_BIT: i32 = 0x0040;
const OPENGL_ES_API: u32 = 0x30A0;
const CONTEXT_MAJOR_VERSION: i32 = 0x3098;
const WIDTH: i32 = 0x3057;
const HEIGHT: i32 = 0x3056;
// And from ANGLE's: which of its ways to draw is wanted.
const PLATFORM_ANGLE: u32 = 0x3202;
const PLATFORM_ANGLE_TYPE: isize = 0x3203;
const PLATFORM_ANGLE_TYPE_METAL: isize = 0x3489;
/// Everything a library needs is looked for at once, and what it brings is there for the libraries after it.
const NOW_FOR_ALL: i32 = 0x2 | 0x8;

extern "C" {
    fn dlopen(path: *const c_char, how: i32) -> *mut c_void;
    fn dlsym(from: *mut c_void, name: *const c_char) -> *mut c_void;
    fn dlerror() -> *const c_char;
}

type Address = unsafe extern "C" fn(*const c_char) -> *const c_void;

/// The graphics context ANGLE made. It stays for as long as the program runs.
pub struct Through {
    address: Address,
}

impl Through {
    pub fn open(place: &str) -> Result<Self, Box<dyn Error>> {
        // SAFETY: every function is called the way EGL writes it down, with lists that end in NONE and outlive the call.
        unsafe {
            let egl = if place.ends_with(".dylib") {
                library(place)?
            } else {
                // The first library sends everything on to the second, which therefore is there before it.
                library(&format!("{place}/libGLESv2.dylib"))?;
                library(&format!("{place}/libEGL.dylib"))?
            };
            let display: unsafe extern "C" fn(u32, *mut c_void, *const isize) -> *mut c_void = find(egl, "GetPlatformDisplay")?;
            let begin: unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> u32 = find(egl, "Initialize")?;
            let choose: unsafe extern "C" fn(*mut c_void, *const i32, *mut *mut c_void, i32, *mut i32) -> u32 = find(egl, "ChooseConfig")?;
            let speak: unsafe extern "C" fn(u32) -> u32 = find(egl, "BindAPI")?;
            let context: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void = find(egl, "CreateContext")?;
            let surface: unsafe extern "C" fn(*mut c_void, *mut c_void, *const i32) -> *mut c_void = find(egl, "CreatePbufferSurface")?;
            let current: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32 = find(egl, "MakeCurrent")?;
            let wrong: unsafe extern "C" fn() -> i32 = find(egl, "GetError")?;
            let address: Address = find(egl, "GetProcAddress")?;
            let failed = |what: &str| -> Box<dyn Error> { format!("ANGLE could not {what}: {:#x}", wrong()).into() };

            let display = display(PLATFORM_ANGLE, std::ptr::null_mut(), [PLATFORM_ANGLE_TYPE, PLATFORM_ANGLE_TYPE_METAL, NONE as isize].as_ptr());
            if display.is_null() || begin(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                return Err(failed("start with Metal"));
            }
            let (mut config, mut found) = (std::ptr::null_mut(), 0);
            let wanted = [SURFACE_TYPE, PBUFFER_BIT, RENDERABLE_TYPE, OPENGL_ES3_BIT, NONE];
            if choose(display, wanted.as_ptr(), &raw mut config, 1, &raw mut found) == 0 || found == 0 {
                return Err(failed("find a picture format"));
            }
            speak(OPENGL_ES_API);
            let context = context(display, config, std::ptr::null_mut(), [CONTEXT_MAJOR_VERSION, 3, NONE].as_ptr());
            // Everything is drawn into pictures of its own, so the one that would be shown is as small as can be.
            let surface = surface(display, config, [WIDTH, 1, HEIGHT, 1, NONE].as_ptr());
            if context.is_null() || surface.is_null() || current(display, surface, surface, context) == 0 {
                return Err(failed("make something to draw with"));
            }
            Ok(Self { address })
        }
    }

    pub fn fresh(&self) -> glow::Context {
        // SAFETY: what was made in `open` is current on this thread and is never taken away.
        unsafe { glow::Context::from_loader_function_cstr(|name| (self.address)(name.as_ptr())) }
    }
}

unsafe fn library(file: &str) -> Result<*mut c_void, Box<dyn Error>> {
    let path = CString::new(file)?;
    let library = dlopen(path.as_ptr(), NOW_FOR_ALL);
    if library.is_null() {
        let why = dlerror();
        let why = if why.is_null() { "it is not there".into() } else { CStr::from_ptr(why).to_string_lossy() };
        return Err(format!("{file} does not load: {why}").into());
    }
    Ok(library)
}

/// A function of EGL, as the kind of function it is asked for as. The name goes without its first three letters:
/// ANGLE has it as `eglName`, as `EGL_Name` or as both.
unsafe fn find<F: Copy>(library: *mut c_void, name: &str) -> Result<F, Box<dyn Error>> {
    assert_eq!(size_of::<F>(), size_of::<*mut c_void>());
    for whole in [format!("egl{name}"), format!("EGL_{name}")] {
        let whole = CString::new(whole)?;
        let found = dlsym(library, whole.as_ptr());
        if !found.is_null() {
            return Ok(std::mem::transmute_copy(&found));
        }
    }
    Err(format!("ANGLE has no egl{name}").into())
}
