//! Waveline at the top of a Mac's screen: the menus every app has there, with the shortcuts people know, the songs
//! that are opened with it from the Finder or dropped on its icon in the Dock, and that icon pressed to get the
//! window back. And a small icon of its own up there, on the right, for when its window is closed and it goes on.

use super::super::clock::{Call, Now};
use crate::app::{Panel, HUB};
use crate::keys::Do;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, Imp, NSObject, NSObjectProtocol, Sel};
use objc2::{define_class, msg_send, sel, Encode, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSApplication, NSBezierPath, NSColor, NSEventModifierFlags, NSImage, NSLineJoinStyle, NSMenu, NSMenuItem, NSSquareStatusItemLength, NSStatusBar,
    NSStatusItem,
};
use objc2_foundation::{ns_string, NSArray, NSPoint, NSRect, NSSize, NSString, NSURL};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::CString;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

thread_local! {
    /// What was picked from a menu and has not been looked at yet.
    static PICKED: RefCell<VecDeque<Call>> = const { RefCell::new(VecDeque::new()) };
    /// Who the menus tell. A menu does not keep it alive, so it stays for as long as Waveline runs.
    static PICKER: RefCell<Option<Retained<Picker>>> = const { RefCell::new(None) };
    /// The line for the wallpaper, which has a tick while it is there.
    static PAPER: RefCell<Option<Retained<NSMenuItem>>> = const { RefCell::new(None) };
    /// The icon on the right, with the lines of its menu.
    static ICON: RefCell<Option<Icon>> = const { RefCell::new(None) };
}

/// What the icon's menu holds from the top: what a line says and what it asks for. Without a name it is a gap.
const ICON_LINES: [(&str, Option<Call>); 10] = [
    ("Open Waveline", Some(Call::Up)),
    ("", None),
    ("Play or Pause", Some(Call::Play)),
    ("Next Song", Some(Call::Next)),
    ("Next Scene", Some(Call::Scene)),
    ("", None),
    ("Living Wallpaper", Some(Call::Backdrop)),
    ("Small Player", Some(Call::Small)),
    ("", None),
    ("Quit Waveline", Some(Call::Quit)),
];
/// Its lines are numbered from here, apart from those of the menus on the left.
const ICON_FROM: isize = 1000;

struct Icon {
    item: Retained<NSStatusItem>,
    lines: Vec<(Call, Retained<NSMenuItem>)>,
    /// What it was told last, so that nothing is said to the Mac twice.
    now: Option<Now>,
}

/// How the Mac hands over songs, how it asks whether what it kept of the windows is safe to read, and how it says
/// that the icon in the Dock was pressed while Waveline was running.
type Opened = unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, &NSArray<NSURL>);
type Safe = unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> Bool;
type Again = unsafe extern "C-unwind" fn(&AnyObject, Sel, &AnyObject, Bool) -> Bool;

