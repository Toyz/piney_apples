//! The launcher's own choices, kept in `launcher.toml` in the data folder:
//! the save folder, the memory card the game plays with (`--card`; by
//! default the data folder's `memcard/slot1`, its layout the game's), the
//! update check (on unless turned off, a version the player skipped), and
//! the region whose discs the Library shows.
//! A move to another folder copies the saves only into an empty folder and
//! never removes the old ones ([`plan`], [`copy_saves`]).

use std::path::{Path, PathBuf};

use piney_data::home::Places;
use piney_data::volume::Region;

/// The file's keys.
const SAVE_FOLDER: &str = "save_folder";
const CHECK_FOR_UPDATES: &str = "check_for_updates";
const SKIP_VERSION: &str = "skip_version";
const REGION: &str = "region";
/// [`REGION`]'s word for Japan; America is the default.
const JAPAN: &str = "japan";
/// Not the game's: a Real-ESRGAN upscale, by `UpscaleJob`
/// (`app::settings_page`'s texture upscale row).
const TEXTURE_UPSCALE: &str = "texture_upscale";
const TEXTURE_UPSCALE_SCALE: &str = "texture_upscale_scale";
/// [`TEXTURE_UPSCALE_SCALE`]'s allowed range.
pub const UPSCALE_SCALES: std::ops::RangeInclusive<u32> = 2..=4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Config {
    /// The save folder the player chose; None for the default.
    pub save_folder: Option<PathBuf>,
    /// Whether GitHub is asked for a newer release at start.
    pub check_for_updates: bool,
    /// A newer version the player chose not to be told of again.
    pub skip_version: Option<String>,
    /// Whose discs the Library shows, when the player has more than one
    /// region's.
    pub region: Region,
    /// Not the game's: whether the texture upscale row's controls are
    /// enabled (the upscale itself still wants its own "Upscale now").
    pub texture_upscale: bool,
    /// Not the game's: Real-ESRGAN's own `-s`, 2 to 4.
    pub texture_upscale_scale: u32,
}

impl Default for Config {
    fn default() -> Config {
        Config {
            save_folder: None,
            check_for_updates: true,
            skip_version: None,
            region: Region::America,
            texture_upscale: false,
            texture_upscale_scale: *UPSCALE_SCALES.start(),
        }
    }
}

impl Config {
    pub fn load(places: &Places) -> Config {
        let text = std::fs::read_to_string(places.launcher_config()).unwrap_or_default();
        Config::parse(&text)
    }

    pub fn parse(text: &str) -> Config {
        let value = |key: &str| {
            text.lines().map(str::trim).filter(|l| !l.starts_with('#')).find_map(|l| {
                let (k, v) = l.split_once('=')?;
                (k.trim() == key).then(|| v.trim().to_string())
            })
        };
        let string = |key: &str| value(key).and_then(|v| unquote(&v)).filter(|v| !v.is_empty());
        Config {
            save_folder: string(SAVE_FOLDER).map(PathBuf::from),
            check_for_updates: value(CHECK_FOR_UPDATES).is_none_or(|v| v != "false"),
            skip_version: string(SKIP_VERSION),
            region: match string(REGION).as_deref() {
                Some(JAPAN) => Region::Japan,
                _ => Region::America,
            },
            texture_upscale: value(TEXTURE_UPSCALE).is_some_and(|v| v == "true"),
            texture_upscale_scale: value(TEXTURE_UPSCALE_SCALE)
                .and_then(|v| v.parse().ok())
                .filter(|n| UPSCALE_SCALES.contains(n))
                .unwrap_or(*UPSCALE_SCALES.start()),
        }
    }

    pub fn text(&self) -> String {
        let mut t = String::from("# piney-apples's own choices (the game's options are in settings.toml).\n");
        if let Some(p) = &self.save_folder {
            t.push_str(&format!("{SAVE_FOLDER} = {}\n", quote(&p.display().to_string())));
        }
        if !self.check_for_updates {
            t.push_str(&format!("{CHECK_FOR_UPDATES} = false\n"));
        }
        if let Some(v) = &self.skip_version {
            t.push_str(&format!("{SKIP_VERSION} = {}\n", quote(v)));
        }
        if self.region == Region::Japan {
            t.push_str(&format!("{REGION} = {}\n", quote(JAPAN)));
        }
        if self.texture_upscale {
            t.push_str(&format!("{TEXTURE_UPSCALE} = true\n"));
        }
        if self.texture_upscale_scale != *UPSCALE_SCALES.start() {
            t.push_str(&format!("{TEXTURE_UPSCALE_SCALE} = {}\n", self.texture_upscale_scale));
        }
        t
    }

    pub fn store(&self, places: &Places) -> std::io::Result<()> {
        std::fs::create_dir_all(&places.root)?;
        std::fs::write(places.launcher_config(), self.text())
    }

    /// The memory card the game plays with.
    pub fn card(&self, places: &Places) -> PathBuf {
        self.save_folder.clone().unwrap_or_else(|| places.memory_card())
    }
}

