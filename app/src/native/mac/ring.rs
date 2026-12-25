//! Sound on its way between a thread of Waveline's and one of the Mac's. The Mac's must never be kept waiting, so one
//! side only writes and the other only reads, and neither ever waits for the other.

use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicUsize, Ordering};

/// How many frames can wait: more than a second at any speed sound has.
const ROOM: usize = 1 << 18;

pub struct Ring {
    frames: Box<[UnsafeCell<[f32; 2]>]>,
    /// How many were ever written, and how many were ever read.
    wrote: AtomicUsize,
    read: AtomicUsize,
    /// Everything before this one is to be forgotten.
    skip: AtomicUsize,
}

// SAFETY: a frame is written before the count that lets the other side read it goes up, and never touched again.
unsafe impl Sync for Ring {}

impl Ring {
    pub fn new() -> Self {
        let frames = (0..ROOM).map(|_| UnsafeCell::new([0.0; 2])).collect();
        Self { frames, wrote: AtomicUsize::new(0), read: AtomicUsize::new(0), skip: AtomicUsize::new(0) }
    }

    /// Where the next one is read from.
    fn at(&self) -> usize {
        self.read.load(Ordering::Acquire).max(self.skip.load(Ordering::Acquire))
    }

    /// How many wait.
    pub fn left(&self) -> usize {
        self.wrote.load(Ordering::Acquire).saturating_sub(self.at())
    }

    /// Takes as many as there is room for. Only one thread may ever call this.
    pub fn write(&self, frames: impl ExactSizeIterator<Item = [f32; 2]>) {
        let wrote = self.wrote.load(Ordering::Relaxed);
        let count = frames.len().min(ROOM - wrote.saturating_sub(self.at()).min(ROOM));
        for (i, frame) in frames.take(count).enumerate() {
            // SAFETY: nobody reads this one before the count below says it is there.
            unsafe { *self.frames[(wrote + i) % ROOM].get() = frame };
        }
        self.wrote.store(wrote + count, Ordering::Release);
    }

    /// Hands over what waits, at most as many as `most`. Only one thread may ever call this, another than the one that
    /// writes.
    pub fn read(&self, most: usize, mut take: impl FnMut([f32; 2])) -> usize {
        let at = self.at();
        let count = self.wrote.load(Ordering::Acquire).saturating_sub(at).min(most);
        for i in 0..count {
            // SAFETY: everything below `wrote` has been written and stays as it is.
            take(unsafe { *self.frames[(at + i) % ROOM].get() });
        }
        self.read.store(at + count, Ordering::Release);
        count
    }

    /// Forgets what waits. For the side that writes.
    pub fn forget(&self) {
        self.skip.store(self.wrote.load(Ordering::Acquire), Ordering::Release);
    }
}
