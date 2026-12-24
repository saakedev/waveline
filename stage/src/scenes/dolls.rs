//! Porcelain doll heads drifting in the dark, lit from one side like pieces in a museum. Their glass eyes snap to their
//! own note, their lids are heavy, their jaws are hinged. Kicks knock them together and leave cracks that stay. A build-up
//! rolls every eye back to white while the heads turn away; the drop shatters the shells past the lens, and what is left
//! underneath still has the glass eyes.
//! Parts: three of them; one, very close; a whole cabinet; upside down.

use crate::gl::Program;
use crate::math::{glide, luck, normal, toward, V2, V3, V4};
use crate::{Kit, Scene};
use glow::HasContext;
use std::f64::consts::{PI, TAU};

const SHARDS: usize = 28;
/// Corners of one shard: eight by eight squares, bent.
const SHARD: i32 = 8 * 8 * 6;

struct Head {
    at: V3,
    speed: V3,
    size: f64,
    yaw: f64,
    pitch: f64,
    roll: f64,
    band: f64,
    jaw: f64,
    jawing: f64,
    lid: f64,
    lid_aim: f64,
    lid_for: f64,
    eye: V2,
    eye_aim: V2,
    pupil: f64,
    crack: f64,
    glow: f64,
    /// Where it was knocked, and the cracks begin.
    knocked: V3,
}

impl Head {
    fn new(at: V3, size: f64, band: f64, seed: f64) -> Self {
        Self {
            at,
            speed: [0.0; 3],
            size,
            yaw: (luck(seed) - 0.5) * 0.4,
            pitch: (luck(seed + 1.0) - 0.5) * 0.15,
            roll: (luck(seed + 2.0) - 0.5) * 0.18,
            band,
            jaw: 0.0,
            jawing: 0.0,
            lid: 0.0,
            lid_aim: 0.0,
            lid_for: 0.5 + luck(seed + 3.0) * 2.0,
            eye: [0.0; 2],
            eye_aim: [0.0; 2],
            pupil: 0.3,
            crack: 0.14 + luck(seed + 4.0) * 0.08,
            glow: 0.0,
            knocked: [(luck(seed + 5.0) - 0.5) * 0.5, (luck(seed + 6.0) - 0.5) * 0.4, 0.52],
        }
    }
}

struct Shard {
    at: V3,
    speed: V3,
    turned: V3,
    turning: V3,
    size: f64,
    curve: f64,
    band: f64,
    seed: f64,
    home: V3,
}

impl Shard {
    fn new(i: usize) -> Self {
        let n = i as f64;
        let a = n / SHARDS as f64 * TAU + luck(n * 3.1) * 0.6;
        let e = (luck(n * 5.7) - 0.5) * 1.4;
        let r = 0.5 + luck(n * 2.3) * 0.35;
        let home = [a.cos() * e.cos() * r, e.sin() * r, a.sin() * e.cos() * r];
        Self {
            at: home,
            speed: [0.0; 3],
            turned: [luck(n * 7.1) * TAU, luck(n * 9.3) * TAU, luck(n * 11.7) * TAU],
            turning: [0.0; 3],
            size: 0.18 + luck(n * 23.1) * 0.34,
            curve: 0.32 + luck(n * 29.3) * 0.38,
            band: [0.16, 0.50, 0.84][i % 3],
            seed: luck(n * 31.7),
            home,
        }
    }
}

/// The one in the cabinet that looks at you.
struct Watcher {
    index: f64,
    band: f64,
    jaw: f64,
    lid: f64,
    eye: V2,
}

