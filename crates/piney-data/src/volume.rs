//! Which volume a disc is. [`Volume::detect`] tells the four discs apart by
//! `DATA/GCMN.PRG`, which the port loads anyway: its size picks the volume
//! and its hash confirms it, so a patched overlay is not taken for a known
//! one. The port reads a disc's data files at run time, never its boot
//! executable; what it needs from that is generated per volume by the tools
//! (`plans/volumes.md`).

use std::fmt;

/// One of the four .hack discs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Volume {
    /// .hack//Infection, `SLUS_202.67`.
    #[default]
    Inf,
    /// .hack//Mutation, `SLUS_205.62`.
    Mut,
    /// .hack//Outbreak, `SLUS_205.63`.
    Out,
    /// .hack//Quarantine, `SLUS_205.64`.
    Qua,
}

/// `DATA/GCMN.PRG`'s path on every disc.
pub const GCMN_PATH: &str = "DATA/GCMN.PRG";

/// What the port knows of a volume without its disc.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeInfo {
    /// The game's title: `.hack//Infection`, ...
    pub title: &'static str,
    /// The title without the series': `Infection`, ...
    pub name: &'static str,
    /// The boot executable, for the tools and the tests' checks; the port
    /// never opens it.
    pub executable: &'static str,
    /// Its folder under `work/`, and the tools' name for it.
    pub dir: &'static str,
    /// The worklog's and the tools' tag: `INF`, `MUT`, `OUT`, `QUA`.
    pub tag: &'static str,
    /// `GCMN.PRG`'s length and its FNV-1a 64-bit hash.
    pub gcmn: (usize, u64),
    /// `charTbl`'s rows, the characters: 18, and from Mutation on 21 (the
    /// last three kept in the save's extension).
    pub characters: usize,
}

static INFO: PerVolume<VolumeInfo> = PerVolume::new([
    VolumeInfo {
        title: ".hack//Infection",
        name: "Infection",
        executable: "SLUS_202.67",
        dir: "infection",
        tag: "INF",
        gcmn: (3_121_280, 0x9349_383e_707e_0cad),
        characters: 18,
    },
    VolumeInfo {
        title: ".hack//Mutation",
        name: "Mutation",
        executable: "SLUS_205.62",
        dir: "mutation",
        tag: "MUT",
        gcmn: (3_322_624, 0x5fb2_3ba6_c872_3733),
        characters: 21,
    },
    VolumeInfo {
        title: ".hack//Outbreak",
        name: "Outbreak",
        executable: "SLUS_205.63",
        dir: "outbreak",
        tag: "OUT",
        gcmn: (3_335_680, 0xe10a_f1cf_b577_2638),
        characters: 21,
    },
    VolumeInfo {
        title: ".hack//Quarantine",
        name: "Quarantine",
        executable: "SLUS_205.64",
        dir: "quarantine",
        tag: "QUA",
        gcmn: (3_377_280, 0x97a3_9d71_5e01_020f),
        characters: 21,
    },
]);

impl Volume {
    pub const ALL: [Volume; 4] = [Volume::Inf, Volume::Mut, Volume::Out, Volume::Qua];

    /// The volume whose `GCMN.PRG` these bytes are.
    pub fn detect(gcmn: &[u8]) -> Result<Volume, Unknown> {
        let (v, info) = INFO.iter().find(|(_, i)| i.gcmn.0 == gcmn.len()).ok_or(Unknown::Size(gcmn.len()))?;
        let h = fnv1a64(gcmn);
        if h == info.gcmn.1 { Ok(v) } else { Err(Unknown::Hash(v, h)) }
    }

    /// What the port knows of it ([`VolumeInfo`]).
    pub fn info(self) -> &'static VolumeInfo {
        &INFO[self]
    }

    /// From Mutation on: the engine the last three volumes share.
    pub fn later(self) -> bool {
        self >= Volume::Mut
    }

    /// `charTbl`'s rows ([`VolumeInfo::characters`]).
    pub fn characters(self) -> usize {
        self.info().characters
    }

    /// Its place in [`Volume::ALL`] (0-3), as files and scene names count.
    pub fn index(self) -> usize {
        self as usize
    }

    /// The volume's number, as the game's `volumeNum` holds it (1-4).
    pub fn number(self) -> i32 {
        self as i32 + 1
    }

    /// The volume `volumeNum` names (1-4).
    pub fn from_number(n: i32) -> Option<Volume> {
        Volume::ALL.get(usize::try_from(n - 1).ok()?).copied()
    }

    /// The game's title.
    pub fn title(self) -> &'static str {
        self.info().title
    }

    /// The game's name without the series': `Infection`, `Mutation`, ...
    pub fn name(self) -> &'static str {
        self.info().name
    }

    /// The boot executable's name ([`VolumeInfo::executable`]).
    pub fn executable(self) -> &'static str {
        self.info().executable
    }

    /// Its folder under `work/` ([`VolumeInfo::dir`]).
    pub fn dir(self) -> &'static str {
        self.info().dir
    }

    /// Its tag ([`VolumeInfo::tag`]).
    pub fn tag(self) -> &'static str {
        self.info().tag
    }

    /// The volume a tag names: `INF`, `MUT`, `OUT` or `QUA`.
    pub fn from_tag(tag: &str) -> Option<Volume> {
        Volume::ALL.into_iter().find(|v| v.tag() == tag)
    }
}

/// One value for each volume, indexed by [`Volume`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct PerVolume<T>([T; 4]);

impl<T> PerVolume<T> {
    /// Infection's, Mutation's, Outbreak's and Quarantine's, in that order.
    pub const fn new(each: [T; 4]) -> Self {
        PerVolume(each)
    }

