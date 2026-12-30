//! The window: opens it, hands the stage a place to draw, and passes on what somebody does.

mod around;

use super::before::Before;
use super::clip::{self, Clip};
use super::clock::Clock;
// A Mac has two ways to draw. They are in a file of their own, under the names that are used here.
#[cfg(target_os = "macos")]
use super::mac::draws::{Config, PossiblyCurrentContext, Surface, SurfaceAttributesBuilder, WindowSurface};
use super::store::Store;
#[cfg(windows)]
use super::told::Told;
use crate::app::{App, Clipping, Wish};
use crate::ui::Face;
use around::Around;
use egui_winit::accesskit_winit as access;
use glow::HasContext;
#[cfg(not(target_os = "macos"))]
use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
#[cfg(not(target_os = "macos"))]
use glutin::context::{ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, PossiblyCurrentGlContext, Version};
#[cfg(not(target_os = "macos"))]
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::SwapInterval;
#[cfg(not(target_os = "macos"))]
use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, WindowSurface};
use stage::gl::{Gl, Kind, Target};
use stage::Engine;
use std::error::Error;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use studio::pace::Pace;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, NamedKey};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{CursorIcon, Fullscreen, ResizeDirection, Window, WindowId};

/// How close to the edge of the window the pointer takes hold of it, in points.
const GRIP: f64 = 6.0;
/// A desktop that has not asked for another picture for so long shows the window nowhere.
const UNASKED: Duration = Duration::from_millis(250);
/// The most dots the wallpaper is made of.
const PAPER: f64 = 1920.0 * 1080.0;
/// A picture that stands upright.
const TALL: [f64; 2] = [1080.0, 1920.0];

/// `quiet` leaves the window closed, next to the clock, until somebody asks for it.
pub fn run(given: Vec<PathBuf>, quiet: bool) -> Result<(), Box<dyn Error>> {
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut events = EventLoop::<access::Event>::with_user_event();
    #[cfg(target_os = "macos")]
    super::mac::window::prepare(&mut events);
    let events = events.build()?;
    #[cfg(target_os = "macos")]
    super::mac::clock::listen();
    events.set_control_flow(ControlFlow::Poll);
    let mut shell = Shell { open: None, failed: None, reader: events.create_proxy(), given, quiet };
    events.run_app(&mut shell)?;
    shell.failed.map_or(Ok(()), Err)
}

/// Says why it could not start, in a box of its own, because there is no window to say it in.
#[cfg(windows)]
pub fn excuse(words: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    eprintln!("{words}");
    // SAFETY: both strings outlive the call.
    unsafe { MessageBoxW(None, &HSTRING::from(words), &HSTRING::from("Waveline"), MB_OK | MB_ICONERROR) };
}

#[cfg(target_os = "macos")]
pub use super::mac::window::excuse;