/// Songs the Finder or the Dock handed over. They can arrive before there is a window.
static GIVEN: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// What a line of a menu means.
#[derive(Clone, Copy)]
enum Means {
    /// What a key would do.
    Do(Do),
    Show(Panel),
    Play,
    Next,
    Quit,
    /// The picture behind the icons of the desktop, on or off.
    Paper,
    /// The window, wherever it went.
    Up,
    /// A page of where the code lives, in the browser.
    Page(&'static str),
    /// What every app on a Mac does the same way, by the name the Mac knows it by.
    Usual(Sel),
    /// The same, said to the app and not to the window in front.
    App(Sel),
}

/// The keys that are held with a letter.
#[derive(Clone, Copy, PartialEq)]
enum Held {
    Command,
    Option,
    Control,
}

/// A line of a menu: what it says, the key for it, and what it means. Without a name it is a gap.
type Line = (&'static str, &'static str, &'static [Held], Option<Means>);

const COMMAND: &[Held] = &[Held::Command];
/// The arrows, as a menu writes them down.
const RIGHT: &str = "\u{f703}";
const LEFT: &str = "\u{f702}";
const GAP: Line = ("", "", &[], None);

define_class!(
    // SAFETY: an object without anything of its own has nothing that could go wrong when it is made or let go.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "WavelinePicker"]
    struct Picker;

    impl Picker {
        /// A line was picked. Its number says which.
        #[unsafe(method(pick:))]
        fn pick(&self, line: &NSMenuItem) {
            if line.tag() >= ICON_FROM {
                if let Some((_, Some(call))) = ICON_LINES.get((line.tag() - ICON_FROM) as usize) {
                    #[cfg(feature = "rehearsal")]
                    println!("picked from the icon: {call:?}");
                    PICKED.with_borrow_mut(|picked| picked.push_back(call.clone()));
                }
                return;
            }
            let Some((.., Some(means))) = lines().nth(line.tag() as usize) else { return };
            let call = match means {
                Means::Do(what) => Call::Do(what),
                Means::Show(panel) => Call::Show(panel),
                Means::Play => Call::Play,
                Means::Next => Call::Next,
                Means::Quit => Call::Quit,
                Means::Paper => Call::Backdrop,
                Means::Up => Call::Up,
                Means::Page(page) => return crate::here::open(&format!("{HUB}{page}")),
                Means::Usual(_) | Means::App(_) => return,
            };
            PICKED.with_borrow_mut(|picked| picked.push_back(call));
        }
    }

    unsafe impl NSObjectProtocol for Picker {}
);

/// The menus from left to right, as a Mac expects them: the app's own, then what it opens, what it plays, what it shows,
/// its windows and its help.
fn menus() -> [(&'static str, Vec<Line>); 6] {
    let both: &[Held] = &[Held::Command, Held::Option];
    [
        (
            "Waveline",
            vec![
                ("About Waveline", "", &[], Some(Means::App(sel!(orderFrontStandardAboutPanel:)))),
                GAP,
                ("Settings…", ",", COMMAND, Some(Means::Show(Panel::Settings))),
                GAP,
                ("Hide Waveline", "h", COMMAND, Some(Means::App(sel!(hide:)))),
                ("Hide Others", "h", both, Some(Means::App(sel!(hideOtherApplications:)))),
                ("Show All", "", &[], Some(Means::App(sel!(unhideAllApplications:)))),
                GAP,
                ("Quit Waveline", "q", COMMAND, Some(Means::Quit)),
            ],
        ),
        ("File", vec![("Open…", "o", COMMAND, Some(Means::Do(Do::Add))), GAP, ("Close Window", "w", COMMAND, Some(Means::Usual(sel!(performClose:))))]),
        (
            "Controls",
            vec![
                ("Play or Pause", "", &[], Some(Means::Play)),
                ("Next Song", RIGHT, COMMAND, Some(Means::Next)),
                ("Previous Song", LEFT, COMMAND, Some(Means::Do(Do::Previous))),
                GAP,
                ("Listen to This Mac", "", &[], Some(Means::Do(Do::Computer))),
                ("Listen to Only Spotify", "", &[], Some(Means::Do(Do::Spotify))),
                ("What to Listen To", "", &[], Some(Means::Show(Panel::Hear))),
            ],
        ),
        (
            "View",
            vec![
                ("Scenes and Skins", "", &[], Some(Means::Show(Panel::Look))),
                ("Queue", "", &[], Some(Means::Show(Panel::Queue))),
                GAP,
                ("Next Scene", "", &[], Some(Means::Do(Do::Scene(1)))),
                ("Previous Scene", "", &[], Some(Means::Do(Do::Scene(-1)))),
                ("Next Skin", "", &[], Some(Means::Do(Do::Skin(1)))),
                ("Previous Skin", "", &[], Some(Means::Do(Do::Skin(-1)))),
                GAP,
                ("TV Mode", "", &[], Some(Means::Do(Do::Dark))),
                ("Small Player", "", &[], Some(Means::Do(Do::Small))),
                ("Living Wallpaper", "", &[], Some(Means::Paper)),
                ("Enter Full Screen", "f", &[Held::Command, Held::Control], Some(Means::Usual(sel!(toggleFullScreen:)))),
            ],
        ),
        (
            "Window",
            vec![
                ("Minimize", "m", COMMAND, Some(Means::Usual(sel!(performMiniaturize:)))),
                ("Zoom", "", &[], Some(Means::Usual(sel!(performZoom:)))),
                GAP,
                ("Waveline", "0", COMMAND, Some(Means::Up)),
                GAP,
                ("Bring All to Front", "", &[], Some(Means::App(sel!(arrangeInFront:)))),
            ],
        ),
        (
            "Help",
            vec![
                ("Keyboard Shortcuts", "", &[], Some(Means::Show(Panel::Keys))),
                GAP,
                ("Waveline on GitHub", "", &[], Some(Means::Page(""))),
                ("Report a Problem", "", &[], Some(Means::Page("/issues/new/choose"))),
            ],
        ),
    ]
}

/// Every line of every menu, in the order they are numbered in.
fn lines() -> impl Iterator<Item = Line> {
    menus().into_iter().flat_map(|(_, lines)| lines)
}

pub struct Clock {
    /// Whether the shortcuts from any app work. A Mac has none of them yet.
    pub keys: [bool; 2],
}

impl Clock {
    /// Puts the menus up. They stay for as long as Waveline runs.
    pub fn new(_: bool) -> Option<Self> {
        let main = MainThreadMarker::new()?;
        let app = NSApplication::sharedApplication(main);
        let picker: Retained<Picker> = unsafe { msg_send![Picker::alloc(main), init] };
        let bar = NSMenu::new(main);
        let mut number = 0;
        for (name, lines) in menus() {
            let menu = NSMenu::initWithTitle(NSMenu::alloc(main), &NSString::from_str(name));
            for (says, key, held, means) in lines {
                number += 1;
                let Some(means) = means else {
                    menu.addItem(&NSMenuItem::separatorItem(main));
                    continue;
                };
                let action = match means {
                    Means::Usual(usual) | Means::App(usual) => usual,
                    _ => sel!(pick:),
                };
                // SAFETY: the names are those of things the app, a window or the one here can do.
                let line = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(main), &NSString::from_str(says), Some(action), &NSString::from_str(key))
                };
                let mut all = NSEventModifierFlags::empty();
                for (key, flag) in [
                    (Held::Command, NSEventModifierFlags::Command),
                    (Held::Option, NSEventModifierFlags::Option),
                    (Held::Control, NSEventModifierFlags::Control),
                ] {
                    if held.contains(&key) {
                        all |= flag;
                    }
                }
                line.setKeyEquivalentModifierMask(all);
                line.setTag(number - 1);
                // SAFETY: both live as long as the menus do. Without anybody named, the window in front is asked.
                unsafe {
                    match means {
                        Means::Usual(_) => {}
                        Means::App(_) => line.setTarget(Some(&app)),
                        _ => line.setTarget(Some(&picker)),
                    }
                }
                menu.addItem(&line);
                if matches!(means, Means::Paper) {
                    PAPER.set(Some(line));
                }
            }
            let top = NSMenuItem::new(main);
            top.setSubmenu(Some(&menu));
            bar.addItem(&top);
            match name {
                "Window" => app.setWindowsMenu(Some(&menu)),
                "Help" => app.setHelpMenu(Some(&menu)),
                _ => {}
            }
        }
        app.setMainMenu(Some(&bar));
        ICON.set(icon(main, &picker));
        PICKER.set(Some(picker));
        Some(Self { keys: [false; 2] })
    }

    /// The wallpaper has a tick in the menu while it is there, and the icon is there while it is wanted.
    pub fn tell(&self, now: Now) {
        PAPER.with_borrow(|line| {
            if let Some(line) = line.as_ref().filter(|line| (line.state() != 0) != now.backdrop) {
                line.setState(isize::from(now.backdrop));
            }
        });
        ICON.with_borrow_mut(|icon| {
            let Some(icon) = icon.as_mut().filter(|icon| icon.now.as_ref() != Some(&now)) else { return };
            if icon.item.isVisible() != now.icon {
                icon.item.setVisible(now.icon);
                #[cfg(feature = "rehearsal")]
                println!("the icon at the top of the screen: {}", now.icon);
            }
            for (call, line) in &icon.lines {
                match call {
                    Call::Play | Call::Next | Call::Scene => line.setEnabled(now.on),
                    Call::Backdrop => line.setState(isize::from(now.backdrop)),
                    _ => {}
                }
            }
            // Pointed at, it says what is on.
            if let Some(button) = MainThreadMarker::new().and_then(|main| icon.item.button(main)) {
                button.setToolTip(Some(&NSString::from_str(if now.title.is_empty() { "Waveline" } else { &now.title })));
            }
            icon.now = Some(now);
        });
    }

    pub fn say(&self, _: &str) {}

    /// What was asked for from outside the window since the last look.
    pub fn calls(&self) -> impl Iterator<Item = Call> + '_ {
        let mut calls: Vec<Call> = PICKED.with_borrow_mut(|picked| picked.drain(..).collect());
        let places = given();
        if !places.is_empty() {
            calls.push(Call::Given(places));
        }
        calls.into_iter()
    }
}

