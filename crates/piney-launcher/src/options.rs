//! The Settings page's game settings: piney-game's one table
//! (`piney_game::settings`), read from and written to the `settings.toml`
//! the game reads, by the same code. A change writes its one line; the
//! game's own lines and a player's notes stay as they were. The Mods
//! page's switches and settings are the file's `rule.` lines.

use std::path::PathBuf;

use piney_game::settings::{Key, Section, Settings, TABLE, Value};
use piney_rules::Manifest;

pub struct Options {
    pub path: PathBuf,
    /// What the file gives; the rest take their defaults.
    pub file: Settings,
    /// The rules' switches and settings the file gives.
    pub rules: piney_rules::Config,
}

impl Options {
    /// The file at `path` (none yet: every default).
    pub fn load(path: PathBuf) -> Options {
        let file = Settings::load(&path).unwrap_or_default();
        let text = std::fs::read_to_string(&path).unwrap_or_default();
        Options { path, file, rules: piney_game::settings::rule_lines(&text) }
    }

    /// Rule `m` switched on or off and written.
    pub fn set_rule(&mut self, m: &Manifest, on: bool) -> std::io::Result<()> {
        self.rules.on.insert(m.id.to_string(), on);
        let line = (format!("rule.{}", m.id), Some(piney_rules::Value::Bool(on).to_string()));
        piney_game::settings::store_rules(&self.path, &[line])
    }

    /// Rule `m`'s setting `name` set to `v` and written.
    pub fn set_rule_setting(&mut self, m: &Manifest, name: &str, v: piney_rules::Value) -> std::io::Result<()> {
        let line = (format!("rule.{}.{name}", m.id), Some(v.to_string()));
        self.rules.settings.entry(m.id.to_string()).or_default().insert(name.to_string(), v);
        piney_game::settings::store_rules(&self.path, &[line])
    }

    /// Whether a setting of rule `m`'s own is given.
    pub fn rule_is_set(&self, m: &Manifest) -> bool {
        self.rules.settings.get(m.id).is_some_and(|s| !s.is_empty())
    }

    /// Rule `m`'s own settings back to their defaults, their lines taken out.
    pub fn reset_rule_settings(&mut self, m: &Manifest) -> std::io::Result<()> {
        let set = self.rules.settings.remove(m.id).unwrap_or_default();
        let lines: Vec<_> = set.keys().map(|name| (format!("rule.{}.{name}", m.id), None)).collect();
        piney_game::settings::store_rules(&self.path, &lines)
    }

    /// Whether every rule is at its default.
    pub fn rules_default(&self) -> bool {
        self.rules.on.is_empty() && self.rules.settings.values().all(|s| s.is_empty())
    }

    /// Every rule back to its default, its lines taken out.
    pub fn reset_rules(&mut self) -> std::io::Result<()> {
        let mut lines: Vec<(String, Option<String>)> =
            self.rules.on.keys().map(|id| (format!("rule.{id}"), None)).collect();
        for (id, s) in &self.rules.settings {
            lines.extend(s.keys().map(|name| (format!("rule.{id}.{name}"), None)));
        }
        self.rules = piney_rules::Config::default();
        piney_game::settings::store_rules(&self.path, &lines)
    }

    pub fn get(&self, key: Key) -> Value {
        self.file.get(key)
    }

    /// `key` set to `v` and written, when it changes.
    pub fn set(&mut self, key: Key, v: Value) -> std::io::Result<()> {
        if self.get(key) == key.setting().fit(v) && self.file.is_given(key) {
            return Ok(());
        }
        self.file.set(key, v);
        self.file.store(&self.path, [key])
    }

    /// `key` a step up or down (left and right on the page).
    pub fn step(&mut self, key: Key, up: bool) -> std::io::Result<()> {
        let v = key.setting().step(self.get(key), up);
        if v == self.get(key) {
            return Ok(());
        }
        self.set(key, v)
    }

    /// `key`'s next value round (A on the page, a click on a switch).
    pub fn cycle(&mut self, key: Key) -> std::io::Result<()> {
        let v = key.setting().cycle(self.get(key));
        self.set(key, v)
    }

    /// A press on `key`'s row of the page: Left or Right (`Some(up)`) a
    /// step, A (None) its next value round.
    pub fn change(&mut self, key: Key, step: Option<bool>) -> std::io::Result<()> {
        match step {
            Some(up) => self.step(key, up),
            None => self.cycle(key),
        }
    }

    /// The key or button binding `key` given `new`. A row of its kind that
    /// had it takes `key`'s old one, so no key is on two rows and no
    /// button on two of the port's pad rows; that row is returned, with
    /// what it now has.
    pub fn bind(&mut self, key: Key, new: Value) -> std::io::Result<Option<(Key, Value)>> {
        let (kind, old) = (key.setting().kind, self.get(key));
        if old == new {
            return Ok(None);
        }
        let set = matches!(new, Value::Key(Some(_)) | Value::Button(Some(_)));
        let other = set
            .then(|| TABLE.iter().find(|s| s.kind == kind && s.key != key && self.get(s.key) == new).map(|s| s.key))
            .flatten();
        self.file.set(key, new);
        if let Some(o) = other {
            self.file.set(o, old);
        }
        self.file.store(&self.path, std::iter::once(key).chain(other))?;
        Ok(other.map(|o| (o, old)))
    }

