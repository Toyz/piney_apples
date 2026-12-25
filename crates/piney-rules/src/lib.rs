//! Not the game's: rules that may change play (docs/port/rules.md). The
//! port's game code asks the rules at fixed points, the hooks: each hands
//! a plain data view of what happened ([`Hook`]) and takes back actions
//! ([`Action`]), never a reference into the game. A rule is registered by
//! id, has its own settings, and is on or off ([`Config`]); its state is
//! kept by the port per rule id ([`Book`]): in the save's sidecar, in save
//! states and the rewind, and so in what a pad log replays. With no rule on
//! a hook changes nothing at all.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

mod action;
mod book;
pub mod bundled;
mod error;
pub mod hook;
pub mod mail;
pub mod sidecar;

use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

pub use action::{Action, Breakable, Drawn, Look, Order};
pub use book::{Book, Json, Legacy, State};
pub use error::RuleError;
pub use hook::{Hook, HookKind};
pub use mail::{MailId, MailText, Reply};
pub use piney_data::volume::Volume;
use serde::{Deserialize, Serialize};

/// A rule's own setting's value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    Bool(bool),
    Int(i64),
}

impl Value {
    /// `on`, `off`, `true`, `false` or a whole number, as a settings line
    /// or the console writes it.
    pub fn parse(s: &str) -> Option<Value> {
        match s {
            "on" | "true" => Some(Value::Bool(true)),
            "off" | "false" => Some(Value::Bool(false)),
            n => n.parse().ok().map(Value::Int),
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Bool(true) => f.write_str("on"),
            Value::Bool(false) => f.write_str("off"),
            Value::Int(n) => write!(f, "{n}"),
        }
    }
}

/// One of a rule's own settings: its name, its default, what it does.
#[derive(Debug)]
pub struct Setting {
    pub name: &'static str,
    pub default: Value,
    pub help: &'static str,
}

/// What a rule is: its id (the key of its state, its settings and its
/// switch), its name and line for the Settings page, whether it is on by
/// default, whether its saved state goes on with a save carried into the
/// next volume (CONVERT), the hooks it listens to and its own settings.
#[derive(Debug)]
pub struct Manifest {
    pub id: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub on_by_default: bool,
    pub carries: bool,
    pub hooks: &'static [HookKind],
    pub settings: &'static [Setting],
}

/// Which rules are on and their settings, as the player's settings give
/// them: a rule not named takes its manifest's default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Config {
    pub on: BTreeMap<String, bool>,
    pub settings: BTreeMap<String, BTreeMap<String, Value>>,
}

impl Config {
    /// Every rule off: the game as the PS2 plays it (a check against the
    /// game's own recordings).
    pub fn none_on() -> Config {
        Config { on: all().iter().map(|r| (r.manifest().id.to_string(), false)).collect(), ..Config::default() }
    }

    pub fn is_on(&self, m: &Manifest) -> bool {
        self.on.get(m.id).copied().unwrap_or(m.on_by_default)
    }

    /// Setting `name` of rule `m`: given, else its default; None for a
    /// setting the rule does not have.
    pub fn setting(&self, m: &Manifest, name: &str) -> Option<Value> {
        let def = m.settings.iter().find(|s| s.name == name)?;
        Some(self.settings.get(m.id).and_then(|s| s.get(name)).copied().unwrap_or(def.default))
    }

    /// The console's and the pad log's line for rule `id`'s switch.
    pub fn line(id: &str, on: bool) -> String {
        format!("rule {id} {}", Value::Bool(on))
    }

    /// A `rule ID on|off` or `rule ID SETTING VALUE` line applied; what it
    /// set, or why not.
    pub fn apply_line(&mut self, line: &str) -> Result<String, RuleError> {
        let w: Vec<&str> = line.split_whitespace().collect();
        let (Some(&"rule"), Some(&id)) = (w.first(), w.get(1)) else { return Err(RuleError::Usage) };
        let rule = find(id).ok_or_else(|| RuleError::NoRule(id.to_string()))?;
        let m = rule.manifest();
        match w[2..] {
            [v] => match Value::parse(v) {
                Some(Value::Bool(on)) => {
                    self.on.insert(m.id.to_string(), on);
                    Ok(Config::line(m.id, on))
                }
                _ => Err(RuleError::Usage),
            },
            [name, v] => {
                let def = m
                    .settings
                    .iter()
                    .find(|s| s.name == name)
                    .ok_or_else(|| RuleError::NoSetting { rule: m.id, setting: name.to_string() })?;
                let v = Value::parse(v)
                    .filter(|v| std::mem::discriminant(v) == std::mem::discriminant(&def.default))
                    .ok_or(RuleError::BadValue { rule: m.id, setting: def.name, like: def.default })?;
                self.settings.entry(m.id.to_string()).or_default().insert(name.to_string(), v);
                Ok(format!("rule {id} {name} {v}"))
            }
            [] => Ok(format!("rule {id} {}", Value::Bool(self.is_on(m)))),
            _ => Err(RuleError::Usage),
        }
    }

