//! Not the game's: the settings kept across the four parts, one table of
//! them ([`table::TABLE`]) and the file they live in, `settings.toml` in
//! the port's folder (`piney_data::home`). Each volume keeps its options in
//! its own save; the port keeps one copy, put into every save as it is made
//! or loaded and written back whenever a menu changes one, with the port's
//! own (the window, the picture, the disc's speed) beside them. A flag
//! overrides the file for one run ([`cli`]); nothing writes it back but the
//! game's menus, F11 and the launcher's Settings page.

pub mod cli;
pub mod keys;
pub mod table;
pub mod tuning;
mod values;

use std::path::{Path, PathBuf};

use piney_data::save::SaveData;
use piney_data::volume::Volume;

use piney_controls::keyboard::Keycap;
use piney_sound::Share;

pub use crate::render::Kind as Renderer;
pub use table::{Control, Key, Kind, Section, Setting, TABLE, Value};

/// The Steam Deck's Game Mode (gamescope): the window fills the screen
/// there, and the system's file dialogs do not show where a pad can reach.
pub fn game_mode() -> bool {
    std::env::var_os("GAMESCOPE_WAYLAND_DISPLAY").is_some() || std::env::var("SteamGamepadUI").is_ok_and(|v| v == "1")
}

/// Where the settings live: `settings.toml` in the port's folder.
pub fn path() -> Option<PathBuf> {
    piney_data::home::places().map(|p| p.settings())
}

/// A line's `name = value`, comments and blanks left out.
fn entry(line: &str) -> Option<(&str, &str)> {
    let line = line.split('#').next().unwrap_or("").trim();
    let (name, value) = line.split_once('=')?;
    Some((name.trim(), value.trim()))
}

/// The rows 0.1.13 and 0.1.14 kept two rules' switches in, read as those
/// rules' `rule.ID` lines and written back as such.
pub const RULE_ALIASES: [(&str, &str); 2] = [
    ("no_cheese_dungeons", piney_rules::bundled::dungeons_remember::ID),
    ("old_worlds_mail", piney_rules::bundled::old_worlds::ID),
];

/// A line's rule name: `rule.ID` or `rule.ID.SETTING` as it is, an old
/// row's name as its rule's `rule.ID`; None for any other.
fn rule_name(name: &str) -> Option<String> {
    if name.starts_with("rule.") {
        return Some(name.to_string());
    }
    RULE_ALIASES.iter().find(|(old, _)| *old == name).map(|(_, id)| format!("rule.{id}"))
}

/// The `rule.ID = on|off` and `rule.ID.SETTING = VALUE` lines of a
/// settings file's text (and the old rows', [`RULE_ALIASES`]), the last of
/// a name winning. A line for a rule or setting no rule has is left out.
pub fn rule_lines(text: &str) -> piney_rules::Config {
    let mut c = piney_rules::Config::default();
    for (name, value) in text.lines().filter_map(entry) {
        let Some(name) = rule_name(name) else { continue };
        let rest = &name["rule.".len()..];
        let line = match rest.split_once('.') {
            Some((id, setting)) => format!("rule {id} {setting} {value}"),
            None => format!("rule {rest} {value}"),
        };
        if let Err(e) = c.apply_line(&line) {
            tracing::warn!("settings: {name} = {value}: {e}");
        }
    }
    c
}

/// The pad buttons the state hold button holds: with none, each acts alone.
pub const ALONE: [Key; 5] = [
    Key::SaveStateButton,
    Key::LoadStateButton,
    Key::StateSlotPreviousButton,
    Key::StateSlotNextButton,
    Key::RewindButton,
];

/// The settings given (by the file, a flag or a page); the rest take their
/// defaults.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    given: [Option<Value>; Key::COUNT],
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { given: [None; Key::COUNT] }
    }
}

