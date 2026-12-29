//! A braid of waveforms folds into a stereo loop. While the bass is owed all of its strings draw together into one line,
//! and that line is the shape of the sound itself; the drop bursts it open again. A kick plucks them in the middle: it
//! runs out along the strings, turns over at the ends and comes back.
//! In spooky mode there is a curtain behind them that nobody sees, until hands and faces press against it.

use crate::body::{Edge, Swing};
use crate::frame::{ease, Frame};
use crate::gl::Program;
use crate::haunt::Haunt;
use crate::math::{glide, scatter, smoothstep, toward};
use crate::trace::Trace;
use crate::{Kit, Scene};
use std::f64::consts::PI;

const STRINGS: i32 = 280;
const POINTS: i32 = 230;
/// How often the wall is wound, for each of its shapes.
const TURNS: [f64; 5] = [4.0, 3.0, 3.0, 5.0, 4.0];

/// Something behind the wall.
#[derive(Clone, Copy, Default)]
struct Thing {
    x: f64,
    y: f64,
    /// Below nothing for a left hand.
    big: f64,
    out: f64,
    speed: f64,
    tilt: f64,
    side: f64,
    until: f64,
    open: f64,
    eyes: f64,
    wide: f64,
    aim: f64,
}

impl Thing {
    /// Everything behind the wall leans on it like a weight on cloth: quick out, slow back.
    fn press(&mut self, aim: f64, dt: f64, stiff: f64) {
        let steps = (dt / 0.012).ceil().max(1.0);
        for _ in 0..steps as i32 {
            self.speed += ((aim - self.out) * stiff - self.speed * 7.0) * dt / steps;
            self.out = (self.out + self.speed * dt / steps).max(0.0);
        }
    }
}

/// What the braid does by itself, for a test to look at without drawing it.
struct Braid {
    /// How far its strings are apart, 1 as they usually are. It overshoots.
    open: Swing,
    /// How far it is folded into the loop.
    knot: f64,
    was: f64,
    /// Seconds since the last kicks plucked it, and how hard they did.
    plucks: [[f64; 2]; 4],
    next: usize,
    edge: Edge,
}

impl Default for Braid {
    fn default() -> Self {
        Self { open: Swing { at: 1.0, speed: 0.0 }, knot: 0.0, was: 0.0, plucks: [[9.0, 0.0]; 4], next: 0, edge: Edge::default() }
    }
}

impl Braid {
    fn step(&mut self, frame: &Frame, calm: bool) {
        let dt = frame.dt.clamp(0.0, 0.1);
        let gathers = frame.owed.max(0.8 * frame.tension);
        if frame.drop > self.was + 0.25 {
            self.open.speed += (3.0 + 5.5 * frame.heavy) * if calm { 0.3 } else { 1.0 };
        }
        self.was = frame.drop;
        self.open.over(dt, 1.0 - 0.94 * gathers, 0.75, if calm { 0.9 } else { 0.34 });
        self.open.at = self.open.at.clamp(0.03, 1.8);
        // Every other part of the song is the loop, and so is what comes out of a drop.
        let folds = smoothstep(0.12, 0.88, 0.5 - 0.5 * (frame.chapter * PI).cos()).max(smoothstep(0.18, 0.88, frame.drop));
        toward(&mut self.knot, folds, ease(dt, 0.35));
        self.plucks.iter_mut().for_each(|pluck| pluck[0] = (pluck[0] + dt).min(9.0));
        if let Some(hard) = self.edge.rises(frame.hits.low, dt).filter(|_| frame.signal) {
            self.plucks[self.next] = [0.0, hard * if calm { 0.25 } else { 1.0 }];
            self.next = (self.next + 1) % self.plucks.len();
        }
    }
}

