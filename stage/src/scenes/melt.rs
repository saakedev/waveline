//! Melt is liquid glass, and it rings like a real drop: what holds it together is its skin, so it has a few shapes to
//! swing in and each has a pace of its own. A kick flattens it, a bass note gives it three corners, a snare four and the
//! tune five. While the bass is owed all the droplets run together into one still bead; the drop bursts it.
//! In spooky mode there is a face in the glass, out of focus until the song holds its breath.
//! It is drawn in three steps: the relief once for every dot, then what has already run down (a picture that flows, off
//! the chin and into the eyes), and then the light on both.

use crate::body::{Edge, Swing};
use crate::frame::{ease, Frame};
use crate::gl::{Pair, Program, Target, Texture};
use crate::haunt::Haunt;
use crate::math::{glide, toward};
use crate::{Kit, Scene};
use glow::HasContext;
use std::f64::consts::PI;

/// The longest side of the relief, and of what runs.
const RELIEF: f64 = 960.0;
const RUNNING: f64 = 512.0;

/// Which of the sculpted faces are used, and where their eyes are.
const FACES: [(f64, [f64; 2]); 4] = [(0.0, [0.24, 0.115]), (1.0, [0.225, 0.07]), (2.0, [0.28, 0.14]), (4.0, [0.24, 0.115])];

/// How a drop of liquid swings about its round shape. With two, three, four and five bulges it goes back and forth faster
/// and faster, by the square root of n (n - 1) (n + 2), and the finer the shape the sooner it is gone (Rayleigh, 1879).
struct Ring {
    shapes: [Swing; 4],
    edges: [Edge; 4],
    /// How far the droplets are from the middle, 1 as usual.
    apart: Swing,
    was: f64,
}

impl Default for Ring {
    fn default() -> Self {
        Self { shapes: [Swing::default(); 4], edges: [Edge::default(); 4], apart: Swing { at: 1.0, speed: 0.0 }, was: 0.0 }
    }
}

impl Ring {
    /// How often a second the slowest of them swings.
    const PACE: f64 = 1.25;
    /// How far each may bulge, as a part of how large the drop is.
    const MOST: [f64; 4] = [0.17, 0.11, 0.075, 0.05];

    fn step(&mut self, frame: &Frame, motion: f64) {
        let dt = frame.dt.clamp(0.0, 0.1);
        let gathers = frame.owed.max(0.85 * frame.tension);
        let fell = frame.drop > self.was + 0.25;
        self.was = frame.drop;
        let hits = [frame.hits.low, frame.hits.bass, frame.hits.mid, frame.hits.tune];
        for (n, (shape, (edge, hit))) in self.shapes.iter_mut().zip(self.edges.iter_mut().zip(hits)).enumerate() {
            let bulges = n as f64 + 2.0;
            let often = Self::PACE * (bulges * (bulges - 1.0) * (bulges + 2.0) / 8.0).sqrt();
            let most = Self::MOST[n] * motion;
            // A push that is as hard as it can be swings it as far as it may.
            let push = most * std::f64::consts::TAU * often;
            if let Some(hard) = edge.rises(hit, dt).filter(|_| frame.signal) {
                // Every other time it would be pushed the way it is going already: always out, never higher and higher.
                shape.speed = shape.speed.max(0.0) * 0.4 + push * 0.8 * hard * (1.0 - 0.6 * gathers);
            }
            if fell {
                shape.speed = push * 1.25 * frame.heavy;
            }
            shape.over(dt, 0.0, often, 0.11 + 0.03 * n as f64 + 0.5 * gathers);
            shape.at = shape.at.clamp(-most, most);
        }
        if fell {
            self.apart.speed += (1.4 + 2.6 * frame.heavy) * motion;
        }
        self.apart.over(dt, 1.0 - 0.86 * gathers * motion.max(0.5), 0.5, 0.36);
        self.apart.at = self.apart.at.clamp(0.1, 1.6);
    }
}

