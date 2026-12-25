//! Plays a made-up song through one scene, out of sight and without a sound, and saves exact moments of it:
//!   cargo run -p bench -- planet --at 4,19.9,28.15,34.1 --size 960x540 --out shots/rust/planet
//! With `--flash` it counts the flashes of the whole song instead, and fails when there are too many. `--skins` tries more
//! than one dress, the scene `torture` is all the pictures made to break the limiter, and `--unguarded` goes without it.
//! `--warm 40` lets every scene run for forty minutes of music first, because some faults only grow with time.
//! With `--speed` it measures how long the graphics card needs for a picture instead.
//! `--greeting` plays what the start screen moves to, round and round; with `--fingers` somebody strikes the planet eight
//! times a second.
//! `--chapter 3` begins in that part of the song, for what a scene only shows there, and `--spooky` lets its dark side in.
//! With `--film clip.mp4` it films from the first moment of `--at` to the last, without sound; `FFMPEG` says where ffmpeg is.
//! With `--switch` it changes scenes and skins as fast as a hand can, and then looks whether anything was left behind.

mod flash;
mod switch;
mod torture;

use flash::{small, Judge};
use glow::HasContext;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextApi, ContextAttributesBuilder, Version};
use glutin::display::GetGlDisplay;
use glutin::prelude::*;
use glutin::surface::{SurfaceAttributesBuilder, WindowSurface};
use stage::gl::{Gl, Kind, Target};
use stage::scenes::{Entry, RESTING, SCENES};
use stage::skins::{Skin, SKINS};
use stage::{Engine, Frame};
use std::cell::Cell;
use std::error::Error;
use std::num::NonZeroU32;
use std::rc::Rc;
use std::time::Instant;
use torture::TORTURE;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::raw_window_handle::HasWindowHandle;
use winit::window::{Window, WindowId};

struct Ask {
    scene: String,
    light: String,
    trail: String,
    texture: String,
    at: Vec<f64>,
    size: (i32, i32),
    out: String,
    speed: bool,
    flash: bool,
    /// The shortest wait between two keys in pictures, when it is about changing fast.
    switch: Option<u32>,
    guarded: bool,
    skins: Vec<String>,
    intensity: f64,
    seconds: f64,
    /// Minutes a scene has been on before it is judged.
    warm: f64,
    /// Where to keep the small pictures that were judged.
    keep: Option<String>,
    /// The part of the song to begin in.
    chapter: Option<i64>,
    /// Scenes may show their dark side.
    spooky: bool,
    /// What the start screen moves to, instead of the whole song.
    greets: bool,
    fingers: bool,
    /// A film to make of it instead of pictures.
    film: Option<String>,
    /// When the song began, in milliseconds.
    song: Rc<Cell<f64>>,
    said: Result<(), Box<dyn Error>>,
}

impl ApplicationHandler for Ask {
    fn window_event(&mut self, _: &ActiveEventLoop, _: WindowId, _: WindowEvent) {}
    fn resumed(&mut self, events: &ActiveEventLoop) {
        self.said = self.run(events);
        events.exit();
    }
}

