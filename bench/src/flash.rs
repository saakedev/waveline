//! Is the stage safe to look at? Follows the general and red flash limits of WCAG 2.3.1, picture by picture. A flash is
//! a pair of opposite changes in brightness of a tenth of full white or more, where the darker side is below 0.8. More
//! than three in any second is too many once they cover a quarter, together, of any stretch of the picture a third as
//! wide and as high as the screen. Together means in the same three pictures, or, when most of the stretch goes the
//! same way, within a sixth of a second. A bright pattern that slides past lights every spot at another moment while
//! others go dark, and is movement. `churn` is how much of such a stretch flickers more than three times a second at
//! any moments at all; it is no rule, but the lower it is the easier a scene is on the eyes.
//! Passing lowers the risk of a seizure. It does not rule one out.

use std::collections::VecDeque;
use std::fmt;

pub const WIDE: usize = 96;
pub const HIGH: usize = 54;
const SPOTS: usize = WIDE * HIGH;
const RATE: usize = 60;
/// Stretches in a row and in a column.
const VIEWS: usize = 7;

/// What is counted: a change of `step`, below `dark`, with one end pure enough.
struct Rule {
    step: f32,
    dark: f32,
}

#[derive(Clone, Copy, Default)]
struct Spot {
    low: (f32, bool),
    high: (f32, bool),
    /// 1 when it brightened last, -1 when it darkened last.
    way: i8,
    /// Turns in the last second.
    turns: u8,
}

#[derive(Clone, Default)]
struct View {
    way: usize,
    last: Option<usize>,
    times: VecDeque<usize>,
}

struct Watch {
    rule: Rule,
    spots: Vec<Spot>,
    marks: VecDeque<Vec<bool>>,
    /// In which picture every spot brightened last, and darkened last. Nothing has at first.
    turned: [Vec<usize>; 2],
    views: Vec<View>,
    seen: usize,
    worst: Worst,
}

#[derive(Clone, Copy, Default)]
struct Worst {
    flashes: usize,
    at: f64,
    churn: f64,
    churn_at: f64,
}

/// Which spots a stretch covers.
fn stretch(i: usize) -> impl Iterator<Item = usize> {
    let left = ((i % VIEWS * WIDE * 2 / 3) as f64 / (VIEWS - 1) as f64).round() as usize;
    let top = ((i / VIEWS * HIGH * 2 / 3) as f64 / (VIEWS - 1) as f64).round() as usize;
    (top..top + HIGH / 3).flat_map(move |y| (left..left + WIDE / 3).map(move |x| y * WIDE + x))
}

impl Watch {
    fn new(step: f32, dark: f32) -> Self {
        let turned = [vec![0; SPOTS], vec![0; SPOTS]];
        let views = vec![View::default(); VIEWS * VIEWS];
        Self { rule: Rule { step, dark }, spots: vec![], marks: VecDeque::new(), turned, views, seen: 0, worst: Worst::default() }
    }

    fn see(&mut self, now: impl Iterator<Item = (f32, bool)>) {
        let f = self.seen;
        self.seen += 1;
        if f == 0 {
            self.spots = now.map(|now| Spot { low: now, high: now, ..Spot::default() }).collect();
            return;
        }
        let mut marks = vec![false; SPOTS];
        let Rule { step, dark } = self.rule;
        for (i, now) in now.enumerate() {
            let spot = &mut self.spots[i];
            if spot.way != 1 && now.0 - spot.low.0 >= step && spot.low.0 < dark && (now.1 || spot.low.1) {
                (marks[i], self.turned[0][i]) = (true, f);
                *spot = Spot { low: now, high: now, way: 1, turns: spot.turns + 1 };
            } else if spot.way != -1 && spot.high.0 - now.0 >= step && now.0 < dark && (now.1 || spot.high.1) {
                (marks[i], self.turned[1][i]) = (true, f);
                *spot = Spot { low: now, high: now, way: -1, turns: spot.turns + 1 };
            } else {
                if now.0 > spot.high.0 {
                    spot.high = now;
                }
                if now.0 < spot.low.0 {
                    spot.low = now;
                }
            }
        }
        self.marks.push_back(marks);
        if self.marks.len() > RATE {
            let old = self.marks.pop_front().unwrap_or_default();
            self.spots.iter_mut().zip(old).for_each(|(spot, old)| spot.turns -= u8::from(old));
        }
        // Every stretch as a whole: did a quarter of it brighten together, then darken together?
        for (i, view) in self.views.iter_mut().enumerate() {
            // What was part of the last change is not part of the next one.
            let since = view.last.map_or(usize::MAX, |last| f - last);
            let covered = |k: usize, back: usize| {
                let from = (f + 1).saturating_sub(back.min(since)).max(1);
                stretch(i).filter(|spot| self.turned[k][*spot] >= from).count() as f64 / (SPOTS / 9) as f64
            };
            let share = [covered(0, 8), covered(1, 8)];
            let soon = [covered(0, 3), covered(1, 3)];
            let turned = [0, 1].into_iter().find(|k| view.way != k + 1 && (soon[*k] >= 0.25 || (share[*k] >= 0.25 && share[*k] > share[1 - k] * 2.0)));
            if let Some(k) = turned {
                (view.way, view.last) = (k + 1, Some(f));
                view.times.push_back(f);
            }
            while view.times.front().is_some_and(|time| time + RATE <= f) {
                view.times.pop_front();
            }
            if view.times.len() / 2 > self.worst.flashes {
                (self.worst.flashes, self.worst.at) = (view.times.len() / 2, f as f64 / RATE as f64);
            }
            if f.is_multiple_of(3) {
                let churn = stretch(i).filter(|spot| self.spots[*spot].turns >= 7).count() as f64 / (SPOTS / 9) as f64;
                if churn > self.worst.churn {
                    (self.worst.churn, self.worst.churn_at) = (churn, f as f64 / RATE as f64);
                }
            }
        }
    }
}