/// The picture and the window as the game sets them up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Display {
    pub fullscreen: bool,
    /// The window's size out of fullscreen, in logical pixels.
    pub window: (u32, u32),
    pub renderer: Renderer,
    pub render_scale: u32,
    pub shape: PictureShape,
    pub vsync: bool,
    /// 0 for no cap.
    pub fps_cap: u32,
    pub smooth_motion: bool,
    pub hud_scale: f32,
    /// The minimap's share of the HUD's size.
    pub minimap_scale: f32,
    /// Not the game's: `minimap_scale` is the minimap's own size, not its
    /// share of the HUD's ([`Display::hud`]).
    pub minimap_alone: bool,
    pub deflicker: bool,
    /// Not the game's: the draw distance multiplier, 1 the game's own.
    pub draw_distance: f32,
    /// Not the game's: far textures from their smaller levels.
    pub smooth_far: bool,
    /// Not the game's: the mods' pictures in its textures' place.
    pub mod_textures: bool,
    pub mod_models: bool,
    /// Not the game's: how often a texture without one is doubled in size.
    pub enlarge_textures: u32,
}

impl Display {
    /// The HUD's size, the minimap's share of it and the picture's margin in
    /// a window of `width` by `height`, as the game takes them. With the
    /// minimap alone, its share is what makes `minimap_scale` its own size.
    pub fn hud(&self, (width, height): (u32, u32)) -> crate::mode::Hud {
        let margin = match self.shape {
            PictureShape::Wide => piney_render::margin_of(width, height),
            PictureShape::Original | PictureShape::Stretched => 0,
        };
        let minimap = if self.minimap_alone { self.minimap_scale / self.hud_scale } else { self.minimap_scale };
        crate::mode::Hud { scale: self.hud_scale, minimap, margin, draw_distance: self.draw_distance }
    }

    /// How the picture is laid on the window.
    pub fn fit(&self) -> piney_render::Shape {
        match self.shape {
            PictureShape::Stretched => piney_render::Shape::Stretched,
            PictureShape::Original | PictureShape::Wide => piney_render::Shape::Kept,
        }
    }
}

/// `picture_shape` (docs/port/widescreen.md).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureShape {
    /// The PS2's 4:3.
    Original,
    /// The same picture pulled to the window's shape.
    Stretched,
    /// The World with more of it at both sides.
    Wide,
}

impl Settings {
    /// The settings a file's text gives: for each name the last line it can
    /// read (a line it cannot is left out, as are names it does not know).
    pub fn read(text: &str) -> Settings {
        let mut s = Settings::default();
        let mut numbered_rewind = false;
        for (name, value) in text.lines().filter_map(entry) {
            if let Some(setting) = TABLE.iter().find(|s| s.name == name)
                && let Some(v) = setting.parse(value)
            {
                s.given[setting.key as usize] = Some(v);
                if setting.key == Key::RewindButton {
                    numbered_rewind = value.parse::<u32>().is_ok();
                }
            }
        }
        // A rewind button written as a number is from before the buttons
        // acted alone: it only ever worked with the hold button, so with
        // none it is not the player's choice to take it from the game.
        if numbered_rewind && s.given[Key::StateButton as usize] == Some(Value::Button(None)) {
            s.clear(Key::RewindButton);
        }
        s
    }

    /// The file at `path`; None when there is none.
    pub fn load(path: &Path) -> Option<Settings> {
        std::fs::read_to_string(path).ok().map(|t| Settings::read(&t))
    }

    /// `key`'s value: given, else its default (the Deck's in Game Mode).
    pub fn get(&self, key: Key) -> Value {
        self.value(key, game_mode())
    }

    /// `key`'s value, on the Deck in Game Mode (`deck`) or elsewhere.
    fn value(&self, key: Key, deck: bool) -> Value {
        let s = key.setting();
        if let Some(v) = self.given[key as usize] {
            return v;
        }
        let default = match s.deck_default {
            Some(v) if deck => v,
            _ => s.default,
        };
        // A key or button the player gave another row stays theirs: a
        // default row of its kind on the same one has none (the defaults
        // moved under some players' own lines: Enter was Start's, Tab
        // nobody's).
        let taken =
            || TABLE.iter().any(|o| o.key != key && o.kind == s.kind && self.given[o.key as usize] == Some(default));
        // With no hold button the state and rewind buttons act alone, taken
        // from the game: only those the player gave, never a default.
        let alone = || ALONE.contains(&key) && self.value(Key::StateButton, deck) == Value::Button(None);
        match default {
            Value::Key(Some(_)) if taken() => Value::Key(None),
            Value::Button(Some(_)) if taken() || alone() => Value::Button(None),
            _ => default,
        }
    }

