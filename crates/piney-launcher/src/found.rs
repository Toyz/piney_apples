//! Find discs, for the Steam Deck's Game Mode only, where the system's file
//! dialogs do not show where a pad can reach them. Nothing is browsed: the
//! usual places are looked through without asking (beside the program;
//! Downloads, Games and the home folder, one level deep; SD cards and USB
//! drives under `/run/media`, two levels deep) and the .hack discs found
//! are listed, each added with A. On the desktop the system's dialogs are
//! used instead and this is never shown.

use std::path::{Path, PathBuf};

use piney_build::disc::{self, DiscId};

/// Under gamescope (the Deck's Game Mode) the portal's dialogs do not show
/// where a pad can reach them.
pub fn game_mode() -> bool {
    std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some() || std::env::var("SteamGamepadUI").is_ok_and(|v| v == "1")
}

/// A place looked through, and how many folders deep.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub dir: PathBuf,
    pub depth: u32,
}

/// The places, in order, each once: beside the program, Downloads, Games,
/// home, then each drive in `drives`.
pub fn places(program_dir: Option<&Path>, home: Option<&Path>, drives: &[PathBuf]) -> Vec<Place> {
    let near = program_dir.map(|d| Place { dir: d.to_path_buf(), depth: 1 });
    let homes = home
        .into_iter()
        .flat_map(|h| [h.join("Downloads"), h.join("Games"), h.to_path_buf()].map(|dir| Place { dir, depth: 2 }));
    let drives = drives.iter().map(|d| Place { dir: d.clone(), depth: 3 });
    let mut out: Vec<Place> = Vec::new();
    for p in near.into_iter().chain(homes).chain(drives) {
        if !out.iter().any(|o| o.dir == p.dir) {
            out.push(p);
        }
    }
    out
}

/// SD cards and USB drives: the folders under `/run/media/<user>/`, and
/// under `/run/media/` itself where the system mounts them there.
pub fn drives() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = Vec::new();
    for p in dirs_in(Path::new("/run/media")) {
        let inner = dirs_in(&p);
        // A user's folder holds the drives; a drive holds anything.
        if inner.is_empty() || std::fs::read_dir(&p).into_iter().flatten().flatten().any(|e| !e.path().is_dir()) {
            out.push(p);
        } else {
            out.extend(inner);
        }
    }
    out
}

fn dirs_in(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> =
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()).collect();
    v.sort();
    v
}

fn hidden(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

/// The `.iso` files in `dir` and its folders, `depth` levels in all (1:
/// `dir` alone), in order.
pub fn images_in(dir: &Path, depth: u32) -> Vec<PathBuf> {
    let mut found = Vec::new();
    walk(dir, depth, &mut found);
    found.sort();
    found
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    for p in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        if hidden(&p) {
            continue;
        }
        if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("iso")) && p.is_file() {
            out.push(p);
        } else if depth > 1 && p.is_dir() {
            walk(&p, depth - 1, out);
        }
    }
}

/// A .hack disc found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    pub id: DiscId,
}

/// The .hack discs in `places`; other images are left out.
pub fn find(places: &[Place]) -> Vec<Found> {
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for p in places {
        for path in images_in(&p.dir, p.depth) {
            let real = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
            if seen.contains(&real) {
                continue;
            }
            seen.push(real);
            if let Some(id) = disc::identify(&path).id().cloned() {
                out.push(Found { path, id });
            }
        }
    }
    out.sort_by_key(|f| (f.id.volume, f.path.clone()));
    out
}

/// The list on screen: what was found, where it looked, the line chosen.
#[derive(Clone, Debug)]
pub struct List {
    pub found: Vec<Found>,
    pub looked: Vec<PathBuf>,
    pub chosen: usize,
}

impl List {
    /// The usual places looked through.
    pub fn search(program_dir: Option<&Path>) -> List {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let places = places(program_dir, home.as_deref(), &drives());
        let found = find(&places);
        List { found, looked: places.into_iter().map(|p| p.dir).collect(), chosen: 0 }
    }

    /// The choice moved by `by` lines, kept on the list.
    pub fn move_by(&mut self, by: isize) {
        let last = self.found.len().saturating_sub(1);
        self.chosen = self.chosen.saturating_add_signed(by).min(last);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::current_exe().unwrap().with_file_name(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn the_places_in_order_once() {
        let p = places(Some(Path::new("/apps")), Some(Path::new("/home/deck")), &["/run/media/deck/SD".into()]);
        let dirs: Vec<(&str, u32)> = p.iter().map(|p| (p.dir.to_str().unwrap(), p.depth)).collect();
        assert_eq!(
            dirs,
            [
                ("/apps", 1),
                ("/home/deck/Downloads", 2),
                ("/home/deck/Games", 2),
                ("/home/deck", 2),
                ("/run/media/deck/SD", 3)
            ]
        );
        // The program in Downloads: Downloads once, at its depth.
        let p = places(Some(Path::new("/home/deck/Downloads")), Some(Path::new("/home/deck")), &[]);
        assert_eq!(p.len(), 3);
    }

    #[test]
    fn images_as_deep_as_asked() {
        let dir = scratch("piney-launcher-found-test");
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::create_dir_all(dir.join(".hidden")).unwrap();
        for f in ["top.ISO", "a/one.iso", "a/b/two.iso", ".hidden/no.iso", "a/notes.txt"] {
            std::fs::write(dir.join(f), b"x").unwrap();
        }
        assert_eq!(images_in(&dir, 1), [dir.join("top.ISO")]);
        assert_eq!(images_in(&dir, 2), [dir.join("a/one.iso"), dir.join("top.ISO")]);
        assert_eq!(images_in(&dir, 3).len(), 3);
        // Not .hack discs: found as images, left out of the list.
        assert!(find(&[Place { dir: dir.clone(), depth: 3 }]).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
