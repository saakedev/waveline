//! Crawl: a giant centipede of dark, glossy plates crawls over the inside of the glass and through the dark behind it.
//! Each segment owns one note: its legs clench and its plate lifts when that note plays. In a build-up it coils up tight
//! in the middle and goes still but for the feelers. On the drop it slams onto the lens, belly first, then lets go into
//! three, then into a swarm of small ones until the next part. While nothing plays, one feeler searches at the right.

use crate::frame::ease;
use crate::gl::{Program, Table};
use crate::math::{glide, luck, toward, wrap, V2, V3};
use crate::{Kit, Scene};
use std::f64::consts::{PI, TAU};

const ALL: usize = 16;
const SEGMENTS: usize = 40;
/// Two rows of the table for each: where its segments are, and what they do.
const WIDE: usize = 64;
/// A segment is a shadow, a fold, two legs of three parts, and a plate.
const BODIES: i32 = (ALL * SEGMENTS * 9) as i32;
/// Head, fangs, tail and feelers of each, and the one feeler that searches while nothing plays.
const ENDS: i32 = (ALL * 46 + 26) as i32;

#[derive(Clone, Copy, PartialEq)]
enum Role {
    Hero,
    Twin,
    Three,
    Swarm,
}

/// What a drop leaves behind.
#[derive(Clone, Copy, PartialEq)]
enum After {
    Nothing,
    OnTheLens,
    Three,
    Swarm,
}

struct Centipede {
    role: Role,
    there: f64,
    count: usize,
    at: [V3; SEGMENTS],
    turned: [f64; SEGMENTS],
    long: f64,
    size: f64,
    heading: f64,
    legs: f64,
    seed: f64,
    aim: V3,
    until: f64,
    side: usize,
    striding: f64,
}

struct Chance(f64);

impl Chance {
    fn next(&mut self) -> f64 {
        self.0 += 1.0;
        luck(self.0 - 1.0)
    }
}

/// Half of what the lens sees, each way.
type Half = V2;

impl Centipede {
    fn new(i: usize, role: Role, count: usize, size: f64, chance: &mut Chance) -> Self {
        let long = 0.082 * size;
        // The first one begins partway in, so there is something to see at once.
        let hero = role == Role::Hero;
        let from = if hero { [-0.44, 0.24] } else { [(chance.next() - 0.5) * 3.4, (chance.next() - 0.5) * 2.1] };
        let heading = if hero { -0.14 } else { chance.next() * TAU };
        let at = std::array::from_fn(|s| {
            let back = long * s as f64;
            [from[0] - heading.cos() * back, from[1] - heading.sin() * back, if hero { 0.04 } else { 0.12 + chance.next() * 0.55 }]
        });
        Self {
            role,
            there: if hero { 1.0 } else { 0.0 },
            count,
            at,
            turned: [heading; SEGMENTS],
            long,
            size,
            heading,
            legs: chance.next() * TAU,
            seed: i as f64 * 1.618 + chance.next(),
            aim: [0.35, -0.05, 0.03],
            until: 2.2,
            side: (chance.next() * 4.0) as usize,
            striding: 1.0,
        }
    }

    /// Puts all of it on one line, heading from here to there.
    fn lay(&mut self, from: V2, to: V3) {
        self.aim = to;
        self.heading = (to[1] - from[1]).atan2(to[0] - from[0]);
        self.turned = [self.heading; SEGMENTS];
        for (s, at) in self.at.iter_mut().enumerate() {
            let back = self.long * s as f64;
            *at = [from[0] - self.heading.cos() * back, from[1] - self.heading.sin() * back, to[2]];
        }
    }

