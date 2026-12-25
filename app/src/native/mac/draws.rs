//! How a Mac draws. It has two ways. Its own OpenGL is the kind for desktops, which Apple has not looked after since
//! 2018 and still carries. The other is Metal, Apple's own graphics system, by way of ANGLE: two libraries that take the
//! OpenGL for phones, which the stage is written in, and turn it into Metal. Where those libraries lie in the app and
//! start, Metal draws. Anywhere else the Mac's own OpenGL does, as it always has.
//!
//! What is here carries the names the window library gives these things and is used the way its own are, so that the
//! window is written once for every system.

use glutin::config::{ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentGlContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, SwapInterval};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{msg_send, Encoding, RefEncode};
use objc2_foundation::NSArray;
use std::error::Error;
use std::ffi::{c_char, c_void, CStr, CString};
use std::marker::PhantomData;
use std::mem::size_of;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Window, WindowAttributes};

// Numbers from EGL's own list.
const NONE: i32 = 0x3038;
const SURFACE_TYPE: i32 = 0x3033;
const WINDOW_BIT: i32 = 0x0004;
const RENDERABLE_TYPE: i32 = 0x3040;
const OPENGL_ES3_BIT: i32 = 0x0040;
const OPENGL_ES_API: u32 = 0x30A0;
const CONTEXT_MAJOR_VERSION: i32 = 0x3098;
const RED_SIZE: i32 = 0x3024;
const GREEN_SIZE: i32 = 0x3023;
const BLUE_SIZE: i32 = 0x3022;
const DEPTH_SIZE: i32 = 0x3025;
const STENCIL_SIZE: i32 = 0x3026;
const SAMPLES: i32 = 0x3031;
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

/// The colours a picture is meant in, as the Mac keeps them.
#[repr(C)]
struct Colours {
    nothing: [u8; 0],
}

// SAFETY: this is how the Mac itself writes a pointer to one down.
unsafe impl RefEncode for Colours {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("CGColorSpace", &[]));
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    /// The name of the colours most screens show.
    #[allow(non_upper_case_globals)]
    static kCGColorSpaceSRGB: *const c_void;
    fn CGColorSpaceCreateWithName(name: *const c_void) -> *mut Colours;
    fn CGColorSpaceRelease(colours: *mut Colours);
    #[cfg(feature = "rehearsal")]
    fn CGColorSpaceCopyName(colours: *const Colours) -> *mut objc2_foundation::NSString;
}

type Address = unsafe extern "C" fn(*const c_char) -> *const c_void;

/// ANGLE, started with Metal: where it draws, in which picture format, what draws, and the few things it is asked for.
#[derive(Clone, Copy)]
pub struct Angle {
    display: *mut c_void,
    config: *mut c_void,
    context: *mut c_void,
    surface: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void,
    gone: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32,
    current: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> u32,
    swap: unsafe extern "C" fn(*mut c_void, *mut c_void) -> u32,
    wait: unsafe extern "C" fn(*mut c_void, i32) -> u32,
    wrong: unsafe extern "C" fn() -> i32,
    address: Address,
}

