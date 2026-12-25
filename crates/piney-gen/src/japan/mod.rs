//! Where the Japanese discs keep what the manifest names by American
//! Infection's addresses. A Japanese build has no American disc beside it
//! to carry from, and its programs are fixed (`Volume::identify` knows each
//! by its bytes), so the places are found once ([`find`], `piney-gen
//! places`) and kept as a list beside this file.
//!
//! The list's columns: the section (`main` or an overlay), Infection's
//! address (`-` for a table it has no use for), the volume's (`-` for one
//! it has not), the two tables' sizes, the name, and how it was found.

mod carried;
mod find;

use std::collections::HashMap;
use std::rc::Rc;

use crate::context::Gen;
use crate::layout::{Count, Layout, Read, Value};
use crate::volume::{Ctx, Volume};

pub use find::path;

/// Where one of Infection's addresses is on a Japanese disc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// None where the volume has no such thing.
    pub va: Option<u32>,
    /// The size of Infection's table at the address and of the volume's:
    /// 0 for an address inside one.
    pub inf_size: u32,
    pub size: u32,
}

/// The volume's list, found anew: by its own names, or by its donor's.
pub fn list(cx: &Gen, v: Volume) -> Result<String, String> {
    if crate::volume::named(v) { find::list(cx, v) } else { carried::list(cx, v) }
}

/// What the manifest asks for a table by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Key {
    /// Infection's address of it.
    Infection(u32),
    /// The Japanese programs' own name, where Infection has none to go by.
    Own(&'static str),
}

/// A volume's places by section (`main` is the empty name) and key.
pub(crate) type Places = Rc<HashMap<(&'static str, Key), Place>>;

/// The volume's list, for the Japanese discs that have one.
fn text(v: Volume) -> Option<&'static str> {
    match v {
        Volume::InfJp => Some(include_str!("infection-jp.tsv")),
        Volume::MutJp => Some(include_str!("mutation-jp.tsv")),
        Volume::OutJp => Some(include_str!("outbreak-jp.tsv")),
        Volume::QuaJp => Some(include_str!("quarantine-jp.tsv")),
        _ => None,
    }
}

/// The section an address is in, as the lists name it.
fn section(overlay: Option<&'static str>, inf: u32) -> &'static str {
    overlay.filter(|_| inf >= 0x0040_0000).unwrap_or("main")
}

/// One line of a list.
fn row(line: &'static str) -> Result<((&'static str, Key), Place), String> {
    let bad = || format!("not a place: {line:?}");
    let f: Vec<&'static str> = line.split('\t').collect();
    let [sec, inf, va, inf_size, size, name, _how] = f[..] else { return Err(bad()) };
    let hex = |s: &str| u32::from_str_radix(s, 16).map_err(|_| bad());
    let va = if va == "-" { None } else { Some(hex(va)?) };
    let place = Place { va, inf_size: hex(inf_size)?, size: hex(size)? };
    let key = if inf == "-" { Key::Own(name) } else { Key::Infection(hex(inf)?) };
    Ok(((sec, key), place))
}

fn places(cx: &Gen, v: Volume) -> Result<Places, String> {
    cx.places.try_get(v, || {
        let text = text(v).ok_or_else(|| format!("{}: its tables' places are not known yet", v.tag()))?;
        let rows = text.lines().filter(|l| !l.starts_with('#')).map(row);
        rows.collect::<Result<HashMap<_, _>, String>>().map(Rc::new)
    })
}

/// Where Infection's `inf` is on the Japanese volume `v`.
pub fn place(cx: &Gen, v: Volume, overlay: Option<&'static str>, inf: u32) -> Result<Place, String> {
    let sec = section(overlay, inf);
    places(cx, v)?
        .get(&(sec, Key::Infection(inf)))
        .copied()
        .ok_or_else(|| format!("{}: Infection's {sec} 0x{inf:08x} is not in its list (piney-gen places)", v.tag()))
}

