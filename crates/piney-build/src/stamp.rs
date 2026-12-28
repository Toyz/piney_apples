//! The build's stamp, `stamp.txt` beside its `chunks.pak`: the formats the
//! builder wrote (the port's data, [`DATA_VERSION`] and each disc's
//! [`MADE`], and the chunk file's, [`pack::VERSION`]) and each disc it was
//! made from ([`DiscId`]). A build whose stamp is missing or of other
//! formats was made by another version of the port and is made again;
//! piney-apples does that by itself. The file's lines are in
//! docs/port/launcher.md.

use std::path::Path;

use piney_data::iso::Iso;
use piney_data::pack::{self, DATA_VERSION};
use piney_data::tables::made::MADE;
use piney_data::volume::{PerVolume, Volume};

use crate::disc::DiscId;

/// The stamp's file in the build's folder.
pub const STAMP_FILE: &str = "stamp.txt";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stamp {
    /// [`DATA_VERSION`] when it was made.
    pub data: u32,
    /// [`pack::VERSION`] when it was made.
    pub pack: u32,
    /// The discs it was made from, by volume.
    pub discs: Vec<DiscId>,
    /// Each disc's [`MADE`] when it was made. A build up to 0.1.18 does not
    /// say it.
    pub made: PerVolume<Option<u64>>,
}

impl Stamp {
    /// A stamp of this builder's formats.
    pub fn current(mut discs: Vec<DiscId>) -> Stamp {
        discs.sort_by_key(|d| d.volume.id());
        let made = PerVolume::from_fn(|v| discs.iter().any(|d| d.volume == v).then_some(MADE[v]));
        Stamp { data: DATA_VERSION, pack: pack::VERSION, discs, made }
    }

    /// Whether the formats are this builder's, and `v`'s data what this
    /// builder makes.
    pub fn is_current(&self, v: Volume) -> bool {
        self.data == DATA_VERSION && self.pack == pack::VERSION && self.made[v] == Some(MADE[v])
    }

    /// The disc of `v` it was made from.
    pub fn disc(&self, v: Volume) -> Option<&DiscId> {
        self.discs.iter().find(|d| d.volume == v)
    }

    /// The stamp in the build folder `dir`, if it has a readable one. What
    /// an older one does not say of its discs' tables, the tables do.
    pub fn read(dir: &Path) -> Option<Stamp> {
        let mut stamp = Stamp::parse(&std::fs::read_to_string(dir.join(STAMP_FILE)).ok()?)?;
        if stamp.data == DATA_VERSION && stamp.pack == pack::VERSION {
            for v in stamp.discs.iter().map(|d| d.volume) {
                let tables = || pack::tables_digest(&mut Iso::open(dir.join(pack::disc_name(v))).ok()?);
                stamp.made[v] = stamp.made[v].or_else(tables);
            }
        }
        Some(stamp)
    }

    /// Written into the build folder `dir`.
    pub fn write(&self, dir: &Path) -> Result<(), String> {
        let path = dir.join(STAMP_FILE);
        let part = path.with_extension("txt.part");
        std::fs::write(&part, self.text()).map_err(|e| format!("{}: {e}", part.display()))?;
        std::fs::rename(&part, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn text(&self) -> String {
        let mut t = String::from("# What this build was made with (piney-build); another version remakes it.\n");
        t.push_str(&format!("data = {}\npack = {}\n", self.data, self.pack));
        for d in &self.discs {
            t.push_str(&format!("disc = {} {} {} {:016x}\n", d.volume.id(), d.boot, d.size, d.gcmn));
        }
        for (v, made) in self.made.iter().filter_map(|(v, made)| Some((v, (*made)?))) {
            t.push_str(&format!("made = {} {made:016x}\n", v.id()));
        }
        t
    }

    /// The stamp `text` holds; None when a line it needs is missing or
    /// unreadable.
    pub fn parse(text: &str) -> Option<Stamp> {
        let (mut data, mut pack, mut discs) = (None, None, Vec::new());
        let mut made = PerVolume::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (key, value) = line.split_once('=')?;
            match key.trim() {
                "data" => data = value.trim().parse().ok(),
                "pack" => pack = value.trim().parse().ok(),
                "disc" => discs.push(disc_line(value)?),
                "made" => {
                    let (v, digest) = made_line(value)?;
                    made[v] = Some(digest);
                }
                _ => {}
            }
        }
        Some(Stamp { data: data?, pack: pack?, discs, made })
    }
}

/// `2 SLUS_205.62 4482334720 5fb23ba6c8723733`.
fn disc_line(value: &str) -> Option<DiscId> {
    let mut f = value.split_whitespace();
    let volume = Volume::from_id(f.next()?.parse().ok()?)?;
    let boot = f.next()?.to_string();
    let size = f.next()?.parse().ok()?;
    let gcmn = u64::from_str_radix(f.next()?, 16).ok()?;
    Some(DiscId { volume, boot, size, gcmn })
}

/// `2 0123456789abcdef`.
fn made_line(value: &str) -> Option<(Volume, u64)> {
    let (v, digest) = value.trim().split_once(' ')?;
    Some((Volume::from_id(v.parse().ok()?)?, u64::from_str_radix(digest.trim(), 16).ok()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mutation() -> DiscId {
        DiscId { volume: Volume::Mut, boot: "SLUS_205.62".into(), size: 4_482_334_720, gcmn: 0x5fb2_3ba6_c872_3733 }
    }

    #[test]
    fn round_trips_through_its_file() {
        let s = Stamp::current(vec![mutation()]);
        assert!(s.is_current(Volume::Mut) && !s.is_current(Volume::Inf));
        assert_eq!(Stamp::parse(&s.text()), Some(s.clone()));
        let dir = std::env::current_exe().unwrap().with_file_name("piney-build-stamp-test");
        std::fs::create_dir_all(&dir).unwrap();
        s.write(&dir).unwrap();
        assert_eq!(Stamp::read(&dir), Some(s));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another data or chunk format is not current, nor are other tables; a
    /// broken file is no stamp at all.
    #[test]
    fn other_formats_are_stale() {
        let now = Stamp::current(vec![mutation()]);
        let is_stale = |change: fn(&mut Stamp)| {
            let mut s = now.clone();
            change(&mut s);
            !s.is_current(Volume::Mut)
        };
        assert!(is_stale(|s| s.data -= 1));
        assert!(is_stale(|s| s.pack += 1));
        assert!(is_stale(|s| s.made[Volume::Mut] = Some(MADE[Volume::Mut] ^ 1)));
        assert_eq!(Stamp::parse("pack = 2\n"), None);
        assert_eq!(Stamp::parse("data = 1\npack = 2\ndisc = 9 X 1 2\n"), None);
        assert_eq!(Stamp::parse("data = 1\npack = 2\n").map(|s| s.discs.len()), Some(0));
    }

    /// A stamp up to 0.1.18 still names its discs, so its build can be made
    /// again from itself; its tables, not there here, are not known.
    #[test]
    fn an_older_stamp_names_its_discs() {
        let old: String = Stamp::current(vec![mutation()]).text().lines().filter(|l| !l.starts_with("made")).fold(
            String::new(),
            |mut t, l| {
                t.push_str(l);
                t.push('\n');
                t
            },
        );
        let dir = std::env::current_exe().unwrap().with_file_name("piney-build-old-stamp-test");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(STAMP_FILE), old).unwrap();
        let s = Stamp::read(&dir).unwrap();
        assert_eq!(s.disc(Volume::Mut), Some(&mutation()));
        assert!(!s.is_current(Volume::Mut));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
