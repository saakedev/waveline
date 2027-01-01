//! What Waveline does beyond its window: the wallpaper, the icon next to the clock, the small player, and the whole
//! screen when nobody is there.

use super::super::away::{self, Away, Room, Turn};
use super::super::backdrop::{busy, room, Backdrop, Often};
use super::super::before::{Before, NOTHING};
use super::super::clock::{Call, Clock, Now};
use super::super::lamps::{self, Lamps};
use super::super::newer::{self, After, Moment, Newer, Watch};
use super::Open;
use crate::app::{Ask, Note, Offer, Panel};
use crate::keys::Do;
#[cfg(not(target_os = "macos"))]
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
    bounds: [i32; 4],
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
    pub lamps: Option<Lamps>,
    #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
    portable: Option<super::super::update::Watch>,
    watch: Option<Watch>,
    newer: Option<Newer>,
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
    /// `hung` says that there was a wallpaper last time. Then it is worth waiting for the desktop, which may not be there yet
    /// right after somebody signed in.
    pub fn new(clock: Option<Clock>, closed: bool, hung: bool, home: &mut crate::app::Home) -> Self {
        let around = Self {
            backdrop: None,
            clock,
            lamps: None,
            #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
            portable: super::super::update::Watch::new(&mut home.update_status),
            watch: None,
            newer: None,
            closed,
            away: Away::default(),
            back: None,
            large: None,
            busy: false,
            look: Often::new(Duration::from_secs(1)),
            again: Often::new(Duration::from_secs(3)),
            hung,
            said: false,
            next: Instant::now(),
        };
        home.updates = around.can_renew();
        around
    }

    /// Whether this Waveline can put a newer one in its place.
    pub fn can_renew(&self) -> bool {
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if self.portable.is_some() {
            return true;
        }
        folder().is_some()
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

/// Where a newer Waveline would wait.
fn folder() -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    return super::super::install::newer();
    #[cfg(not(windows))]
    None
}

fn start(newer: &Newer, after: After) -> std::io::Result<()> {
    #[cfg(windows)]
    return super::super::install::renew(&newer.file, after);
    #[cfg(not(windows))]
    Err(std::io::Error::other(format!("{} can't move in here, {after:?}", newer.version)))
}

impl Open {
    /// The window is there to be looked at.
    pub fn in_sight(&self) -> bool {
        let size = self.window.inner_size();
        // Before it has come up for the first time there is nothing over it yet that would count.
        let covered = self.shown && self.covered;
        // What a Mac said when the window was covered may be old by now, so a covered window is asked itself.
        #[cfg(target_os = "macos")]
        let covered = covered && !super::super::mac::window::seen(&self.window);
        !self.around.closed && !covered && self.window.is_minimized() != Some(true) && size.width > 0 && size.height > 0
    }