impl Ask {
    fn run(&self, events: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        // Windows only hands out a graphics context for a window, so there is one, and it never shows.
        let hidden = Window::default_attributes().with_visible(false);
        let (window, config) =
            glutin_winit::DisplayBuilder::new()
                .with_window_attributes(Some(hidden))
                .build(events, ConfigTemplateBuilder::new(), |mut all| all.next().expect("a picture format"))?;
        let window = window.ok_or("no window")?;
        let handle = window.window_handle()?.as_raw();
        let display = config.display();
        let wish = ContextAttributesBuilder::new().with_context_api(ContextApi::Gles(Some(Version::new(3, 0)))).build(Some(handle));
        // SAFETY: the window outlives the context and the surface, which end with this function.
        let fresh = || unsafe { glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name)) };
        unsafe {
            let small = NonZeroU32::MIN;
            let surface = display.create_window_surface(&config, &SurfaceAttributesBuilder::<WindowSurface>::new().build(handle, small, small))?;
            let context = display.create_context(&config, &wish)?.make_current(&surface)?;
            std::mem::forget((surface, context));
        }
        if let Some(every) = self.switch {
            let ask = switch::Ask {
                size: self.size,
                every,
                storm: self.seconds.min(20.0),
                land: 8.0,
                out: Some(self.out.as_str()).filter(|out| *out != self.scene),
                scenes: switch::scenes(&self.scene),
            };
            return switch::run(&fresh, &ask);
        }
        let gl = fresh();
        let (width, height) = self.size;
        let began = Instant::now();
        let mut engine = {
            let (from, greets, mut song, mut greeting) = (self.song.clone(), self.greets, stage::song::song(), stage::song::greeting());
            let (fingers, mut touch, mut struck) = (self.fingers, stage::song::Touch::default(), 0);
            let play = move |frame: &mut Frame, now: f64| {
                if !greets {
                    return song(frame, now - from.get());
                }
                let heard = greeting(frame, now);
                if fingers {
                    // Up and down in large steps, so that hardly any ring is struck twice in a row.
                    let next = (now / 125.0) as i64;
                    if next != struck {
                        struck = next;
                        touch.strike((next * 7 % 20) as f64 / 20.0);
                    }
                    touch.lay(frame, now);
                }
                heard
            };
            Engine::new(gl, play, Box::new(|| 0.5))
        };
        let gl: Gl = engine.gl();
        let screen = Target::new(&gl, f64::from(width), f64::from(height), Kind::Plain);
        engine.screen = Some(screen.fbo);
        engine.set_size(f64::from(width), f64::from(height));
        engine.set_light(&self.light);
        engine.set_trail(&self.trail);
        engine.set_texture(&self.texture);
        engine.set_intensity(self.intensity);
        engine.set_strobe(!self.guarded);
        engine.set_spooky(self.spooky);
        if let Some(chapter) = self.chapter {
            engine.set_chapter(chapter);
        }
        if self.flash {
            return self.judge(&mut engine, &screen);
        }
        engine.set_scene(&self.scene);
        println!("{} is ready in {} ms", self.scene, began.elapsed().as_millis());
        let mut i = 0;
        let mut step = |engine: &mut Engine| {
            engine.step(f64::from(i) * 1000.0 / 60.0, 1.0 / 60.0);
            i += 1;
            f64::from(i - 1) / 60.0
        };
        if let Some(film) = &self.film {
            use std::io::Write;
            let (from, to) = (self.at.first().copied().unwrap_or(0.0), self.at.last().copied().unwrap_or(10.0));
            while step(&mut engine) < from {}
            let ffmpeg = std::env::var("FFMPEG").unwrap_or_else(|_| "ffmpeg".into());
            let size = format!("{width}x{height}");
            let with = ["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s", &size, "-r", "60", "-i", "-"];
            let how = ["-vf", "vflip", "-c:v", "libx264", "-preset", "fast", "-crf", "17", "-pix_fmt", "yuv420p", "-an", film];
            let mut maker = std::process::Command::new(ffmpeg).args(with).args(how).stdin(std::process::Stdio::piped()).spawn()?;
            let mut pipe = maker.stdin.take().ok_or("ffmpeg takes no pictures")?;
            while step(&mut engine) < to {
                pipe.write_all(&read(&gl, &screen))?;
            }
            drop(pipe);
            println!("filmed {from} to {to}: {}", maker.wait()?);
            return Ok(());
        }
        let mut costs = vec![];
        for at in &self.at {
            while step(&mut engine) < *at {}
            let picture = read(&gl, &screen);
            if self.speed {
                let from = Instant::now();
                for _ in 0..40 {
                    step(&mut engine);
                }
                read(&gl, &screen);
                costs.push(from.elapsed().as_secs_f64() * 1000.0 / 40.0);
            } else {
                save(&format!("{}-{at}.png", self.out), width, height, &picture)?;
            }
        }
        if self.speed {
            println!("{:.2} ms a picture, {:.2} at worst", costs.iter().sum::<f64>() / costs.len() as f64, costs.iter().copied().fold(0.0, f64::max));
        }
        let wrong = unsafe { gl.get_error() };
        if wrong != glow::NO_ERROR {
            return Err(format!("OpenGL error {wrong:#x}").into());
        }
        Ok(())
    }
}

impl Ask {
    /// Plays the song through every scene and skin that was asked for, and watches.
    fn judge(&self, engine: &mut Engine, screen: &Target) -> Result<(), Box<dyn Error>> {
        let gl = engine.gl();
        let (mut now, mut bad) = (0.0, vec![]);
        for id in self.scene.split(',') {
            let entry = SCENES.iter().chain(&RESTING).chain(TORTURE).find(|entry| entry.id == id).ok_or_else(|| format!("there is no {id}"))?;
            let own = Skin { id: "own light", name: "", light: entry.light, texture: "clean", trail: "none", spooky: false };
            let skins: Vec<&Skin> = match self.skins.iter().map(String::as_str).collect::<Vec<_>>()[..] {
                ["own"] => vec![&own],
                ["worn"] => [&own].into_iter().chain(SKINS.iter().filter(|skin| entry.wears.contains(&skin.id))).collect(),
                ["all"] => [&own].into_iter().chain(&SKINS).collect(),
                ref some => SKINS.iter().filter(|skin| some.contains(&skin.id)).collect(),
            };
            for skin in skins {
                let mut kept = vec![];
                engine.set_skin(skin);
                engine.show(entry);
                if let Some(chapter) = self.chapter {
                    engine.set_chapter(chapter);
                }
                // Time that nobody watches goes by in steps as long as the stage takes them.
                for i in 0..(self.warm * 600.0) as u32 {
                    if i % 420 == 0 {
                        self.song.set(now);
                    }
                    engine.step(now, 0.1);
                    now += 100.0;
                }
                // The clock runs on, so that the song begins anew and nothing else does.
                let from = now;
                self.song.set(from);
                let mut judge = Judge::new();
                let (mut light, mut count) = (0.0, 0);
                while now - from < self.seconds * 1000.0 {
                    engine.step(now, 1.0 / 60.0);
                    now += 1000.0 / 60.0;
                    let picture = small(&read(&gl, screen), screen.width as usize, screen.height as usize);
                    // The change from what was there before is not part of it.
                    if now - from > 1000.0 {
                        judge.see(&picture);
                        kept.extend_from_slice(&picture);
                        light += picture.iter().map(|dot| f64::from(*dot)).sum::<f64>() / picture.len() as f64;
                        count += 1;
                    }
                }
                if let Some(folder) = &self.keep {
                    std::fs::write(format!("{folder}/{id}-{}.raw", skin.id), kept)?;
                }
                println!("{id} in {}: {judge} Mean light {:.1}.", skin.id, light / f64::from(count));
                if !judge.passes() {
                    bad.push(format!("{id}/{}", skin.id));
                }
            }
        }
        if bad.is_empty() {
            Ok(())
        } else {
            Err(format!("{} fail: {}", bad.len(), bad.join(", ")).into())
        }
    }
}