#[cfg(target_os = "linux")]
pub fn excuse(words: &str) {
    eprintln!("{words}");
    // Opened from a menu, nobody reads what a program prints.
    super::bus::excuse(words);
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
pub fn excuse(words: &str) {
    eprintln!("{words}");
}

/// Another window with nothing but the picture and the name of the song, for a TV.
struct Wall {
    glow: egui_glow::EguiGlow,
    surface: Surface<WindowSurface>,
    window: Window,
}

struct Shell {
    open: Option<Open>,
    failed: Option<Box<dyn Error>>,
    /// Where a screen reader sends what it wants.
    reader: EventLoopProxy<access::Event>,
    given: Vec<PathBuf>,
    quiet: bool,
}

/// Everything there is once the window is open. What draws goes before what it draws with.
struct Open {
    app: App,
    face: Face,
    engine: Engine,
    wall: Option<Wall>,
    /// Where the picture is made when it doesn't go straight into the window: for a TV as well, or not quite as sharp.
    picture: Option<Target>,
    pace: Pace,
    /// The place it was last made for.
    fitted: [f64; 2],
    clip: Option<Clip>,
    /// The last thirty seconds, when they are kept.
    before: Option<Before>,
    /// The picture stands upright, for a video that does.
    tall: bool,
    pads: crate::pad::Pads,
    around: Around,
    /// The other window is wanted, or not any more.
    wanted: Option<bool>,
    glow: egui_glow::EguiGlow,
    /// Files over the window on Wayland, which winit says nothing about.
    #[cfg(target_os = "linux")]
    drops: Option<super::drop::Drops>,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    config: Config,
    window: Window,
    began: Instant,
    last: Instant,
    pointer: PhysicalPosition<f64>,
    grip: Option<ResizeDirection>,
    shown: bool,
    /// Something lies over all of it. A Mac says so. On Wayland it is minimized, on another desktop or behind a locked
    /// screen as well, and shows in no picture being asked for.
    covered: bool,
    /// The desktop says when the next picture is due, as on Wayland. Waiting for the screen would never end there while
    /// nobody sees the window, and the queue would stand still.
    asked: bool,
    /// When the last picture was finished.
    drawn: Instant,
    closing: bool,
    #[cfg(feature = "rehearsal")]
    script: super::rehearsal::Script,
}

impl ApplicationHandler<access::Event> for Shell {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.open.is_none() {
            match Open::new(events, &self.reader, std::mem::take(&mut self.given), self.quiet) {
                Ok(open) => self.open = Some(open),
                Err(error) => {
                    self.failed = Some(error);
                    events.exit();
                }
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(open) = &mut self.open else { return };
        if open.window.id() == id {
            open.on(event);
        } else {
            open.on_wall(&event);
        }
        self.end(events);
    }

    /// A screen reader wants to know what is here, or presses something.
    fn user_event(&mut self, _: &ActiveEventLoop, event: access::Event) {
        let Some(open) = self.open.as_mut().filter(|open| open.window.id() == event.window_id) else { return };
        match event.window_event {
            access::WindowEvent::InitialTreeRequested => {
                open.glow.egui_ctx.enable_accesskit();
                open.face.read = true;
            }
            access::WindowEvent::ActionRequested(wish) => open.glow.egui_winit.on_accesskit_action_request(wish),
            access::WindowEvent::AccessibilityDeactivated => {
                open.glow.egui_ctx.disable_accesskit();
                open.face.read = false;
            }
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(open) = &mut self.open {
            open.build(events);
            open.look_around();
            open.covered |= unasked(open.asked && open.shown, open.drawn.elapsed());
            #[cfg(target_os = "linux")]
            if let Some(places) = open.drops.as_mut().map(|drops| drops.look()).filter(|places| !places.is_empty()) {
                open.app.dropped(places);
            }
            // A window nobody can see is never asked to draw.
            let seen = open.shown && open.in_sight();
            if seen {
                open.window.request_redraw();
            } else {
                open.draw();
            }
            if open.asked {
                // Until the picture is due there is nothing to do, except to notice that nobody wants one.
                events.set_control_flow(if seen { ControlFlow::WaitUntil(open.drawn + UNASKED) } else { ControlFlow::Poll });
            }
        }
        self.end(events);
    }

    /// A Mac ends an app without asking its window: from the Dock, or when somebody signs out. What it remembers is
    /// still written down.
    #[cfg(target_os = "macos")]
    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(open) = self.open.as_mut().filter(|open| !open.closing) {
            open.app.close();
        }
    }
}

impl Shell {
    /// Closes everything once somebody wants that.
    fn end(&mut self, events: &ActiveEventLoop) {
        let Some(open) = self.open.as_mut().filter(|open| open.closing) else { return };
        open.window.set_visible(false);
        // Fifteen seconds somebody waited for are not thrown away.
        if let Some(clip) = open.clip.take() {
            clip.wait();
        }
        open.app.close();
        open.leave();
        open.move_in();
        events.exit();
    }
}

impl Open {
    fn new(events: &ActiveEventLoop, reader: &EventLoopProxy<access::Event>, given: Vec<PathBuf>, quiet: bool) -> Result<Self, Box<dyn Error>> {
        // A test may ask for another size, such as 800x600.
        let asked = std::env::var("WAVELINE_TEST_SIZE").ok().filter(|_| cfg!(feature = "rehearsal"));
        let asked = asked.and_then(|size| size.split_once('x').and_then(|(x, y)| Some(LogicalSize::new(x.parse().ok()?, y.parse().ok()?))));
        let size = asked.unwrap_or(LogicalSize::new(1440.0, 900.0));
        let looks = Window::default_attributes()
            .with_title("Waveline")
            .with_inner_size(size)
            .with_min_inner_size(around::LEAST)
            .with_decorations(false)
            .with_window_icon(Some(icon()?))
            // It comes up with its first picture, not as an empty box.
            .with_visible(false);
        #[cfg(windows)]
        let looks = {
            use winit::platform::windows::WindowAttributesExtWindows;
            looks.with_undecorated_shadow(true).with_drag_and_drop(true)
        };
        #[cfg(target_os = "macos")]
        let looks = super::mac::window::looks(looks);
        #[cfg(target_os = "linux")]
        let looks = {
            use winit::platform::startup_notify::{reset_activation_token_env, EventLoopExtStartupNotify, WindowAttributesExtStartupNotify};
            // Whoever started it may have it in front, and stops showing that it is on its way.
            let token = events.read_token_from_env();
            reset_activation_token_env();
            let looks = named(looks);
            if let Some(token) = token {
                looks.with_activation_token(token)
            } else {
                looks
            }
        };
        #[cfg(not(target_os = "macos"))]
        let (window, config) = {
            let template = ConfigTemplateBuilder::new().with_alpha_size(0).with_depth_size(0).with_stencil_size(0);
            let (window, config) = glutin_winit::DisplayBuilder::new()
                .with_window_attributes(Some(looks))
                .build(events, template, |all| all.min_by_key(|config| (!config.hardware_accelerated(), config.num_samples())).expect("a picture format"))?;
            (window.ok_or("no window")?, config)
        };
        #[cfg(target_os = "macos")]
        let (window, config) = super::mac::draws::window(events, looks)?;
        #[cfg(target_os = "macos")]
        super::mac::window::settle(&window);
        let store = Store::new();
        let kept = store.settings().own.window.filter(|_| asked.is_none());
        // Where it was last time, as long as that place is still there.
        #[cfg(not(target_os = "linux"))]
        let kept = kept.filter(|[x, y, wide, _]| super::backdrop::room([x + wide / 2, y + 20]).is_some());
        #[cfg(target_os = "linux")]
        let kept = kept.filter(|kept| fits(*kept, &window));
        match kept {
            #[cfg(target_os = "linux")]
            Some([_, _, wide, high]) if window.outer_position().is_err() => {
                let _ = window.request_inner_size(LogicalSize::new(wide, high));
            }
            Some([x, y, wide, high]) => {
                window.set_outer_position(PhysicalPosition::new(x, y));
                let _ = window.request_inner_size(PhysicalSize::new(wide.max(1) as u32, high.max(1) as u32));
            }
            None => middle(&window),
        }
        let size = window.inner_size();
        #[cfg(not(target_os = "macos"))]
        let (surface, context, load) = {
            let handle = window.window_handle()?.as_raw();
            let display = config.display();
            let wish = ContextAttributesBuilder::new().with_context_api(kind()).build(Some(handle));
            // SAFETY: the window is kept with the context and the surface, and dropped after both.
            unsafe {
                let surface = display
                    .create_window_surface(&config, &SurfaceAttributesBuilder::<WindowSurface>::new().build(handle, whole(size.width), whole(size.height)))?;
                let context = display.create_context(&config, &wish)?.make_current(&surface)?;
                let load = || glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name));
                (surface, context, [load(), load()])
            }
        };
        // SAFETY: the window is kept with the context and the surface, and dropped after both.
        #[cfg(target_os = "macos")]
        let (config, surface, context, load) = unsafe { super::mac::draws::start(events, &window, config)? };
        let told = matches!(window.window_handle()?.as_raw(), winit::raw_window_handle::RawWindowHandle::Wayland(_));
        let _ = surface.set_swap_interval(&context, if told { SwapInterval::DontWait } else { SwapInterval::Wait(NonZeroU32::MIN) });
        let [stage, controls] = load;
        old(stage.version().major, stage.version().minor)?;
        // What the Finder opened it with comes another way than what is written behind its name.
        #[cfg(target_os = "macos")]
        let given: Vec<PathBuf> = given.into_iter().chain(super::mac::clock::given()).collect();
        let mut app = App::new(store, given);
        #[cfg(windows)]
        if let winit::raw_window_handle::RawWindowHandle::Win32(window) = window.window_handle()?.as_raw() {
            // A test must not take the music keys away from somebody who is listening, unless that is the test.
            if !cfg!(feature = "rehearsal") || std::env::var_os("WAVELINE_TEST_KEYS").is_some() {
                match Told::new(window.hwnd.get()) {
                    Ok(told) => app.told = Some(told),
                    Err(error) => eprintln!("the keys for music do not work: {error}"),
                }
            }
        }
        let test = cfg!(feature = "rehearsal");
        let asks = |name: &str| !test || std::env::var_os(name).is_some();
        #[cfg(target_os = "linux")]
        if asks("WAVELINE_TEST_KEYS") {
            app.told = super::told::Told::new();
        }
        let clock = if asks("WAVELINE_TEST_CLOCK") { Clock::new(asks("WAVELINE_TEST_KEYS")) } else { None };
        #[cfg(windows)]
        {
            app.home.starts = super::install::starts();
        }
        app.home.keys = clock.as_ref().map(|clock| clock.keys).unwrap_or_default();
        let around = Around::new(clock, quiet, app.show.settings.own.backdrop, &mut app.home);
        let mut engine = Engine::new(stage, app.reader(), Box::new(crate::app::chance(0x9e37_79b9_7f4a_7c15)));
        engine.set_size(f64::from(size.width), f64::from(size.height));
        let mut glow = egui_glow::EguiGlow::new(events, Arc::new(controls), None, None, true);
        glow.egui_winit.init_accesskit(events, &window, reader.clone());
        #[cfg(feature = "rehearsal")]
        super::rehearsal::Reader::follow(&glow.egui_ctx);
        crate::theme::fonts(&glow.egui_ctx);
        let face = Face::new();
        let now = Instant::now();
        Ok(Self {
            app,
            face,
            engine,
            wall: None,
            picture: None,
            pace: Pace::default(),
            fitted: [f64::from(size.width.max(1)), f64::from(size.height.max(1))],
            clip: None,
            before: None,
            tall: false,
            pads: crate::pad::Pads::new(),
            around,
            wanted: None,
            glow,
            #[cfg(target_os = "linux")]
            drops: super::drop::Drops::new(&window),
            surface,
            context,
            config,
            window,
            began: now,
            last: now,
            pointer: PhysicalPosition::default(),
            grip: None,
            shown: false,
            covered: false,
            asked: told,
            drawn: now,
            closing: false,
            #[cfg(feature = "rehearsal")]
            script: super::rehearsal::Script::new(),
        })
    }

    fn on(&mut self, event: WindowEvent) {
        match &event {
            WindowEvent::RedrawRequested => {
                // Whoever asks for a picture shows it.
                self.covered &= !self.asked;
                return self.draw();
            }
            WindowEvent::CloseRequested => self.close(),
            WindowEvent::Occluded(covered) => {
                self.covered = *covered;
                #[cfg(feature = "rehearsal")]
                println!("covered: {covered}");
                #[cfg(all(feature = "rehearsal", target_os = "macos"))]
                println!("{}", super::mac::window::sight(&self.window));
            }
            WindowEvent::Moved(_) => self.remember(),
            WindowEvent::Resized(PhysicalSize { width, height }) => {
                if let (Some(width), Some(height)) = (NonZeroU32::new(*width), NonZeroU32::new(*height)) {
                    self.surface.resize(&self.context, width, height);
                    self.fit();
                    self.remember();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.pointer = *position;
                self.grip = self.grip();
                if let Some(grip) = self.grip {
                    self.window.set_cursor(CursorIcon::from(grip));
                }
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Left, .. } => {
                if let Some(grip) = self.grip {
                    let _ = self.window.drag_resize_window(grip);
                    return;
                }
            }
            _ => {}
        }
        let _ = self.glow.on_window_event(&self.window, &event);
    }

    /// The size of the largest place the picture goes to: the window or the TV, and the desktop.
    fn place(&self) -> [f64; 2] {
        if self.tall {
            return TALL;
        }
        let wall = self.wall_in_sight();
        let size = wall.map_or(&self.window, |wall| &wall.window).inner_size();
        let mut all = vec![];
        if wall.is_some() || self.in_sight() {
            all.push([size.width.max(1), size.height.max(1)].map(f64::from));
        }
        if let Some(backdrop) = self.around.backdrop.as_ref().filter(|backdrop| backdrop.seen() || all.is_empty()) {
            // It is there all day long, so it must never cost much: behind the icons fewer dots do.
            let [width, height] = backdrop.size();
            let scale = (PAPER / (width * height)).sqrt().min(1.0);
            all.push([width, height].map(|side| (side * scale).round()));
        }
        all.into_iter().max_by(|a, b| (a[0] * a[1]).total_cmp(&(b[0] * b[1]))).unwrap_or(self.fitted)
    }

    /// The picture is made in that size, or in a smaller one that the graphics card can keep up with.
    fn fit(&mut self) {
        let place = self.place();
        self.fitted = place;
        let size = self.pace.size(place);
        self.picture = (self.wall.is_some() || self.around.backdrop.is_some() || self.tall || size != place)
            .then(|| Target::new(&self.engine.gl(), size[0], size[1], Kind::Plain));
        self.engine.screen = self.picture.as_ref().map(|picture| picture.fbo);
        self.engine.set_size(size[0], size[1]);
    }

    /// Opens or closes the other window. Only possible between two pictures.
    fn build(&mut self, events: &ActiveEventLoop) {
        match self.wanted.take() {
            Some(true) if self.wall.is_none() => match self.hang(events) {
                Ok((wall, elsewhere)) => {
                    self.wall = Some(wall);
                    self.app.say(if elsewhere {
                        "On the other screen now. Everything else stays here."
                    } else {
                        "Drag that window to your TV, then press F in it to fill the screen."
                    });
                }
                Err(_) => self.app.say("The other window could not be opened."),
            },
            Some(false) => {
                if let Some(mut wall) = self.wall.take() {
                    // What it drew with has to go while there is still a place to draw.
                    let _ = self.context.make_current(&wall.surface);
                    wall.glow.destroy();
                }
            }
            _ => return,
        }
        // Two windows can't both wait for their screens: the TV sets the pace.
        let pace = if self.wall.is_some() || self.asked { SwapInterval::DontWait } else { SwapInterval::Wait(NonZeroU32::MIN) };
        let _ = self.context.make_current(&self.surface);
        let _ = self.surface.set_swap_interval(&self.context, pace);
        self.app.show.wall = self.wall.is_some();
        self.fit();
    }

    fn hang(&mut self, events: &ActiveEventLoop) -> Result<(Wall, bool), Box<dyn Error>> {
        let here = self.window.current_monitor();
        let other = events.available_monitors().find(|monitor| Some(monitor) != here.as_ref());
        let elsewhere = other.is_some();
        let looks = Window::default_attributes()
            .with_title("Waveline on another screen")
            .with_inner_size(LogicalSize::new(960.0, 540.0))
            .with_window_icon(Some(icon()?))
            .with_fullscreen(other.map(|monitor| Fullscreen::Borderless(Some(monitor))));
        #[cfg(target_os = "macos")]
        let looks = super::mac::window::looks(looks);
        #[cfg(target_os = "linux")]
        let looks = named(looks);
        let window = events.create_window(looks)?;
        // The same colours as in the first window, on a screen that could show stronger ones.
        #[cfg(target_os = "macos")]
        super::mac::window::settle(&window);
        let handle = window.window_handle()?.as_raw();
        let size = window.inner_size();
        let display = self.config.display();
        // SAFETY: the window is kept with the surface and dropped after it.
        let surface = unsafe {
            display
                .create_window_surface(&self.config, &SurfaceAttributesBuilder::<WindowSurface>::new().build(handle, whole(size.width), whole(size.height)))?
        };
        self.context.make_current(&surface)?;
        let _ = surface.set_swap_interval(&self.context, if self.asked { SwapInterval::DontWait } else { SwapInterval::Wait(NonZeroU32::MIN) });
        // SAFETY: the names come from the display the context belongs to.
        let gl = unsafe { glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name)) };
        let glow = egui_glow::EguiGlow::new(events, Arc::new(gl), None, None, true);
        crate::theme::fonts(&glow.egui_ctx);
        Ok((Wall { glow, surface, window }, elsewhere))
    }

    fn on_wall(&mut self, event: &WindowEvent) {
        let Some(wall) = &mut self.wall else { return };
        match event {
            WindowEvent::CloseRequested => self.wanted = Some(false),
            WindowEvent::Resized(PhysicalSize { width, height }) => {
                if let (Some(width), Some(height)) = (NonZeroU32::new(*width), NonZeroU32::new(*height)) {
                    wall.surface.resize(&self.context, width, height);
                    self.fit();
                }
            }
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key: key, state: ElementState::Pressed, repeat: false, .. }, .. } => {
                let full = wall.window.fullscreen().is_some();
                match key {
                    Key::Named(NamedKey::Escape) if !full => self.wanted = Some(false),
                    Key::Named(NamedKey::Escape) => wall.window.set_fullscreen(None),
                    Key::Character(letter) if letter.eq_ignore_ascii_case("f") => {
                        wall.window.set_fullscreen((!full).then_some(Fullscreen::Borderless(None)));
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    /// Starts a video, or ends the one that is being made.
    fn clip(&mut self) {
        if let Some(clip) = &mut self.clip {
            return clip.finish();
        }
        self.tall = self.app.show.settings.own.tall;
        self.fit();
        let size = self.place();
        // Only a song of one's own is heard in it.
        let sound = self.app.is_own().then(|| self.app.songs.player.record());
        let made = clip::place(&self.app.clip_title())
            .ok_or_else(|| "there is no folder for videos".to_string())
            .and_then(|place| Clip::new(self.engine.gl(), size, sound, place).map_err(|error| error.to_string()));
        match made {
            Ok(clip) => {
                self.clip = Some(clip);
                if self.app.show.strobe {
                    self.app.say("The strobe rests while a clip is made.");
                }
            }
            Err(why) => {
                self.tall = false;
                self.app.clipped(Err(why), false);
            }
        }
    }

    /// Gives the video the picture there is, if there is one.
    fn film(&mut self, picture: Option<(Option<glow::Framebuffer>, [i32; 2])>, now: Instant) {
        let Some(clip) = &mut self.clip else { return };
        match picture {
            Some((from, size)) => clip.take(from, size, now),
            None if clip.left(now) == Some(0.0) => clip.finish(),
            None => {}
        }
        self.app.clip = Some(clip.left(now).map_or(Clipping::Saving, Clipping::Left));
        if let Some(done) = clip.done() {
            let silent = clip.silent;
            (self.clip, self.app.clip, self.tall) = (None, None, false);
            self.app.clipped(done.map(Some), silent);
        }
    }

    /// The window on the other screen, unless it is minimized: then it has no size, and no screen to wait for.
    fn wall_in_sight(&self) -> Option<&Wall> {
        self.wall.as_ref().filter(|wall| {
            let size = wall.window.inner_size();
            size.width > 0 && size.height > 0 && wall.window.is_minimized() != Some(true)
        })
    }

    /// The same picture in the other window, with the name of a song as it begins.
    fn draw_wall(&mut self) {
        if self.wall_in_sight().is_none() {
            return;
        }
        let Some(wall) = &mut self.wall else { return };
        if self.context.make_current(&wall.surface).is_err() {
            return;
        }
        let size = <[u32; 2]>::from(wall.window.inner_size());
        if let Some(picture) = &self.picture {
            lay(&self.engine.gl(), picture, size.map(|side| side as i32));
        }
        let app = &self.app;
        wall.glow.run(&wall.window, |ui| {
            #[cfg(target_os = "macos")]
            super::mac::letters::first(ui);
            let screen = ui.max_rect();
            crate::ui::title(app, ui, screen, true, None);
        });
        wall.glow.paint(&wall.window);
        #[cfg(feature = "rehearsal")]
        self.script.wall(wall.glow.painter.gl(), size);
        wall.window.set_cursor_visible(wall.window.fullscreen().is_none());
        // On a Mac the waiting belongs to what draws and not to the window, so it is said again before each of them.
        #[cfg(target_os = "macos")]
        let _ = wall.surface.set_swap_interval(&self.context, SwapInterval::Wait(NonZeroU32::MIN));
        let _ = wall.surface.swap_buffers(&self.context);
        let _ = self.context.make_current(&self.surface);
    }

    /// Which side of the window the pointer has hold of. The system only does this for windows with a frame.
    fn grip(&self) -> Option<ResizeDirection> {
        use ResizeDirection as To;
        if self.window.is_decorated() || self.window.is_maximized() || self.window.fullscreen().is_some() {
            return None;
        }
        let size = self.window.inner_size();
        let near = GRIP * self.window.scale_factor();
        let (x, y) = (self.pointer.x, self.pointer.y);
        let (left, right) = (x < near, x > f64::from(size.width) - near);
        let (top, bottom) = (y < near, y > f64::from(size.height) - near);
        match (left, right, top, bottom) {
            (true, _, true, _) => Some(To::NorthWest),
            (_, true, true, _) => Some(To::NorthEast),
            (true, _, _, true) => Some(To::SouthWest),
            (_, true, _, true) => Some(To::SouthEast),
            (true, ..) => Some(To::West),
            (_, true, ..) => Some(To::East),
            (_, _, true, _) => Some(To::North),
            (_, _, _, true) => Some(To::South),
            _ => None,
        }
    }

    fn draw(&mut self) {
        let size = self.window.inner_size();
        let hidden = !self.in_sight();
        // Out of sight there is nothing to draw, and no screen to wait for either.
        if hidden && self.wall_in_sight().is_none() && !self.around.behind() {
            self.around.breathe(if self.around.lamps.is_some() { 30.0 } else { 20.0 });
            let now = Instant::now();
            let dt = (now - self.last).as_secs_f64().min(0.1);
            self.last = now;
            // The music and the queue go on, and it still has to know whether it is quiet.
            self.engine.listen((now - self.began).as_secs_f64() * 1000.0, dt);
            self.app.update(&mut self.engine);
            self.film(None, now);
            self.look_back(None, now);
            self.wishes();
            return;
        }
        if (self.picture.is_none() && self.around.backdrop.is_some()) || self.place() != self.fitted {
            self.fit();
        }
        let now = Instant::now();
        let (at, took) = ((now - self.began).as_secs_f64() * 1000.0, (now - self.last).as_secs_f64());
        let dt = if self.app.show.settings.held { 0.0 } else { took.min(0.1) };
        self.last = now;
        // A scene that is still being made ready says nothing about how quick the computer is, and nothing in a clip
        // changes its size.
        if self.clip.is_none() && self.app.is_on() && self.app.show.settled() && self.pace.push(at, took * 1000.0) {
            self.fit();
        }
        self.engine.step(at, dt);
        if self.picture.is_none() && self.engine.bare() {
            // Before the first scene is ready the stage draws nothing, and the window is black rather than whatever the
            // graphics card had lying there.
            let gl = self.engine.gl();
            // SAFETY: the window's own picture of the context that is current.
            unsafe {
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                gl.disable(glow::SCISSOR_TEST);
                gl.clear_color(0.0, 0.0, 0.0, 1.0);
                gl.clear(glow::COLOR_BUFFER_BIT);
            }
        }
        self.app.update(&mut self.engine);
        let from = match &self.picture {
            Some(picture) => (Some(picture.fbo), [picture.width, picture.height]),
            None => (None, [size.width as i32, size.height as i32]),
        };
        self.film(Some(from), now);
        self.look_back(Some(from), now);
        // A video of a strobe would reach people nobody has asked.
        self.app.show.calm = self.clip.is_some() || self.before.is_some();
        self.draw_wall();
        if let (Some(backdrop), Some(picture), true) = (&self.around.backdrop, &self.picture, self.around.behind()) {
            let gl = self.engine.gl();
            backdrop.draw(&self.context, |size| {
                lay(&gl, picture, size);
                #[cfg(feature = "rehearsal")]
                self.script.paper(&gl, size.map(|side| side as u32));
            });
            let _ = self.context.make_current(&self.surface);
        }
        if hidden {
            self.wishes();
            if self.wall_in_sight().is_none() || self.asked {
                // Without music it only drifts.
                let calm = !self.app.is_on() || self.app.silent > 10.0;
                self.around.breathe(if calm || sips() { 30.0 } else { 60.0 });
            }
            return;
        }
        if let Some(picture) = &self.picture {
            let size = [size.width as i32, size.height as i32];
            if self.tall {
                stand(&self.engine.gl(), picture, size);
            } else {
                lay(&self.engine.gl(), picture, size);
            }
        }

        #[cfg(feature = "rehearsal")]
        self.script.play(self.glow.egui_winit.egui_input_mut());
        // A controller in the hands of somebody who plays a game is not a remote control.
        let mine = self.window.has_focus() || self.wall.as_ref().is_some_and(|wall| wall.window.has_focus());
        for what in self.pads.pressed(mine) {
            self.app.run(what);
        }
        let input = self.glow.egui_winit.egui_input();
        self.app.dropping = !input.hovered_files.is_empty();
        #[cfg(target_os = "linux")]
        {
            self.app.dropping |= self.drops.as_ref().is_some_and(|drops| drops.hovers());
        }
        let places: Vec<_> = input.dropped_files.iter().map(|file| file.path().to_path_buf()).collect();
        if !places.is_empty() {
            self.app.dropped(places);
        }
        let (app, face) = (&mut self.app, &mut self.face);
        self.glow.run(&self.window, |ui| {
            #[cfg(target_os = "macos")]
            super::mac::letters::first(ui);
            face.show(app, ui);
        });
        self.glow.paint(&self.window);
        self.wishes();
        if let Some(grip) = self.grip {
            self.window.set_cursor(CursorIcon::from(grip));
        }
        self.window.set_cursor_visible(!self.face.sleeps());
        #[cfg(feature = "rehearsal")]
        {
            let wrong = unsafe { self.glow.painter.gl().get_error() };
            self.closing |= self.script.after(self.glow.painter.gl(), size.into(), wrong);
        }
        #[cfg(target_os = "macos")]
        if self.wall.is_some() {
            let _ = self.surface.set_swap_interval(&self.context, SwapInterval::DontWait);
        }
        if self.asked {
            self.window.pre_present_notify();
        }
        let _ = self.surface.swap_buffers(&self.context);
        // With a second window only that one waits for its screen. Minimized it waits for nothing.
        if self.wall.is_some() && self.wall_in_sight().is_none() && !self.asked {
            self.around.breathe(60.0);
        }
        self.drawn = Instant::now();
        if !self.shown {
            self.shown = true;
            self.window.set_visible(true);
        }
    }

    /// What only the window can do.
    fn wishes(&mut self) {
        for wish in std::mem::take(&mut self.app.wishes) {
            let full = self.window.fullscreen().is_some();
            let to = match wish {
                Wish::FullScreen(to) => to,
                Wish::ToggleFullScreen => !full,
                Wish::Wall(open) => {
                    self.wanted = Some(open);
                    continue;
                }
                // The app hears Spotify itself.
                Wish::Music => continue,
                Wish::Home => {
                    self.app.leave();
                    continue;
                }
                Wish::Clip => {
                    self.clip();
                    continue;
                }
                Wish::Small => {
                    self.small();
                    continue;
                }
                Wish::Close => {
                    self.close();
                    continue;
                }
                Wish::Before => {
                    self.save_before();
                    continue;
                }
                Wish::Starts(on) => {
                    self.starts(on);
                    continue;
                }
                Wish::Renew => {
                    self.renew(super::newer::After::Open);
                    continue;
                }
                Wish::Bar => {
                    #[cfg(target_os = "macos")]
                    super::mac::window::bar(&self.window);
                    continue;
                }
            };
            if to != full {
                if to && self.app.home.small {
                    self.small();
                }
                self.window.set_fullscreen(to.then_some(Fullscreen::Borderless(None)));
            }
        }
    }

    /// Takes down what is outside the window, while there is still something to draw with.
    fn leave(&mut self) {
        let _ = self.context.make_current(&self.surface);
        (self.around.backdrop, self.around.clock, self.around.lamps) = (None, None, None);
        #[cfg(target_os = "linux")]
        super::bus::tidy();
    }
}

/// Whether a window that is only drawn when the desktop asks for it can't be seen any more.
fn unasked(waits: bool, since: Duration) -> bool {
    waits && since >= UNASKED
}

/// Shows a finished picture in the window that is drawn to.
fn lay(gl: &Gl, picture: &Target, size: [i32; 2]) {
    cover(gl, Some(picture.fbo), [picture.width, picture.height], None, size);
    // SAFETY: a number for the context that is current.
    unsafe { gl.viewport(0, 0, size[0], size[1]) };
}

/// Shows all of a picture that stands upright, the way it will be in the video, with nothing beside it.
fn stand(gl: &Gl, picture: &Target, [width, height]: [i32; 2]) {
    let scale = (f64::from(width) / f64::from(picture.width)).min(f64::from(height) / f64::from(picture.height));
    let [wide, high] = [picture.width, picture.height].map(|side| (f64::from(side) * scale).round() as i32);
    let (left, low) = ((width - wide) / 2, (height - high) / 2);
    // SAFETY: plain copying from one place of this context to another.
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.disable(glow::SCISSOR_TEST);
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(glow::COLOR_BUFFER_BIT);
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(picture.fbo));
        gl.blit_framebuffer(0, 0, picture.width, picture.height, left, low, left + wide, low + high, glow::COLOR_BUFFER_BIT, glow::LINEAR);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.viewport(0, 0, width, height);
    }
}

