//! The Settings page: the options the game keeps in `settings.toml`
//! (piney-game's `settings`, the same code reading and writing the same
//! file), each with the values the game's own Option menus give it, and
//! the port's `disc_speed`. Nothing here the game does not read.

use std::path::PathBuf;

use piney_game::settings::{self, DISC_SPEED, Settings};

/// The values an option takes.
#[derive(Clone, Copy, Debug)]
pub enum Values {
    /// `min..=max` in steps of `step`, shown as `value / div` of `max / div`.
    Steps { min: i16, max: i16, step: i16, div: i16 },
    /// An offset, `min..=max` in steps of `step`, shown signed.
    Offset { min: i16, max: i16, step: i16 },
    /// A choice, in the menu's order; a value not listed shows `other`.
    Choice { list: &'static [(i16, &'static str)], other: &'static str },
}

/// One option of the file.
#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub key: &'static str,
    pub label: &'static str,
    pub values: Values,
}

const ON_OFF: &[(i16, &str)] = &[(1, "On"), (0, "Off")];
/// The Sound page's volumes: 32 steps of 8 (`(t << 8) / 32`).
const VOLUME: Values = Values::Steps { min: 0, max: 256, step: 8, div: 8 };

/// The file's options, in its order.
pub const ROWS: [Row; 13] = [
    Row { key: "main_volume", label: "Main volume", values: VOLUME },
    Row { key: "se_volume", label: "Sound effects volume", values: VOLUME },
    Row { key: "bgm_volume", label: "Music volume", values: VOLUME },
    Row {
        key: "sound_output",
        label: "Sound output",
        values: Values::Choice { list: &[(1, "Stereo"), (0, "Mono")], other: "Stereo" },
    },
    // The Screen page: x by 3 within -48..=48, y by 1 within -16..=16.
    Row { key: "screen_x", label: "Screen position X", values: Values::Offset { min: -48, max: 48, step: 3 } },
    Row { key: "screen_y", label: "Screen position Y", values: Values::Offset { min: -16, max: 16, step: 1 } },
    Row { key: "vibration", label: "Vibration", values: Values::Choice { list: ON_OFF, other: "On" } },
    Row {
        key: "controller_type",
        label: "Controller type",
        values: Values::Choice { list: &[(0, "A-1"), (1, "A-2"), (2, "B-1"), (3, "B-2")], other: "A-1" },
    },
    Row {
        key: "voice",
        label: "Voices",
        values: Values::Choice { list: &[(1, "English"), (0, "Japanese")], other: "English" },
    },
    Row { key: "message_window", label: "Message window", values: Values::Choice { list: ON_OFF, other: "On" } },
    Row { key: "data_drain_movie", label: "Data Drain movie", values: Values::Choice { list: ON_OFF, other: "On" } },
    // cameraMode: 3 following, 1 the eye view; 0 (a new save) follows.
    Row {
        key: "field_camera",
        label: "Field camera",
        values: Values::Choice { list: &[(3, "Follow"), (1, "Eye view")], other: "Follow" },
    },
    // mapMode[0], the towns' map: 0 shown, 1 hidden (the map button).
    Row {
        key: "map_mode",
        label: "Town map",
        values: Values::Choice { list: &[(0, "Shown"), (1, "Hidden")], other: "Shown" },
    },
];

/// `disc_speed`'s values: off, then DVD 1x multiples.
pub const DISC_SPEEDS: [f64; 9] = [0.0, 1.0, 1.5, 2.0, 2.5, 3.0, 4.0, 6.0, 8.0];

impl Row {
    /// `v` as the page shows it.
    pub fn show(&self, v: i16) -> String {
        match self.values {
            Values::Offset { .. } => format!("{v:+}"),
            Values::Steps { max, div, .. } => format!("{} / {}", v / div, max / div),
            Values::Choice { list, other } => {
                list.iter().find(|(x, _)| *x == v).map_or(other, |(_, name)| name).to_string()
            }
        }
    }

    /// The value one step up (`up`) or down from `v`; a choice wraps.
    pub fn step(&self, v: i16, up: bool) -> i16 {
        match self.values {
            Values::Steps { min, max, step, .. } | Values::Offset { min, max, step } => {
                let n = if up { v.saturating_add(step) } else { v.saturating_sub(step) };
                n.clamp(min, max)
            }
            Values::Choice { list, .. } => {
                let at = list.iter().position(|(x, _)| *x == v);
                let n = list.len();
                let next = match (at, up) {
                    (None, _) => 0,
                    (Some(i), true) => (i + 1) % n,
                    (Some(i), false) => (i + n - 1) % n,
                };
                list[next].0
            }
        }
    }
}

/// The options as the file holds them, over a new save's.
pub struct Options {
    pub path: PathBuf,
    pub values: Settings,
    pub disc_speed: f64,
}

impl Options {
    /// The file at `path` (none yet: a new save's options).
    pub fn load(path: PathBuf) -> Options {
        let fresh = piney_desktop::SaveState::fresh().save;
        let values = Settings::load(&path, &fresh).unwrap_or_else(Settings::fresh);
        let disc_speed = settings::disc_speed(&path).unwrap_or(0.0);
        Options { path, values, disc_speed }
    }

    /// Option `row` one step up or down, written to the file.
    pub fn step(&mut self, row: &Row, up: bool) {
        let v = self.values.get(row.key).unwrap_or(0);
        self.values.set(row.key, row.step(v, up));
        self.values.store(&self.path);
    }

    /// `disc_speed` one step up or down, written to the file.
    pub fn step_disc_speed(&mut self, up: bool) {
        let at = DISC_SPEEDS.iter().position(|&s| s >= self.disc_speed).unwrap_or(0);
        let next = if up { (at + 1).min(DISC_SPEEDS.len() - 1) } else { at.saturating_sub(1) };
        self.disc_speed = DISC_SPEEDS[next];
        // The file gets the options too, as the game writes them.
        if !self.path.exists() {
            self.values.store(&self.path);
        }
        settings::store_port_key(&self.path, DISC_SPEED, &self.disc_speed.to_string());
    }

    pub fn disc_speed_text(&self) -> String {
        if self.disc_speed <= 0.0 { "Off (instant)".into() } else { format!("{} x DVD", self.disc_speed) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_is_an_option_of_the_file() {
        let names: Vec<&str> = settings::names().collect();
        assert_eq!(ROWS.map(|r| r.key).to_vec(), names);
    }

    #[test]
    fn steps_and_choices() {
        let vol = &ROWS[0];
        assert_eq!(vol.show(256), "32 / 32");
        assert_eq!(vol.step(256, true), 256);
        assert_eq!(vol.step(8, false), 0);
        let x = &ROWS[4];
        assert_eq!(x.step(48, true), 48);
        assert_eq!(x.show(-3), "-3");
        let voice = &ROWS[8];
        assert_eq!(voice.show(1), "English");
        assert_eq!(voice.step(1, true), 0);
        assert_eq!(voice.step(0, true), 1);
        let cam = &ROWS[11];
        assert_eq!(cam.show(0), "Follow");
        assert_eq!(cam.step(0, true), 3);
    }

    #[test]
    fn writes_the_games_file() {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-launcher-options-test");
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("settings.toml");
        let mut o = Options::load(path.clone());
        let voice = ROWS[8];
        let was = o.values.get("voice").unwrap();
        o.step(&voice, true);
        o.step_disc_speed(true);
        let back = Options::load(path.clone());
        assert_eq!(back.values.get("voice"), Some(voice.step(was, true)));
        assert_eq!(back.disc_speed, 1.0);
        assert!(path.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
