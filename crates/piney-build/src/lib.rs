//! What piney-build writes of the port's own into a disc: the data the port
//! takes from the disc ([`port_files`], under `PINEY/`), made once from the
//! disc's executable and files so that play never reads the executable
//! (`plans/build-data.md`). A build keeps them in each disc's manifest;
//! a disc image played on its own keeps them in its data folder in the
//! port's home ([`image_data`]). The build itself is [`build`]'s, the
//! discs' verdicts [`disc`]'s and the build's stamp [`stamp`]'s.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod build;
pub mod disc;
pub mod stamp;

use std::path::Path;

use piney_data::iso::Iso;
use piney_data::pack::{self, VERSION_FILE};
use piney_data::tables::made::MADE;
use piney_data::volume::Volume;

/// A run of the generator: the discs it reads each volume's files from
/// (its executable, overlays and `DATA.BIN`, named by `Gen::use_disc`), and
/// what it reads from them once. The later volumes also need Infection's:
/// their carried names and the tables' layouts are made from it. A volume
/// with no disc named is read from the discs extracted in `work/` (the
/// tools' copy).
pub use piney_gen::context::Gen;

/// Every port file of a disc, by its path under `PINEY/`: the data
/// version, the event scripts and messages, and every generator group's
/// values (`piney_gen::data`).
pub fn port_files(cx: &Gen, disc: &mut Iso) -> Result<Vec<(String, Vec<u8>)>, String> {
    let v = disc.volume().map_err(|e| e.to_string())?;
    let off = piney_event::official::load_iso(disc).map_err(|e| format!("{v}'s scripts: {e}"))?;
    let mut files = vec![
        (VERSION_FILE.to_string(), format!("{}\n", pack::version_text(MADE[v])).into_bytes()),
        (
            piney_event::official::EVENTS_FILE.to_string(),
            piney_event::official::events_text(v, &off.events).into_bytes(),
        ),
    ];
    // The generator reads the volume's files from the disc named for it
    // ([`Gen::use_disc`]).
    for g in cx.groups()?.iter() {
        let bytes = piney_gen::data::group_bytes(cx, g, v)?;
        files.push((format!("{}/{}.bin", piney_data::store::TABLES_DIR, g.name), bytes));
    }
    for g in piney_gen::placement::GROUPS {
        if let Some(bytes) = (g.make)(cx, v).map_err(|e| format!("{}: {e}", g.name))? {
            files.push((format!("{}/{}.bin", piney_data::store::TABLES_DIR, g.name), bytes));
        }
    }
    Ok(files)
}

/// Whether volume `v`'s data can be made: a stripped program's needs its
/// donor's disc beside it, once (the tables' layouts are the donor's
/// DWARF, and its globals are found by the donor's own; the owner chose
/// that over committing them). An error to show the player, where the
/// generator would end the process.
pub fn donor_beside(cx: &Gen, v: Volume) -> Result<(), String> {
    let Some(from) = v.donor() else { return Ok(()) };
    cx.read(from, from.executable())
        .map(|_| ())
        .map_err(|e| format!("{v}'s data is made once with {from}'s disc beside it; give its image too ({e})"))
}

/// A disc image's port data, made in its data folder
/// ([`piney_data::home::image_data`]) when missing or of another version; true
/// when it was made. A build's disc has its own and is left alone.
pub fn image_data(cx: &mut Gen, image: &Path) -> Result<bool, String> {
    let err = |e: &dyn std::fmt::Display| format!("{}: {e}", image.display());
    let mut iso = Iso::open(image).map_err(|e| err(&e))?;
    if iso.is_pack() || pack::has_port_data(&mut iso) {
        return Ok(false);
    }
    let dir = iso.data_dir().ok_or_else(|| err(&"no port folder to keep its data in"))?.to_path_buf();
    let v = iso.volume().map_err(|e| err(&e))?;
    cx.use_disc(v, image.to_path_buf());
    donor_beside(cx, v).map_err(|e| err(&e))?;
    let files = port_files(cx, &mut iso).map_err(|e| err(&e))?;
    // The version last (it is first in the list): until it is there, the
    // data counts as missing.
    for (path, bytes) in files.iter().rev() {
        let rest = path.split_once('/').map_or(path.as_str(), |(_, r)| r);
        let target = dir.join(rest);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| err(&e))?;
        }
        let part = target.with_extension("part");
        std::fs::write(&part, bytes).map_err(|e| err(&e))?;
        std::fs::rename(&part, &target).map_err(|e| err(&e))?;
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A stripped volume without its donor's disc is an error to show, not
    /// the generator's end of the process; the others need no other.
    #[test]
    fn a_stripped_volume_asks_for_its_donors_disc() {
        for (v, from) in [(Volume::Mut, Volume::Inf), (Volume::QuaJp, Volume::OutJp)] {
            let mut cx = Gen::new();
            assert_eq!(donor_beside(&cx, from), Ok(()));
            cx.use_disc(from, PathBuf::from("/nonexistent/donor.iso"));
            let e = donor_beside(&cx, v).unwrap_err();
            assert!(e.contains(&format!("{from}'s disc")), "{e}");
        }
    }
}
