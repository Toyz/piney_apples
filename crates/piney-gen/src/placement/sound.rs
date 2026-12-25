//! The tables the game's sound code reads (`piney_data::sound::Tables`,
//! `docs/engine/sound.md`), and setbl.cpp's rows the animation notes'
//! sounds read (`piney_sound::setbl`). Numbers only: no titles or
//! comments. The later volumes' executables carry Infection's names with
//! Infection's sizes, so their tables are sized by their own layout
//! ([`extent`]).

use super::keep_rows;
use crate::context::Gen;
use crate::program::Program;
use crate::volume::Volume;
use piney_data::le::Le;
use piney_data::sound::{BgmTrack, Context, SeNt, SeTbl, Setbl, SqLoad, SqTbl, Tables, WaveData, number};
use piney_data::store::to_bytes;

const FIELD_LOAD: [&str; 9] = ["typeA", "typeC", "typeE", "typeG", "typeI", "typeK", "typeM", "typeO", "piroshi"];
const FIELD_VOL: [&str; 8] = [
    "sqVoltypeA",
    "sqVoltypeC",
    "sqVoltypeG",
    "sqVoltypeI",
    "sqVoltypeK",
    "sqVoltypeM",
    "sqVoltypeO",
    "sqVoltypePiroshi",
];
const FIELD_PLAY: [&str; 9] = [
    "typeAplayType",
    "typeCplayType",
    "typeEplayType",
    "typeGplayType",
    "typeIplayType",
    "typeKplayType",
    "typeMplayType",
    "typeOplayType",
    "piroshiPlayType",
];
/// (SQ_LOAD table, SQTBL table, play type table), in `Tables`' order:
/// dungeon, town, title, desktop, toppage, event, stream.
const CONTEXTS: [(&str, &str, Option<&str>); 7] = [
    ("sqDataDungeon", "sqVolTblDungeon", Some("dungeonPlayType")),
    ("sqDataTown", "sqVolTblTown", None),
    ("sqDataTitle", "sqVolTblTitle", None),
    ("sqDataDesktop", "sqVolTblDesktop", None),
    ("sqDataToppage", "sqVolTblToppage", None),
    ("sqDataEvent", "sqVolTblEvent", Some("eventPlayType")),
    ("sqDataStream", "sqVolTblStream", None),
];

fn sym<'a>(p: &'a Program, name: &str) -> Result<&'a crate::elf::Symbol, String> {
    p.symbol_named(name).ok_or_else(|| format!("no symbol {name}"))
}

/// How many `row`-byte rows a stripped volume's table has: where the next
/// global is the same one as its donor's, the donor's size plus however
/// much the gap to it grew, rounded up to a row and at most the gap; where
/// that neighbour sits elsewhere, or the table went from the overlay to
/// main, up to the next global; where the neighbour has no name here, the
/// donor's size, at most the gap.
fn extent(p: &Program, re: &Program, name: &str, row: u32) -> Result<u32, String> {
    let (s, r) = (sym(p, name)?, sym(re, name)?);
    let n = p.following(s.value).ok_or("no global after")?;
    let rn = re.following(r.value).ok_or("no global after")?;
    let (gap, ref_gap) = (i64::from(n.value - s.value), i64::from(rn.value - r.value));
    let row = i64::from(row);
    let in_overlay = |q: &Program, va: u32| q.overlay.as_ref().is_some_and(|ov| va >= ov.base);
    let rows = if n.name == rn.name {
        let grown = i64::from(r.size) + gap - ref_gap;
        (-((-grown).div_euclid(row))).min(gap.div_euclid(row))
    } else if p.symbol_named(&rn.name).is_some() || in_overlay(p, s.value) != in_overlay(re, r.value) {
        gap.div_euclid(row)
    } else {
        i64::from(r.size).min(gap).div_euclid(row)
    };
    Ok(rows.max(0) as u32)
}

/// A table's rows as raw bytes, each `row` long.
fn rows(p: &Program, re: Option<&Program>, name: &str, row: u32) -> Result<Vec<Vec<u8>>, String> {
    let s = sym(p, name)?;
    let count = match re {
        Some(re) => extent(p, re, name, row)?,
        None => s.size / row,
    };
    (0..count).map(|i| p.read(s.value + row * i, row as usize)).collect()
}

/// An `SQ_LOAD` row: {ofs, hdSize, sqSize1..3, bdSize}.
fn sq_load(r: &[u8]) -> SqLoad {
    let int = |k: usize| r.read_le::<i32>(4 * k);
    SqLoad { ofs: int(0), hd_size: int(1), sq_size: [int(2), int(3), int(4)], bd_size: int(5) }
}

