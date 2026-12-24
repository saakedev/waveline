//! Knowing what is coming. A song that is here as a whole can be read to the end before the first note is over, so the
//! stage can draw breath before a drop instead of finding out with everybody else.

const HOP: f64 = 0.02;

struct Sums(Vec<f64>);

impl Sums {
    fn of(list: &[f64]) -> Self {
        let mut sum = 0.0;
        Self(
            std::iter::once(0.0)
                .chain(list.iter().map(|value| {
                    sum += value;
                    sum
                }))
                .collect(),
        )
    }

    fn mean(&self, from: isize, to: isize) -> f64 {
        let last = self.0.len() as isize - 1;
        let a = from.clamp(0, last);
        let b = (a + 1).max(to.min(last));
        if b <= last {
            (self.0[b as usize] - self.0[a as usize]) / (b - a) as f64
        } else {
            0.0
        }
    }
}

/// The seconds at which the floor comes back harder than it left. `pcm` is both sides of a song mixed into one, and bass
/// needs no more than five or six thousand samples a second. Takes a while for a long song: not for the thread that
/// draws. `stop` says that nobody wants to know any more.
pub fn drops(pcm: &[f32], rate: f64, stop: impl Fn() -> bool) -> Vec<f64> {
    let per = (rate * HOP).round().max(1.0) as usize;
    let each = per as f64 / rate;
    let count = pcm.len() / per;
    if (count as f64) * each < 20.0 {
        return vec![];
    }
    let k = 1.0 - (-std::f64::consts::TAU * 130.0 / rate).exp();
    let (mut a, mut b) = (0.0, 0.0);
    let (mut low, mut all) = (Vec::with_capacity(count), Vec::with_capacity(count));
    for hop in 0..count {
        if hop % 512 == 0 && stop() {
            return vec![];
        }
        let (mut bass, mut sum) = (0.0, 0.0);
        for i in 0..per {
            let value = f64::from(pcm[hop * per + i]);
            a += (value - a) * k;
            b += (a - b) * k;
            bass += b * b;
            sum += value * value;
        }
        low.push((bass / per as f64).sqrt());
        all.push((sum / per as f64).sqrt());
    }
    let (lows, alls) = (Sums::of(&low), Sums::of(&all));
    let s = |seconds: f64| (seconds / each).round() as isize;
    let count = count as isize;
    // What a full part of this song sounds like.
    let usual = |sums: &Sums| {
        let mut list: Vec<f64> = (0..).map(|i| i * s(1.0)).take_while(|i| i + s(4.0) < count).map(|i| sums.mean(i, i + s(4.0))).collect();
        list.sort_by(f64::total_cmp);
        list.get((list.len() as f64 * 0.85) as usize).copied().filter(|value| *value > 0.0).unwrap_or(1e-6)
    };
    let (full_low, full_all) = (usual(&lows), usual(&alls));
    if full_all < 1e-3 {
        return vec![];
    }
    let mut found: Vec<(isize, f64)> = vec![];
    for i in (s(6.0)..count - s(4.0)).step_by(2) {
        let (after, before) = (lows.mean(i, i + s(4.0)) / full_low, lows.mean(i - s(4.0), i - s(0.1)) / full_low);
        if after < 0.72 || before > after * 0.6 {
            continue;
        }
        found.push((i, after - before + 0.5 * (alls.mean(i, i + s(4.0)) - alls.mean(i - s(4.0), i - s(0.1))) / full_all));
    }
    found.sort_by(|x, y| y.1.total_cmp(&x.1));
    let near = |list: &[isize], at: isize, seconds: f64| list.iter().any(|other| (other - at).abs() < s(seconds));
    let most = |from: isize, to: isize, value: &dyn Fn(isize) -> f64| {
        let (mut best, mut top) = (from, f64::NEG_INFINITY);
        for i in from.max(3)..to.min(count - 4) {
            let now = value(i);
            if now > top {
                (best, top) = (i, now);
            }
        }
        best.clamp(3, count - 5)
    };
    // Where the two halves differ most, and then the very hit that half begins with.
    let half = s(1.4);
    let apart = |i: isize| (alls.mean(i, i + half) - alls.mean(i - half, i)) / full_all + (lows.mean(i, i + half) - lows.mean(i - half, i)) / full_low;
    let step = |list: &[f64], i: usize| list[i] + list[i + 1] - list[i - 1] - list[i - 2];
    let hit = |i: isize| step(&all, i as usize) / full_all + step(&low, i as usize) / full_low;
    let (mut kept, mut looked): (Vec<isize>, Vec<isize>) = (vec![], vec![]);
    for (middle, _) in found {
        if near(&looked, middle, 5.0) || near(&kept, middle, 14.0) {
            continue;
        }
        looked.push(middle);
        let edge = most(middle - s(3.6), middle + s(3.6), &apart);
        let mut best = most(edge - s(0.45), edge + s(0.3), &hit);
        // Not the hardest hit around there but the first hard one.
        let enough = hit(best) * 0.5;
        if let Some(first) = ((edge - s(0.45)).max(3)..best).find(|i| hit(*i) > enough) {
            best = first;
            while best + 1 < count - 4 && hit(best + 1) > hit(best) {
                best += 1;
            }
        }
        if !near(&kept, best, 14.0) {
            kept.push(best);
        }
    }
    kept.sort_unstable();
    kept.into_iter().map(|hop| (hop as f64 * each * 100.0).round() / 100.0).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 5512.5;

    fn song(seconds: f64, bass: impl Fn(f64) -> f64) -> Vec<f32> {
        (0..(seconds * RATE) as usize)
            .map(|i| {
                let t = i as f64 / RATE;
                let since = t % 0.5;
                let kick = (since * 55.0 * std::f64::consts::TAU).sin() * (-since * 6.0).exp() * bass(t);
                (kick * 0.7 + (t * 900.0).sin() * 0.05) as f32
            })
            .collect()
    }

    #[test]
    fn hears_the_floor_come_back() {
        let pcm = song(90.0, |t| if (30.0..40.0).contains(&t) || (60.0..70.0).contains(&t) { 0.0 } else { 1.0 });
        let found = drops(&pcm, RATE, || false);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!((found[0] - 40.0).abs() < 0.1 && (found[1] - 70.0).abs() < 0.1, "{found:?}");
    }

    #[test]
    fn a_flat_song_has_none() {
        let pcm = song(60.0, |_| 1.0);
        assert!(drops(&pcm, RATE, || false).is_empty());
        assert!(drops(&[], RATE, || false).is_empty());
        assert!(drops(&pcm, RATE, || true).is_empty());
    }
}
