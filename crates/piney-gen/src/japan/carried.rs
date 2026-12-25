//! Finding the places of Japan's Vol. 4, which was stripped: each address
//! its Vol. 3 keeps a table at ([`super`]'s list) looked up by what the two
//! programs' code builds (`carry`, with Vol. 3 as the donor). A table's size
//! has no symbol to say it: it is Vol. 3's where the next thing the carry
//! knows lies as far behind, and longer or shorter by the difference else.
//! One that grew into the padding behind it moves nothing, and is refused.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::rc::Rc;

use super::Place;
use crate::context::Gen;
use crate::elf::STT_FUNC;
use crate::locate;
use crate::program::Program;
use crate::volume::{Volume, donor};

/// Where the overlay space begins.
const OVERLAYS: u32 = 0x0040_0000;

/// The section, Vol. 3's address, Vol. 4's and its size (None for one it
/// has not) and why.
type ByHand = (&'static str, u32, Option<(u32, u32)>, &'static str);

const FIELD_ROLL: &str = "the staff roll plays in the field (STFROLL_VOL4), the desktop has none";
const NEW_AFTER: &str = "as long as before, with something new behind it";
const IN_PADDING: &str = "21 members, the last three in the padding of Vol. 3's 18";
const FOUR_VOLUMES: &str = "a limit for each of four volumes";
const ONE_OFF: &str = "by its lines: the code's votes are one table off";
const REDRAWN: &str = "a few glyphs redrawn, the rest byte for byte";

/// Addresses and sizes decided by reading the two programs.
const BY_HAND: &[ByHand] = &[
    ("main", 0x0032_32A0, None, "ChangeScene makes the town's number its server"),
    ("main", 0x0039_29A8, Some((0x003A_8920, 4)), "between bookEnemyItem and the lines about a weakness"),
    ("main", 0x0039_2B68, Some((0x003A_8AF0, 8)), "the same bytes, once there"),
    ("main", 0x0039_305C, None, FIELD_ROLL),
    ("main", 0x0039_3060, None, FIELD_ROLL),
    ("main", 0x0039_3064, None, FIELD_ROLL),
    ("main", 0x0039_3068, None, FIELD_ROLL),
    ("main", 0x0039_306C, None, FIELD_ROLL),
    ("main", 0x0039_3070, None, FIELD_ROLL),
    ("main", 0x0039_3074, None, FIELD_ROLL),
    ("main", 0x0039_3078, None, FIELD_ROLL),
    ("desktop", 0x0044_74A0, None, FIELD_ROLL),
    ("desktop", 0x0044_7C00, None, FIELD_ROLL),
    ("main", 0x001F_FC80, Some((0x0021_5680, 0)), REDRAWN),
    ("main", 0x0025_DD80, Some((0x0027_3780, 0)), REDRAWN),
    ("main", 0x0030_5D00, Some((0x0031_B700, 0)), REDRAWN),
    ("main", 0x0037_5920, Some((0x0038_BF20, 9)), NEW_AFTER),
    ("main", 0x0039_27AC, Some((0x003A_8720, 4)), NEW_AFTER),
    ("main", 0x0039_29A4, Some((0x003A_891C, 4)), NEW_AFTER),
    ("main", 0x0039_2B60, Some((0x003A_8AE0, 8)), NEW_AFTER),
    ("main", 0x0032_FAD0, Some((0x0034_59A0, 0x18)), "a sixth name in Vol. 3's padding, server 5's"),
    ("main", 0x0035_D130, Some((0x0037_42C0, 0x10)), "a fourth line in Vol. 3's padding"),
    ("main", 0x0036_3B60, Some((0x0037_AD60, 0x5E8)), "54 rows of 28 bytes, as many as its lists"),
    ("demo", 0x0042_8380, Some((0x0043_E380, 0x78C)), "21 members of 92 bytes"),
    ("desktop", 0x0044_6FA0, Some((0x0045_D400, 0x4F8)), "53 rows of 24 bytes, then another table"),
    ("desktop", 0x0044_7D50, Some((0x0045_D8F8, 12)), NEW_AFTER),
    ("toppage", 0x0042_2CC0, Some((0x0043_8D80, 0x2F4)), "63 threads of Parody Mode, then zeros"),
    ("gcmn", 0x005F_BDD0, Some((0x0061_FAE0, 32)), FOUR_VOLUMES),
    ("gcmn", 0x005F_BDF0, Some((0x0061_FB00, 48)), FOUR_VOLUMES),
    ("gcmn", 0x005F_BE38, Some((0x0061_FB50, 16)), FOUR_VOLUMES),
    ("gcmn", 0x005F_BE48, Some((0x0061_FB60, 16)), FOUR_VOLUMES),
    ("gcmn", 0x005F_BE60, Some((0x0061_FB70, 48)), FOUR_VOLUMES),
    ("gcmn", 0x005F_BEB8, Some((0x0061_FBD0, 16)), FOUR_VOLUMES),
    ("gcmn", 0x0061_60F0, Some((0x0063_A030, 0x50)), NEW_AFTER),
    ("gcmn", 0x0061_61F0, Some((0x0063_A1D8, 12)), NEW_AFTER),
    ("gcmn", 0x0061_6680, Some((0x0063_A730, 12)), NEW_AFTER),
    ("gcmn", 0x0065_D518, Some((0x0068_1DD0, 12)), NEW_AFTER),
    ("gcmn", 0x0067_77C0, Some((0x0069_D1F0, 0x54)), "21 members' lines, and the next table is poisonCurseMessages"),
    ("gcmn", 0x0067_7810, Some((0x0069_D250, 0x54)), ONE_OFF),
    ("gcmn", 0x0067_7860, Some((0x0069_D2B0, 0x54)), ONE_OFF),
    ("gcmn", 0x0067_7CE0, Some((0x0069_D808, 12)), NEW_AFTER),
    ("gcmn", 0x0067_8390, Some((0x0069_DFA0, 0x2A)), IN_PADDING),
    ("gcmn", 0x0067_83C0, Some((0x0069_DFD0, 0x2A)), IN_PADDING),
    ("gcmn", 0x0067_8418, Some((0x0069_E030, 12)), NEW_AFTER),
    ("gcmn", 0x006C_7370, Some((0x006E_FE90, 20)), "the five servers' lists, then .bss"),
    ("gcmn", 0x0070_E628, Some((0x0073_9FE8, 11)), NEW_AFTER),
    ("gcmn", 0x0039_2A6C, Some((0x003A_89E8, 4)), NEW_AFTER),
];

