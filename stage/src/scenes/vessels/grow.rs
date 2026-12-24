//! Grows the vessels once, out of a fixed seed, so they are the same every time.

use super::turn;
use crate::gl::{Gl, Mesh};
use crate::math::{add, blend, cross, length, mix, normal, sub, times, V3};
use std::f64::consts::PI;

pub const SMALL: usize = 12;

/// One of the small hearts in the web.
pub struct Small {
    pub at: V3,
    pub size: f64,
    pub yaw: f64,
    pub phase: f64,
    pub band: f64,
}

/// Chance that is always the same.
struct Chance(u32);

impl Chance {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let s = self.0;
        let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
    /// As far below nothing as above it.
    fn around(&mut self, wide: f64) -> f64 {
        (self.next() - 0.5) * wide
    }
}

pub fn small_hearts() -> [Small; SMALL] {
    let mut chance = Chance(0x91_e4a7);
    let places = [
        [-1.55, 0.58, -0.55, 0.34],
        [-0.92, -0.18, 0.85, 0.39],
        [-0.38, 0.68, -0.12, 0.32],
        [0.28, -0.34, 1.05, 0.42],
        [0.86, 0.42, -0.42, 0.36],
        [1.48, -0.08, 0.18, 0.35],
        [-1.18, -0.78, -0.68, 0.30],
        [-0.22, -0.82, -0.25, 0.33],
        [0.64, -0.86, -0.72, 0.29],
        [1.26, 0.82, -1.05, 0.28],
        [-0.62, 0.14, -1.22, 0.31],
        [0.34, 0.18, -0.95, 0.33],
    ];
    std::array::from_fn(|i| {
        let [x, y, z, size] = places[i];
        let part = i as f64 / SMALL as f64;
        Small {
            at: [x + chance.around(0.12), y + chance.around(0.12), z + chance.around(0.15)],
            size,
            yaw: chance.around(1.45),
            phase: part,
            band: part + 0.5 / SMALL as f64,
        }
    })
}

/// Two directions across this one.
fn across(way: V3) -> (V3, V3) {
    let up = if way[1].abs() < 0.88 { [0.0, 1.0, 0.0] } else { [1.0, 0.0, 0.0] };
    let right = normal(cross(way, up));
    (right, normal(cross(right, way)))
}

/// A smooth line through all of these, from 0 to 1.
fn along(points: &[V3], t: f64) -> V3 {
    let last = points.len() - 1;
    let f = (t * last as f64).clamp(0.0, last as f64 - 1e-5);
    let i = f.floor() as usize;
    let u = f - i as f64;
    let [a, b, c, d] = [points[i.saturating_sub(1)], points[i], points[(i + 1).min(last)], points[(i + 2).min(last)]];
    std::array::from_fn(|k| {
        0.5 * (2.0 * b[k] + (c[k] - a[k]) * u + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * u * u + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * u * u * u)
    })
}

/// One finished vessel. `mode` is the part of the song it belongs to, `start` and `end` how far the blood has come.
struct Branch {
    points: Vec<V3>,
    radii: Vec<f64>,
    start: f64,
    end: f64,
    band: f64,
    mode: u8,
    age: u8,
    seed: f64,
}

/// A vessel that is still to grow.
#[derive(Clone)]
struct Root {
    from: V3,
    way: V3,
    long: f64,
    thick: f64,
    thin: f64,
    start: f64,
    age: u8,
    oldest: u8,
    band: f64,
    mode: u8,
    spread: f64,
    pull: f64,
    curl: f64,
    /// The point before the fork, so a branch leaves its parent without a kink.
    behind: Option<V3>,
    lean: V3,
}

impl Default for Root {
    fn default() -> Self {
        Self {
            from: [0.0; 3],
            way: [0.0, 1.0, 0.0],
            long: 1.0,
            thick: 0.02,
            thin: 0.003,
            start: 0.0,
            age: 0,
            oldest: 2,
            band: 0.0,
            mode: 0,
            spread: 0.6,
            pull: 0.0,
            curl: 0.38,
            behind: None,
            lean: [0.0; 3],
        }
    }
}

struct Garden {
    chance: Chance,
    branches: Vec<Branch>,
}

