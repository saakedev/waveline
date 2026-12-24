//! A pit of snakes without a floor, and something standing up in it that never takes its eyes off you.
//! The bodies lie still and slide along themselves, the way snakes do; the notes run out through them from where it
//! stands. A build-up draws it back and spreads its hood. The drop is the strike, and while its mouth is over the
//! screen the whole place changes.

use crate::frame::ease;
use crate::gl::Program;
use crate::math::{glide, length, mix, sub, toward, V3};
use crate::{Kit, Scene};
use std::f64::consts::PI;

/// Where it is watched from: eye, what it looks at, how close the lens is, where it holds its head, and whether there are more.
struct View {
    eye: V3,
    aim: V3,
    zoom: f64,
    head: V3,
    others: bool,
}

const VIEWS: [View; 5] = [
    View { eye: [0.0, 0.4, 1.8], aim: [0.0, 0.68, 0.0], zoom: 1.6, head: [0.0, 0.98, 0.2], others: false },
    View { eye: [0.0, 0.5, 2.35], aim: [0.0, 0.64, -0.2], zoom: 1.6, head: [0.0, 1.02, 0.25], others: true },
    View { eye: [0.0, 3.1, 1.5], aim: [0.0, 0.35, 0.12], zoom: 1.7, head: [0.0, 1.12, 0.3], others: false },
    View { eye: [-0.75, 0.28, 1.5], aim: [0.1, 0.68, 0.0], zoom: 1.3, head: [0.1, 1.05, 0.2], others: false },
    View { eye: [0.3, 0.34, 2.15], aim: [-0.1, 0.7, -0.1], zoom: 1.45, head: [-0.1, 1.12, -0.1], others: true },
];

/// One of the two at the sides: where it waits, how far it has come out, and when it struck last.
struct Side {
    way: f64,
    foot: V3,
    home: V3,
    at: V3,
    jaw: f64,
    struck: f64,
    since: f64,
}

struct Cobra {
    picture: Program,
    view: i64,
    struck: f64,
    was: f64,
    crawl: f64,
    hood: f64,
    jaw: f64,
    lick: f64,
    sway: f64,
    jab: f64,
    blink: f64,
    /// It lunges at the lens now and then without striking, and a drop leaves two more of them behind.
    feint: f64,
    rested: f64,
    after: bool,
    reach: f64,
    pack: [Side; 2],
    turn: usize,
    luck: f64,
}

pub fn make(kit: &Kit) -> Box<dyn Scene> {
    let side = |way: f64| {
        let home = [way * 1.3, 0.9, -0.5];
        Side { way, foot: [way * 1.5, -0.35, -1.15], home, at: home, jaw: 0.0, struck: 99.0, since: 0.0 }
    };
    Box::new(Cobra {
        picture: Program::new(&kit.gl, None, shader!("cobra.frag")),
        view: -1,
        struck: 99.0,
        was: 0.0,
        crawl: 0.0,
        hood: 0.1,
        jaw: 0.0,
        lick: 9.0,
        sway: 0.0,
        jab: 0.0,
        blink: 0.0,
        feint: 99.0,
        rested: 6.0,
        after: false,
        reach: 1.0,
        pack: [side(-1.0), side(1.0)],
        turn: 0,
        luck: 0.37,
    })
}

fn next(luck: &mut f64) -> f64 {
    *luck = (*luck * 97.31 + 0.417) % 1.0;
    *luck
}

