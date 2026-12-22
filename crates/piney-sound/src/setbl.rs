//! setbl.cpp's tables (gcmn.prg), what the animation notes' sounds read
//! (`ccSeSetParamSPC`, `ccSeSetParamEnemy`, `ccSeSetParamInu`): its .data
//! from `spc0SeData` to the end of `inuSeData` as `SE_NT` rows, padding and
//! the two pointer tables included, since a note's param past its array's
//! end reads on into them. Read from the build (`PINEY/TABLES/setbl.bin` as
//! `piney_data::sound::Setbl`, written by `piney-gen`'s
//! `placement::sound::setbl`, `plans/build-data.md`), one file per volume.

use piney_data::sound::{SeNt, Setbl};
use piney_data::store::Table;
use piney_data::volume::Volume;

/// Volume `v`'s tables, read once a run.
fn of(v: Volume) -> &'static Setbl {
    Setbl::of(v)
}

/// gcmn's address of the first row, `spc0SeData`.
pub fn base(v: Volume) -> u32 {
    of(v).base
}

/// The rows (code, note, velocity), padding and pointer tables included.
pub fn rows(v: Volume) -> &'static [SeNt] {
    of(v).rows
}

/// `spcSeTbl`: by `ccCharBaseParam.id`, the row of [`rows`] its table
/// starts at.
pub fn spc(v: Volume) -> &'static [Option<u16>] {
    of(v).spc
}

/// `enemySeTbl`: by the race's `seCategory`.
pub fn enemy(v: Volume) -> &'static [Option<u16>] {
    of(v).enemy
}

/// `inuSeData`.
pub fn inu(v: Volume) -> u16 {
    of(v).inu
}
