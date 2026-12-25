//! Finding the places ([`super`]): each address the manifest asks American
//! Infection for ([`Gen::asked`]) looked up in a Japanese program that has
//! its symbols. A named table is where its name is. The compiler's own
//! literals (`@1234`) have no name to go by: they are the thing a function
//! of the same name uses at the same point among its references, or what
//! the same word of a named table points at.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::rc::Rc;

use crate::context::Gen;
use crate::dtype::OLDER_NAMES;
use crate::dwarf::{Dwarf, Ty};
use crate::elf::{STT_FUNC, Symbol};
use crate::program::Program;
use crate::volume::{self, Volume};

const NOT_THERE: &str = "not in the volume";
const PLAIN_LETTERS: &str = "plain letters, no glyph codes";
const MENU_BLOCK: &str = "MenuBlock, a table of the file's own there";
const REFUSED: &str = "the 22 names CheckName refuses";
const KITE: &str = "Kite's own name, filled up to eight characters";
const CHOSEN_EARLIER: &str = "OnThinkMagic picks its spell before the cinema bars";
const ONE_STORY: &str = "one table, whether or not the member's story has begun";

/// The volumes older than American Infection.
const OLDER: &[Volume] = &[Volume::InfJp, Volume::MutJp];

/// The volumes, the section, Infection's address, theirs (None for one they
/// have not) and why.
type ByHand = (&'static [Volume], &'static str, u32, Option<u32>, &'static str);

/// Addresses decided by reading the programs, where the functions that use
/// a literal differ.
const BY_HAND: &[ByHand] = &[
    (&[Volume::InfJp], "gcmn", 0x005E_BA90, None, "EnemyBurst gives every image one model"),
    (OLDER, "gcmn", 0x005E_BE40, None, "OnThinkPrediction only calls one of four attacks"),
    (OLDER, "gcmn", 0x005E_BE50, None, "OnThinkPrediction says nothing"),
    (OLDER, "gcmn", 0x005E_BEE0, None, "OnThinkPrediction lays no skill"),
    (OLDER, "gcmn", 0x005E_C260, None, "ccBoss05::SendMessage casts no spell"),
    (&[Volume::InfJp], "gcmn", 0x0063_7F90, Some(0x005C_7D10), ONE_STORY),
    (&[Volume::InfJp], "gcmn", 0x0063_7FF0, Some(0x005C_7D10), ONE_STORY),
    (&[Volume::InfJp], "gcmn", 0x0063_8150, Some(0x005C_7E70), ONE_STORY),
    (&[Volume::InfJp], "gcmn", 0x0063_81B0, Some(0x005C_7E70), ONE_STORY),
    (&[Volume::InfJp], "gcmn", 0x0063_8310, Some(0x005C_7FD0), ONE_STORY),
    (&[Volume::InfJp], "gcmn", 0x0063_8370, Some(0x005C_7FD0), ONE_STORY),
    (&[Volume::InfJp], "gcmn", 0x0063_8800, Some(0x005C_8460), ONE_STORY),
    (&[Volume::InfJp], "gcmn", 0x0063_8890, Some(0x005C_8460), ONE_STORY),
    (&[Volume::InfJp], "gcmn", 0x006E_0140, None, "GtNewMenuDisp writes no title"),
    (&[Volume::InfJp], "gcmn", 0x006D_FEC8, Some(0x0065_C558), PLAIN_LETTERS),
    (&[Volume::InfJp], "gcmn", 0x006D_FED8, Some(0x0065_C548), PLAIN_LETTERS),
    (&[Volume::InfJp], "gcmn", 0x006D_FEE0, Some(0x0065_C550), PLAIN_LETTERS),
    (&[Volume::InfJp], "main", 0x0037_2C70, None, "ccFacePanel::Draw writes its numbers, no dashes"),
    (&[Volume::InfJp], "desktop", 0x0042_C6B0, Some(0x0040_D230), MENU_BLOCK),
    (&[Volume::MutJp], "desktop", 0x0042_C6B0, Some(0x0042_9890), MENU_BLOCK),
    (&[Volume::InfJp], "desktop", 0x0042_C6C0, Some(0x0040_D280), REFUSED),
    (&[Volume::MutJp], "desktop", 0x0042_C6C0, Some(0x0042_98E0), REFUSED),
    (&[Volume::InfJp], "desktop", 0x0046_10C8, Some(0x0044_48D0), KITE),
    (&[Volume::MutJp], "desktop", 0x0046_10C8, Some(0x0046_2070), KITE),
    (&[Volume::OutJp], "desktop", 0x0042_C6B0, Some(0x0044_7D80), MENU_BLOCK),
    (&[Volume::OutJp], "desktop", 0x0042_C6C0, Some(0x0044_7DD0), REFUSED),
    (&[Volume::OutJp], "desktop", 0x0046_10C8, Some(0x0048_1300), KITE),
    (&[Volume::OutJp], "main", 0x0037_81E0, Some(0x0039_2AE8), CHOSEN_EARLIER),
    (&[Volume::OutJp], "gcmn", 0x005E_C410, Some(0x0061_5BB0), CHOSEN_EARLIER),
];

/// A place as the list writes it.
struct Found {
    va: Option<u32>,
    inf_size: u32,
    size: u32,
    name: String,
    how: String,
}

/// The committed list of the volume.
pub fn path(v: Volume) -> PathBuf {
    volume::root().join("crates/piney-gen/src/japan").join(format!("{}.tsv", v.dir()))
}

/// A literal the compiler named: `@1234`.
fn literal(name: &str) -> bool {
    name.starts_with('@')
}

/// A function's static as the compiler names it, `name$1234`, without the
/// number, which is the build's own.
fn own_static(name: &str) -> Option<&str> {
    let (base, n) = name.rsplit_once('$')?;
    (!n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).then_some(base)
}

/// A mangled function's name and class, without its arguments:
/// `CheckName__17NameEntry_Control` of `CheckName__17NameEntry_ControlFPA20_ci`.
fn method(name: &str) -> Option<&str> {
    let class = name.rfind("__").filter(|&at| at > 0)? + 2;
    let mut at = class;
    let number = |at: usize| -> Option<(usize, usize)> {
        let n = name[at..].bytes().take_while(u8::is_ascii_digit).count();
        Some((name[at..at + n].parse().ok()?, at + n))
    };
    // `Q23std4pair`: so many names, each after its length.
    let mut parts = usize::from(name[at..].starts_with(|c: char| c.is_ascii_digit()));
    if name[at..].starts_with('Q') {
        parts = usize::from(name.as_bytes().get(at + 1)?.checked_sub(b'0')?);
        at += 2;
    }
    for _ in 0..parts {
        let (n, from) = number(at)?;
        at = from + n;
    }
    let args = name.get(at..)?;
    args.strip_prefix('C').unwrap_or(args).starts_with('F').then(|| &name[..at])
}

/// Where a literal was found: its address, its size and how.
type Spot = (u32, u32, String);

/// What a function refers to, in order, each thing once: a named one by
/// its name, a literal by its size.
struct Reference {
    name: Option<String>,
    value: u32,
    size: u32,
}

/// Whether two references agree.
type Same = fn(&Reference, &Reference) -> bool;

/// Every function's references, by its name.
type Uses = HashMap<String, Vec<Reference>>;

fn uses(p: &Program) -> Uses {
    let mut sites: Vec<(u32, usize)> =
        p.relocs().iter().filter(|r| matches!(r.kind, 2 | 4..=7)).map(|r| (r.offset, r.symbol)).collect();
    sites.sort_unstable();
    let mut out = Uses::new();
    for (at, sym) in sites {
        let (Some(f), Some(s)) = (p.function_at(at), p.elf.symbols.get(sym)) else { continue };
        let refs = out.entry(f.name.clone()).or_default();
        if refs.iter().any(|r| r.value == s.value) {
            continue;
        }
        let name = (!literal(&s.name)).then(|| own_static(&s.name).unwrap_or(&s.name).to_string());
        refs.push(Reference { name, value: s.value, size: s.size });
    }
    out
}

/// Which of `b` stands where `a[at]` does: the longest run of references
/// the two lists share in order, `same` saying which agree.
fn opposite(a: &[Reference], b: &[Reference], at: usize, same: Same) -> Option<usize> {
    let mut best = vec![vec![0u16; b.len() + 1]; a.len() + 1];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            best[i][j] = if same(&a[i], &b[j]) { best[i + 1][j + 1] + 1 } else { best[i + 1][j].max(best[i][j + 1]) };
        }
    }
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        if same(&a[i], &b[j]) {
            if i == at {
                return Some(j);
            }
            (i, j) = (i + 1, j + 1);
        } else if best[i + 1][j] >= best[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    None
}