    /// Whether `section`'s settings are all at their defaults.
    pub fn is_default(&self, section: Section) -> bool {
        section.settings().all(|s| !self.file.is_given(s.key))
    }

    /// `section`'s settings back to their defaults, their lines taken out.
    pub fn reset(&mut self, section: Section) -> std::io::Result<()> {
        let keys = self.file.reset(section);
        self.file.store(&self.path, keys)
    }
}

#[cfg(test)]
mod tests {
    use piney_controls::{Keycap, PadButton};

    use super::*;

    /// The page writes the game's file: a step, a choice cycled, a reset,
    /// each read back the same; the game's own lines stay.
    #[test]
    fn writes_the_games_file() {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-options-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.toml");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, "main_volume = 200\nvoice = 1\n").unwrap();
        let mut o = Options::load(path.clone());
        assert!(o.is_default(Section::Display) && !o.is_default(Section::Sound));
        o.cycle(Key::Voice).unwrap();
        o.step(Key::DiscSpeed, true).unwrap();
        o.step(Key::RenderScale, true).unwrap();
        o.cycle(Key::Fullscreen).unwrap();
        let back = Options::load(path.clone());
        assert_eq!(back.get(Key::Voice), Value::Int(0));
        assert_eq!(back.get(Key::DiscSpeed), Value::Float(1.0));
        assert_eq!(back.get(Key::RenderScale), Value::Int(2));
        assert_eq!(back.get(Key::MainVolume), Value::Int(200));
        assert!(back.file.is_given(Key::Fullscreen));
        let mut o = back;
        o.reset(Section::Display).unwrap();
        let back = Options::load(path);
        assert!(back.is_default(Section::Display));
        assert_eq!(back.get(Key::DiscSpeed), Value::Float(1.0), "another section's kept");
        // A key taken from another button swaps with it.
        let mut o = back;
        let enter = Keycap::parse("enter").unwrap();
        let x = Keycap::parse("x").unwrap();
        assert_eq!(o.get(Key::KeyCross), Value::Key(enter));
        assert_eq!(o.bind(Key::KeyCircle, Value::Key(enter)).unwrap(), Some((Key::KeyCross, Value::Key(x))));
        let back = Options::load(o.path.clone());
        assert_eq!((back.get(Key::KeyCircle), back.get(Key::KeyCross)), (Value::Key(enter), Value::Key(x)));
        let mut o = back;
        assert_eq!(o.bind(Key::KeyLeftStickUp, Value::Key(None)).unwrap(), None, "already none");
        assert_eq!(o.bind(Key::KeyCircle, Value::Key(None)).unwrap(), None);
        assert_eq!(Options::load(o.path.clone()).get(Key::KeyCircle), Value::Key(None));
        // The Mods page's switches and settings: written as rule lines,
        // read back, reset.
        let fw = &piney_rules::bundled::fortune_wire::MANIFEST;
        assert!(o.rules_default() && !o.rules.is_on(fw));
        o.set_rule(fw, true).unwrap();
        let (hints, stats) = (&piney_rules::bundled::upgrade_hints::MANIFEST, piney_rules::Value::parse("stats"));
        o.set_rule_setting(hints, "by", stats.clone()).unwrap();
        let back = Options::load(o.path.clone());
        assert!(back.rules.is_on(fw) && !back.rules_default());
        assert_eq!(back.rules.setting(hints, "by"), Some(stats.clone()));
        assert_eq!(back.get(Key::MainVolume), Value::Int(200), "the settings kept");
        // One rule's settings reset: its switch and the others stay.
        let mut o = back;
        assert!(o.rule_is_set(hints) && !o.rule_is_set(fw));
        o.set_rule(hints, true).unwrap();
        o.reset_rule_settings(hints).unwrap();
        let mut o = Options::load(o.path.clone());
        assert!(!o.rule_is_set(hints) && o.rules.is_on(hints) && o.rules.is_on(fw));
        o.set_rule_setting(hints, "by", stats).unwrap();
        o.reset_rules().unwrap();
        let back = Options::load(o.path.clone());
        assert!(back.rules_default() && !back.rules.is_on(fw));
        let mut o = back;
        // A pad button taken from another of the port's pad rows swaps the
        // same way, the buttons written by name.
        let (l3, r1) = (Value::Button(PadButton::parse("l3")), Value::Button(PadButton::parse("r1")));
        assert_eq!(o.bind(Key::SaveStateButton, l3).unwrap(), Some((Key::StateButton, r1)));
        let back = Options::load(o.path.clone());
        assert_eq!((back.get(Key::SaveStateButton), back.get(Key::StateButton)), (l3, r1));
        let text = std::fs::read_to_string(&o.path).unwrap();
        assert!(text.contains("save_state_button = \"l3\"") && text.contains("state_button = \"r1\""), "{text}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
