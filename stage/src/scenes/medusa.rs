//! One jellyfish swimming in true black water, built from grains and ribbons of light as thin as silk. Every beat is one
//! stroke: it snaps shut, shoots up, and opens slowly. A build-up makes it hold its breath, and the drop throws it open.
//! Where it was during the last seconds is kept in a table, so that everything that hangs from it really trails behind.

use crate::frame::ease;
use crate::gl::{Program, Table};
use crate::math::{glide, smoothstep, toward, V3, V4};
use crate::{Kit, Scene};
use std::f64::consts::FRAC_PI_2;

/// Moments that are kept, and how far apart they are.
const KEPT: usize = 128;
const APART: f64 = 1.0 / 30.0;
/// Bell, lining, organs, rim, sparks, spores and the others far off.
const GRAINS: i32 = 34_000 + 10_000 + 11_000 + 14_000 + 26_000 + 6_000 + 12_000;
/// Tentacles, arms and ribs.
const RIBBONS: i32 = 128 + 40 + 24;
const RIBBON: i32 = 84;

struct Medusa {
    grains: Program,
    ribbons: Program,
    table: Table,
    kept: Vec<f32>,
    began: bool,
    head: usize,
    waited: f64,

    at: V3,
    speed: V3,
    /// Smoother than it really was, so that nothing that trails behind gets a kink.
    soft_speed: V3,
    soft_squeeze: f64,
    soft_curl: f64,
    /// Forwards, sideways, and round.
    lean: V3,
    size: f64,
    squeeze: f64,
    curl: f64,
    ripple: f64,
    snap: f64,

    kick: f64,
    low: f64,
    /// Seconds since the last stroke began, how strong it is, and how long until there may be another.
    stroke: f64,
    strength: f64,
    pause: f64,
    beat: Option<f64>,
    period: f64,
    idle: f64,

    tension: f64,
    drop: f64,
    burst: f64,
    since: f64,
    part: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let gl = &kit.gl;
    Box::new(Medusa {
        grains: Program::new(gl, Some(shader!("medusa.0.vert")), shader!("medusa.0.frag")),
        ribbons: Program::new(gl, Some(shader!("medusa.1.vert")), shader!("medusa.1.frag")),
        table: Table::new(gl, KEPT as i32, 3),
        kept: vec![0.0; KEPT * 3 * 4],
        began: false,
        head: 0,
        waited: 0.0,
        at: [-0.06, 0.24, -0.22],
        speed: [0.0; 3],
        soft_speed: [0.0; 3],
        soft_squeeze: 0.0,
        soft_curl: 0.0,
        lean: [-0.34, -0.08, 0.2],
        size: 1.04,
        squeeze: 0.0,
        curl: 0.0,
        ripple: 0.0,
        snap: 0.0,
        kick: 0.0,
        low: 0.0,
        stroke: 2.0,
        strength: 0.0,
        pause: 0.0,
        beat: None,
        period: 0.50,
        idle: 0.0,
        tension: 0.0,
        drop: 0.0,
        burst: 0.0,
        since: 99.0,
        part: 0.0,
    })
}

impl Medusa {
    fn keep(&mut self, slot: usize) {
        let [x, y, z] = self.at;
        let [forward, sideways, round] = self.lean;
        let [vx, vy, vz] = self.soft_speed;
        let rows = [[x, y, z, self.soft_squeeze], [forward, sideways, round, self.size], [vx, vy, vz, self.soft_curl]];
        for (row, values) in rows.iter().enumerate() {
            for (i, value) in values.iter().enumerate() {
                self.kept[(row * KEPT + slot) * 4 + i] = *value as f32;
            }
        }
    }

    /// How much of each kind it is right now, while one part glides into the next.
    fn kinds(&self) -> V4 {
        let much: V4 = std::array::from_fn(|k| {
            let off = (self.part - k as f64).abs();
            smoothstep(0.0, 1.0, 1.0 - off.min(4.0 - off))
        });
        let all = much.iter().sum::<f64>().max(1e-4);
        much.map(|one| one / all)
    }

    /// Which way its top points.
    fn up(&self) -> V3 {
        let ((sx, cx), (sz, cz)) = (self.lean[0].sin_cos(), self.lean[1].sin_cos());
        [-sz * cx, cz * cx, sx]
    }

