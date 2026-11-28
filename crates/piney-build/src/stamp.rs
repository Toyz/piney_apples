//! The build's stamp, `stamp.txt` beside its `chunks.pak`: the formats the
//! builder wrote (the port's data, [`DATA_VERSION`], and the chunk file's,
//! [`pack::VERSION`]) and each disc it was made from ([`DiscId`]). A build
//! whose stamp is missing or of other formats was made by another version
//! of the port and is made again; piney-apples does that by itself. The
//! file's lines are in docs/port/launcher.md.

use std::path::Path;

use piney_data::pack::{self, DATA_VERSION};
use piney_data::volume::Volume;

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
}

impl Stamp {
    /// A stamp of this builder's formats.
    pub fn current(mut discs: Vec<DiscId>) -> Stamp {
        discs.sort_by_key(|d| d.volume);
        Stamp { data: DATA_VERSION, pack: pack::VERSION, discs }
    }

    /// Whether the formats are this builder's.
    pub fn is_current(&self) -> bool {
        self.data == DATA_VERSION && self.pack == pack::VERSION
    }

    /// The disc of `v` it was made from.
    pub fn disc(&self, v: Volume) -> Option<&DiscId> {
        self.discs.iter().find(|d| d.volume == v)
    }

    /// The stamp in the build folder `dir`, if it has a readable one.
    pub fn read(dir: &Path) -> Option<Stamp> {
        Stamp::parse(&std::fs::read_to_string(dir.join(STAMP_FILE)).ok()?)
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
            t.push_str(&format!("disc = {} {} {} {:016x}\n", d.volume.number(), d.boot, d.size, d.gcmn));
        }
        t
    }

    /// The stamp `text` holds; None when a line it needs is missing or
    /// unreadable.
    pub fn parse(text: &str) -> Option<Stamp> {
        let (mut data, mut pack, mut discs) = (None, None, Vec::new());
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let (key, value) = line.split_once('=')?;
            match key.trim() {
                "data" => data = value.trim().parse().ok(),
                "pack" => pack = value.trim().parse().ok(),
                "disc" => discs.push(disc_line(value)?),
                _ => {}
            }
        }
        Some(Stamp { data: data?, pack: pack?, discs })
    }
}

/// `2 SLUS_205.62 4482334720 5fb23ba6c8723733`.
fn disc_line(value: &str) -> Option<DiscId> {
    let mut f = value.split_whitespace();
    let volume = Volume::from_number(f.next()?.parse().ok()?)?;
    let boot = f.next()?.to_string();
    let size = f.next()?.parse().ok()?;
    let gcmn = u64::from_str_radix(f.next()?, 16).ok()?;
    Some(DiscId { volume, boot, size, gcmn })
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
        assert!(s.is_current());
        assert_eq!(Stamp::parse(&s.text()), Some(s.clone()));
        let dir = std::env::current_exe().unwrap().with_file_name("piney-build-stamp-test");
        std::fs::create_dir_all(&dir).unwrap();
        s.write(&dir).unwrap();
        assert_eq!(Stamp::read(&dir), Some(s));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Another data or chunk format is not current; a broken file is no
    /// stamp at all.
    #[test]
    fn other_formats_are_stale() {
        let mut s = Stamp::current(vec![mutation()]);
        s.data -= 1;
        assert!(!s.is_current());
        let mut s = Stamp::current(vec![]);
        s.pack += 1;
        assert!(!s.is_current());
        assert_eq!(Stamp::parse("pack = 2\n"), None);
        assert_eq!(Stamp::parse("data = 1\npack = 2\ndisc = 9 X 1 2\n"), None);
        assert_eq!(Stamp::parse("data = 1\npack = 2\n").map(|s| s.discs.len()), Some(0));
    }
}
