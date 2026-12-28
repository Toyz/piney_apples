//! Not the game's: the frame rate cap, the `fps_cap` setting. Pictures begin on
//! a beat of so many a second. What one takes to draw and to show is part of
//! its beat and not put on top of it.

use std::time::{Duration, Instant};

/// When the next picture may begin.
#[derive(Clone, Copy, Debug)]
pub struct FrameCap(Instant);

impl FrameCap {
    pub fn new(now: Instant) -> FrameCap {
        FrameCap(now)
    }

    /// What there is to wait for `now`, with a cap of so many a second; 0 is
    /// none.
    pub fn wait(&self, cap: u32, now: Instant) -> Option<Instant> {
        (cap > 0 && now < self.0).then_some(self.0)
    }

    /// A picture begins `now`. The next is a beat after the time this one was
    /// for, so that waking a little late each time does not add up. One that
    /// is more than a beat late begins a new one: what was missed is not made
    /// up for.
    pub fn begin(&mut self, cap: u32, now: Instant) {
        let beat = Duration::from_secs(1).checked_div(cap).unwrap_or_default();
        self.0 = (self.0 + beat).max(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pictures begun in ten seconds, each taking `work`, the wait for
    /// each `late` over.
    fn pictures(cap: u32, work: Duration, late: Duration) -> u32 {
        let start = Instant::now();
        let (mut now, mut next, mut n) = (start, FrameCap::new(start), 0);
        while now < start + Duration::from_secs(10) {
            if let Some(until) = next.wait(cap, now) {
                now = until + late;
            }
            next.begin(cap, now);
            n += 1;
            now += work;
        }
        n
    }

    #[test]
    fn a_cap_is_what_it_says() {
        let [short, long, late] = [2000, 17_600, 500].map(Duration::from_micros);
        for cap in [30, 60, 90, 120, 144, 240] {
            let n = pictures(cap, short, late);
            assert!(n.abs_diff(cap * 10) <= 1, "{cap}: {n}");
        }
        // No more than it can draw, and no fewer.
        for cap in [0, 60, 120, 240] {
            assert_eq!(pictures(cap, long, late), 569, "{cap}");
        }
    }

    #[test]
    fn what_was_missed_is_not_made_up_for() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut next = FrameCap::new(start);
        next.begin(100, start);
        assert_eq!((next.wait(100, start), next.wait(0, start)), (Some(at(10)), None));
        // Half a second away: one at once, and then on the new beat.
        next.begin(100, at(500));
        assert_eq!(next.wait(100, at(500)), None);
        next.begin(100, at(502));
        assert_eq!(next.wait(100, at(502)), Some(at(510)));
    }
}