    fn swim(&mut self, kit: &Kit, dt: f64) {
        let frame = &kit.frame;
        let (time, travel, kick, bass, tension, drop, rest) = (frame.time, frame.travel, frame.kick, frame.bass, frame.tension, frame.drop, frame.rest);
        let tall = frame.width < frame.height;
        let aspect = frame.width / frame.height.max(1.0);
        // Goes the way quickly when `rate` is high.
        let quick = |rate: f64| 1.0 - (-dt * rate).exp();

        let mut way = frame.chapters.rem_euclid(4) as f64 - self.part;
        if way > 2.0 {
            way -= 4.0;
        } else if way < -2.0 {
            way += 4.0;
        }
        self.part = (self.part + way * ease(dt, 1.4) + 4.0) % 4.0;

        // How long it has been holding its breath, so that the drop surely breaks it open.
        self.tension = (self.tension * (-dt / 4.2).exp()).max(tension);
        let dropped = drop - self.drop;
        self.drop = drop;
        if dropped > 0.35 && self.tension > 0.12 {
            (self.burst, self.since, self.tension) = (1.0, 0.0, 0.0);
            (self.stroke, self.strength) = (0.24, 1.15);
            self.speed[1] += 1.05;
            self.speed[2] += 1.15;
        }
        self.burst *= (-dt / 2.2).exp();
        self.since += dt;

        self.pause = (self.pause - dt).max(0.0);
        let (kicked, thumped) = (kick - self.kick, frame.hits.low - self.low);
        (self.kick, self.low) = (kick, frame.hits.low);
        let strong = (kick > 0.32 && kicked > 0.08) || (frame.hits.low > 0.72 && thumped > 0.24 && bass > 0.36);
        if strong && self.pause <= 0.0 && (tension < 0.72 || drop > 0.25) {
            if let Some(gap) = self.beat.map(|beat| time - beat).filter(|gap| *gap > 0.28 && *gap < 1.35) {
                self.period += (gap - self.period) * 0.35;
            }
            self.beat = Some(time);
            (self.stroke, self.strength, self.pause, self.snap) = (0.0, (0.84 + kick * 0.18).min(1.0), 0.26, 1.0);
            let side = if (time * 2.13 + frame.beats as f64 * 1.618).sin() >= 0.0 { 1.0 } else { -1.0 };
            let (up, thrust) = (self.up(), 11.4 * self.strength * (1.0 - tension * 0.65));
            self.speed[0] += up[0] * thrust * 0.85 + side * 2.1 * self.strength;
            self.speed[1] += up[1] * thrust + 0.78 * self.strength;
            self.speed[2] += up[2] * thrust * 0.55 + if drop > 0.2 { 0.80 } else { 0.0 };
        } else {
            // A calm stroke now and then, where there are no kicks.
            self.idle += dt * (0.26 + bass * 0.42 + rest * 0.18);
            if self.idle > 3.8 && self.pause <= 0.0 && tension < 0.35 {
                (self.idle, self.stroke, self.strength, self.pause) = (0.0, 0.0, 0.34 + bass * 0.18, 1.6);
                let (up, thrust) = (self.up(), 0.95 * self.strength);
                self.speed[0] += up[0] * thrust;
                self.speed[1] += up[1] * thrust + 0.15;
                self.speed[2] += up[2] * thrust * 0.3;
            }
        }
        self.snap *= (-dt / 0.042).exp();
        self.stroke += dt;

        // One stroke: it snaps shut on the beat, stays narrow while it shoots up, opens unhurried and a little too far,
        // and settles. How long that takes follows the tempo, so it is always open again before the next.
        const SHUT: f64 = 0.050;
        const HELD: f64 = 0.14;
        let opened = (self.period * 1.06).clamp(0.46, 1.02);
        let (s, a) = (self.stroke, self.strength);
        let (mut squeeze, mut curl) = if s < SHUT {
            let fast = (s / SHUT).powf(0.45);
            ((-0.30 + fast * 1.25) * a, (-0.34 + fast * 1.24) * a)
        } else if s < HELD {
            (0.94 * a, 0.88 * a)
        } else if s < opened {
            let p = (s - HELD) / (opened - HELD);
            ((0.94 - p * 1.24) * a, (0.88 - p * 1.24) * a)
        } else if s < opened + 0.55 {
            let left = 1.0 - smoothstep(0.0, 1.0, (s - opened) / 0.55);
            (-0.30 * left * a, -0.36 * left * a)
        } else {
            (0.0, 0.0)
        };
        let breath = smoothstep(0.06, 0.50, tension) * (1.0 - smoothstep(0.05, 0.35, drop));
        squeeze += (0.84 + 0.05 * (time * 2.9).sin() - squeeze) * breath;
        curl += (0.84 - curl) * breath;
        if self.burst > 0.05 {
            let flare = ((self.since / 0.14).min(1.0) * FRAC_PI_2).sin() * self.burst;
            squeeze -= flare * 0.52;
            curl -= flare * 0.58;
        }
        glide(&mut self.squeeze, squeeze, dt, 1.0 / 80.0, 1.0 / 7.8);
        self.squeeze = self.squeeze.clamp(-0.42, 0.95);
        glide(&mut self.curl, curl, dt, 1.0 / 58.0, 1.0 / 8.0);
        self.curl = self.curl.clamp(-0.52, 0.92);
        self.ripple += dt * (1.0 + self.squeeze.max(0.0) * 3.8 + self.snap * 9.5 + self.burst * 2.0) * (1.0 - tension * 0.65);

        // It wanders without repeating itself, sinks, and is pulled back.
        let kinds = self.kinds();
        let safe = if tall { 0.40 } else { (aspect * 0.70).min(1.25) };
        let aim = [
            ((travel * 0.28 + 0.6).sin() * 0.64 + (time * 0.097 + 2.1).sin() * 0.34) * safe + rest * 0.20,
            0.20 + (travel * 0.20 + 0.9).cos() * 0.20 + kinds[1] * -0.14 + rest * 0.12 - tension * 0.14,
            -0.16 + (travel * 0.15 + 1.4).sin() * 0.46 + kinds[1] * 0.26 + self.burst * 0.72 - tension * 0.34,
        ];
        let sinks = [0.0, 18.0 + tension * 0.35, 0.0];
        for i in 0..3 {
            self.speed[i] += ((aim[i] - self.at[i]) * [2.8, 5.8, 2.4][i] - sinks[i] - self.speed[i] * (10.2 + tension * 2.0)) * dt;
            self.at[i] += self.speed[i] * dt;
        }
        let edge = if tall { 0.46 } else { 1.35 };
        if self.at[0].abs() > edge {
            self.at[0] = self.at[0].signum() * edge;
            self.speed[0] *= -0.3;
        }
        self.at[1] = self.at[1].clamp(-0.34, 0.76);
        self.at[2] = self.at[2].clamp(-1.15, 0.95);
        for i in 0..3 {
            toward(&mut self.soft_speed[i], self.speed[i], quick(4.8));
        }
        toward(&mut self.soft_squeeze, self.squeeze, quick(8.5));
        toward(&mut self.soft_curl, self.curl, quick(8.5));

        let usual = kinds[0] * -0.32 + kinds[1] * -1.14 + kinds[2] * -0.18 + kinds[3] * -0.44;
        let forward = usual + (travel * 0.18 + 0.5).sin() * 0.18 - self.burst * 0.58 + tension * 0.18 - self.speed[1] * 0.08;
        let sideways = -self.speed[0] * 0.24 + (travel * 0.23 + 2.0).sin() * 0.32 + tension * (time * 23.0).sin() * 0.035;
        let round = travel * 0.20 + (time * 0.083).sin() * 0.58 + (time * 0.161 + 1.1).sin() * 0.28;
        toward(&mut self.lean[0], forward, quick(2.8));
        toward(&mut self.lean[1], sideways, quick(3.6));
        toward(&mut self.lean[2], round, quick(2.0));
        let size = if tall { 0.75 } else { 1.06 } * (1.0 + kinds[1] * 0.08 - kinds[2] * 0.04);
        toward(&mut self.size, size * (1.0 - tension * 0.12 + self.burst * 0.16), quick(2.4));

        if self.began {
            self.waited += dt;
            while self.waited >= APART {
                self.waited -= APART;
                self.head = (self.head + 1) % KEPT;
                self.keep(self.head);
            }
        }
    }
}

