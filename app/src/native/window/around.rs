//! What Waveline does beyond its window: the wallpaper, the icon next to the clock, the small player, and the whole
//! screen when nobody is there.

use super::super::away::{self, Away, Room, Turn};
use super::super::backdrop::{busy, room, Backdrop, Often};
use super::super::clock::{Call, Clock, Now};
use super::Open;
use crate::app::{Ask, Panel, Wish};
use crate::keys::Do;
use glutin::context::PossiblyCurrentGlContext;
use std::time::{Duration, Instant};
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::window::{Fullscreen, WindowLevel};

/// The least the window can be, and the least and the usual size of the small player.
pub const LEAST: LogicalSize<f64> = LogicalSize::new(380.0, 480.0);
const SMALL_LEAST: LogicalSize<f64> = LogicalSize::new(260.0, 146.0);
const SMALL: LogicalSize<f64> = LogicalSize::new(352.0, 198.0);
/// How far the small player keeps from the corner.
const GAP: f64 = 20.0;

/// The window as it was before it became the small player.
#[derive(Clone, Copy)]
struct Large {
    at: PhysicalPosition<i32>,
    size: PhysicalSize<u32>,
    maximized: bool,
}

/// How things were before the picture took the screen.
#[derive(Clone, Copy)]
struct Was {
    closed: bool,
    minimized: bool,
    small: bool,
}

pub struct Around {
    pub backdrop: Option<Backdrop>,
    pub clock: Option<Clock>,
    /// The window is closed, and Waveline goes on without it.
    pub closed: bool,
    away: Away,
    back: Option<Was>,
    large: Option<Large>,
    /// Something else fills a screen, such as a game.
    busy: bool,
    look: Often,
    /// When the desktop could not be used, it is tried again now and then.
    again: Often,
    /// It worked before, so when it doesn't now, that will pass: the desktop itself is starting again.
    hung: bool,
    said: bool,
    /// When the next picture is due while there is no screen to wait for.
    next: Instant,
}

impl Around {
    pub fn new(clock: Option<Clock>, closed: bool) -> Self {
        Self {
            backdrop: None,
            clock,
            closed,
            away: Away::default(),
            back: None,
            large: None,
            busy: false,
            look: Often::new(Duration::from_secs(1)),
            again: Often::new(Duration::from_secs(3)),
            hung: false,
            said: false,
            next: Instant::now(),
        }
    }

    /// Somebody can see the wallpaper, and the computer has nothing more important to do.
    pub fn behind(&self) -> bool {
        !self.busy && self.backdrop.as_ref().is_some_and(Backdrop::seen)
    }

    /// Waits until another picture is due, so many a second.
    pub fn breathe(&mut self, pace: f64) {
        let now = Instant::now();
        self.next = (self.next + Duration::from_secs_f64(1.0 / pace)).clamp(now, now + Duration::from_millis(50));
        std::thread::sleep(self.next - now);
    }
}

impl Open {
    /// The window is there to be looked at.
    pub fn in_sight(&self) -> bool {
        let size = self.window.inner_size();
        !self.around.closed && self.window.is_minimized() != Some(true) && size.width > 0 && size.height > 0
    }

    /// Once a round, before anything is drawn.
    pub fn look_around(&mut self) {
        #[cfg(feature = "rehearsal")]
        self.rehearse();
        let calls: Vec<Call> = self.around.clock.as_ref().map(|clock| clock.calls().collect()).unwrap_or_default();
        for call in calls {
            self.answer(call);
        }
        if self.around.look.now() {
            // The picture over the whole screen is not something else.
            self.around.busy = !self.app.show.dark && busy();
        }
        self.paper();
        self.empty_room();
        // Neither a question nor a list has room in the small player.
        if self.app.home.small && (self.app.ask.is_some() || self.app.panel != Panel::None) {
            self.small();
        }
        let own = &self.app.show.settings.own;
        let now = Now {
            icon: own.stays || own.backdrop || self.around.closed,
            title: self.app.on().map(|on| on.title).unwrap_or_default(),
            on: self.app.is_on(),
            backdrop: self.around.backdrop.is_some(),
            before: self.app.home.kept.is_some(),
        };
        if let Some(clock) = &self.around.clock {
            clock.tell(now);
        }
    }

