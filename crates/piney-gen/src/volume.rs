//! The four discs' executables (extracted under `work/`) and a volume's
//! program with an overlay loaded, which a layout reads through.

use std::path::PathBuf;
use std::rc::Rc;

use crate::context::Gen;
use crate::program::Program;

pub use piney_data::volume::{Game, PerVolume, Region, Revision, Volume};

/// The volumes the generator reads: the ones the port plays, and the
/// Japanese ones whose tables are found.
pub const READ: [Volume; 8] =
    [Volume::Inf, Volume::Mut, Volume::Out, Volume::Qua, Volume::InfJp, Volume::MutJp, Volume::OutJp, Volume::QuaJp];

/// Whether the volume's own program names its functions and tables and
/// declares its types: American Infection's does and the first three
/// Japanese ones'. The others were stripped.
pub fn named(v: Volume) -> bool {
    v.donor().is_none()
}

/// The volume a stripped one's names are carried from: the nearest program
/// that has its own. Japan's Vol. 4 was built after its Vol. 3, America's
/// three after Infection.
pub fn donor(v: Volume) -> Volume {
    v.donor().unwrap_or(Volume::Inf)
}

/// The repository's root (this crate is `crates/piney-gen`).
pub fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().expect("the repository")
}

/// The tools' and checks' copy of a volume's built tables
/// (`piney_data::store::work_tables`).
pub fn work_tables(v: Volume) -> PathBuf {
    root().join("work").join("data").join(v.dir()).join("TABLES")
}

pub fn elf_path(v: Volume) -> PathBuf {
    root().join("work").join(v.dir()).join("disc").join(v.executable())
}

/// Whether `work/` has the volume's disc, and the one its names come from.
pub fn is_there(v: Volume) -> bool {
    [v, donor(v)].into_iter().all(|v| elf_path(v).is_file())
}

/// A volume's executable with an overlay (or none) loaded, and the run it
/// was read for.
#[derive(Clone)]
pub struct Ctx<'g> {
    pub cx: &'g Gen,
    pub volume: Volume,
    pub overlay: Option<&'static str>,
    pub p: Rc<Program>,
}

impl Gen {
    /// The volume's executable with `overlay` loaded, read once a run.
    pub fn open(&self, volume: Volume, overlay: Option<&'static str>) -> Result<Ctx<'_>, String> {
        let p = self
            .programs
            .try_get((volume, overlay), || {
                let exe = volume.executable();
                let elf = crate::elf::Elf::parse(self.read(volume, exe)?, exe)?;
                Program::from_parts(elf, || self.syms(volume), |path| self.read(volume, path), overlay).map(Rc::new)
            })
            .map_err(|e| format!("{}: {e}", volume.tag()))?;
        Ok(Ctx { cx: self, volume, overlay, p })
    }

    /// Every program of the volume read ([`Gen::open`]): the generator's
    /// entry points call it first, so that [`Gen::ctx`] has nothing left to
    /// fail on.
    pub fn load(&self, volume: Volume) -> Result<(), String> {
        crate::xfer::SECTIONS.into_iter().try_for_each(|ov| self.open(volume, ov).map(drop))
    }

    /// [`Gen::open`] for a volume [`Gen::load`] has read.
    pub fn ctx(&self, volume: Volume, overlay: Option<&'static str>) -> Ctx<'_> {
        self.open(volume, overlay).unwrap_or_else(|e| panic!("{e} (an entry point reads the volume first: Gen::load)"))
    }

    /// Drop the volume's programs read so far (their names changed).
    pub fn forget_programs(&self, volume: Volume) {
        self.programs.forget(|k| k.0 == volume);
    }
}