    /// The `rule` lines that take `before` to these switches and settings
    /// (every rule's when there is no `before`): a pad log's record of
    /// the rules a run played under.
    pub fn lines_since(&self, before: Option<&Config>) -> Vec<String> {
        let mut out = Vec::new();
        for r in all() {
            let m = r.manifest();
            if before.is_none_or(|b| b.is_on(m) != self.is_on(m)) {
                out.push(Config::line(m.id, self.is_on(m)));
            }
            for s in m.settings {
                let now = self.setting(m, s.name);
                if before.is_none_or(|b| b.setting(m, s.name) != now) {
                    out.push(format!("rule {} {} {}", m.id, s.name, now.unwrap_or(s.default)));
                }
            }
        }
        out
    }

    /// Every rule's line, as `rules` lists them: on or off and its
    /// settings.
    pub fn describe(&self) -> String {
        all()
            .iter()
            .map(|r| {
                let m = r.manifest();
                let own: Vec<String> = m
                    .settings
                    .iter()
                    .map(|s| format!(" {}={}", s.name, self.setting(m, s.name).unwrap_or(s.default)))
                    .collect();
                format!("{} {}{}  {}", m.id, Value::Bool(self.is_on(m)), own.concat(), m.about)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// What a rule sees beside a hook's view: the volume, whether it is on
/// (a rule off still hears the hooks while it has something under way,
/// [`State::running`]) and its settings.
pub struct Cx<'a> {
    pub volume: Volume,
    pub on: bool,
    manifest: &'static Manifest,
    config: &'a Config,
}

impl Cx<'_> {
    /// One of the rule's own settings ([`Config::setting`]).
    pub fn setting(&self, name: &str) -> Option<Value> {
        self.config.setting(self.manifest, name)
    }
}

/// A rule. It keeps nothing of its own between calls: everything it
/// remembers is its [`State`], which the port keeps and hands back, so a
/// rule behind another host (WASM, a script) has the same shape: a view
/// and the state in, the state and actions out.
pub trait Rule: Sync + Send {
    fn manifest(&self) -> &'static Manifest;

    /// A hook it listens to: what it does about it.
    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action>;

    /// A save loaded with an older port's data that is the rule's now
    /// ([`Legacy`]): taken into its state, or claimed ([`Action::Claim`]).
    /// Called on or off: it moves data, it never changes play.
    fn migrate(&self, _legacy: &Legacy, _state: &mut State) -> Vec<Action> {
        Vec::new()
    }
}

/// Rules registered beside the bundled ones (a host's, a test's).
static REGISTERED: RwLock<Vec<&'static dyn Rule>> = RwLock::new(Vec::new());

/// A rule added to the registry; refused when its id is taken.
pub fn register(rule: &'static dyn Rule) -> Result<(), RuleError> {
    let id = rule.manifest().id;
    if find(id).is_some() {
        return Err(RuleError::Taken(id));
    }
    REGISTERED.write().unwrap_or_else(PoisonError::into_inner).push(rule);
    Ok(())
}

/// Every rule, the bundled ones first, in the order hooks reach them.
pub fn all() -> Vec<&'static dyn Rule> {
    let more = REGISTERED.read().unwrap_or_else(PoisonError::into_inner);
    bundled::ALL.iter().copied().chain(more.iter().copied()).collect()
}

/// The rule `id`.
pub fn find(id: &str) -> Option<&'static dyn Rule> {
    all().into_iter().find(|r| r.manifest().id == id)
}

fn ids() -> Vec<&'static str> {
    all().iter().map(|r| r.manifest().id).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_set_switches_and_settings() {
        let mut c = Config::default();
        let dr = &bundled::dungeons_remember::MANIFEST;
        assert!(!c.is_on(dr) && c.is_on(&bundled::old_worlds::MANIFEST), "the defaults");
        assert_eq!(c.apply_line("rule dungeons_remember on").unwrap(), "rule dungeons_remember on");
        assert!(c.is_on(dr));
        assert!(c.apply_line("rule nothing on").is_err());
        assert!(c.apply_line("rule dungeons_remember speed 3").is_err(), "no such setting");
        assert!(c.apply_line("rule dungeons_remember maybe").is_err());
        assert_eq!(Config::line("old_worlds", false), "rule old_worlds off");
        assert!(c.describe().lines().any(|l| l.starts_with("dungeons_remember on")));
    }
}