pub(crate) fn read(gl: &Gl, from: &Target) -> Vec<u8> {
    let mut dots = vec![0; (from.width * from.height * 4) as usize];
    unsafe {
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(from.fbo));
        gl.read_pixels(0, 0, from.width, from.height, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut dots)));
    }
    dots
}

pub(crate) fn save(path: &str, width: i32, height: i32, dots: &[u8]) -> Result<(), Box<dyn Error>> {
    let mut file = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), width as u32, height as u32);
    file.set_color(png::ColorType::Rgba);
    file.set_depth(png::BitDepth::Eight);
    // OpenGL counts rows from the bottom.
    let rows: Vec<u8> = dots.chunks_exact(width as usize * 4).rev().flatten().copied().collect();
    file.write_header()?.write_image_data(&rows)?;
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str, usual: &str| args.iter().position(|arg| arg == name).and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| usual.to_string());
    if let Some(file) = args.iter().position(|arg| arg == "--judge").and_then(|i| args.get(i + 1)) {
        // Pictures that something else drew.
        let mut judge = Judge::new();
        std::fs::read(file)?.chunks_exact(flash::WIDE * flash::HIGH * 3).for_each(|picture| judge.see(picture));
        println!("{file}: {judge}");
        return Ok(());
    }
    let size = flag("--size", "960x540");
    let (width, height) = size.split_once('x').ok_or("--size takes 960x540")?;
    let switch = args.iter().any(|arg| arg == "--switch");
    let scene = args.first().filter(|arg| !arg.starts_with('-')).cloned().unwrap_or_else(|| if switch { "all" } else { "planet" }.into());
    let every = |list: &[Entry]| list.iter().map(|entry| entry.id).collect::<Vec<_>>().join(",");
    let scene = match scene.as_str() {
        "all" if !switch => every(&SCENES),
        "resting" => every(&RESTING),
        "torture" => every(TORTURE),
        _ => scene,
    };
    let mut ask = Ask {
        light: flag("--light", "heat"),
        trail: flag("--trail", "none"),
        texture: flag("--texture", "clean"),
        at: flag("--at", "4,9,15.5,19.9,23,27.6,28.15,29.2,32,34.1,37,39.8").split(',').map(str::parse).collect::<Result<_, _>>()?,
        size: (width.parse()?, height.parse()?),
        out: flag("--out", &scene),
        speed: args.iter().any(|arg| arg == "--speed"),
        flash: args.iter().any(|arg| arg == "--flash"),
        switch: switch.then(|| flag("--every", "3").parse()).transpose()?,
        guarded: !args.iter().any(|arg| arg == "--unguarded"),
        skins: flag("--skins", "own").split(',').map(str::to_string).collect(),
        intensity: flag("--intensity", "0.5").parse()?,
        warm: flag("--warm", "0").parse()?,
        seconds: flag("--seconds", "42").parse()?,
        keep: Some(flag("--keep", "")).filter(|folder| !folder.is_empty()),
        fingers: args.iter().any(|arg| arg == "--fingers"),
        spooky: args.iter().any(|arg| arg == "--spooky"),
        chapter: Some(flag("--chapter", "")).filter(|part| !part.is_empty()).map(|part| part.parse()).transpose()?,
        greets: args.iter().any(|arg| arg == "--greeting"),
        film: Some(flag("--film", "")).filter(|file| !file.is_empty()),
        song: Rc::default(),
        said: Ok(()),
        scene,
    };
    EventLoop::new()?.run_app(&mut ask)?;
    ask.said
}