/// Copies a picture so that it fills another place; what is too much is cut off evenly.
pub fn cover(gl: &Gl, from: Option<glow::Framebuffer>, [wide, high]: [i32; 2], to: Option<glow::Framebuffer>, [width, height]: [i32; 2]) {
    let scale = (f64::from(width) / f64::from(wide)).max(f64::from(height) / f64::from(high));
    let (across, up) = ((f64::from(width) / scale).round() as i32, (f64::from(height) / scale).round() as i32);
    let (left, low) = ((wide - across) / 2, (high - up) / 2);
    // SAFETY: plain copying from one place of this context to another.
    unsafe {
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, from);
        gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, to);
        gl.disable(glow::SCISSOR_TEST);
        gl.blit_framebuffer(left, low, left + across, low + up, 0, 0, width, height, glow::COLOR_BUFFER_BIT, glow::LINEAR);
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
    }
}

fn whole(value: u32) -> NonZeroU32 {
    NonZeroU32::new(value).unwrap_or(NonZeroU32::MIN)
}

/// The OpenGL to ask for: the kind for phones, which everything here is written in. A Mac asks in a file of its own.
#[cfg(not(target_os = "macos"))]
fn kind() -> ContextApi {
    ContextApi::Gles(Some(Version::new(3, 0)))
}