impl Scene for Medusa {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let dt = frame.dt.clamp(0.0, 0.05);
        if dt > 0.0 {
            self.swim(kit, dt);
        }
        if !self.began {
            (0..KEPT).for_each(|slot| self.keep(slot));
            self.began = true;
        }
        self.table.fill(&self.kept);
        let kinds = self.kinds();
        let select = |program| {
            kit.select(program)
                .texture("uHistTex", Some(self.table.texture), 0)
                .f("uHistHead", self.head as f64)
                .f("uHistFrac", self.waited / APART)
                .v3("uPos", self.at)
                .v3("uVel", self.speed)
                .v3("uRot", self.lean)
                .f("uScale", self.size)
                .f("uSqueeze", self.squeeze)
                .f("uCurl", self.curl)
                .f("uStrokePhase", self.ripple)
                .f("uTremble", (frame.tension * (0.45 + 0.55 * frame.hits.high)).min(1.0))
                .f("uDropBurst", self.burst)
                .f("uDropAge", self.since)
                .f("uKickSnap", self.snap)
                .v4("uChapW", kinds)
                .f("uFocusZ", self.at[2] + 0.35 + self.burst * 0.45)
                .f("uAspect", frame.width / frame.height.max(1.0))
                .f("uPortrait", if frame.width < frame.height { 1.0 } else { 0.0 });
        };
        kit.add();
        select(&self.ribbons);
        kit.strips(RIBBON * 2, RIBBONS);
        select(&self.grains);
        kit.points(GRAINS);
    }
}
