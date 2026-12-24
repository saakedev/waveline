//! The light a record gives off: five colours taken from the cover of the song that plays.

use crate::show::COVER;
use stage::lights::{Light, Rgb};
use std::collections::HashMap;

fn linear(value: f64) -> f64 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

/// Lightness, and two axes of colour in which distances are about as large as they look.
fn oklab([r, g, b]: Rgb) -> Rgb {
    let l = (0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_55 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_78 * m - 0.004_072_05 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_04 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

struct Swatch {
    colour: Rgb,
    lab: Rgb,
    share: f64,
}

impl Swatch {
    fn strength(&self) -> f64 {
        self.lab[1].hypot(self.lab[2])
    }
    fn apart(&self, other: &Self) -> f64 {
        self.lab.iter().zip(other.lab).map(|(a, b)| (a - b).powi(2)).sum::<f64>().sqrt()
    }
}

/// `dots` are red, green, blue and how solid, a byte each. Nothing when there is no colour in it to light a room with.
pub fn light(dots: &[u8]) -> Option<Light> {
    let mut bins: HashMap<[u8; 3], (Rgb, f64)> = HashMap::new();
    let step = (dots.len() / 4 / 6400).max(1);
    for dot in dots.chunks_exact(4).step_by(step).filter(|dot| dot[3] >= 128) {
        let (sum, count) = bins.entry([dot[0] >> 4, dot[1] >> 4, dot[2] >> 4]).or_default();
        for (sum, value) in sum.iter_mut().zip(dot) {
            *sum += linear(f64::from(*value) / 255.0);
        }
        *count += 1.0;
    }
    let all: f64 = bins.values().map(|(_, count)| count).sum();
    let mut left: Vec<Swatch> = bins
        .into_values()
        .map(|(sum, count)| {
            let colour = sum.map(|value| value / count);
            Swatch { colour, lab: oklab(colour), share: count / all }
        })
        // Black gives no light.
        .filter(|swatch| swatch.lab[0] > 0.22)
        .collect();
    // The same picture always gives the same colours.
    left.sort_by(|a, b| b.share.total_cmp(&a.share).then_with(|| a.lab[0].total_cmp(&b.lab[0])).then_with(|| a.lab[1].total_cmp(&b.lab[1])));
    if left.iter().map(Swatch::strength).fold(0.0, f64::max) < 0.025 {
        return None;
    }
    // A cover is remembered by a strong colour that fills a good part of it, and then by what stands out from that.
    let mut chosen: Vec<Swatch> = vec![];
    while chosen.len() < 5 && !left.is_empty() {
        let score = |swatch: &Swatch| {
            let far = chosen.iter().map(|other| swatch.apart(other)).fold(0.45, f64::min);
            swatch.share.powf(0.45) * (swatch.strength() + 0.015) * far.powf(1.6)
        };
        let best = (0..left.len()).max_by(|a, b| score(&left[*a]).total_cmp(&score(&left[*b])))?;
        chosen.push(left.remove(best));
    }
    // Low notes get the strongest, high ones the palest.
    let first = chosen.remove(0);
    chosen.sort_by(|a, b| a.lab[0].total_cmp(&b.lab[0]));
    chosen.insert(0, first);
    let stops = std::array::from_fn(|i| {
        let colour = chosen[i.min(chosen.len() - 1)].colour;
        let top = colour.iter().copied().fold(0.02, f64::max);
        colour.map(|value| 0.015 + (value / top).powf(1.25) * 0.985)
    });
    Some(Light { id: COVER, name: "Cover", stops, live: None, grade: [0.0; 4] })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(parts: &[([u8; 3], usize)]) -> Vec<u8> {
        parts.iter().flat_map(|([r, g, b], count)| [*r, *g, *b, 255].repeat(*count)).collect()
    }

    #[test]
    fn a_red_and_blue_cover_gives_red_and_blue_light() {
        let light = light(&picture(&[([10, 8, 8], 2000), ([210, 20, 30], 1500), ([20, 40, 220], 700)])).expect("a light");
        assert!(light.stops[0][0] > 0.9 && light.stops[0][2] < 0.2, "{:?}", light.stops);
        assert!(light.stops.iter().any(|stop| stop[2] > 0.9 && stop[0] < 0.2), "{:?}", light.stops);
    }

    #[test]
    fn a_grey_one_gives_none() {
        assert!(light(&picture(&[([20, 20, 20], 900), ([200, 200, 200], 900)])).is_none());
        assert!(light(&[]).is_none());
        assert!(light(&[255, 0, 0, 0].repeat(400)).is_none());
    }
}