    /// Each volume's from `f`.
    pub fn from_fn(f: impl FnMut(Volume) -> T) -> Self {
        PerVolume(Volume::ALL.map(f))
    }

    /// Each volume with its value, in order.
    pub fn iter(&self) -> impl Iterator<Item = (Volume, &T)> {
        Volume::ALL.into_iter().zip(&self.0)
    }

    /// Each volume's value, in order.
    pub fn values(&self) -> impl Iterator<Item = &T> {
        self.0.iter()
    }
}

impl<T> std::ops::Index<Volume> for PerVolume<T> {
    type Output = T;
    fn index(&self, v: Volume) -> &T {
        &self.0[v as usize]
    }
}

impl<T> std::ops::IndexMut<Volume> for PerVolume<T> {
    fn index_mut(&mut self, v: Volume) -> &mut T {
        &mut self.0[v as usize]
    }
}

impl fmt::Display for Volume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.title())
    }
}

/// Why a disc is none of the four.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// No volume's `GCMN.PRG` has this length.
    Size(usize),
    /// The length is this volume's but the bytes are not (the hash found).
    Hash(Volume, u64),
}

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let known = "the port knows .hack//Infection, Mutation, Outbreak and Quarantine (NTSC-U)";
        match self {
            Unknown::Size(n) => write!(f, "{GCMN_PATH} is {n} bytes, no known disc's; {known}"),
            Unknown::Hash(v, h) => {
                write!(f, "{GCMN_PATH} has {v}'s length but not its bytes (hash {h:#018x}); {known}")
            }
        }
    }
}

impl std::error::Error for Unknown {}

/// The volume of the disc in `iso`, from its `GCMN.PRG`
/// ([`crate::iso::Iso::volume`]).
pub fn of_disc(iso: &mut crate::iso::Iso) -> crate::Result<Volume> {
    iso.volume()
}

/// FNV-1a, 64 bits.
pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fnv_known_values() {
        assert_eq!(fnv1a64(b""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv1a64(b"a"), 0xaf63_dc4c_8601_ec8c);
    }

    #[test]
    fn a_wrong_size_or_hash_is_refused() {
        assert_eq!(Volume::detect(&[0; 16]), Err(Unknown::Size(16)));
        let fake = vec![0u8; 3_121_280];
        assert!(matches!(Volume::detect(&fake), Err(Unknown::Hash(Volume::Inf, _))));
    }

    /// Each disc present under `work/` is its own volume.
    #[test]
    fn the_four_discs() {
        let work = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../work");
        for v in Volume::ALL {
            let dir = v.dir();
            let path = work.join(dir).join(format!("{dir}.iso"));
            if !path.exists() {
                continue;
            }
            let mut iso = crate::iso::Iso::open(&path).unwrap();
            assert_eq!(of_disc(&mut iso).unwrap(), v);
        }
    }

    /// Each volume's generated tables are its own: its `volumeNum`, and
    /// what changed from Infection where it changed.
    #[test]
    fn each_volume_has_its_tables() {
        use crate::store::Table;
        use crate::{area::AreaTables, dungeon, field, statics};
        if !Volume::ALL.into_iter().all(crate::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        let (inf_models, inf_objs, inf_sets) = statics::of(Volume::Inf);
        for v in Volume::ALL {
            assert_eq!(AreaTables::of(v).volume, v.number());
            let d = dungeon::tables_of(v);
            assert_eq!(d.volume as i32, v.number());
            // From Mutation on, area 125's dungeon has 15 floors.
            assert_eq!(d.edit_floors_by_event.iter().any(|&(e, f)| e == 125 && f == 15), v != Volume::Inf);
            // The towns' and event areas' pieces are the same on every disc;
            // only where they sit in memory moves. From Mutation on the code
            // carries town06 (`RT_MODELTABLE06`, `ROOTTOWN06`) too, which
            // only Quarantine's gate reaches.
            let (models, objs, sets) = statics::of(v);
            let town06 = |name: &str| name.contains("06");
            assert_eq!(models.iter().any(|m| m.name == "RT_MODELTABLE06"), v != Volume::Inf, "{v}");
            let models: Vec<_> =
                models.iter().filter(|m| !town06(m.name) || inf_models.iter().any(|b| b.name == m.name)).collect();
            assert_eq!(models.len(), inf_models.len(), "{v}");
            for (a, b) in models.iter().zip(inf_models) {
                assert_eq!((a.name, a.scenes, a.rows), (b.name, b.scenes, b.rows), "{v} {}", a.name);
            }
            assert_eq!(objs.len(), inf_objs.len());
            let sets: Vec<_> = sets.iter().filter(|s| !town06(&format!("{s:?}")) || inf_sets.contains(s)).collect();
            assert_eq!(sets, inf_sets.iter().collect::<Vec<_>>(), "{v}");
            // The fields' tables are Infection's, but for Outbreak's and
            // Quarantine's square root.
            let f = field::tables_of(v);
            assert_eq!(f.volume as i32, v.number());
            let fpu = matches!(v, Volume::Out | Volume::Qua);
            assert_eq!(f.sqrt, if fpu { field::Sqrt::Fpu } else { field::Sqrt::Newlib });
            let same = |t: &field::Tables| {
                format!("{t:?}").replacen(&format!("volume: {}", t.volume), "", 1).replace("sqrt: Fpu", "sqrt: Newlib")
            };
            assert_eq!(same(f), same(field::tables_of(Volume::Inf)), "{v}");
        }
    }

    #[test]
    fn numbers_and_names() {
        assert_eq!(Volume::ALL.map(Volume::number), [1, 2, 3, 4]);
        assert_eq!(Volume::Qua.executable(), "SLUS_205.64");
    }
}
