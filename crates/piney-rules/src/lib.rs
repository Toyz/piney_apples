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
mod air;
mod areas;
mod book;
pub mod bundled;
pub mod carry;
pub mod chance;
mod character;
mod error;
pub mod ground;
pub mod happened;
pub mod harm;
pub mod haven;
pub mod healing;
pub mod hook;
pub mod mail;
pub mod menu;
mod others;
pub mod put;
pub mod ranch;
pub mod scenery;
pub mod screen;
mod setting;
pub mod sidecar;
pub mod sign;
pub mod sound;
pub mod town_map;
pub mod walkers;

use std::collections::BTreeMap;
use std::sync::{Arc, PoisonError, RwLock};

pub use action::{Action, Breakable, Drawn, Look, Note, Order, Paint, Way};
pub use air::Air;
pub use book::{Book, Deed, Json, Legacy, State};
pub use character::{Character, Worn};
pub use error::RuleError;
pub use hook::{Hook, HookKind};
pub use mail::{MailId, MailText, Reply};
pub use others::Others;
pub use piney_data::area::plan as area;
pub use piney_data::save::{Class, SaveData, Stat};
pub use piney_data::volume::Volume;
pub use put::{Circle, Met, Point, Stand};
use scenery::Landmark;
use serde::{Deserialize, Serialize};
pub use setting::{Choice, Kind, Setting, Value};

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
    /// It makes the game easier than it was made: listed apart from the
    /// others, so that no one takes it for a setting of the game's.
    pub cheat: bool,
    pub carries: bool,
    pub hooks: &'static [HookKind],
    pub settings: &'static [Setting],
}

impl Manifest {
    /// Its id is one word, and every setting has a name of its own, one word
    /// too, and takes its default.
    fn check(&self) -> Result<(), RuleError> {
        if !setting::is_word(self.id) {
            return Err(RuleError::BadId(self.id));
        }
        let sound = |(i, s): (usize, &Setting)| s.is_sound() && self.settings[..i].iter().all(|o| o.name != s.name);
        match self.settings.iter().enumerate().find(|&s| !sound(s)) {
            Some((_, s)) => Err(RuleError::BadSetting { rule: self.id, setting: s.name }),
            None => Ok(()),
        }
    }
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

    /// Setting `name` of rule `m`: given and one it takes, else its default;
    /// None for a setting the rule does not have.
    pub fn setting(&self, m: &Manifest, name: &str) -> Option<Value> {
        m.settings.iter().find(|s| s.name == name).map(|s| self.value(m, s))
    }

    /// Setting `s` of rule `m`, as [`Config::setting`] has it.
    pub fn value(&self, m: &Manifest, s: &Setting) -> Value {
        let given = self.settings.get(m.id).and_then(|of| of.get(s.name)).filter(|v| s.kind.takes(v));
        given.cloned().unwrap_or_else(|| s.kind.default_value())
    }

    /// The name and the value a settings file has for what `line` sets: a
    /// rule line as [`Config::apply_line`] takes it.
    pub fn kept(line: &str) -> Option<(String, String)> {
        match line.split_whitespace().collect::<Vec<_>>()[..] {
            ["rule", id, v] => Some((format!("rule.{id}"), v.into())),
            ["rule", id, name, v] => Some((format!("rule.{id}.{name}"), v.into())),
            _ => None,
        }
    }

    /// The console's and the pad log's line for rule `id`'s switch.
    pub fn line(id: &str, on: bool) -> String {
        format!("rule {id} {}", Value::Bool(on))
    }