impl Angle {
    /// `place` is the folder the two libraries lie in, or one library that is both.
    fn open(place: &Path) -> Result<Self, Box<dyn Error>> {
        // SAFETY: every function is called the way EGL writes it down, with lists that end in NONE and outlive the call.
        unsafe {
            let egl = if place.extension().is_some_and(|kind| kind == "dylib") {
                library(place)?
            } else {
                // The first library sends everything on to the second, which therefore is there before it.
                library(&place.join("libGLESv2.dylib"))?;
                library(&place.join("libEGL.dylib"))?
            };
            let display: unsafe extern "C" fn(u32, *mut c_void, *const isize) -> *mut c_void = find(egl, "GetPlatformDisplay")?;
            let begin: unsafe extern "C" fn(*mut c_void, *mut i32, *mut i32) -> u32 = find(egl, "Initialize")?;
            let choose: unsafe extern "C" fn(*mut c_void, *const i32, *mut *mut c_void, i32, *mut i32) -> u32 = find(egl, "ChooseConfig")?;
            let has: unsafe extern "C" fn(*mut c_void, *mut c_void, i32, *mut i32) -> u32 = find(egl, "GetConfigAttrib")?;
            let speak: unsafe extern "C" fn(u32) -> u32 = find(egl, "BindAPI")?;
            let context: unsafe extern "C" fn(*mut c_void, *mut c_void, *mut c_void, *const i32) -> *mut c_void = find(egl, "CreateContext")?;
            let wrong: unsafe extern "C" fn() -> i32 = find(egl, "GetError")?;
            let failed = |what: &str| -> Box<dyn Error> { format!("ANGLE could not {what}: {:#x}", wrong()).into() };

            let display = display(PLATFORM_ANGLE, std::ptr::null_mut(), [PLATFORM_ANGLE_TYPE, PLATFORM_ANGLE_TYPE_METAL, NONE as isize].as_ptr());
            if display.is_null() || begin(display, std::ptr::null_mut(), std::ptr::null_mut()) == 0 {
                return Err(failed("start with Metal"));
            }
            let (mut all, mut found) = ([std::ptr::null_mut(); 64], 0);
            let wanted = [SURFACE_TYPE, WINDOW_BIT, RENDERABLE_TYPE, OPENGL_ES3_BIT, RED_SIZE, 8, GREEN_SIZE, 8, BLUE_SIZE, 8, NONE];
            if choose(display, wanted.as_ptr(), all.as_mut_ptr(), all.len() as i32, &raw mut found) == 0 || found < 1 {
                return Err(failed("find a picture format"));
            }
            // Eight bits a colour and nothing more: no depth, no stencil, no smoothed edges. The Mac's own OpenGL is asked
            // for the same, and everything was judged in it.
            let plain = |config: &*mut c_void| {
                let sizes = [RED_SIZE, GREEN_SIZE, BLUE_SIZE, DEPTH_SIZE, STENCIL_SIZE, SAMPLES].map(|what| {
                    let mut size = -1;
                    has(display, *config, what, &raw mut size);
                    size
                });
                sizes == [8, 8, 8, 0, 0, 0]
            };
            let config = all[..found as usize].iter().copied().find(plain).unwrap_or(all[0]);
            speak(OPENGL_ES_API);
            let context = context(display, config, std::ptr::null_mut(), [CONTEXT_MAJOR_VERSION, 3, NONE].as_ptr());
            if context.is_null() {
                return Err(failed("make something to draw with"));
            }
            Ok(Self {
                display,
                config,
                context,
                surface: find(egl, "CreateWindowSurface")?,
                gone: find(egl, "DestroySurface")?,
                current: find(egl, "MakeCurrent")?,
                swap: find(egl, "SwapBuffers")?,
                wait: find(egl, "SwapInterval")?,
                wrong,
                address: find(egl, "GetProcAddress")?,
            })
        }
    }

    fn failed(&self, what: &str) -> Box<dyn Error> {
        // SAFETY: only asks for a number.
        format!("ANGLE could not {what}: {:#x}", unsafe { (self.wrong)() }).into()
    }
}