    #[cfg(feature = "rehearsal")]
    fn rehearse(&mut self) {
        for (what, with) in self.script.outside() {
            match (what.as_str(), with.as_str()) {
                ("end", _) => self.closing = true,
                ("call", "window") => self.answer(Call::Window),
                ("call", "close") => self.close(),
                ("call", "small") => self.answer(Call::Small),
                ("call", "backdrop") => self.answer(Call::Backdrop),
                ("call", "play") => self.answer(Call::Play),
                ("call", "quit") => self.answer(Call::Quit),
                _ => println!(
                    "{with}: seen {}, closed {}, minimized {:?}, full {}, small {}, dark {}, size {:?}, at {:?}, backdrop {}, drawn {}, picture {:?}, on {:?}, asks {:?}",
                    self.window.is_visible().unwrap_or_default(),
                    self.around.closed,
                    self.window.is_minimized(),
                    self.window.fullscreen().is_some(),
                    self.app.home.small,
                    self.app.show.dark,
                    <[u32; 2]>::from(self.window.inner_size()),
                    self.window.outer_position().map(|at| [at.x, at.y]),
                    self.around.backdrop.is_some(),
                    self.around.behind(),
                    self.picture.as_ref().map(|picture| [picture.width, picture.height]),
                    self.app.on().map(|on| on.title),
                    self.app.ask,
                ),
            }
        }
    }

    pub fn answer(&mut self, call: Call) {
        match call {
            Call::Window if self.in_sight() && self.window.has_focus() => self.put_away(),
            Call::Window | Call::Up => self.come_up(),
            Call::Play => self.app.run(Do::Play),
            Call::Next => self.app.run(Do::Next),
            Call::Scene => self.app.run(Do::Scene(1)),
            Call::Backdrop => {
                self.app.toggle_backdrop();
                if self.app.ask == Some(Ask::Backdrop) {
                    self.come_up();
                }
            }
            Call::Small => {
                self.come_up();
                if !self.app.home.small {
                    self.small();
                }
            }
            Call::Before => self.app.wishes.push(Wish::Before),
            Call::Quit => self.closing = true,
            Call::Given(places) => {
                self.come_up();
                self.app.dropped(places.into_iter().filter(|place| place.exists()).collect());
            }
        }
    }

    /// Somebody closed the window. That is the end, unless they want it to stay or it is still their wallpaper.
    pub fn close(&mut self) {
        let own = &self.app.show.settings.own;
        if self.around.clock.is_none() || !(own.stays || own.backdrop) {
            self.closing = true;
            return;
        }
        self.put_away();
        if let Some(clock) = self.around.clock.as_ref().filter(|_| !std::mem::replace(&mut self.around.said, true)) {
            clock.say("Still here, next to the clock. Press the icon to open the window again.");
        }
    }

    fn put_away(&mut self) {
        // Without an icon there would be no way back.
        if self.around.clock.is_none() {
            return self.window.set_minimized(true);
        }
        self.app.go_light();
        self.window.set_fullscreen(None);
        self.around.closed = true;
        self.window.set_visible(false);
    }

    pub fn come_up(&mut self) {
        self.around.closed = false;
        self.window.set_minimized(false);
        if self.shown {
            self.window.set_visible(true);
        }
        self.window.focus_window();
    }

    /// Hangs the wallpaper up, or takes it down.
    fn paper(&mut self) {
        let wanted = self.app.show.settings.own.backdrop && self.app.show.settings.warned;
        let fine = self.around.backdrop.as_mut().is_none_or(Backdrop::tend);
        if self.around.backdrop.is_some() && !(wanted && fine) {
            // What it drew on goes, so something else has to be there to draw on first.
            let _ = self.context.make_current(&self.surface);
            self.around.backdrop = None;
        }
        if !wanted {
            self.around.hung = false;
        }
        if !wanted || self.around.backdrop.is_some() || (self.around.hung && !self.around.again.now()) {
            return;
        }
        match Backdrop::new(&self.config, &self.context) {
            Ok(backdrop) => {
                self.around.backdrop = Some(backdrop);
                self.around.hung = true;
            }
            Err(why) if !self.around.hung => {
                eprintln!("no wallpaper: {why}");
                self.app.show.settings.own.backdrop = false;
                self.app.say("This desktop has no place for a living wallpaper.");
            }
            Err(_) => {}
        }
        let _ = self.context.make_current(&self.surface);
    }

