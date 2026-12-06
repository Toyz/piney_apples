//! Every pad seen, through gilrs, HID and XInput, as one source: which pad
//! is read. XInput gives no ids, so its pads are never twins.
//! - Twins (the same vendor and product on both paths) are one pad, read
//!   through gilrs when it knows the mapping, else HID; the other stands by
//!   and takes over only if its twin does not follow its input ([`FOLLOW`]).
//! - The active pad is read; another takes over at once while it is at
//!   rest, else only if it does not follow within [`FOLLOW`]: a mirroring
//!   virtual pad never fights, a frozen one gives way. None active: the first.

use std::time::{Duration, Instant};

use piney_input::Buttons;

use crate::pads::guard::{Guard, Input, Learnt};
use crate::pads::reading::Reading;

/// How long a pad has to follow another's input to count as moving with it.
pub const FOLLOW: Duration = Duration::from_millis(100);
/// How recent a pad's change must be for it to take over: a pad frozen
/// holding a direction never does.
pub const FRESH: Duration = Duration::from_millis(500);

/// A pad by path: gilrs's id, or the HID or XInput reader's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PadKey {
    Gilrs(usize),
    Hid(u32),
    XInput(u32),
}

impl std::fmt::Display for PadKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PadKey::Gilrs(n) => write!(f, "gilrs {n}"),
            PadKey::Hid(n) => write!(f, "hid {n}"),
            PadKey::XInput(n) => write!(f, "xinput {n}"),
        }
    }
}

/// A connected pad this poll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub key: PadKey,
    /// Vendor and product, when the path knows them.
    pub ids: Option<(u16, u16)>,
    /// Its mapping is known (gilrs: from the database or the driver).
    pub known: bool,
    pub reading: Reading,
}

/// A control's side of the centre, for whether a pad moved.
fn zone(v: f32) -> i8 {
    if v > 0.5 {
        1
    } else if v < -0.5 {
        -1
    } else {
        0
    }
}

/// What a pad holds, as far as moving counts: its buttons and each axis's
/// side.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Held {
    buttons: Buttons,
    zones: [i8; 6],
}

impl Held {
    fn of(i: &Input) -> Held {
        Held { buttons: i.buttons, zones: i.axes.map(zone) }
    }

    fn is_rest(&self) -> bool {
        self.buttons.is_empty() && self.zones == [0; 6]
    }
}

#[derive(Clone, Debug)]
struct Tracked {
    seen: Seen,
    guard: Guard,
    input: Input,
    held: Held,
    /// When what it holds last changed.
    changed: Instant,
    /// When it last changed to something other than rest; None at rest.
    stirred: Option<Instant>,
    /// A stand-by twin that took over from its silent twin.
    proven: bool,
    /// It has been the active pad.
    was_active: bool,
}

/// A note for the log.
#[derive(Clone, Debug, PartialEq)]
pub enum Note {
    Learnt(PadKey, Learnt),
    /// Read for the first time this connection.
    Active(PadKey),
    /// A stand-by twin took over from its twin, which showed no input.
    TookOver {
        standby: PadKey,
        from: PadKey,
    },
}

impl std::fmt::Display for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Note::Learnt(k, l) => write!(f, "pad {k}: {l}"),
            Note::Active(k) => write!(f, "pad {k}: read (it moved)"),
            Note::TookOver { standby, from } => {
                write!(f, "pad {standby}: read in place of its twin {from}, which did not follow its input")
            }
        }
    }
}

/// The pads, and which is read.
#[derive(Debug, Default)]
pub struct Merge {
    pads: Vec<Tracked>,
    active: Option<PadKey>,
}

/// The pad read this poll and its input.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chosen {
    pub key: PadKey,
    pub input: Input,
}

impl Merge {
    pub fn active(&self) -> Option<PadKey> {
        self.active
    }

