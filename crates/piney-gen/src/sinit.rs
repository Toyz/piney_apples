//! What a volume's static initialisers fill at start, run in the EE
//! interpreter (`piney-eemu`): `saveSysMsg` (`__sinit_sdmng.cpp`) and the
//! mail tables' replies (`__sinit_mailtbl.cpp`, `__sinit_mailtblp.cpp`).

use std::collections::HashMap;
use std::rc::Rc;

use piney_data::le::Le;

use piney_eemu::cpu::Features;
use piney_eemu::machine::Machine;

use crate::context::Gen;
use crate::locate::locate;
use crate::program::Program;
use crate::volume::{self, Volume};
use crate::xfer;

const SAVE_SYS_MSG_WORDS: u32 = 64;
const MAIL_SIZE: u32 = 0x48;
const REMAIL_SIZE: u32 = 0x14;
const ONE_RES: u32 = 0x20;
const TWO_RES: u32 = 0x34;
/// A marker word: MARK | row << 4 | field.
const MARK: u32 = 0x7E00_0000;
/// `MailTbl`, `MailTblp` in Infection.
const INF_MAIL_TBL: [u32; 2] = [0x0041_DFD0, 0x0042_5280];

/// The program's memory (every loaded segment and the overlay) in an EE
/// machine, eemu's C library stand-ins where the program names them.
pub(crate) fn machine(p: &Program, features: Features) -> Machine {
    let mut m = Machine::new(features);
    for s in &p.elf.segments {
        if s.kind == 1 && s.filesz != 0 {
            let (a, o) = (s.vaddr as usize, s.offset as usize);
            m.ram[a..a + s.filesz as usize].copy_from_slice(&p.elf.data[o..o + s.filesz as usize]);
        }
    }
    if let Some(ov) = &p.overlay {
        let a = ov.base as usize;
        m.ram[a..a + ov.data.len()].copy_from_slice(&ov.data);
    }
    m.gp = p.gp.unwrap_or(0);
    for (name, h) in piney_eemu::hle::TABLE {
        if let Some(s) = p.symbol_named(name) {
            m.hle(s.value, h);
        }
    }
    m
}

fn load(m: &Machine, a: u32) -> u32 {
    m.ram.read_le::<u32>(a as usize)
}

fn store(m: &mut Machine, a: u32, v: u32) {
    m.ram[a as usize..a as usize + 4].copy_from_slice(&v.to_le_bytes());
}

/// `saveSysMsg` as `__sinit_sdmng.cpp` fills it: each message's address,
/// 0 for none.
pub fn save_sys_msg(cx: &Gen, v: Volume) -> Result<Rc<Vec<u32>>, String> {
    cx.save_sys.try_get(v, || run_save_sys_msg(cx, v))
}

/// [`save_sys_msg`] run.
fn run_save_sys_msg(cx: &Gen, v: Volume) -> Result<Rc<Vec<u32>>, String> {
    let c = cx.ctx(v, None);
    let mut m = machine(&c.p, Features { vu: true, ..Features::default() });
    let named = |name: &str| c.p.symbol_named(name).map(|s| s.value).ok_or_else(|| format!("{}: no {name}", v.tag()));
    let table = named("saveSysMsg")?;
    m.ram[table as usize..(table + 4 * SAVE_SYS_MSG_WORDS) as usize].fill(0);
    let init = named("__sinit_sdmng.cpp")?;
    m.call(init, &[], 5_000_000).map_err(|e| format!("{}: __sinit_sdmng.cpp: {e:?}", v.tag()))?;
    Ok(Rc::new((0..SAVE_SYS_MSG_WORDS).map(|i| load(&m, table + 4 * i)).collect::<Vec<_>>()))
}

/// The words of the program's code or data at `va`.
fn run(p: &Program, va: u32, n: u32) -> Result<Vec<u32>, String> {
    let b = p.read(va, 4 * n as usize)?;
    Ok(b.le_iter::<u32>().collect())
}

