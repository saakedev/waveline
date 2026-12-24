//! Melt: a monumental face sculpted from wet, glowing bands that never stops melting.
//! It is drawn in three steps: the relief once for every dot, then what has already run down (a picture that flows, off
//! the chin and into the eyes), and then the light on both.

use crate::frame::ease;
use crate::gl::{Pair, Program, Target};
use crate::math::{glide, toward};
use crate::{Kit, Scene};
use glow::HasContext;
use std::f64::consts::PI;

/// The longest side of the relief, and of what runs.
const RELIEF: f64 = 960.0;
const RUNNING: f64 = 512.0;

/// Which of the sculpted faces are used, and where their eyes are.
const FACES: [(f64, [f64; 2]); 4] = [(0.0, [0.24, 0.115]), (1.0, [0.225, 0.07]), (2.0, [0.28, 0.14]), (4.0, [0.24, 0.115])];

struct Melt {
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

impl Scene for Melt {
    fn draw(&mut self, kit: &Kit) {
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

        let hit = drop > self.was + 0.25 && self.plunge > 2.4;
        self.was = drop;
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

        let bands = 11.5 + tension * 12.0 + burst * 4.5 - rest * 3.8 + 1.2 * (flow * 0.19).sin();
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
        kit.canvas();
        tell(kit.select(&self.show).texture("surfTex", Some(relief.texture), 2).texture("melted", Some(running.read().texture), 3).f("ripple", self.ripple));
        kit.full();
        let_go(kit);
    }
}