/// The icon on the right with its menu, not to be seen until it is wanted.
fn icon(main: MainThreadMarker, picker: &Retained<Picker>) -> Option<Icon> {
    let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSSquareStatusItemLength);
    item.setVisible(false);
    item.button(main)?.setImage(Some(&mark()));
    let menu = NSMenu::new(main);
    // Which lines can be picked is said here, line by line.
    menu.setAutoenablesItems(false);
    let mut lines = vec![];
    for (number, (says, call)) in ICON_LINES.iter().enumerate() {
        let Some(call) = call else {
            menu.addItem(&NSMenuItem::separatorItem(main));
            continue;
        };
        // SAFETY: the name is that of what the one here can do, and it lives as long as the menu does.
        let line = unsafe {
            let line = NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(main), &NSString::from_str(says), Some(sel!(pick:)), ns_string!(""));
            line.setTarget(Some(picker));
            line
        };
        line.setTag(ICON_FROM + number as isize);
        menu.addItem(&line);
        lines.push((call.clone(), line));
    }
    item.setMenu(Some(&menu));
    Some(Icon { item, lines, now: None })
}

/// The mark as a Mac wants it up there: black and nothing else, which the Mac turns light or dark as its bar needs.
/// It is the edge of the mark in the window, at rest.
fn mark() -> Retained<NSImage> {
    let draw = block2::RcBlock::new(|place: NSRect| {
        let path = NSBezierPath::bezierPath();
        let (wide, high) = (place.size.width, place.size.height);
        for i in 0..96 {
            let a = f64::from(i) / 96.0 * std::f64::consts::TAU;
            let bend = (a * 3.0).sin() * 0.5 + (a * 2.0 - 1.1).sin() * 0.35 + (a * 5.0 + 2.0).sin() * 0.18;
            let r = 0.37 * wide.min(high) * (1.0 + 0.13 * bend);
            let at = NSPoint::new(place.origin.x + wide / 2.0 + a.cos() * r, place.origin.y + high / 2.0 + a.sin() * r);
            if i == 0 {
                path.moveToPoint(at);
            } else {
                path.lineToPoint(at);
            }
        }
        path.closePath();
        path.setLineWidth(wide.min(high) * 0.09);
        path.setLineJoinStyle(NSLineJoinStyle::Round);
        NSColor::blackColor().setStroke();
        path.stroke();
        Bool::YES
    });
    // Counted from the top, as the window counts.
    let image = NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(18.0, 18.0), true, &draw);
    image.setTemplate(true);
    image
}

