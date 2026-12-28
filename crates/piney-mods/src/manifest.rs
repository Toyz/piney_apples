//! `mod.toml`: what a mod says of itself, its rules and their settings
//! (docs/port/mods.md, "The manifest"). A name it does not know is refused,
//! so a slip of the pen is said and not passed over.

use std::path::{Component, Path};

use piney_rules::{Choice, Kind, Manifest, Setting};
use serde::Deserialize;

use crate::{API, Fault, MANIFEST};

/// The largest a manifest or a script may be.
pub(crate) const LARGEST: u64 = 1 << 20;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Said {
    api: u32,
    /// What other mods call it; its folder's name if it says none.
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub about: String,
    /// The mods it does not work without.
    #[serde(default)]
    pub needs: Vec<Need>,
    /// Those it comes after where they are there.
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub rule: Vec<SaidRule>,
}

/// A mod another needs, and the version it wants at the least: `bank`, or
/// `bank >= 1.2`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub(crate) struct Need {
    pub id: String,
    pub least: Option<String>,
}

impl TryFrom<String> for Need {
    type Error = String;

    fn try_from(said: String) -> Result<Need, String> {
        let (id, least) = match said.split_once(">=") {
            Some((id, least)) => (id.trim(), Some(least.trim())),
            None => (&said[..], None),
        };
        let number = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        if id.contains(['<', '>', '=']) || least.is_some_and(|v| !v.split('.').all(number)) {
            return Err(format!("{said:?} is neither a mod's id nor one with a version, \"its-id >= 1.2\""));
        }
        Ok(Need { id: id.into(), least: least.map(Into::into) })
    }
}

/// A mod's version by its numbers: 1.10 is later than 1.9, and 1.2.0 is 1.2.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Version(Vec<u64>);

impl Version {
    /// The numbers `said` begins with. `1.2-beta` is 1.2, and one that begins
    /// with none is before every other.
    pub fn of(said: &str) -> Version {
        let mut all = Vec::new();
        for part in said.trim_start_matches('v').split('.') {
            let rest = part.trim_start_matches(|c: char| c.is_ascii_digit());
            let Ok(n) = part[..part.len() - rest.len()].parse() else { break };
            all.push(n);
            if !rest.is_empty() {
                break;
            }
        }
        all.truncate(all.iter().rposition(|&n| n != 0).map_or(0, |last| last + 1));
        Version(all)
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SaidRule {
    pub id: String,
    pub name: String,
    pub about: String,
    pub script: String,
    /// On until the player says otherwise: so a mod put into the folder is,
    /// if it says nothing.
    pub on: Option<bool>,
    /// It makes the game easier than it was made.
    #[serde(default)]
    pub cheat: bool,
    /// Its saved state goes on into the next volume.
    #[serde(default)]
    pub carries: bool,
    /// The functions of its script that other rules may call.
    #[serde(default)]
    pub offers: Vec<String>,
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
    parsed(&text_of(dir, MANIFEST)?)
}

/// What the manifest `text` says.
pub(crate) fn parsed(text: &str) -> Result<Said, Fault> {
    let fault = |e: toml::de::Error| {
        let line = e.span().map(|s| text[..s.start.min(text.len())].matches('\n').count() + 1);
        let at = line.map(|n| format!("line {n}: ")).unwrap_or_default();
        Fault::Manifest(format!("{at}{}", e.message()))
    };
    let api: SaidApi = toml::from_str(text).map_err(fault)?;
    if api.api > API {
        return Err(Fault::Newer(api.api));
    }
    let said: Said = toml::from_str(text).map_err(fault)?;
    if said.api == 0 {
        return Err(Fault::Manifest(format!("api is {API}, not 0")));
    }
    let word = |id: &String| !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
    if let Some(id) = said.id.as_ref().filter(|id| !word(id)) {
        return Err(Fault::Manifest(format!("its id, {id:?}, is letters, digits, - and _ only")));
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

impl SaidRule {
    /// What the registry is told of it, its hooks still to be found; `folder`
    /// if its mod is one of the player's folder.
    pub(crate) fn kept(self, folder: bool) -> Result<&'static mut Manifest, Fault> {
        let id = kept(self.id);
        let settings = self.setting.into_iter().map(|s| s.kept(id)).collect::<Result<Vec<_>, _>>()?;
        Ok(Box::leak(Box::new(Manifest {
            id,
            name: kept(self.name),
            about: kept(self.about),
            on_by_default: self.on.unwrap_or(folder),
            cheat: self.cheat,
            carries: self.carries,
            hooks: &[],
            settings: Vec::leak(settings),
        })))
    }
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
