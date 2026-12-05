//! The runaway-input guard: only movement away from where a control rests
//! is input. An axis's rest is what it holds when its pad is first seen:
//! near the centre, or not reported (gilrs knows an axis only from its
//! first event, a move), it is centred and read as it is; at an end (a
//! trigger at -1 under a wrong mapping, a virtual pad's stale stick) it is
//! read from there until it has sat near the centre for [`SETTLE`]. A hat
//! is switches, which cannot drift: always centred. A button down when its
//! pad is first seen counts once it has been let go.

use std::time::{Duration, Instant};

use piney_input::Buttons;

use crate::pads::reading::{Axis, Reading};

/// Near enough the centre to be a centred axis.
pub const SLACK: f32 = 0.25;
/// Far enough out to be an axis resting at an end.
pub const END: f32 = 0.9;
/// How long an axis resting at an end sits near the centre before it is
/// taken for a centred one.
pub const SETTLE: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq)]
enum Rest {
    Centre,
    /// At an end; since when it has sat near the centre, if it has.
    End {
        at: f32,
        centred: Option<Instant>,
    },
}

/// A pad's input after the guard: what the reader takes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    pub buttons: Buttons,
    pub tapped: Buttons,
    /// By [`Axis`].
    pub axes: [f32; 6],
    pub triggers: [f32; 2],
}

/// What the guard learnt of a pad, for the log.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Learnt {
    RestsAt(Axis, f32),
    Centred(Axis),
    HeldAtStart(Buttons),
}

impl std::fmt::Display for Learnt {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Learnt::RestsAt(a, v) => write!(f, "{} rests at {v:+.3}: read from there", a.name()),
            Learnt::Centred(a) => write!(f, "{} has sat at the centre: read as centred", a.name()),
            Learnt::HeldAtStart(b) => write!(f, "buttons {:04x} down when first seen: ignored until let go", b.bits()),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Guard {
    rest: [Rest; 6],
    masked: Buttons,
    seen: bool,
}

impl Default for Guard {
    fn default() -> Guard {
        Guard { rest: [Rest::Centre; 6], masked: Buttons::NONE, seen: false }
    }
}

impl Guard {
    /// `r` through the guard; what it learnt goes to `learnt`.
    pub fn apply(&mut self, r: &Reading, now: Instant, learnt: &mut Vec<Learnt>) -> Input {
        if !self.seen {
            self.seen = true;
            self.masked = r.buttons;
            if !r.buttons.is_empty() {
                learnt.push(Learnt::HeldAtStart(r.buttons));
            }
            for (axis, (rest, v)) in Axis::ALL.into_iter().zip(self.rest.iter_mut().zip(r.axes)) {
                if let Some(at) = v.filter(|v| v.abs() >= END && !axis.is_hat()) {
                    *rest = Rest::End { at, centred: None };
                    learnt.push(Learnt::RestsAt(axis, at));
                }
            }
        }
        self.masked = self.masked & r.buttons;
        let mut axes = [0.0; 6];
        for (i, axis) in Axis::ALL.into_iter().enumerate() {
            let Some(v) = r.axes[i] else { continue };
            let rest = &mut self.rest[i];
            // Near the centre an axis reads as it is, whatever its rest: a
            // stick whose first report was a push does not pull the other
            // way once let go.
            axes[i] = match *rest {
                Rest::End { at, .. } if v.abs() > SLACK => {
                    *rest = Rest::End { at, centred: None };
                    (v - at).clamp(-1.0, 1.0)
                }
                Rest::End { at, centred } => {
                    let since = centred.unwrap_or(now);
                    *rest = if now.duration_since(since) >= SETTLE {
                        learnt.push(Learnt::Centred(axis));
                        Rest::Centre
                    } else {
                        Rest::End { at, centred: Some(since) }
                    };
                    v
                }
                Rest::Centre => v,
            };
        }
        Input { buttons: r.buttons & !self.masked, tapped: r.tapped & !self.masked, axes, triggers: r.triggers }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(buttons: Buttons, axes: [Option<f32>; 6]) -> Reading {
        Reading { buttons, tapped: buttons, axes, triggers: [0.0; 2] }
    }

    /// A trigger resting at -1 that a wrong mapping calls the left stick's
    /// y: never read as a push, only its travel from -1 is.
    #[test]
    fn a_trigger_resting_at_minus_one() {
        let t0 = Instant::now();
        let mut g = Guard::default();
        let mut learnt = Vec::new();
        let at_rest = reading(Buttons::NONE, [None, Some(-1.0), None, None, None, None]);
        assert_eq!(g.apply(&at_rest, t0, &mut learnt).axes[1], 0.0);
        assert_eq!(learnt, [Learnt::RestsAt(Axis::LeftY, -1.0)]);
        let half = reading(Buttons::NONE, [None, Some(-0.5), None, None, None, None]);
        assert_eq!(g.apply(&half, t0, &mut learnt).axes[1], 0.5);
        assert_eq!(g.apply(&at_rest, t0, &mut learnt).axes[1], 0.0);
    }

    /// A centred stick reads as it is, its small offset kept.
    #[test]
    fn a_centred_stick_is_untouched() {
        let mut g = Guard::default();
        let mut learnt = Vec::new();
        let now = Instant::now();
        for v in [0.0078, 0.5, -1.0, 0.0] {
            let r = reading(Buttons::NONE, [Some(v), Some(-v), None, None, None, None]);
            let i = g.apply(&r, now, &mut learnt);
            assert_eq!((i.axes[0], i.axes[1]), (v, -v));
        }
        assert!(learnt.is_empty());
    }

    /// A stick whose first report was a push to the end (a virtual pad's
    /// stick jumps): that push is lost, the centre reads as the centre (no
    /// pull the other way), and after a second there it is a centred stick.
    #[test]
    fn an_end_rest_that_was_a_push() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut g = Guard::default();
        let mut learnt = Vec::new();
        let x = |v| reading(Buttons::NONE, [Some(v), None, None, None, None, None]);
        assert_eq!(g.apply(&x(1.0), at(0), &mut learnt).axes[0], 0.0);
        assert_eq!(g.apply(&x(0.0), at(100), &mut learnt).axes[0], 0.0);
        assert_eq!(g.apply(&x(-1.0), at(500), &mut learnt).axes[0], -1.0, "pushed the other way: a push");
        assert_eq!(g.apply(&x(0.1), at(600), &mut learnt).axes[0], 0.1);
        assert_eq!(g.apply(&x(1.0), at(900), &mut learnt).axes[0], 0.0, "back at its rest");
        assert_eq!(g.apply(&x(0.0), at(1000), &mut learnt).axes[0], 0.0);
        assert_eq!(g.apply(&x(0.0), at(2000), &mut learnt).axes[0], 0.0);
        assert_eq!(g.apply(&x(1.0), at(2100), &mut learnt).axes[0], 1.0);
        assert_eq!(learnt, [Learnt::RestsAt(Axis::LeftX, 1.0), Learnt::Centred(Axis::LeftX)]);
    }