struct Dolls {
    picture: Program,
    pieces: Program,
    heads: [Head; 3],
    shards: Vec<Shard>,
    watcher: Watcher,
    part: Option<i64>,
    mode: i64,
    was: f64,
    beat: i64,
    shatter: f64,
    broken: bool,
    flying: f64,
    crack: f64,
    inner: f64,
    scroll: f64,
    seed: f64,
    side: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    Box::new(Dolls {
        picture: Program::new(&kit.gl, None, shader!("dolls.0.frag")),
        pieces: Program::new(&kit.gl, Some(shader!("dolls.1.vert")), shader!("dolls.1.frag")),
        heads: [
            Head::new([-0.08, 0.04, 0.52], 0.72, 0.16, 1.0),
            Head::new([-1.26, 0.34, -0.35], 0.58, 0.50, 2.0),
            Head::new([1.18, -0.22, -0.15], 0.62, 0.84, 3.0),
        ],
        shards: (0..SHARDS).map(Shard::new).collect(),
        watcher: Watcher { index: 14.0, band: 0.45, jaw: 0.0, lid: 0.0, eye: [0.0; 2] },
        part: None,
        mode: 0,
        was: 0.0,
        beat: -1,
        shatter: 0.0,
        broken: false,
        flying: 0.0,
        crack: 0.14,
        inner: 0.0,
        scroll: 0.0,
        seed: 1.0,
        side: 1.0,
    })
}

impl Dolls {
    /// The shells burst outwards, and the big pieces fly past the lens.
    fn burst(&mut self) {
        let (from, big, seed) = (self.heads[0].at, self.mode == 1, self.seed);
        self.flying = 1.0;
        for (i, s) in self.shards.iter_mut().enumerate() {
            let n = i as f64;
            let a = n / SHARDS as f64 * TAU + (luck(seed + n * 2.1) - 0.5) * 0.5;
            let up = (luck(seed + n * 4.3) - 0.45) * 1.4;
            let out = if big { 1.8 } else { 1.1 } + luck(seed + n * 6.7) * 2.2;
            let wide = if big { 0.9 } else { 0.55 };
            s.at = [from[0] + s.home[0] * wide, from[1] + s.home[1] * wide, from[2] + s.home[2] * 0.65];
            s.speed = [a.cos() * out, up * out * 0.85, 1.6 + luck(seed + n * 8.9) * 4.4];
            s.turning = [(luck(seed + n * 11.1) - 0.5) * 6.2, (luck(seed + n * 13.3) - 0.5) * 6.2, (luck(seed + n * 15.7) - 0.5) * 5.0];
        }
        self.seed += 7.0;
    }

    /// They snap round where they hang. White heads thrown across black would count as flashing.
    fn knock(&mut self, kick: f64, beats: i64) {
        self.beat = beats;
        self.seed += 3.0;
        self.side = -self.side;
        self.crack = (self.crack + 0.035 + kick * 0.04).min(1.0);
        let (seed, side) = (self.seed, self.side);
        let [a, b, c] = &mut self.heads;
        a.speed[0] += side * (0.4 + kick * 0.5);
        a.yaw += side * (0.1 + kick * 0.14);
        a.roll -= side * (0.04 + kick * 0.07);
        b.yaw -= side * (0.2 + kick * 0.3);
        c.yaw -= side * (0.24 + kick * 0.3);
        a.speed[1] += (luck(seed) - 0.5) * 0.4;
        a.speed[2] += 0.65 * kick;
        b.speed[0] -= side * (0.4 + kick * 0.5);
        b.speed[1] += (luck(seed + 2.0) - 0.5) * 0.4;
        c.speed[0] -= side * (0.4 + kick * 0.5);
        c.speed[2] += 0.45 * kick;
        for (i, h) in self.heads.iter_mut().enumerate() {
            let n = i as f64;
            h.crack = (h.crack + 0.045 + kick * 0.055).min(1.0);
            h.glow = (h.glow + 0.75).min(1.0);
            // Now and then the cracks begin somewhere else.
            if beats % (3 + i as i64) == 0 {
                h.knocked = [(luck(seed + n * 5.0) - 0.5) * 0.65, (luck(seed + n * 7.0) - 0.45) * 0.58, 0.48 + luck(seed + n * 9.0) * 0.16];
            }
        }
        // In the cabinet another one looks up.
        if self.mode == 2 && beats % 2 == 0 {
            self.watcher.index = (luck(seed * 1.3) * 32.0).floor();
            self.watcher.band = (0.15 + luck(seed * 2.1) * 0.72).clamp(0.08, 0.92);
        }
    }
}

