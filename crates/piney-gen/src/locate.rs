//! Where an entry is in each volume. On Infection at its own address; on
//! the later volumes the carry's place (`carry`'s cache), the volume's own
//! name for it, the places the code that reads it builds, and where its
//! neighbours went, each that reads as the layout scored by how much of it
//! is like Infection's.

use std::collections::HashMap;
use std::rc::Rc;

use piney_data::le::Le;

use crate::context::Gen;
use crate::japan;
use crate::layout::Value;
use crate::manifest::{Entry, Group};
use crate::volume::{Ctx, Region, Revision, Volume, donor};

/// The carry's section of an overlay: 0 main, then the PRG ids.
pub fn section(overlay: Option<&str>) -> u32 {
    match overlay {
        None => 0,
        Some("gcmn") => 1,
        Some("demo") => 2,
        Some("desktop") => 3,
        Some("toppage") => 4,
        Some(o) => panic!("unknown overlay {o}: the manifest names five"),
    }
}

pub(crate) type Values = Rc<Vec<Value>>;
pub(crate) type Rows = Rc<Vec<(u32, u32, u32, u32)>>;
/// A code range: its start, its words and their opcode keys.
pub(crate) type Code = Rc<(u32, Vec<u32>, Vec<u16>)>;

fn rows(cx: &Gen, v: Volume) -> Result<Rows, String> {
    cx.carry_rows.try_get(v, || crate::carry::cached(cx, v).map(Rc::new))
}

/// Infection's `inf` in the volume by the carry: a global holding it, or a
/// stretch between two rows laid out alike.
pub fn carried(cx: &Gen, v: Volume, sec: u32, inf: u32) -> Result<Option<u32>, String> {
    if v == Volume::Inf {
        return Ok(Some(inf));
    }
    let rows = rows(cx, v)?;
    let key = (sec, inf, u32::MAX, u32::MAX);
    let i = rows.partition_point(|r| *r <= key);
    for r in rows[i.saturating_sub(8)..i].iter().rev() {
        if r.0 == sec && r.1 <= inf && inf < r.1 + r.2.max(1) {
            return Ok(Some(r.3 + inf - r.1));
        }
    }
    if i > 0 && i < rows.len() {
        let (lo, hi) = (rows[i - 1], rows[i]);
        if lo.0 == sec && sec == hi.0 && hi.1.wrapping_sub(lo.1) == hi.3.wrapping_sub(lo.3) {
            return Ok(Some(lo.3 + inf - lo.1));
        }
    }
    Ok(None)
}

/// [`carried`] in the overlay's section, or main's for a low address.
fn carry_of(cx: &Gen, v: Volume, overlay: Option<&str>, inf: u32) -> Result<Option<u32>, String> {
    let sec = if inf >= 0x0040_0000 { section(overlay) } else { 0 };
    match carried(cx, v, sec, inf)? {
        None if sec == 0 && overlay.is_some() => carried(cx, v, section(overlay), inf),
        found => Ok(found),
    }
}

/// Note that an entry reads Infection's `inf` ([`Gen::asked`]).
fn ask(cx: &Gen, overlay: Option<&'static str>, inf: u32) {
    cx.sought.borrow_mut().insert((overlay.filter(|_| inf >= 0x0040_0000), inf));
}

/// The entry's address in the volume: the carry's, the volume's own name
/// for it, or the code's; a Japanese volume's by its list.
pub fn locate(cx: &Gen, v: Volume, overlay: Option<&'static str>, inf: u32) -> Result<Option<u32>, String> {
    ask(cx, overlay, inf);
    if v == Volume::Inf {
        return Ok(Some(inf));
    }
    if v.region() == Region::Japan {
        return japan::place(cx, v, overlay, inf).map(|p| p.va);
    }
    if let Some(va) = carry_of(cx, v, overlay, inf)? {
        return Ok(Some(va));
    }
    let ip = cx.ctx(Volume::Inf, overlay).p;
    if let Some((s, 0)) = ip.symbol_at(inf, 0)
        && ip.symbol_named(&s.name).is_some()
        && let Some(mine) = cx.ctx(v, overlay).p.symbol_named(&s.name)
    {
        return Ok(Some(mine.value));
    }
    Ok(by_code(cx, v, overlay, inf))
}

/// Infection's `inf` in the context's volume (for a custom entry).
pub fn find(c: &Ctx, inf: u32, overlay: Option<&'static str>) -> Result<u32, String> {
    let cx = c.cx;
    let ov = overlay.or(c.overlay);
    locate(cx, c.volume, ov, inf)?
        .ok_or_else(|| format!("{}: find (Infection 0x{inf:08x}) not found: give it a finder", c.volume.tag()))
}