/// Where the Japanese volume `v` keeps its own table `name`.
fn own_place(cx: &Gen, v: Volume, sec: &'static str, name: &'static str) -> Result<Place, String> {
    let found = places(cx, v)?.get(&(sec, Key::Own(name))).copied();
    found.ok_or_else(|| format!("{}: its {name} is not in its list (piney-gen places)", v.tag()))
}

/// Where the Japanese volume `v` keeps its own table `name`, with the size
/// `l` gives it for Infection's: its rows are then the volume's own.
pub fn own(
    cx: &Gen,
    v: Volume,
    overlay: Option<&'static str>,
    name: &'static str,
    l: &Layout,
) -> Result<Place, String> {
    let place = own_place(cx, v, overlay.unwrap_or("main"), name)?;
    let inf_size = if place.size == 0 { 0 } else { l.size().unwrap_or(0) };
    Ok(Place { inf_size, ..place })
}

/// `n` rows of `step` bytes, on a volume whose table is another size: all
/// of its own where they were all of Infection's, and as many as before
/// where the game reads past the end anyway. A part that no longer fits
/// is for the manifest to say.
fn rows(n: usize, step: u32, place: Place) -> Result<usize, String> {
    let (was, is) = (place.inf_size, place.size);
    let want = n as u32 * step;
    if was == is || was == 0 || want == is || want > was {
        Ok(n)
    } else if want == was {
        let whole = is % step == 0;
        whole.then_some((is / step) as usize).ok_or_else(|| format!("rows of 0x{step:x} in a table of 0x{is:x}"))
    } else if want <= is {
        Ok(n)
    } else {
        Err(format!("{n} rows of 0x{step:x} from a table of 0x{is:x} (Infection's has 0x{was:x})"))
    }
}

/// The value at `at`, which is where `place` is in `c`'s volume.
pub fn read(l: &Layout, c: &Ctx, at: u32, place: Place) -> Read {
    // A table that ends in a row of its own may lack it where another one
    // follows at once: it ends with its own size too.
    if let Layout::Array { inner, until: Some(until), through, stride, .. } = l
        && place.size != 0
    {
        let step = stride.or_else(|| inner.size()).ok_or("an array of unsized rows")?;
        let mut rows = Vec::new();
        for i in 0..place.size / step {
            let row = inner.read(c, at + step * i)?;
            let ends = until(&row);
            if !ends || *through {
                rows.push(row);
            }
            if ends {
                break;
            }
        }
        return Ok(Value::List(rows));
    }
    resized(l, c, place)?.read(c, at)
}