struct Strings {
    braid: Braid,
    trace: Trace,
    haunt: Haunt,
    lines: Program,
    weave: Program,
    faces: [Thing; 3],
    hands: [Thing; 4],
    shape: Option<usize>,
    next: usize,
    morph: f64,
    part: i64,
    was: f64,
    near: f64,
    torn: f64,
    torn_at: [f64; 2],
    seed: f64,
    beat: i64,
    calls: usize,
    lunge: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let thing = |big: f64| Thing { big, ..Thing::default() };
    let hand = |x: f64, big: f64| Thing { x, y: -0.2, wide: 1.0, big, ..Thing::default() };
    Box::new(Strings {
        braid: Braid::default(),
        trace: Trace::default(),
        haunt: Haunt::default(),
        weave: Program::new(&kit.gl, Some(shader!("strings.wave.vert")), shader!("strings.frag")),
        lines: Program::new(&kit.gl, Some(shader!("strings.vert")), shader!("strings.frag")),
        faces: [thing(1.0), thing(0.62), thing(0.5)],
        hands: [hand(-1.2, 1.15), hand(1.2, -1.15), hand(-1.2, 1.0), hand(1.2, -1.05)],
        shape: None,
        next: 0,
        morph: 1.0,
        part: 0,
        was: 0.0,
        near: 2.5,
        torn: 0.0,
        torn_at: [0.0; 2],
        seed: 1.0,
        beat: 0,
        calls: 0,
        lunge: 0.0,
    })
}

fn luck(n: f64) -> f64 {
    scatter(n * 127.1)
}

