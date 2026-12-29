//! The volumes as the launcher shows them: which disc image the player gave
//! for each (the disc list, `discs.txt` in the data folder), what the
//! builds in the data folder hold (one a region) and their stamps, and from
//! these each card's [`State`]. At start every remembered disc is checked
//! again by its own data; a stale stamp asks for that region's build to be
//! made again from them ([`Library::auto_rebuild`]).

use std::path::{Path, PathBuf};

use piney_build::disc::{self, DiscId, Verdict};
use piney_build::stamp::Stamp;
use piney_data::home::Places;
use piney_data::pack;
use piney_data::volume::{PerVolume, Region, Volume};

/// A remembered disc image, checked again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remembered {
    pub path: PathBuf,
    pub check: Check,
}

/// What a remembered image is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Check {
    /// There, and still this volume's disc.
    Found(DiscId),
    /// Not there any more.
    Moved,
    /// There, but no longer this volume's disc (its verdict's message).
    Changed(String),
}

/// A card's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// No disc given.
    NoDisc,
    /// The disc given is not where it was; the player points at it again.
    Moved(PathBuf),
    /// A volume whose data needs this other one's disc too
    /// ([`Volume::donor`]).
    Wants(Volume),
    /// A disc given and not built yet.
    ReadyToBuild,
    /// Built, but by another version of the port, or from another disc.
    NeedsRebuild(Why),
    /// Built and current: Play.
    Ready,
}

/// Why a build is made again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    /// Built by another version of the port (another stamp, or none).
    OtherVersion,
    /// The disc given is not the one it was built from.
    OtherDisc,
}

/// What the launcher does about the build at start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AutoRebuild {
    /// Nothing to do.
    Nothing,
    /// Make the build again from these images.
    Start(Vec<PathBuf>),
    /// Stale, but these volumes' discs moved: the player points at them.
    Waiting(Vec<Volume>),
}

/// A card's state from what is known of its volume.
/// `wanted`: the volume whose disc its data needs beside it, when that is
/// not there.
pub fn state(
    v: Volume,
    disc: Option<&Remembered>,
    built: bool,
    stamp: Option<&Stamp>,
    wanted: Option<Volume>,
) -> State {
    let found = disc.and_then(|d| match &d.check {
        Check::Found(id) => Some(id),
        _ => None,
    });
    if built {
        let made_from = stamp.filter(|s| s.is_current(v)).and_then(|s| s.disc(v));
        return match (made_from, found) {
            (None, _) => State::NeedsRebuild(Why::OtherVersion),
            (Some(was), Some(now)) if was != now => State::NeedsRebuild(Why::OtherDisc),
            _ => State::Ready,
        };
    }
    match (disc, found) {
        (None, _) => State::NoDisc,
        (Some(_), Some(_)) => wanted.map_or(State::ReadyToBuild, State::Wants),
        (Some(d), None) => State::Moved(d.path.clone()),
    }
}

/// The disc list's file: `<volume number> <path>` a line, of the discs the
/// port plays.
fn parse_list(text: &str) -> Vec<(Volume, PathBuf)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| {
            let (n, path) = l.split_once(' ')?;
            let volume = Volume::from_id(n.parse().ok()?).filter(|v| v.played())?;
            Some((volume, PathBuf::from(path.trim())))
        })
        .collect()
}

fn list_text(discs: &PerVolume<Option<Remembered>>) -> String {
    let mut t = String::from("# The disc images piney-apples was given: volume, then path.\n");
    for (v, d) in discs.iter() {
        if let Some(d) = d {
            t.push_str(&format!("{} {}\n", v.id(), d.path.display()));
        }
    }
    t
}

/// What adding an image did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Added {
    /// The verdict's message, for the player.
    pub message: String,
    /// The volume it now stands for, when it is one.
    pub volume: Option<Volume>,
}