impl Scene for Dolls {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, time, travel, tension, drop, kick) = (frame.dt, frame.time, frame.travel, frame.tension, frame.drop, frame.kick);
        let (rest, chapters) = (frame.rest, frame.chapters);
        let tall = frame.width < frame.height;
        // Goes the way quickly when `rate` is high.
        let quick = |rate: f64| 1.0 - (-dt * rate).exp();
        let heard = |band: f64| {
            let bin = (band * 63.0).round().clamp(0.0, 63.0) as usize;
            (f64::from(frame.lift[bin]), f64::from(frame.spectrum[bin]))
        };

        match self.part {
            None => (self.part, self.mode) = (Some(chapters), chapters.rem_euclid(4)),
            Some(part) if part != chapters && drop < 0.28 => {
                (self.part, self.mode) = (Some(chapters), chapters.rem_euclid(4));
                // New shells close over what was underneath, slowly.
                self.broken = false;
                self.inner = 1.0 - self.inner;
            }
            Some(_) => {}
        }
        let hit = drop > self.was + 0.22;
        self.was = drop;
        if hit {
            self.broken = true;
            self.shatter = self.shatter.max(0.96);
            self.crack = (self.crack + 0.24).min(1.0);
            for h in &mut self.heads {
                h.crack = (h.crack + 0.26).min(1.0);
                h.jawing = 5.5;
                h.glow = 1.0;
            }
            self.burst();
        }
        self.shatter = if drop > 0.15 {
            (self.shatter + dt * 2.2).min(1.0)
        } else if !self.broken && self.shatter > 0.001 {
            (self.shatter - dt * 0.68).max(0.0)
        } else {
            (self.shatter - dt * 0.022).max(0.0)
        };
        let knocked = frame.beat && frame.beats != self.beat && kick > 0.28;
        if knocked {
            self.knock(kick, frame.beats);
        }
        let (mode, shatter) = (self.mode, self.shatter);

        let small = if tall { 0.76 } else { 1.0 };
        let or = |upright: f64, wide: f64| if tall { upright } else { wide };
        // Where each of them hangs, and how large.
        let aims: [V4; 3] = if mode == 1 {
            [[or(-0.34, -0.48), 0.14, 0.56, or(1.44, 1.62)], [0.0, 0.0, -5.0, 0.1], [0.0, 0.0, -5.0, 0.1]]
        } else if rest > 0.45 {
            // One shut face a little to the right, so the words fit beside it.
            [[or(0.24, 0.68), or(0.18, 0.06), 0.45, 0.80 * small], [-1.4, 0.5, -2.5, 0.42 * small], [1.9, -0.4, -2.6, 0.42 * small]]
        } else {
            [
                [-0.14 * small, 0.01, 0.64, 0.88 * small],
                [or(-0.66, -1.32), or(0.82, 0.34), -0.32, 0.66 * small],
                [or(0.66, 1.24), or(-0.80, -0.18), -0.06, 0.68 * small],
            ]
        };
        let white = (tension * 1.18).clamp(0.0, 1.0);
        for (i, h) in self.heads.iter_mut().enumerate() {
            let n = i as f64;
            let (lift, loud) = heard(h.band);
            let drift = [
                if mode == 1 { 0.09 } else { 0.22 } * (travel * (0.21 + n * 0.07) + n * 2.1).sin(),
                if mode == 1 { 0.06 } else { 0.14 } * (travel * (0.17 + n * 0.09) + n * 3.7).sin(),
                0.09 * (travel * (0.13 + n * 0.05) + n * 1.4).cos(),
            ];
            for k in 0..3 {
                h.speed[k] += ((aims[i][k] + drift[k] - h.at[k]) * 22.0 - h.speed[k] * 5.2) * dt;
                h.at[k] += h.speed[k] * dt;
            }
            toward(&mut h.size, aims[i][3], quick(2.5));

            // In the build-up they turn away from you.
            let away = tension * if mode == 1 { 0.34 } else { [0.92, -1.25, 1.28][i] };
            let facing = if rest > 0.5 {
                -0.22
            } else if mode == 1 {
                0.14
            } else {
                [0.06, 0.36, -0.34][i]
            };
            let yaw = facing + 0.20 * (travel * (0.16 + n * 0.04) + n * 1.9).sin() + away;
            let nod = if rest > 0.5 { 0.06 } else { 0.08 * (travel * (0.12 + n * 0.06) + n).sin() };
            let pitch = nod - tension * 0.22 + kick * 0.06 * if i == 0 { 1.0 } else { -1.0 };
            let roll = 0.11 * (travel * (0.09 + n * 0.03) + n * 2.5).sin() + [0.0, -0.1, 0.12][i];
            toward(&mut h.yaw, yaw, quick(2.2));
            toward(&mut h.pitch, pitch, quick(2.8));
            toward(&mut h.roll, roll, quick(2.0));

            // When its note plays, the glass eyes snap somewhere else with a click.
            if rest > 0.6 {
                h.eye_aim = [0.0, -0.12];
                h.lid_aim = 0.94;
            } else if lift > 0.32 && dt > 0.0 && ((time * 31.0 + n * 17.0).sin() > 0.65 || knocked) {
                self.seed += 1.0;
                let seed = self.seed;
                h.eye_aim = [(luck(seed + n * 3.0) - 0.5) * 1.15, (luck(seed + n * 5.0) - 0.45) * 0.72];
                h.lid_aim = if luck(seed + n * 7.0) > 0.45 { 0.0 } else { 0.92 };
                h.lid_for = 0.18 + luck(seed + n * 9.0) * 0.35;
            }
            for k in 0..2 {
                toward(&mut h.eye[k], h.eye_aim[k] * (1.0 - white * 0.85), quick(if tension > 0.35 { 3.5 } else { 26.0 }));
            }
            toward(&mut h.pupil, (0.22 + loud * 0.65 + tension * 0.35).clamp(0.15, 0.95), quick(12.0));
            h.lid_for -= dt;
            if h.lid_for < 0.0 && rest < 0.5 {
                h.lid_aim = if tension > 0.35 {
                    0.0
                } else if loud > 0.25 {
                    0.04
                } else {
                    0.26
                };
            }
            let lid = if rest > 0.6 {
                0.94
            } else if tension > 0.45 {
                0.0
            } else {
                h.lid_aim
            };
            glide(&mut h.lid, lid, dt, 1.0 / 16.0, 1.0 / 22.0);
            let jaw = if rest > 0.6 { 0.01 } else { (lift * 1.15 + if mode == 3 { 0.28 } else { 0.0 } + tension * 0.42 + shatter * 0.65).clamp(0.0, 1.0) };
            h.jawing += ((jaw - h.jaw) * 34.0 - h.jawing * 6.5) * dt;
            h.jaw = (h.jaw + h.jawing * dt).clamp(0.0, 1.05);
            h.glow = (h.glow - dt * 2.2).max(0.0);
        }

        let watcher = &mut self.watcher;
        let (lift, loud) = heard(watcher.band);
        toward(&mut watcher.jaw, (lift * 1.1 + tension * 0.38 + shatter * 0.6).clamp(0.0, 1.0), quick(12.0));
        let lid = if rest > 0.6 {
            0.92
        } else if loud > 0.32 {
            0.0
        } else {
            0.22
        };
        toward(&mut watcher.lid, lid, quick(14.0));
        if lift > 0.35 && (time * 27.0).sin() > 0.7 {
            watcher.eye = [(luck(self.seed * 2.3) - 0.5) * 0.95, (luck(self.seed * 3.7) - 0.5) * 0.55];
        }
        if mode == 2 {
            self.scroll += dt * (0.08 + frame.energy * 0.22);
        }

        if self.flying > 0.005 {
            for s in &mut self.shards {
                for k in 0..3 {
                    s.at[k] += s.speed[k] * dt;
                    s.turned[k] += s.turning[k] * dt;
                }
                s.speed[1] -= 0.85 * dt;
            }
            self.flying = (self.flying - dt * 0.36).max(0.0);
        }

        // One lamp at the side, slowly swinging.
        let a = if mode == 1 { -1.32 } else { -0.84 } + 0.20 * (travel * 0.085).sin();
        let high = match mode {
            3 => -0.38,
            1 => 0.28 + 0.14 * (travel * 0.062).cos(),
            _ => 0.42 + 0.14 * (travel * 0.062).cos(),
        };
        let lamp = normal([a.sin(), high, a.cos()]);
        let roll = if mode == 3 { PI + 0.09 * (travel * 0.18).sin() } else { 0.035 * (travel * 0.11).sin() + kick * 0.012 * self.side };
        let off = [0.012 * (travel * 0.14).sin() + kick * 0.014 * self.side, 0.009 * (travel * 0.19).cos() + kick * 0.009];
        let select = |program| {
            let set = kit.select(program);
            set.f("aspect", frame.width / frame.height.max(1.0)).f("fov", or(1.55, 1.75)).f("camRoll", roll).v2("camOff", off).v3("lampDir", lamp)
        };

        kit.solid();
        let heads = &self.heads;
        let watcher = &self.watcher;
        select(&self.picture)
            .f("mode", mode as f64)
            .f("shatter", shatter)
            .f("crackLevel", self.crack)
            .f("innerKind", self.inner)
            .list4("hPos", &heads.each_ref().map(|h| [h.at[0], h.at[1], h.at[2], h.size]))
            .list4("hRot", &heads.each_ref().map(|h| [h.yaw, h.pitch, h.roll, h.band]))
            .list4("hState", &heads.each_ref().map(|h| [h.jaw, h.lid, h.crack, h.glow]))
            .list4("hEye", &heads.each_ref().map(|h| [h.eye[0], h.eye[1], h.pupil, white]))
            .list3("hCrackSeed", &heads.each_ref().map(|h| h.knocked))
            .f("activeIdx", watcher.index)
            .f("activeJaw", watcher.jaw)
            .f("activeLid", watcher.lid)
            .v2("activeEye", watcher.eye)
            .f("activeRoll", white)
            .f("activeBand", watcher.band)
            .f("shelfScroll", self.scroll % 1.88)
            .v3("activeWorld", [(watcher.index % 9.0 - 4.0) * 1.46, ((watcher.index / 9.0).floor() - 1.5) * 1.72, -3.6]);
        kit.full();

        if self.flying > 0.01 {
            let there = (self.flying * 1.45).clamp(0.0, 1.0);
            let of = |part: &dyn Fn(&Shard) -> V4| self.shards.iter().map(part).collect::<Vec<V4>>();
            select(&self.pieces)
                .list4("sPos", &of(&|s| [s.at[0], s.at[1], s.at[2], s.size]))
                .list4("sRot", &of(&|s| [s.turned[0], s.turned[1], s.turned[2], s.band]))
                .list4("sMeta", &of(&|s| [there * (1.0 - (s.at[2] - 2.95).max(0.0) * 0.8), s.seed, 0.04, s.curve]));
            unsafe {
                kit.gl.enable(glow::BLEND);
                kit.gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            }
            kit.copies(glow::TRIANGLES, SHARD, SHARDS as i32);
            kit.solid();
        }
    }
}
