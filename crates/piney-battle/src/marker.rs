//! Where an event's marker puts a character, by `game.area`: a Root
//! Town's `markerEvTbl` dummy or a field's and a dungeon's `evPos`
//! (`eventMng` +0x1c0). One reader for the branches of `ccEntryEventMng`
//! (INF main 0x001b62e0, MUT 0x001cb990, OUT 0x001c2060, QUA 0x001c96e0)
//! and for `cam_look_marker` (0x001aaec0), whose rules differ where the
//! game's code does.

use crate::enemy::entry::EvPos;
use crate::geom::{self, ONE, V4, VF0};

/// What a marker is read against.
#[derive(Clone, Copy)]
pub struct Markers<'a> {
    /// `game.area` (+0x14): 0 a Root Town, 1 a field, 2 a dungeon.
    pub area: i32,
    /// `eventMng.evPos[16]` in order (`set_pos`, `marker_pos`).
    pub positions: &'a [EvPos],
    /// Kite's place (`plw` +0x40), added to an `evPos` whose floor and
    /// block are 9999 or more.
    pub kite: V4,
    /// A Root Town's `markerEvTbl[marker]` dummy in the town's file
    /// (`GetChunkAdrsF`): its position (+0x10) and rotation (+0x20). None
    /// where the game would read through a null chunk.
    pub town: &'a dyn Fn(i16) -> Option<(V4, V4)>,
    /// Mutation on: the party branch leaves a character of a town marker
    /// of 99 or more where it stands (MUT main 0x001cba88).
    pub stand_from_99: bool,
}

/// `ccEntryEventMng`'s place and heading on its stack (sp+80, sp+96). The
/// party and NPC branches write it, each only where its rule says, and
/// read it whole, so a branch that writes nothing hands on what an
/// earlier entry left. What the stack holds before the first entry is
/// not the game's to say; the port starts from the origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub pos: V4,
    pub dirc: V4,
}

impl Default for Slot {
    fn default() -> Slot {
        Slot { pos: VF0, dirc: VF0 }
    }
}

/// Where a branch puts its character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum At {
    /// The slot as the branch left it.
    Slot(Slot),
    /// Where the character stands: a Root Town's marker with no dummy,
    /// where the game reads through a null chunk (the slot left as it
    /// was, which the game's is not).
    Stands,
}