    /// Whether the pad row `key`'s button is taken from the game's pad:
    /// fast-forward's and the hold button always, the state and rewind
    /// buttons when they act alone (no hold button; the rewind's while on).
    pub fn takes_from_game(&self, key: Key) -> bool {
        let alone = self.get(Key::StateButton) == Value::Button(None);
        self.get(key).as_button().is_some()
            && match key {
                Key::FastForwardButton | Key::StateButton => true,
                Key::RewindButton => alone && self.get(Key::Rewind).as_bool(),
                k => alone && ALONE.contains(&k),
            }
    }

    pub fn is_given(&self, key: Key) -> bool {
        self.given[key as usize].is_some()
    }

    /// `key` given `v`, as the setting holds it.
    pub fn set(&mut self, key: Key, v: Value) {
        self.given[key as usize] = Some(key.setting().fit(v));
    }

    /// `key` back to its default.
    pub fn clear(&mut self, key: Key) {
        self.given[key as usize] = None;
    }

    /// The settings `section` shows back to their defaults; the keys
    /// changed.
    pub fn reset(&mut self, section: Section) -> Vec<Key> {
        let keys: Vec<Key> = section.settings().map(|s| s.key).collect();
        for &k in &keys {
            self.clear(k);
        }
        keys
    }

    /// `over`'s given settings over these.
    pub fn with(mut self, over: &Settings) -> Settings {
        for (mine, theirs) in self.given.iter_mut().zip(&over.given) {
            if theirs.is_some() {
                *mine = *theirs;
            }
        }
        self
    }

    /// The options `volume`'s `save` holds: each of its option block's
    /// settings given.
    pub fn of(save: &SaveData, volume: Volume) -> Settings {
        let mut s = Settings::default();
        for setting in &TABLE {
            s.given[setting.key as usize] = setting.of_save(save, volume);
        }
        s
    }

    /// The given options of the save's block into `volume`'s `save`.
    pub fn apply(&self, save: &mut SaveData, volume: Volume) {
        for setting in TABLE.iter().filter(|s| s.save.is_some()) {
            if let Some(v) = self.given[setting.key as usize] {
                setting.into_save(v, save, volume);
            }
        }
    }

    /// The settings `volume`'s save keeps, for [`Settings::store`].
    pub fn save_keys(volume: Volume) -> impl Iterator<Item = Key> {
        TABLE.iter().filter(move |s| s.save.is_some_and(|f| f.on(volume).is_some())).map(|s| s.key)
    }

    /// The main volume (`mainVol`).
    pub fn main_volume(&self) -> i16 {
        self.get(Key::MainVolume).as_int() as i16
    }

    /// How much of the voice lines and of the ambience is wanted
    /// ([`Key::VoiceVolume`], [`Key::AmbienceVolume`]).
    pub fn sound_shares(&self) -> [Share; 2] {
        [Key::VoiceVolume, Key::AmbienceVolume].map(|k| Share::new(self.get(k).as_int()))
    }

    /// Whether the sound is made the modern way ([`Key::Sound`]).
    pub fn modern_sound(&self) -> bool {
        self.get(Key::Sound) == Value::Int(1)
    }

    /// The disc's speed between areas, when above 0 (`crate::extra::dvd`).
    pub fn disc_speed(&self) -> Option<f64> {
        Some(self.get(Key::DiscSpeed).as_float()).filter(|&v| v > 0.0)
    }