    /// Takes the screen when there is music and nobody is there, and gives it back.
    fn empty_room(&mut self) {
        let dt = self.last.elapsed().as_secs_f64().min(0.5);
        let now = Room {
            idle: away::idle(),
            after: self.app.show.settings.own.away.filter(|_| self.app.show.settings.warned),
            silent: self.app.is_on().then_some(self.app.silent),
            busy: self.around.busy,
            dark: self.app.show.dark || self.app.show.wall,
        };
        match self.around.away.step(now, dt) {
            Some(Turn::Take) => {
                self.around.back = Some(Was { closed: self.around.closed, minimized: self.window.is_minimized() == Some(true), small: self.app.home.small });
                if self.app.home.small {
                    self.small();
                }
                self.around.closed = false;
                self.window.set_minimized(false);
                self.window.set_window_level(WindowLevel::AlwaysOnTop);
                self.window.set_fullscreen(Some(Fullscreen::Borderless(None)));
                self.window.set_visible(self.shown);
                self.app.go_dark(None);
            }
            Some(Turn::Give) => {
                self.app.go_light();
                self.window.set_fullscreen(None);
                self.window.set_window_level(WindowLevel::Normal);
                if let Some(was) = self.around.back.take() {
                    if was.small {
                        self.small();
                    }
                    if was.closed {
                        self.around.closed = true;
                        self.window.set_visible(false);
                    } else if was.minimized {
                        self.window.set_minimized(true);
                    }
                }
            }
            // Left by hand: whoever did that is here and wants the window.
            None if self.around.back.is_some() && !self.around.away.has => {
                self.around.back = None;
                self.window.set_window_level(WindowLevel::Normal);
            }
            None => {}
        }
    }

    /// Turns the window into the small player, or back.
    pub fn small(&mut self) {
        let window = &self.window;
        if let Some(was) = self.around.large.take() {
            self.app.home.small = false;
            window.set_window_level(WindowLevel::Normal);
            window.set_min_inner_size(Some(LEAST));
            let _ = window.request_inner_size(was.size);
            window.set_outer_position(was.at);
            window.set_maximized(was.maximized);
            return;
        }
        self.app.go_light();
        window.set_fullscreen(None);
        let maximized = window.is_maximized();
        window.set_maximized(false);
        let at = window.outer_position().unwrap_or_default();
        self.around.large = Some(Large { at, size: window.inner_size(), maximized });
        self.app.home.small = true;
        self.app.panel = Panel::None;
        let scale = window.scale_factor();
        let size: PhysicalSize<i32> = SMALL.to_physical(scale);
        let here = [at.x + self.around.large.map_or(0, |large| large.size.width as i32) / 2, at.y + 40];
        let gap = (GAP * scale) as i32;
        let corner = room(here).map(|room| [room[2] - size.width - gap, room[3] - size.height - gap]);
        // Where it was put last, as long as there is still a screen there.
        let last = self.app.show.settings.own.small.filter(|at| room([at[0] + size.width / 2, at[1] + size.height / 2]).is_some());
        window.set_min_inner_size(Some(SMALL_LEAST));
        let _ = window.request_inner_size(PhysicalSize::new(size.width as u32, size.height as u32));
        if let Some([x, y]) = last.or(corner) {
            window.set_outer_position(PhysicalPosition::new(x, y));
        }
        window.set_window_level(WindowLevel::AlwaysOnTop);
    }

    /// Remembers where the window is, for the next time.
    pub fn remember(&mut self) {
        let window = &self.window;
        if !self.shown || !self.in_sight() || self.app.show.dark || window.fullscreen().is_some() || window.is_maximized() {
            return;
        }
        let Ok(at) = window.outer_position() else { return };
        let own = &mut self.app.show.settings.own;
        if self.app.home.small {
            own.small = Some([at.x, at.y]);
        } else if self.around.large.is_none() {
            let size = window.inner_size();
            own.window = Some([at.x, at.y, size.width as i32, size.height as i32]);
        }
    }
}