const LO_OPS: [u32; 19] =
    [0x09, 0x0d, 0x20, 0x21, 0x23, 0x24, 0x25, 0x27, 0x28, 0x29, 0x2b, 0x31, 0x35, 0x37, 0x39, 0x3d, 0x3f, 0x1e, 0x1f];

fn key(w: u32) -> u16 {
    let op = w >> 26;
    if matches!(op, 0x00 | 0x1c | 0x11 | 0x12) { ((op << 8) | (w & 0x3f)) as u16 } else { ((op << 8) | 0xff) as u16 }
}

fn sext(imm: u32) -> u32 {
    (imm as u16 as i16) as i32 as u32
}

fn code(cx: &Gen, v: Volume, overlay: Option<&'static str>) -> Code {
    cx.code.get((v, overlay), || {
        let p = cx.ctx(v, overlay).p;
        let (lo, hi) = p.code_range(overlay.is_some());
        let n = (hi - lo) / 4;
        // The program's own code range: a read of it cannot miss.
        let raw = p.read(lo, 4 * n as usize).unwrap_or_else(|e| panic!("{}: its own code: {e}", v.tag()));
        let words: Vec<u32> = raw.le_iter::<u32>().collect();
        let keys = words.iter().map(|&w| key(w)).collect();
        Rc::new((lo, words, keys))
    })
}

/// (index of the lui, of its low half, the address built); a `$gp`-relative
/// access is its own pair.
fn pairs(ws: &[u32], gp: Option<u32>) -> Vec<(usize, usize, u32)> {
    let mut out = Vec::new();
    for (i, &w) in ws.iter().enumerate() {
        if let Some(gp) = gp
            && LO_OPS.contains(&(w >> 26))
            && (w >> 21) & 31 == 28
        {
            out.push((i, i, gp.wrapping_add(sext(w & 0xffff))));
            continue;
        }
        if w >> 26 != 0x0f {
            continue;
        }
        let (r, hi) = ((w >> 16) & 31, w & 0xffff);
        for (j, &x) in ws.iter().enumerate().take((i + 7).min(ws.len())).skip(i + 1) {
            if LO_OPS.contains(&(x >> 26)) && (x >> 21) & 31 == r {
                let imm = x & 0xffff;
                out.push((i, j, if x >> 26 == 0x0d { (hi << 16) | imm } else { (hi << 16).wrapping_add(sext(imm)) }));
                break;
            }
            if (x >> 16) & 31 == r && ![0x2b, 0x29, 0x28, 0x3f, 0x39].contains(&(x >> 26)) {
                break;
            }
        }
    }
    out
}

fn by_code_window(cx: &Gen, v: Volume, overlay: Option<&'static str>, inf: u32, window: usize) -> Option<u32> {
    let from = donor(v);
    let i = code(cx, from, overlay);
    let igp = cx.ctx(from, overlay).p.gp;
    let sites: Vec<(usize, usize)> = pairs(&i.1, igp).into_iter().filter(|p| p.2 == inf).map(|p| (p.0, p.1)).collect();
    if sites.is_empty() {
        return None;
    }
    let d = code(cx, v, overlay);
    let vgp = cx.ctx(v, overlay).p.gp;
    let (vws, vkeys) = (&d.1, &d.2);
    let mut found = std::collections::BTreeSet::new();
    for (si, sj) in sites {
        let (a, b) = (si.saturating_sub(window), (sj + window + 1).min(i.1.len()));
        let want = &i.2[a..b];
        if vws.len() < want.len() {
            continue;
        }
        for k in 0..vws.len() - want.len() {
            if vkeys[k] != want[0] || &vkeys[k..k + want.len()] != want {
                continue;
            }
            let (lui, low) = (vws[k + si - a], vws[k + sj - a]);
            let imm = low & 0xffff;
            if si == sj {
                if (low >> 21) & 31 != 28 {
                    continue;
                }
                let Some(g) = vgp else { continue };
                found.insert(g.wrapping_add(sext(imm)));
                continue;
            }
            if lui >> 26 != 0x0f || (low >> 21) & 31 != (lui >> 16) & 31 {
                continue;
            }
            let hi = (lui & 0xffff) << 16;
            found.insert(if low >> 26 == 0x0d { hi | imm } else { hi.wrapping_add(sext(imm)) });
        }
    }
    (found.len() == 1).then(|| *found.iter().next().unwrap())
}

