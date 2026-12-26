//! Plays a script instead of a person, for tests that nobody may see: `WAVELINE_TEST_SCRIPT` holds lines such as
//! `2 move 400,300`, `2.5 click 1200,700`, `3 key M`, `4 shot one.png` and `5 quit`, each with its second.

use egui::{pos2, Event, Key, Modifiers, PointerButton, RawInput};
use glow::HasContext;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// A file that was let go over the window.
#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|error| error.to_string())
    }
}

pub struct Script {
    lines: VecDeque<(f32, String, String)>,
    began: Instant,
    after: Vec<(String, String)>,
    pictures: u32,
    slowest: f32,
    last: Instant,
    /// Files are held over the window.
    held: bool,
    /// Where the script is, in seconds, on a computer that gets stuck for a long while: `WAVELINE_TEST_PATIENT`. Time
    /// in which no picture came is time in which nobody could have done the next thing either.
    patient: Option<(f32, Instant)>,
    heard: Heard,
}

/// What was heard since somebody last asked.
struct Heard {
    since: Instant,
    loudest: f64,
    kicks: u32,
    /// A kick is going on.
    kicking: bool,
    /// Since when it has been quiet, and the longest that ever took.
    quiet: Instant,
    longest: f32,
}

impl Heard {
    fn new() -> Self {
        let now = Instant::now();
        Self { since: now, loudest: 0.0, kicks: 0, kicking: false, quiet: now, longest: 0.0 }
    }
}

/// How long ago somebody last touched the computer, as far as the test is concerned.
static IDLE: Mutex<Option<f64>> = Mutex::new(None);
/// Whether something else fills the screen.
pub static BUSY: AtomicBool = AtomicBool::new(false);

pub fn idle() -> Option<f64> {
    Some(IDLE.lock().ok()?.unwrap_or(0.0))
}

/// What has nothing to do with the window.
const OUTSIDE: [&str; 17] =
    ["gone", "second", "lamps", "idle", "busy", "call", "desktop", "tell", "state", "end", "screen", "listen", "hears", "heard", "beside", "screens", "put"];

impl Script {
    pub fn new() -> Self {
        let text = std::env::var("WAVELINE_TEST_SCRIPT").unwrap_or_default();
        let lines = text
            .split([';', '\n'])
            .filter_map(|line| {
                let mut words = line.trim().splitn(3, ' ');
                Some((words.next()?.parse().ok()?, words.next()?.to_string(), words.next().unwrap_or_default().to_string()))
            })
            .collect();
        let now = Instant::now();
        let patient = std::env::var_os("WAVELINE_TEST_PATIENT").map(|_| (0.0, now));
        Self { lines, began: now, after: vec![], pictures: 0, slowest: 0.0, last: now, held: false, patient, heard: Heard::new() }
    }

    /// Once a round: how loud it is, if anything is heard, and how hard the kick is.
    pub fn hears(&mut self, level: Option<f64>, kick: f64) {
        let heard = &mut self.heard;
        heard.loudest = heard.loudest.max(level.unwrap_or_default());
        heard.kicks += u32::from(kick > 0.4 && !heard.kicking);
        heard.kicking = kick > if heard.kicking { 0.2 } else { 0.4 };
        if level.is_some_and(|level| level > 0.2) {
            heard.quiet = Instant::now();
        }
        heard.longest = heard.longest.max(heard.quiet.elapsed().as_secs_f32());
    }

    /// What was heard since this was last asked. A single moment says little: between two kicks it is quiet.
    pub fn heard(&mut self) -> String {
        let Heard { since, loudest, kicks, longest, .. } = std::mem::replace(&mut self.heard, Heard::new());
        format!("{loudest:.2} at most and {kicks} kicks in {:.1} s, quiet for {longest:.1} s", since.elapsed().as_secs_f32())
    }

    /// How many seconds into the script it is.
    fn now(&self) -> f32 {
        self.patient.map_or_else(|| self.began.elapsed().as_secs_f32(), |(at, _)| at)
    }

    /// The next line, if it is time for it and it is one of these.
    fn due(&mut self, which: impl Fn(&str) -> bool) -> Option<(String, String)> {
        let (at, what, _) = self.lines.front()?;
        if *at > self.now() || !which(what) {
            return None;
        }
        self.lines.pop_front().map(|(_, what, with)| (what, with))
    }

    /// What goes on whether or not there is a window: everything that comes before the next thing somebody does in it.
    pub fn outside(&mut self) -> Vec<(String, String)> {
        if let Some((at, seen)) = &mut self.patient {
            *at += seen.elapsed().as_secs_f32().min(0.25);
            *seen = Instant::now();
        }
        let mut all = vec![];
        while let Some((what, with)) = self.due(|what| OUTSIDE.contains(&what)) {
            match what.as_str() {
                "idle" => *IDLE.lock().expect("nobody else fails") = with.parse().ok(),
                "busy" => BUSY.store(with == "yes", Ordering::Relaxed),
                // Another Waveline, opened while this one is.
                "second" => {
                    let me = std::env::current_exe().expect("this program");
                    let other = std::process::Command::new(me).args(with.split_whitespace()).env_remove("WAVELINE_TEST_SCRIPT").spawn();
                    std::thread::spawn(move || println!("the second one ended: {:?}", other.and_then(|mut other| other.wait())));
                }
                // The whole screen as it is now, with everything else that is on it. One file for each screen.
                #[cfg(target_os = "macos")]
                "screen" => {
                    let taken = std::process::Command::new("screencapture").arg("-x").args(with.split_whitespace()).status();
                    println!("{with}: {:?}", taken.map(|ended| ended.success()));
                }
                // A screen more than there is.
                #[cfg(target_os = "macos")]
                "beside" => super::mac::pretend::screen(&with),
                #[cfg(windows)]
                "desktop" => super::backdrop::pretend::desktop(),
                #[cfg(windows)]
                "gone" => super::backdrop::pretend::gone(),
                #[cfg(windows)]
                "tell" => super::backdrop::pretend::tell(),
                _ => all.push((what, with)),
            }
        }
        all
    }

