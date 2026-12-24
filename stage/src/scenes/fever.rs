//! Falling into a pattern that holds itself, for ever. Every copy, all the way down, wears the sound of a slightly
//! earlier moment, so the music runs outwards through all of them. It is worked out fresh for every dot of the screen:
//! it stays sharp however big the television and however long the fall.

use crate::frame::ease;
use crate::gl::Program;
use crate::{Kit, Scene};
use std::f64::consts::TAU;

/// Steps near the pivot, where nothing is drawn yet.
const DEEP: f64 = 30.0;
/// Copies a second.
const FASTEST: f64 = 2.4;

/// How many arms the pattern winds into, as a part of a full turn, and how far apart its copies stand.
#[derive(Clone, Copy)]
struct Shape {
    angle: f64,
    apart: f64,
    fold: f64,
}

const SHAPES: [(f64, f64, f64); 8] =
    [(0.2, 1.34, 2.0), (0.3333, 1.3, 3.0), (0.1429, 1.26, 1.0), (0.4, 1.42, 2.0), (0.25, 1.36, 4.0), (0.4286, 1.3, 1.0), (0.125, 1.3, 3.0), (0.375, 1.46, 5.0)];

/// How long what the drop filled stays filled.
#[derive(PartialEq)]
enum Kept {
    No,
    Filling,
    Until(i64),
}

struct Fever {
    picture: Program,
    now: Shape,
    old: Option<Shape>,
    fall: f64,
    wind: f64,
    speed: f64,
    was: f64,
    since: f64,
    rich: f64,
    kept: Kept,
}

fn polar(r: f64, a: f64) -> [f64; 2] {
    [r * a.cos(), r * a.sin()]
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let (angle, apart, fold) = SHAPES[0];
    Box::new(Fever {
        picture: Program::new(&kit.gl, None, shader!("fever.frag")),
        now: Shape { angle, apart, fold },
        old: None,
        fall: 0.0,
        wind: 0.0,
        speed: 0.0,
        was: 0.0,
        since: 99.0,
        rich: 0.25,
        kept: Kept::No,
    })
}

impl Scene for Fever {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, travel, tension, drop) = (frame.dt, frame.travel, frame.tension, frame.drop);
        let (turn, gap, folds) = SHAPES[frame.chapters.rem_euclid(SHAPES.len() as i64) as usize];
        self.since += dt;
        // The drop opens a hole in the middle. It swallows the picture, and what comes up through it is built differently.
        if drop > self.was + 0.3 && self.since > 4.0 {
            self.old = Some(self.now);
            self.since = 0.0;
            self.now = Shape { angle: turn, apart: gap + 0.15, fold: folds };
            self.kept = Kept::Filling;
        }
        // What the drop filled stays filled until the next part.
        if self.kept == Kept::Filling && self.since > 3.0 {
            self.kept = Kept::Until(frame.chapters);
        }
        if matches!(self.kept, Kept::Until(chapter) if chapter != frame.chapters) {
            self.kept = Kept::No;
        }
        self.rich += (if self.kept == Kept::No { 0.25 } else { 1.0 } - self.rich) * ease(dt, 1.6);
        self.was = drop;
        // It never holds still: the arms keep opening and closing around the shape they are heading for.
        let now = &mut self.now;
        now.angle += (turn + 0.011 * (travel * 0.21).sin() + 0.007 * (travel * 0.083 + 1.7).sin() - now.angle) * ease(dt, 2.4);
        // A build-up winds everything tight; the drop lets it fly open.
        now.apart += (gap - tension * 0.13 + drop * 0.12 + 0.05 * (travel * 0.13).sin() - now.apart) * ease(dt, if drop > 0.6 { 0.35 } else { 1.8 });
        now.fold += (folds - now.fold) * ease(dt, 2.4);
        // Every copy that passes brightens a spot once, so more than three a second would be a flashing screen, which
        // can set off a seizure. A drop falls harder by standing the copies further apart, never by sending more.
        let aim = (0.3 + frame.energy * 1.3 + frame.kick * 0.6 + drop * 1.6 - tension * 0.2).min(FASTEST);
        self.speed += (aim - self.speed) * ease(dt, 0.28);
        self.fall += self.speed * dt;
        self.wind += dt * (0.012 + frame.treble * 0.05) * if frame.chapters % 2 != 0 { -1.0 } else { 1.0 };
        let part = self.fall - self.fall.floor();
        // The start of the fall: this many steps inwards, then the sum comes back out to the size of the screen.
        let start = |shape: Shape| polar(shape.apart.powf(-(DEEP + part)) * 0.62, -shape.angle * TAU * (DEEP + part) + travel * 0.05);
        let (now, before) = (self.now, self.old.unwrap_or(self.now));
        kit.select(&self.picture)
            .v2("lam", polar(now.apart, now.angle * TAU))
            .v2("into", start(now))
            .v2("wasLam", polar(before.apart, before.angle * TAU))
            .v2("wasInto", start(before))
            .f("wasPart", part)
            .f("wasFold", before.fold)
            .f("hole", 2.6 * (1.0 - (1.0 - (self.since / 1.5).min(1.0)).powf(2.2)))
            .f("born", if self.since > 2.6 { 9.0 } else { 2.7 * ((self.since - 0.55) / 1.9).max(0.0).powf(1.6) })
            .f("part", part)
            .f("wind", self.wind)
            .f("fold", now.fold)
            .f("rich", self.rich);
        kit.solid();
        kit.full();
    }
}
