//! Carousel: you stand on the deck of a rotting merry-go-round at night, between its two rows of horses.
//! They glide past close enough to touch, on their poles, under a striped canopy full of bulbs that play the song.
//! Somebody sits on every one of them, the wrong way round, with their back to you. In the build-up the wheel
//! stops, and every horse and every rider turns its head to you, further than a neck can. On the drop the poles are
//! torn out and the same ring comes round at a gallop, past both sides of the lens, until the next part.
//! Parts: between the rows; lying on the deck while they leap over you; in front of the mirrors, where one more
//! horse stands than there is; hanging upside down while the ring runs backwards.

use crate::frame::ease;
use crate::gl::{Program, Target};
use crate::math::{add, blend, cross, mix, normal, scatter, sub, times, toward, wrap, V3, V4};
use crate::{Kit, Scene};
use glow::HasContext;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const HORSES: usize = 6;
/// Radians from one horse to the next (they alternate between the rows), and how far past the lens one goes before it
/// comes round again.
const STEP: f64 = 0.4;
const PAST: f64 = 0.5;
const SPAN: f64 = STEP * HORSES as f64;
const BANDS: [f64; HORSES] = [0.06, 0.84, 0.42, 0.95, 0.24, 0.62];
/// Lamps that stay where they are, so every horse goes from dark to lit to dark as it passes: one over the place where
/// they come closest, one low on the other side, two behind them for the edges. Place, note and brightness.
const LAMPS: [(V3, f64, f64); 4] =
    [([0.5, 0.95, 0.55], 0.06, 1.0), ([-0.95, -0.35, 0.8], 0.84, 0.6), ([1.5, 0.7, 2.3], 0.44, 1.25), ([-1.3, 1.1, 2.7], 0.96, 1.25)];

struct Horse {
    band: f64,
    gallop: f64,
    throw: f64,
    jaw: f64,
    turn: f64,
    twist: f64,
    /// Where on the ring, in radians; the lens stands at 0.
    at: f64,
    /// How far gone it is: bones, a longer body, more legs. New every time it comes round.
    gone: f64,
}

/// A horse as the picture wants it.
#[derive(Default)]
struct Posed {
    far: f64,
    place: V4,
    moves: V4,
    about: V4,
    grown: V4,
    extra: V4,
    rider: V4,
}

struct Carousel {
    ride: Program,
    /// The tent only depends on where you look, so it is painted flat first, all the way round: once sharp, once small
    /// and without the fine things for what is seen of it in the deck and in the coats, and once only its colours, for
    /// the light it throws back. The canopy turns, but what is on it stays where it is, so that is painted flat as well.
    cloth: Program,
    roof: Program,
    sharp: Option<(Target, Target)>,
    soft: Target,
    light: Target,
    horses: [Horse; HORSES],
    canopy: f64,
    wheel: f64,
    speed: f64,
    part: i64,
    mode: i64,
    was: f64,
    loose: f64,
    free: bool,
    fury: f64,
    shade: f64,
    wound: f64,
    stare: f64,
    bulbs: f64,
    riders: f64,
    quiet: f64,
    heard_for: f64,
    laps: f64,
    run: f64,
}

fn hash(n: f64) -> f64 {
    scatter(n * 12.9898 + 4.1)
}

/// A picture that goes all the way round.
fn round(kit: &Kit, width: f64) -> Target {
    let made = kit.target(width, width / 4.0);
    unsafe {
        kit.gl.bind_texture(glow::TEXTURE_2D, Some(made.texture));
        kit.gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::REPEAT as i32);
    }
    made
}

/// A place on the ring.
fn ring(a: f64, r: f64, y: f64) -> V3 {
    [a.sin() * r, y, a.cos() * r]
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let pass = |source| Program::new(&kit.gl, None, source);
    Box::new(Carousel {
        ride: pass(shader!("carousel.0.frag")),
        cloth: pass(shader!("carousel.1.frag")),
        roof: pass(shader!("carousel.2.frag")),
        sharp: None,
        soft: round(kit, 768.0),
        light: round(kit, 64.0),
        horses: std::array::from_fn(|i| {
            let n = i as f64;
            Horse { band: BANDS[i], gallop: n * 1.65, throw: 0.0, jaw: 0.35, turn: 0.0, twist: 0.0, at: PAST - 0.3 - n * STEP, gone: hash(n) }
        }),
        canopy: 0.0,
        wheel: 0.0,
        speed: 0.2,
        part: -1,
        mode: 0,
        was: 0.0,
        loose: 0.0,
        free: false,
        fury: 0.0,
        shade: 0.0,
        wound: 0.3,
        stare: 0.0,
        bulbs: 1.0,
        riders: 0.0,
        quiet: 0.0,
        heard_for: 0.0,
        laps: 0.0,
        run: 0.0,
    })
}