    pub fn display(&self) -> Display {
        let int = |k| self.get(k).as_int().max(0) as u32;
        Display {
            fullscreen: self.get(Key::Fullscreen).as_bool(),
            window: (int(Key::WindowWidth), int(Key::WindowHeight)),
            renderer: match self.get(Key::Renderer) {
                Value::Int(1) => Renderer::Modern,
                _ => Renderer::Classic,
            },
            render_scale: int(Key::RenderScale),
            shape: match self.get(Key::PictureShape) {
                Value::Int(1) => PictureShape::Stretched,
                Value::Int(2) => PictureShape::Wide,
                _ => PictureShape::Original,
            },
            vsync: self.get(Key::Vsync).as_bool(),
            fps_cap: int(Key::FpsCap),
            smooth_motion: self.get(Key::SmoothMotion).as_bool(),
            hud_scale: self.get(Key::HudScale).as_float() as f32,
            minimap_scale: self.get(Key::MinimapScale).as_float() as f32,
            minimap_alone: self.get(Key::MinimapAlone).as_bool(),
            deflicker: self.get(Key::Deflicker).as_bool(),
            draw_distance: self.get(Key::DrawDistance).as_float() as f32,
            smooth_far: self.get(Key::SmoothFar).as_bool(),
            mod_textures: self.get(Key::ModTextures).as_bool(),
            mod_models: self.get(Key::ModModels).as_bool(),
            enlarge_textures: match self.get(Key::EnlargeTextures) {
                Value::Int(n) => n.clamp(0, 2) as u32,
                _ => 0,
            },
        }
    }

    /// `keys` as these settings have them written into the file at `path`
    /// (its folder made if need be), each other line as the file had it.
    pub fn store(&self, path: &Path, keys: impl IntoIterator<Item = Key>) -> std::io::Result<()> {
        let old = std::fs::read_to_string(path).unwrap_or_default();
        let changes: Vec<(Key, Option<Value>)> = keys.into_iter().map(|k| (k, self.given[k as usize])).collect();
        write(path, &text(&old, &changes, &[]))
    }
}

/// Rule lines written into the file at `path`: each `(name, value)` a
/// `rule.ID` or `rule.ID.SETTING` line set to `value` (None: taken out),
/// every other line as the file had it.
pub fn store_rules(path: &Path, changes: &[(String, Option<String>)]) -> std::io::Result<()> {
    let old = std::fs::read_to_string(path).unwrap_or_default();
    write(path, &text(&old, &[], changes))
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

/// A save state writes the settings given as the file's lines would name
/// them, and reads them back as the file is read.
impl serde::Serialize for Settings {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        // Collected first: postcard writes a sequence's length ahead of it,
        // and a filtered iterator has none to give (every state refused).
        let given: Vec<_> =
            TABLE.iter().filter_map(|t| self.given[t.key as usize].map(|v| (t.name, t.write(v)))).collect();
        s.collect_seq(given)
    }
}

impl<'de> serde::Deserialize<'de> for Settings {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Settings, D::Error> {
        let lines: Vec<(String, String)> = serde::Deserialize::deserialize(d)?;
        let mut s = Settings::default();
        for (name, value) in lines {
            let setting = TABLE.iter().find(|t| t.name == name);
            let v = setting.and_then(|t| Some((t.key, t.parse(&value)?)));
            let (key, v) = v.ok_or_else(|| serde::de::Error::custom(format!("the setting {name} = {value}")))?;
            s.given[key as usize] = Some(v);
        }
        Ok(s)
    }
}

/// The file's first lines.
const HEADER: &str = "\
# piney's settings, kept for all four parts. The launcher's Settings page,
# the game's Option menus and F11 change them; a setting left out takes its
# default.
";