    /// A `rule ID on|off` or `rule ID SETTING VALUE` line applied; what it
    /// set, or why not. `rule ID` alone says how the rule is set.
    pub fn apply_line(&mut self, line: &str) -> Result<String, RuleError> {
        let w: Vec<&str> = line.split_whitespace().collect();
        let (Some(&"rule"), Some(&id)) = (w.first(), w.get(1)) else { return Err(RuleError::Usage) };
        let rule = find(id).ok_or_else(|| RuleError::NoRule(id.to_string()))?;
        let m = rule.manifest();
        match w[2..] {
            [v] => match Value::parse(v) {
                Value::Bool(on) => {
                    self.on.insert(m.id.to_string(), on);
                    Ok(Config::line(m.id, on))
                }
                _ => Err(RuleError::Usage),
            },
            [name, v] => {
                let s = m
                    .settings
                    .iter()
                    .find(|s| s.name == name)
                    .ok_or_else(|| RuleError::NoSetting { rule: m.id, setting: name.to_string() })?;
                let v = Value::parse(v);
                if !s.kind.takes(&v) {
                    return Err(RuleError::BadValue { rule: m.id, setting: s.name, takes: &s.kind });
                }
                let said = format!("rule {id} {name} {v}");
                self.settings.entry(m.id.to_string()).or_default().insert(name.to_string(), v);
                Ok(said)
            }
            [] => Ok(self.describe_one(m)),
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
                let now = self.value(m, s);
                if before.is_none_or(|b| b.value(m, s) != now) {
                    out.push(format!("rule {} {} {now}", m.id, s.name));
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
                let own: String = m.settings.iter().map(|s| format!(" {}={}", s.name, self.value(m, s))).collect();
                let cheat = if m.cheat { " (a cheat)" } else { "" };
                format!("{} {}{own}  {}{cheat}", m.id, Value::Bool(self.is_on(m)), m.about)
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Rule `m`'s switch, then a line per setting: its value, what it takes
    /// and what it does.
    fn describe_one(&self, m: &Manifest) -> String {
        let own = m.settings.iter().map(|s| format!("\n  {} {} ({}): {}", s.name, self.value(m, s), s.kind, s.help));
        Config::line(m.id, self.is_on(m)) + &own.collect::<String>()
    }
}

/// What a rule sees beside a hook's view: the volume, whether it is on
/// (a rule off still hears the hooks while it has something under way,
/// [`State::running`]), the save and its settings.
pub struct Cx<'a> {
    pub volume: Volume,
    pub on: bool,
    /// The player's save as it is now. What a rule asks for it gives by an
    /// action, never by a hand of its own.
    pub save: &'a SaveData,
    /// The frames since power-on.
    pub frame: u32,
    /// Who is in the party, Kite first, and where each stands; none before a
    /// place is played in.
    pub party: &'a [i32],
    pub stands: &'a [Stand],
    /// Where the people the rules have put here stand.
    pub people: &'a [Met],
    /// The town, the field or the floor the party is in; none on the desktop and
    /// before play begins.
    pub place: Option<hook::Place>,
    /// The way into the field's dungeon; none where there is no such thing.
    pub entrance: Option<Point>,
    /// The statue of the dungeon; none elsewhere, nor in one without.
    pub idol: Option<hook::Idol>,
    /// What the game has standing in the field; none anywhere else.
    pub scenery: &'a Arc<[Landmark]>,
    /// How much of an item anyone can carry, as every rule has it.
    pub limits: &'a [(String, carry::Limit)],
    /// The other rules, to ask something of one ([`Rule::offers`]).
    pub others: &'a Arc<Others>,
    /// The rule's own.
    pub manifest: &'static Manifest,
    /// The switches and settings of every rule.
    pub config: &'a Config,
}

impl Cx<'_> {
    /// One of the rule's own settings ([`Config::setting`]).
    pub fn setting(&self, name: &str) -> Option<Value> {
        let v = self.config.setting(self.manifest, name);
        debug_assert!(v.is_some(), "{} has no setting {name}", self.manifest.id);
        v
    }

    /// The room `member` has for item `id` of `cat`.
    pub fn room_for(&self, member: i32, cat: i32, id: i32) -> carry::Room {
        carry::room(self.limits, self.save, (member, cat, id))
    }

    /// Whether the switch `name` is on.
    pub fn switch(&self, name: &str) -> bool {
        self.setting(name) == Some(Value::Bool(true))
    }

    /// The number `name`; 0 for a setting that is none.
    pub fn number(&self, name: &str) -> i64 {
        if let Some(Value::Int(n)) = self.setting(name) { n } else { 0 }
    }

    /// The name of what is chosen at `name`; empty for a setting that is no
    /// choice.
    pub fn choice(&self, name: &str) -> String {
        if let Some(Value::Word(w)) = self.setting(name) { w } else { String::new() }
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

    /// The functions it has for other rules, by name ([`Others::call`]).
    fn offers(&self) -> &[String] {
        &[]
    }

    /// One of those, called in the middle of another rule's hook with
    /// `given`: its answer and what it does, or in words why it cannot.
    fn answer(
        &self,
        _cx: &Cx<'_>,
        name: &str,
        _given: &serde_json::Value,
        _state: &mut State,
    ) -> Result<(serde_json::Value, Vec<Action>), String> {
        Err(format!("there is no {name}"))
    }

    /// A save loaded with an older port's data that is the rule's now
    /// ([`Legacy`]): taken into its state, or claimed ([`Action::Claim`]).
    /// Called on or off: it moves data, it never changes play.
    fn migrate(&self, _legacy: &Legacy, _state: &mut State) -> Vec<Action> {
        Vec::new()
    }
}

/// Rules registered beside the bundled ones (a host's, a test's).
static REGISTERED: RwLock<Vec<&'static dyn Rule>> = RwLock::new(Vec::new());

/// A rule added to the registry, as [`register_all`] does.
pub fn register(rule: &'static dyn Rule) -> Result<(), RuleError> {
    register_all(&[rule])
}

/// Rules added to the registry in this order, or none of them: refused when
/// an id is taken or is no word, or a setting could not be set.
pub fn register_all(rules: &[&'static dyn Rule]) -> Result<(), RuleError> {
    replace(&[], rules)
}

/// `rules` in the place of the registered ones with the ids `were`, at the
/// end if there are none, or nothing changed: refused as [`register_all`] is.
/// What a book remembers for an id stays; see [`Book::rules_replaced`].
pub fn replace(were: &[&str], rules: &[&'static dyn Rule]) -> Result<(), RuleError> {
    let mut registered = REGISTERED.write().unwrap_or_else(PoisonError::into_inner);
    let goes = |r: &&'static dyn Rule| were.contains(&r.manifest().id);
    let stay = bundled::ALL.iter().chain(registered.iter().filter(|r| !goes(r)));
    let mut ids: Vec<&str> = stay.map(|r| r.manifest().id).collect();
    for m in rules.iter().map(|r| r.manifest()) {
        m.check()?;
        if ids.contains(&m.id) {
            return Err(RuleError::Taken(m.id));
        }
        ids.push(m.id);
    }
    let at = registered.iter().position(goes).unwrap_or(registered.len());
    registered.retain(|r| !goes(r));
    registered.splice(at..at, rules.iter().copied());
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
        assert_eq!(c.apply_line("rule dungeons_remember").unwrap(), "rule dungeons_remember on");
        assert_eq!(Config::line("old_worlds", false), "rule old_worlds off");
        assert!(c.describe().lines().any(|l| l.starts_with("dungeons_remember on")));
    }

    #[test]
    fn a_rules_settings_are_set_said_and_logged() {
        let hints = &bundled::upgrade_hints::MANIFEST;
        let mut c = Config::default();
        assert_eq!(c.setting(hints, "by"), Some(Value::Word("level".into())), "the first is the default");
        let before = c.clone();
        assert_eq!(c.apply_line("rule upgrade_hints by stats").unwrap(), "rule upgrade_hints by stats");
        assert_eq!(c.apply_line("rule upgrade_hints lists off").unwrap(), "rule upgrade_hints lists off");
        assert_eq!(c.lines_since(Some(&before)), ["rule upgrade_hints by stats", "rule upgrade_hints lists off"]);
        let e = c.apply_line("rule upgrade_hints by luck").unwrap_err();
        assert_eq!(e.to_string(), "upgrade_hints by takes level or stats");
        assert_eq!(c.setting(hints, "by"), Some(Value::Word("stats".into())), "a refused line changes nothing");
        let said = c.apply_line("rule upgrade_hints").unwrap();
        assert!(said.starts_with("rule upgrade_hints off\n  by stats (level or stats): "), "{said}");
        // A value it no longer takes, from an older file: the default.
        c.settings.get_mut("upgrade_hints").unwrap().insert("by".into(), Value::Int(3));
        assert_eq!(c.setting(hints, "by"), Some(Value::Word("level".into())));
    }

    /// A rule put in another's place is reached where that was, and what the
    /// old one had asked for goes once a book is told.
    #[test]
    fn rules_take_the_place_of_others() {
        struct Named(Manifest);
        impl Rule for Named {
            fn manifest(&self) -> &'static Manifest {
                Box::leak(Box::new(Manifest { ..self.0 }))
            }
            fn hook(&self, _: &Cx<'_>, _: &Hook, _: &mut State) -> Vec<Action> {
                vec![Action::Air(Air { near: Some(1), ..Air::default() })]
            }
        }
        let named = |id| -> &'static dyn Rule {
            let hooks = &[HookKind::StoryEnded];
            let m = Manifest {
                id,
                name: id,
                about: id,
                on_by_default: false,
                cheat: false,
                carries: false,
                hooks,
                settings: &[],
            };
            Box::leak(Box::new(Named(m)))
        };
        let ours = || ids().into_iter().filter(|id| id.starts_with("place_")).collect::<Vec<_>>();
        register_all(&["place_a", "place_b", "place_c"].map(named)).unwrap();
        replace(&["place_b"], &["place_d", "place_b"].map(named)).unwrap();
        assert_eq!(ours(), ["place_a", "place_d", "place_b", "place_c"]);
        for taken in ["place_a", "old_worlds"] {
            assert!(matches!(replace(&["place_b"], &[named(taken)]), Err(RuleError::Taken(_))), "{taken}");
        }
        assert_eq!(ours().len(), 4, "refused, and nothing changed");

        let (mut book, mut config) = (Book::default(), Config::none_on());
        config.apply_line("rule place_b on").unwrap();
        book.configure(&config);
        let ended = Hook::StoryEnded(hook::StoryEnded { event: 1, at: None });
        book.hook(Volume::Inf, &ended, &mut piney_data::save::SaveData::new());
        assert_ne!(book.air(), Air::default());
        replace(&["place_b"], &[named("place_b")]).unwrap();
        book.rules_replaced();
        assert_ne!(book.air(), Air::default(), "it is still there");
        replace(&["place_a", "place_b", "place_c", "place_d"], &[]).unwrap();
        book.rules_replaced();
        assert_eq!((book.air(), ours()), (Air::default(), vec![]));
    }

    #[test]
    fn every_bundled_rules_settings_can_be_set() {
        for r in bundled::ALL {
            r.manifest().check().unwrap();
        }
    }
}
