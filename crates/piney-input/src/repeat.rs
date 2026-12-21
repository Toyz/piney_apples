//! `CurRepeat(key)`, the cursor's key repeat every menu task carries its
//! own copy of (the desktop's mail, news, data, access and audio apps,
//! INF DESKTOP.PRG's mail at 0x00409230; the name entry at 0x0041a4e0;
//! the demo's opening and data load, 0x00403710): a push moves at once,
//! a release restarts the wait, and a held key moves on its 30th repeat
//! frame, then every 7th (the count restarts at 2 and moves at 9).

use crate::Pad;

/// The first move of a held key: its 30th repeat frame.
pub const REPEAT_FIRST: i16 = 30;
/// The later moves: each time the count reaches 9.
pub const REPEAT_NEXT: i16 = 9;
/// Where the count restarts after a move.
pub const REPEAT_RESTART: i16 = 2;

/// The pad's edges a repeat reads: pushed, released, repeating.
pub trait Edges {
    fn push(&self) -> u32;
    fn unpush(&self) -> u32;
    fn repeat(&self) -> u32;
}

impl Edges for Pad {
    fn push(&self) -> u32 {
        self.push.bits()
    }
    fn unpush(&self) -> u32 {
        self.unpush.bits()
    }
    fn repeat(&self) -> u32 {
        self.repeat.bits()
    }
}

/// The width of a task's flag and count: `int` in the desktop apps,
/// `short` in the name entry and the demo. The count wraps at it.
pub trait Count: Copy + Eq + From<i16> {
    fn up(self) -> Self;
}

impl Count for i16 {
    fn up(self) -> i16 {
        self.wrapping_add(1)
    }
}

impl Count for i32 {
    fn up(self) -> i32 {
        self.wrapping_add(1)
    }
}

/// A task's `pushflg`, `pushcnt` and `RepeatCount`. Some tasks also use
/// the flag and count on their own (the news's `WebMove`), so they stay
/// open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CurRepeat<C = i32> {
    /// Set by a push, cleared by a release.
    pub push_flg: C,
    /// The held key's repeat frames; one count for every key.
    pub push_cnt: C,
    /// The count the next move waits for.
    pub repeat_count: i16,
}

impl<C: Count> Default for CurRepeat<C> {
    fn default() -> Self {
        CurRepeat { push_flg: C::from(0), push_cnt: C::from(0), repeat_count: REPEAT_FIRST }
    }
}

impl<C: Count> CurRepeat<C> {
    /// `CurRepeat(key)`: whether `key` moves the cursor this frame.
    pub fn step(&mut self, e: &impl Edges, key: u32) -> bool {
        self.step_except(e, key, 0)
    }

    /// `CurRepeat(key)` where the buttons of `no_repeat` move only when
    /// pushed (the demo's data load holds OK and cancel out of it).
    pub fn step_except(&mut self, e: &impl Edges, key: u32, no_repeat: u32) -> bool {
        if e.push() & key != 0 {
            self.push_flg = C::from(1);
            return true;
        }
        if e.unpush() & key != 0 {
            self.repeat_count = REPEAT_FIRST;
            self.push_flg = C::from(0);
            return false;
        }
        if e.repeat() & key == 0 || no_repeat & key != 0 {
            return false;
        }
        self.push_cnt = self.push_cnt.up();
        if self.push_cnt == C::from(self.repeat_count) {
            self.repeat_count = REPEAT_NEXT;
            self.push_cnt = C::from(REPEAT_RESTART);
            return true;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Held(u32);

    impl Edges for Held {
        fn push(&self) -> u32 {
            0
        }
        fn unpush(&self) -> u32 {
            0
        }
        fn repeat(&self) -> u32 {
            self.0
        }
    }

    /// Held, the key moves on frame 30, then every 7 frames.
    #[test]
    fn held_moves_at_30_then_every_7() {
        let mut r = CurRepeat::<i16>::default();
        let moves: Vec<u32> = (1..=50).filter(|_| r.step(&Held(0x10), 0x10)).collect();
        assert_eq!(moves, [30, 37, 44]);
        let mut r = CurRepeat::<i32>::default();
        assert!(!(1..=50).any(|_| r.step_except(&Held(0x10), 0x10, 0x10)));
        assert_eq!(r.push_cnt, 0);
    }
}