/// The layout as it is at `place` in `c`'s volume: a whole table's rows
/// counted from the volume's own table.
fn resized(l: &Layout, c: &Ctx, place: Place) -> Result<Layout, String> {
    let mut out = l.clone();
    match &mut out {
        Layout::Array { inner, n, until: None, stride, .. } => {
            if let Some(step) = stride.or_else(|| inner.size()) {
                *n = Count::N(rows(n.get(c)?, step, place)?);
            }
        }
        Layout::TextRows { max, stride } => *max = rows(*max, *stride, place)?,
        Layout::Bytes { n, .. } => *n = Count::N(rows(n.get(c)?, 1, place)?),
        // One value for each of a fixed set: there must be room for all.
        Layout::Fixed { .. } | Layout::Keyed { .. } => {
            if let Some(size) = l.size()
                && size <= place.inf_size
                && size > place.size
                && place.size != 0
            {
                return Err(format!("0x{size:x} bytes from a table of 0x{:x}", place.size));
            }
        }
        _ => {}
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use piney_data::iso::Iso;
    use piney_data::volume::GCMN_PATH;

    use super::*;
    use crate::placement;

    /// The volume's image in `originals/jp`, for the tests that read one.
    fn image(v: Volume) -> Option<PathBuf> {
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../originals/jp");
        let images = std::fs::read_dir(dir).ok()?.filter_map(|e| Some(e.ok()?.path()));
        let is_v = |p: &PathBuf| {
            let gcmn = Iso::open(p).and_then(|mut iso| iso.read_path(GCMN_PATH));
            gcmn.is_ok_and(|g| Volume::identify(&g) == Ok(v))
        };
        images.into_iter().find(is_v)
    }

    /// Every table of the volume, by its group.
    fn tables(cx: &Gen, v: Volume) -> Vec<(&'static str, Vec<u8>)> {
        let mut out = Vec::new();
        for g in cx.groups().unwrap().iter() {
            out.push((g.name, crate::data::group_bytes(cx, g, v).unwrap()));
        }
        for g in placement::GROUPS {
            out.extend((g.make)(cx, v).unwrap().map(|b| (g.name, b)));
        }
        out
    }

    /// The discs with a list.
    const LISTED: [Volume; 4] = [Volume::InfJp, Volume::MutJp, Volume::OutJp, Volume::QuaJp];

    #[test]
    fn the_list_names_each_place_once() {
        for v in LISTED {
            let lines = || text(v).unwrap().lines().filter(|l| !l.starts_with('#'));
            let places: HashMap<_, _> = lines().map(|l| row(l).unwrap()).collect();
            assert_eq!(places.len(), lines().count(), "{v}");
            assert!(places.values().all(|p| p.va.is_some() || p.size == 0), "{v}: a size without a place");
        }
    }

    #[test]
    fn a_table_has_the_volumes_own_rows() {
        let place = |inf_size, size| Place { va: Some(0), inf_size, size };
        // All of Infection's table is all of the volume's.
        assert_eq!(rows(10, 8, place(80, 56)), Ok(7));
        // The first of a table stay the first.
        assert_eq!(rows(3, 8, place(80, 56)), Ok(3));
        assert!(rows(9, 8, place(80, 56)).is_err());
        // Read past the end as before, and with no size to go by.
        assert_eq!(rows(12, 8, place(80, 56)), Ok(12));
        assert_eq!(rows(10, 8, place(0, 0)), Ok(10));
    }

    /// `piney-gen places --check`, where both discs are extracted.
    #[test]
    fn the_list_is_what_the_finder_finds() {
        for v in LISTED {
            if ![Volume::Inf, v].into_iter().all(|v| crate::volume::elf_path(v).exists()) {
                eprintln!("skipped: Infection's or {v}'s program is not in work/");
                continue;
            }
            assert!(list(&Gen::new(), v).unwrap() == text(v).unwrap(), "run piney-gen places --volume {}", v.tag());
        }
    }

    /// A Japanese build has no American disc: its own types stand in for
    /// American Infection's, or for the stripped Vol. 4 its donor's, and the
    /// same tables come out.
    #[test]
    fn a_japanese_disc_needs_no_american_one() {
        for v in LISTED {
            let discs: Option<Vec<_>> =
                [Some(v), v.donor()].into_iter().flatten().map(|d| Some((d, image(d)?))).collect();
            let Some(discs) = discs.filter(|_| crate::volume::elf_path(Volume::Inf).exists()) else {
                eprintln!("skipped: no {v} image, or no Infection to compare with");
                continue;
            };
            same_alone(v, discs);
        }
    }

    fn same_alone(v: Volume, discs: Vec<(Volume, PathBuf)>) {
        let given = |read: Volume| read == v || Some(read) == v.donor();
        let mut alone = Gen::new();
        for (d, image) in discs {
            alone.use_disc(d, image);
        }
        let own = tables(&alone, v);
        alone.programs.forget(|&(read, overlay)| {
            assert!(given(read), "{read}: {overlay:?}");
            false
        });
        alone.dwarf.forget(|&read| {
            assert!(given(read), "{read}");
            false
        });
        for ((name, own), (_, beside)) in own.iter().zip(&tables(&Gen::new(), v)) {
            assert!(own == beside, "{v}: {name} differs with American Infection's types");
        }
    }
}