impl Garden {
    /// Follows a line in so many steps. Gives back how far the blood has come at its end.
    fn thread(&mut self, line: &[V3], steps: usize, start: f64, mut radius: impl FnMut(&mut Chance, f64) -> f64, about: (f64, u8, u8)) -> f64 {
        let (mut points, mut radii, mut end) = (Vec::with_capacity(steps + 1), Vec::with_capacity(steps + 1), start);
        for s in 0..=steps {
            let t = s as f64 / steps as f64;
            let point = along(line, t);
            if let Some(last) = points.last() {
                end += length(sub(point, *last));
            }
            points.push(point);
            radii.push(radius(&mut self.chance, t));
        }
        let (band, mode, age) = about;
        self.branches.push(Branch { points, radii, start, end, band, mode, age, seed: self.chance.next() });
        end
    }

    fn grow(&mut self, root: &Root) {
        let Root { from, long, thick, thin, start, age, oldest, band, mode, spread, pull, curl, behind, lean, .. } = *root;
        let bends = if age == 0 { 6 } else { 4 };
        let mut line: Vec<V3> = behind.into_iter().chain([from]).collect();
        let (mut at, mut way) = (from, normal(root.way));
        let step = long / f64::from(bends - 1);
        let (right, ahead) = across(way);
        let phase = turn(self.chance.next());
        let mut side = || if self.chance.next() < 0.5 { -1.0 } else { 1.0 };
        let (one, other) = (side(), side());
        for i in 1..bends {
            let f = f64::from(i) / f64::from(bends - 1);
            let a = (f * PI * 1.45 + phase).sin() * curl * (0.65 + f64::from(age) * 0.16) * one;
            let b = (f * PI * 1.15 + phase * 0.7).cos() * curl * 0.72 * other;
            let bent = add(way, add(times(right, a), times(ahead, b)));
            way = normal(add(bent, add(times(lean, 0.25), [0.0, pull * f, 0.0])));
            at = add(at, times(way, step));
            line.push(at);
        }
        let steps = [24, 16, 12, 8][usize::from(age.min(3))];
        let end = self.thread(&line, steps, start, |_, t| thick * (thin / thick.max(1e-4)).powf(t.powf(0.85)), (band.clamp(0.01, 0.99), mode, age));
        if age >= oldest || long < 0.12 {
            return;
        }

        let parent = self.branches.len() - 1;
        let mut next = || self.chance.next();
        let kids = match age {
            0 => 3,
            1 => {
                if next() < 0.72 {
                    2
                } else {
                    3
                }
            }
            _ => {
                if next() < 0.65 {
                    2
                } else {
                    1
                }
            }
        };
        let around = turn(next());
        for k in 0..kids {
            let mut next = || self.chance.next();
            // Usually one of them goes on where its parent stops.
            let on = k == 0 && next() < 0.78;
            let fork = if on { 0.94 } else { 0.28 + next() * 0.56 };
            let i = ((fork * steps as f64).round() as usize).clamp(2, steps - 1);
            let (from, back, front, radius) = {
                let Branch { points, radii, .. } = &self.branches[parent];
                (points[i], points[i - 1], points[(i + 1).min(steps)], radii[i])
            };
            let straight = normal(sub(front, back));
            let (right, ahead) = across(straight);
            let a = around + f64::from(k) * (2.05 + next() * 0.9);
            let side = normal(add(times(right, a.cos()), times(ahead, a.sin())));
            let tilt = if on { 0.18 + next() * 0.26 } else { spread * (0.55 + next() * 0.55) };
            let way = normal(add(times(straight, tilt.cos()), times(side, tilt.sin())));
            let thick = radius * if on { 0.80 } else { 0.50 + next() * 0.20 };
            let thin = thick * if age + 1 >= oldest { 0.12 } else { 0.45 + next() * 0.2 };
            let long = long * if on { 0.84 + next() * 0.24 } else { 0.58 + next() * 0.30 };
            let band = band + if on { 0.04 } else { 0.10 + (next() - 0.35) * 0.18 };
            self.grow(&Root {
                from,
                way,
                long,
                thick,
                thin,
                start: start + (end - start) * (i as f64 / steps as f64),
                age: age + 1,
                oldest,
                band: band.clamp(0.02, 0.98),
                mode,
                spread: spread * 1.06,
                pull: pull * if on { 0.8 } else { 1.08 },
                curl: curl * 1.12,
                behind: Some(back),
                lean: add(times(side, 0.22), times(lean, 0.35)),
            });
        }
    }