pub struct Library {
    places: Places,
    discs: PerVolume<Option<Remembered>>,
    built: PerVolume<bool>,
    /// Each region's build's, in [`Region::ALL`]'s order.
    stamps: [Option<Stamp>; 2],
}

impl Library {
    /// The library in the data folder, every remembered image checked
    /// again by its own data.
    pub fn load(places: Places) -> Library {
        let mut discs: PerVolume<Option<Remembered>> = Default::default();
        let text = std::fs::read_to_string(places.discs()).unwrap_or_default();
        for (v, path) in parse_list(&text) {
            let check = recheck(v, &path);
            discs[v] = Some(Remembered { path, check });
        }
        let mut lib = Library { places, discs, built: PerVolume::default(), stamps: [None, None] };
        lib.reload_build();
        lib
    }

    /// The builds' volumes and stamps read again (after a build). Their discs
    /// become their volumes' tables (`store::use_disc`): the save import
    /// names the save directories by them, which without would be read
    /// from the tools' `work/` a player never has (worklog 637).
    pub fn reload_build(&mut self) {
        self.built = PerVolume::default();
        for (v, disc) in Region::ALL.into_iter().flat_map(|r| pack::volumes_in(&self.places.build(r))) {
            self.built[v] = true;
            // A volume whose tables this run has read from another build
            // keeps them: `Codex::open` says so when a page asks.
            let _ = piney_data::store::use_disc(v, disc);
        }
        self.stamps = Region::ALL.map(|r| Stamp::read(&self.places.build(r)));
    }

    /// The stamp of the build `v` is in.
    fn stamp(&self, v: Volume) -> Option<&Stamp> {
        self.stamps[v.region() as usize].as_ref()
    }

    /// The regions the player has a disc or a build of.
    pub fn regions(&self) -> Vec<Region> {
        let has = |v: Volume| self.discs[v].is_some() || self.built[v];
        Region::ALL.into_iter().filter(|r| r.played().any(has)).collect()
    }

    pub fn disc(&self, v: Volume) -> Option<&Remembered> {
        self.discs[v].as_ref()
    }

    pub fn is_built(&self, v: Volume) -> bool {
        self.built[v]
    }

    /// Volume `v`'s card.
    pub fn state(&self, v: Volume) -> State {
        let there =
            |d: Volume| self.built[d] || matches!(self.discs[d], Some(Remembered { check: Check::Found(_), .. }));
        let wanted = v.donor().filter(|&d| !there(d));
        state(v, self.disc(v), self.built[v], self.stamp(v), wanted)
    }

    /// An image the player gave: checked, and remembered for its volume
    /// (in place of an earlier one) when it is one the port plays.
    pub fn add(&mut self, path: &Path) -> Added {
        let verdict = disc::identify(path);
        let message = verdict.message();
        let Verdict::Hack(id) = verdict else { return Added { message, volume: None } };
        let v = id.volume;
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        self.discs[v] = Some(Remembered { path, check: Check::Found(id) });
        // The list is the player's record; a failed write shows next start.
        let _ = self.save();
        Added { message, volume: Some(v) }
    }

