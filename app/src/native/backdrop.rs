//! The picture behind the icons of the desktop, on every screen.
//!
//! Windows has no door for this. The desktop is a window called `Progman`, with the icons in a window inside it, and
//! there are two ways it can be put together. In newer ones the wallpaper lies inside `Progman` as well, right under the
//! icons, and so must this. In older ones a window of its own appears for the wallpaper once `Progman` is asked for it.

use std::time::{Duration, Instant};

/// How often it looks whether anything about the desktop has changed.
const LOOK: Duration = Duration::from_millis(700);

/// A window as far as it matters here.
#[derive(Clone, Debug, PartialEq)]
struct Seen {
    window: isize,
    /// Zero for one that stands alone.
    parent: isize,
    kind: String,
    /// It has no picture of its own, only those of the windows in it. That is how a new desktop can be told from an old one.
    bare: bool,
}

/// Where a picture goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Hook {
    parent: isize,
    /// The icons, when they are in the same window: it goes right under them.
    under: Option<isize>,
}

/// `all` has the windows that stand alone from front to back, and the ones inside them.
fn hook(all: &[Seen]) -> Option<Hook> {
    let icons = all.iter().find(|one| one.kind == "SHELLDLL_DefView")?;
    let host = all.iter().position(|one| one.window == icons.parent)?;
    if all[host].kind == "Progman" && all[host].bare {
        return Some(Hook { parent: icons.parent, under: Some(icons.window) });
    }
    // The one for the wallpaper is the next of its kind behind the one with the icons.
    let behind = all[host + 1..].iter().find(|one| one.parent == 0 && one.kind == "WorkerW")?;
    Some(Hook { parent: behind.window, under: None })
}

/// Whether the desktop still has to be asked to make room for a wallpaper that isn't a still picture. Asking again would
/// take the room away.
fn must_ask(all: &[Seen]) -> bool {
    let Some(icons) = all.iter().find(|one| one.kind == "SHELLDLL_DefView") else { return false };
    let Some(host) = all.iter().find(|one| one.window == icons.parent && one.kind == "Progman") else { return false };
    !host.bare || !all.iter().any(|one| one.parent == host.window && one.kind == "WorkerW")
}

/// Left, top, right and bottom.
pub type Area = [i32; 4];

/// Whether nothing of a screen can be seen behind a window. One that only reaches down to the taskbar hides enough.
fn hides(window: Area, room: Area) -> bool {
    window[0] <= room[0] + 2 && window[1] <= room[1] + 2 && window[2] >= room[2] - 2 && window[3] >= room[3] - 2
}

#[cfg(windows)]
pub use platform::{busy, room, Backdrop};

#[cfg(windows)]
mod platform {
    use super::{hides, hook, must_ask, Area, Hook, Seen, LOOK};
    use glutin::config::Config;
    use glutin::context::{PossiblyCurrentContext, PossiblyCurrentGlContext};
    use glutin::display::{GetGlDisplay, GlDisplay};
    use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
    use std::error::Error;
    use std::num::{NonZeroIsize, NonZeroU32};
    use std::sync::mpsc::{channel, Sender};
    use std::thread::JoinHandle;
    use std::time::Instant;
    use windows::core::{w, BOOL, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MapWindowPoints, HDC, HMONITOR, MONITORINFO};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::GetCurrentThreadId;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use winit::raw_window_handle::{RawWindowHandle, Win32WindowHandle};

    /// What makes `Progman` put room for a wallpaper under the icons.
    const MAKE_ROOM: u32 = 0x052c;