/// An `SQTBL` row: three {int midiPort, int hdPort, u16 vol} of 12 bytes.
fn sq_vol(r: &[u8]) -> [SqTbl; 3] {
    std::array::from_fn(|k| SqTbl {
        midi_port: r.read_le(12 * k),
        hd_port: r.read_le(12 * k + 4),
        vol: r.read_le(12 * k + 8),
    })
}

/// A play type table's rows: one per row of its `SQ_LOAD` table (`loads`),
/// which the game indexes it with alike, or more where it has grown more,
/// at most up to the next global.
fn play_rows(p: &Program, re: Option<&Program>, name: &str, loads: usize) -> Result<Vec<Vec<u8>>, String> {
    let s = sym(p, name)?;
    let gap = p.following(s.value).ok_or("no global after")?.value - s.value;
    let own = match re {
        Some(re) => extent(p, re, name, 1)?,
        None => s.size,
    };
    let count = own.max(loads as u32).min(gap);
    (0..count).map(|i| p.read(s.value + i, 1)).collect()
}

/// A context's three tables: its `SQ_LOAD` and `SQTBL` rows, and its play
/// types (an s8 per row) where it has them.
fn context(m: &Program, rm: Option<&Program>, load: &str, vol: &str, play: Option<&str>) -> Result<Context, String> {
    let loads = rows(m, rm, load, 24)?;
    let play = match play {
        Some(pl) => play_rows(m, rm, pl, loads.len())?.iter().map(|r| r[0] as i8).collect(),
        None => Vec::new(),
    };
    Ok(Context {
        load: keep_rows(loads.iter().map(|r| sq_load(r)).collect()),
        vol: keep_rows(rows(m, rm, vol, 36)?.iter().map(|r| sq_vol(r)).collect()),
        play: keep_rows(play),
    })
}

/// The volume's `Tables`.
pub fn bytes(cx: &Gen, v: Volume) -> Result<Vec<u8>, String> {
    let main = cx.ctx(v, Some("gcmn"));
    let desk = cx.ctx(v, Some("desktop"));
    // A stripped volume's sizes are told beside its donor's.
    let beside = |overlay| v.donor().map(|from| cx.ctx(from, Some(overlay)).p);
    let (rmain, rdesk) = (beside("gcmn"), beside("desktop"));
    let (m, d) = (&*main.p, &*desk.p);
    let (rm, rd) = (rmain.as_deref(), rdesk.as_deref());
    let commse = rows(m, rm, "commseTbl", 4)?;
    if commse.len() < 3 {
        return Err(format!("commseTbl has {} rows, the port's type 3", commse.len()));
    }
    // The field's contexts, by the tables sqDataField, sqVolTblField and
    // playTypeTbl point at.
    let pointed = |name: &str| -> Result<Vec<String>, String> {
        rows(m, rm, name, 4)?
            .iter()
            .map(|r| {
                let w = r.read_le::<u32>(0);
                m.name_at(w, 0).ok_or_else(|| format!("{name}: nothing at 0x{w:08x}"))
            })
            .collect()
    };
    let (fl, fv, fp) = (pointed("sqDataField")?, pointed("sqVolTblField")?, pointed("playTypeTbl")?);
    if fl.len() != 12 || fv.len() != 12 || fp.len() != 12 {
        return Err(format!(
            "the field's tables have {}, {}, {} rows, the port's type 12",
            fl.len(),
            fv.len(),
            fp.len()
        ));
    }
    let mut field = Vec::new();
    for k in 0..12 {
        for (known, name) in [(&FIELD_LOAD[..], &fl[k]), (&FIELD_VOL[..], &fv[k]), (&FIELD_PLAY[..], &fp[k])] {
            if !known.contains(&name.as_str()) {
                return Err(format!("the field's tables point at {name}"));
            }
        }
        field.push(context(m, rm, &fl[k], &fv[k], Some(&fp[k]))?);
    }
    let [dungeon, town, title, desktop, toppage, event, stream] =
        CONTEXTS.map(|(lo, vo, pl)| context(m, rm, lo, vo, pl));
    // se: seData, {s8 progNo, port, ch, note, velocity, dummy; s16 decay}.
    let se = rows(m, rm, "seData", 8)?
        .iter()
        .map(|r| SeTbl {
            prog: r[0] as i8,
            port: r[1] as i8,
            ch: r[2] as i8,
            note: r[3] as i8,
            velocity: r[4] as i8,
            dummy: r[5] as i8,
            decay: r.read_le(6),
        })
        .collect();
    // wave: the desktop's jukebox, {category, fieldType, bgNum, NO}, to the
    // NULL row.
    let wave = rows(d, rd, "Wave", 24)?
        .into_iter()
        .take_while(|r| r.read_le::<i32>(4) >= 0)
        .map(|r| WaveData {
            category: r.read_le(4),
            field_type: r.read_le(8),
            bg_num: r.read_le(12),
            no: r.read_le(20),
        })
        .collect();
    // bgm: bgmWavTbl {ofs, siz} with bgmParam {mode; volR, volL}, the
    // tracks that have a size. The track indexes both alike: a carried
    // bgmParam's size misses a row that filled its donor's padding.
    let param = sym(m, "bgmParam")?.value;
    let bgm = rows(m, rm, "bgmWavTbl", 8)?
        .iter()
        .zip(0..)
        .filter(|(w, _)| w.read_le::<i32>(4) > 0)
        .map(|(w, i)| {
            let pa = m.read(param + 8 * i, 8)?;
            Ok(BgmTrack {
                ofs: w.read_le(0),
                size: w.read_le(4),
                mode: pa.read_le(0),
                vol_r: pa.read_le(4),
                vol_l: pa.read_le(6),
            })
        })
        .collect::<Result<_, String>>()?;
    let tables = Tables {
        commse: std::array::from_fn(|k| commse[k].read_le(0)),
        field: field.try_into().map_err(|_| "twelve field contexts")?,
        dungeon: dungeon?,
        town: town?,
        title: title?,
        desktop: desktop?,
        toppage: toppage?,
        event: event?,
        stream: stream?,
        se: keep_rows(number::at_engine_numbers(v, se)),
        wave: keep_rows(wave),
        bgm: keep_rows(bgm),
    };
    Ok(to_bytes(&tables))
}

