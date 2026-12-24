//! Lure: a glowing sac hanging in the deep sea, and something colossal waiting behind it. A build-up brings it closer
//! until its eye is fixed on you; on the drop its jaws open around the lamp, wait, and shut. Then it is dark, and another
//! lamp is lit further off.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{glide, smoothstep, toward, V3};
use crate::{Kit, Scene};
use std::f64::consts::FRAC_PI_2;

/// The lamp (its skin and what lives in it), the threads that hang from it, and the stalk it hangs on.
const LAMP: i32 = 11_500 + 13_500 + 36 * 900 + 1_300;
const PLANKTON: i32 = 10_000;
/// How long after the drop the jaws shut.
const BITE: f64 = 0.95;

struct Lure {
    fish: Program,
    lamp: Program,
    plankton: Program,
    at: V3,
    speed: V3,
    kick: f64,
    drop: f64,
    glimpse: f64,
    unseen: f64,
    /// Seconds since the drop, while it swallows and for a while after.
    swallow: Option<f64>,
    seed: f64,
    reveal: f64,
    jaw: f64,
    dive: f64,
    part: f64,
    /// Once it has tasted you it no longer hides: it circles the lamp until the song calms down.
    bold: f64,
    round: f64,
    snap: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let gl = &kit.gl;
    Box::new(Lure {
        fish: Program::new(gl, None, shader!("lure.0.frag")),
        lamp: Program::new(gl, Some(shader!("lure.1.vert")), shader!("lure.1.frag")),
        plankton: Program::new(gl, Some(shader!("lure.2.vert")), shader!("lure.2.frag")),
        at: [0.04, 0.05, 1.08],
        speed: [0.0; 3],
        kick: 0.0,
        drop: 0.0,
        glimpse: 0.0,
        unseen: 9.0,
        swallow: None,
        seed: 0.0,
        reveal: 0.0,
        jaw: 0.14,
        dive: 0.0,
        part: 0.0,
        bold: 0.0,
        round: 0.0,
        snap: 0.0,
    })
}

impl Lure {
    /// How much of part `k` there is right now, while one glides into the next.
    fn weight(&self, k: f64) -> f64 {
        (1.0 - (self.part - k).abs()).max(0.0)
    }

    fn before(&self) -> bool {
        self.swallow.is_some_and(|since| since < BITE)
    }