impl Markers<'_> {
    /// The first of the 16 `evPos` numbered `marker`, by index.
    fn find(&self, marker: i16) -> Option<usize> {
        self.positions.iter().take(16).position(|p| p.num == i32::from(marker))
    }

    /// `p`'s position, Kite's place added for floor and block 9999.
    fn placed(&self, p: &EvPos, pos: V4) -> V4 {
        if p.floor >= 9999 && p.block >= 9999 { geom::vadd(pos, self.kite) } else { pos }
    }

    /// A field's or a dungeon's search as the party and NPC branches run
    /// it: the loop leaves its pointer on the last `evPos` it looked at,
    /// the matching one or else the 16th, and the heading is that one's.
    fn field(&self, slot: &mut Slot, marker: i16, copy_unmatched: bool) {
        let found = self.find(marker);
        let p = found.or(Some(15)).and_then(|i| self.positions.get(i)).copied().unwrap_or_default();
        if found.is_some() || copy_unmatched {
            slot.pos = p.pos;
        }
        slot.pos = self.placed(&p, slot.pos);
        slot.dirc = [0, 0, p.dirc, ONE];
    }

    /// The party branch (types 0-2, INF main 0x001b6388) for a character
    /// whose place and heading are `own`: a negative marker the origin; a
    /// Root Town's dummy, from Mutation on `own` for a marker of 99 or
    /// more (MUT main 0x001cbaec); in a field or a dungeon the
    /// `evPos` numbered `marker`, where none has it the slot's place kept
    /// (the copy is inside the match) with the 16th's 9999 test and
    /// heading; another area leaves the slot.
    pub fn party(&self, slot: &mut Slot, marker: i16, own: Slot) -> At {
        if marker < 0 {
            *slot = Slot::default();
            return At::Slot(*slot);
        }
        match self.area {
            0 if self.stand_from_99 && marker >= 99 => *slot = own,
            0 => match (self.town)(marker) {
                Some((pos, dirc)) => *slot = Slot { pos, dirc },
                None => return At::Stands,
            },
            1 | 2 => self.field(slot, marker, false),
            _ => {}
        }
        At::Slot(*slot)
    }

    /// The NPC branch (types 3 and 4, INF main 0x001b67f0): as the party's
    /// but for a field's search, which copies the place it ends on, the
    /// 16th's where none matches, and with no 99 test.
    pub fn npc(&self, slot: &mut Slot, marker: i16) -> At {
        if marker < 0 {
            *slot = Slot::default();
            return At::Slot(*slot);
        }
        match self.area {
            0 => match (self.town)(marker) {
                Some((pos, dirc)) => *slot = Slot { pos, dirc },
                None => return At::Stands,
            },
            1 | 2 => self.field(slot, marker, true),
            _ => {}
        }
        At::Slot(*slot)
    }

    /// The enemies', objects' and portals' search (INF main 0x001b6590,
    /// 0x001b6a00): the `evPos` numbered `marker`, Kite's place added for
    /// 9999, its heading; none, and the caller takes the origin. Their
    /// entry is cleared first, so nothing is handed on.
    pub fn object(&self, marker: i16) -> Option<EvPos> {
        let p = *self.positions.get(self.find(marker)?)?;
        Some(EvPos { pos: self.placed(&p, p.pos), ..p })
    }

    /// `cam_look_marker` and `cam_pan_marker` (main 0x001aaec0): a Root
    /// Town's dummy, a field's or a dungeon's first `evPos` of the number
    /// (no 9999 test), anything else nothing.
    pub fn look(&self, marker: i16) -> Option<V4> {
        match self.area {
            0 => (self.town)(marker).map(|(p, _)| p),
            1 | 2 => self.find(marker).map(|i| self.positions[i].pos),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::k;

    fn at(x: f32) -> V4 {
        [k(x), 0, 0, ONE]
    }

    fn ev(num: i32, x: f32, far: bool) -> EvPos {
        let w = if far { 9999 } else { 0 };
        EvPos { floor: w, block: w, num, dirc: k(x + 1.0), pos: at(x) }
    }

    fn field(positions: &[EvPos]) -> Markers<'_> {
        Markers { area: 1, positions, kite: [k(100.0), 0, 0, 0], town: &|_| None, stand_from_99: false }
    }

    /// A matching `evPos` puts the party and NPC branches alike there.
    #[test]
    fn a_numbered_position_is_taken_by_every_branch() {
        let mut ps = vec![EvPos::default(); 16];
        ps[3] = ev(7, 10.0, false);
        let m = field(&ps);
        let want = Slot { pos: at(10.0), dirc: [0, 0, k(11.0), ONE] };
        assert_eq!(m.party(&mut Slot::default(), 7, Slot::default()), At::Slot(want));
        assert_eq!(m.npc(&mut Slot::default(), 7), At::Slot(want));
        assert_eq!(m.object(7).map(|p| p.pos), Some(at(10.0)));
        assert_eq!(m.look(7), Some(at(10.0)));
    }

    /// No `evPos` of the number: the party keeps the slot's place, the NPC
    /// takes the 16th's, both its heading and its 9999 test; an object
    /// gets none.
    #[test]
    fn an_unnumbered_marker_reads_the_sixteenth() {
        let mut ps = vec![EvPos::default(); 16];
        ps[15] = ev(2, 40.0, true);
        let m = field(&ps);
        let heading = [0, 0, k(41.0), ONE];
        let mut slot = Slot { pos: at(5.0), dirc: VF0 };
        assert_eq!(m.party(&mut slot, 9, Slot::default()), At::Slot(Slot { pos: at(105.0), dirc: heading }));
        let mut slot = Slot { pos: at(5.0), dirc: VF0 };
        assert_eq!(m.npc(&mut slot, 9), At::Slot(Slot { pos: at(140.0), dirc: heading }));
        assert_eq!(m.object(9), None);
        assert_eq!(m.look(9), None);
    }

    /// A Root Town's dummy; from Mutation on the party branch keeps a
    /// character of a marker of 99 or more where it stands, the NPC branch
    /// still reads the table; no dummy, where it stands.
    #[test]
    fn a_town_marker_is_its_dummy() {
        let town = |m: i16| Some(([m as u32, 0, 0, ONE], [0, 0, 3, 0]));
        let m = Markers { area: 0, positions: &[], kite: VF0, town: &town, stand_from_99: true };
        let s = Slot { pos: [4, 0, 0, ONE], dirc: [0, 0, 3, 0] };
        let own = Slot { pos: [8, 8, 0, ONE], dirc: [0, 0, 9, 0] };
        assert_eq!(m.party(&mut Slot::default(), 4, own), At::Slot(s));
        assert_eq!(m.party(&mut Slot::default(), 99, own), At::Slot(own));
        assert!(matches!(m.npc(&mut Slot::default(), 99), At::Slot(_)));
        assert_eq!(m.party(&mut Slot::default(), -1, own), At::Slot(Slot::default()));
        let none = Markers { area: 0, positions: &[], kite: VF0, town: &|_| None, stand_from_99: false };
        assert_eq!(none.npc(&mut Slot::default(), 4), At::Stands);
    }
}
