//! The last moments of a sound, kept for whoever looks at them.

use stage::Frame;

/// The most samples anybody looks back at the usual rates.
pub const LONGEST: usize = 4096;

/// The last samples of a sound, left and right, however they come in.
#[derive(Clone)]
pub struct Tail {
    left: Vec<f32>,
    right: Vec<f32>,
    at: usize,
    /// How many samples ever came in.
    pub count: u64,
    /// How often it was forgotten.
    begun: u32,
}

impl Tail {
    pub fn new(size: usize) -> Self {
        Self { left: vec![0.0; size], right: vec![0.0; size], at: 0, count: 0, begun: 0 }
    }

    /// A driver that hands over a broken number means silence by it. One of them would stay in every average for good.
    pub fn push(&mut self, left: f32, right: f32) {
        let sane = |value: f32| if value.is_finite() { value.clamp(-4.0, 4.0) } else { 0.0 };
        self.left[self.at] = sane(left);
        self.right[self.at] = sane(right);
        self.at = (self.at + 1) % self.left.len();
        self.count += 1;
    }

    /// Pairs of left and right.
    pub fn extend(&mut self, pairs: &[f32]) {
        for pair in pairs.chunks_exact(2) {
            self.push(pair[0], pair[1]);
        }
    }

    /// Everything that came into `other` since the last time. So whoever looks at a sound keeps the other from waiting
    /// for no longer than it takes to copy what is new.
    pub fn catch_up(&mut self, other: &Self) {
        let fresh = other.count.wrapping_sub(self.count);
        if other.begun != self.begun || fresh > self.left.len().min(other.left.len()) as u64 {
            self.clone_from(other);
            return;
        }
        for by in (0..fresh as usize).rev() {
            self.push(other.left(by) as f32, other.right(by) as f32);
        }
    }

    /// For a sound that is not handed over and can only be looked at: `left` and `right` are the last moments of it, and
    /// about so many of them should be new. Browsers are a little off with that, by whole blocks, so what was heard last
    /// is looked for in there, and what comes after it is new.
    pub fn follow(&mut self, left: &[f32], right: &[f32], about: usize) {
        const BLOCK: usize = 128;
        const MARK: usize = 24;
        let size = left.len().min(right.len());
        let known = |fresh: usize| {
            fresh + MARK <= size
                && (0..MARK).all(|by| {
                    let at = size - 1 - fresh - by;
                    f64::from(left[at]) == self.left(by) && f64::from(right[at]) == self.right(by)
                })
        };
        let near = (0..=16).flat_map(|blocks| [about.checked_sub(blocks * BLOCK), Some(about + blocks * BLOCK)]).flatten();
        let fresh = near.into_iter().find(|fresh| known(*fresh)).unwrap_or(about.min(size));
        for at in size - fresh..size {
            self.push(left[at], right[at]);
        }
    }

    pub fn forget(&mut self) {
        self.left.fill(0.0);
        self.right.fill(0.0);
        self.begun += 1;
    }

    /// The sample so many from the end, 0 for the newest.
    fn back(side: &[f32], at: usize, by: usize) -> f64 {
        f64::from(side[(at + side.len() - 1 - by) % side.len()])
    }
    fn left(&self, by: usize) -> f64 {
        Self::back(&self.left, self.at, by)
    }
    fn right(&self, by: usize) -> f64 {
        Self::back(&self.right, self.at, by)
    }
    pub(crate) fn both(&self, by: usize) -> f64 {
        (self.left(by) + self.right(by)) * 0.5
    }

    /// How many samples it remembers.
    pub fn holds(&self) -> usize {
        self.left.len()
    }

    /// Fills in the shape of the last `count` samples.
    pub(crate) fn draw(&self, frame: &mut Frame, count: usize) {
        let stride = count / frame.wave.len();
        for i in 0..frame.wave.len() {
            frame.wave[i] = self.both(count - 1 - i * stride) as f32;
            frame.left[i] = self.left(frame.left.len() - 1 - i) as f32;
            frame.right[i] = self.right(frame.right.len() - 1 - i) as f32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_looks_catches_up_with_what_came_in() {
        let (mut sound, mut mine) = (Tail::new(64), Tail::new(64));
        let same = |a: &Tail, b: &Tail| (0..64).all(|by| a.left(by) == b.left(by) && a.right(by) == b.right(by)) && a.count == b.count;
        for (n, many) in [10, 0, 50, 64, 200, 3].into_iter().enumerate() {
            (0..many).for_each(|i| sound.push((n * 1000 + i) as f32, -(i as f32)));
            mine.catch_up(&sound);
            assert!(same(&sound, &mine), "after {many}");
        }
        sound.forget();
        mine.catch_up(&sound);
        assert!(same(&sound, &mine));
    }

    #[test]
    fn a_broken_sample_is_silence_and_goes_no_further() {
        let mut tail = Tail::new(8);
        tail.extend(&[f32::NAN, 0.5, f32::INFINITY, f32::NEG_INFINITY, 1e30, -1e30, 1.3, -0.2]);
        let sides: Vec<[f64; 2]> = (0..4).rev().map(|by| [tail.left(by), tail.right(by)]).collect();
        assert_eq!(sides[..3], [[0.0, 0.5], [0.0, 0.0], [4.0, -4.0]]);
        // What is only a little too loud stays as it is.
        assert_eq!(sides[3], [f64::from(1.3f32), f64::from(-0.2f32)]);
    }

    #[test]
    fn a_sound_that_is_only_looked_at_is_heard_once() {
        // A browser shows the last 4096 samples, and its clock is off by a block or three.
        let sound: Vec<f32> = (0..60_000).map(|i| (f64::from(i) * f64::from(i) * 0.001).sin() as f32).collect();
        let (mut tail, mut at) = (Tail::new(16_384), 4096);
        tail.follow(&sound[..at], &sound[..at], 4096);
        for (n, off) in [0i64, 128, -128, 384, 0, -256, 128].into_iter().cycle().take(60).enumerate() {
            let fresh = 128 * (4 + n % 5);
            at += fresh;
            tail.follow(&sound[at - 4096..at], &sound[at - 4096..at], (fresh as i64 + off).max(0) as usize);
            assert_eq!(tail.count, at as u64);
        }
        assert!((0..16_384).all(|by| tail.left(by) == f64::from(sound[at - 1 - by])));
        // Silence is alike everywhere: then the clock is all there is.
        let still = [0.0; 4096];
        tail.follow(&still, &still, 4096);
        tail.follow(&still, &still, 800);
        assert_eq!(tail.count, at as u64 + 4896);
    }
}
