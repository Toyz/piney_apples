//! PCSX2's memory cards on this machine, for the save import: the memcards
//! folders PCSX2 keeps by itself (Windows: Documents\PCSX2\memcards, also
//! in OneDrive's Documents; Linux: ~/.config/PCSX2/memcards and the
//! Flatpak's; macOS: Application Support), a portable PCSX2's own beside
//! its program, and the cards in them, each read for the .hack parts'
//! saves it holds. Nothing here writes: the import is `card::import`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use piney_data::volume::Volume;

/// The system whose folders are looked in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Windows,
    Linux,
    Mac,
}

impl Os {
    pub const THIS: Os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Mac
    } else {
        Os::Linux
    };
}

/// `paths` without repeats, in order.
fn once(paths: impl IntoIterator<Item = PathBuf>) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for p in paths {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// The memcards folders PCSX2 keeps by itself on `os`, there or not, from
/// the environment `env` reads.
pub fn usual(os: Os, env: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let var = |k: &str| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let memcards = |base: PathBuf| base.join("PCSX2").join("memcards");
    let bases: Vec<Option<PathBuf>> = match os {
        Os::Windows => {
            let profile = var("USERPROFILE");
            vec![
                profile.as_ref().map(|p| p.join("Documents")),
                var("OneDrive").map(|o| o.join("Documents")),
                profile.map(|p| p.join("OneDrive").join("Documents")),
            ]
        }
        Os::Linux => {
            let home = var("HOME");
            vec![
                var("XDG_CONFIG_HOME"),
                home.as_ref().map(|h| h.join(".config")),
                home.map(|h| h.join(".var/app/net.pcsx2.PCSX2/config")),
            ]
        }
        Os::Mac => vec![var("HOME").map(|h| h.join("Library/Application Support"))],
    };
    once(bases.into_iter().flatten().map(memcards))
}

/// Where a portable PCSX2's folder may sit: beside piney apples and one
/// level up, the home folder's Downloads, Desktop, Games and Documents and
/// the home itself, and on Windows the programs folders.
pub fn portable_places(os: Os, env: impl Fn(&str) -> Option<OsString>, program_dir: Option<&Path>) -> Vec<PathBuf> {
    let var = |k: &str| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = var(if os == Os::Windows { "USERPROFILE" } else { "HOME" });
    let near =
        program_dir.into_iter().flat_map(|d| std::iter::once(d.to_path_buf()).chain(d.parent().map(Path::to_path_buf)));
    let homes = home
        .into_iter()
        .flat_map(|h| ["Downloads", "Desktop", "Games", "Documents"].map(|d| h.join(d)).into_iter().chain([h]));
    let programs = (os == Os::Windows)
        .then(|| [var("ProgramFiles"), var("ProgramFiles(x86)"), var("LOCALAPPDATA").map(|l| l.join("Programs"))])
        .into_iter()
        .flatten()
        .flatten();
    once(near.chain(homes).chain(programs))
}

/// A portable PCSX2's memcards folders in `place`: a folder whose name
/// says PCSX2 holding `memcards`, the place itself or one in it.
fn portable_in(place: &Path) -> Vec<PathBuf> {
    let says = |p: &Path| p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains("pcsx2"));
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(place)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| says(p) && p.is_dir())
        .collect();
    dirs.sort();
    std::iter::once(place.to_path_buf())
        .filter(|p| says(p))
        .chain(dirs)
        .map(|d| d.join("memcards"))
        .filter(|m| m.is_dir())
        .collect()
}

/// The cards in a memcards folder: its `.ps2` files and its folders (a
/// folder card), hidden ones left out, in order.
pub fn cards_in(dir: &Path) -> Vec<PathBuf> {
    let card = |p: &Path| {
        let hidden = p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'));
        let ps2 = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ps2"));
        !hidden && (p.is_dir() || ps2 && p.is_file())
    };
    let mut cards: Vec<PathBuf> =
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| card(p)).collect();
    cards.sort();
    cards
}

/// A card found, and what of it the parts' tables can read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    /// The parts whose save directories it holds, each with the saves its
    /// index marks used (empty: none), or why it cannot be read.
    pub holds: Result<Vec<(Volume, usize)>, String>,
}

impl Found {
    /// Whether it holds part `v`'s saves (any part's, for None).
    pub fn has(&self, v: Option<Volume>) -> bool {
        self.holds.as_ref().is_ok_and(|h| h.iter().any(|&(p, _)| v.is_none_or(|v| v == p)))
    }
}

/// The cards found, and the memcards folders they were found in.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Search {
    pub cards: Vec<Found>,
    pub looked: Vec<PathBuf>,
}

impl Search {
    /// The cards of the memcards folders PCSX2 keeps by itself and of a
    /// portable PCSX2's, each read; `looked` lists the folders there.
    pub fn run(os: Os, env: impl Fn(&str) -> Option<OsString>, program_dir: Option<&Path>) -> Search {
        let portable: Vec<PathBuf> =
            portable_places(os, &env, program_dir).iter().flat_map(|p| portable_in(p)).collect();
        let mut seen: Vec<PathBuf> = Vec::new();
        let mut looked = Vec::new();
        for dir in usual(os, &env).into_iter().filter(|d| d.is_dir()).chain(portable) {
            let real = std::fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
            if !seen.contains(&real) {
                seen.push(real);
                looked.push(dir);
            }
        }
        let cards = looked
            .iter()
            .flat_map(|d| cards_in(d))
            .map(|path| {
                let holds = piney_desktop::card::holds(&path).map_err(|e| e.to_string());
                Found { path, holds }
            })
            .collect();
        Search { cards, looked }
    }