unsafe fn library(file: &Path) -> Result<*mut c_void, Box<dyn Error>> {
    let path = CString::new(file.to_string_lossy().as_bytes())?;
    let library = dlopen(path.as_ptr(), NOW_FOR_ALL);
    if library.is_null() {
        let why = dlerror();
        let why = if why.is_null() { "it is not there".into() } else { CStr::from_ptr(why).to_string_lossy() };
        return Err(format!("{} does not load: {why}", file.display()).into());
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

/// Where ANGLE's libraries lie: in the app, beside the program. A test names another place, or says `no` to have the
/// Mac's own OpenGL even where they lie.
fn place() -> Option<PathBuf> {
    #[cfg(feature = "rehearsal")]
    if let Some(place) = std::env::var_os("WAVELINE_TEST_METAL") {
        return Some(PathBuf::from(place)).filter(|place| place.as_os_str() != "no");
    }
    let beside = std::env::current_exe().ok()?.parent()?.parent()?.join("Frameworks");
    beside.join("libEGL.dylib").exists().then_some(beside)
}

/// The layer of a view, which is what ANGLE draws into. A view only has one when it is asked to.
fn layer(handle: RawWindowHandle) -> Result<Retained<AnyObject>, Box<dyn Error>> {
    let RawWindowHandle::AppKit(handle) = handle else { return Err("no view".into()) };
    // SAFETY: the view belongs to a window that is open, and both are things every view can be told and asked.
    let layer: Option<Retained<AnyObject>> = unsafe {
        let view: &AnyObject = handle.ns_view.cast().as_ref();
        let _: () = msg_send![view, setWantsLayer: true];
        msg_send![view, layer]
    };
    layer.ok_or_else(|| "a view without a layer".into())
}

/// ANGLE lays a layer of its own, one that Metal draws on, into the one it was given. Left alone, that layer takes its
/// numbers for the screen's own colours, and a Mac's screen has stronger ones than the picture was judged in. It is
/// also told that nothing shows through it, which saves the Mac the looking.
fn settle(layer: &AnyObject) {
    let Some(metal) = AnyClass::get(c"CAMetalLayer") else { return };
    // SAFETY: only layers of that kind are told, in the words that kind has. The colours are let go once the layers
    // hold them.
    unsafe {
        let inside: Option<Retained<NSArray<AnyObject>>> = msg_send![layer, sublayers];
        let colours = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
        for one in inside.iter().flat_map(|all| all.iter()) {
            let one: &AnyObject = &one;
            let is: bool = msg_send![one, isKindOfClass: metal];
            if is {
                #[cfg(feature = "rehearsal")]
                let before = named(msg_send![one, colorspace]);
                let _: () = msg_send![one, setColorspace: colours.cast_const()];
                let _: () = msg_send![one, setOpaque: true];
                #[cfg(feature = "rehearsal")]
                println!("the layer Metal draws on had the colours {before} and has {}", named(msg_send![one, colorspace]));
            }
        }
        CGColorSpaceRelease(colours);
    }
}

/// What the Mac calls some colours, for a test that wants to know.
#[cfg(feature = "rehearsal")]
unsafe fn named(colours: *const Colours) -> String {
    if colours.is_null() {
        return "of the screen itself".into();
    }
    // The name is ours to let go, which happens when it is no longer needed here.
    Retained::from_raw(CGColorSpaceCopyName(colours)).map_or("without a name".into(), |name| name.to_string())
}

/// Which way is taken, with what it takes to make more places to draw on.
pub enum Config {
    Apple(glutin::config::Config),
    Metal(Angle),
}

/// What draws. It is always the one that is current.
pub enum PossiblyCurrentContext {
    Apple(glutin::context::PossiblyCurrentContext),
    Metal(Angle),
}

/// Only here so that a place to draw on is written as it is on other systems.
pub struct WindowSurface;

/// Where places to draw on come from, and the names of everything that can be drawn with.
pub enum Display {
    Apple(glutin::display::Display),
    Metal(Angle),
}

/// What a place to draw on is asked for with: the view, and how large it is.
pub struct SurfaceAttributes<Kind> {
    handle: RawWindowHandle,
    size: [NonZeroU32; 2],
    kind: PhantomData<Kind>,
}

pub struct SurfaceAttributesBuilder<Kind>(PhantomData<Kind>);

impl<Kind> SurfaceAttributesBuilder<Kind> {
    #[allow(clippy::new_without_default)]
    pub fn new() -> Self {
        Self(PhantomData)
    }

    pub fn build(self, handle: RawWindowHandle, width: NonZeroU32, height: NonZeroU32) -> SurfaceAttributes<Kind> {
        SurfaceAttributes { handle, size: [width, height], kind: PhantomData }
    }
}

/// A place to draw on: what a window shows.
pub struct Surface<Kind> {
    way: Way,
    kind: PhantomData<Kind>,
}

enum Way {
    Apple(glutin::surface::Surface<glutin::surface::WindowSurface>),
    /// The layer is kept for as long as ANGLE draws into it.
    Metal {
        angle: Angle,
        surface: *mut c_void,
        _layer: Retained<AnyObject>,
    },
}

impl Config {
    pub fn display(&self) -> Display {
        match self {
            Self::Apple(config) => Display::Apple(config.display()),
            Self::Metal(angle) => Display::Metal(*angle),
        }
    }
}

impl Display {
    /// A place to draw on in a view.
    ///
    /// # Safety
    /// The window the view is in has to stay for as long as what comes back.
    pub unsafe fn create_window_surface(&self, config: &Config, wish: &SurfaceAttributes<WindowSurface>) -> Result<Surface<WindowSurface>, Box<dyn Error>> {
        let [width, height] = wish.size;
        let way = match (self, config) {
            (Self::Apple(display), Config::Apple(config)) => {
                let wish = glutin::surface::SurfaceAttributesBuilder::<glutin::surface::WindowSurface>::new().build(wish.handle, width, height);
                Way::Apple(display.create_window_surface(config, &wish)?)
            }
            // ANGLE asks the layer how large it is, so nobody has to say.
            (Self::Metal(angle), _) => {
                let layer = layer(wish.handle)?;
                let surface = (angle.surface)(angle.display, angle.config, Retained::as_ptr(&layer).cast_mut().cast(), [NONE].as_ptr());
                if surface.is_null() {
                    return Err(angle.failed("make a place to draw on"));
                }
                settle(&layer);
                Way::Metal { angle: *angle, surface, _layer: layer }
            }
            _ => return Err("that is drawn on the other way".into()),
        };
        Ok(Surface { way, kind: PhantomData })
    }

    /// Where something that can be drawn with is found, by its name.
    pub fn get_proc_address(&self, name: &CStr) -> *const c_void {
        match self {
            Self::Apple(display) => display.get_proc_address(name),
            // SAFETY: a name that ends where it should.
            Self::Metal(angle) => unsafe { (angle.address)(name.as_ptr()) },
        }
    }

    /// All the names, for whoever draws.
    fn names(&self) -> glow::Context {
        // SAFETY: the names come from where the context that is current comes from.
        unsafe { glow::Context::from_loader_function_cstr(|name| self.get_proc_address(name)) }
    }
}

impl PossiblyCurrentContext {
    pub fn make_current<Kind>(&self, surface: &Surface<Kind>) -> Result<(), Box<dyn Error>> {
        match (self, &surface.way) {
            (Self::Apple(context), Way::Apple(surface)) => Ok(context.make_current(surface)?),
            // SAFETY: both were made by this ANGLE and are still there.
            (Self::Metal(angle), Way::Metal { surface, .. }) => match unsafe { (angle.current)(angle.display, *surface, *surface, angle.context) } {
                0 => Err(angle.failed("draw there")),
                _ => Ok(()),
            },
            _ => Err("that is drawn on the other way".into()),
        }
    }
}

impl<Kind> Surface<Kind> {
    /// The Mac's own OpenGL has to be told. ANGLE asks the layer before every picture.
    pub fn resize(&self, context: &PossiblyCurrentContext, width: NonZeroU32, height: NonZeroU32) {
        if let (Way::Apple(surface), PossiblyCurrentContext::Apple(context)) = (&self.way, context) {
            surface.resize(context, width, height);
        }
    }

    /// Whether a picture waits for the screen. ANGLE takes it for the place that is drawn on right now, which is this
    /// one wherever this is asked.
    pub fn set_swap_interval(&self, context: &PossiblyCurrentContext, interval: SwapInterval) -> Result<(), Box<dyn Error>> {
        match (&self.way, context) {
            (Way::Apple(surface), PossiblyCurrentContext::Apple(context)) => Ok(surface.set_swap_interval(context, interval)?),
            (Way::Metal { angle, .. }, _) => {
                let wait = i32::from(matches!(interval, SwapInterval::Wait(_)));
                // SAFETY: a number for the display this place belongs to.
                match unsafe { (angle.wait)(angle.display, wait) } {
                    0 => Err(angle.failed("wait for the screen")),
                    _ => Ok(()),
                }
            }
            _ => Err("that is drawn on the other way".into()),
        }
    }

    pub fn swap_buffers(&self, context: &PossiblyCurrentContext) -> Result<(), Box<dyn Error>> {
        match (&self.way, context) {
            (Way::Apple(surface), PossiblyCurrentContext::Apple(context)) => Ok(surface.swap_buffers(context)?),
            // SAFETY: the place was made by this ANGLE and is still there.
            (Way::Metal { angle, surface, .. }, _) => match unsafe { (angle.swap)(angle.display, *surface) } {
                0 => Err(angle.failed("show the picture")),
                _ => Ok(()),
            },
            _ => Err("that is drawn on the other way".into()),
        }
    }
}

impl<Kind> Drop for Surface<Kind> {
    fn drop(&mut self) {
        if let Way::Metal { angle, surface, .. } = &self.way {
            // SAFETY: made by this ANGLE, and nothing is drawn on it after this.
            unsafe { (angle.gone)(angle.display, *surface) };
        }
    }
}

fn template() -> ConfigTemplateBuilder {
    ConfigTemplateBuilder::new().with_alpha_size(0).with_depth_size(0).with_stencil_size(0)
}

fn pick(all: Box<dyn Iterator<Item = glutin::config::Config> + '_>) -> glutin::config::Config {
    all.min_by_key(|config| (!config.hardware_accelerated(), config.num_samples())).expect("a picture format")
}

/// The window, and which way is drawn in it.
pub fn window(events: &ActiveEventLoop, looks: WindowAttributes) -> Result<(Window, Config), Box<dyn Error>> {
    let Some(place) = place() else {
        let (window, config) = glutin_winit::DisplayBuilder::new().with_window_attributes(Some(looks)).build(events, template(), pick)?;
        return Ok((window.ok_or("no window")?, Config::Apple(config)));
    };
    let window = events.create_window(looks)?;
    match Angle::open(&place) {
        Ok(angle) => Ok((window, Config::Metal(angle))),
        Err(error) => {
            eprintln!("Metal does not draw here, the Mac's own OpenGL does: {error}");
            Ok((window, Config::Apple(glutin_winit::DisplayBuilder::new().build(events, template(), pick)?.1)))
        }
    }
}

/// A place to draw on in the window, what draws there, and its names twice: for the stage and for the controls.
/// Where Metal does not get that far, the Mac's own OpenGL takes over.
///
/// # Safety
/// The window has to stay for as long as what comes back.
pub unsafe fn start(
    events: &ActiveEventLoop,
    window: &Window,
    mut config: Config,
) -> Result<(Config, Surface<WindowSurface>, PossiblyCurrentContext, [glow::Context; 2]), Box<dyn Error>> {
    let handle = window.window_handle()?.as_raw();
    let size = window.inner_size();
    let side = |side: u32| NonZeroU32::new(side).unwrap_or(NonZeroU32::MIN);
    let wish = SurfaceAttributesBuilder::<WindowSurface>::new().build(handle, side(size.width), side(size.height));
    if let Config::Metal(angle) = &config {
        let (display, context) = (config.display(), PossiblyCurrentContext::Metal(*angle));
        match display.create_window_surface(&config, &wish).and_then(|surface| context.make_current(&surface).map(|()| surface)) {
            Ok(surface) => {
                let names = [display.names(), display.names()];
                said(&names[0]);
                return Ok((config, surface, context, names));
            }
            Err(error) => {
                eprintln!("Metal does not draw here, the Mac's own OpenGL does: {error}");
                config = Config::Apple(glutin_winit::DisplayBuilder::new().build(events, template(), pick)?.1);
            }
        }
    }
    let Config::Apple(apple) = &config else { return Err("no way to draw".into()) };
    let display = config.display();
    let surface = display.create_window_surface(&config, &wish)?;
    let Way::Apple(place) = &surface.way else { return Err("no way to draw".into()) };
    // A Mac has no OpenGL for phones: its own is the kind for desktops, and 4.1 is the newest it has.
    let asked = ContextAttributesBuilder::new().with_context_api(ContextApi::OpenGl(Some(Version::new(4, 1)))).build(Some(handle));
    let context = PossiblyCurrentContext::Apple(apple.display().create_context(apple, &asked)?.make_current(place)?);
    let names = [display.names(), display.names()];
    said(&names[0]);
    Ok((config, surface, context, names))
}

/// A test wants to know which way it was.
fn said(names: &glow::Context) {
    #[cfg(feature = "rehearsal")]
    {
        use glow::HasContext;
        // SAFETY: two names every OpenGL has, asked of the context that is current.
        let (version, card) = unsafe { (names.get_parameter_string(glow::VERSION), names.get_parameter_string(glow::RENDERER)) };
        println!("draws through: {version} on {card}");
    }
    #[cfg(not(feature = "rehearsal"))]
    let _ = names;
}
