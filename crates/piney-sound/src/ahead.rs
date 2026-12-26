//! Sound made ahead of the device ([`Mixing`]). A thread of its own renders
//! it, block by block, into a ring; the device's callback only takes what is
//! ready ([`Ready`]). So the callback never waits for the game, which holds
//! the mixer for each of its sound calls and for a save state's copy, nor
//! allocates: what it is asked for is there, or it is not.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::thread::{JoinHandle, Thread};
use std::time::Duration;

/// The most frames rendered at once, 5 ms at 48 kHz: the mixer is held for
/// one block at a time, so the game never waits for more.
pub(crate) const BLOCK: usize = 240;
/// The frames the ring has room for, a third of a second at 48 kHz: more
/// than any device asks for at once, twice over.
const ROOM: usize = 1 << 14;
/// The most of the device's own periods kept ready.
const MOST_PERIODS: usize = 4;
/// How long the mixing thread sleeps when nothing is taken: a device that
/// went away.
const IDLE: Duration = Duration::from_millis(100);

/// The frames between the two threads. Each index has one writer: what is put
/// in is the mixing thread's, what is taken the callback's.
struct Ring {
    /// A frame each, the left sample's bits above the right's.
    frames: Box<[AtomicU64]>,
    /// Frames put in since the start, and taken.
    put: AtomicUsize,
    taken: AtomicUsize,
    /// How many are to be ready.
    wanted: AtomicUsize,
    /// Calls that found too few, each a gap in the sound; the first ones are
    /// not counted.
    dry: AtomicUsize,
    closed: AtomicBool,
}

impl Ring {
    fn ready(&self) -> usize {
        self.put.load(Ordering::Acquire).wrapping_sub(self.taken.load(Ordering::Acquire))
    }

    fn slot(&self, n: usize) -> &AtomicU64 {
        &self.frames[n % ROOM]
    }

    fn put(&self, frames: &[[f32; 2]]) {
        let at = self.put.load(Ordering::Relaxed);
        for (i, [l, r]) in frames.iter().enumerate() {
            let bits = u64::from(l.to_bits()) << 32 | u64::from(r.to_bits());
            self.slot(at.wrapping_add(i)).store(bits, Ordering::Relaxed);
        }
        self.put.store(at.wrapping_add(frames.len()), Ordering::Release);
    }

    fn take(&self, count: usize, mut frame: impl FnMut(usize, [f32; 2])) {
        let at = self.taken.load(Ordering::Relaxed);
        for i in 0..count {
            let bits = self.slot(at.wrapping_add(i)).load(Ordering::Relaxed);
            frame(i, [(bits >> 32) as u32, bits as u32].map(f32::from_bits));
        }
        self.taken.store(at.wrapping_add(count), Ordering::Release);
    }
}

/// The callback's end: what the mixing thread has ready.
pub(crate) struct Ready {
    ring: Arc<Ring>,
    mixing: Thread,
    /// The most frames asked for at once: the device's period.
    period: usize,
    /// How many of them are kept ready: one more each time that was too few.
    periods: usize,
    /// Frames asked for so far; the first tenth of a second fills the device's
    /// own buffer, faster than it plays.
    asked: usize,
    settled: usize,
}

impl Ready {
    /// The next `count` frames to `frame`, fewer when fewer are ready; what
    /// is missing is not made up for.
    pub(crate) fn take(&mut self, count: usize, frame: impl FnMut(usize, [f32; 2])) {
        let ready = self.ring.ready();
        self.ring.take(count.min(ready), frame);
        self.asked = self.asked.saturating_add(count);
        if ready < count && self.asked > self.settled {
            self.periods = (self.periods + 1).min(MOST_PERIODS);
            self.ring.dry.fetch_add(1, Ordering::Relaxed);
        }
        self.period = self.period.max(count);
        self.ring.wanted.store((self.period * self.periods).min(ROOM), Ordering::Relaxed);
        self.mixing.unpark();
    }
}

/// The mixing thread, ended when this is dropped.
pub(crate) struct Mixing {
    ring: Arc<Ring>,
    thread: Option<JoinHandle<()>>,
}

impl Mixing {
    /// `render` called on a thread for each block, at `rate` frames a second,
    /// from the callback's first call on.
    pub(crate) fn start(
        rate: u32,
        render: impl FnMut(&mut [[f32; 2]]) + Send + 'static,
    ) -> std::io::Result<(Mixing, Ready)> {
        let ring = Arc::new(Ring {
            frames: (0..ROOM).map(|_| AtomicU64::new(0)).collect(),
            put: AtomicUsize::new(0),
            taken: AtomicUsize::new(0),
            wanted: AtomicUsize::new(0),
            dry: AtomicUsize::new(0),
            closed: AtomicBool::new(false),
        });
        let filled = ring.clone();
        let thread = std::thread::Builder::new().name("sound".into()).spawn(move || fill(&filled, render))?;
        let mixing = thread.thread().clone();
        let settled = rate as usize / 10;
        let ready = Ready { ring: ring.clone(), mixing, period: 0, periods: 1, asked: 0, settled };
        Ok((Mixing { ring, thread: Some(thread) }, ready))
    }
}