fn icon() -> Result<winit::window::Icon, Box<dyn Error>> {
    let icon = image::load_from_memory(include_bytes!("../../icons/icon.png"))?.to_rgba8();
    let (width, height) = icon.dimensions();
    Ok(winit::window::Icon::from_rgba(icon.into_raw(), width, height)?)
}

/// No larger than the screen it opens on, and in the middle of it.
fn middle(window: &Window) {
    let Some(screen) = window.current_monitor().or_else(|| window.primary_monitor()) else { return };
    let (room, size) = (screen.size(), window.outer_size());
    let fits = PhysicalSize::new(size.width.min(room.width * 9 / 10), size.height.min(room.height * 17 / 20));
    if fits != size {
        let _ = window.request_inner_size(fits);
    }
    let (x, y) = ((room.width - fits.width.min(room.width)) / 2, (room.height - fits.height.min(room.height)) / 2);
    window.set_outer_position(PhysicalPosition::new(screen.position().x + x as i32, screen.position().y + y as i32));
}

/// The computer runs on its battery.
#[cfg(windows)]
fn sips() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut now = SYSTEM_POWER_STATUS::default();
    // SAFETY: only writes into `now`.
    unsafe { GetSystemPowerStatus(&raw mut now) }.is_ok() && now.ACLineStatus == 0
}