/// What a table larger than a few words starts at a multiple of.
const ALIGNED: u32 = 16;

/// What the carry knows of one section: Vol. 3's address to Vol. 4's.
type Carried = BTreeMap<u32, u32>;

/// The two programs with one section's carry.
struct Section {
    from: Rc<Program>,
    own: Rc<Program>,
    carried: Carried,
}

impl Section {
    /// The size of the thing at `at`, `size` bytes on Vol. 3, at `to` here: a
    /// function's by its symbol, a table's by the first thing after it that
    /// both programs' code builds, less the padding between ([`Self::end`]).
    fn size(&self, at: u32, to: u32, size: u32) -> Result<(u32, &'static str), String> {
        if let Some((f, 0)) = self.own.symbol_at(to, 0)
            && f.kind == STT_FUNC
        {
            return Ok((f.size, if f.size == size { "carried" } else { "carried, other size," }));
        }
        let next = self.carried.range(at + size.max(1)..).next();
        let Some((&f, &t)) = next else { return Ok((size, "carried, last,")) };
        let grown = i64::from(t) - i64::from(to) - i64::from(f - at);
        if grown == 0 {
            // A few rows more may fit in the padding, and move nothing.
            let pad = size.next_multiple_of(ALIGNED).min(f - at) - size;
            let empty = |p: &Program, at: u32| p.read(at + size, pad as usize).is_ok_and(|b| b.iter().all(|&b| b == 0));
            if empty(&self.from, at) && !empty(&self.own, to) {
                return Err(format!("{size:#x} bytes, and more where Vol. 3 has padding"));
            }
            return Ok((size, "carried"));
        }
        // Of a small thing the next may be a new one.
        if size <= 0x10 || !size.is_multiple_of(4) || grown > i64::from(size) || -2 * grown > i64::from(size) {
            return Err(format!("{size:#x} bytes, {grown:#x} more to the next"));
        }
        let room = i64::from(size.next_multiple_of(ALIGNED).min(f - at)) + grown;
        Ok((self.end(at, to, size, room as u32), "carried, other size,"))
    }