    fn live(&mut self, kit: &Kit, dt: f64) {
        let frame = &kit.frame;
        let (time, travel, kick, tension, drop, rest) = (frame.time, frame.travel, frame.kick, frame.tension, frame.drop, frame.rest);
        let aspect = frame.width / frame.height.max(1.0);
        let ease = |seconds: f64| ease(dt, seconds);
        let mut way = frame.chapters.rem_euclid(5) as f64 - self.part;
        if way > 2.5 {
            way -= 5.0;
        } else if way < -2.5 {
            way += 5.0;
        }
        self.part = (self.part + way * ease(1.5) + 5.0) % 5.0;

        let dropped = drop - self.drop;
        self.drop = drop;
        if dropped > 0.35 && self.swallow.is_none_or(|since| since > 5.0) {
            self.swallow = Some(0.0);
        }
        if let Some(before) = self.swallow {
            let since = before + dt;
            self.swallow = if since > BITE + 4.7 { None } else { Some(since) };
            // Another lamp is lit while it is dark.
            if since > BITE + 0.95 && before <= BITE + 0.95 {
                self.seed += 7.31;
                (self.bold, self.round) = (1.0, FRAC_PI_2);
            }
        }

        let kicked = (kick - self.kick).max(0.0);
        self.kick = kick;
        if kicked > 0.2 {
            let side = if (time * 6.7 + frame.beats as f64 * 1.618).sin() >= 0.0 { 1.0 } else { -1.0 };
            self.speed[0] += side * (1.75 + 1.45 * kick) * (1.0 - tension * 0.65);
            self.speed[1] += (0.8 + 0.65 * kick) * if (time * 4.7).cos() > 0.0 { 1.0 } else { -0.45 };
            self.speed[2] += if drop > 0.25 { 1.05 } else { 0.35 } * kick;
            // Now and then a hit shows what is behind the lamp, and never long enough to be sure.
            if self.unseen > 3.2 && frame.energy > 0.25 {
                (self.unseen, self.glimpse) = (0.0, 1.0);
            }
        }
        self.unseen += dt;
        self.glimpse *= (-dt / 0.3).exp();
        self.bold = (self.bold - dt * if rest > 0.5 { 0.3 } else { 0.011 }).max(0.0);
        self.round += dt * (0.32 + frame.energy * 0.4);
        self.snap = (self.snap - dt).max(0.0);
        if kicked > 0.3 && self.bold > 0.2 && frame.beats % 4 == 0 {
            self.snap = 0.5;
        }
        let near = 0.5 + 0.5 * self.round.cos();
        let seen = (self.glimpse * 1.5)
            .max(tension * 1.5)
            .max(if self.bold > 0.0 { (self.bold * 3.0).min(1.0) * (0.38 + near * 0.75) } else { 0.0 })
            .max(if self.before() { 1.7 } else { 0.0 });
        glide(&mut self.reveal, seen, dt, 0.05, 0.22);

        // The lamp hangs in the water like a weight on a spring.
        let (aside, above) = (self.weight(1.0) * -0.14 + self.weight(4.0) * (travel * 0.22).sin() * 0.22, self.weight(3.0) * 0.22 + 0.05);
        let x = (aside + (travel * 0.29).sin() * 0.18 + (travel * 0.11 + 1.7).sin() * 0.10) * (1.0 - tension * 0.72) + rest * 0.14;
        let safe = (aspect * 0.34).min(0.52);
        let aim = [x.clamp(-safe, safe), above + (travel * 0.21 + 0.5).cos() * 0.09 + rest * 0.12, 1.12 + tension * 0.20 - drop * 0.24 - rest * 0.18];
        for i in 0..3 {
            self.speed[i] += ((aim[i] - self.at[i]) * 6.0 - self.speed[i] * (2.9 + tension * 1.7)) * dt;
            self.at[i] += self.speed[i] * dt;
        }
        let limit = ((aspect * 0.48).min(0.72) - 0.16 * self.weight(2.0)).max(0.18);
        if self.at[0].abs() > limit {
            self.at[0] = self.at[0].signum() * limit;
            self.speed[0] *= -0.4;
        }

        // It opens around the lamp, waits, and shuts at once.
        let biting = self.swallow.is_some_and(|since| since > BITE - 0.13 && since < BITE + 0.5);
        let jaw = if biting {
            0.0
        } else if self.before() {
            1.12
        } else if self.snap > 0.16 {
            0.95
        } else if self.snap > 0.0 {
            0.0
        } else {
            0.2 + tension * 0.5 + kick * 0.1
        };
        let seconds = if biting {
            0.035
        } else if jaw > self.jaw {
            0.12
        } else {
            0.45
        };
        toward(&mut self.jaw, jaw, ease(seconds));
        self.dive += (drop * 1.8 + if self.before() { 2.4 } else { 0.0 }) * dt;
    }
}

impl Scene for Lure {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let dt = frame.dt.clamp(0.0, 0.05);
        if dt > 0.0 {
            self.live(kit, dt);
        }
        let (time, travel, kick, tension, drop) = (frame.time, frame.travel, frame.kick, frame.tension, frame.drop);
        let aspect = frame.width / frame.height.max(1.0);
        let w = [self.weight(0.0) + (self.part - 4.0).max(0.0), self.weight(1.0), self.weight(2.0), self.weight(3.0), self.weight(4.0)];

        // The lunge, the dark, and the next lamp coming up far away a second later.
        let since = self.swallow.unwrap_or(-1.0);
        let after = if self.swallow.is_some() { since - BITE } else { -9.0 };
        let next = after + 1.1;
        let (mut lunge, mut dark, mut size, mut push) = (0.0, 0.0, 1.0, 0.0);
        if self.swallow.is_some() {
            lunge = smoothstep(0.0, 0.3, since) * (1.0 - smoothstep(0.5, 0.9, after));
            // It shuts, and that is the last thing you see for a while.
            dark = smoothstep(0.1, 0.16, after) * (1.0 - smoothstep(1.05, 1.7, after));
            if next >= 2.0 {
                let come = smoothstep(2.15, 4.9, next);
                size = 0.40 + 0.60 * come;
                push = (1.0 - come) * -2.1;
            }
        }

        // In one part there are two lamps.
        let two = w[2] * if next >= 2.2 { smoothstep(2.6, 4.6, next) } else { 1.0 };
        let apart = two * (aspect * 0.88).min(1.0);
        let fov = if aspect < 1.0 { 1.52 + 0.48 * aspect } else { 2.0 };
        let [x, y, z] = self.at;
        let lamp = [
            x - 0.27 * apart + if next >= 2.2 { (1.0 - smoothstep(2.4, 5.2, next)) * 0.26 } else { 0.0 },
            y + 0.10 * two + (travel * 0.62).sin() * 0.04 * two,
            z + 0.08 * two + push,
        ];
        let other = [x + 0.30 * apart, y - 0.14 * two + (travel * 0.54).cos() * 0.04 * two, z - 0.12 * two + push];