#[cfg(target_os = "macos")]
use super::mac::window::{awake, sips};

#[cfg(not(any(windows, target_os = "macos")))]
fn sips() -> bool {
    false
}

/// Nobody touches the computer while they watch, so it must not go to sleep over it.
#[cfg(windows)]
fn awake(dark: bool) {
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::Win32::System::Power::{SetThreadExecutionState, ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED};
    static WAS: AtomicBool = AtomicBool::new(false);
    if WAS.swap(dark, Ordering::Relaxed) != dark {
        let what = if dark { ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS };
        // SAFETY: only tells Windows what this thread needs.
        unsafe { SetThreadExecutionState(what) };
    }
}

#[cfg(target_os = "linux")]
use super::bus::awake;

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn awake(_: bool) {}

/// The name of the file in the applications menu. By it the desktop finds the icon, and knows whose window this is.
#[cfg(target_os = "linux")]
fn named(looks: winit::window::WindowAttributes) -> winit::window::WindowAttributes {
    // The same call goes to X11 and to Wayland.
    winit::platform::wayland::WindowAttributesExtWayland::with_name(looks, "dev.saake.Waveline", "waveline")
}

/// Windows without a driver for its graphics card only has OpenGL 1.1, and gives it without a word. The first thing it
/// does not know would end the program.
fn old(major: u32, minor: u32) -> Result<(), String> {
    if major < 3 {
        return Err(format!("the graphics driver here only has OpenGL {major}.{minor}, and Waveline needs 3.0"));
    }
    Ok(())
}