/// The file's text: `old`'s settings with `changes` and the rule lines'
/// `rules` made, grouped by section in the table's order, then the rules.
/// A setting not changed keeps its line as written (a note after it too);
/// an old row of a rule becomes its `rule.ID` line; a name piney does not
/// know is kept at the end.
fn text(old: &str, changes: &[(Key, Option<Value>)], rule_changes: &[(String, Option<String>)]) -> String {
    let mut lines: [Option<String>; Key::COUNT] = std::array::from_fn(|_| None);
    let (mut unknown, mut rules) = (Vec::new(), Vec::<(String, String)>::new());
    // A rule line set (None: taken out), in the place of the name's last.
    fn set_rule(rules: &mut Vec<(String, String)>, name: String, line: Option<String>) {
        match (rules.iter().position(|(n, _)| *n == name), line) {
            (Some(i), Some(l)) => rules[i].1 = l,
            (Some(i), None) => drop(rules.remove(i)),
            (None, Some(l)) => rules.push((name, l)),
            (None, None) => {}
        }
    }
    for line in old.lines() {
        let Some((name, value)) = entry(line) else { continue };
        match TABLE.iter().find(|s| s.name == name) {
            Some(s) if s.parse(value).is_some() => lines[s.key as usize] = Some(line.trim().to_string()),
            Some(_) => {}
            None => match rule_name(name) {
                Some(r) if r == name => set_rule(&mut rules, r, Some(line.trim().to_string())),
                Some(r) => {
                    let v = piney_rules::Value::parse(value);
                    let l = format!("{r} = {v}");
                    set_rule(&mut rules, r, Some(l));
                }
                None => unknown.push(line.trim().to_string()),
            },
        }
    }
    for &(key, v) in changes {
        let s = key.setting();
        lines[key as usize] = v.map(|v| format!("{} = {}", s.name, s.write(v)));
    }
    for (name, v) in rule_changes {
        set_rule(&mut rules, name.clone(), v.as_ref().map(|v| format!("{name} = {v}")));
    }
    let mut out = String::from(HEADER);
    for section in Section::ALL {
        let mut group = TABLE.iter().filter(|s| s.section == section).filter_map(|s| lines[s.key as usize].as_deref());
        if let Some(first) = group.next() {
            out.push_str(&format!("\n# {}\n{first}\n", section.title()));
            for l in group {
                out.push_str(l);
                out.push('\n');
            }
        }
    }
    if !rules.is_empty() {
        out.push_str("\n# Rules (the launcher's Mods page; docs/port/rules.md)\n");
        for (_, l) in rules {
            out.push_str(&l);
            out.push('\n');
        }
    }
    if !unknown.is_empty() {
        out.push_str("\n# Not piney's, kept as they were.\n");
        for l in unknown {
            out.push_str(&l);
            out.push('\n');
        }
    }
    out
}

/// The console's lines for the settings a running game changes: `name
/// [values]  what it does (--flag)`, as `help` lists commands.
pub fn console_help() -> String {
    TABLE
        .iter()
        .filter(|s| s.live)
        .map(|s| {
            let flags: Vec<&str> = s.flags.iter().map(|f| f.name()).collect();
            let flags = if flags.is_empty() { String::new() } else { format!(" ({})", flags.join(", ")) };
            format!("{} [{}]  {}{flags}", s.name, cli::hint(s), s.help)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The console's word for `s`: its value from `arg`, refused out of range.
pub fn console_value(s: &Setting, arg: &str) -> Result<Value, String> {
    let word = s.words().iter().find(|(w, _)| w.eq_ignore_ascii_case(arg)).map(|&(_, v)| v);
    let raw = match s.kind {
        _ if word.is_some() => word,
        Kind::Switch => match arg {
            "on" => Some(Value::Bool(true)),
            "off" => Some(Value::Bool(false)),
            _ => None,
        },
        Kind::Choice { picks, .. } => match picks.first().map(|p| p.value) {
            Some(Value::Float(_)) => arg.parse::<f64>().ok().map(Value::Float),
            _ => arg.parse::<i32>().ok().map(Value::Int),
        },
        Kind::Int { .. } | Kind::Volume => arg.parse::<i32>().ok().map(Value::Int),
        Kind::Float { .. } => arg.parse::<f64>().ok().map(Value::Float),
        Kind::Key => Keycap::parse(arg).map(Value::Key),
        Kind::Button => values::button(arg).map(Value::Button),
    };
    raw.filter(|&v| s.in_range(v)).map(|v| s.fit(v)).ok_or_else(|| format!("{} {}", s.name, cli::range(s)))
}

#[cfg(test)]
mod tests;
