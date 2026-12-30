//! Waveline next to the clock: a small icon with a menu, for when its window is closed, and two shortcuts that work from
//! anywhere. A second Waveline finds the first one here and hands over what it was opened with.

use std::path::PathBuf;

/// What somebody asked for from outside the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    /// Bring the window up, or put it away if it is in front.
    Window,
    Up,
    Play,
    Next,
    Scene,
    Backdrop,
    Small,
    Before,
    Quit,
    /// The same for another Waveline that installs or removes this one: nothing may move in behind its back.
    #[cfg(windows)]
    End,
    Given(Vec<PathBuf>),
    /// How loud its own songs are, of a hundred, as the desktop sets it.
    #[cfg(target_os = "linux")]
    Loud(u8),
    /// What a key would do, picked from the menus at the top of a Mac's screen.
    #[cfg(target_os = "macos")]
    Do(crate::keys::Do),
    /// One of the lists, opened from there.
    #[cfg(target_os = "macos")]
    Show(crate::app::Panel),
}

/// What the menu has to know.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Now {
    /// The icon is wanted.
    pub icon: bool,
    /// The name of what is on.
    pub title: String,
    pub on: bool,
    pub backdrop: bool,
    pub before: bool,
}

/// One name and one place after the other, as a second Waveline sends them.
fn pack(places: &[PathBuf]) -> Vec<u16> {
    places.iter().map(|place| place.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n").encode_utf16().collect()
}

fn unpack(text: &[u16]) -> Vec<PathBuf> {
    String::from_utf16_lossy(text).lines().filter(|line| !line.is_empty()).map(PathBuf::from).collect()
}

#[cfg(windows)]
pub use platform::{already, end_other, Clock};

#[cfg(windows)]
mod platform {
    use super::{pack, unpack, Call, Now};
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::sync::mpsc::{channel, Receiver, Sender};
    use std::sync::{Arc, Mutex, PoisonError};
    use windows::core::{w, HSTRING, PCWSTR};
    use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows::Win32::System::DataExchange::COPYDATASTRUCT;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Threading::{CreateMutexW, OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};
    use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT};
    use windows::Win32::UI::Shell::{Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW};
    use windows::Win32::UI::WindowsAndMessaging::*;

    /// A test must never talk to the Waveline somebody uses, so it goes by another name.
    const NAME: PCWSTR = if cfg!(feature = "rehearsal") { w!("WavelineRehearsal") } else { w!("saake.dev.Waveline") };
    const PLACES: usize = 0x5741_5645;
    const END: usize = 0x5741_5646;
    /// Something happened to the icon, and something about it changed.
    const ICON: u32 = WM_APP + 1;
    const CHANGED: u32 = WM_APP + 2;
    const SAY: u32 = WM_APP + 3;

    /// Asks the Waveline that is open to end, and waits until it has, so that another can take its place.
    pub fn end_other() {
        // SAFETY: the letter outlives the call, and what is opened is closed again.
        unsafe {
            let Ok(other) = FindWindowW(NAME, None) else { return };
            let mut whose = 0;
            GetWindowThreadProcessId(other, Some(&raw mut whose));
            let Ok(process) = OpenProcess(PROCESS_SYNCHRONIZE, false, whose) else { return };
            let letter = COPYDATASTRUCT { dwData: END, cbData: 0, lpData: std::ptr::null_mut() };
            SendMessageTimeoutW(other, WM_COPYDATA, WPARAM(0), LPARAM(&raw const letter as isize), SMTO_ABORTIFHUNG, 3000, None);
            // A video that is being saved may still take a moment.
            WaitForSingleObject(process, 12_000);
            let _ = CloseHandle(process);
        }
    }

    /// Whether Waveline is open already. Then that one gets what this one was opened with, and comes up.
    pub fn already(given: &[PathBuf], quiet: bool) -> bool {
        // SAFETY: the lock is kept until this program ends, and the texts outlive the calls.
        unsafe {
            let lock = CreateMutexW(None, false, &HSTRING::from(format!("Local\\{}", NAME.to_string().unwrap_or_default())));
            if lock.is_err() || GetLastError() != ERROR_ALREADY_EXISTS {
                return false;
            }
            let Ok(other) = FindWindowW(NAME, None) else { return false };
            if quiet && given.is_empty() {
                return true;
            }
            let mut whose = 0;
            GetWindowThreadProcessId(other, Some(&raw mut whose));
            let _ = AllowSetForegroundWindow(whose);
            let text = pack(given);
            let letter = COPYDATASTRUCT { dwData: PLACES, cbData: (text.len() * 2) as u32, lpData: text.as_ptr() as *mut _ };
            SendMessageTimeoutW(other, WM_COPYDATA, WPARAM(0), LPARAM(&raw const letter as isize), SMTO_ABORTIFHUNG, 3000, None);
            true
        }
    }

    struct Desk {
        now: Arc<Mutex<Now>>,
        calls: Sender<Call>,
        shown: bool,
        icon: HICON,
        /// What Windows says when the taskbar has started again and forgotten every icon.
        again: u32,
        words: Arc<Mutex<String>>,
    }

    thread_local!(static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) });

    pub struct Clock {
        window: isize,
        now: Arc<Mutex<Now>>,
        words: Arc<Mutex<String>>,
        calls: Receiver<Call>,
        /// Whether the shortcut for the window works, and the one for the last thirty seconds. Another app may have them.
        pub keys: [bool; 2],
    }

    impl Clock {
        /// `keys` asks for the shortcuts. A test must not take them away from somebody.
        pub fn new(keys: bool) -> Option<Self> {
            let (calls, inbox) = channel();
            let (tell, told) = channel();
            let (now, words) = (Arc::new(Mutex::new(Now::default())), Arc::new(Mutex::new(String::new())));
            let (theirs, said) = (now.clone(), words.clone());
            std::thread::Builder::new()
                .name("clock".into())
                .spawn(move || {
                    // SAFETY: the window is made, used and ended on this thread.
                    unsafe {
                        let Ok(me) = GetModuleHandleW(None) else { return };
                        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(answer), hInstance: me.into(), lpszClassName: NAME, ..Default::default() });
                        // Not one of those that only get messages: those are never told about the taskbar.
                        let Ok(window) = CreateWindowExW(WS_EX_TOOLWINDOW, NAME, w!("Waveline"), WS_POPUP, 0, 0, 0, 0, None, None, Some(me.into()), None)
                        else {
                            return;
                        };
                        let icon = LoadImageW(
                            Some(me.into()),
                            PCWSTR(std::ptr::without_provenance(1)),
                            IMAGE_ICON,
                            GetSystemMetrics(SM_CXSMICON),
                            GetSystemMetrics(SM_CYSMICON),
                            LR_DEFAULTCOLOR,
                        );
                        let icon = icon.map_or_else(|_| LoadIconW(None, IDI_APPLICATION).unwrap_or_default(), |icon| HICON(icon.0));
                        let again = RegisterWindowMessageW(w!("TaskbarCreated"));
                        DESK.set(Some(Desk { now: theirs, calls, shown: false, icon, again, words: said }));
                        let held = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
                        let key = |id: i32, held: HOT_KEY_MODIFIERS, letter: char| keys && RegisterHotKey(Some(window), id, held, letter as u32).is_ok();
                        let _ = tell.send((window.0 as isize, [key(1, held, 'W'), key(2, held, 'B')]));
                        let mut message = MSG::default();
                        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
                            let _ = TranslateMessage(&raw const message);
                            DispatchMessageW(&raw const message);
                        }
                    }
                })
                .ok()?;
            let (window, keys) = told.recv().ok()?;
            Some(Self { window, now, words, calls: inbox, keys })
        }

        fn post(&self, what: u32) {
            // SAFETY: a number for a window of this program.
            let _ = unsafe { PostMessageW(Some(HWND(self.window as *mut _)), what, WPARAM(0), LPARAM(0)) };
        }

        /// Tells it what is on. Cheap when nothing is new.
        pub fn tell(&self, now: Now) {
            let mut kept = self.now.lock().unwrap_or_else(PoisonError::into_inner);
            if *kept != now {
                *kept = now;
                drop(kept);
                self.post(CHANGED);
            }
        }

        /// A few words from the icon, for when there is no window to say them in.
        pub fn say(&self, words: &str) {
            *self.words.lock().unwrap_or_else(PoisonError::into_inner) = words.to_string();
            self.post(SAY);
        }

        pub fn calls(&self) -> impl Iterator<Item = Call> + '_ {
            self.calls.try_iter()
        }
    }

    impl Drop for Clock {
        fn drop(&mut self) {
            // The icon must go with the program, or it stays until somebody points at it.
            // SAFETY: a message for a window of this program, and a wait for its answer.
            unsafe { SendMessageTimeoutW(HWND(self.window as *mut _), WM_CLOSE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1000, None) };
        }
    }

    fn copy(from: &str, to: &mut [u16]) {
        let room = to.len() - 1;
        for (to, letter) in to[..room].iter_mut().zip(from.encode_utf16()) {
            *to = letter;
        }
    }

    impl Desk {
        fn about(&self, window: HWND) -> NOTIFYICONDATAW {
            let now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
            let mut about = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: window,
                uID: 1,
                uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP,
                uCallbackMessage: ICON,
                hIcon: self.icon,
                ..Default::default()
            };
            copy(if now.title.is_empty() { "Waveline" } else { &now.title }, &mut about.szTip);
            about
        }

        fn show(&mut self, window: HWND) {
            let wanted = self.now.lock().unwrap_or_else(PoisonError::into_inner).icon;
            let about = self.about(window);
            let what = match (self.shown, wanted) {
                (false, true) => NIM_ADD,
                (true, true) => NIM_MODIFY,
                (true, false) => NIM_DELETE,
                (false, false) => return,
            };
            // SAFETY: `about` outlives the call.
            self.shown = unsafe { Shell_NotifyIconW(what, &raw const about) }.as_bool() && wanted;
        }

        fn say(&self, window: HWND) {
            if !self.shown {
                return;
            }
            let mut about = self.about(window);
            about.uFlags = NIF_INFO;
            copy("Waveline", &mut about.szInfoTitle);
            copy(&self.words.lock().unwrap_or_else(PoisonError::into_inner), &mut about.szInfo);
            // SAFETY: `about` outlives the call.
            let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &raw const about) };
        }
    }

    const MENU: [(&str, Call); 8] = [
        ("Open Waveline", Call::Up),
        ("Play or pause", Call::Play),
        ("Next song", Call::Next),
        ("Next scene", Call::Scene),
        ("Living wallpaper", Call::Backdrop),
        ("Small player", Call::Small),
        ("Save the last 30 seconds\tCtrl+Alt+B", Call::Before),
        ("Quit", Call::Quit),
    ];

    /// Opens the menu and waits until something is chosen. Nothing here may hold on to `DESK`, because Windows goes on
    /// asking this thread for answers in the meantime.
    unsafe fn menu(window: HWND, now: &Now) -> Option<Call> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            for (i, (name, call)) in MENU.iter().enumerate() {
                if matches!(call, Call::Play | Call::Backdrop | Call::Quit) {
                    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
                }
                let off = matches!(call, Call::Play | Call::Next | Call::Scene) && !now.on || *call == Call::Before && !now.before;
                let looks = if off { MF_GRAYED } else { MF_ENABLED } | if *call == Call::Backdrop && now.backdrop { MF_CHECKED } else { MF_UNCHECKED };
                let _ = AppendMenuW(menu, MF_STRING | looks, i + 1, &HSTRING::from(*name));
            }
            let _ = SetMenuDefaultItem(menu, 1, 0);
            let mut at = POINT::default();
            let _ = GetCursorPos(&raw mut at);
            // Without this it would stay open when somebody presses elsewhere.
            let _ = SetForegroundWindow(window);
            let chosen = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, at.x, at.y, None, window, None);
            let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            MENU.get((chosen.0 as usize).wrapping_sub(1)).map(|(_, call)| call.clone())
        }
    }

    unsafe extern "system" fn answer(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
        let call = |call: Call| {
            DESK.with_borrow(|desk| desk.as_ref().map(|desk| desk.calls.send(call)));
        };
        // SAFETY: passes on what Windows gave, and reads the letter of another Waveline only within its length.
        unsafe {
            match message {
                ICON => match second.0 as u32 {
                    WM_LBUTTONUP => call(Call::Window),
                    WM_RBUTTONUP => {
                        let now = DESK.with_borrow(|desk| desk.as_ref().map(|desk| desk.now.lock().unwrap_or_else(PoisonError::into_inner).clone()));
                        if let Some(chosen) = now.and_then(|now| menu(window, &now)) {
                            call(chosen);
                        }
                    }
                    _ => {}
                },
                WM_HOTKEY => call(if first.0 == 1 { Call::Window } else { Call::Before }),
                CHANGED => DESK.with_borrow_mut(|desk| {
                    if let Some(desk) = desk {
                        desk.show(window);
                    }
                }),
                SAY => DESK.with_borrow(|desk| {
                    if let Some(desk) = desk {
                        desk.say(window);
                    }
                }),
                WM_COPYDATA => {
                    let letter = &*(second.0 as *const COPYDATASTRUCT);
                    if letter.dwData == PLACES {
                        let long = letter.cbData as usize / 2;
                        let places = if long == 0 { vec![] } else { unpack(std::slice::from_raw_parts(letter.lpData.cast::<u16>(), long)) };
                        call(if places.is_empty() { Call::Up } else { Call::Given(places) });
                    }
                    if letter.dwData == END {
                        call(Call::End);
                    }
                    return LRESULT(1);
                }
                WM_CLOSE => {
                    DESK.with_borrow(|desk| {
                        if let Some(desk) = desk.as_ref().filter(|desk| desk.shown) {
                            let _ = Shell_NotifyIconW(NIM_DELETE, &desk.about(window));
                        }
                    });
                    let _ = DestroyWindow(window);
                }
                WM_DESTROY => PostQuitMessage(0),
                _ => {
                    let again = DESK.with_borrow_mut(|desk| match desk {
                        Some(desk) if message == desk.again && message != 0 => {
                            desk.shown = false;
                            desk.show(window);
                            true
                        }
                        _ => false,
                    });
                    if !again {
                        return DefWindowProcW(window, message, first, second);
                    }
                }
            }
        }
        LRESULT(0)
    }
}

#[cfg(target_os = "macos")]
pub use super::mac::clock::Clock;

/// Somewhere else there is no such thing yet.
#[cfg(not(any(windows, target_os = "macos")))]
pub struct Clock {
    pub keys: [bool; 2],
}

#[cfg(not(any(windows, target_os = "macos")))]
impl Clock {
    pub fn new(_: bool) -> Option<Self> {
        None
    }
    pub fn tell(&self, _: Now) {}
    pub fn say(&self, _: &str) {}
    pub fn calls(&self) -> impl Iterator<Item = Call> + '_ {
        std::iter::empty()
    }
}

#[cfg(target_os = "linux")]
pub use super::bus::already;

#[cfg(not(any(windows, target_os = "linux")))]
pub fn already(_: &[PathBuf], _: bool) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_arrive_as_they_were_sent() {
        let places = vec![PathBuf::from(r"C:\Music\Björk – Jóga.flac"), PathBuf::from(r"D:\いろは.mp3")];
        assert_eq!(unpack(&pack(&places)), places);
        assert!(unpack(&pack(&[])).is_empty());
    }
}