/// setbl.cpp's .data from `spc0SeData` to the end of `inuSeData` as 8-byte
/// `SE_NT` rows {int code; char note, velocity; short dummy} (padding and
/// the pointer tables included), `spcSeTbl` and `enemySeTbl` as the row
/// each pointer names (None for NULL), and `inuSeData`'s row.
pub fn setbl(cx: &Gen, v: Volume) -> Result<Option<Vec<u8>>, String> {
    let c = cx.ctx(v, Some("gcmn"));
    let p = &*c.p;
    // Outbreak's and Quarantine's carried names miss `spc0SeData`; it is
    // `spcSeTbl[0]` on all four (setbl.cpp's first array).
    let start = match p.symbol_named("spc0SeData") {
        Some(first) => first.value,
        None => p.u32(sym(p, "spcSeTbl")?.value)?,
    };
    let last = sym(p, "inuSeData")?;
    let end = last.value + last.size;
    if (end - start) % 8 != 0 || start % 8 != 0 {
        return Err("setbl.cpp's data is not in 8-byte rows".into());
    }
    let rows = (start..end)
        .step_by(8)
        .map(|a| {
            let b = p.read(a, 8)?;
            Ok(SeNt { code: number::from_own(v, b.read_le(0)), note: b[4] as i8, velocity: b[5] as i8 })
        })
        .collect::<Result<Vec<_>, String>>()?;
    // Each pointer table runs to the next object in the data (padding read
    // as NULL): Outbreak's and Quarantine's `spcSeTbl` holds 21 tables, but
    // the carried size is Infection's 19.
    let tables = [sym(p, "spcSeTbl")?, sym(p, "enemySeTbl")?];
    let mut starts = vec![last.value];
    for s in &tables {
        starts.push(s.value);
        for i in 0..s.size / 4 {
            starts.push(p.u32(s.value + 4 * i)?);
        }
    }
    let row_of = |name: &str, i: u32, w: u32| -> Result<Option<u16>, String> {
        match w {
            0 => Ok(None),
            w if (start..end).contains(&w) && (w - start) % 8 == 0 => Ok(Some(((w - start) / 8) as u16)),
            w => Err(format!("{name}[{i}] = 0x{w:08x} is not a row of setbl.cpp")),
        }
    };
    let [spc, enemy] = [("spcSeTbl", tables[0]), ("enemySeTbl", tables[1])].map(|(name, s)| {
        let next = starts.iter().copied().filter(|&a| a > s.value).min().unwrap_or(end);
        (0..(next - s.value) / 4).map(|i| row_of(name, i, p.u32(s.value + 4 * i)?)).collect::<Result<Vec<_>, _>>()
    });
    let setbl = Setbl {
        base: start,
        rows: keep_rows(rows),
        spc: keep_rows(spc?),
        enemy: keep_rows(enemy?),
        inu: ((last.value - start) / 8) as u16,
    };
    Ok(Some(to_bytes(&setbl)))
}
