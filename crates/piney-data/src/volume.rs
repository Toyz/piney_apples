//! Which disc a disc is: a game (Infection to Quarantine) of a region
//! (America or Japan). [`Volume::identify`] tells the eight apart by
//! `DATA/GCMN.PRG`, which the port loads anyway: its size picks the disc and
//! its hash confirms it, so a patched overlay is not taken for a known one.
//! The port reads a disc's data files at run time, never its boot
//! executable; what it needs from that is generated per volume by the tools
//! (`plans/volumes.md`).
//!
//! Code that differs between the discs asks one of two things: whose story
//! it is ([`Volume::game`]), or how new the program is
//! ([`Volume::revision`]). The two orders are not one: American Infection's
//! program is newer than Japanese Mutation's.

use std::fmt;

use crate::store::{Load, Reader, Store};

/// One of the eight .hack discs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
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
    /// .hack//Kansen Kakudai, the Japanese Infection, `SLPS_251.21`.
    InfJp,
    /// .hack//Akusei Hen'i, the Japanese Mutation, `SLPS_251.43`.
    MutJp,
    /// .hack//Shinshoku Osen, the Japanese Outbreak, `SLPS_251.58`.
    OutJp,
    /// .hack//Zettai Houi, the Japanese Quarantine, `SLPS_252.02`.
    QuaJp,
}

/// Which of the four games a disc is, in the story's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Game {
    Infection,
    Mutation,
    Outbreak,
    Quarantine,
}

/// Where a disc was sold. Every disc of one build is of one region.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    America,
    Japan,
}

impl Region {
    pub const ALL: [Region; 2] = [Region::America, Region::Japan];

    /// Its discs the port plays ([`Volume::PLAYED`]).
    pub fn played(self) -> impl DoubleEndedIterator<Item = Volume> + Clone {
        self.volumes().into_iter().filter(|v| v.played())
    }

    /// The value of this region, where the two differ only in one.
    pub fn pick<T>(self, america: T, japan: T) -> T {
        match self {
            Region::America => america,
            Region::Japan => japan,
        }
    }
}

/// How new a disc's program is, oldest first. The Japanese programs follow
/// one another and the American ones come after the fourth, but for American
/// Infection, a branch taken before the third was finished. So a rule
/// American Mutation has and American Infection has not may begin at
/// [`Revision::OutJp`], [`Revision::QuaJp`] or [`Revision::Mut`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Revision {
    InfJp,
    MutJp,
    Inf,
    OutJp,
    QuaJp,
    Mut,
    Out,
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
    /// The worklog's and the tools' tag: `INF`, `MUT`, `OUT`, `QUA`, and
    /// with a `J` for the Japanese discs.
    pub tag: &'static str,
    /// `GCMN.PRG`'s length and its FNV-1a 64-bit hash.
    pub gcmn: (usize, u64),
    /// `charTbl`'s rows, the characters: 18, and from Japanese Quarantine
    /// on 21 (the last three kept in the save's extension).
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
    VolumeInfo {
        title: ".hack//Kansen Kakudai",
        name: "Kansen Kakudai",
        executable: "SLPS_251.21",
        dir: "infection-jp",
        tag: "INFJ",
        gcmn: (2_678_144, 0xbc2a_7bb4_a310_03f2),
        characters: 18,
    },
    VolumeInfo {
        title: ".hack//Akusei Hen'i",
        name: "Akusei Hen'i",
        executable: "SLPS_251.43",
        dir: "mutation-jp",
        tag: "MUTJ",
        gcmn: (2_857_344, 0x55ab_09a3_163c_4d73),
        characters: 18,
    },
    VolumeInfo {
        title: ".hack//Shinshoku Osen",
        name: "Shinshoku Osen",
        executable: "SLPS_251.58",
        dir: "outbreak-jp",
        tag: "OUTJ",
        gcmn: (3_213_184, 0x2307_c9a4_77fb_1714),
        characters: 18,
    },
    VolumeInfo {
        title: ".hack//Zettai Houi",
        name: "Zettai Houi",
        executable: "SLPS_252.02",
        dir: "quarantine-jp",
        tag: "QUAJ",
        gcmn: (3_315_584, 0x90f5_3d67_f334_4f48),
        characters: 21,
    },
]);

/// The particle textures Japan's Vol. 1 has not got yet.
const LATER_TEXTURES: std::ops::Range<i32> = 59..67;

impl Volume {
    pub const ALL: [Volume; 8] = [
        Volume::Inf,
        Volume::Mut,
        Volume::Out,
        Volume::Qua,
        Volume::InfJp,
        Volume::MutJp,
        Volume::OutJp,
        Volume::QuaJp,
    ];