struct Melt {
    ring: Ring,
    haunt: Haunt,
    glass: Program,
    surface: f64,
    recoil: f64,
    sculpt: Program,
    run: Program,
    show: Program,
    relief: Option<Target>,
    running: Option<Pair>,
    from: usize,
    to: usize,
    part: Option<i64>,
    morph: f64,
    flow: f64,
    /// How far the bands and the eyes have run.
    gone: [f64; 2],
    wobble: f64,
    wobbling: f64,
    jaw: f64,
    eyes: f64,
    blink: f64,
    blinked: f64,
    was: f64,
    /// Seconds since the drop pulled the viewer through an eye, which eye, and the faces before and behind it.
    plunge: f64,
    eye: f64,
    old: usize,
    new: usize,
    drops: u32,
    drips: f64,
    burst: f64,
    ripple: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let pass = |source| Program::new(&kit.gl, None, source);
    Box::new(Melt {
        ring: Ring::default(),
        haunt: Haunt::default(),
        glass: pass(shader!("melt.glass.frag")),
        surface: 0.0,
        recoil: 0.0,
        sculpt: pass(shader!("melt.0.frag")),
        run: pass(shader!("melt.1.frag")),
        show: pass(shader!("melt.2.frag")),
        relief: None,
        running: None,
        from: 0,
        to: 0,
        part: None,
        morph: 1.0,
        flow: 0.0,
        gone: [0.0; 2],
        wobble: 0.0,
        wobbling: 0.0,
        jaw: 0.08,
        eyes: 0.62,
        blink: 0.0,
        blinked: -10.0,
        was: 0.0,
        plunge: 99.0,
        eye: 1.0,
        old: 0,
        new: 1,
        drops: 0,
        drips: 0.0,
        burst: 0.0,
        ripple: 0.0,
    })
}

/// A picture must not be looked at while it is drawn into.
fn let_go(kit: &Kit) {
    for unit in 0..8 {
        unsafe {
            kit.gl.active_texture(glow::TEXTURE0 + unit);
            kit.gl.bind_texture(glow::TEXTURE_2D, None);
        }
    }
    unsafe { kit.gl.active_texture(glow::TEXTURE0) }
}

impl Melt {
    /// `here` is how much of the face can be made out.
    fn pour(&mut self, kit: &Kit, portrait: Option<Texture>, here: f64) {
        let frame = &kit.frame;
        let motion = if kit.reduced_motion { 0.25 } else { 1.0 };
        let hit = frame.drop > self.was + 0.25;
        self.was = frame.drop;
        if hit {
            self.recoil = motion * frame.heavy;
        }
        self.ring.step(frame, motion);
        let gathers = frame.owed.max(0.85 * frame.tension);
        self.recoil *= (-frame.dt / 0.82).exp();
        self.surface += frame.dt * motion * (0.23 + frame.energy * 0.6 + self.recoil) * (1.0 - 0.6 * gathers);
        let phase = self.surface;
        let mut drops = [[0.0; 4]; 6];
        let tall = frame.width < frame.height;
        let (pull, apart) = (frame.bass * 0.16 * motion, self.ring.apart.at);
        drops[0] = [0.06 * phase.sin(), 0.09 * (phase * 1.3).cos(), 0.0, 0.78 + 0.03 * frame.kick - pull * 0.16 + 0.11 * (1.0 - apart).max(0.0)];
        for (i, drop) in drops.iter_mut().enumerate().skip(1) {
            let n = i as f64;
            let angle = n * 2.4 + phase * (0.63 + 0.08 * n);
            let pitch = f64::from(frame.lift[i * 11]);
            let distance = (0.92 + pull + 0.37 * (phase * 1.43 + n).sin() + pitch * 0.18) * apart;
            let x = angle.cos() * distance * 1.30;
            let y = angle.sin() * distance * 0.83;
            let z = 0.46 * apart * (phase * 0.9 + n * 2.1).sin();
            let radius = 0.15 + (6.0 - n) * 0.052 + pitch * 0.13;
            *drop = if tall { [y, x, z, radius] } else { [x, y, z, radius] };
        }
        kit.select(&self.glass)
            .list4("drops", &drops)
            .v4("shapes", self.ring.shapes.map(|shape| shape.at))
            .f("calms", gathers)
            .f("flow", phase)
            .f("recoil", self.recoil)
            .texture("portrait", portrait, 2)
            .f("haunt", if portrait.is_some() { here } else { 0.0 });
        kit.solid();
        kit.walk(&self.glass, None, false);
    }
}