    /// The great vessels, and a crown of roots into the black behind.
    fn giant(&mut self) {
        #[rustfmt::skip]
        let great = [
            // What rises from the arch, and what goes down behind it.
            ([0.06, 0.87, -0.05], [0.34, 0.90, 0.22], 1.65, 0.056, 0.04, 0.10),
            ([-0.08, 0.92, -0.10], [-0.14, 0.95, 0.16], 1.80, 0.048, 0.12, 0.08),
            ([-0.26, 0.86, -0.15], [-0.74, 0.62, -0.22], 1.90, 0.052, 0.20, -0.08),
            ([-0.27, 0.34, -0.34], [-0.22, -0.94, -0.26], 2.30, 0.072, 0.02, -0.22),
            // What comes back to it from above and below.
            ([-0.46, 0.70, -0.04], [-0.52, 0.80, 0.20], 1.85, 0.060, 0.68, 0.06),
            ([-0.44, -0.24, -0.26], [-0.58, -0.76, -0.18], 2.00, 0.054, 0.78, -0.18),
            // To the lungs and back.
            ([0.38, 0.54, 0.02], [0.92, 0.26, -0.22], 2.15, 0.054, 0.54, -0.12),
            ([-0.24, 0.54, 0.16], [-0.88, 0.24, 0.32], 2.00, 0.050, 0.84, -0.10),
            ([0.46, 0.22, -0.26], [0.88, -0.14, -0.44], 1.90, 0.042, 0.40, -0.14),
            ([0.42, -0.02, -0.30], [0.80, -0.48, -0.32], 1.80, 0.038, 0.32, -0.18),
            ([-0.40, 0.16, -0.30], [-0.86, -0.18, -0.46], 1.90, 0.040, 0.90, -0.16),
        ];
        for (from, way, long, thick, band, pull) in great {
            self.grow(&Root { from, way, long, thick, thin: thick * 0.20, start: 0.10, oldest: 3, band, spread: 0.70, pull, curl: 0.40, ..Root::default() });
        }
        for i in 0..16 {
            let part = f64::from(i) / 16.0;
            let a = turn(part) + self.chance.around(0.25);
            let rise = (self.chance.next() - 0.42) * 1.1;
            let way = normal([a.cos() * rise.cos(), rise.sin(), -0.22 - a.sin().abs() * 0.58]);
            let from = add([0.0, 0.02, -0.18], times(way, 0.36 + self.chance.next() * 0.14));
            let long = 1.45 + self.chance.next() * 0.90;
            let thick = 0.017 + self.chance.next() * 0.018;
            let start = 0.24 + self.chance.next() * 0.2;
            let band = (part + self.chance.next() * 0.08) % 1.0;
            let pull = -0.06 + self.chance.around(0.2);
            self.grow(&Root { from, way, long, thick, thin: 0.0022, start, age: 1, oldest: 3, band, spread: 0.72, pull, curl: 0.50, ..Root::default() });
        }
        // Out of focus, past the corners of the lens.
        for (from, way, thick, band) in [
            ([-1.85, -1.02, 1.38], [0.58, 0.56, -0.58], 0.056, 0.18),
            ([1.92, 0.96, 1.30], [-0.55, -0.54, -0.62], 0.048, 0.62),
            ([1.82, -1.10, 1.44], [-0.48, 0.62, -0.60], 0.042, 0.86),
        ] {
            self.grow(&Root { from, way, long: 1.45, thick, thin: 0.006, start: 0.65, age: 1, band, spread: 0.58, pull: 0.02, curl: 0.44, ..Root::default() });
        }
    }

