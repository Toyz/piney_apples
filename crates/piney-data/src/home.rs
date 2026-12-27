//! Where the port keeps what it makes: the build, a disc image's data, the
//! memory card, the settings, the logs and the launcher's disc list. One
//! resolver for the game, the builder and the launcher, so the three agree.
//! The folder is the one a portable program keeps beside itself
//! ([`portable`], [`use_portable`]: piney-apples, or its AppImage), else
//! `$PINEY_HOME`, else `piney` in the platform's data folder
//! (`~/.local/share/piney`, `%APPDATA%\piney`, or
//! `~/Library/Application Support/piney`). The places inside are [`Places`]'.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::volume::Region;

/// The folder piney-apples keeps everything in, beside itself.
pub const PORTABLE_DIR: &str = "piney-apples-data";

/// The portable folder, once the program names one.
static PORTABLE: OnceLock<PathBuf> = OnceLock::new();

/// From here on the port's folder is `dir`, whatever the environment says.
/// Set once, before anything asks; false when another was set first.
pub fn use_portable(dir: PathBuf) -> bool {
    PORTABLE.set(dir).is_ok()
}

/// A portable program: the file a player starts, which Play runs again,
/// and the folder beside it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Portable {
    /// The executable, or the `.AppImage` file it was mounted from.
    pub program: PathBuf,
    /// [`PORTABLE_DIR`] beside `program`.
    pub root: PathBuf,
}

/// The portable program whose executable is `exe`.
pub fn portable(exe: &Path) -> Option<Portable> {
    portable_with(exe, |k| std::env::var_os(k))
}

/// [`portable`] with the environment `env` reads. Inside an AppImage the
/// executable runs from a read-only mount (`$APPDIR`) that goes when the
/// program ends, so the program is `$APPIMAGE`, the file the player has.
/// Both must be set and `exe` must be in `$APPDIR`: an AppImage that
/// starts a plain copy hands its environment down, not its folder.
fn portable_with(exe: &Path, env: impl Fn(&str) -> Option<OsString>) -> Option<Portable> {
    let set = |k| env(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let program = match (set("APPIMAGE"), set("APPDIR")) {
        (Some(image), Some(dir)) if exe.starts_with(&dir) => image,
        _ => exe.to_path_buf(),
    };
    let root = program.parent()?.join(PORTABLE_DIR);
    Some(Portable { program, root })
}

/// Whether the folder is portable (piney-apples's), not the platform's.
pub fn is_portable() -> bool {
    PORTABLE.get().is_some()
}

/// The port's folder.
pub fn root() -> Option<PathBuf> {
    resolve(PORTABLE.get().map(PathBuf::as_path), |k| std::env::var_os(k))
}

/// The places inside the port's folder.
pub fn places() -> Option<Places> {
    root().map(Places::new)
}

/// The folder from a portable one, else the environment `env` reads.
fn resolve(portable: Option<&Path>, env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    if let Some(p) = portable {
        return Some(p.to_path_buf());
    }
    if let Some(p) = env("PINEY_HOME") {
        return Some(PathBuf::from(p));
    }
    let base = if cfg!(windows) {
        PathBuf::from(env("APPDATA")?)
    } else if cfg!(target_os = "macos") {
        PathBuf::from(env("HOME")?).join("Library/Application Support")
    } else if let Some(x) = env("XDG_DATA_HOME").filter(|x| !x.is_empty()) {
        PathBuf::from(x)
    } else {
        PathBuf::from(env("HOME")?).join(".local/share")
    };
    Some(base.join("piney"))
}

/// What lives where in the port's folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Places {
    pub root: PathBuf,
}

impl Places {
    pub fn new(root: PathBuf) -> Places {
        Places { root }
    }

    /// The build piney-build makes of a region's discs when not told where:
    /// `game` of America's, `game-japan` of Japan's. A build is of one region.
    pub fn build(&self, region: Region) -> PathBuf {
        self.root.join(region.pick("game", "game-japan"))
    }

    /// A disc image's port data (it has no `PINEY/` of its own):
    /// `data/<image name>-<its size in hex>`, the files named as they are
    /// under `PINEY/`.
    pub fn image_data(&self, stem: &str, len: u64) -> PathBuf {
        self.root.join("data").join(format!("{stem}-{len:x}"))
    }

    /// The memory card a build's game plays with, shared by the four parts.
    pub fn memory_card(&self) -> PathBuf {
        self.root.join("memcard").join("slot1")
    }

    /// The options kept across the parts (piney-game's `settings`).
    pub fn settings(&self) -> PathBuf {
        self.root.join("settings.toml")
    }

    /// The save states of `volume`'s game, one file a slot.
    pub fn states(&self, volume: crate::volume::Volume) -> PathBuf {
        self.root.join("states").join(volume.name().to_ascii_lowercase())
    }

    /// The console's `pad_log` recordings.
    pub fn pad_logs(&self) -> PathBuf {
        self.root.join("padlogs")
    }

    /// What happened in play, newest last: the game's journal
    /// (piney-events), which the launcher's Recent tab reads.
    pub fn recent(&self) -> PathBuf {
        self.root.join("recent.jsonl")
    }

    /// The achievements the player has earned (piney-achievements), which the
    /// game writes and the launcher shows.
    pub fn achievements(&self) -> PathBuf {
        self.root.join("achievements.json")
    }