/// {name: (address, end)} of the volume's desktop.prg static initialisers:
/// a stripped volume's by Infection's names in the order of the overlay's
/// constructor list.
fn initialisers(cx: &Gen, v: Volume) -> Result<HashMap<String, (u32, u32)>, String> {
    let inf = cx.ctx(if volume::named(v) { v } else { Volume::Inf }, Some("desktop")).p;
    let p = cx.ctx(v, Some("desktop")).p;
    let listed = |q: &Program| {
        let ov = q.overlay.as_ref().unwrap();
        (ov.ctor_start..ov.ctor_end).step_by(4).map(|a| q.u32(a).unwrap()).collect::<Vec<_>>()
    };
    let names: Vec<String> = listed(&inf)
        .into_iter()
        .map(|w| match inf.symbol_at(w, 0) {
            Some((s, 0)) => s.name.clone(),
            Some((s, off)) => format!("{}+0x{off:x}", s.name),
            None => String::new(),
        })
        .collect();
    let mine = listed(&p);
    if names.len() != mine.len() {
        return Err(format!("{}: {} desktop initialisers, Infection {}", v.tag(), mine.len(), names.len()));
    }
    let mut ends = mine.clone();
    ends.sort();
    ends.push(p.overlay.as_ref().unwrap().ctor_start);
    Ok(names
        .into_iter()
        .zip(mine)
        .map(|(n, w)| {
            let k = ends.iter().position(|&e| e == w).unwrap();
            (n, (w, ends[k + 1]))
        })
        .collect())
}

pub struct MailLinks {
    /// `ReMail`'s address and its rows.
    pub remail: u32,
    pub remail_rows: u32,
    /// Per mail, the `ReMail` rows its `oneRes` and `twoRes` copy, -1 none.
    pub links: Vec<(i32, i32)>,
}

/// The mail tables' replies, `MailTbl`'s or `MailTblp`'s.
pub fn mail_links(cx: &Gen, v: Volume, parody: bool) -> Result<Rc<MailLinks>, String> {
    cx.mail.try_get((v, parody), || read_mail_links(cx, v, parody))
}

/// [`mail_links`] run.
fn read_mail_links(cx: &Gen, v: Volume, parody: bool) -> Result<Rc<MailLinks>, String> {
    let p = cx.ctx(v, Some("desktop")).p;
    let inits = initialisers(cx, v)?;
    let name = |parody: bool| if parody { "__sinit_mailtblp.cpp" } else { "__sinit_mailtbl.cpp" };
    // The run of addresses the initialiser builds right below its MailTbl:
    // the ReMail rows it copies.
    let remail = |parody: bool| -> Result<(u32, u32), String> {
        let (a, end) = inits[name(parody)];
        let tbl = locate(cx, v, Some("desktop"), INF_MAIL_TBL[usize::from(parody)])?
            .ok_or_else(|| format!("{}: no MailTbl", v.tag()))?;
        let mut below: Vec<u32> =
            xfer::addresses(&run(&p, a, (end - a) / 4)?, p.gp).into_values().filter(|&x| x < tbl).collect();
        below.sort();
        let mut lo = *below.last().ok_or_else(|| format!("{}: no ReMail below MailTbl", v.tag()))?;
        for &x in below.iter().rev() {
            if lo - x > 0x100 {
                break;
            }
            lo = x;
        }
        Ok((tbl, lo))
    };
    let (tbl, rem) = remail(parody)?;
    let nre = (tbl - rem) / REMAIL_SIZE;
    let nmail = (remail(true)?.1 - remail(false)?.0) / MAIL_SIZE;
    let mut m = machine(&p, Features::default());
    for k in 0..nre {
        for f in 0..5 {
            store(&mut m, rem + k * REMAIL_SIZE + 4 * f, MARK | k << 4 | f);
        }
    }
    for i in 0..nmail {
        for slot in [ONE_RES, TWO_RES] {
            for f in 0..5 {
                store(&mut m, tbl + i * MAIL_SIZE + slot + 4 * f, 0xFFFF_FFFF);
            }
        }
    }
    let init = inits[name(parody)].0;
    m.call(init, &[], 5_000_000).map_err(|e| format!("{}: {}: {e:?}", v.tag(), name(parody)))?;
    let mut links = Vec::new();
    for i in 0..nmail {
        let mut row = [0i32; 2];
        for (s, slot) in [ONE_RES, TWO_RES].into_iter().enumerate() {
            let w: Vec<u32> = (0..5).map(|f| load(&m, tbl + i * MAIL_SIZE + slot + 4 * f)).collect();
            if w.iter().all(|&x| x == 0xFFFF_FFFF) {
                row[s] = -1;
                continue;
            }
            let k = (w[0] >> 4) & 0xFFFFF;
            if !w.iter().enumerate().all(|(f, &x)| x == MARK | k << 4 | f as u32) || k >= nre {
                return Err(format!("{}: mail {i}: reply slot 0x{slot:x} is not a whole ReMail row: {w:x?}", v.tag()));
            }
            row[s] = k as i32;
        }
        links.push((row[0], row[1]));
    }
    Ok(Rc::new(MailLinks { remail: rem, remail_rows: nre, links }))
}
