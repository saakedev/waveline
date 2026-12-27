//! Pictures of the controls alone, for the page to lay over its own planet. No window opens and nothing is heard: the
//! controls are drawn as always, the triangles are filled here, and what lies behind them stays clear.

use crate::app::{App, Ask, Offer, Panel};
use crate::playing::Song;
use crate::sound::{Device, Player, Source, Way};
use crate::theme;
use crate::ui::Face;
use egui::epaint::{ClippedPrimitive, ImageData, Primitive};
use egui::{pos2, vec2, Color32, Event, Pos2, RawInput, Rect, TextureId, ViewportId};
use stage::Frame;
use std::collections::HashMap;
use std::error::Error;
use std::path::Path;
use std::time::Instant;

/// How long it runs before the picture is taken, so that the line of the song is full and everything has arrived.
const SECONDS: f64 = 9.0;
const PICTURES: f64 = 60.0;
/// What a song of Waveline's own is called and how long it runs. As it is said in the app.
const SONG: (&str, &str, f64) = ("After Hours", "Waveline", 214.0);

struct Pose {
    name: &'static str,
    /// Nothing is on yet, and the start is up.
    start: bool,
    source: Source,
    panel: Panel,
    ask: Option<Ask>,
    /// It is seen on a second screen as well.
    wall: bool,
    /// How far down the list is read, in points.
    down: f32,
    note: Option<&'static str>,
    small: bool,
}

fn posed(name: &'static str, source: Source, panel: Panel, down: f32) -> Pose {
    Pose { name, start: false, source, panel, ask: None, wall: false, down, note: None, small: false }
}

/// What the start page shows.
fn poses() -> Vec<Pose> {
    let pose = |name, panel, down| posed(name, Source::App("spotify.exe".into()), panel, down);
    vec![
        pose("spotify", Panel::Hear, 0.0),
        Pose { source: Source::Device(plugged()[0].clone()), ..pose("inputs", Panel::Hear, 330.0) },
        Pose { small: true, ..pose("player", Panel::None, 0.0) },
        Pose { note: Some("The last 30 seconds are in your videos."), ..pose("save", Panel::None, 0.0) },
        pose("lights", Panel::Settings, 640.0),
        pose("scenes", Panel::Look, 0.0),
    ]
}

/// What the guides show.
fn guides() -> Vec<Pose> {
    let pose = |name, panel, down| posed(name, Source::Everything, panel, down);
    vec![
        Pose { start: true, ..pose("start", Panel::None, 0.0) },
        pose("list", Panel::Hear, 0.0),
        pose("scenes", Panel::Look, 0.0),
        pose("skins", Panel::Look, 330.0),
        Pose { source: Source::Device(plugged()[0].clone()), ..pose("inputs", Panel::Hear, 330.0) },
        pose("switch", Panel::Settings, 190.0),
        Pose { wall: true, note: Some("Drag that window to your TV, then press F in it to fill the screen."), ..pose("window", Panel::Settings, 9000.0) },
        Pose { ask: Some(Ask::Dark(None)), ..pose("warning", Panel::None, 0.0) },
    ]
}

fn plugged() -> Vec<Device> {
    let device = |name: &str| Device { id: name.into(), name: name.into(), way: Way::In };
    vec![device("Record player (USB Turntable)"), device("Guitar (Audio Interface)"), device("Mixer (USB Audio)")]
}

fn players() -> Vec<Player> {
    let player = |name: &str, program: &str, plays| Player { name: name.into(), program: program.into(), plays };
    vec![player("Spotify", "spotify.exe", true), player("Chrome", "chrome.exe", false), player("Discord", "discord.exe", false)]
}

/// Draws all of them into a folder, for a window of `size` points with `dots` to a point: those of the start page, or those
/// of the guides.
pub fn draw(folder: &Path, guide: bool, size: [f32; 2], small: [f32; 2], dots: f32) -> Result<(), Box<dyn Error>> {
    // What somebody chose and plays on this computer is nobody's business.
    if std::env::var_os("WAVELINE_TEST_PROFILE").is_none() {
        return Err("name an empty folder in WAVELINE_TEST_PROFILE first".into());
    }
    std::fs::create_dir_all(folder)?;
    for pose in if guide { guides() } else { poses() } {
        let size = if pose.small { small } else { size };
        let place = folder.join(pose.name).with_extension("png");
        shoot(&pose, size, dots)?.save(&place)?;
        println!("{}", place.display());
    }
    Ok(())
}