/// Watches picture after picture, sixty a second.
pub struct Judge {
    light: Watch,
    red: Watch,
    linear: [f32; 256],
}

impl Judge {
    pub fn new() -> Self {
        let linear = std::array::from_fn(|i| {
            let value = i as f32 / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        });
        Self { light: Watch::new(0.1, 0.8), red: Watch::new(20.0, f32::INFINITY), linear }
    }

    /// A picture of [`WIDE`] by [`HIGH`] spots, red, green and blue.
    pub fn see(&mut self, picture: &[u8]) {
        let dots: Vec<[f32; 3]> = picture.chunks_exact(3).map(|dot| [0, 1, 2].map(|i| self.linear[usize::from(dot[i])])).collect();
        self.light.see(dots.iter().map(|[r, g, b]| (r * 0.2126 + g * 0.7152 + b * 0.0722, true)));
        self.red.see(dots.iter().map(|[r, g, b]| ((r - g - b).max(0.0) * 320.0, r / (r + g + b + 1e-6) >= 0.8)));
    }

    pub fn passes(&self) -> bool {
        self.light.worst.flashes <= 3 && self.red.worst.flashes <= 3
    }
}

impl fmt::Display for Judge {
    fn fmt(&self, to: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (light, red) = (self.light.worst, self.red.worst);
        write!(
            to,
            "{} {:.0} s. Most flashes together in one second: {} at {:.1} s, red {} at {:.1} s (limit 3). Churn: {:.0}% at {:.1} s, red {:.0}% at {:.1} s.",
            if self.passes() { "passes" } else { "FAILS " },
            self.light.seen as f64 / RATE as f64,
            light.flashes,
            light.at,
            red.flashes,
            red.at,
            light.churn * 100.0,
            light.churn_at,
            red.churn * 100.0,
            red.churn_at,
        )
    }
}

/// Makes a picture small, each spot the mean of what it covers.
pub fn small(dots: &[u8], width: usize, height: usize) -> Vec<u8> {
    let (wide, high) = (width / WIDE, height / HIGH);
    (0..SPOTS)
        .flat_map(|spot| {
            let (left, top) = (spot % WIDE * wide, spot / WIDE * high);
            let mut sum = [0u32; 3];
            for y in top..top + high {
                let row = &dots[(y * width + left) * 4..][..wide * 4];
                row.chunks_exact(4).for_each(|dot| (0..3).for_each(|i| sum[i] += u32::from(dot[i])));
            }
            sum.map(|sum| (sum as f32 / (wide * high) as f32).round() as u8)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn judged(picture: impl Fn(f64, usize, usize) -> [u8; 3]) -> Judge {
        let mut judge = Judge::new();
        for f in 0..240 {
            judge.see(&(0..SPOTS).flat_map(|spot| picture(f64::from(f) / 60.0, spot % WIDE, spot / WIDE)).collect::<Vec<_>>());
        }
        judge
    }

    #[test]
    fn counts_flashes_and_lets_movement_be() {
        let blink = |often: f64| move |t: f64| if (t * often).fract() < 0.5 { 255 } else { 0 };
        for often in [2.0, 3.0] {
            assert!(judged(|t, _, _| [blink(often)(t); 3]).passes(), "{often} a second");
        }
        for often in [4.0, 9.0, 20.0] {
            assert!(!judged(|t, _, _| [blink(often)(t); 3]).passes(), "{often} a second");
        }
        // A corner is enough, a small lamp is not, and neither is a little difference.
        assert!(!judged(|t, x, y| if x < 30 && y < 16 { [blink(6.0)(t); 3] } else { [0; 3] }).passes());
        assert!(judged(|t, x, y| if x < 12 && y < 8 { [blink(6.0)(t); 3] } else { [0; 3] }).passes());
        assert!(judged(|t, _, _| [blink(6.0)(t) / 5; 3]).passes());
        // Dark red gets past the rule for brightness and not past the one for red.
        let red = judged(|t, _, _| [(f32::from(blink(6.0)(t)) * 0.6) as u8, 0, 0]);
        assert!(!red.passes() && red.light.worst.flashes == 0 && red.red.worst.flashes >= 5, "{red}");
        // Two broad stripes a second slide past.
        assert!(judged(|t, x, _| [(127.0 + 127.0 * ((x as f64 / 32.0 - t * 1.6) * std::f64::consts::TAU).sin()) as u8; 3]).passes());
    }
}