    fn save(&self) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.places.root)?;
        std::fs::write(self.places.discs(), list_text(&self.discs))
    }

    /// How many of a region's volumes are ready to play.
    pub fn ready(&self, r: Region) -> usize {
        r.played().filter(|&v| self.state(v) == State::Ready).count()
    }

    /// Whether anything of a region is built.
    pub fn any_built(&self, r: Region) -> bool {
        r.played().any(|v| self.built[v])
    }

    /// The images a region's build is made from: every remembered disc
    /// found, but one's without the disc it needs beside it (its row says
    /// which).
    pub fn build_inputs(&self, r: Region) -> Vec<PathBuf> {
        r.played()
            .filter(|&v| !matches!(self.state(v), State::Wants(_)))
            .filter_map(|v| self.disc(v))
            .filter(|d| matches!(d.check, Check::Found(_)))
            .map(|d| d.path.clone())
            .collect()
    }

    /// Whether a region's disc is given and not built (or built from another).
    pub fn wants_build(&self, r: Region) -> bool {
        r.played().any(|v| matches!(self.state(v), State::ReadyToBuild | State::NeedsRebuild(Why::OtherDisc)))
    }

    /// Whether volume `v`'s build can be made again from the build itself:
    /// its chunk file is of this builder's format and its stamp names the
    /// disc it was made from. The builder keeps such a volume's files and
    /// makes its port data again from them, so its image is not needed.
    pub fn rebuilds_from_build(&self, v: Volume) -> bool {
        self.built[v] && self.stamp(v).is_some_and(|s| s.pack == pack::VERSION && s.disc(v).is_some())
    }

    /// At start: a region's build of another version is made again, from the
    /// remembered discs and the build itself, once every built volume can
    /// be: its disc found, or its build readable ([`Self::rebuilds_from_build`]).
    pub fn auto_rebuild(&self, r: Region) -> AutoRebuild {
        let stale = r.played().any(|v| self.state(v) == State::NeedsRebuild(Why::OtherVersion));
        if !stale {
            return AutoRebuild::Nothing;
        }
        let missing: Vec<Volume> = r
            .played()
            .filter(|&v| self.built[v] && !matches!(self.disc(v).map(|d| &d.check), Some(Check::Found(_))))
            .filter(|&v| !self.rebuilds_from_build(v))
            .collect();
        if missing.is_empty() { AutoRebuild::Start(self.build_inputs(r)) } else { AutoRebuild::Waiting(missing) }
    }
}