    /// The discs the port plays: all it knows. A disc of a region to come is
    /// known first, and joins here when its story is played through.
    pub const PLAYED: [Volume; 8] = Volume::ALL;

    /// America's four, whose numbers and names the port's code uses.
    pub const AMERICAN: [Volume; 4] = Region::America.volumes();

    /// The disc whose `GCMN.PRG` these bytes are, played or not.
    pub fn identify(gcmn: &[u8]) -> Result<Volume, Unknown> {
        let (v, info) = INFO.iter().find(|(_, i)| i.gcmn.0 == gcmn.len()).ok_or(Unknown::Size(gcmn.len()))?;
        let h = fnv1a64(gcmn);
        if h == info.gcmn.1 { Ok(v) } else { Err(Unknown::Hash(v, h)) }
    }

    /// The disc whose `GCMN.PRG` these bytes are, if the port plays it.
    pub fn detect(gcmn: &[u8]) -> Result<Volume, Unknown> {
        let v = Volume::identify(gcmn)?;
        if v.taken() { Ok(v) } else { Err(Unknown::NotPlayed(v)) }
    }

    /// Whether it is one of [`Volume::PLAYED`].
    pub fn played(self) -> bool {
        Volume::PLAYED.contains(&self)
    }

    /// Whether a build takes a disc of it: one the port plays, or any for
    /// work on the rest, with `PINEY_UNFINISHED` set. A release never looks.
    pub fn taken(self) -> bool {
        self.played() || cfg!(debug_assertions) && std::env::var_os("PINEY_UNFINISHED").is_some()
    }

    /// What the port knows of it ([`VolumeInfo`]).
    pub fn info(self) -> &'static VolumeInfo {
        &INFO[self]
    }

    /// Which game it is: its story, its save, its towns.
    pub const fn game(self) -> Game {
        match self {
            Volume::Inf | Volume::InfJp => Game::Infection,
            Volume::Mut | Volume::MutJp => Game::Mutation,
            Volume::Out | Volume::OutJp => Game::Outbreak,
            Volume::Qua | Volume::QuaJp => Game::Quarantine,
        }
    }

    /// Where it was sold.
    pub const fn region(self) -> Region {
        match self {
            Volume::Inf | Volume::Mut | Volume::Out | Volume::Qua => Region::America,
            Volume::InfJp | Volume::MutJp | Volume::OutJp | Volume::QuaJp => Region::Japan,
        }
    }

    /// How new its program is: which rules it runs.
    pub const fn revision(self) -> Revision {
        match self {
            Volume::InfJp => Revision::InfJp,
            Volume::MutJp => Revision::MutJp,
            Volume::Inf => Revision::Inf,
            Volume::OutJp => Revision::OutJp,
            Volume::QuaJp => Revision::QuaJp,
            Volume::Mut => Revision::Mut,
            Volume::Out => Revision::Out,
            Volume::Qua => Revision::Qua,
        }
    }

    /// The volume whose disc must be beside this one's while its data is
    /// made: the nearest program that kept its names and types, when its own
    /// was stripped. Every other volume is read by itself.
    pub const fn donor(self) -> Option<Volume> {
        match self {
            Volume::Inf | Volume::InfJp | Volume::MutJp | Volume::OutJp => None,
            Volume::Mut | Volume::Out | Volume::Qua => Some(Volume::Inf),
            Volume::QuaJp => Some(Volume::OutJp),
        }
    }

    /// The engine American Mutation, Outbreak and Quarantine share, begun
    /// with Japanese Quarantine. Japanese Outbreak already has part of it.
    pub fn later(self) -> bool {
        self.revision() >= Revision::QuaJp
    }

    /// A program made after America's Infection: Japan's Vol. 3 on. What
    /// American Mutation added there and the third Japanese one has already.
    pub fn after_inf(self) -> bool {
        self.revision() > Revision::Inf
    }

    /// America's Mutation on, the programs made after Japan's four: what
    /// Japan's Vol. 4 still has as its Vol. 3 did.
    pub fn after_japan(self) -> bool {
        self.revision() >= Revision::Mut
    }

    /// Japanese Infection, the oldest program of the eight: much of what
    /// America's Infection rewrote is in its first form there alone.
    pub fn first(self) -> bool {
        self.revision() == Revision::InfJp
    }

    /// Japan's first two volumes, the programs older than America's
    /// Infection: where that one changed a rule, both have the older one.
    pub fn early(self) -> bool {
        self.revision() < Revision::Inf
    }

    /// The Root Towns on the disc, by `game.town`: Quarantine alone has the
    /// sixth, Lia Fail (`town06`).
    pub fn root_towns(self) -> i32 {
        if self.game() == Game::Quarantine { 6 } else { 5 }
    }

    /// Sold in Japan: how its texts are put together and its pages laid out.
    pub fn japan(self) -> bool {
        self.region() == Region::Japan
    }

    /// The disc of the same region with this game.
    pub const fn sibling(self, game: Game) -> Volume {
        self.region().volume(game)
    }

    /// `charTbl`'s rows ([`VolumeInfo::characters`]).
    pub fn characters(self) -> usize {
        self.info().characters
    }

    /// The game's number, as `volumeNum` holds it (1-4).
    pub const fn number(self) -> i32 {
        self.game().number()
    }

    /// The number the port's own files and command lines name a disc by:
    /// `volumeNum` for the American discs (1-4), 5-8 for the Japanese.
    pub const fn id(self) -> u32 {
        self as u32 + 1
    }

    /// The disc of an [`Volume::id`].
    pub fn from_id(id: u32) -> Option<Volume> {
        Volume::ALL.into_iter().find(|v| v.id() == id)
    }

    /// The disc of a [`Volume::dir`].
    pub fn from_dir(dir: &str) -> Option<Volume> {
        Volume::ALL.into_iter().find(|v| v.dir() == dir)
    }

    /// America's number of the particle texture (a `particleCcsAnmTbl` row)
    /// this disc's own code and tables call `own`: the numbers the port uses.
    /// Japan's Vol. 1 lacks 59 to 66, so every later one is lower there.
    pub fn texture_named(self, own: i32) -> i32 {
        if self.first() && own >= LATER_TEXTURES.start { own + LATER_TEXTURES.len() as i32 } else { own }
    }

    /// This disc's own row of the texture America calls `n`.
    pub fn own_texture(self, n: i32) -> i32 {
        if self.first() && n >= LATER_TEXTURES.end { n - LATER_TEXTURES.len() as i32 } else { n }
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

    /// The disc a command line names: its [`Volume::id`], its tag or its
    /// folder, in any case.
    pub fn named(name: &str) -> Option<Volume> {
        let is = |v: &Volume| v.tag().eq_ignore_ascii_case(name) || v.dir().eq_ignore_ascii_case(name);
        name.parse().ok().and_then(Volume::from_id).or_else(|| Volume::ALL.into_iter().find(is))
    }

    /// The volume a tag names ([`VolumeInfo::tag`]).
    pub fn from_tag(tag: &str) -> Option<Volume> {
        Volume::ALL.into_iter().find(|v| v.tag() == tag)
    }
}

