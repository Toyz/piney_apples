//! `mod.toml`: what a mod says of itself, its rules and their settings
//! (docs/port/mods.md, "The manifest"). A name it does not know is refused,
//! so a slip of the pen is said and not passed over.

use std::path::{Component, Path};

use piney_rules::{Choice, Kind, Setting};
use serde::Deserialize;

use crate::{API, Fault, MANIFEST, SOUNDS, TEXT, TEXTURES};

/// The largest a manifest or a script may be.
pub(crate) const LARGEST: u64 = 1 << 20;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Said {
    api: u32,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub about: String,
    #[serde(default)]
    pub rule: Vec<SaidRule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidRule {
    pub id: String,
    pub name: String,
    pub about: String,
    pub script: String,
    /// On until the player says otherwise.
    #[serde(default)]
    pub on: bool,
    /// It makes the game easier than it was made.
    #[serde(default)]
    pub cheat: bool,
    /// Its saved state goes on into the next volume.
    #[serde(default)]
    pub carries: bool,
    #[serde(default)]
    pub setting: Vec<SaidSetting>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidSetting {
    name: String,
    label: String,
    help: String,
    switch: Option<bool>,
    number: Option<SaidNumber>,
    choice: Option<Vec<SaidChoice>>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaidNumber {
    default: i64,
    from: i64,
    to: i64,
    #[serde(default = "one")]
    step: i64,
}

fn one() -> i64 {
    1
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaidChoice {
    name: String,
    label: String,
}

/// Only the API's number, read before the rest: a later one may say things
/// this program does not know.
#[derive(Deserialize)]
struct SaidApi {
    api: u32,
}

/// The manifest of the mod in `dir`.
pub(crate) fn read(dir: &Path) -> Result<Said, Fault> {
    let text = text_of(dir, MANIFEST)?;
    let fault = |e: toml::de::Error| {
        let line = e.span().map(|s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        let at = line.map(|n| format!("line {n}: ")).unwrap_or_default();
        Fault::Manifest(format!("{at}{}", e.message()))
    };
    let api: SaidApi = toml::from_str(&text).map_err(fault)?;
    if api.api > API {
        return Err(Fault::Newer(api.api));
    }
    let said: Said = toml::from_str(&text).map_err(fault)?;
    if said.api == 0 {
        return Err(Fault::Manifest(format!("api is {API}, not 0")));
    }
    if said.rule.is_empty() && ![TEXTURES, SOUNDS, TEXT].iter().any(|own| dir.join(own).is_dir()) {
        return Err(Fault::Manifest(format!(
            "it has no [[rule]], and the mod no {TEXTURES}, {SOUNDS} or {TEXT} folder"
        )));
    }
    Ok(said)
}

/// The text of `file` in the mod's folder.
pub(crate) fn text_of(dir: &Path, file: &str) -> Result<String, Fault> {
    let path = Path::new(file);
    if path.components().next().is_none() || !path.components().all(|c| matches!(c, Component::Normal(_))) {
        return Err(Fault::Outside(file.into()));
    }
    let path = dir.join(path);
    let fault = |why| Fault::File { file: file.into(), why };
    if std::fs::metadata(&path).map_err(fault)?.len() > LARGEST {
        return Err(Fault::Large { file: file.into() });
    }
    std::fs::read_to_string(&path).map_err(fault)
}

/// Text the registry holds for as long as the program runs.
pub(crate) fn kept(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

impl SaidSetting {
    pub(crate) fn kept(self, rule: &str) -> Result<Setting, Fault> {
        let kind = match (self.switch, self.number, self.choice) {
            (Some(on), None, None) => Kind::Switch(on),
            (None, Some(n), None) => Kind::Number { default: n.default, from: n.from, to: n.to, step: n.step },
            (None, None, Some(all)) => {
                let all: Vec<Choice> =
                    all.into_iter().map(|c| Choice { name: kept(c.name), label: kept(c.label) }).collect();
                Kind::Choice(Vec::leak(all))
            }
            _ => return Err(Fault::Setting { rule: rule.into(), setting: self.name }),
        };
        Ok(Setting { name: kept(self.name), label: kept(self.label), help: kept(self.help), kind })
    }
}