/// The widest window of the code round the reference that gives one answer.
pub fn by_code(cx: &Gen, v: Volume, overlay: Option<&'static str>, inf: u32) -> Option<u32> {
    [8, 5, 3].into_iter().find_map(|w| by_code_window(cx, v, overlay, inf, w))
}

fn code_candidates(cx: &Gen, v: Volume, overlay: Option<&'static str>, inf: u32) -> Vec<u32> {
    let mut out = Vec::new();
    for w in [8, 5, 3] {
        if let Some(va) = by_code_window(cx, v, overlay, inf, w)
            && !out.contains(&va)
        {
            out.push(va);
        }
    }
    out
}

/// Where the nearest of Infection's other globals went, shifted by their
/// distance: a block of globals keeps its order.
fn neighbour_candidates(cx: &Gen, v: Volume, overlay: Option<&'static str>, inf: u32) -> Result<Vec<u32>, String> {
    let p = cx.ctx(Volume::Inf, overlay).p;
    let sec = if inf >= 0x0040_0000 { section(overlay) } else { 0 };
    let mut near: Vec<(u32, u32)> = p
        .symbols
        .iter()
        .filter(|s| s.kind == 1 && s.value != inf && s.value.abs_diff(inf) <= 0x100)
        .map(|s| (s.value.abs_diff(inf), s.value))
        .collect();
    near.sort();
    let place = |v: Volume, at: u32| match carried(cx, v, sec, at)? {
        None if sec == 0 && overlay.is_some() => carried(cx, v, section(overlay), at),
        found => Ok(found),
    };
    // Past Mutation a block laid out as Mutation's (a table that grew there)
    // keeps Mutation's distances, not Infection's.
    let mutation = if matches!(v, Volume::Out | Volume::Qua) { place(Volume::Mut, inf)? } else { None };
    let mut out = Vec::new();
    for &(_, at) in near.iter().take(12) {
        if let Some(c) = place(v, at)? {
            let va = c.wrapping_add(inf).wrapping_sub(at);
            if !out.contains(&va) {
                out.push(va);
            }
            if let (Some(m), Some(m_at)) = (mutation, place(Volume::Mut, at)?) {
                let va = c.wrapping_add(m).wrapping_sub(m_at);
                if !out.contains(&va) {
                    out.push(va);
                }
            }
        }
    }
    Ok(out)
}

/// The entry's value read at `va`.
fn read_at(g: &Group, e: &Entry, c: &Ctx, va: u32) -> Result<Value, String> {
    e.layout.read(c, va).map_err(|err| format!("{}: {}.{} at 0x{va:08x}: {err}", c.volume.tag(), g.name, e.name))
}

impl Gen {
    /// Every entry's value in the volume, read once a run.
    pub fn extract(&self, g: &Group, v: Volume) -> Result<Values, String> {
        self.extracted.try_get((g.name.to_string(), v), || match v.region() {
            Region::America => extract(self, g, v),
            Region::Japan => extract_placed(self, g, v),
        })
    }

    /// Every address of Infection's the American volumes' entries ask for,
    /// and the overlay it is in: what a Japanese volume's list must hold.
    pub fn asked(&self) -> Result<Vec<(Option<&'static str>, u32)>, String> {
        for v in Volume::AMERICAN {
            for g in self.groups()?.iter() {
                self.extract(g, v)?;
            }
        }
        Ok(self.sought.borrow().iter().copied().collect())
    }

    /// The tables only the Japanese programs have, by the overlay and the
    /// name there: the rest of what a volume's list must hold.
    pub fn asked_by_name(&self) -> Result<Vec<(Option<&'static str>, &'static str)>, String> {
        let groups = self.groups()?;
        Ok(groups.iter().flat_map(|g| &g.entries).filter_map(|e| Some((e.overlay, e.japan?))).collect())
    }
}

/// The value that stands for an entry the volume has not. What American
/// Infection lacks came after it, so the engines before it lack it too.
fn absent(e: &Entry, v: Volume) -> Option<&Value> {
    let of = |v: Volume| e.absent.iter().find(|a| a.0 == v).map(|a| &a.1);
    of(v).or_else(|| of(Volume::Inf).filter(|_| v.revision() < Revision::Inf))
}