    pub fn play(&mut self, input: &mut RawInput) {
        while self.lines.front().is_some_and(|(at, what, _)| !OUTSIDE.contains(&what.as_str()) && *at <= self.now()) {
            let Some((_, what, with)) = self.lines.pop_front() else { return };
            let place = || with.split_once(',').and_then(|(x, y)| Some(pos2(x.parse().ok()?, y.parse().ok()?))).unwrap_or_default();
            match what.as_str() {
                "move" => input.events.push(Event::PointerMoved(place())),
                "click" => {
                    input.events.push(Event::PointerMoved(place()));
                    for pressed in [true, false] {
                        input.events.push(Event::PointerButton { pos: place(), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
                    }
                }
                "down" | "up" => {
                    input.events.push(Event::PointerMoved(place()));
                    let pressed = what == "down";
                    input.events.push(Event::PointerButton { pos: place(), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
                }
                "hold" => self.held = !self.held,
                "drop" => input.dropped_files.push(Arc::new(Dropped(with.into()))),
                "scroll" => {
                    let by = place().to_vec2();
                    input.events.push(Event::MouseWheel {
                        unit: egui::MouseWheelUnit::Point,
                        delta: by,
                        source: egui::MouseWheelSource::Wheel,
                        phase: egui::TouchPhase::Move,
                        modifiers: Modifiers::NONE,
                    });
                }
                "key" => {
                    let (shift, name) = with.strip_prefix("Shift+").map_or((false, with.as_str()), |name| (true, name));
                    let modifiers = Modifiers { shift, ..Modifiers::NONE };
                    let key = Key::from_name(name).unwrap_or(Key::F35);
                    for pressed in [true, false] {
                        input.events.push(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
                    }
                }
                _ => self.after.push((what, with)),
            }
        }
        input.hovered_files.clear();
        if self.held {
            input.hovered_files.push(egui::HoveredFile::default());
        }
    }

    /// True when it is over.
    pub fn after(&mut self, gl: &glow::Context, size: [u32; 2], wrong: u32) -> bool {
        self.pictures += 1;
        self.slowest = self.slowest.max(self.last.elapsed().as_secs_f32());
        self.last = Instant::now();
        if wrong != glow::NO_ERROR {
            println!("OpenGL error {wrong:#x} after {:.1} s", self.began.elapsed().as_secs_f32());
        }
        for (what, with) in std::mem::take(&mut self.after) {
            match what.as_str() {
                "shot" => save(gl, size, &with),
                // The other window takes its own picture.
                "wall" | "paper" => self.after.push((what, with)),
                "count" => {
                    println!("{with}: {} pictures, the slowest took {:.1} ms", self.pictures, self.slowest * 1000.0);
                    (self.pictures, self.slowest) = (0, 0.0);
                }
                "quit" => return true,
                other => println!("nobody knows how to {other}"),
            }
        }
        false
    }
}

impl Script {
    /// The picture that was asked for of the other window.
    pub fn wall(&mut self, gl: &glow::Context, size: [u32; 2]) {
        self.other("wall", gl, size);
    }

    /// The same of the wallpaper, on the first screen it is on.
    pub fn paper(&mut self, gl: &glow::Context, size: [u32; 2]) {
        while let Some((what, with)) = self.due(|what| what == "paper") {
            self.after.push((what, with));
        }
        self.other("paper", gl, size);
    }

    fn other(&mut self, which: &str, gl: &glow::Context, size: [u32; 2]) {
        if let Some(at) = self.after.iter().position(|(what, _)| what == which) {
            save(gl, size, &self.after.remove(at).1);
        }
    }
}

/// Prints once what a screen reader is told, when one has asked for it.
#[derive(Default)]
pub struct Reader {
    printed: u32,
}

impl Reader {
    pub fn follow(context: &egui::Context) {
        if std::env::var_os("WAVELINE_TEST_READER").is_some() {
            context.enable_accesskit();
            context.add_plugin(Self::default());
        }
    }
}

impl egui::Plugin for Reader {
    fn debug_name(&self) -> &'static str {
        "reader"
    }
    fn output_hook(&mut self, _: &egui::Context, output: &mut egui::FullOutput) {
        let Some(tree) = &output.platform_output.accesskit_update else { return };
        self.printed += 1;
        if self.printed % 300 == 200 {
            println!("{} parts, in focus {:?}", tree.nodes.len(), tree.focus);
            for (id, node) in &tree.nodes {
                println!("{id:?} {node:?}");
            }
        }
    }
}

fn save(gl: &glow::Context, [width, height]: [u32; 2], path: &str) {
    let mut dots = vec![0; (width * height * 4) as usize];
    // SAFETY: the buffer has room for every dot of the window.
    unsafe {
        gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        gl.read_pixels(0, 0, width as i32, height as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut dots)));
    }
    if let Some(picture) = image::RgbaImage::from_raw(width, height, dots) {
        let picture = image::DynamicImage::ImageRgba8(image::imageops::flip_vertical(&picture)).to_rgb8();
        println!("{path}: {:?}", picture.save(path));
        // How bright it is on the whole, which tells a picture from a window that stayed black.
        let light = picture.iter().map(|part| u64::from(*part)).sum::<u64>() as f64 / picture.len().max(1) as f64;
        println!("{path} is lit {light:.1} of 255");
    }
}