impl Game {
    pub const ALL: [Game; 4] = [Game::Infection, Game::Mutation, Game::Outbreak, Game::Quarantine];

    /// Its number, as `volumeNum` holds it (1-4).
    pub const fn number(self) -> i32 {
        self as i32 + 1
    }

    /// The game `volumeNum` names (1-4).
    pub fn from_number(n: i32) -> Option<Game> {
        Game::ALL.get(usize::try_from(n - 1).ok()?).copied()
    }

    /// The game before it, whose saves it carries on.
    pub fn previous(self) -> Option<Game> {
        Game::from_number(self.number() - 1)
    }
}

impl Region {
    /// This region's disc of a game.
    pub const fn volume(self, game: Game) -> Volume {
        self.volumes()[game as usize]
    }

    /// Its four discs, in the games' order.
    pub const fn volumes(self) -> [Volume; 4] {
        match self {
            Region::America => [Volume::Inf, Volume::Mut, Volume::Out, Volume::Qua],
            Region::Japan => [Volume::InfJp, Volume::MutJp, Volume::OutJp, Volume::QuaJp],
        }
    }
}

impl fmt::Display for Region {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Region::America => "North American",
            Region::Japan => "Japanese",
        })
    }
}

/// As its [`Volume::id`]: what the tables' files have held from the first,
/// `volumeNum`.
impl Load for Volume {
    fn load(r: &mut Reader) -> crate::Result<Self> {
        let id = r.plain::<u32>()?;
        Volume::from_id(id).ok_or_else(|| crate::Error::Format(format!("no disc has the number {id}")))
    }
}

impl Store for Volume {
    fn store(&self, out: &mut Vec<u8>) {
        self.id().store(out);
    }
}

/// One value for each disc, indexed by [`Volume`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct PerVolume<T>([T; 8]);

impl<T> PerVolume<T> {
    /// Each disc's, in [`Volume::ALL`]'s order.
    pub const fn new(each: [T; 8]) -> Self {
        PerVolume(each)
    }

    /// Each disc's from `f`.
    pub fn from_fn(f: impl FnMut(Volume) -> T) -> Self {
        PerVolume(Volume::ALL.map(f))
    }

    /// Each disc with its value, in order.
    pub fn iter(&self) -> impl Iterator<Item = (Volume, &T)> {
        Volume::ALL.into_iter().zip(&self.0)
    }

