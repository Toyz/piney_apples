//! The placement groups: tables `piney-data` keeps in hand-written types
//! (the area generator's words, the dungeons, the fields, the sound tables,
//! the towns' statics), read out of a volume's executable into those types
//! and written for the build by their `Store`, which writes what their
//! `Load` reads (`plans/build-data.md`, step 3). Each group is a function
//! of the volume giving its file's bytes.

pub mod area;
pub mod dungeon;
pub mod field;
pub mod sound;
pub mod statics;

use crate::context::Gen;
use crate::volume::{Region, Volume};

/// What makes a placement group's file for a volume: None where the
/// volume has no such table.
pub type Maker = fn(&Gen, Volume) -> Result<Option<Vec<u8>>, String>;

/// A placement group.
pub struct Placement {
    /// Its file's name, `<name>.bin`.
    pub name: &'static str,
    /// The piney-data type that reads and writes the file, as a path from
    /// piney-data's root.
    pub ty: &'static str,
    pub make: Maker,
}

/// The disc `v`, once its program's own `volumeNum` agrees.
fn numbered(v: Volume, volume_num: u32) -> Result<Volume, String> {
    if i64::from(volume_num) == i64::from(v.number()) {
        Ok(v)
    } else {
        Err(format!("{}: its volumeNum is {volume_num}, not {}", v.tag(), v.number()))
    }
}

/// The placement groups, by their file's name.
pub const GROUPS: &[Placement] = &[
    Placement {
        name: "area",
        ty: "crate::area::AreaTables",
        make: |cx, v| read(cx, v, |cx, v| area::bytes(cx, v).map(Some)),
    },
    Placement {
        name: "dungeon",
        ty: "crate::dungeon::TablesFile",
        make: |cx, v| read(cx, v, |cx, v| dungeon::bytes(cx, v).map(Some)),
    },
    Placement {
        name: "field",
        ty: "crate::field::TablesFile",
        make: |cx, v| read(cx, v, |cx, v| field::bytes(cx, v).map(Some)),
    },
    Placement { name: "setbl", ty: "crate::sound::Setbl", make: |cx, v| read(cx, v, sound::setbl) },
    Placement {
        name: "sound",
        ty: "crate::sound::Tables",
        make: |cx, v| read(cx, v, |cx, v| sound::bytes(cx, v).map(Some)),
    },
    Placement {
        name: "statics",
        ty: "crate::statics::Statics",
        make: |cx, v| read(cx, v, |cx, v| statics::bytes(cx, v).map(Some)),
    },
];

/// `make` for the volume once its programs are read ([`Gen::load`]), and
/// Infection's for the American volumes, whose names come from it.
fn read(cx: &Gen, v: Volume, make: Maker) -> Result<Option<Vec<u8>>, String> {
    if v.region() == Region::America {
        cx.load(Volume::Inf)?;
    }
    cx.load(v)?;
    make(cx, v)
}

/// A text a piney-data value holds, kept for the run: the types hold
/// `&'static` (the store keeps what it reads the same way), and a build
/// makes each volume's tables once.
pub fn keep(s: String) -> &'static str {
    s.leak()
}

/// Rows a piney-data value holds, kept as [`keep`] keeps a text.
pub fn keep_rows<T>(rows: Vec<T>) -> &'static [T] {
    rows.leak()
}

/// Bytes as text one char per byte (Latin-1), as the port compares the
/// executable's texts byte for byte.
pub fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| char::from(c)).collect()
}