/// Where a window goes back to: where it was, or into the middle of the screen it is on now when that one is gone.
fn back(was: [i32; 4], screens: &[[i32; 4]], here: Option<[i32; 4]>) -> [i32; 4] {
    let Some([left, top, width, height]) = here.filter(|_| !screens.iter().any(|screen| under(was, *screen))) else { return was };
    let (wide, high) = (was[2].min(width), was[3].min(height));
    [left + (width - wide) / 2, top + (height - high) / 2, wide, high]
}

/// Whether the top of a window is on a screen, both given by their corner and their size.
fn under([x, y, wide, _]: [i32; 4], [left, top, width, height]: [i32; 4]) -> bool {
    (left..left + width).contains(&(x + wide / 2)) && (top..top + height).contains(&(y + 20))
}

/// A Mac gives the corner of each screen in that screen's own pixels. Only points form one desktop.
#[cfg(any(target_os = "macos", test))]
fn points(bounds: [i32; 4], scale: f64) -> [i32; 4] {
    bounds.map(|value| (f64::from(value) / scale).round() as i32)
}

fn extent(screen: &winit::monitor::MonitorHandle) -> [i32; 4] {
    let (at, size) = (screen.position(), screen.size().cast::<i32>());
    let bounds = [at.x, at.y, size.width, size.height];
    #[cfg(target_os = "macos")]
    let bounds = points(bounds, screen.scale_factor());
    bounds
}