    /// Each disc's value, in order.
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

/// One value for each game, the same in every region.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PerGame<T>([T; 4]);

impl<T> PerGame<T> {
    /// Infection's, Mutation's, Outbreak's and Quarantine's, in that order.
    pub const fn new(each: [T; 4]) -> Self {
        PerGame(each)
    }
}

impl<T> std::ops::Index<Volume> for PerGame<T> {
    type Output = T;
    fn index(&self, v: Volume) -> &T {
        &self.0[v.game() as usize]
    }
}

impl fmt::Display for Volume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.title())
    }
}

/// Why a disc is none the port plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// No volume's `GCMN.PRG` has this length.
    Size(usize),
    /// The length is this volume's but the bytes are not (the hash found).
    Hash(Volume, u64),
    /// It is this disc, which the port does not play yet.
    NotPlayed(Volume),
}

impl fmt::Display for Unknown {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let known = "the port knows .hack//Infection, Mutation, Outbreak and Quarantine (NTSC-U)";
        match self {
            Unknown::Size(n) => write!(f, "{GCMN_PATH} is {n} bytes, no known disc's; {known}"),
            Unknown::Hash(v, h) => {
                write!(f, "{GCMN_PATH} has {v}'s length but not its bytes (hash {h:#018x}); {known}")
            }
            Unknown::NotPlayed(v) => write!(f, "{v} ({}) is not supported yet; {known}", v.executable()),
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

    /// The order the programs were made in is not the games' order.
    #[test]
    fn a_game_and_a_revision() {
        assert_eq!(Volume::InfJp.game(), Game::Infection);
        assert_eq!(Volume::MutJp.sibling(Game::Infection), Volume::InfJp);
        assert!(Volume::MutJp.revision() < Volume::Inf.revision());
        assert_eq!(Volume::ALL.map(Volume::later), [false, true, true, true, false, false, false, true]);
        for v in Volume::ALL {
            assert_eq!(v.region().volume(v.game()), v);
            assert_eq!(Volume::from_id(v.id()), Some(v));
        }
        assert_eq!(Game::Infection.previous(), None);
    }

    /// The Japanese discs, where they are, are known by their own data.
    #[test]
    fn the_japanese_discs_are_known() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../originals/jp");
        let Ok(images) = std::fs::read_dir(&dir) else {
            eprintln!("skipped: no {}", dir.display());
            return;
        };
        for path in images.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "iso")) {
            let mut iso = crate::iso::Iso::open(&path).unwrap();
            let gcmn = iso.read_path(GCMN_PATH).unwrap();
            let v = Volume::identify(&gcmn).unwrap();
            assert_eq!(v.region(), Region::Japan);
            assert!(iso.read_path(v.executable()).is_ok(), "{v}: {}", path.display());
            assert_eq!(Volume::detect(&gcmn), Ok(v));
        }
    }

    /// Each disc present under `work/` is its own volume.
    #[test]
    fn the_four_discs() {
        let work = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../work");
        for v in Volume::PLAYED {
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
        if !Volume::AMERICAN.into_iter().all(crate::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        let (inf_models, inf_objs, inf_sets) = statics::of(Volume::Inf);
        for v in Volume::AMERICAN {
            assert_eq!(AreaTables::of(v).volume, v);
            let d = dungeon::tables_of(v);
            assert_eq!(d.volume, v);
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
            // The fields' tables are Infection's, but for the crisis's fog
            // from Mutation on and Outbreak's and Quarantine's square root.
            let f = field::tables_of(v);
            assert_eq!(f.volume, v);
            let fpu = matches!(v, Volume::Out | Volume::Qua);
            assert_eq!(f.sqrt, if fpu { field::Sqrt::Fpu } else { field::Sqrt::Newlib });
            let later = v != Volume::Inf;
            let fogs = if later { [4, 4, 4, 4, 0, 6, 6, 8, 8, 8, 8] } else { [0; 11] };
            assert_eq!(f.backgrounds.rows3.map(<[_]>::len), fogs);
            let same = |t: &field::Tables| {
                let mut t = t.clone();
                t.backgrounds.rows3 = Default::default();
                format!("{t:?}")
                    .replacen(&format!("volume: {:?}", t.volume), "", 1)
                    .replace("sqrt: Fpu", "sqrt: Newlib")
            };
            assert_eq!(same(f), same(field::tables_of(Volume::Inf)), "{v}");
        }
    }

    #[test]
    fn numbers_and_names() {
        assert_eq!(Volume::ALL.map(Volume::number), [1, 2, 3, 4, 1, 2, 3, 4]);
        assert_eq!(Volume::Qua.executable(), "SLUS_205.64");
    }
}