    /// The console's typed lines, kept between runs.
    pub fn console_history(&self) -> PathBuf {
        self.root.join("console_history.txt")
    }

    /// The game's and the builder's log files, when run from piney-apples.
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }

    /// The disc images piney-apples was given, by path.
    pub fn discs(&self) -> PathBuf {
        self.root.join("discs.txt")
    }

    /// The mods: a folder each (piney-mods).
    pub fn mods(&self) -> PathBuf {
        self.root.join("mods")
    }

    /// piney-apples's own choices (the save folder).
    pub fn launcher_config(&self) -> PathBuf {
        self.root.join("launcher.toml")
    }

    /// The file a game started by piney-apples keeps locked while it runs.
    pub fn game_lock(&self) -> PathBuf {
        self.root.join("playing.lock")
    }

    /// The file a build started by piney-apples keeps locked while it runs.
    pub fn build_lock(&self) -> PathBuf {
        self.root.join("building.lock")
    }
}

/// The build piney-build makes when not told where ([`Places::build`]).
pub fn build(region: Region) -> Option<PathBuf> {
    places().map(|p| p.build(region))
}

/// Where a disc image's port data lives ([`Places::image_data`]).
pub fn image_data(image: &Path) -> Option<PathBuf> {
    let len = std::fs::metadata(image).ok()?.len();
    let stem = image.file_stem()?.to_string_lossy().into_owned();
    places().map(|p| p.image_data(&stem, len))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |k| pairs.iter().find(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
    }

    /// A portable folder wins over `$PINEY_HOME`, which wins over the
    /// platform's folder.
    #[test]
    fn portable_then_env_then_platform() {
        let all = [("PINEY_HOME", "/ph"), ("HOME", "/home/u"), ("APPDATA", "C:/AD"), ("XDG_DATA_HOME", "")];
        let portable = Path::new("/apps/piney/piney-apples-data");
        assert_eq!(resolve(Some(portable), env(&all)), Some(portable.to_path_buf()));
        assert_eq!(resolve(None, env(&all)), Some(PathBuf::from("/ph")));
        let platform = resolve(None, env(&all[1..])).unwrap();
        let want = if cfg!(windows) {
            PathBuf::from("C:/AD/piney")
        } else if cfg!(target_os = "macos") {
            PathBuf::from("/home/u/Library/Application Support/piney")
        } else {
            PathBuf::from("/home/u/.local/share/piney")
        };
        assert_eq!(platform, want);
        assert_eq!(resolve(None, env(&[])), None);
    }

    /// The places are the ones piney-game and piney-build used before the
    /// resolver: `game`, `data/<stem>-<len>`, `memcard/slot1`, ...
    #[test]
    fn the_places() {
        let p = Places::new(PathBuf::from("/r"));
        assert_eq!(p.build(Region::America), Path::new("/r/game"));
        assert_eq!(p.build(Region::Japan), Path::new("/r/game-japan"));
        assert_eq!(p.image_data("infection", 0x1234), Path::new("/r/data/infection-1234"));
        assert_eq!(p.memory_card(), Path::new("/r/memcard/slot1"));
        assert_eq!(p.settings(), Path::new("/r/settings.toml"));
        assert_eq!(p.pad_logs(), Path::new("/r/padlogs"));
        assert_eq!(p.console_history(), Path::new("/r/console_history.txt"));
        assert_eq!(p.logs(), Path::new("/r/logs"));
        assert_eq!(p.discs(), Path::new("/r/discs.txt"));
        assert_eq!(p.game_lock(), Path::new("/r/playing.lock"));
        assert_eq!(p.build_lock(), Path::new("/r/building.lock"));
        assert_eq!(p.launcher_config(), Path::new("/r/launcher.toml"));
    }

    #[test]
    fn portable_beside_the_program() {
        let exe = Path::new("/games/piney/piney-apples");
        let want = Portable { program: exe.to_path_buf(), root: PathBuf::from("/games/piney/piney-apples-data") };
        assert_eq!(portable_with(exe, env(&[])), Some(want.clone()));
        // An empty $APPIMAGE is none.
        assert_eq!(portable_with(exe, env(&[("APPIMAGE", ""), ("APPDIR", "/games")])), Some(want));
    }

    /// In an AppImage the folder is beside the `.AppImage` file, and Play
    /// runs that file again, not the mounted executable.
    #[test]
    fn portable_beside_the_appimage() {
        let exe = Path::new("/tmp/.mount_pineyAb12/usr/bin/piney-apples");
        let image = "/home/deck/Downloads/piney-apples-0.1.0-x86_64.AppImage";
        let both = [("APPIMAGE", image), ("APPDIR", "/tmp/.mount_pineyAb12")];
        let got = portable_with(exe, env(&both)).unwrap();
        assert_eq!(got.program, Path::new(image));
        assert_eq!(got.root, Path::new("/home/deck/Downloads/piney-apples-data"));
        // A plain copy started from inside another AppImage keeps its own.
        let plain = Path::new("/games/piney/piney-apples");
        assert_eq!(portable_with(plain, env(&both)).unwrap().root, Path::new("/games/piney/piney-apples-data"));
        // $APPIMAGE without $APPDIR is not trusted.
        let lone = [("APPIMAGE", image)];
        assert_eq!(portable_with(exe, env(&lone)).unwrap().program, exe);
    }
}