    /// Once a round, before anything is drawn.
    pub fn look_around(&mut self) {
        #[cfg(feature = "rehearsal")]
        self.rehearse();
        let calls: Vec<Call> = self.around.clock.as_ref().map(|clock| clock.calls().collect()).unwrap_or_default();
        #[cfg(target_os = "linux")]
        let calls = calls.into_iter().chain(super::super::bus::calls());
        for call in calls {
            self.answer(call);
        }
        if self.around.look.now() {
            // The picture over the whole screen is not something else.
            self.around.busy = !self.app.show.dark && busy();
        }
        #[cfg(target_os = "macos")]
        {
            self.app.home.lights = super::super::mac::window::lights(&self.window, f64::from(crate::ui::LINE), self.face.awake(), self.app.home.small);
            super::super::mac::allow::explain(&mut self.app);
        }
        #[cfg(target_os = "linux")]
        if let Some((_, why)) = self.app.trouble.take() {
            self.app.say(match why {
                crate::sound::Trouble::Missing => "To listen, Waveline needs pactl and parec. Install the package pulseaudio-utils.",
                _ => "Waveline can’t listen to that right now.",
            });
        }
        self.paper();
        self.empty_room();
        // Here and not where the window is drawn: a window that is put away while it fills the screen is not drawn again,
        // and the computer has to be able to sleep then.
        super::awake((self.app.show.dark && self.in_sight()) || self.wall_in_sight().is_some());
        self.light_up();
        self.look_for_newer();
        self.app.start_front(self.in_sight() && !self.app.home.small, None);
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
        let frame = &self.app.frame;
        self.script.hears(frame.signal.then_some(frame.level), frame.hits.low);
        for (what, with) in self.script.outside() {
            match (what.as_str(), with.as_str()) {
                ("end", _) => self.closing = true,
                ("call", "window") => self.answer(Call::Window),
                ("call", "close") => self.close(),
                ("lamps", _) => println!("glowing: {:?}", self.app.home.lamps),
                ("call", "small") => self.answer(Call::Small),
                ("call", "backdrop") => self.answer(Call::Backdrop),
                ("call", "play") => self.answer(Call::Play),
                ("call", "quit") => self.answer(Call::Quit),
                // Something else to listen to, as it would be written down, or the microphone.
                ("listen", "microphone") => self.app.listen(crate::sound::Source::Microphone),
                ("listen", kept) => crate::sound::Source::from_kept(kept).into_iter().for_each(|source| self.app.listen(source)),
                #[cfg(target_os = "macos")]
                ("hears", _) => super::super::ear::tell(),
                // Which screens there are, and the window moved to another one of them.
                ("screens", _) => {
                    for screen in self.window.available_monitors() {
                        println!("a screen at {:?} of {:?}, {} dots for one", screen.position(), screen.size(), screen.scale_factor());
                    }
                }
                ("put", _) => {
                    let here = self.window.current_monitor();
                    if let Some(other) = self.window.available_monitors().find(|screen| Some(screen) != here.as_ref()) {
                        // Counted the way the screen it goes to counts, which may be sharper than the one it is on.
                        let at = other.position().to_logical::<f64>(other.scale_factor());
                        self.window.set_outer_position(winit::dpi::LogicalPosition::new(at.x + 80.0, at.y + 80.0));
                    }
                }
                ("heard", _) => println!("{with}: listens {}, loud {:.2} now, {}", self.app.is_on(), self.app.frame.level, self.script.heard()),
                _ => println!(
                    "{with}: seen {}, closed {}, minimized {:?}, full {}, small {}, dark {}, size {:?}, at {:?}, backdrop {}, drawn {}, picture {:?}, listens {}, loud {:.2}, on {:?}, asks {:?}",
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
                    self.app.is_on(),
                    self.app.frame.level,
                    self.app.on().map(|on| on.title),
                    self.app.ask,
                ),
            }
            #[cfg(target_os = "macos")]
            if what == "state" {
                println!("sight at {with}: covered {}, {}", self.covered, super::super::mac::window::sight(&self.window));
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
            Call::Before => self.app.save_before(),
            Call::Quit => self.closing = true,
            #[cfg(windows)]
            Call::End => {
                // An update can finish while the installer asks us to exit. Ignore queued results and do not poll again.
                self.around.watch = None;
                self.app.home.updates = false;
                if let Some(newer) = self.around.newer.take() {
                    newer.forbid();
                }
                self.closing = true;
            }
            #[cfg(target_os = "linux")]
            Call::Loud(volume) => self.app.loud(f64::from(volume) / 100.0),
            Call::Given(places) => {
                self.come_up();
                self.app.dropped(places.into_iter().filter(|place| place.exists()).collect());
            }
            #[cfg(target_os = "macos")]
            Call::Do(what) => self.app.run(what),
            #[cfg(target_os = "macos")]
            Call::Show(panel) => {
                self.come_up();
                self.app.panel = panel;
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
        #[cfg(target_os = "linux")]
        super::super::front::bring(&self.window, &super::super::bus::word());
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

    /// Looks for a newer Waveline, says so once when there is one, and lets it move in when nobody would notice.
    fn look_for_newer(&mut self) {
        self.tell_newer();
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if let Some(watch) = &mut self.around.portable {
            let home = &mut self.app.home;
            let waiting = home.newer.is_some();
            watch.poll(self.app.show.settings.own.newer, std::mem::take(&mut home.check_now), &mut home.update_status, &mut home.newer);
            if !waiting && home.newer.is_some() {
                self.app.note = Some(Note { text: home.update_status.clone(), until: Instant::now() + Duration::from_secs(15), offer: Some(Offer::Renew) });
            }
            return;
        }
        if !self.app.show.settings.own.newer {
            if let Some(newer) = self.around.newer.take() {
                newer.forbid();
            }
            (self.around.watch, self.app.home.newer) = (None, None);
        }
        if let Some(after) = self.around.newer.as_ref().and_then(|_| self.moment().is_free()) {
            self.renew(after);
        }
        if self.app.home.updates && self.app.show.settings.own.newer && self.around.watch.is_none() {
            self.around.watch = folder().and_then(Watch::new);
        }
        let Some(newer) = self.around.watch.as_ref().and_then(Watch::ready) else { return };
        let text = format!("Waveline {} is here and moves in by itself. Restart to have it now.", newer.version);
        self.app.home.newer = Some(newer.version.clone());
        newer.allow();
        self.around.newer = Some(newer);
        self.app.note = Some(Note { text, until: Instant::now() + Duration::from_secs(12), offer: Some(Offer::Renew) });
    }

    fn moment(&self) -> Moment {
        Moment {
            idle: away::idle(),
            silent: self.app.is_on().then_some(self.app.silent),
            closed: self.around.closed,
            in_sight: self.in_sight() && !self.app.home.small,
            busy: self.around.busy
                || self.app.show.dark
                || self.wall.is_some()
                || self.clip.is_some()
                || self.before.is_some()
                || self.app.ask.is_some()
                || self.app.dropping
                || self.app.songs.holds_update(),
        }
    }

    /// Says once that this is a newer Waveline than last time, when somebody is there to read it.
    fn tell_newer(&mut self) {
        let (now, own) = (newer::here(), &mut self.app.show.settings.own);
        if own.last == Some(now) || self.around.closed || !self.shown {
            return;
        }
        if own.last.replace(now).is_some_and(|last| last < now) {
            let text = format!("Waveline is now version {}.", env!("CARGO_PKG_VERSION"));
            self.app.note = Some(Note { text, until: Instant::now() + Duration::from_secs(10), offer: Some(Offer::News) });
        }
    }

    /// Lets the newer one move in after this one has ended, if there is one. Nothing opens then.
    pub fn move_in(&mut self) {
        if let Some(newer) = self.around.newer.take() {
            if let Err(why) = start(&newer, After::Rest) {
                eprintln!("the newer one did not start: {why}");
            }
        }
    }

    /// Starts the newer one, which waits until this one has ended, takes its place and comes back.
    pub fn renew(&mut self, after: After) {
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        if self.around.portable.is_some() && self.app.home.newer.is_some() && matches!(after, After::Open) {
            self.remember();
            self.app.close_book();
            let songs = &self.app.songs;
            let resume = songs.queue.current().filter(|_| self.app.is_own()).map(|t| (t.id, songs.position(), songs.playing()));
            if let Err(error) = self.around.portable.as_ref().unwrap().restart(resume) {
                eprintln!("Could not restart Waveline: {error}");
                self.app.say("Couldn’t restart. The update will open next time.");
            }
            return;
        }
        let Some(newer) = self.around.newer.take() else { return };
        // It has its chance now. If that fails, the old one opens as usual.
        newer.forbid();
        match start(&newer, after) {
            Ok(()) => self.closing = true,
            Err(why) => {
                eprintln!("the newer one did not open: {why}");
                self.app.home.newer = None;
                self.app.say("The update could not start. You can get it from the website instead.");
            }
        }
    }

    pub fn starts(&mut self, on: bool) {
        #[cfg(windows)]
        if super::super::install::set_starts(on).is_ok() {
            self.app.home.starts = on;
        } else {
            self.app.say("Windows did not allow that.");
        }
        #[cfg(not(windows))]
        let _ = on;
    }

    /// Has the lights of the computer follow the scene for as long as there is music.
    fn light_up(&mut self) {
        let wanted = self.app.show.settings.own.lamps && self.app.is_on();
        if wanted != self.around.lamps.is_some() {
            self.around.lamps = if wanted { Lamps::new().ok() } else { None };
        }
        let frame = &self.app.frame;
        self.app.home.lamps = self
            .around
            .lamps
            .as_ref()
            .map(|lamps| {
                lamps.aim(lamps::glow(&self.app.stops, &frame.spectrum, if self.app.is_on() && frame.signal { frame.level } else { 0.0 }));
                lamps.found()
            })
            .unwrap_or_default();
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

    /// Keeps the last thirty seconds, for as long as somebody wants that.
    pub fn look_back(&mut self, picture: Option<(Option<glow::Framebuffer>, [i32; 2])>, now: Instant) {
        let (wanted, tall) = (self.app.show.settings.own.before, self.app.show.settings.own.tall);
        if self.before.as_ref().is_some_and(|before| !wanted || before.tall != tall) {
            self.before = None;
        }
        // It begins with the first picture there is, not while nothing is on.
        if let (true, None, Some(_), true) = (wanted, &self.before, picture, self.app.is_on()) {
            match Before::new(self.engine.gl(), tall, self.app.songs.player.record()) {
                Ok(before) => self.before = Some(before),
                Err(why) => self.stop_looking_back(&why.to_string()),
            }
        }
        let Some(before) = &mut self.before else {
            self.app.home.kept = None;
            return;
        };
        if let Some((from, size)) = picture.filter(|_| self.app.is_on()) {
            before.take(from, size, now);
        }
        self.app.home.kept = Some(before.kept(now));
        let Some(saved) = before.saved() else { return };
        let words = match &saved.place {
            Ok(_) => "The last 30 seconds are in your videos.",
            Err(why) if why == NOTHING => "Nothing has been on yet. Play something first.",
            Err(_) => "The last 30 seconds could not be saved.",
        };
        // Somebody who isn't looking at the window has to hear of it somewhere else.
        if let Some(clock) = self.around.clock.as_ref().filter(|_| !self.window.has_focus()) {
            clock.say(words);
        }
        match saved.place {
            Err(why) if why != NOTHING => self.stop_looking_back(&why),
            Err(_) => self.app.say(words),
            place => self.app.clipped(place.map(Some), saved.silent),
        }
    }

    fn stop_looking_back(&mut self, why: &str) {
        eprintln!("the last seconds are not kept: {why}");
        (self.before, self.app.show.settings.own.before) = (None, false);
        self.app.say("The last 30 seconds could not be kept on this computer.");
    }

    pub fn save_before(&mut self) {
        let place = super::clip::place(&self.app.clip_title());
        if let (Some(before), Some(place)) = (&mut self.before, place) {
            before.save(place);
        } else {
            self.app.say("Nothing has been on yet. Play something first.");
        }
    }

    /// Turns the window into the small player, or back.
    pub fn small(&mut self) {
        let window = &self.window;
        if let Some(was) = self.around.large.take() {
            self.app.home.small = false;
            window.set_window_level(WindowLevel::Normal);
            #[cfg(target_os = "macos")]
            super::super::mac::window::floats(window, false);
            window.set_min_inner_size(Some(LEAST));
            let screens: Vec<_> = window.available_monitors().map(|screen| super::extent(&screen)).collect();
            let [x, y, wide, high] = super::back(was.bounds, &screens, window.current_monitor().map(|screen| super::extent(&screen)));
            #[cfg(target_os = "macos")]
            {
                // The small player may now be on a screen with a different scale. Keep both requests in points.
                let _ = window.request_inner_size(LogicalSize::new(wide, high));
                window.set_outer_position(winit::dpi::LogicalPosition::new(x, y));
            }
            #[cfg(not(target_os = "macos"))]
            {
                window.set_outer_position(PhysicalPosition::new(x, y));
                let _ = window.request_inner_size(PhysicalSize::new(wide as u32, high as u32));
            }
            window.set_maximized(was.maximized);
            return;
        }
        self.app.go_light();
        window.set_fullscreen(None);
        let maximized = window.is_maximized();
        window.set_maximized(false);
        let at = window.outer_position().unwrap_or_default();
        let full = window.inner_size();
        let scale = window.scale_factor();
        let bounds = [at.x, at.y, full.width as i32, full.height as i32];
        #[cfg(target_os = "macos")]
        let bounds = super::points(bounds, scale);
        self.around.large = Some(Large { bounds, maximized });
        self.app.home.small = true;
        self.app.panel = Panel::None;
        let size: PhysicalSize<i32> = SMALL.to_physical(scale);
        let here = [at.x + full.width as i32 / 2, at.y + 40];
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
        #[cfg(target_os = "macos")]
        super::super::mac::window::floats(window, true);
    }

    /// Remembers where the window is, for the next time.
    pub fn remember(&mut self) {
        let window = &self.window;
        if !self.shown || !self.in_sight() || self.app.show.dark || window.fullscreen().is_some() || window.is_maximized() {
            return;
        }
        // On Wayland nobody learns where a window is, only how large. There the size is counted in points, because it is
        // asked for again before anybody knows how sharp the screen is.
        #[cfg(target_os = "linux")]
        if window.outer_position().is_err() {
            let size = window.inner_size().to_logical::<i32>(window.scale_factor());
            self.app.show.settings.own.window = Some([0, 0, size.width, size.height]);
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