    /// The strings that hold the valves, and veins on the walls around you.
    fn inside(&mut self) {
        for valve in 0..3 {
            for k in 0..12 {
                let f = f64::from(k) / 11.0 - 0.5;
                let a = turn(f64::from(valve) / 3.0) + 0.52 + f * 1.72 + self.chance.around(0.18);
                let r = 0.42 + f.abs() * 0.22 + self.chance.around(0.10);
                let tip = [a.cos() * r, 0.26 + a.sin() * r * 0.42, -0.56 + self.chance.around(0.24)];
                let b = a + self.chance.around(0.72);
                let r = 0.88 + self.chance.next() * 0.68;
                let base = [b.cos() * r, -0.78 + b.sin() * 0.28 + self.chance.around(0.24), 0.18 + self.chance.around(1.25)];
                let mut upper = blend(tip, base, 0.30);
                upper[0] += self.chance.around(0.18);
                upper[1] += self.chance.around(0.14);
                let mut lower = blend(tip, base, 0.68);
                lower[0] += self.chance.around(0.20);
                lower[1] -= 0.06;
                let band = 0.20 + f64::from(valve * 12 + k) / 36.0 * 0.68;
                let radius = |_: &mut Chance, t: f64| 0.0055 + 0.0095 * t.powf(1.55) + 0.003 * (1.0 - t).powi(3);
                self.thread(&[tip, upper, lower, base], 14, 0.10, radius, (band, 1, 0));
            }
        }
        for i in 0..20 {
            let part = f64::from(i) / 20.0;
            let a = turn(part) + self.chance.around(0.24);
            let z = 1.05 + self.chance.next() * 0.90;
            let way = normal([-a.cos() * 0.28 + self.chance.around(0.36), -a.sin() * 0.24 + self.chance.around(0.36), -1.0]);
            let long = 1.95 + self.chance.next() * 0.8;
            let thick = 0.018 + self.chance.next() * 0.014;
            let start = 0.2 + self.chance.next() * 0.3;
            let band = (part + self.chance.next() * 0.1) % 1.0;
            let from = [a.cos() * 1.15, a.sin() * 0.86, z];
            self.grow(&Root { from, way, long, thick, start, age: 1, band, mode: 1, spread: 0.58, curl: 0.36, ..Root::default() });
        }
    }

    /// Two thick roots across the top, and the web that the small hearts hang in.
    fn web(&mut self, small: &[Small; SMALL]) {
        let beams: [[V3; 6]; 2] = [
            [[-5.4, 2.35, -0.5], [-2.8, 1.68, -0.1], [-1.3, 1.18, -0.35], [-0.1, 1.34, -0.55], [1.4, 1.72, -0.70], [4.8, 2.45, -0.3]],
            [[5.5, 1.92, 0.2], [2.8, 1.32, -0.1], [1.2, 0.96, -0.22], [-0.2, 1.24, 0.25], [-1.7, 1.58, -0.55], [-5.2, 2.15, -0.9]],
        ];
        for (beam, band) in beams.iter().zip([0.08, 0.72]) {
            self.thread(beam, 32, 0.02, |_, t| 0.082 - 0.030 * (t * PI).sin(), (band, 2, 0));
        }
        for (i, one) in small.iter().enumerate() {
            let [x, y, z] = one.at;
            let hook = along(&beams[i % 2], 0.24 + i as f64 / SMALL as f64 * 0.54);
            let top = [x, y + one.size * 0.68, z];
            let mut upper = blend(hook, top, 0.36);
            upper[0] += self.chance.around(0.42);
            upper[2] += self.chance.around(0.34);
            let mut lower = blend(hook, top, 0.72);
            lower[0] += self.chance.around(0.32);
            let radius = |_: &mut Chance, t: f64| 0.040 * (1.0 - t * 0.38) + 0.016 * t.powi(4);
            let end = self.thread(&[hook, upper, lower, top], 16, 0.08, radius, (one.band, 2, 0));

            let way = [self.chance.around(0.42), -1.0, self.chance.around(0.38)];
            let long = 0.65 + self.chance.next() * 0.85;
            self.grow(&Root {
                from: [x, y - one.size * 0.68, z],
                way,
                long,
                thick: 0.022 * (one.size / 0.34),
                thin: 0.0028,
                start: end + 0.12,
                age: 1,
                band: (one.band + 0.06) % 1.0,
                mode: 2,
                spread: 0.68,
                pull: -0.34,
                curl: 0.45,
                ..Root::default()
            });
            for off in [1, 4] {
                let other = &small[(i + off) % SMALL];
                let from = [x, y + one.size * 0.22, z];
                let to = [other.at[0], other.at[1] + other.size * 0.18, other.at[2]];
                let sag = 0.18 + length(sub(to, from)) * 0.26;
                let mut middle = blend(from, to, 0.5);
                middle[1] -= sag;
                middle[2] += self.chance.around(0.28);
                let mut first = blend(from, middle, 0.55);
                first[1] -= sag * 0.16;
                let mut second = blend(middle, to, 0.45);
                second[1] -= sag * 0.16;
                let radius = |_: &mut Chance, t: f64| 0.015 + 0.009 * (t - 0.5).abs() * 2.0;
                self.thread(&[from, first, second, to], 14, 0.18, radius, ((one.band + other.band) * 0.5, 2, 1));
            }
        }
    }