    /// Lets it come in again from an edge.
    fn enter(&mut self, [w, h]: Half, vary: bool, time: f64, chance: &mut Chance) {
        let edge = (chance.next() * 4.0) as usize;
        if vary {
            self.size = 0.98 + chance.next() * 0.92;
            self.long = 0.082 * self.size;
        }
        let x = match edge {
            0 => -w * 1.52,
            1 => w * 1.52,
            _ => (chance.next() - 0.5) * w * 1.75,
        };
        let y = match edge {
            2 => h * 1.52,
            3 => -h * 1.52,
            _ => (chance.next() - 0.5) * h * 1.75,
        };
        let to = [(chance.next() - 0.5) * w * 1.3, (chance.next() - 0.5) * h * 1.3];
        let near = chance.next();
        let z = match self.role {
            Role::Swarm if near < 0.42 => 0.38 + chance.next() * 0.45,
            Role::Swarm => 0.05 + chance.next() * 0.12,
            Role::Hero if near < 0.32 => -0.06,
            Role::Hero => 0.05,
            _ => 0.04 + near * 0.22,
        };
        self.until = time + 2.2 + chance.next() * 2.2;
        self.lay([x, y], [to[0], to[1], z]);
    }

    /// Where it goes next.
    fn choose(&mut self, [w, h]: Half, mode: i64, coil: f64, time: f64, chance: &mut Chance) {
        let (a, b, c) = (chance.next(), chance.next(), chance.next());
        let deep = if c < 0.25 {
            0.52 + a * 0.48
        } else if c < 0.42 {
            -0.09
        } else {
            0.03 + b * 0.14
        };
        if self.role != Role::Hero {
            let wide = match self.role {
                Role::Swarm => 1.55,
                Role::Three => 1.25,
                _ => 0.92,
            };
            let swarm = self.role == Role::Swarm;
            let z = match (swarm, c < 0.4) {
                (true, true) => 0.35 + a * 0.5,
                (true, false) => 0.04 + b * 0.16,
                _ => deep,
            };
            self.aim = [(a - 0.5) * w * 2.0 * wide, (b - 0.5) * h * 1.9 * wide, z];
            self.until = time + if swarm { 1.6 + b * 2.2 } else { 2.1 + a * 2.6 };
        } else if mode == 1 {
            // Round the edges of the glass.
            self.side = (self.side + if a > 0.35 { 1 } else { 2 }) % 4;
            self.aim = match self.side {
                _ if c > 0.74 => [(a - 0.5) * w * 1.4, (b - 0.5) * h * 1.4, 0.0],
                0 => [-w * 0.96, (b - 0.5) * h * 1.65, -0.06],
                1 => [w * 0.96, (b - 0.5) * h * 1.65, -0.05],
                2 => [(a - 0.5) * w * 1.6, h * 0.94, -0.04],
                _ => [(a - 0.5) * w * 1.6, -h * 0.94, -0.05],
            };
            self.until = time + 3.0 + b * 2.8;
        } else if c > 0.86 && coil < 0.15 {
            // Off into the dark behind the glass.
            let (x, y) = match (a * 4.0) as usize {
                0 => (-w * 1.06, (b - 0.5) * h * 1.8),
                1 => (w * 1.06, (b - 0.5) * h * 1.8),
                2 => ((b - 0.5) * w * 1.8, h * 1.06),
                _ => ((b - 0.5) * w * 1.8, -h * 1.06),
            };
            self.aim = [x, y, 0.45 + a * 0.42];
            self.until = time + 1.4 + b * 0.8;
        } else {
            // Right across, to the other half.
            let side = if self.at[0][0] < 0.0 { 1.0 } else { -1.0 };
            self.aim = [side * (0.35 + a * 0.65) * w, (b - 0.5) * h * 1.1, deep];
            self.until = time + 2.4 + a * 2.2;
        }
    }

    fn face_the_one_before(&mut self, s: usize) {
        let ([ax, ay, _], [bx, by, _]) = (self.at[s - 1], self.at[s]);
        self.turned[s] = (ay - by).atan2(ax - bx);
    }