impl Scene for Melt {
    fn draw(&mut self, kit: &Kit) {
        let here = self.haunt.step(&kit.frame, kit.spooky);
        if !kit.spooky && here < 0.01 {
            return self.pour(kit, None, 0.0);
        }
        let frame = &kit.frame;
        let (dt, energy, tension, drop, kick, rest) = (frame.dt, frame.energy, frame.tension, frame.drop, frame.kick, frame.rest);
        let (width, height, hits) = (frame.width, frame.height, frame.hits);
        let ease = |seconds: f64| ease(dt, seconds);
        let long = width.max(height);
        let fit = |scale: f64, least: f64| [(width * scale).round().max(least), (height * scale).round().max(least)];
        let [w, h] = fit((RELIEF / long).min(1.0), 128.0);
        if self.relief.as_ref().is_none_or(|relief| relief.size() != [w, h]) {
            self.relief = Some(kit.target(w, h));
        }
        let [w, h] = fit((RUNNING / long).min(0.5), 96.0);
        if self.running.as_ref().is_none_or(|running| running.read().size() != [w, h]) {
            self.running = Some(kit.pair(w, h));
        }
        let (Some(relief), Some(running)) = (&self.relief, &mut self.running) else { return };

        let tall = width / height.max(1.0) < 0.9;
        let face = frame.chapters.rem_euclid(FACES.len() as i64) as usize;
        match self.part {
            None => {
                self.part = Some(frame.chapters);
                (self.from, self.to, self.morph) = (face, face, 1.0);
            }
            Some(part) if part != frame.chapters && self.plunge > 1.8 => {
                self.part = Some(frame.chapters);
                (self.from, self.to, self.morph) = (self.to, face, 0.0);
            }
            Some(_) => {}
        }
        self.morph = (self.morph + dt / 3.8).min(1.0);

        let hit = !kit.reduced_motion && drop > self.was + 0.25 && self.plunge > 2.4;
        if hit {
            self.plunge = 0.0;
            self.eye = if self.drops.is_multiple_of(2) { 1.0 } else { -1.0 };
            self.drops += 1;
            (self.old, self.new) = (self.to, (self.to + 1) % FACES.len());
            (self.from, self.to, self.morph) = (self.new, self.new, 1.0);
            (self.burst, self.drips) = (1.0, 1.0);
            self.wobbling += 6.5;
        }
        self.plunge += dt;
        let plunging = if self.plunge < 2.2 { self.plunge / 2.2 } else { 0.0 };
        self.burst = (self.burst - dt * 0.42).max(0.0);
        self.drips = (self.drips - dt * 0.045).max(0.0);
        let burst = self.burst;

        let step = dt.min(0.04);
        self.wobbling += (-18.0 * self.wobble - 5.2 * self.wobbling + (kick * kick * 14.0 + hits.low * 6.5)) * step;
        self.wobble = (self.wobble + self.wobbling * step).clamp(-1.6, 1.6);
        let run = dt * if rest > 0.6 { 0.08 } else { 0.34 + energy * 0.92 + tension * 0.72 + drop * 0.85 + frame.bass * 0.28 };
        let pull = (tension * (1.0 - plunging * 0.85)).clamp(0.0, 1.0);
        self.flow += run;
        self.gone = [self.gone[0] + run * (0.30 + pull * 0.55), self.gone[1] + run * (2.4 + pull * 3.4)];
        // Outward with the beat; in a build-up they are sucked back in.
        self.ripple += dt * (0.12 + energy * 0.3 + kick * 0.5 + burst * 1.6 - tension * 1.1);
        let flow = self.flow;

        let jaw = if rest > 0.6 { 0.02 } else { (0.04 + frame.mid * 0.62 + hits.mid * 0.48 + frame.bass * 0.16 + tension * 0.32 + plunging * 0.45).min(1.0) };
        glide(&mut self.jaw, jaw, dt, 0.065, 0.24);
        let loudest = hits.high.max(hits.mid * 0.75).max(kick * 0.65);
        let eyes = (0.48 + loudest * 0.62 + tension * 0.48 + drop * 0.35).min(1.15);
        glide(&mut self.eyes, eyes, dt, 0.05, 0.32);
        let mut blink = if rest > 0.5 { 1.0 } else { 0.0 };
        if rest < 0.5 && tension < 0.25 && energy < 0.55 && plunging == 0.0 {
            if frame.time - self.blinked > 6.5 {
                self.blinked = frame.time;
            }
            let age = frame.time - self.blinked;
            if age < 0.28 {
                blink = (age / 0.28 * PI).sin();
            }
        }
        toward(&mut self.blink, blink, ease(if rest > 0.5 { 0.85 } else { 0.09 }));

        let bands = 8.5 + tension * 6.0 + burst * 2.8 - rest * 2.2 + 1.2 * (flow * 0.19).sin();
        let x = rest * 0.30 + 0.08 * (flow * 0.17).sin() + self.wobble * 0.028;
        let y = rest * 0.12 + if tall { 0.10 } else { 0.06 } + 0.028 * (flow * 0.13 + 1.1).sin() - kick * 0.036;
        let zoom = if tall { 1.04 } else { 0.98 } + tension * 0.22 + kick * 0.035 - rest * 0.10;
        let drips = self.drips * 0.75 + energy * 0.22 + tension * 0.18;
        let (shape, eye) = FACES[self.to];
        let tell = |program: &Program| {
            program
                .v4("forms", [FACES[self.from].0, shape, self.morph, rest])
                .v4("motion", [flow, self.wobble, self.jaw, self.eyes])
                .v2("gone", self.gone)
                .v4("state", [self.blink, bands, pull, burst])
                .v4("cam", [x, y, zoom, drips])
                .v4("plunge", [plunging, self.eye, FACES[self.old].0, FACES[self.new].0])
                .v2("aspectFit", if tall { [1.05, 1.05] } else { [0.95, 0.95] })
                .v2("eyeCenter", eye)
                .f("isTwins", if shape == 3.0 { 1.0 } else { 0.0 });
        };

        kit.solid();
        // Nobody has to draw a face that cannot be made out. It goes on moving, so it is somewhere else when it is back.
        if here < 0.01 {
            return self.pour(kit, None, 0.0);
        }
        let_go(kit);
        relief.bind();
        tell(kit.select(&self.sculpt));
        kit.full();

        let_go(kit);
        running.write().bind();
        tell(kit.select(&self.run).texture("prev", Some(running.read().texture), 2).texture("surfTex", Some(relief.texture), 3).f("dtStep", dt));
        kit.full();
        if dt > 0.0 {
            running.swap();
        }

        let_go(kit);
        // The spare side is free until the next simulation step. The moving
        // portrait appears inside the glass and needs no extra framebuffer.
        running.write().bind();
        tell(kit.select(&self.show).texture("surfTex", Some(relief.texture), 2).texture("melted", Some(running.read().texture), 3).f("ripple", self.ripple));
        kit.full();
        let portrait = running.write().texture;
        let_go(kit);
        kit.canvas();
        self.pour(kit, Some(portrait), here);
        let_go(kit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How often a shape goes through the round one in two seconds after one hit, and how far it goes.
    fn rung(fps: usize, strike: fn(&mut Frame), which: usize) -> (usize, f64) {
        let (mut ring, mut frame) = (Ring::default(), Frame { signal: true, dt: 1.0 / fps as f64, ..Frame::default() });
        (0..fps / 4).for_each(|_| ring.step(&frame, 1.0));
        strike(&mut frame);
        let (mut crossed, mut most, mut was) = (0, 0.0f64, 0.0);
        for _ in 0..2 * fps {
            ring.step(&frame, 1.0);
            let at = ring.shapes[which].at;
            crossed += usize::from(at * was < 0.0);
            (most, was) = (most.max(at.abs()), at);
        }
        (crossed, most)
    }

    #[test]
    fn every_drum_rings_another_shape_and_the_finer_ones_swing_faster() {
        for fps in [30, 60, 144] {
            let kick = rung(fps, |frame| frame.hits.low = 1.0, 0);
            let bass = rung(fps, |frame| frame.hits.bass = 1.0, 1);
            let snare = rung(fps, |frame| frame.hits.mid = 1.0, 2);
            assert!(kick.0 < bass.0 && bass.0 < snare.0, "{fps} fps: {kick:?} {bass:?} {snare:?}");
            assert!(kick.1 > bass.1 && bass.1 > snare.1 && snare.1 > 0.03);
            assert!(rung(fps, |frame| frame.hits.low = 1.0, 2).1 == 0.0, "a kick makes corners");
        }
    }

    #[test]
    fn it_gathers_while_the_bass_is_owed_and_bursts() {
        for fps in [24, 60, 144] {
            let (mut ring, mut frame) = (Ring::default(), Frame { signal: true, dt: 1.0 / fps as f64, ..Frame::default() });
            frame.owed = 1.0;
            (0..4 * fps).for_each(|_| ring.step(&frame, 1.0));
            assert!(ring.apart.at < 0.2, "{fps} fps: {}", ring.apart.at);
            (frame.owed, frame.drop) = (0.0, 1.0);
            let far = (0..2 * fps).fold(0.0f64, |most, _| {
                ring.step(&frame, 1.0);
                most.max(ring.apart.at)
            });
            assert!(far > 1.25, "{fps} fps: {far}");
        }
    }
}