impl Scene for Strings {
    fn draw(&mut self, kit: &Kit) {
        let count = if kit.frame.width < kit.frame.height { 48 } else { 72 };
        let samples = 384;
        self.braid.step(&kit.frame, kit.reduced_motion);
        self.trace.read(&kit.frame);
        let here = self.haunt.step(&kit.frame, kit.spooky);
        kit.select(&self.weave)
            .f("open", self.braid.open.at)
            .f("knot", self.braid.knot * if kit.reduced_motion { 0.22 } else { 1.0 })
            .list2("plucks", &self.braid.plucks)
            .list2("trace", &self.trace.line)
            .f("count", f64::from(count))
            .f("samples", f64::from(samples))
            .f("motion", if kit.reduced_motion { 0.22 } else { 1.0 })
            .f("strength", 1.0 - 0.45 * here);
        kit.add();
        kit.strips(samples * 2, count);
        if !kit.spooky {
            return;
        }
        let frame = &kit.frame;
        let (dt, time, travel, tension, drop, kick) = (frame.dt, frame.time, frame.travel, frame.tension, frame.drop, frame.kick);
        let (chapters, energy, rest) = (frame.chapters, frame.energy, frame.rest);
        let ease = |seconds: f64| ease(dt, seconds);
        let tall = frame.width < frame.height;
        let mut shape = *self.shape.get_or_insert_with(|| {
            self.part = chapters;
            self.next = chapters.rem_euclid(TURNS.len() as i64) as usize;
            self.next
        });
        if self.morph >= 1.0 && chapters != self.part && drop < 0.3 {
            shape = self.next;
            self.next = (self.next + 1) % TURNS.len();
            self.morph = 0.0;
            self.part = chapters;
        }
        self.shape = Some(shape);
        self.morph = (self.morph + dt / 3.2).min(1.0);
        let turns = if self.morph < 0.5 { TURNS[shape] } else { TURNS[self.next] };
        let hit = !kit.reduced_motion && drop > self.was + 0.2;
        self.was = drop;
        self.torn = if hit { 1.0 } else { (self.torn - dt * if self.morph < 1.0 { 0.5 } else { 0.022 }).max(0.0) };
        self.lunge = if hit { 1.0 } else { (self.lunge - dt * 0.42).max(0.0) };
        let (torn, lunge) = (self.torn, self.lunge);

        // The big face. It leans in, slides back, and comes again somewhere else.
        let [main, others @ ..] = &mut self.faces;
        if time > main.until && tension < 0.3 && lunge < 0.1 && main.out < 0.06 {
            self.seed += 1.0;
            let seed = self.seed;
            main.x = (luck(seed) - 0.5) * if tall { 0.5 } else { 2.1 };
            main.y = (luck(seed + 0.3) - 0.5) * 0.5 + 0.08;
            main.tilt = (luck(seed + 0.6) - 0.5) * 1.1;
            main.side = luck(seed + 0.8) * 2.0 - 1.0;
            main.big = 0.85 + luck(seed + 0.1) * 0.5;
            main.until = time + 9.0 + luck(seed + 0.5) * 7.0;
        }
        let going = time > main.until - 1.6 && tension < 0.3 && lunge < 0.1;
        let lean = if going || rest > 0.6 { 0.0 } else { (0.2 + energy * 0.3 + tension.max(frame.owed) * 0.4 + kick * 0.1) * here };
        if hit {
            main.speed = 4.5;
            self.torn_at = [main.x, main.y - 0.15];
        }
        main.press(if lunge > 0.05 { 0.42 + lunge * 0.5 } else { lean }, dt, if lunge > 0.5 { 44.0 } else { 16.0 });
        if tension > 0.3 || lunge > 0.0 {
            toward(&mut main.x, 0.0, 1.0 - (-dt * 0.9).exp());
            toward(&mut main.y, 0.24, 1.0 - (-dt * 1.2).exp());
            toward(&mut main.tilt, (time * 0.8).sin() * 0.16, 1.0 - (-dt * 1.2).exp());
        }
        let mouth = (0.06 + tension * 0.55 + lunge * 1.4 + frame.hits.mid * 0.28 + frame.bass * 0.22).min(1.0);
        glide(&mut main.open, mouth, dt, 0.09, 0.35);
        toward(&mut main.eyes, if tension > 0.55 || torn > 0.45 { 1.0 } else { 0.0 }, ease(0.5));
        let main = *main;

        // After it has broken through, it turns out it was not alone.
        for (i, it) in others.iter_mut().enumerate() {
            if time > it.until && it.out < 0.05 {
                self.seed += 1.0;
                let seed = self.seed;
                let way = if i == 0 { -1.0 } else { 1.0 } * if luck(seed) > 0.2 { 1.0 } else { -1.0 };
                it.x = if tall { way * 0.35 } else { way * (1.05 + luck(seed + 0.2) * 0.7) };
                it.y = if tall { way * 0.85 } else { (luck(seed + 0.4) - 0.5) * 0.9 };
                it.tilt = (luck(seed + 0.6) - 0.5) * 1.5;
                it.side = -way * 0.8;
                it.big = 0.5 + luck(seed + 0.7) * 0.35;
                it.until = time + 5.0 + luck(seed + 0.5) * 6.0;
            }
            let here = time < it.until - 1.2 && torn > 0.1 && here > 0.4 && rest < 0.5 && lunge < 0.55;
            it.press(if here { 0.22 + energy * 0.28 + kick * 0.1 } else { 0.0 }, dt, 14.0);
            let wide = (0.1 + if i == 0 { frame.hits.mid } else { frame.hits.high } * 0.5 + energy * 0.35).min(1.0);
            toward(&mut it.open, wide, ease(0.16));
            toward(&mut it.eyes, if torn > 0.2 { 0.8 } else { 0.0 }, ease(0.8));
        }

        // Every hard beat a hand slaps against the wall, each time somewhere else.
        if frame.beat && kick > 0.25 && frame.beats != self.beat {
            self.beat = frame.beats;
            let it = &mut self.hands[self.calls % 4];
            self.calls += 1;
            if it.out < 0.16 {
                self.seed += 1.0;
                let seed = self.seed;
                let close = tension > 0.3;
                it.x = if close { main.x + it.big.signum() * (0.72 + luck(seed) * 0.3) } else { (luck(seed) - 0.5) * if tall { 1.3 } else { 3.9 } };
                it.y = if close { main.y - 0.35 + luck(seed + 0.2) * 0.7 } else { (luck(seed + 0.2) - 0.5) * 1.7 };
                it.tilt = (luck(seed + 0.4) - 0.5) * 1.6 + if it.y > 0.5 { PI * 0.8 } else { 0.0 };
                it.wide = 0.6 + luck(seed + 0.6) * 0.8;
                it.speed = 3.2 + kick * 2.0;
            }
            it.aim = 1.0;
        }
        for it in &mut self.hands {
            it.aim = (it.aim - dt * 0.5).max(if tension > 0.4 { 0.7 } else { 0.0 });
            it.press(if rest > 0.6 { 0.0 } else { (it.aim * 1.6).min(1.0) * (0.26 + energy * 0.3) }, dt, 24.0);
            // Fingers drag down the strings.
            it.y -= dt * 0.1 * it.aim * energy;
        }

        // What nobody can see is not drawn.
        if here < 0.01 {
            return;
        }
        let want = 2.55 - energy * 0.25 - tension * 0.45 + lunge * 0.25;
        toward(&mut self.near, want, ease(if lunge > 0.5 { 0.5 } else { 1.8 }));
        let small = if tall { 0.6 } else { 1.0 };
        let set = kit.select(&self.lines);
        set.f("count", f64::from(STRINGS)).f("here", here);
        set.v4("eye", [0.24 * (travel * 0.13).sin(), 0.16 * (travel * 0.09 + 1.0).sin(), self.near, 0.1 * (travel * 0.07).sin()]);
        set.v4("ways", [shape as f64, self.next as f64, self.morph, turns]);
        for (i, it) in self.faces.iter().enumerate() {
            let n = i as f64;
            let (x, y) = (it.x + 0.16 * (travel * 0.31 + n * 2.0).sin(), it.y + 0.07 * (travel * 0.43 + n).sin() - kick * 0.05);
            set.v4(&format!("face{i}"), [x, y, it.big * small, it.out]);
            let (tilt, side) = (it.tilt + (travel * 0.37 + n * 3.0).sin() * 0.2, it.side + (time * 0.37 + n * 2.0).sin() * 0.3);
            set.v4(&format!("mood{i}"), [it.open, tilt, it.eyes, side]);
        }
        for (i, it) in self.hands.iter().enumerate() {
            set.v4(&format!("hand{i}"), [it.x, it.y, it.big * small, it.out]);
        }
        set.v4("turned", self.hands.map(|it| it.tilt)).v4("spread", self.hands.map(|it| it.wide));
        set.v3("torn", [self.torn_at[0], self.torn_at[1], torn]);
        kit.add();
        kit.strips(POINTS * 2, STRINGS);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_close_into_one_line_and_burst_open_as_hard_as_the_drop() {
        let burst = |fps: usize, heavy: f64| {
            let (mut braid, mut frame) = (Braid::default(), Frame { signal: true, dt: 1.0 / fps as f64, ..Frame::default() });
            (0..fps).for_each(|_| braid.step(&frame, false));
            assert!((braid.open.at - 1.0).abs() < 1e-6);
            frame.owed = 1.0;
            (0..4 * fps).for_each(|_| braid.step(&frame, false));
            let line = braid.open.at;
            (frame.owed, frame.drop, frame.heavy) = (0.0, 1.0, heavy);
            let wide = (0..2 * fps).fold(0.0, |most: f64, _| {
                braid.step(&frame, false);
                most.max(braid.open.at)
            });
            (line, wide)
        };
        for fps in [24, 60, 144] {
            let (small, big) = (burst(fps, 0.35), burst(fps, 1.0));
            assert!(big.0 < 0.12 && small.1 > 1.05 && big.1 > small.1 + 0.15, "{fps} fps: {small:?} {big:?}");
        }
    }
}