    /// Winds itself up in the middle, and holds still.
    fn coil(&mut self, tight: f64, tall: bool, dt: f64) {
        let part = 1.0 - (-dt * (3.6 + tight * 4.2)).exp();
        let wide = if tall { 0.44 } else { 0.58 } * (1.0 - tight * 0.34);
        for s in 0..self.count {
            let u = s as f64 / (self.count - 1) as f64;
            let r = 0.16 + u * wide;
            let a = -0.35 + u * (PI * (2.6 + tight * 1.9));
            for (now, aim) in self.at[s].iter_mut().zip([a.cos() * r, a.sin() * r, (u * 0.26 - 0.08) * tight]) {
                toward(now, aim, part);
            }
            if s == 0 {
                self.heading = a - 1.12;
                self.turned[0] = self.heading;
            } else {
                self.face_the_one_before(s);
            }
        }
        self.legs += dt * 0.06 * (1.0 - tight * 0.9);
    }

    /// The head goes where it wants, and every segment follows the one before it.
    fn walk(&mut self, heading: f64, step: f64, turn: f64, dt: f64, travelled: f64) {
        self.heading += (wrap(heading - self.heading) * (dt * 4.2).min(1.0)).clamp(-turn, turn);
        self.at[0][0] += self.heading.cos() * step;
        self.at[0][1] += self.heading.sin() * step;
        toward(&mut self.at[0][2], self.aim[2], 1.0 - (-dt * 1.15).exp());
        self.turned[0] = self.heading;
        for s in 1..self.count {
            let ([ax, ay, az], [bx, by, bz]) = (self.at[s - 1], self.at[s]);
            let (vx, vy) = (ax - bx, ay - by);
            let far = vx.hypot(vy).max(0.0001);
            let (vx, vy) = (vx / far, vy / far);
            let wave = (self.legs * 0.62 - s as f64 * 0.36).sin() * 0.0042 * self.size * self.striding;
            self.at[s] = [ax - vx * self.long - vy * wave, ay - vy * self.long + vx * wave, bz + (az - bz) * (dt * 5.2 + 0.16).min(1.0)];
            self.face_the_one_before(s);
        }
        self.legs += step * if self.role == Role::Swarm { 19.0 } else { 13.8 } + travelled * 4.8;
    }

    /// Writes itself into the table.
    fn write(&self, i: usize, table: &mut [f32]) {
        for s in 0..SEGMENTS {
            let k = s.min(self.count - 1);
            let mut bend = 0.0;
            if k > 0 {
                bend = (wrap(self.turned[k - 1] - self.turned[k]) * 3.0).clamp(-1.0, 1.0);
            }
            let [x, y, z] = self.at[k];
            let band = 0.04 + k as f64 / (self.count - 1).max(1) as f64 * 0.9;
            let rows = [[x, y, z, self.turned[k]], [0.075 * self.size, band, self.legs - k as f64 * 0.52, bend]];
            for (row, values) in rows.iter().enumerate() {
                let from = ((i * 2 + row) * WIDE + s) * 4;
                table[from..from + 4].copy_from_slice(&values.map(|value| value as f32));
            }
        }
    }
}

struct Crawl {
    picture: Program,
    belly: Program,
    table: Table,
    values: Vec<f32>,
    chance: Chance,
    all: Vec<Centipede>,
    after: After,
    since: f64,
    was: f64,
    part: i64,
    on_lens: f64,
    resting: f64,
    coil: f64,
    travel: f64,
    scrabble: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let mut chance = Chance(1.0);
    let some = [(Role::Hero, 34, 1.38), (Role::Twin, 28, 1.05), (Role::Three, 24, 0.84), (Role::Three, 22, 0.78), (Role::Three, 20, 0.74)];
    let small = (0..ALL - some.len()).map(|k| (Role::Swarm, 14 + k % 5, 0.30 + (k % 4) as f64 * 0.075));
    let all = some.into_iter().chain(small).enumerate().map(|(i, (role, count, size))| Centipede::new(i, role, count, size, &mut chance)).collect();
    Box::new(Crawl {
        picture: Program::new(&kit.gl, Some(shader!("crawl.0.vert")), shader!("crawl.0.frag")),
        belly: Program::new(&kit.gl, None, shader!("crawl.1.frag")),
        table: Table::new(&kit.gl, WIDE as i32, ALL as i32 * 2),
        values: vec![0.0; WIDE * ALL * 2 * 4],
        chance,
        all,
        after: After::Nothing,
        since: 99.0,
        was: 0.0,
        part: 0,
        on_lens: 0.0,
        resting: 0.0,
        coil: 0.0,
        travel: 0.0,
        scrabble: 0.0,
    })
}