/// The songs that were handed over and have not been taken yet.
pub fn given() -> Vec<PathBuf> {
    std::mem::take(&mut *GIVEN.lock().unwrap_or_else(PoisonError::into_inner))
}

/// The Finder opens songs with Waveline, or somebody drops them on its icon in the Dock.
unsafe extern "C-unwind" fn opened(_: &AnyObject, _: Sel, _: &AnyObject, places: &NSArray<NSURL>) {
    let places: Vec<PathBuf> = places.iter().filter_map(|place| place.path()).map(|place| PathBuf::from(place.to_string())).collect();
    #[cfg(feature = "rehearsal")]
    println!("handed over: {places:?}");
    GIVEN.lock().unwrap_or_else(PoisonError::into_inner).extend(places);
}

/// The icon in the Dock was pressed while Waveline was running, or it was opened once more: the window comes up,
/// wherever it went. That is the way back when it was closed and only the wallpaper stayed.
unsafe extern "C-unwind" fn again(_: &AnyObject, _: Sel, _: &AnyObject, _: Bool) -> Bool {
    #[cfg(feature = "rehearsal")]
    println!("asked for again");
    PICKED.with_borrow_mut(|picked| picked.push_back(Call::Up));
    // The Mac has nothing left to do about it.
    Bool::NO
}

/// Whatever a Mac kept of the windows from last time is safe to read.
unsafe extern "C-unwind" fn safe(_: &AnyObject, _: Sel, _: &AnyObject) -> Bool {
    Bool::YES
}

/// Teaches the one the Mac tells about the app to take songs and to bring the window back. It is the window library's
/// own, which knows nothing of either, and has to learn it before the Mac has anything to tell.
pub fn listen() {
    let Some(main) = MainThreadMarker::new() else { return };
    let app = NSApplication::sharedApplication(main);
    let Some(told) = app.delegate() else { return };
    let kind = AsRef::<AnyObject>::as_ref(&*told).class();
    // The letter for a yes is not the same on every Mac: B with Apple silicon, c with an Intel chip.
    let yes = Bool::ENCODING;
    let says = |letters: String| CString::new(letters).expect("only letters");
    let (safe_says, again_says) = (says(format!("{yes}@:@")), says(format!("{yes}@:@{yes}")));
    // SAFETY: all do what the Mac expects of these names, and take and give what the letters say: an object and its
    // name first, then one or two more objects or a yes, and nothing or a yes back.
    unsafe {
        let kind = std::ptr::from_ref(kind).cast_mut();
        objc2::ffi::class_addMethod(kind, sel!(application:openURLs:), std::mem::transmute::<Opened, Imp>(opened), c"v@:@@".as_ptr());
        objc2::ffi::class_addMethod(kind, sel!(applicationSupportsSecureRestorableState:), std::mem::transmute::<Safe, Imp>(safe), safe_says.as_ptr());
        let name = sel!(applicationShouldHandleReopen:hasVisibleWindows:);
        objc2::ffi::class_addMethod(kind, name, std::mem::transmute::<Again, Imp>(again), again_says.as_ptr());
    }
    // What it can do is looked at when it is named, so it is named again.
    app.setDelegate(None);
    app.setDelegate(Some(&told));
}