impl Scene for Carousel {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, travel, tension, drop, kick, energy) = (frame.dt, frame.travel, frame.tension, frame.drop, frame.kick, frame.energy);
        let ease = |seconds: f64| ease(dt, seconds);
        let heard = |band: f64| {
            let bin = ((band * 63.0).floor() as usize).min(63);
            (f64::from(frame.lift[bin]) * 1.7 + f64::from(frame.spectrum[bin]) * 0.3).clamp(0.0, 1.0)
        };
        toward(&mut self.quiet, if frame.rest > 0.5 { 1.0 } else { 0.0 }, ease(0.4));
        if frame.rest < 0.5 {
            self.heard_for += dt;
        }
        if drop > self.was + 0.22 {
            (self.part, self.free, self.fury, self.run) = (frame.chapters, true, 1.0, 0.0);
        } else if self.part < 0 || (frame.chapters != self.part && drop < 0.25) {
            (self.part, self.mode, self.free) = (frame.chapters, frame.chapters.rem_euclid(4), false);
        }
        self.was = drop;
        let (free, mode, quiet) = (self.free, self.mode, self.quiet);
        toward(&mut self.loose, if free { 1.0 } else { 0.0 }, ease(if free { 0.22 } else { 0.5 }));
        let loose = self.loose;
        self.fury *= (-dt / 5.0).exp();
        self.run += dt * (0.7 + energy * 0.6);
        let run = self.run;

        // The wheel: slow in the groove, still in the build-up, and mad after the drop.
        let back = if mode == 3 && !free { -1.0 } else { 1.0 };
        let tempo = if frame.bpm > 40.0 { (frame.bpm / 120.0).clamp(0.6, 1.5) } else { 1.0 };
        let groove = (0.13 + energy * 0.13) * tempo * (1.0 - (tension * 1.7).min(1.0) * 0.97) * (1.0 - quiet * 0.92) + kick * kick * 0.2 * (1.0 - tension);
        let gallop = (0.18 + energy * 0.06 + self.fury * 0.07 + kick * 0.05) * tempo;
        toward(&mut self.speed, mix(groove, gallop, loose) * back, ease(if free { 0.14 } else { 0.22 }));
        self.wheel += self.speed * dt;
        self.canopy += (self.speed * 0.8 + 0.05 * back) * dt;

        let t = ((tension - 0.03) / 0.32).clamp(0.0, 1.0);
        toward(&mut self.stare, (t * t * (3.0 - 2.0 * t)).max(loose), ease(0.26));
        toward(&mut self.bulbs, if quiet > 0.5 { 0.5 } else { (1.0 - tension * 0.45).clamp(0.55, 1.0) }, ease(0.85));
        let seated = if quiet > 0.5 || (self.heard_for < 6.0 && tension < 0.1 && !free) { 0.0 } else { 1.0 };
        toward(&mut self.riders, seated, ease(0.6));
        let stare = self.stare;

        // The shadows keep their own time.
        self.shade += dt * (0.05 + energy * 0.07 + kick * 0.05 + loose * 0.05) * (1.0 - quiet * 0.8);
        toward(&mut self.wound, 0.25 + 0.2 * (travel * 0.11).sin() + tension * 0.8 + loose * (0.45 + 0.6 * (run * 0.21).sin()), ease(1.1));

        // Where you stand.
        let (sway, nod) = ((travel * 0.38).sin(), (travel * 0.31).cos());
        let mut top = [0.0, 1.0, 0.0];
        let (mut eye, mut aim, mut fov, mut gap) = match mode {
            1 => (ring(0.0, 2.42 + sway * 0.05, -0.62), ring(-0.52, 2.36, 0.36 + nod * 0.08), 1.12, 0.42),
            2 => (ring(0.1 + sway * 0.05, 3.5, 0.5 + nod * 0.05), ring(-0.03, 1.2, 0.56), 1.5, 0.06),
            3 => {
                top = [0.22 * sway, -1.0, 0.1 * nod];
                (ring(0.0, 2.42 + sway * 0.05, 0.78), ring(-0.6, 2.24, 0.34 + nod * 0.05), 1.4, 0.52)
            }
            _ => (ring(0.0, 2.42 + sway * 0.05, 0.56 + nod * 0.05), ring(-0.6, 2.22, 0.42), 1.45, 0.52),
        };
        if loose > 0.001 {
            // Thrown in among them. The ride never repeats: you roll right over, sink to the hooves, rise to the skulls,
            // and look now across the ring, now along it.
            let over = run * 0.13 + (run * 0.37).sin() * 0.5;
            let y = 0.3 + (run * 0.31).sin() * 0.42 + nod * 0.05;
            eye = blend(eye, ring(0.04, 2.5 + (run * 0.23).sin() * 0.1, y), loose);
            aim = blend(aim, ring(-0.40 + (run * 0.27 + 0.6).sin() * 0.10, 2.42 + (run * 0.19).sin() * 0.42, 0.42 - (y - 0.3) * 0.25), loose);
            top = normal(blend(top, [over.sin() * 0.4, over.cos(), over.sin()], loose));
            fov = mix(fov, 1.34 + 0.16 * (run * 0.33).sin(), loose);
            gap = mix(gap, 0.60, loose);
        }
        if frame.width < frame.height {
            fov *= 0.9;
        }

        let age = (self.heard_for / 90.0).clamp(0.0, 1.0);
        let mut posed: [Posed; HORSES] = std::array::from_fn(|i| {
            let (h, n) = (&mut self.horses[i], i as f64);
            h.at += self.speed * dt;
            let again = if h.at > PAST {
                -SPAN
            } else if h.at < PAST - SPAN {
                SPAN
            } else {
                0.0
            };
            if again != 0.0 {
                h.at += again;
                self.laps += 1.0;
                h.gone = hash(n + self.laps * 7.3);
            }
            let played = heard(h.band);
            h.gallop += dt * mix((1.5 + energy * 1.6 + played * 2.0) * (1.0 - tension * 0.9) * (1.0 - quiet * 0.85), 5.0 * tempo, loose);
            // Loose horses stretch their necks at you; on the poles they toss their heads when their pitch plays.
            let throw = mix((played * 0.75 + kick * 0.25 - tension * 0.3).clamp(0.0, 1.0), -1.5 + played * 0.9 + kick * 0.4, loose);
            toward(&mut h.throw, throw, ease(0.1));
            let jaw = (mix(0.25 + played * 0.6 + stare * 0.35, 0.75 + kick * 0.25, loose) * (1.0 - quiet * 0.5)).clamp(0.2, 1.0);
            toward(&mut h.jaw, jaw, ease(0.14));

            let ghost = mode == 2 && !free && i == HORSES - 1;
            let outer = if i % 2 == 1 { 1.0 } else { -1.0 };
            let r = if ghost {
                1.96
            } else if mode == 2 {
                mix(2.42, 2.42 + outer * gap, loose)
            } else {
                2.42 + outer * gap + outer * loose * (h.gone * 0.22 - if outer < 0.0 { 0.0 } else { 0.04 })
            };
            let a = if ghost { 0.2 } else { h.at };
            let plunge = mix(
                (travel * 1.15 + n * 2.1).sin() * 0.17 * (1.0 - tension * 0.5),
                h.gallop.sin() * 0.13 + (kick - 0.3) * 0.06 + (hash(h.gone) - 0.5) * 0.22,
                loose,
            );
            let low = mix(if mode == 1 { 0.12 } else { 0.0 }, -0.12, loose);
            let [x, _, z] = ring(a, r, 0.0);
            let yaw = a + FRAC_PI_2;
            let to_eye = (eye[0] - x).atan2(eye[2] - z);
            let look = wrap(to_eye - yaw).clamp(-1.05, 1.05);
            toward(&mut h.turn, look * mix(0.3, 1.0, stare) + (travel * 0.48 + n).sin() * 0.1 * (1.0 - stare), ease(0.2));
            // They sit backwards. Turning to you takes them half way round, always over the same shoulder.
            let mut round = wrap(to_eye - yaw - PI);
            if outer * round < -0.6 {
                round += outer * TAU;
            }
            toward(&mut h.twist, mix((travel * 0.5 + n).sin() * 0.12, round, stare), ease(0.3));
            let roll = 1.0 - stare;
            // Out of the dark, through the light, and past the lens as a black shape with an edge.
            let leaving = if mode == 2 && !free { 1.0 } else { 1.0 - 0.45 * (1.0 - loose) * ((h.at - 0.06) / 0.3).clamp(0.0, 1.0) };
            let lit = ((h.at - (PAST - SPAN)) / 0.4).clamp(0.0, 1.0) * leaving;
            let gone = (h.gone * 0.6 + age * 0.4 + loose * 0.25).clamp(0.0, 0.95);
            let far = (x - eye[0]).hypot(z - eye[2]);
            let extra = [1.04, (travel * 0.55 + n).sin() * 0.03 + loose * outer * 0.08, n, 0.5 + 0.5 * lit];
            let twin = if h.gone > 0.66 || ghost { ((gone - 0.5) * 2.5).clamp(0.0, 0.9) } else { 0.0 };
            let usual = Posed {
                far,
                place: [x, plunge + low, z, yaw],
                moves: [h.gallop, h.throw, h.jaw, h.turn],
                about: [h.band, played, self.riders, mix((travel * 1.15 + n * 2.1).cos() * 0.07, h.gallop.cos() * 0.12, loose)],
                grown: [gone * 0.4, ((gone - 0.55) * 2.4).clamp(0.0, 0.9), twin, gone],
                extra,
                rider: [PI, h.twist, (travel * 1.3 + n * 2.1).sin() * 0.8 * roll, (travel * 0.9 + n * 1.3).cos() * 0.6 * roll],
            };
            if !ghost {
                return usual;
            }
            // The one that is only there in the mirror.
            Posed {
                far: far + 9.0,
                moves: [h.gallop, h.throw, 0.92, wrap(to_eye - yaw) * 0.4],
                about: [0.88, played, 1.0, 0.0],
                grown: [usual.grown[0], usual.grown[1], twin, 0.92],
                extra: [1.04, extra[1], n, 2.0],
                ..usual
            }
        });
        posed.sort_by(|a, b| a.far.total_cmp(&b.far));

        kit.solid();
        let wide = if frame.width.max(frame.height) > 1400.0 { 4096.0 } else { 2048.0 };
        if self.sharp.as_ref().is_none_or(|(sharp, _)| sharp.size()[0] != wide) {
            self.sharp = None;
            self.sharp = Some((round(kit, wide), round(kit, wide)));
        }
        let Some((sharp, over)) = &self.sharp else { return };
        let shadows = [self.shade, self.wound, loose];
        for (to, detail) in [(sharp, 1.0), (&self.soft, 0.0), (&self.light, -1.0)] {
            to.bind();
            kit.select(&self.cloth).v3("shadows", shadows).f("stareAll", stare).f("restMix", quiet).f("detail", detail);
            kit.full();
        }
        over.bind();
        kit.select(&self.roof).f("canopyAngle", self.canopy).f("bulbAlive", self.bulbs).f("restMix", quiet);
        kit.full();
        kit.canvas();

        let ahead = normal(sub(aim, eye));
        let right = normal(cross(ahead, top));
        let up = cross(right, ahead);
        let power = mix(0.72, 1.3, self.bulbs) * (1.0 - quiet * 0.35) * (1.0 - loose * 0.6);
        let lamps: Vec<V4> = LAMPS
            .iter()
            .enumerate()
            .map(|(b, &([x, y, z], _, bright))| {
                let b = b as f64;
                let x = x + (travel * (0.2 + b * 0.07) + b * 1.4).sin() * 0.2;
                let [x, y, z] = add(eye, add(times(right, x), add(times(up, y), times(ahead, z))));
                [x, y, z, power * bright]
            })
            .collect();
        let of = |part: fn(&Posed) -> V4| posed.iter().map(part).collect::<Vec<V4>>();
        kit.select(&self.ride)
            .texture("canopy", Some(over.texture), 1)
            .texture("tentSharp", Some(sharp.texture), 2)
            .texture("tentSoft", Some(self.soft.texture), 3)
            .texture("tentLight", Some(self.light.texture), 4)
            .v3("eye", eye)
            .v3("aim", aim)
            .v3("camUp", top)
            .f("fov", fov)
            .f("wheelAngle", self.wheel)
            .f("canopyAngle", self.canopy)
            .f("poleLost", loose)
            .f("mirrorOn", if mode == 2 && loose < 0.5 { 1.0 } else { 0.0 })
            .f("stareAll", stare)
            .f("bulbAlive", self.bulbs)
            .f("restMix", quiet)
            .v3("shadows", shadows)
            .list4("hPos", &of(|h| h.place))
            .list4("hAnim", &of(|h| h.moves))
            .list4("hMeta", &of(|h| h.about))
            .list4("hMut", &of(|h| h.grown))
            .list4("hExtra", &of(|h| h.extra))
            .list4("hRider", &of(|h| h.rider))
            .list4("bulbs", &lamps)
            .list1("bulbBand", &LAMPS.map(|(_, band, _)| band));
        kit.walk(&self.ride, None, false);
    }
}