    /// A screen: all of it, and what the taskbar leaves of it.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Screen {
        pub all: Area,
        pub room: Area,
    }

    fn area(of: RECT) -> Area {
        [of.left, of.top, of.right, of.bottom]
    }

    /// What the taskbar leaves of the screen this place is on.
    pub fn room([x, y]: [i32; 2]) -> Option<Area> {
        let on = |all: &Area| (all[0]..all[2]).contains(&x) && (all[1]..all[3]).contains(&y);
        screens().into_iter().find(|screen| on(&screen.all)).map(|screen| screen.room)
    }

    pub fn screens() -> Vec<Screen> {
        unsafe extern "system" fn take(monitor: HMONITOR, _: HDC, _: *mut RECT, to: LPARAM) -> BOOL {
            // SAFETY: `to` is the list below, which outlives the call that lists the screens.
            let all = unsafe { &mut *(to.0 as *mut Vec<Screen>) };
            let mut about = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            if unsafe { GetMonitorInfoW(monitor, &raw mut about) }.as_bool() {
                all.push(Screen { all: area(about.rcMonitor), room: area(about.rcWork) });
            }
            true.into()
        }
        let mut all: Vec<Screen> = vec![];
        // SAFETY: the list lives until the call is over.
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(take), LPARAM(&raw mut all as isize)) };
        all
    }

    fn kind(window: HWND) -> String {
        let mut name = [0u16; 64];
        // SAFETY: the name is cut to the room there is.
        let long = unsafe { GetClassNameW(window, &mut name) };
        String::from_utf16_lossy(&name[..long.max(0) as usize])
    }

    fn style(window: HWND, which: WINDOW_LONG_PTR_INDEX) -> u32 {
        // SAFETY: only reads.
        unsafe { GetWindowLongPtrW(window, which) as u32 }
    }

    unsafe extern "system" fn gather(window: HWND, to: LPARAM) -> BOOL {
        // SAFETY: `to` is a list that outlives the call that goes through the windows.
        unsafe { &mut *(to.0 as *mut Vec<HWND>) }.push(window);
        true.into()
    }

    /// The windows that stand alone, from front to back.
    fn alone() -> Vec<HWND> {
        let mut all: Vec<HWND> = vec![];
        // SAFETY: the list lives until the call is over.
        let _ = unsafe { EnumWindows(Some(gather), LPARAM(&raw mut all as isize)) };
        all
    }

    /// The windows the desktop is made of.
    fn desktop() -> Vec<Seen> {
        let mut all = vec![];
        for window in alone() {
            let name = kind(window);
            if name != "Progman" && name != "WorkerW" || !is_real(window) {
                continue;
            }
            all.push(Seen { window: window.0 as isize, parent: 0, kind: name, bare: style(window, GWL_EXSTYLE) & WS_EX_NOREDIRECTIONBITMAP.0 != 0 });
            let mut inside: Vec<HWND> = vec![];
            // SAFETY: the list lives until the call is over, and asking for a parent only reads.
            unsafe {
                let _ = EnumChildWindows(Some(window), Some(gather), LPARAM(&raw mut inside as isize));
                for one in inside {
                    let parent = GetParent(one).map_or(0, |parent| parent.0 as isize);
                    if parent == window.0 as isize {
                        all.push(Seen { window: one.0 as isize, parent, kind: kind(one), bare: false });
                    }
                }
            }
        }
        all
    }

    /// A test makes a desktop of its own. It must never lay hands on the one somebody works on.
    fn is_real(window: HWND) -> bool {
        let mut whose = 0;
        // SAFETY: only reads.
        unsafe { GetWindowThreadProcessId(window, Some(&raw mut whose)) };
        !cfg!(feature = "rehearsal") || whose == std::process::id()
    }

    /// Which screens cannot be seen, because a window lies over all of each.
    fn hidden(screens: &[Screen]) -> Vec<bool> {
        let mut covers = vec![];
        for window in alone() {
            // SAFETY: only reads, into values that outlive the calls.
            unsafe {
                if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
                    continue;
                }
                // What lets the pointer through or never comes to the front only lies over things: the overlays of games and
                // of screen recorders.
                if style(window, GWL_EXSTYLE) & (WS_EX_TRANSPARENT.0 | WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) != 0 {
                    continue;
                }
                let (mut cloaked, mut frame) = (0u32, RECT::default());
                let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), 4);
                if cloaked != 0 || matches!(kind(window).as_str(), "Progman" | "WorkerW") {
                    continue;
                }
                if DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut frame).cast(), size_of::<RECT>() as u32).is_ok() {
                    covers.push(area(frame));
                }
            }
        }
        screens.iter().map(|screen| covers.iter().any(|window| hides(*window, screen.room))).collect()
    }

    /// Whether somebody is busy with something that fills a screen: a game, a film, a talk.
    pub fn busy() -> bool {
        // A test says so itself, because the real answer belongs to somebody who works here.
        #[cfg(feature = "rehearsal")]
        if true {
            return super::super::rehearsal::BUSY.load(std::sync::atomic::Ordering::Relaxed);
        }
        use windows::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN};
        // SAFETY: only reads.
        let state = unsafe { SHQueryUserNotificationState() };
        if state.is_ok_and(|state| [QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN].contains(&state)) {
            return true;
        }
        // Some players fill the screen without Windows saying so.
        // SAFETY: only reads, into values that outlive the calls.
        unsafe {
            let (front, mut frame) = (GetForegroundWindow(), RECT::default());
            let mut whose = 0;
            GetWindowThreadProcessId(front, Some(&raw mut whose));
            !front.is_invalid()
                && whose != std::process::id()
                && !matches!(kind(front).as_str(), "Progman" | "WorkerW")
                && GetWindowRect(front, &raw mut frame).is_ok()
                && screens().iter().any(|screen| hides(area(frame), screen.all))
        }
    }

    /// One screen of it.
    struct Sheet {
        window: isize,
        screen: Screen,
        surface: Surface<WindowSurface>,
        hidden: bool,
    }

    /// The windows live on a thread of their own that never does anything else. As parts of the desktop they are tied to
    /// it, and if this one ever had to wait for a graphics card, so would every icon.
    struct Hung {
        thread: u32,
        end: Option<JoinHandle<()>>,
        hook: Hook,
        classic: bool,
    }

    pub struct Backdrop {
        sheets: Vec<Sheet>,
        hung: Hung,
        looked: Instant,
    }

    impl Backdrop {
        pub fn new(config: &Config, context: &PossiblyCurrentContext) -> Result<Self, Box<dyn Error>> {
            let screens = screens();
            let (hung, windows) = Hung::new(screens.iter().map(|screen| screen.all).collect())?;
            let mut sheets = vec![];
            for (window, screen) in windows.into_iter().zip(screens) {
                let handle = RawWindowHandle::Win32(Win32WindowHandle::new(NonZeroIsize::new(window).ok_or("no window")?));
                let side = |i: usize| NonZeroU32::new((screen.all[i + 2] - screen.all[i]).max(1) as u32).unwrap_or(NonZeroU32::MIN);
                // SAFETY: the window stays until `hung` goes, which is after the surface.
                let surface = unsafe {
                    config.display().create_window_surface(config, &SurfaceAttributesBuilder::<WindowSurface>::new().build(handle, side(0), side(1)))?
                };
                context.make_current(&surface)?;
                let _ = surface.set_swap_interval(context, SwapInterval::DontWait);
                sheets.push(Sheet { window, screen, surface, hidden: false });
            }
            Ok(Self { sheets, hung, looked: Instant::now() })
        }

        /// The size of the largest screen.
        pub fn size(&self) -> [f64; 2] {
            let all = self.sheets.iter().map(|sheet| [0, 1].map(|i| f64::from(sheet.screen.all[i + 2] - sheet.screen.all[i])));
            all.max_by(|a, b| (a[0] * a[1]).total_cmp(&(b[0] * b[1]))).unwrap_or([1920.0, 1080.0])
        }

        /// Looks after it now and then. False when the desktop has changed so much that it has to be hung again.
        pub fn tend(&mut self) -> bool {
            if self.looked.elapsed() < LOOK {
                return true;
            }
            self.looked = Instant::now();
            let now = screens();
            if now != self.sheets.iter().map(|sheet| sheet.screen).collect::<Vec<_>>() || hook(&desktop()) != Some(self.hung.hook) {
                return false;
            }
            let ours: Vec<_> = self.sheets.iter().map(|sheet| sheet.window).collect();
            for (sheet, hidden) in self.sheets.iter_mut().zip(hidden(&now)) {
                sheet.hidden = hidden;
                let window = HWND(sheet.window as *mut _);
                // SAFETY: only reads, and puts our own window where it belongs.
                unsafe {
                    if !IsWindow(Some(window)).as_bool() {
                        return false;
                    }
                    if let Some(icons) = self.hung.hook.under {
                        // Explorer now and then puts its still picture in front of ours.
                        let mut next = GetWindow(HWND(icons as *mut _), GW_HWNDNEXT);
                        while let Ok(one) = next {
                            if ours.contains(&(one.0 as isize)) {
                                break;
                            }
                            if kind(one) == "WorkerW" {
                                let _ = SetWindowPos(
                                    window,
                                    Some(HWND(icons as *mut _)),
                                    0,
                                    0,
                                    0,
                                    0,
                                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
                                );
                                break;
                            }
                            next = GetWindow(one, GW_HWNDNEXT);
                        }
                    }
                }
            }
            true
        }

        /// Whether any of it can be seen.
        pub fn seen(&self) -> bool {
            self.sheets.iter().any(|sheet| !sheet.hidden)
        }

        /// Draws on every screen that can be seen. `lay` puts the picture in a place of this size.
        pub fn draw(&self, context: &PossiblyCurrentContext, mut lay: impl FnMut([i32; 2])) {
            for sheet in self.sheets.iter().filter(|sheet| !sheet.hidden) {
                if context.make_current(&sheet.surface).is_ok() {
                    lay([0, 1].map(|i| sheet.screen.all[i + 2] - sheet.screen.all[i]));
                    let _ = sheet.surface.swap_buffers(context);
                }
            }
        }
    }

    impl Drop for Hung {
        fn drop(&mut self) {
            // SAFETY: the thread is ours and waits for exactly this.
            unsafe {
                let _ = PostThreadMessageW(self.thread, WM_QUIT, WPARAM(0), LPARAM(0));
            }
            if let Some(end) = self.end.take() {
                let _ = end.join();
            }
            if self.classic {
                // An old desktop keeps showing the last thing that was drawn until it is told to draw its wallpaper again.
                // SAFETY: without a picture it takes the one that was chosen in Windows.
                let _ = unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, None, SPIF_SENDCHANGE) };
            }
        }
    }

    impl Hung {
        fn new(areas: Vec<Area>) -> Result<(Self, Vec<isize>), Box<dyn Error>> {
            let (tell, told) = channel();
            let end = std::thread::Builder::new().name("backdrop".into()).spawn(move || hang(&areas, &tell))?;
            let (thread, hook, windows) = told.recv()?.map_err(|why| -> Box<dyn Error> { why.into() })?;
            Ok((Self { thread, end: Some(end), hook, classic: hook.under.is_none() }, windows))
        }
    }

    type Told = Result<(u32, Hook, Vec<isize>), String>;

    fn hang(areas: &[Area], tell: &Sender<Told>) {
        // SAFETY: every window is made, used and taken down on this thread, with values that outlive the calls.
        unsafe {
            let mut windows = vec![];
            let made = make(areas, &mut windows);
            let fine = made.is_ok();
            let _ = tell.send(made.map(|hook| (GetCurrentThreadId(), hook, windows.iter().map(|window| window.0 as isize).collect())));
            let mut message = MSG::default();
            while fine && GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
                DispatchMessageW(&raw const message);
            }
            for window in windows {
                let _ = DestroyWindow(window);
            }
        }
    }

    unsafe fn make(areas: &[Area], windows: &mut Vec<HWND>) -> Result<Hook, String> {
        unsafe {
            let mut all = desktop();
            if must_ask(&all) {
                if let Some(progman) = all.iter().find(|one| one.kind == "Progman") {
                    SendMessageTimeoutW(HWND(progman.window as *mut _), MAKE_ROOM, WPARAM(0xd), LPARAM(1), SMTO_NORMAL, 1000, None);
                    all = desktop();
                }
            }
            let hook = hook(&all).ok_or("this desktop has no place for it")?;
            let parent = HWND(hook.parent as *mut _);
            let me = GetModuleHandleW(None).map_err(|error| error.to_string())?;
            let name = w!("WavelineBackdrop");
            RegisterClassW(&WNDCLASSW { style: CS_OWNDC, lpfnWndProc: Some(answer), hInstance: me.into(), lpszClassName: name, ..Default::default() });
            for [left, top, right, bottom] in areas {
                let looks = WS_EX_LAYERED | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW;
                let window = CreateWindowExW(
                    looks,
                    name,
                    PCWSTR::null(),
                    WS_POPUP | WS_DISABLED,
                    *left,
                    *top,
                    right - left,
                    bottom - top,
                    None,
                    None,
                    Some(me.into()),
                    None,
                )
                .map_err(|error| error.to_string())?;
                windows.push(window);
                // It has to be see-through in name before it moves in, or a new desktop never shows it.
                SetLayeredWindowAttributes(window, COLORREF(0), 255, LWA_ALPHA).map_err(|error| error.to_string())?;
                SetWindowLongPtrW(window, GWL_STYLE, (WS_CHILD | WS_DISABLED).0 as isize);
                SetParent(window, Some(parent)).map_err(|error| error.to_string())?;
                // Inside another window, places are counted from its corner.
                let mut at = [POINT { x: *left, y: *top }];
                MapWindowPoints(None, Some(parent), &mut at);
                let after = hook.under.map_or(HWND_TOP, |icons| HWND(icons as *mut _));
                SetWindowPos(window, Some(after), at[0].x, at[0].y, right - left, bottom - top, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED)
                    .map_err(|error| error.to_string())?;
            }
            Ok(hook)
        }
    }

    unsafe extern "system" fn answer(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
        match message {
            // The pointer never meets it.
            WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
            // What is there is painted over all the time.
            WM_ERASEBKGND => LRESULT(1),
            // SAFETY: passes on what Windows gave.
            _ => unsafe { DefWindowProcW(window, message, first, second) },
        }
    }

    #[cfg(feature = "rehearsal")]
    pub mod pretend {
        //! A desktop for tests, put together like a new one, in the place nobody sees.
        use super::*;

        pub fn desktop() {
            let (tell, told) = channel();
            std::thread::spawn(move || {
                // SAFETY: made, used and ended on this thread.
                unsafe {
                    let me = GetModuleHandleW(None).expect("this program");
                    for (name, answers) in [(w!("Progman"), true), (w!("SHELLDLL_DefView"), false), (w!("WorkerW"), false)] {
                        let procedure = if answers { progman } else { answer };
                        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(procedure), hInstance: me.into(), lpszClassName: name, ..Default::default() });
                    }
                    let all = screens();
                    let side = |i: usize, most: bool| all.iter().map(|screen| if most { screen.all[i] } else { -screen.all[i] }).max().unwrap_or(0);
                    let (left, top) = (-side(0, false), -side(1, false));
                    let (wide, high) = (side(2, true) - left, side(3, true) - top);
                    let one = |looks, name, style, parent| {
                        CreateWindowExW(looks, name, None, style, 0, 0, wide, high, parent, None, Some(me.into()), None).expect("a window")
                    };
                    let host = one(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW, w!("Progman"), WS_POPUP | WS_VISIBLE, None);
                    let _ = SetWindowPos(host, Some(HWND_BOTTOM), left, top, wide, high, SWP_NOACTIVATE);
                    let icons = one(WS_EX_LAYERED, w!("SHELLDLL_DefView"), WS_CHILD | WS_VISIBLE, Some(host));
                    let _ = SetLayeredWindowAttributes(icons, COLORREF(0), 1, LWA_ALPHA);
                    let _ = tell.send(());
                    let mut message = MSG::default();
                    while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
                        DispatchMessageW(&raw const message);
                    }
                }
            });
            let _ = told.recv();
        }

        unsafe extern "system" fn progman(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
            // SAFETY: passes on what Windows gave, and makes a window inside this one.
            unsafe {
                if message == MAKE_ROOM {
                    println!("the desktop was asked for room: {:#x} {:#x}", first.0, second.0);
                    let still = CreateWindowExW(WINDOW_EX_STYLE(0), w!("WorkerW"), None, WS_CHILD | WS_VISIBLE, 0, 0, 100, 100, Some(window), None, None, None);
                    let _ = still.map(|still| SetWindowPos(still, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE));
                    return LRESULT(0);
                }
                DefWindowProcW(window, message, first, second)
            }
        }

        /// It ends, as it does when the program behind it breaks down.
        pub fn gone() {
            for one in super::desktop().iter().filter(|one| one.parent == 0) {
                // SAFETY: only ever a window of this program.
                let _ = unsafe { PostMessageW(Some(HWND(one.window as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        }

        /// What lies in it now, from front to back.
        pub fn tell() {
            let all = super::desktop();
            println!("hook {:?}", hook(&all));
            for one in &all {
                let (window, mut place) = (HWND(one.window as *mut _), RECT::default());
                // SAFETY: only reads.
                let _ = unsafe { GetWindowRect(window, &raw mut place) };
                println!("{}{} at {:?}, looks {:#x}", if one.parent == 0 { "" } else { "  " }, one.kind, area(place), style(window, GWL_EXSTYLE));
            }
        }
    }
}

#[cfg(all(windows, feature = "rehearsal"))]
pub use platform::pretend;

/// Somewhere else there is no such thing yet.
#[cfg(not(windows))]
mod platform {
    use super::Area;
    use glutin::{config::Config, context::PossiblyCurrentContext};

    pub struct Backdrop(std::convert::Infallible);

    impl Backdrop {
        pub fn new(_: &Config, _: &PossiblyCurrentContext) -> Result<Self, Box<dyn std::error::Error>> {
            Err("not here yet".into())
        }
        pub fn size(&self) -> [f64; 2] {
            match self.0 {}
        }
        pub fn tend(&mut self) -> bool {
            match self.0 {}
        }
        pub fn seen(&self) -> bool {
            match self.0 {}
        }
        pub fn draw(&self, _: &PossiblyCurrentContext, _: impl FnMut([i32; 2])) {
            match self.0 {}
        }
    }

    pub fn busy() -> bool {
        false
    }

    /// A Mac knows how much of a screen is free, wallpaper or not.
    #[cfg(target_os = "macos")]
    pub fn room(at: [i32; 2]) -> Option<Area> {
        super::super::mac::window::room(at)
    }

    #[cfg(not(target_os = "macos"))]
    pub fn room(_: [i32; 2]) -> Option<Area> {
        None
    }
}

#[cfg(not(windows))]
pub use platform::{busy, room, Backdrop};

/// Says whether it is time for something that is only done now and then.
pub struct Often {
    last: Instant,
    pause: Duration,
}

impl Often {
    pub fn new(pause: Duration) -> Self {
        Self { last: Instant::now(), pause }
    }

    pub fn now(&mut self) -> bool {
        let is = self.last.elapsed() >= self.pause;
        if is {
            self.last = Instant::now();
        }
        is
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(window: isize, parent: isize, kind: &str, bare: bool) -> Seen {
        Seen { window, parent, kind: kind.into(), bare }
    }

    #[test]
    fn it_goes_right_under_the_icons_of_a_new_desktop() {
        // As it was found on Windows 11, build 26300: small ones of the same kind stand around and mean nothing.
        let mut all = vec![seen(1, 0, "WorkerW", false), seen(2, 0, "WorkerW", false), seen(9, 0, "Progman", true), seen(10, 9, "SHELLDLL_DefView", false)];
        assert_eq!(hook(&all), Some(Hook { parent: 9, under: Some(10) }));
        assert!(must_ask(&all));
        // Once there is room it isn't asked again.
        all.push(seen(11, 9, "WorkerW", false));
        assert_eq!(hook(&all), Some(Hook { parent: 9, under: Some(10) }));
        assert!(!must_ask(&all));
    }

    #[test]
    fn it_takes_the_place_of_the_wallpaper_on_an_old_desktop() {
        // Before it is asked there is no room.
        let before = [seen(1, 0, "WorkerW", false), seen(9, 0, "Progman", false), seen(10, 9, "SHELLDLL_DefView", false)];
        assert_eq!(hook(&before), None);
        assert!(must_ask(&before));
        // Then the icons move out, and the window behind them is for the wallpaper.
        let after = [
            seen(1, 0, "WorkerW", false),
            seen(3, 0, "WorkerW", false),
            seen(10, 3, "SHELLDLL_DefView", false),
            seen(4, 0, "WorkerW", false),
            seen(9, 0, "Progman", false),
        ];
        assert_eq!(hook(&after), Some(Hook { parent: 4, under: None }));
        assert!(!must_ask(&after));
    }

    #[test]
    fn a_window_hides_a_screen_only_when_it_covers_all_of_it() {
        let room = [-2560, 0, 0, 1392];
        assert!(hides([-2560, 0, 0, 1440], room) && hides([-2560, 0, 0, 1392], room));
        assert!(!hides([-2560, 0, -200, 1440], room) && !hides([0, 0, 2560, 1440], room));
    }
}