fn shoot(pose: &Pose, [wide, high]: [f32; 2], dots: f32) -> Result<image::RgbaImage, Box<dyn Error>> {
    let mut app = App::new(super::store::Store::new(), vec![]);
    let (title, artist, seconds) = SONG;
    let mut song = Song::made_up(&format!("{title}/{artist}/{seconds}")).ok_or("no song")?;
    (song.cover, song.position, song.since) = (None, 73.0, Instant::now());
    if !pose.start {
        app.pose(pose.source.clone(), (!pose.source.comes_in()).then_some(song), players(), plugged());
    }
    (app.panel, app.ask, app.show.wall) = (pose.panel, pose.ask, pose.wall);
    app.home.small = pose.small;
    app.home.keys = [true; 2];
    app.home.lamps = vec!["Keyboard".into(), "Mouse".into()];
    let own = &mut app.show.settings.own;
    (own.lamps, own.before, own.backdrop) = (true, true, true);
    app.stops = stage::lights::lights().into_iter().next().ok_or("no light")?.stops;
    if let Some(note) = pose.note {
        app.say(note);
        if let Some(note) = &mut app.note {
            note.offer = (!pose.wall).then(|| Offer::Show("clip.mp4".into()));
        }
    }

    let context = egui::Context::default();
    theme::fonts(&context);
    let (mut face, mut song, mut painter) = (Face::new(), stage::song::song(), Painter::default());
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(wide, high));
    // The small pictures of the scenes are unpacked beside it.
    std::thread::sleep(std::time::Duration::from_millis(400));
    let many = (SECONDS * PICTURES) as usize;
    let mut last = vec![];
    for picture in 0..many {
        // In the loud part of it.
        let now = 28.0 + picture as f64 / PICTURES;
        let mut frame = Frame { time: now, dt: 1.0 / PICTURES, signal: true, ..app.frame.clone() };
        song(&mut frame, now * 1000.0);
        app.frame = frame;
        let mut input = RawInput { screen_rect: Some(screen), time: Some(now), ..RawInput::default() };
        input.viewports.entry(ViewportId::ROOT).or_default().native_pixels_per_point = Some(dots);
        // Beside every button.
        let over = if pose.small { pos2(20.0, high * 0.6) } else { pos2(wide - 120.0, high * 0.45) };
        match picture {
            // Over the list, or over the small player, whose buttons only show then.
            60 if pose.down > 0.0 || pose.small => input.events.push(Event::PointerMoved(over)),
            90 if pose.down > 0.0 => input.events.push(Event::MouseWheel {
                source: egui::MouseWheelSource::Unknown,
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -pose.down),
                phase: egui::TouchPhase::Move,
                modifiers: egui::Modifiers::default(),
            }),
            300 if !pose.small && pose.down > 0.0 => input.events.push(Event::PointerGone),
            _ => {}
        }
        let output = context.run_ui(input, |ui| face.show(&mut app, ui));
        painter.learn(&output.textures_delta);
        if picture == many - 1 {
            last = context.tessellate(output.shapes, output.pixels_per_point);
        }
    }
    Ok(painter.fill(&last, (wide * dots) as usize, (high * dots) as usize, dots))
}

/// A graphics card made of patience.
#[derive(Default)]
struct Painter {
    textures: HashMap<TextureId, ([usize; 2], Vec<Color32>)>,
}

impl Painter {
    fn learn(&mut self, delta: &egui::TexturesDelta) {
        for (id, delta) in delta.set.iter().flat_map(|(id, parts)| parts.iter().map(move |part| (*id, part))) {
            let ImageData::Color(image) = &delta.image;
            let [wide, high] = image.resolution();
            let Some([x, y]) = delta.pos else {
                self.textures.insert(id, (image.resolution(), image.pixels().to_vec()));
                continue;
            };
            let Some((size, dots)) = self.textures.get_mut(&id) else { continue };
            for row in 0..high {
                let to = (y + row) * size[0] + x;
                dots[to..to + wide].copy_from_slice(&image.pixels()[row * wide..(row + 1) * wide]);
            }
        }
    }