impl Scene for Crawl {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, time, travel, tension, drop) = (frame.dt, frame.time, frame.travel, frame.tension, frame.drop);
        let (kick, energy, rest, chapters) = (frame.kick, frame.energy, frame.rest, frame.chapters);
        let ease = |seconds: f64| ease(dt, seconds);
        let tall = frame.width < frame.height;
        let h = if tall { 1.18 } else { 1.0 };
        let w = h * frame.width / frame.height.max(1.0);
        let travelled = (travel - self.travel).clamp(0.0, 0.4);
        self.travel = travel;
        if chapters != self.part {
            self.part = chapters;
            if drop < 0.3 {
                self.after = After::Nothing;
            }
        }
        let mode = chapters.rem_euclid(4);

        if drop > self.was + 0.25 {
            (self.after, self.since) = (After::OnTheLens, 0.0);
            // The three that come after it cross the screen on different lines.
            let lines = [
                ([-w * 1.08, h * 0.42], [w * 0.55, -h * 0.25, 0.03]),
                ([w * 1.08, -h * 0.28], [-w * 0.48, h * 0.32, 0.08]),
                ([-w * 0.22, h * 1.12], [w * 0.32, -h * 0.48, 0.16]),
            ];
            for (k, (one, (from, to))) in self.all[2..5].iter_mut().zip(lines).enumerate() {
                one.lay(from, to);
                one.until = time + 2.8 + k as f64 * 0.5;
            }
            for one in &mut self.all[5..] {
                one.enter([w, h], false, time, &mut self.chance);
            }
        }
        self.was = drop;
        self.since += dt;
        if self.after == After::OnTheLens && self.since > 2.4 {
            self.after = After::Three;
            self.all[0].there = 0.0;
        } else if self.after == After::Three && self.since > 5.4 {
            self.after = After::Swarm;
        }
        let after = self.after;

        let on_lens = if after == After::OnTheLens && rest < 0.5 { 1.0 } else { 0.0 };
        glide(&mut self.on_lens, on_lens, dt, 0.06, 0.36);
        toward(&mut self.resting, if rest > 0.5 { 1.0 } else { 0.0 }, ease(1.0));
        // It begins to coil early in the build-up, tightens steadily, and is dead still by the end of it.
        let coil = if after == After::Nothing && rest < 0.5 { ((tension - 0.04) / 0.72).max(0.0) } else { 0.0 };
        glide(&mut self.coil, coil, dt, 0.55, 0.85);
        let (coil, resting) = (self.coil, self.resting);

        for one in &mut self.all {
            let there = resting <= 0.45
                && match after {
                    After::OnTheLens => false,
                    After::Three => one.role == Role::Three,
                    After::Swarm => matches!(one.role, Role::Swarm | Role::Three),
                    After::Nothing => one.role == Role::Hero || (mode == 2 && one.role == Role::Twin),
                };
            let there = if there { 1.0 } else { 0.0 };
            let seconds = if there > one.there {
                0.22
            } else if after == After::OnTheLens {
                0.08
            } else {
                0.65
            };
            toward(&mut one.there, there, ease(seconds));
        }
        self.scrabble += dt * (2.8 + energy * 5.0 + kick * 8.0);

        let mut striding = [0.0; ALL];
        for (i, one) in self.all.iter_mut().enumerate() {
            if one.there < 0.01 || dt <= 0.0 {
                continue;
            }
            let hero = one.role == Role::Hero;
            let coiling = hero && coil > 0.04 && after == After::Nothing;
            let moving = (1.0 - coil.min(1.0)).powf(1.8) * (1.0 - resting * 0.95);
            let usual = match one.role {
                Role::Swarm => 0.96,
                Role::Three => 0.72,
                _ => 0.50,
            };
            let speed = (usual + energy * 0.76 + kick * 0.55) * moving;
            one.striding = moving.max(0.03);
            striding[i] = one.striding;

            let [x, y, _] = one.at[0];
            if hero && x.hypot(y) > w.max(h) * 2.15 && !coiling {
                one.enter([w, h], true, time, &mut self.chance);
            } else if time > one.until || (one.aim[0] - x).hypot(one.aim[1] - y) < 0.18 {
                one.choose([w, h], mode, coil, time, &mut self.chance);
            }

            if coiling && coil > 0.08 {
                one.coil(((coil - 0.08) / 0.72).min(1.0), tall, dt);
            } else {
                let [x, y, _] = one.at[0];
                let mut to = [one.aim[0] - x, one.aim[1] - y];
                if mode == 3 && hero && after == After::Nothing {
                    to[0] += (travel * 0.55 + one.seed).sin() * 0.35;
                    to[1] = (travel * 0.32 + one.seed * 2.0).sin() * h * 0.75 - y;
                }
                // Near the edge it turns back sooner, so the head is hardly ever out of sight.
                if hero && (x.abs() > w * 0.92 || y.abs() > h * 0.8) {
                    to = [-x, -y];
                }
                let weave = ((travel * 0.95 + one.seed * 7.1).sin() * 0.36 + (travel * 0.58 + one.seed * 3.3).sin() * 0.24) * (1.0 - coil * 0.85);
                let step = (dt * speed * 0.42).max(travelled * speed * 1.25);
                let turn = if one.role == Role::Swarm { 3.8 } else { 2.5 } * dt * (0.65 + energy * 0.85);
                one.walk(to[1].atan2(to[0]) + weave, step, turn, dt, travelled);
            }
            one.write(i, &mut self.values);
        }
        self.table.fill(&self.values);

        let lamps = [
            (time * 0.21).sin() * w * 0.92,
            (time * 0.16).cos() * h * 0.72 + 0.18,
            -(time * 0.13 + 1.9).sin() * w * 1.1,
            -(time * 0.19 + 0.7).cos() * h * 0.85,
        ];
        kit.over();
        if self.on_lens < 0.98 {
            let of = |part: fn(&Centipede) -> f64| self.all.iter().map(part).collect::<Vec<f64>>();
            let set = kit.select(&self.picture);
            set.texture("spine", Some(self.table.texture), 0)
                .v2("viewSize", [w, h])
                .v4("lamps", lamps)
                .list1("segCount", &of(|one| one.count as f64))
                .list1("pedAlive", &of(|one| one.there))
                .list1("pedScale", &of(|one| one.size))
                .list1("pedStriding", &striding)
                .f("tensionCoil", coil)
                .f("bellyMix", self.on_lens)
                .f("restMode", resting);
            set.f("drawMode", 0.0);
            kit.strips(4, BODIES);
            set.f("drawMode", 1.0);
            kit.strips(4, ENDS);
        }
        if self.on_lens > 0.01 {
            kit.select(&self.belly)
                .v2("viewSize", [w, h])
                .v4("lamps", lamps)
                .f("bellyMix", self.on_lens)
                .f("dropSlam", (1.0 - self.since / 0.52).max(0.0))
                .f("scrabble", self.scrabble)
                .v2("bellyJolt", [(time * 28.0).sin() * kick * 0.068, -kick * 0.085 + (time * 21.0).cos() * kick * 0.032]);
            kit.full();
        }
        kit.solid();
    }
}