    /// Vessels wound round the heart, and huge ones that claw at the edges of the screen.
    fn overgrown(&mut self) {
        for i in 0..20u32 {
            let part = f64::from(i) / 20.0;
            let way = if i % 2 == 0 { 1.0 } else { -1.0 };
            let line: Vec<V3> = (0..=6)
                .map(|k| {
                    let f = f64::from(k) / 6.0;
                    let a = turn(part) + f * way * (1.85 + f64::from(i % 3) * 0.45);
                    let y = -0.88 + f * 1.65 + (turn(f) + f64::from(i)).sin() * 0.14;
                    let r = 0.72 - 0.14 * y * y + 0.05 + f * 0.16;
                    [a.cos() * r, y, a.sin() * r * 0.90]
                })
                .collect();
            // The blood starts at different places in them, though they all say the same.
            let late = self.chance.next() * 0.12;
            let radius = |chance: &mut Chance, t: f64| (0.036 + 0.026 * (t * PI).sin()) * (0.75 + 0.5 * chance.next());
            let end = self.thread(&line, 22, 0.08, radius, (part, 3, 0)) + late;
            let Some(last) = self.branches.last_mut() else { return };
            last.end = end;
            let k = 6 + i as usize % 9;
            let (from, thick) = (last.points[k], last.radii[k] * 0.78);
            let long = 1.6 + self.chance.next() * 0.65;
            self.grow(&Root {
                from,
                way: normal([from[0], from[1] * 0.65, from[2] + 0.35]),
                long,
                thick,
                thin: 0.010,
                start: end * 0.5,
                age: 1,
                band: (part + 0.12) % 1.0,
                mode: 3,
                spread: 0.58,
                ..Root::default()
            });
        }
        for (from, way, thick, band) in [
            ([-1.78, 0.94, 1.38], [0.85, -0.34, -0.45], 0.095, 0.06),
            ([-1.85, -0.46, 1.40], [0.88, 0.30, -0.40], 0.088, 0.18),
            ([-1.14, -1.20, 1.38], [0.42, 0.85, -0.32], 0.092, 0.32),
            ([1.80, 0.82, 1.36], [-0.84, -0.32, -0.44], 0.094, 0.48),
            ([1.86, -0.58, 1.40], [-0.86, 0.32, -0.38], 0.086, 0.64),
            ([1.06, 1.20, 1.38], [-0.36, -0.86, -0.35], 0.084, 0.78),
            ([-0.62, 1.22, 1.42], [0.24, -0.88, -0.40], 0.080, 0.88),
            ([0.58, -1.20, 1.40], [-0.20, 0.88, -0.42], 0.082, 0.94),
        ] {
            self.grow(&Root { from, way, long: 1.68, thick, thin: 0.018, start: 0.45, band, mode: 3, spread: 0.54, curl: 0.44, ..Root::default() });
        }
    }
}

pub fn vessels(gl: &Gl, small: &[Small; SMALL]) -> Mesh {
    let mut garden = Garden { chance: Chance(0x4c_91b3), branches: vec![] };
    garden.giant();
    garden.inside();
    garden.web(small);
    garden.overgrown();
    let mut branches = garden.branches;
    // The thick ones first, so the fine ones lie on top.
    branches.sort_by_key(|branch| branch.age);

    let [mut at, mut before, mut after, mut about, mut more] = [const { Vec::<f32>::new() }; 5];
    let mut corners = vec![];
    for b in &branches {
        let last = b.points.len() - 1;
        for (s, point) in b.points.iter().enumerate() {
            let t = s as f64 / last as f64;
            // Past its ends a vessel goes on straight.
            let from = if s > 0 { b.points[s - 1] } else { add(*point, sub(*point, b.points[1])) };
            let to = if s < last { b.points[s + 1] } else { add(*point, sub(*point, b.points[last - 1])) };
            let first = (at.len() / 3) as u32;
            for side in [-1.0, 1.0] {
                at.extend(point.map(|value| value as f32));
                before.extend(from.map(|value| value as f32));
                after.extend(to.map(|value| value as f32));
                about.extend([side, b.radii[s], mix(b.start, b.end, t), b.band].map(|value| value as f32));
                more.extend([t, f64::from(b.mode), f64::from(b.age), b.seed].map(|value| value as f32));
            }
            if s < last {
                corners.extend([first, first + 1, first + 2, first + 1, first + 3, first + 2]);
            }
        }
    }
    Mesh::new(gl, &[(3, &at), (3, &before), (3, &after), (4, &about), (4, &more)], &corners)
}