impl Scene for Cobra {
    fn draw(&mut self, kit: &Kit) {
        let frame = &kit.frame;
        let (dt, time, travel, tension, drop) = (frame.dt, frame.time, frame.travel, frame.tension, frame.drop);
        let (kick, energy, still) = (frame.kick, frame.energy, frame.rest);
        let ease = |seconds: f64| ease(dt, seconds);
        self.struck += dt;
        if drop > self.was + 0.3 {
            self.struck = 0.0;
            self.after = true;
        }
        self.was = drop;
        let struck = self.struck;
        // The place changes while its mouth is over the screen, or at once when a part begins without a bang.
        if self.view < 0 || (self.view != frame.chapters && ((struck > 0.34 && struck < 1.0) || struck > 3.0)) {
            self.view = frame.chapters;
            if struck > 3.0 {
                self.after = false;
            }
        }
        let View { eye, aim, zoom, head, others } = VIEWS[self.view.rem_euclid(VIEWS.len() as i64) as usize];
        let others = self.after || others;
        self.crawl += dt * (0.12 + energy * 0.9 + tension * 0.8 + drop * 1.6);
        self.sway += dt * (0.5 + energy * 0.9) * (1.0 - tension * 0.9);
        toward(&mut self.jab, if frame.beat { kick } else { 0.0 }, ease(if frame.beat { 0.03 } else { 0.16 }));
        let spread = (0.12 + energy * 0.4 + tension * 0.75 + drop * 1.1).min(1.0) * (1.0 - still * 0.8);
        glide(&mut self.hood, spread, dt, 0.3, 1.4);
        // Out in a tenth of a second, there for half a one, and back as if nothing had happened.
        let out = if struck < 0.14 {
            (struck / 0.14).powi(2)
        } else if struck < 0.5 {
            1.0
        } else {
            (1.0 - (struck - 0.5) / 1.5).max(0.0).powi(3)
        };
        // Whoever watches goes round it, nearer and further, as far as the song travels. It turns with them.
        let above = eye[1] > 2.0;
        let round = if above { travel * 0.09 } else { 0.5 * (travel * 0.11 + self.view as f64).sin() + 0.25 * (travel * 0.047).sin() };
        let reach = (1.0 - if above { 0.12 } else { 0.3 } * (0.5 + 0.5 * (travel * 0.083 + 1.0).sin()) - tension * 0.16) - self.reach;
        self.reach += reach * ease(0.8);
        let (ox, oz) = ((eye[0] - aim[0]) * self.reach, (eye[2] - aim[2]) * self.reach);
        let (cr, sr) = (round.cos(), round.sin());
        let height = eye[1] + if above { 0.0 } else { 0.16 * (travel * 0.061).sin() } + 0.05 * (time * 0.19).sin();
        let eye_now = [aim[0] + ox * cr + oz * sr, height, aim[2] + oz * cr - ox * sr];
        // The two at the sides live in the viewer's own left and right, or one of them would come up where the lens is.
        let lens = [aim[0] + ox, height, aim[2] + oz];
        let turned = |v: V3| {
            let (x, z) = (v[0] - aim[0], v[2] - aim[2]);
            [aim[0] + x * cr + z * sr, v[1], aim[2] + z * cr - x * sr]
        };
        // It arrives in front of the lens and goes on until the lens is in its throat.
        let deep = ((struck - 0.12) / 0.22).clamp(0.0, 1.0);
        let far = length(sub(head, eye_now));
        let before = if struck < 0.34 { mix(0.66, 0.2, deep * deep) } else { 0.7 } / far;
        let back = tension * 0.3 - self.jab * 0.16;
        let waiting = [
            head[0] + (0.2 * self.sway.sin() + 0.07 * (self.sway * 2.3).sin()) * (1.0 - tension * 0.8),
            head[1] + 0.05 * (self.sway * 2.0).sin() - tension * 0.1 - still * 0.3,
            head[2] + 0.06 * (self.sway * 1.3).cos() - back,
        ];
        self.feint += dt;
        self.rested -= dt;
        if frame.beat && kick > 0.3 && energy > 0.3 && self.rested < 0.0 && struck > 2.5 && tension < 0.5 {
            self.feint = 0.0;
            self.rested = 4.0 + next(&mut self.luck) * 8.0;
        }
        let feint = self.feint;
        let lunge = if feint < 0.11 {
            (feint / 0.11).powi(2)
        } else if feint < 0.26 {
            1.0
        } else {
            (1.0 - (feint - 0.26) / 0.9).max(0.0).powi(2)
        };
        let crown: V3 = std::array::from_fn(|i| mix(waiting[i], eye_now[i] + (head[i] - eye_now[i]) * before, out.max(lunge * 0.6)));
        let gape = [
            if struck < 0.75 { 1.0 } else { 0.0 },
            if feint < 0.4 { 0.8 } else { 0.0 },
            if tension > 0.75 { (tension - 0.75) * 1.2 } else { 0.0 },
            frame.hits.mid * energy * 0.14,
        ]
        .into_iter()
        .fold(0.0, f64::max);
        glide(&mut self.jaw, gape, dt, 0.04, 0.3);
        // The tongue comes out on bright sounds, and stops when it means it.
        self.lick += dt;
        if frame.hits.high > 0.4 && self.lick > 1.1 && tension < 0.4 && struck > 3.0 {
            self.lick = 0.0;
        }
        let tongue = if self.lick < 0.55 { (self.lick / 0.55 * PI).sin() } else { 0.0 };
        let watched = if still > 0.5 { 0.25 } else { (0.2 + energy * 0.3 + tension * 0.9).min(1.0) };
        toward(&mut self.blink, watched, ease(0.7));
        let ready = self.pack.iter().all(|it| it.struck > 2.6);
        if others && frame.beat && kick.max(frame.bass) > 0.3 && struck > 2.2 && tension < 0.6 && ready {
            // They take turns, but not evenly, so nobody can tell where the next mouth comes from.
            if next(&mut self.luck) > 0.3 {
                self.turn = 1 - self.turn;
            }
            let it = &mut self.pack[self.turn];
            if it.since > 3.0 {
                (it.struck, it.since) = (0.0, 0.0);
            }
        }
        for it in &mut self.pack {
            it.struck += dt;
            it.since += dt;
            // Once it has struck it sinks into the pit and comes up in another place: close and low, or far back and tall.
            if (it.since > 1.7 && it.since - dt <= 1.7) || it.since > 15.0 {
                if it.since > 15.0 {
                    it.since = 1.7;
                }
                let mut next = || next(&mut self.luck);
                let close = next() > 0.5;
                it.home = [
                    it.way * if close { 0.7 + next() * 0.3 } else { 0.8 + next() * 0.9 },
                    if close { 0.34 + next() * 0.25 } else { 0.85 + next() * 0.55 },
                    if close { 0.55 + next() * 0.35 } else { -1.1 - next() * 0.7 },
                ];
            }
            // Its body moves over while all of it is out of sight.
            let under = if it.since > 0.9 && it.since < 2.3 { -0.8 } else { 0.0 };
            let slow = ease(if under != 0.0 { 0.16 } else { 1.1 });
            let p = it.way * 2.0 + self.sway * if it.way < 0.0 { 0.83 } else { 1.17 };
            let hit = if it.struck < 0.13 {
                (it.struck / 0.13).powi(2)
            } else if it.struck < 0.36 {
                1.0
            } else {
                (1.0 - (it.struck - 0.36) / 0.6).max(0.0).powi(2)
            };
            let foot = [it.home[0] + it.way * 0.25, -0.4, it.home[2] - 0.5];
            let want = [
                it.home[0] + 0.16 * p.sin(),
                (it.home[1] + 0.07 * (p * 1.9).sin() + under - still * 0.3).max(-0.6),
                it.home[2].min(lens[2] - 0.85) + 0.08 * (p * 1.3).cos() - tension * 0.2,
            ];
            let gap = length(sub(want, lens));
            for i in 0..3 {
                toward(&mut it.foot[i], foot[i], slow);
                let bite = mix(want[i], lens[i] + (want[i] - lens[i]) * 0.75 / gap, hit);
                toward(&mut it.at[i], bite, ease(if hit > 0.02 { 0.03 } else { 0.35 }));
            }
            it.at[0] = it.way * (it.way * it.at[0]).max(0.3);
            let wide = f64::max(if it.struck < 0.5 { 0.95 } else { 0.0 }, if struck > 0.3 && struck < 1.4 { 0.7 } else { 0.0 });
            glide(&mut it.jaw, wide, dt, 0.04, 0.28);
        }
        let [left, right] = &self.pack;
        kit.select(&self.picture)
            .v3("eye", eye_now)
            .v3("aim", [aim[0] + 0.05 * (time * 0.17).sin(), aim[1] + 0.015 * kick, aim[2]])
            .f("zoom", zoom * (1.0 + tension * 0.12))
            .v3("crown", crown)
            .v3("leftAt", turned(left.at))
            .v3("leftFoot", turned(left.foot))
            .v4("circle", [cr, sr, aim[0], aim[2]])
            .v3("rightAt", turned(right.at))
            .v3("rightFoot", turned(right.foot))
            .v2("sideJaw", [left.jaw, right.jaw])
            .f("others", if others { 1.0 } else { 0.0 })
            .f("tip", out * if struck < 0.34 { 0.3 + 0.5 * deep } else { 0.34 })
            .f("jaw", self.jaw)
            .f("hood", self.hood)
            .f("crawl", self.crawl)
            .f("tongue", tongue)
            .f("stare", tension.max((drop * 1.5).min(1.0)))
            .f("blink", self.blink);
        kit.solid();
        kit.walk(&self.picture, None, false);
    }
}