    /// Each pad standing by for a twin, with that twin: pairs of the same
    /// ids on the two paths, k-th with k-th in the order seen.
    fn standbys(&self) -> Vec<(PadKey, PadKey)> {
        let mut out = Vec::new();
        let mut paired: Vec<PadKey> = Vec::new();
        for h in self.pads.iter().filter(|t| matches!(t.seen.key, PadKey::Hid(_))) {
            let Some(ids) = h.seen.ids else { continue };
            let twin = self.pads.iter().find(|g| {
                matches!(g.seen.key, PadKey::Gilrs(_)) && g.seen.ids == Some(ids) && !paired.contains(&g.seen.key)
            });
            let Some(g) = twin else { continue };
            paired.push(g.seen.key);
            let gilrs_first = if h.proven {
                false
            } else if g.proven {
                true
            } else {
                g.seen.known
            };
            out.push(if gilrs_first { (h.seen.key, g.seen.key) } else { (g.seen.key, h.seen.key) });
        }
        out
    }

    fn get(&self, k: PadKey) -> Option<&Tracked> {
        self.pads.iter().find(|t| t.seen.key == k)
    }

    /// This poll's pads; the one read and its input, and notes for the log.
    pub fn step(&mut self, seen: &[Seen], now: Instant, notes: &mut Vec<Note>) -> Option<Chosen> {
        self.pads.retain(|t| seen.iter().any(|s| s.key == t.seen.key));
        if self.active.is_some_and(|k| self.get(k).is_none()) {
            self.active = None;
        }
        for s in seen {
            let t = match self.pads.iter().position(|t| t.seen.key == s.key) {
                Some(i) => &mut self.pads[i],
                None => {
                    self.pads.push(Tracked {
                        seen: *s,
                        guard: Guard::default(),
                        input: Input::default(),
                        held: Held::default(),
                        changed: now,
                        stirred: None,
                        proven: false,
                        was_active: false,
                    });
                    self.pads.last_mut().expect("pushed")
                }
            };
            t.seen = *s;
            let mut learnt = Vec::new();
            t.input = t.guard.apply(&s.reading, now, &mut learnt);
            notes.extend(learnt.into_iter().map(|l| Note::Learnt(s.key, l)));
            let held = Held::of(&t.input);
            if held != t.held {
                t.changed = now;
                t.stirred = (!held.is_rest()).then_some(now);
                t.held = held;
            }
        }
        self.choose(now, notes);
        let read = self.active.or_else(|| {
            let standing: Vec<PadKey> = self.standbys().into_iter().map(|(s, _)| s).collect();
            self.pads.iter().map(|t| t.seen.key).find(|k| !standing.contains(k))
        })?;
        let t = self.get(read)?;
        Some(Chosen { key: read, input: t.input })
    }

    /// The pad to read: the active one, or one that takes over.
    fn choose(&mut self, now: Instant, notes: &mut Vec<Note>) {
        let standbys = self.standbys();
        // Unchanged since before `t` and since: it did not follow input at `t`.
        let silent = |k: PadKey, t: Instant| self.get(k).is_none_or(|p| p.changed + FOLLOW < t);
        // At rest, and still before `t`: a pad lagging behind the active one
        // (its release not yet in) is no new input.
        let at_rest_before =
            |t: Instant| self.active.and_then(|k| self.get(k)).is_none_or(|a| a.held.is_rest() && a.changed < t);
        let mut takes: Option<(PadKey, Option<PadKey>)> = None;
        for p in self.pads.iter().filter(|p| Some(p.seen.key) != self.active) {
            let Some(t) = p.stirred else { continue };
            let since = now.duration_since(t);
            if since > FRESH {
                continue;
            }
            let waited = since >= FOLLOW;
            if let Some(&(_, twin)) = standbys.iter().find(|(s, _)| *s == p.seen.key) {
                if waited && silent(twin, t) {
                    takes = Some((p.seen.key, Some(twin)));
                    break;
                }
            } else if at_rest_before(t) || (waited && self.active.is_none_or(|a| silent(a, t))) {
                takes = Some((p.seen.key, None));
                break;
            }
        }
        let Some((key, twin)) = takes else { return };
        if let Some(from) = twin {
            for p in &mut self.pads {
                if p.seen.key == key {
                    p.proven = true;
                } else if p.seen.key == from {
                    p.proven = false;
                }
            }
            notes.push(Note::TookOver { standby: key, from });
        }
        self.active = Some(key);
        if let Some(p) = self.pads.iter_mut().find(|p| p.seen.key == key)
            && !std::mem::replace(&mut p.was_active, true)
        {
            notes.push(Note::Active(key));
        }
    }
}

#[cfg(test)]
mod tests;