/// A remembered image of `v`, checked again.
fn recheck(v: Volume, path: &Path) -> Check {
    if !path.is_file() {
        return Check::Moved;
    }
    match disc::identify(path) {
        Verdict::Hack(id) if id.volume == v => Check::Found(id),
        other => Check::Changed(other.message()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(v: Volume, size: u64) -> DiscId {
        DiscId { volume: v, boot: v.executable().into(), size, gcmn: 1 }
    }

    fn found(v: Volume, size: u64) -> Remembered {
        Remembered { path: PathBuf::from(format!("/isos/{v:?}.iso")), check: Check::Found(id(v, size)) }
    }

    #[test]
    fn the_cards() {
        let stamp = Stamp::current(vec![id(Volume::Inf, 10)]);
        let inf = found(Volume::Inf, 10);
        assert_eq!(state(Volume::Inf, None, false, None, None), State::NoDisc);
        assert_eq!(state(Volume::Inf, Some(&inf), false, None, None), State::ReadyToBuild);
        assert_eq!(state(Volume::Inf, Some(&inf), true, Some(&stamp), None), State::Ready);
        // Built from another dump of the same volume.
        let other = found(Volume::Inf, 11);
        assert_eq!(state(Volume::Inf, Some(&other), true, Some(&stamp), None), State::NeedsRebuild(Why::OtherDisc));
        // A build with no stamp, or a stamp of other formats.
        assert_eq!(state(Volume::Inf, Some(&inf), true, None, None), State::NeedsRebuild(Why::OtherVersion));
        let mut old = stamp.clone();
        old.data -= 1;
        assert_eq!(state(Volume::Inf, Some(&inf), true, Some(&old), None), State::NeedsRebuild(Why::OtherVersion));
        // A moved disc: a current build still plays; an unbuilt one asks.
        let moved = Remembered { path: "/gone.iso".into(), check: Check::Moved };
        assert_eq!(state(Volume::Inf, Some(&moved), true, Some(&stamp), None), State::Ready);
        assert_eq!(state(Volume::Inf, Some(&moved), false, None, None), State::Moved("/gone.iso".into()));
        // Mutation needs Infection's disc or build beside it.
        let m = found(Volume::Mut, 20);
        assert_eq!(state(Volume::Mut, Some(&m), false, None, Some(Volume::Inf)), State::Wants(Volume::Inf));
        assert_eq!(state(Volume::Mut, Some(&m), false, None, None), State::ReadyToBuild);
    }

    /// The one build takes every disc it can; a later volume without
    /// Infection is left out and does not stop the others.
    #[test]
    fn the_build_leaves_out_what_wants_infection() {
        let (m, o) = (found(Volume::Mut, 20), found(Volume::Out, 30));
        let lib = library([None, Some(m.clone()), Some(o), None], [false; 4], None);
        assert!(lib.build_inputs(Region::America).is_empty());
        assert!(!lib.wants_build(Region::America));
        let inf = found(Volume::Inf, 10);
        let lib = library([Some(inf.clone()), Some(m.clone()), None, None], [false; 4], None);
        assert_eq!(lib.build_inputs(Region::America), [inf.path.clone(), m.path.clone()]);
        assert!(lib.wants_build(Region::America));
        let built = Stamp::current(vec![id(Volume::Inf, 10), id(Volume::Mut, 20)]);
        let lib = library([Some(inf), Some(m), None, None], [true, true, false, false], Some(built));
        assert!(!lib.wants_build(Region::America));
    }

    #[test]
    fn the_list_round_trips() {
        let mut discs: PerVolume<Option<Remembered>> = Default::default();
        discs[Volume::Mut] = Some(found(Volume::Mut, 1));
        discs[Volume::Qua] = Some(Remembered { path: "/x y/quarantine.iso".into(), check: Check::Moved });
        let back = parse_list(&list_text(&discs));
        assert_eq!(back, [(Volume::Mut, "/isos/Mut.iso".into()), (Volume::Qua, "/x y/quarantine.iso".into())]);
    }

    /// A library of America's discs and build.
    fn library(discs: [Option<Remembered>; 4], built: [bool; 4], stamp: Option<Stamp>) -> Library {
        let mut lib = Library {
            places: Places::new("/nowhere".into()),
            discs: PerVolume::default(),
            built: PerVolume::default(),
            stamps: [stamp, None],
        };
        for ((v, disc), built) in Volume::AMERICAN.into_iter().zip(discs).zip(built) {
            lib.discs[v] = disc;
            lib.built[v] = built;
        }
        lib
    }

    /// A stale build is made again from the remembered discs, or waits
    /// for a moved one; a current build is left alone.
    #[test]
    fn rebuilds_a_stale_build_by_itself() {
        let inf = found(Volume::Inf, 10);
        let current = Stamp::current(vec![id(Volume::Inf, 10)]);
        let lib = library([Some(inf.clone()), None, None, None], [true, false, false, false], Some(current.clone()));
        assert_eq!(lib.auto_rebuild(Region::America), AutoRebuild::Nothing);
        let mut stale = current;
        stale.pack += 1;
        let lib = library([Some(inf.clone()), None, None, None], [true, false, false, false], Some(stale.clone()));
        assert_eq!(lib.auto_rebuild(Region::America), AutoRebuild::Start(vec![inf.path]));
        // A moved disc: a build of this chunk format is made again from
        // itself; one of another format waits for the image.
        let moved = Remembered { path: "/gone.iso".into(), check: Check::Moved };
        let mut old_data = Stamp::current(vec![id(Volume::Inf, 10)]);
        old_data.data -= 1;
        let lib = library([Some(moved.clone()), None, None, None], [true, false, false, false], Some(old_data));
        assert!(lib.rebuilds_from_build(Volume::Inf));
        assert_eq!(lib.auto_rebuild(Region::America), AutoRebuild::Start(vec![]));
        let lib = library([Some(moved.clone()), None, None, None], [true, false, false, false], Some(stale));
        assert!(!lib.rebuilds_from_build(Volume::Inf));
        assert_eq!(lib.auto_rebuild(Region::America), AutoRebuild::Waiting(vec![Volume::Inf]));
        // No stamp: the disc it was made from is not known, so it waits.
        let lib = library([Some(moved), None, None, None], [true, false, false, false], None);
        assert_eq!(lib.auto_rebuild(Region::America), AutoRebuild::Waiting(vec![Volume::Inf]));
    }

    /// Each region has its own build: one's discs, stamp and rebuild say
    /// nothing of the other's.
    #[test]
    fn the_regions_stand_apart() {
        use Region::{America, Japan};
        let inf = found(Volume::Inf, 10);
        let current = Stamp::current(vec![id(Volume::Inf, 10)]);
        let mut lib = library([Some(inf.clone()), None, None, None], [true, false, false, false], Some(current));
        assert_eq!(lib.regions(), [America]);
        assert_eq!(lib.state(Volume::InfJp), State::NoDisc);

        let jp = found(Volume::InfJp, 30);
        lib.discs[Volume::InfJp] = Some(jp.clone());
        assert_eq!(lib.regions(), [America, Japan]);
        assert_eq!((lib.state(Volume::Inf), lib.state(Volume::InfJp)), (State::Ready, State::ReadyToBuild));
        assert!(!lib.wants_build(America) && lib.wants_build(Japan));
        assert_eq!(lib.build_inputs(America), [inf.path]);
        assert_eq!(lib.build_inputs(Japan), std::slice::from_ref(&jp.path));

        let mut stale = Stamp::current(vec![id(Volume::InfJp, 30)]);
        stale.pack += 1;
        lib.built[Volume::InfJp] = true;
        lib.stamps[Japan as usize] = Some(stale);
        assert_eq!(lib.auto_rebuild(America), AutoRebuild::Nothing);
        assert_eq!(lib.auto_rebuild(Japan), AutoRebuild::Start(vec![jp.path]));
        assert_eq!((lib.ready(America), lib.ready(Japan)), (1, 0));
    }

    /// A loaded library's build names every built part's save directory,
    /// so a PCSX2 card holding all four imports with no `work/` to fall
    /// back on (worklog 637; run with `work/` hidden to see it). Uses the
    /// repository's `dist/` build, and says so when there is none. Run in
    /// a process of its own: a disc registered is the whole process's.
    #[cfg(unix)]
    #[test]
    fn the_build_names_the_save_directories() {
        use piney_desktop::card::{self, Take, own_dir_name};
        const ALONE: &str = "PINEY_TEST_ALONE";
        if std::env::var_os(ALONE).is_none() {
            let name = "library::tests::the_build_names_the_save_directories";
            let _spawning = crate::job::SPAWNING.lock().unwrap_or_else(|e| e.into_inner());
            let status = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name, "--test-threads", "1", "--nocapture"])
                .env(ALONE, "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist");
        if pack::volumes_in(&dist).len() < 4 {
            eprintln!("no four-disc build in {}: not checked", dist.display());
            return;
        }
        let root = std::env::current_exe().unwrap().with_file_name("piney-launcher-library-build");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        std::os::unix::fs::symlink(std::fs::canonicalize(&dist).unwrap(), root.join("game")).unwrap();
        let lib = Library::load(Places::new(root.clone()));
        assert!(Volume::AMERICAN.iter().all(|&v| lib.is_built(v)));
        let dirs: Vec<piney_data::ps2card::DirFiles> =
            Volume::AMERICAN.iter().map(|&v| (own_dir_name(v), vec![("dhdata01", vec![1u8; 64])])).collect();
        let src = root.join("Mcd001.ps2");
        std::fs::write(&src, piney_data::ps2card::image(&dirs, true).unwrap()).unwrap();
        let done = card::import(&src, &root.join("memcard").join("slot1"), Take::All { hint: None }).unwrap();
        let parts: Vec<Volume> = done.brought.iter().map(|b| b.part).collect();
        assert_eq!(parts, Volume::AMERICAN);
        let _ = std::fs::remove_dir_all(&root);
    }
}