/// A Japanese volume's values: each entry where the volume's list puts it,
/// the type's empty value for a table it has not. Nothing is guessed, so
/// nothing is compared with Infection; every entry that will not read is
/// named at once.
fn extract_placed(cx: &Gen, g: &Group, v: Volume) -> Result<Values, String> {
    cx.load(v)?;
    let mut out = Vec::new();
    let mut faults = Vec::new();
    let mut found: HashMap<&str, Option<u32>> = HashMap::new();
    for e in &g.entries {
        let c = cx.ctx(v, e.overlay);
        let read = || -> Result<(Value, Option<u32>), String> {
            if let Some(value) = absent(e, v) {
                return Ok((value.clone(), None));
            }
            let place = match *e {
                Entry { japan: Some(name), .. } => japan::own(cx, v, e.overlay, name, &e.layout)?,
                Entry { after: Some((base, off)), .. } => {
                    let va = found[base].map(|va| va.wrapping_add(off as u32));
                    japan::Place { va, inf_size: 0, size: 0 }
                }
                Entry { inf: Some(inf), .. } => japan::place(cx, v, e.overlay, inf)?,
                // Its own finder.
                _ => return Ok((read_at(g, e, &c, 0)?, None)),
            };
            let Some(at) = place.va else { return Ok((e.layout.empty(), None)) };
            let value = japan::read(&e.layout, &c, at, place);
            Ok((value.map_err(|m| format!("{}.{} at 0x{at:08x}: {m}", g.name, e.name))?, place.va))
        };
        match read() {
            Ok((value, va)) => {
                out.push(value);
                found.insert(e.name, va);
            }
            Err(m) => {
                faults.push(m);
                found.insert(e.name, None);
            }
        }
    }
    if faults.is_empty() { Ok(Rc::new(out)) } else { Err(format!("{}: {}", v.tag(), faults.join("\n"))) }
}

/// Every entry's value in the volume ([`Gen::extract`]).
fn extract(cx: &Gen, g: &Group, v: Volume) -> Result<Values, String> {
    cx.load(Volume::Inf)?;
    cx.load(v)?;
    let inf = if v == Volume::Inf { None } else { Some(cx.extract(g, Volume::Inf)?) };
    let mut out = Vec::new();
    let mut found: HashMap<&str, u32> = HashMap::new();
    for (i, e) in g.entries.iter().enumerate() {
        let c = cx.ctx(v, e.overlay);
        if let Some((_, val)) = e.absent.iter().find(|(av, _)| *av == v) {
            out.push(val.clone());
            continue;
        }
        if e.japan.is_some() {
            out.push(e.layout.empty());
            continue;
        }
        if let Some((base, off)) = e.after {
            let va = found[base].wrapping_add(off as u32);
            out.push(read_at(g, e, &c, va)?);
            found.insert(e.name, va);
            continue;
        }
        let Some(infa) = e.inf else {
            // Its own finder.
            out.push(read_at(g, e, &c, 0)?);
            continue;
        };
        if let Some(f) = e.stripped.as_ref().filter(|_| v != Volume::Inf) {
            out.push(f(&c).map_err(|err| format!("{}: {}.{}: {err}", v.tag(), g.name, e.name))?);
            continue;
        }
        if v == Volume::Inf {
            ask(cx, e.overlay, infa);
            out.push(read_at(g, e, &c, infa)?);
            found.insert(e.name, infa);
            continue;
        }
        let first = locate(cx, v, e.overlay, infa)?;
        let mut cands: Vec<u32> = first.into_iter().collect();
        if !(e.carried && first.is_some()) {
            cands.extend(code_candidates(cx, v, e.overlay, infa));
            cands.extend(neighbour_candidates(cx, v, e.overlay, infa)?);
        }
        let mut tried: Vec<(u32, Value)> = Vec::new();
        let mut errors = Vec::new();
        for va in cands {
            if tried.iter().any(|t| t.0 == va) {
                continue;
            }
            match e.layout.read(&c, va) {
                Ok(val) => tried.push((va, val)),
                Err(err) => errors.push(format!("0x{va:08x}: {err}")),
            }
        }
        if tried.is_empty() {
            let why = if errors.is_empty() { "not found: give it a finder".to_string() } else { errors.join("; ") };
            return Err(format!("{}: {}.{} (Infection 0x{infa:08x}): {why}", v.tag(), g.name, e.name));
        }
        let want = &inf.as_ref().unwrap()[i];
        let mut best = 0;
        let mut score = tried[0].1.likeness(want);
        for (j, t) in tried.iter().enumerate().skip(1) {
            let s = t.1.likeness(want);
            if s > score {
                (best, score) = (j, s);
            }
        }
        let (va, val) = tried.swap_remove(best);
        out.push(val);
        found.insert(e.name, va);
    }
    Ok(Rc::new(out))
}