impl Drop for Mixing {
    fn drop(&mut self) {
        self.ring.closed.store(true, Ordering::Release);
        if let Some(t) = self.thread.take() {
            t.thread().unpark();
            // It panicked: said by then, and there is no sound to end.
            let _ = t.join();
        }
    }
}

/// The mixing thread: `ring` kept as full as wanted until it is closed. It is
/// the one that says when the device ran dry, as the callback may not wait.
fn fill(ring: &Ring, mut render: impl FnMut(&mut [[f32; 2]])) {
    let mut block = [[0.0; 2]; BLOCK];
    let mut said = 0;
    while !ring.closed.load(Ordering::Acquire) {
        let dry = ring.dry.load(Ordering::Relaxed);
        if dry != said {
            said = dry;
            tracing::debug!(
                "the sound ran dry, {dry} times so far; {} frames are kept ready",
                ring.wanted.load(Ordering::Relaxed)
            );
        }
        let missing = ring.wanted.load(Ordering::Relaxed).saturating_sub(ring.ready());
        if missing == 0 {
            std::thread::park_timeout(IDLE);
            continue;
        }
        let block = &mut block[..missing.min(BLOCK)];
        render(block);
        ring.put(block);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;
    use std::time::Instant;

    use super::*;

    /// Frame n is (n, -n).
    fn counting() -> impl FnMut(&mut [[f32; 2]]) + Send + 'static {
        let mut n = 0;
        move |block| {
            for frame in block {
                *frame = [n as f32, -(n as f32)];
                n += 1;
            }
        }
    }

    /// Wait until `count` frames are ready: a second is more than enough.
    fn wait(ready: &Ready, count: usize) {
        let began = Instant::now();
        while ready.ring.ready() < count {
            assert!(began.elapsed() < Duration::from_secs(10), "{} of {count} ready", ready.ring.ready());
            std::thread::sleep(Duration::from_micros(200));
        }
    }

    fn take(ready: &mut Ready, count: usize) -> Vec<[f32; 2]> {
        let mut got = Vec::new();
        ready.take(count, |i, frame| {
            assert_eq!(i, got.len());
            got.push(frame);
        });
        got
    }

    #[test]
    fn every_frame_is_taken_once_and_in_order() {
        let (_mixing, mut ready) = Mixing::start(48_000, counting()).unwrap();
        // The first call finds nothing: it says how much is wanted.
        assert!(take(&mut ready, 1024).is_empty());
        let mut got = Vec::new();
        // Past the ring's end and round, in uneven parts.
        for n in [1024, 1, 513, 1023, 700].into_iter().cycle().take(100) {
            wait(&ready, n);
            got.extend(take(&mut ready, n));
        }
        assert!(got.len() > 3 * ROOM);
        assert!(got.iter().enumerate().all(|(n, f)| *f == [n as f32, -(n as f32)]));
    }

    /// While the game holds the mixer the callback takes what there is and is
    /// gone; what it did not get comes after, none left out.
    #[test]
    fn a_held_mixer_does_not_hold_the_callback() {
        let mixer = Arc::new(Mutex::new(counting()));
        let locked = mixer.clone();
        let (_mixing, mut ready) = Mixing::start(48_000, move |b| locked.lock().unwrap()(b)).unwrap();
        take(&mut ready, 512);
        wait(&ready, 512);
        let held = mixer.lock().unwrap();
        assert_eq!(take(&mut ready, 512).len(), 512);
        assert!(take(&mut ready, 512).is_empty());
        drop(held);
        wait(&ready, 512);
        assert_eq!(take(&mut ready, 512)[0], [512.0, -512.0]);
    }

    /// One period is kept ready; two once that was too few, but not for the
    /// first calls, which fill the device's own buffer.
    #[test]
    fn running_dry_keeps_more_ready() {
        let mixer = Arc::new(Mutex::new(counting()));
        let locked = mixer.clone();
        let (_mixing, mut ready) = Mixing::start(48_000, move |b| locked.lock().unwrap()(b)).unwrap();
        let wanted = |r: &Ready| r.ring.wanted.load(Ordering::Relaxed);
        let dry = |ready: &mut Ready| {
            wait(ready, 512);
            let _held = mixer.lock().unwrap();
            take(ready, 512);
            assert!(take(ready, 512).is_empty());
        };
        take(&mut ready, 512);
        dry(&mut ready);
        assert_eq!(wanted(&ready), 512);
        for _ in 0..10 {
            wait(&ready, 512);
            take(&mut ready, 512);
        }
        assert_eq!(wanted(&ready), 512);
        dry(&mut ready);
        assert_eq!((wanted(&ready), ready.ring.dry.load(Ordering::Relaxed)), (1024, 1));
    }

    #[test]
    fn dropped_it_ends_its_thread() {
        let alive = Arc::new(());
        let on_thread = alive.clone();
        let (mixing, ready) = Mixing::start(48_000, move |_| assert!(Arc::strong_count(&on_thread) > 0)).unwrap();
        drop(ready);
        drop(mixing);
        assert_eq!(Arc::strong_count(&alive), 1);
    }
}