/// Every global's row type as the DWARF declares it, by name, with its
/// address (0 for some statics).
type Types = HashMap<String, Vec<(u32, String)>>;

fn types(dw: &Dwarf) -> Rc<Types> {
    let mut out = Types::new();
    for (name, at, ty) in dw.named_globals() {
        let row = match &ty {
            // So many lines a member: the manifest reads them as one list.
            Ty::Array(_, row) => match &**row {
                Ty::Array(_, line) if matches!(**line, Ty::Ptr(_)) => dw.describe(line),
                row => dw.describe(row),
            },
            other => dw.describe(other),
        };
        let row = OLDER_NAMES.iter().fold(row, |row, (now, then)| if row == *then { now.to_string() } else { row });
        out.entry(name.to_string()).or_default().push((at, row));
    }
    Rc::new(out)
}

/// The two programs with one overlay, and their functions' references.
struct Pair {
    inf: Rc<Program>,
    own: Rc<Program>,
    inf_uses: Uses,
    own_uses: Uses,
    inf_types: Rc<Types>,
    own_types: Rc<Types>,
}

impl Pair {
    fn open(
        cx: &Gen,
        v: Volume,
        overlay: Option<&'static str>,
        [inf_types, own_types]: [Rc<Types>; 2],
    ) -> Result<Pair, String> {
        let (inf, own) = (cx.open(Volume::Inf, overlay)?.p, cx.open(v, overlay)?.p);
        let (inf_uses, own_uses) = (uses(&inf), uses(&own));
        Ok(Pair { inf, own, inf_uses, own_uses, inf_types, own_types })
    }