    /// The DualSense through gilrs (a user's log): no axis is known at
    /// connect, and the D-pad's first press is the hat's first value. It is
    /// a press at once, each way, and the guard learns nothing.
    #[test]
    fn a_hat_first_reported_by_a_press() {
        let t0 = Instant::now();
        let at = |ms| t0 + Duration::from_millis(ms);
        let mut g = Guard::default();
        let mut learnt = Vec::new();
        let hat = |x, y| reading(Buttons::NONE, [None, None, None, None, x, y]);
        assert_eq!(g.apply(&hat(None, None), at(0), &mut learnt).axes[4..], [0.0, 0.0]);
        assert_eq!(g.apply(&hat(Some(-1.0), None), at(2000), &mut learnt).axes[4..], [-1.0, 0.0]);
        assert_eq!(g.apply(&hat(Some(0.0), None), at(2100), &mut learnt).axes[4..], [0.0, 0.0]);
        assert_eq!(g.apply(&hat(Some(0.0), Some(1.0)), at(5000), &mut learnt).axes[4..], [0.0, 1.0]);
        assert_eq!(g.apply(&hat(Some(-1.0), Some(1.0)), at(5100), &mut learnt).axes[4..], [-1.0, 1.0]);
        assert!(learnt.is_empty());
    }

    /// A hat held at connect is a press too: switches do not drift.
    #[test]
    fn a_hat_never_rests_at_an_end() {
        let now = Instant::now();
        let mut g = Guard::default();
        let mut learnt = Vec::new();
        let r = reading(Buttons::NONE, [None, None, None, None, Some(1.0), Some(-1.0)]);
        assert_eq!(g.apply(&r, now, &mut learnt).axes[4..], [1.0, -1.0]);
        assert!(learnt.is_empty());
    }

    /// A stick unreported at connect: its first value, at an end, is a push.
    #[test]
    fn a_stick_first_reported_after_connect() {
        let now = Instant::now();
        let mut g = Guard::default();
        let mut learnt = Vec::new();
        let x = |v| reading(Buttons::NONE, [v, None, None, None, None, None]);
        assert_eq!(g.apply(&x(None), now, &mut learnt).axes[0], 0.0);
        assert_eq!(g.apply(&x(Some(1.0)), now, &mut learnt).axes[0], 1.0);
        assert_eq!(g.apply(&x(Some(0.0)), now, &mut learnt).axes[0], 0.0);
        assert!(learnt.is_empty());
    }

    /// A button down at first sight (a stale state, a press carried in from
    /// the launcher) counts only once let go and pressed again.
    #[test]
    fn a_button_held_at_first_sight() {
        let now = Instant::now();
        let mut g = Guard::default();
        let mut learnt = Vec::new();
        let none = [None; 6];
        assert_eq!(g.apply(&reading(Buttons::DOWN, none), now, &mut learnt).buttons, Buttons::NONE);
        assert_eq!(g.apply(&reading(Buttons::DOWN | Buttons::CROSS, none), now, &mut learnt).buttons, Buttons::CROSS);
        assert_eq!(g.apply(&reading(Buttons::NONE, none), now, &mut learnt).buttons, Buttons::NONE);
        assert_eq!(g.apply(&reading(Buttons::DOWN, none), now, &mut learnt).buttons, Buttons::DOWN);
        assert_eq!(learnt, [Learnt::HeldAtStart(Buttons::DOWN)]);
    }
}
