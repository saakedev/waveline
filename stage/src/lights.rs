//! A light is five colours from the lowest note to the highest, in linear light. Some lights stand still, some move on
//! their own, and some turn into another set of colours whenever the song turns a corner.

use crate::Frame;
use std::f64::consts::PI;

pub type Rgb = [f64; 3];
pub type Stops = [Rgb; 5];

#[derive(Clone)]
pub struct Light {
    pub id: &'static str,
    pub name: &'static str,
    pub stops: Stops,
    /// The colours of this moment, for lights that move.
    pub live: Option<fn(f64, &Frame) -> Stops>,
    /// How the finished picture is developed: how hard the shadows fall, how much colour is taken out, how far red and
    /// blue drift apart towards the edges, how rough the grain is. 0 to 1 each.
    pub grade: [f64; 4],
}

/// A colour of full strength. `turn`: 0 red, .33 green, .66 blue. Yellow and cyan are held back a little and blue is
/// lifted, so every turn of the wheel looks about as bright on a screen.
fn wheel(turn: f64) -> Rgb {
    let part = |shift: f64| (((turn + shift).rem_euclid(1.0) * 6.0 - 3.0).abs() - 1.0).clamp(0.0, 1.0).powf(1.8);
    let rgb = [part(0.0), part(2.0 / 3.0), part(1.0 / 3.0)];
    let bright = rgb[0] * 0.3 + rgb[1] * 0.55 + rgb[2] * 0.15;
    rgb.map(|value| value * (0.72 + 0.28 * (0.42 / bright.max(0.16))))
}

/// The colours a thin film of oil throws back at one thickness.
fn film(thickness: f64) -> Rgb {
    [650.0, 532.0, 450.0].map(|wave| (PI * thickness / wave).sin().powi(2).powf(2.4) * 1.05 + 0.004)
}

fn five(make: impl Fn(f64) -> Rgb) -> Stops {
    [0.0, 1.0, 2.0, 3.0, 4.0].map(make)
}

const PARTS: [Stops; 6] = [
    [[1.0, 0.03, 0.01], [1.0, 0.16, 0.0], [1.0, 0.5, 0.04], [1.0, 0.05, 0.35], [0.45, 0.02, 1.0]],
    [[0.02, 0.05, 1.0], [0.0, 0.4, 1.0], [0.0, 1.0, 0.62], [0.55, 1.0, 0.12], [1.0, 0.95, 0.4]],
    [[1.0, 0.0, 0.3], [0.75, 0.0, 1.0], [0.1, 0.1, 1.0], [0.0, 0.75, 1.0], [0.6, 1.0, 0.95]],
    [[0.1, 0.6, 0.0], [0.6, 1.0, 0.0], [1.0, 0.75, 0.0], [1.0, 0.12, 0.02], [1.0, 0.02, 0.5]],
    [[0.35, 0.0, 1.0], [1.0, 0.0, 0.75], [1.0, 0.15, 0.1], [1.0, 0.6, 0.0], [0.95, 1.0, 0.55]],
    [[0.9, 0.01, 0.01], [0.95, 0.02, 0.12], [1.0, 0.5, 0.32], [0.1, 0.85, 0.9], [0.0, 0.3, 1.0]],
];