    /// Whether a function of Infection's refers to its `va`.
    fn used(&self, va: u32) -> bool {
        self.inf_uses.values().flatten().any(|r| r.value == va)
    }

    /// The volume's function of Infection's `name`: that very one, or the
    /// only one of its class and name when the arguments' types changed.
    fn function(&self, name: &str) -> Option<&str> {
        if let Some((own, _)) = self.own_uses.get_key_value(name) {
            return Some(own);
        }
        let of = method(name)?;
        let mut like = self.own_uses.keys().filter(|n| method(n) == Some(of));
        like.next().filter(|_| like.next().is_none()).map(String::as_str)
    }

    fn same_bytes(&self, s: &Symbol, va: u32, size: u32) -> bool {
        let read = |p: &Program, at: u32, n: u32| p.read(at, n as usize).ok();
        s.size == size && read(&self.inf, s.value, s.size) == read(&self.own, va, size)
    }

    /// The literal `s` by the functions that use it: the best agreement
    /// over them, its bytes first and then its size.
    fn by_users(&self, s: &Symbol) -> Option<Spot> {
        let mut best: Option<((bool, bool), Spot)> = None;
        let mut names: Vec<&String> = self.inf_uses.keys().collect();
        names.sort();
        for f in names {
            let refs = &self.inf_uses[f];
            let Some(at) = refs.iter().position(|r| r.value == s.value) else { continue };
            let Some(theirs) = self.function(f).and_then(|f| self.own_uses.get(f)) else { continue };
            let sized: Same = |a, b| a.name == b.name && (a.name.is_some() || a.size == b.size);
            for same in [sized, |a, b| a.name == b.name] {
                let Some(j) = opposite(refs, theirs, at, same) else { continue };
                let t = &theirs[j];
                let score = (self.same_bytes(s, t.value, t.size), t.size == s.size);
                if best.as_ref().is_none_or(|b| score > b.0) {
                    let how = match score {
                        (true, _) => "used by",
                        (_, true) => "used by, other bytes,",
                        _ => "used by, other size,",
                    };
                    best = Some((score, (t.value, t.size, format!("{how} {f}"))));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The literal `s` by the named table that points at it.
    fn by_pointer(&self, s: &Symbol) -> Option<Spot> {
        self.inf.relocs().iter().filter(|r| r.kind == 2 && r.addr == Some(s.value)).find_map(|r| {
            let (t, off) = self.inf.symbol_at(r.offset, 0).filter(|(t, _)| t.kind != STT_FUNC && !literal(&t.name))?;
            let mine = self.named(t).ok()??;
            (off < mine.size).then_some(())?;
            let va = self.own.u32(mine.value + off).ok().filter(|&w| self.own.mapped(w) && w != 0)?;
            let size = self.own.symbol_at(va, 0).filter(|x| x.1 == 0).map_or(0, |x| x.0.size);
            let how = if self.same_bytes(s, va, size) { "in" } else { "in, other bytes," };
            Some((va, size, format!("{how} {}+0x{off:x}", t.name)))
        })
    }

    /// The volume's symbol of Infection's `s`. Statics of several files may
    /// share a name; both programs link the files in one order, so the
    /// second is the second as long as there are as many. With more or
    /// fewer of them it is the only one of the size, or not plain.
    fn named(&self, s: &Symbol) -> Result<Option<&Symbol>, String> {
        let all = |p: &Program| -> BTreeSet<u32> {
            p.symbols.iter().filter(|t| t.name == s.name && t.value != 0).map(|t| t.value).collect()
        };
        let (ours, theirs) = (all(&self.inf), all(&self.own));
        if !theirs.is_empty() {
            let named = |va: u32| self.own.symbols.iter().find(|t| t.value == va && t.name == s.name);
            if ours.len() == theirs.len() {
                let at = ours.iter().position(|&va| va == s.value);
                return Ok(at.and_then(|at| theirs.iter().nth(at)).and_then(|&va| named(va)));
            }
            let mut fit = theirs.iter().filter_map(|&va| named(va)).filter(|t| t.size == s.size);
            return match (fit.next(), fit.next()) {
                (Some(one), None) => Ok(Some(one)),
                _ => Err(format!("{} tables of the name here, {} in Infection", theirs.len(), ours.len())),
            };
        }
        let mut like = self.own.symbols.iter().filter(|t| match (own_static(&s.name), method(&s.name)) {
            (Some(base), _) => own_static(&t.name) == Some(base),
            (None, Some(of)) => t.kind == STT_FUNC && method(&t.name) == Some(of),
            (None, None) => false,
        });
        Ok(like.next().filter(|t| like.all(|u| t.value == u.value)))
    }

    /// Whether two tables of one name hold the same type, by the DWARF of
    /// both: a name may have gone to another table since.
    fn same_type(&self, s: &Symbol, mine: &Symbol) -> Result<(), String> {
        let of = |types: &Types, s: &Symbol| {
            let all = types.get(&s.name)?;
            all.iter().find(|t| t.0 == s.value).or(all.first()).map(|t| t.1.clone())
        };
        match (of(&self.inf_types, s), of(&self.own_types, mine)) {
            (Some(a), Some(b)) if a != b => Err(format!("rows of {a} in Infection, of {b} here")),
            _ => Ok(()),
        }
    }

    /// Where Infection's `inf` is, or why that is not plain.
    fn find(&self, v: Volume, overlay: Option<&'static str>, inf: u32) -> Result<Found, String> {
        let sec = super::section(overlay, inf);
        let (s, off) = self.inf.symbol_at(inf, 0).ok_or("Infection names nothing there")?;
        let inf_size = if off == 0 { s.size } else { 0 };
        let name = if off == 0 { s.name.clone() } else { format!("{}+0x{off:x}", s.name) };
        if let Some(&(.., va, why)) = BY_HAND.iter().find(|h| h.0.contains(&v) && (h.1, h.2) == (sec, inf)) {
            let size = va.and_then(|va| self.own.symbol_at(va, 0)).filter(|x| x.1 == 0).map_or(0, |x| x.0.size);
            return Ok(Found { va, inf_size, size, name, how: format!("by hand: {why}") });
        }
        let (va, size, how) = if literal(&s.name) {
            let users: Vec<&String> =
                self.inf_uses.iter().filter(|(_, r)| r.iter().any(|r| r.value == s.value)).map(|(f, _)| f).collect();
            match self.by_users(s).or_else(|| self.by_pointer(s)) {
                Some(found) => found,
                None if !users.is_empty() && !users.iter().any(|f| self.function(f).is_some()) => {
                    let first = users.into_iter().min().map_or("", |f| f.as_str());
                    let how = format!("not in the volume, nor is {first}");
                    return Ok(Found { va: None, inf_size, size: 0, name, how });
                }
                None => return Err(format!("a literal only {users:?} use")),
            }
        } else if let Some(mine) = self.named(s)? {
            self.same_type(s, mine)?;
            (mine.value, mine.size, "name".to_string())
        } else {
            return Ok(Found { va: None, inf_size, size: 0, name, how: NOT_THERE.into() });
        };
        if off != 0 && size != s.size {
            return Err(format!("inside a table of another size (0x{:x}, 0x{size:x})", s.size));
        }
        Ok(Found { va: Some(va + off), inf_size, size: if off == 0 { size } else { 0 }, name, how })
    }
}

/// The volume's list, made from the two programs; an error names every
/// address that wants a [`BY_HAND`] row.
pub fn list(cx: &Gen, v: Volume) -> Result<String, String> {
    let asked = cx.asked()?;
    let types = [types(&*cx.dwarf_of(Volume::Inf)?), types(&*cx.dwarf_of(v)?)];
    let mut pairs: BTreeMap<Option<&'static str>, Pair> = BTreeMap::new();
    for (overlay, _) in &asked {
        if !pairs.contains_key(overlay) {
            pairs.insert(*overlay, Pair::open(cx, v, *overlay, types.clone())?);
        }
    }
    let mut out = format!(
        "# {}: where it keeps what the manifest names by American Infection's address\n\
         # (piney-gen places). section, Infection's address, the volume's, their sizes, name, how\n",
        v.tag()
    );
    let mut unclear = Vec::new();
    for (overlay, inf) in asked {
        let sec = super::section(overlay, inf);
        // A small literal of an overlay's function is kept in the main
        // program: the pair whose functions use it finds it.
        let pair = &pairs[&overlay];
        let pair = if overlay.is_none() && !pair.used(inf) {
            pairs.values().find(|p| p.used(inf)).unwrap_or(pair)
        } else {
            pair
        };
        let mut found = pair.find(v, overlay, inf);
        // A table of the main program may be an overlay's own in the volume.
        if overlay.is_none() && matches!(&found, Ok(f) if f.va.is_none() && f.how == NOT_THERE) {
            let moved = pairs.values().map(|p| p.find(v, overlay, inf)).find(|f| matches!(f, Ok(f) if f.va.is_some()));
            found = moved.unwrap_or(found);
        }
        match found {
            Ok(f) => {
                let va = f.va.map_or("-".to_string(), |va| format!("{va:08x}"));
                writeln!(out, "{sec}\t{inf:08x}\t{va}\t{:x}\t{:x}\t{}\t{}", f.inf_size, f.size, f.name, f.how).unwrap();
            }
            Err(why) => {
                let name = pair.inf.name_at(inf, 0).unwrap_or_default();
                unclear.push(format!("{sec} 0x{inf:08x} {name}: {why}"));
            }
        }
    }
    for (overlay, name) in cx.asked_by_name()? {
        let sec = overlay.unwrap_or("main");
        let mut mine = pairs[&overlay].own.symbols.iter().filter(|s| s.name == name && s.value != 0);
        match (mine.next(), mine.next()) {
            (Some(s), None) => {
                writeln!(out, "{sec}\t-\t{:08x}\t0\t{:x}\t{name}\tits own name", s.value, s.size).unwrap()
            }
            (None, _) => writeln!(out, "{sec}\t-\t-\t0\t0\t{name}\tnot in the volume").unwrap(),
            _ => unclear.push(format!("{sec} {name}: more than one")),
        }
    }
    if unclear.is_empty() {
        Ok(out)
    } else {
        Err(format!("{}: {} unclear\n{}", v.tag(), unclear.len(), unclear.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_function_without_its_arguments() {
        assert_eq!(method("CheckName__17NameEntry_ControlFPA20_ci"), Some("CheckName__17NameEntry_Control"));
        assert_eq!(method("Int2StrFF__FPcii"), Some("Int2StrFF__"));
        assert_eq!(method("__ct__9ccRtownPCFP7ccEntry"), Some("__ct__9ccRtownPC"));
        assert_eq!(
            method("__dt__Q223ccThunderSummonsElement9THUNDER_TFv"),
            Some("__dt__Q223ccThunderSummonsElement9THUNDER_T")
        );
        assert_eq!(method("npcTbl"), None);
        assert_eq!(method("__sinit_sdmng.cpp"), None);
    }
}