/// Whether the window can be as it was: its top on a screen that is still there, or, where nobody learns where a window
/// is, no larger than the largest screen.
#[cfg(target_os = "linux")]
fn fits([x, y, wide, high]: [i32; 4], window: &Window) -> bool {
    if wide < around::LEAST.width as i32 || high < around::LEAST.height as i32 {
        return false;
    }
    let places = window.outer_position().is_ok();
    window.available_monitors().any(|screen| {
        let screen = extent(&screen);
        if places {
            under([x, y, wide, high], screen)
        } else {
            wide <= screen[2] && high <= screen[3]
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_driver_that_is_too_old_is_named() {
        assert!(old(1, 1).is_err_and(|why| why.contains("1.1")) && old(2, 1).is_err());
        assert!(old(3, 0).is_ok() && old(4, 1).is_ok());
    }

    #[test]
    fn the_large_window_keeps_its_points_across_screens() {
        let retina = points([0, 0, 3200, 2000], 2.0);
        let other = points([-1920, 0, 1920, 1200], 1.0);
        let old = points([-1800, 60, 1280, 900], 1.0);
        assert_eq!(back(old, &[retina, other], Some(retina)), [-1800, 60, 1280, 900]);
        assert_eq!(back(old, &[retina], Some(retina)), [160, 50, 1280, 900]);
        assert_eq!(back(points([80, 100, 2560, 1800], 2.0), &[retina, other], Some(other)), [40, 50, 1280, 900]);
    }

    #[test]
    fn a_window_comes_back_to_a_screen_that_is_there() {
        let (here, beside) = ([0, 0, 1920, 1080], [1920, 0, 2560, 1440]);
        let was = [2100, 100, 1280, 900];
        assert_eq!(back(was, &[here, beside], Some(here)), was);
        // The other screen was pulled out.
        assert_eq!(back(was, &[here], Some(here)), [320, 90, 1280, 900]);
        assert_eq!(back([2100, 100, 2400, 1300], &[here], Some(here)), [0, 0, 1920, 1080]);
        // On Wayland nobody knows where anything is.
        assert_eq!(back([0, 0, 1280, 900], &[here], None), [0, 0, 1280, 900]);
    }
}