pub fn lights() -> Vec<Light> {
    let still = |id, name, stops, grade| Light { id, name, stops, live: None, grade };
    vec![
        still("heat", "Heat", [[1.0, 0.035, 0.004], [1.0, 0.17, 0.008], [1.0, 0.56, 0.09], [0.95, 0.12, 0.42], [0.24, 0.08, 1.0]], [0.0; 4]),
        Light { live: Some(|_, frame| PARTS[frame.chapters.rem_euclid(PARTS.len() as i64) as usize]), ..still("turns", "Chameleon", PARTS[0], [0.0; 4]) },
        Light {
            live: Some(|time, frame| five(|i| wheel(0.27 + i * (0.19 + 0.05 * (time * 0.07).sin()) + time * 0.035 + frame.travel * 0.02))),
            ..still("acid", "Acid", five(|i| wheel(0.27 + i * 0.19)), [0.0; 4])
        },
        still("black", "Blacklight", [[0.2, 0.0, 1.0], [0.62, 0.0, 1.0], [1.0, 0.02, 0.42], [1.0, 0.3, 0.0], [0.38, 1.0, 0.02]], [0.0; 4]),
        Light {
            live: Some(|time, frame| five(|i| film(640.0 + i * 125.0 + (time * 0.13 + i * 0.8).sin() * 90.0 + (frame.travel * 0.3).sin() * 70.0))),
            ..still("oil", "Oil slick", five(|i| film(560.0 + i * 140.0)), [0.12, 0.0, 0.15, 0.0])
        },
        Light {
            live: Some(|time, _| {
                let (sway, slow) = ((time * 0.19).sin() * 0.5 + 0.5, (time * 0.083 + 1.0).sin() * 0.5 + 0.5);
                [
                    [0.01, 0.22 + slow * 0.2, 0.3],
                    [0.0, 1.0, 0.16 + sway * 0.4],
                    [0.02 + slow * 0.3, 0.9 - slow * 0.4, 0.6 + slow * 0.3],
                    [0.25 + sway * 0.3, 0.3 - sway * 0.15, 1.0],
                    [1.0, 0.08 + slow * 0.2, 0.5 + sway * 0.4],
                ]
            }),
            ..still("aurora", "Aurora", [[0.02, 0.3, 0.3], [0.0, 1.0, 0.3], [0.03, 0.9, 0.62], [0.3, 0.25, 1.0], [0.95, 0.12, 0.7]], [0.0; 4])
        },
        still("candy", "Candy", [[1.0, 0.01, 0.28], [1.0, 0.1, 0.1], [1.0, 0.5, 0.02], [0.0, 0.92, 0.42], [0.1, 0.35, 1.0]], [0.0; 4]),
        still("infra", "Infrared", [[0.5, 0.0, 0.05], [1.0, 0.0, 0.12], [1.0, 0.1, 0.42], [1.0, 0.78, 0.8], [0.05, 0.85, 0.95]], [0.0; 4]),
        still("blood", "Blood", [[0.42, 0.0, 0.0], [0.8, 0.002, 0.002], [1.0, 0.012, 0.008], [1.0, 0.09, 0.03], [1.0, 0.72, 0.62]], [0.42, 0.0, 0.3, 0.25]),
        still("deep", "Abyss", [[0.0, 0.03, 0.42], [0.0, 0.16, 0.9], [0.0, 0.62, 1.0], [0.2, 1.0, 0.82], [1.0, 0.42, 0.06]], [0.15, 0.0, 0.1, 0.0]),
        still("venom", "Venom", [[0.24, 0.0, 0.6], [0.05, 0.45, 0.02], [0.2, 1.0, 0.0], [0.72, 1.0, 0.06], [0.75, 0.3, 1.0]], [0.0; 4]),
        still("gold", "Gold", [[0.6, 0.12, 0.006], [1.0, 0.3, 0.02], [1.0, 0.5, 0.07], [1.0, 0.7, 0.18], [1.0, 0.84, 0.42]], [0.2, 0.0, 0.0, 0.0]),
        still("ice", "Ice", [[0.02, 0.08, 0.6], [0.03, 0.3, 0.95], [0.2, 0.7, 1.0], [0.45, 0.85, 1.0], [0.42, 0.36, 1.0]], [0.2, 0.0, 0.2, 0.0]),
        // Not a clean grey: a dead room with one failing lamp. Only edges catch it, and they come apart.
        still("silver", "Silver", [[0.1, 0.115, 0.13], [0.24, 0.27, 0.31], [0.62, 0.64, 0.62], [0.9, 0.95, 1.0], [1.0, 1.0, 1.0]], [0.66, 1.0, 0.8, 0.75]),
    ]
}