    /// This machine's.
    pub fn here(program_dir: Option<&Path>) -> Search {
        Search::run(Os::THIS, |k| std::env::var_os(k), program_dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
    }

    /// Each system's own folders, from its environment: OneDrive's
    /// Documents on Windows, `$XDG_CONFIG_HOME` before `~/.config` and the
    /// Flatpak's on Linux, Application Support on macOS.
    #[test]
    fn the_usual_folders() {
        let win = usual(Os::Windows, env(&[("USERPROFILE", "C:/Users/kite"), ("OneDrive", "C:/Users/kite/OneDrive")]));
        assert_eq!(
            win,
            [
                PathBuf::from("C:/Users/kite/Documents/PCSX2/memcards"),
                PathBuf::from("C:/Users/kite/OneDrive/Documents/PCSX2/memcards")
            ]
        );
        let linux = usual(Os::Linux, env(&[("HOME", "/home/kite"), ("XDG_CONFIG_HOME", "/home/kite/cfg")]));
        assert_eq!(
            linux,
            [
                PathBuf::from("/home/kite/cfg/PCSX2/memcards"),
                PathBuf::from("/home/kite/.config/PCSX2/memcards"),
                PathBuf::from("/home/kite/.var/app/net.pcsx2.PCSX2/config/PCSX2/memcards")
            ]
        );
        assert_eq!(usual(Os::Linux, env(&[("HOME", "/home/kite"), ("XDG_CONFIG_HOME", "")])).len(), 2);
        let mac = usual(Os::Mac, env(&[("HOME", "/Users/kite")]));
        assert_eq!(mac, [PathBuf::from("/Users/kite/Library/Application Support/PCSX2/memcards")]);
        assert!(usual(Os::Linux, env(&[])).is_empty());
    }

    #[test]
    fn where_a_portable_pcsx2_may_be() {
        let places = portable_places(
            Os::Windows,
            env(&[("USERPROFILE", "C:/Users/kite"), ("ProgramFiles", "C:/Program Files")]),
            Some(Path::new("C:/Games/piney")),
        );
        let shown: Vec<String> = places.iter().map(|p| p.display().to_string()).collect();
        assert_eq!(
            shown,
            [
                "C:/Games/piney",
                "C:/Games",
                "C:/Users/kite/Downloads",
                "C:/Users/kite/Desktop",
                "C:/Users/kite/Games",
                "C:/Users/kite/Documents",
                "C:/Users/kite",
                "C:/Program Files"
            ]
        );
        assert_eq!(portable_places(Os::Linux, env(&[("ProgramFiles", "/x")]), None), Vec::<PathBuf>::new());
    }

    /// A scratch folder beside the test binary, made empty.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::current_exe().unwrap().with_file_name(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A fake home with PCSX2's own memcards folder (a `.ps2` card holding
    /// Infection's saves, a folder card holding Mutation's, a card of
    /// another game, a stray file) and the Flatpak's, plus a portable
    /// PCSX2 in Downloads: every card listed once with what it holds.
    #[test]
    fn the_cards_found_and_what_they_hold() {
        // The parts' save folder names are in their tables: none without them (CI).
        if ![Volume::Inf, Volume::Mut].into_iter().all(piney_data::store::has_tables) {
            return;
        }
        use piney_desktop::card::own_dir_name;
        let home = scratch("piney-launcher-pcsx2-home");
        let config = home.join(".config/PCSX2/memcards");
        let flatpak = home.join(".var/app/net.pcsx2.PCSX2/config/PCSX2/memcards");
        let portable = home.join("Downloads/pcsx2-v2.2-windows/memcards");
        for d in [&config, &flatpak, &portable] {
            std::fs::create_dir_all(d).unwrap();
        }
        let (inf, mutation) = (own_dir_name(Volume::Inf), own_dir_name(Volume::Mut));
        let mut index = vec![0u8; 336];
        index[0] = 1;
        index[28 * 3] = 1;
        let image = piney_data::ps2card::image(&[(inf, vec![(inf, index.clone())])], true).unwrap();
        std::fs::write(config.join("Mcd001.ps2"), image).unwrap();
        let other = piney_data::ps2card::image(&[("BASLUS-21000GAME", vec![("x", vec![1])])], false).unwrap();
        std::fs::write(config.join("Mcd002.ps2"), other).unwrap();
        std::fs::write(config.join("notes.txt"), b"x").unwrap();
        std::fs::create_dir_all(flatpak.join("Folder.ps2").join(mutation)).unwrap();
        std::fs::write(flatpak.join("Folder.ps2").join(mutation).join(mutation), &index[..28]).unwrap();
        std::fs::write(portable.join("Mcd001.ps2"), b"not a card").unwrap();
        let home_s = home.to_str().unwrap();
        let search = Search::run(Os::Linux, env(&[("HOME", home_s)]), None);
        assert_eq!(search.looked, [config.clone(), flatpak.clone(), portable.clone()]);
        let got: Vec<_> = search.cards.iter().map(|c| (c.path.clone(), c.holds.clone().map_err(|_| true))).collect();
        assert_eq!(
            got,
            [
                (config.join("Mcd001.ps2"), Ok(vec![(Volume::Inf, 2)])),
                (config.join("Mcd002.ps2"), Ok(vec![])),
                (flatpak.join("Folder.ps2"), Ok(vec![(Volume::Mut, 1)])),
                (portable.join("Mcd001.ps2"), Err(true)),
            ]
        );
        assert!(search.cards[0].has(Some(Volume::Inf)) && !search.cards[0].has(Some(Volume::Mut)));
        assert!(search.cards[2].has(None) && !search.cards[1].has(None));
        let _ = std::fs::remove_dir_all(&home);
    }
}