        let head_size = 1.68 + tension * 0.28 + drop * 0.42 + lunge * 0.72;
        let waits = -1.75 + tension * 1.05 + frame.energy * 0.2 - frame.rest * 1.2;
        let mut head = [
            0.42 * w[0]
                + (-0.22 + (travel * 0.11).sin() * 0.34) * w[1]
                + (travel * 0.09).sin() * 0.10 * w[2]
                + 0.16 * w[3]
                + (travel * 0.18).sin() * 0.52 * w[4],
            -0.10 * w[0] - 0.10 * w[1] - 0.14 * w[2] + 0.34 * w[3] + (travel * 0.13).cos() * 0.20 * w[4],
            waits + (-0.3 - waits) * lunge + smoothstep(0.3, BITE, since) * lunge * 0.35,
        ];
        // It is nowhere near when the next lamp comes up.
        if next >= 2.2 {
            head[2] -= (1.0 - smoothstep(3.2, 5.8, next)) * 2.6;
        }
        // Around the lamp and back: near on one side, then only a shape far behind it.
        let (sin, cos) = self.round.sin_cos();
        let loose = (self.bold * 3.0).min(1.0) * (1.0 - tension);
        head[0] += (sin * (aspect * 0.9).min(1.5) - head[0]) * loose * 0.8;
        head[1] += (self.round * 0.7).sin() * 0.3 * loose;
        head[2] += (cos * 0.55 - 0.15 + (self.snap * 4.0).min(1.0) * 0.4) * loose;
        let yaw = (-0.52 + (travel * 0.08).sin() * 0.14) * w[0]
            + (0.72 + (travel * 0.09).sin() * 0.18) * w[1]
            + ((travel * 0.07).sin() * 0.12) * w[2]
            + (-0.28 + (travel * 0.08).sin() * 0.18) * w[3]
            + (-travel * 0.12) * w[4];
        let turned = [
            0.10 * w[0] + 0.06 * w[1] - 0.10 * w[2] + 0.36 * w[3] + 0.08 * (travel * 0.14).sin() * w[4],
            yaw + (-sin * 0.75 + cos * 0.5 - yaw) * loose * 0.8,
            (travel * 0.07 + 1.1).sin() * 0.08 + cos * 0.22 * loose,
        ];
        // The blind eye wanders, until the end of a build-up, when it is fixed on you.
        let stare = smoothstep(0.32, 0.92, tension);
        let eye = [0.63 + (travel * 0.53).sin() * 0.38 * (1.0 - stare) - 0.12 * stare, 0.26 + (travel * 0.37 + 1.2).cos() * 0.22 * (1.0 - stare), 1.55];
        let shake = [(time * 29.3).sin() * (drop * 0.20 + lunge * 0.15), (time * 24.7).cos() * (drop * 0.16 + lunge * 0.12)];
        let tell = |program: &Program| {
            program
                .v3("bulbPos", lamp)
                .v3("bulbPos2", other)
                .v3("stalkBase", [head[0] * 0.78 + 0.12, head[1] + 0.62 * head_size, head[2] + 0.28 * head_size])
                .f("bulbPulse", (kick * 0.75 + frame.level * 0.35).min(1.25))
                .f("stalkArc", 0.52 + w[3] * 0.22 + self.speed[1] * 0.05)
                .f("twinMix", two)
                .f("aspect", aspect)
                .f("fov", fov)
                .f("insideMix", 0.0)
                .f("darkFade", dark)
                .f("lampScale", size)
                .f("lampSeed", self.seed);
        };

        kit.solid();
        tell(
            kit.select(&self.fish)
                .v3("headPos", head)
                .v3("headRot", turned)
                .v3("eyeTarget", eye)
                .f("jawOpen", self.jaw)
                .f("reveal", self.reveal.min(1.8))
                .f("headScale", head_size)
                .v2("shake", shake),
        );
        kit.walk(&self.fish, None, false);

        kit.add();
        let set = kit.select(&self.lamp);
        tell(set.v3("swingLag", [self.speed[0] * 0.13, self.speed[1] * 0.13, self.speed[2] * 0.09]));
        for (k, much) in w.iter().enumerate() {
            set.f(&format!("chap{k}"), *much);
        }
        kit.points(LAMP);

        tell(kit.select(&self.plankton).f("diveVel", self.dive));
        kit.points(PLANKTON);
    }
}