    fn fill(&self, all: &[ClippedPrimitive], wide: usize, high: usize, dots: f32) -> image::RgbaImage {
        // Light that is already dimmed by how solid it is, as egui hands it over.
        let mut paper = vec![[0.0f32; 4]; wide * high];
        for ClippedPrimitive { clip_rect, primitive } in all {
            let Primitive::Mesh(mesh) = primitive else { continue };
            let Some((size, texture)) = self.textures.get(&mesh.texture_id) else { continue };
            let look = |u: f32, v: f32| -> [f32; 4] {
                let (x, y) = ((u * size[0] as f32 - 0.5).max(0.0), (v * size[1] as f32 - 0.5).max(0.0));
                let (left, top) = (x as usize, y as usize);
                let (a, b) = (x.fract(), y.fract());
                let at = |x: usize, y: usize| texture[y.min(size[1] - 1) * size[0] + x.min(size[0] - 1)].to_array().map(f32::from);
                let corners = [
                    (at(left, top), (1.0 - a) * (1.0 - b)),
                    (at(left + 1, top), a * (1.0 - b)),
                    (at(left, top + 1), (1.0 - a) * b),
                    (at(left + 1, top + 1), a * b),
                ];
                std::array::from_fn(|i| corners.iter().map(|(colour, part)| colour[i] * part).sum::<f32>() / 255.0)
            };
            let clip = [clip_rect.left() * dots, clip_rect.top() * dots, clip_rect.right() * dots, clip_rect.bottom() * dots].map(f32::round);
            for three in mesh.indices.chunks_exact(3) {
                let [a, b, c] = [0, 1, 2].map(|i| mesh.vertices[three[i] as usize]);
                let [p, q, r] = [a, b, c].map(|corner| corner.pos * dots);
                let across = |p: Pos2, q: Pos2, at: Pos2| (q.x - p.x) * (at.y - p.y) - (q.y - p.y) * (at.x - p.x);
                let whole = across(p, q, r);
                if whole.abs() < 1e-6 {
                    continue;
                }
                let least = |i: fn(Pos2) -> f32| i(p).min(i(q)).min(i(r));
                let most = |i: fn(Pos2) -> f32| i(p).max(i(q)).max(i(r));
                let x = least(|at| at.x).max(clip[0]).max(0.0) as usize..(most(|at| at.x).min(clip[2]).max(0.0).ceil() as usize).min(wide);
                let y = least(|at| at.y).max(clip[1]).max(0.0) as usize..(most(|at| at.y).min(clip[3]).max(0.0).ceil() as usize).min(high);
                for row in y {
                    for column in x.clone() {
                        let at = pos2(column as f32 + 0.5, row as f32 + 0.5);
                        let parts = [across(q, r, at) / whole, across(r, p, at) / whole, across(p, q, at) / whole];
                        // An edge two triangles share belongs to one of them.
                        let edges = [(q, r), (r, p), (p, q)];
                        let inside = parts.iter().zip(edges).all(|(part, (from, to))| {
                            let way = if whole > 0.0 { to - from } else { from - to };
                            *part > 0.0 || (*part == 0.0 && (way.y < 0.0 || (way.y == 0.0 && way.x > 0.0)))
                        });
                        if !inside {
                            continue;
                        }
                        let mix = |of: fn(&egui::epaint::Vertex) -> f32| of(&a) * parts[0] + of(&b) * parts[1] + of(&c) * parts[2];
                        let colour: [f32; 4] = std::array::from_fn(|i| {
                            [a, b, c].iter().zip(parts).map(|(corner, part)| f32::from(corner.color.to_array()[i]) * part).sum::<f32>() / 255.0
                        });
                        let seen = look(mix(|corner| corner.uv.x), mix(|corner| corner.uv.y));
                        let dot = &mut paper[row * wide + column];
                        let solid = colour[3] * seen[3];
                        for i in 0..4 {
                            dot[i] = colour[i] * seen[i] + dot[i] * (1.0 - solid);
                        }
                    }
                }
            }
        }
        image::RgbaImage::from_fn(wide as u32, high as u32, |x, y| {
            let dot = paper[y as usize * wide + x as usize];
            // A picture in a file keeps its colours undimmed.
            let whole = dot[3].max(1.0 / 255.0);
            image::Rgba([dot[0] / whole, dot[1] / whole, dot[2] / whole, dot[3]].map(|part| (part * 255.0).round().clamp(0.0, 255.0) as u8))
        })
    }
}