    /// The size of a table with `room` for it before the next thing, which
    /// starts at a multiple of [`ALIGNED`]: with as many empty words at its
    /// end as Vol. 3's has.
    fn end(&self, at: u32, to: u32, size: u32, room: u32) -> u32 {
        let empty = |p: &Program, at: u32, size: u32| {
            (0..size / 4).rev().take_while(|k| p.u32(at + 4 * k) == Ok(0)).count() as u32 * 4
        };
        let spare = empty(&self.own, to, room).saturating_sub(empty(&self.from, at, size));
        room - spare.min(ALIGNED - 4)
    }
}

/// The volume's list, by its donor's; an error names every address that
/// wants a [`BY_HAND`] row.
pub fn list(cx: &Gen, v: Volume) -> Result<String, String> {
    let from = donor(v);
    cx.load(from)?;
    cx.load(v)?;
    let mut sections: BTreeMap<u32, Section> = BTreeMap::new();
    for ov in crate::xfer::SECTIONS {
        let section = Section { from: cx.ctx(from, ov).p, own: cx.ctx(v, ov).p, carried: Carried::new() };
        sections.insert(locate::section(ov), section);
    }
    for (sec, at, _, to) in crate::carry::cached(cx, v)? {
        sections.get_mut(&sec).ok_or("a section of no overlay")?.carried.insert(at, to);
    }
    let mut out = format!(
        "# {}: where it keeps what the manifest names by American Infection's address\n\
         # (piney-gen places). section, Infection's address, the volume's, their sizes, name, how\n",
        v.tag()
    );
    let mut unclear = Vec::new();
    let named = cx.asked_by_name()?.into_iter().map(|(ov, name)| (ov, None, Some(name)));
    let asked = cx.asked()?.into_iter().map(|(ov, inf)| (ov, Some(inf), None)).chain(named);
    for (overlay, inf, own) in asked {
        let sec = inf.map_or(overlay.unwrap_or("main"), |inf| super::section(overlay, inf));
        let key = inf.map_or("-".to_string(), |inf| format!("{inf:08x}"));
        let place = match (inf, own) {
            (Some(inf), _) => super::place(cx, from, overlay, inf)?,
            (None, name) => super::own_place(cx, from, sec, name.unwrap_or_default())?,
        };
        let Place { va: Some(at), inf_size, size } = place else {
            writeln!(out, "{sec}\t{key}\t-\t{:x}\t0\t{}\tnot in the volume before", place.inf_size, own.unwrap_or("-"))
                .unwrap();
            continue;
        };
        let p = cx.ctx(from, overlay).p;
        let name = own.map(str::to_string).or_else(|| p.name_at(at, 0)).unwrap_or_default();
        let id = locate::section(overlay.filter(|_| at >= OVERLAYS));
        let found = match BY_HAND.iter().find(|h| (h.0, h.1) == (sec, at)) {
            Some(&(.., found, why)) => Ok((found, format!("by hand: {why}"))),
            None => match locate::carried(cx, v, id, at)?.or_else(|| locate::by_code(cx, v, overlay, at)) {
                Some(to) if size == 0 => Ok((Some((to, 0)), format!("carried {at:08x}"))),
                Some(to) => sections[&id]
                    .size(at, to, size)
                    .map(|(n, how)| (Some((to, n)), format!("{how} {at:08x}")))
                    .map_err(|why| format!("at 0x{to:08x}, {why}")),
                None => Err(format!("{size:#x} bytes, not carried")),
            },
        };
        match found {
            Ok((Some((to, n)), how)) => {
                writeln!(out, "{sec}\t{key}\t{to:08x}\t{inf_size:x}\t{n:x}\t{name}\t{how}").unwrap();
            }
            Ok((None, how)) => writeln!(out, "{sec}\t{key}\t-\t{inf_size:x}\t0\t{name}\t{how}").unwrap(),
            Err(why) => unclear.push(format!("{sec} 0x{at:08x} (Infection {key}) {name}: {why}")),
        }
    }
    if unclear.is_empty() {
        Ok(out)
    } else {
        Err(format!("{}: {} unclear\n{}\n{out}", v.tag(), unclear.len(), unclear.join("\n")))
    }
}
