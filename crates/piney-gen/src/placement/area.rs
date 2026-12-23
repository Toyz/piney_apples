//! The area generator's tables (`piney_data::area::AreaTables`,
//! `docs/engine/area-words.md`): the twelve `WORDPARAM` tables `word_a1` ..
//! `word_c4` in the order `GetWordParamPtr` searches them, `dungeonData`,
//! `eventAreaInfo` (`eventAreaInfoNum` rows), the substitute
//! `EVENTAREA_INFO` records `ccGetEventAreaInfo` returns from Mutation on,
//! and `volumeNum`. Found by name (the later volumes through the carried
//! symbols).

use super::{keep, keep_rows};
use crate::context::Gen;
use crate::program::Program;
use crate::text::shown;
use crate::volume::Volume;
use piney_data::area::{AreaTables, DungeonInfo, EventAreaInfo, WordAttrs, WordParam};
use piney_data::le::Le;
use piney_data::store::to_bytes;

fn sym(p: &Program, name: &str) -> Result<(u32, u32), String> {
    p.symbol_named(name).map(|s| (s.value, s.size)).ok_or_else(|| format!("no symbol {name}"))
}

/// A text a table points at (`None` for NULL).
fn text(cx: &Gen, p: &Program, va: u32) -> Result<Option<String>, String> {
    if va == 0 {
        return Ok(None);
    }
    shown(cx, &p.cstr(va, 64)?).map(Some)
}

/// One `EVENTAREA_INFO` (0x54 bytes).
fn event(cx: &Gen, p: &Program, va: u32) -> Result<EventAreaInfo, String> {
    let b = p.read(va, 0x54)?;
    let word = |k: usize| text(cx, p, b.read_le::<i32>(4 + 4 * k) as u32).map(|t| t.map(keep));
    let int = |at: usize| b.read_le::<i32>(at);
    Ok(EventAreaInfo {
        code: int(0),
        words: [word(0)?, word(1)?, word(2)?],
        server: int(0x10),
        circle: int(0x14),
        enemy: int(0x18),
        item: int(0x1c),
        model: int(0x20),
        flag: int(0x24),
        field_type: int(0x28),
        bgnum: int(0x2c),
        dungeon_num: int(0x30),
        protect: std::array::from_fn(|k| int(0x34 + 4 * k)),
    })
}

/// The addresses of the records `ccGetEventAreaInfo` returns in place of
/// the table's, in the order its code builds them: each `li v1, code`
/// followed by `lui` / `addiu v0` making the record's address.
fn substitutes(p: &Program) -> Result<Vec<u32>, String> {
    let (va, size) = sym(p, "ccGetEventAreaInfo__Fi")?;
    let code = p.read(va, (size / 4 * 4) as usize)?;
    let mut out = Vec::new();
    let mut pending = false;
    let mut hi = [0u32; 32];
    for w in code.le_iter::<u32>() {
        let (op, rs, rt, imm) = (w >> 26, (w >> 21) & 31, (w >> 16) & 31, w & 0xffff);
        if op == 0x09 && rs == 0 && rt == 3 {
            pending = true;
        } else if op == 0x0f {
            hi[rt as usize] = imm << 16;
        } else if op == 0x09 && rt == 2 && pending && hi[rs as usize] != 0 {
            out.push(hi[rs as usize].wrapping_add(imm as i16 as i32 as u32));
            pending = false;
        }
    }
    Ok(out)
}

/// The volume's `AreaTables`.
pub fn bytes(cx: &Gen, v: Volume) -> Result<Vec<u8>, String> {
    let ctx = cx.ctx(v, None);
    let p = &ctx.p;
    // words: every table's rows, in search order.
    let mut words = Vec::new();
    for group in 1..=4u8 {
        for (slot, s) in ["a", "b", "c"].iter().enumerate() {
            let (va, size) = sym(p, &format!("word_{s}{group}"))?;
            for i in 0..size / 0x30 {
                let b = p.read(va + 0x30 * i, 0x30)?;
                let int = |k: usize| b.read_le::<i32>(4 * k);
                words.push(WordParam {
                    text: keep(text(cx, p, int(0) as u32)?.unwrap_or_default()),
                    slot,
                    group,
                    id: int(1),
                    pri: int(2),
                    attrs: WordAttrs {
                        field_type: int(3),
                        dungeon_size: int(4),
                        weather: int(5),
                        ground: int(6),
                        object: int(7),
                        area_level: int(8),
                        enemy_ofs: int(9),
                        item_ofs: int(10),
                        circle_ofs: int(11),
                    },
                });
            }
        }
    }
    // dungeon_data: eleven (level_max, room_max).
    let (va, size) = sym(p, "dungeonData")?;
    if size / 8 != 11 {
        return Err(format!("dungeonData has {} rows, the port's type 11", size / 8));
    }
    let b = p.read(va, 88)?;
    let dungeon_data =
        std::array::from_fn(|k| DungeonInfo { level_max: b.read_le(8 * k), room_max: b.read_le(8 * k + 4) });
    let num = p.u32(sym(p, "eventAreaInfoNum")?.0)?;
    let (base, _) = sym(p, "eventAreaInfo")?;
    let events = (0..num).map(|i| event(cx, p, base + 0x54 * i)).collect::<Result<Vec<_>, _>>()?;
    let substitutes = substitutes(p)?.into_iter().map(|va| event(cx, p, va)).collect::<Result<Vec<_>, _>>()?;
    let tables = AreaTables {
        words: keep_rows(words),
        dungeon_data,
        events: keep_rows(events),
        substitutes: keep_rows(substitutes),
        volume: super::numbered(v, p.u32(sym(p, "volumeNum")?.0)?)?,
    };
    Ok(to_bytes(&tables))
}