/// A TOML basic string: backslashes and quotes escaped.
fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

fn unquote(s: &str) -> Option<String> {
    let inner = s.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        out.push(if c == '\\' { chars.next()? } else { c });
    }
    Some(out)
}

/// Whether `dir` can be made and written; why not.
pub fn writable(dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let probe = dir.join(".write-check");
    std::fs::write(&probe, b"").map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&probe);
    Ok(())
}

/// Whether a card folder holds anything (a save is a folder in it).
pub fn has_saves(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|e| !e.file_name().to_string_lossy().starts_with('.'))
}

/// What a change of save folder does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Nothing to carry over: the new folder is used at once.
    Switch,
    /// The old folder holds saves and the new one is empty: copy them, or not.
    OfferCopy,
    /// Both hold saves: nothing is copied or overwritten; the player
    /// chooses which folder the game uses.
    Both,
}

/// A move of the save folder from `from` to `to`, checked.
pub fn plan(from: &Path, to: &Path) -> Result<Plan, String> {
    if from == to {
        return Err("That is the save folder already.".into());
    }
    if to.starts_with(from) || from.starts_with(to) {
        return Err(format!(
            "{} and {} are one inside the other; choose a folder of its own.",
            to.display(),
            from.display()
        ));
    }
    writable(to).map_err(|e| format!("piney apples cannot write to {} ({e}). Choose another folder.", to.display()))?;
    Ok(match (has_saves(from), has_saves(to)) {
        (false, _) => Plan::Switch,
        (true, false) => Plan::OfferCopy,
        (true, true) => Plan::Both,
    })
}

/// The saves in `from` copied into `to`, which must hold none; `from` is
/// left as it was. The count of files copied.
pub fn copy_saves(from: &Path, to: &Path) -> std::io::Result<usize> {
    if has_saves(to) {
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "the new folder already holds saves"));
    }
    copy_tree(from, to)
}

fn copy_tree(from: &Path, to: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(to)?;
    let mut n = 0;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        let dst = to.join(e.file_name());
        if e.file_type()?.is_dir() {
            n += copy_tree(&e.path(), &dst)?;
        } else {
            std::fs::copy(e.path(), &dst)?;
            n += 1;
        }
    }
    Ok(n)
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
    fn the_file_round_trips() {
        let dir = scratch("piney-launcher-config-test");
        let places = Places::new(dir.clone());
        assert_eq!(Config::load(&places), Config::default());
        assert_eq!(Config::default().card(&places), places.memory_card());
        let c = Config { save_folder: Some(PathBuf::from(r#"/syncs/my "saves"\dot hack"#)), ..Config::default() };
        c.store(&places).unwrap();
        assert_eq!(Config::load(&places), c);
        assert_eq!(c.card(&places), PathBuf::from(r#"/syncs/my "saves"\dot hack"#));
        assert_eq!(Config::parse("# nothing\nsave_folder = \"\"\n"), Config::default());
        assert!(Config::default().check_for_updates);
        let quiet = Config {
            check_for_updates: false,
            skip_version: Some("0.1.1".into()),
            region: Region::Japan,
            ..Config::default()
        };
        quiet.store(&places).unwrap();
        assert_eq!(Config::load(&places), quiet);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_move_copies_never_overwrites_never_removes() {
        let dir = scratch("piney-launcher-saves-test");
        let (old, new, full) = (dir.join("old"), dir.join("new"), dir.join("full"));
        std::fs::create_dir_all(&old).unwrap();
        // Nothing to carry: switch at once (the new folder is made).
        assert_eq!(plan(&old, &new), Ok(Plan::Switch));
        assert!(new.is_dir());
        let save = old.join("BASLUS-20267").join("dhdata01");
        std::fs::create_dir_all(save.parent().unwrap()).unwrap();
        std::fs::write(&save, b"old save").unwrap();
        assert_eq!(plan(&old, &new), Ok(Plan::OfferCopy));
        assert_eq!(copy_saves(&old, &new).unwrap(), 1);
        assert_eq!(std::fs::read(new.join("BASLUS-20267/dhdata01")).unwrap(), b"old save");
        assert_eq!(std::fs::read(&save).unwrap(), b"old save");
        // A folder with saves of its own is left alone.
        std::fs::create_dir_all(full.join("BASLUS-20267")).unwrap();
        std::fs::write(full.join("BASLUS-20267/dhdata01"), b"theirs").unwrap();
        assert_eq!(plan(&old, &full), Ok(Plan::Both));
        assert!(copy_saves(&old, &full).is_err());
        assert_eq!(std::fs::read(full.join("BASLUS-20267/dhdata01")).unwrap(), b"theirs");
        // The same folder, one inside the other, or one not writable.
        assert!(plan(&old, &old).is_err());
        assert!(plan(&old, &old.join("inner")).is_err());
        let file = dir.join("a-file");
        std::fs::write(&file, b"x").unwrap();
        assert!(plan(&old, &file.join("saves")).unwrap_err().contains("cannot write"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
