//! What a [`Setting`]'s kind means for its values: reading one from the
//! file, a flag or the console, keeping it in range, writing it back, showing
//! it to a player, and stepping it as the page's controls do.

use super::table::{Kind, Other, Setting, Show, VOLUME_MAX, VOLUME_STEP, Value, Width};
use piney_controls::PadButton;
use piney_controls::keyboard::Keycap;
use piney_data::save::SaveData;
use piney_data::volume::Volume;
use piney_input::Buttons;

/// A float stepped by a fraction, put back on a round number.
fn tidy(f: f64) -> f64 {
    (f * 1e6).round() / 1e6
}

/// A pad button by its name, `none`, or its bit as the file had it
/// before buttons were named (0 none, 512 L3, 1 L2...).
pub(super) fn button(text: &str) -> Option<Option<PadButton>> {
    let t = unquote(text);
    match t.parse::<u32>() {
        Ok(0) => Some(None),
        Ok(n) => PadButton::of(Buttons(n)).map(Some),
        Err(_) if t.eq_ignore_ascii_case("none") => Some(None),
        Err(_) => PadButton::parse(t).map(Some),
    }
}

/// A word of the file, quotes taken off.
fn unquote(text: &str) -> &str {
    let t = text.trim();
    t.strip_prefix('"').and_then(|t| t.strip_suffix('"')).unwrap_or(t)
}

impl Setting {
    /// The value `text` gives, None for text it cannot be. A value of the
    /// save's is the game's own and kept as it is (a short, as the save holds
    /// it); the port's own are put in range.
    pub fn parse(&self, text: &str) -> Option<Value> {
        match self.kind {
            Kind::Key => return Keycap::parse(unquote(text)).map(Value::Key),
            Kind::Button => return button(text).map(Value::Button),
            _ => {}
        }
        let t = unquote(text).to_ascii_lowercase();
        let short = |t: &str| t.parse::<i16>().ok().map(|n| Value::Int(i32::from(n)));
        let int = |t: &str| if self.save.is_some() { short(t) } else { t.parse::<i32>().ok().map(Value::Int) };
        let v = match self.kind {
            Kind::Switch => match t.as_str() {
                "true" | "on" | "yes" => Some(Value::Bool(true)),
                "false" | "off" | "no" => Some(Value::Bool(false)),
                n => short(n).map(|v| Value::Bool(v.as_bool())),
            },
            Kind::Choice { picks, .. } => match picks.first().map(|p| p.value) {
                Some(Value::Float(_)) => t.parse::<f64>().ok().filter(|f| f.is_finite()).map(Value::Float),
                _ => int(&t),
            },
            Kind::Int { .. } | Kind::Volume => int(&t),
            Kind::Float { .. } => t.parse::<f64>().ok().filter(|f| f.is_finite()).map(Value::Float),
            Kind::Key | Kind::Button => None,
        }?;
        Some(self.fit(v))
    }

    /// `v` as this setting holds it: the port's own in range and on their
    /// kind, the save's as they are.
    pub fn fit(&self, v: Value) -> Value {
        if self.save.is_some() {
            return match self.kind {
                Kind::Switch => Value::Bool(v.as_bool()),
                _ => Value::Int(v.as_int()),
            };
        }
        match self.kind {
            Kind::Switch => Value::Bool(v.as_bool()),
            Kind::Choice { picks, .. } => match picks.first().map(|p| p.value) {
                Some(Value::Float(_)) => Value::Float(v.as_float()),
                _ => Value::Int(v.as_int()),
            },
            Kind::Int { min, max, .. } => Value::Int(v.as_int().clamp(min, max)),
            Kind::Float { min, max, .. } => Value::Float(tidy(v.as_float().clamp(min, max))),
            Kind::Volume => Value::Int(v.as_int().clamp(0, VOLUME_MAX)),
            Kind::Key => match v {
                Value::Key(_) => v,
                _ => self.default,
            },
            Kind::Button => match v {
                Value::Button(_) => v,
                Value::Int(0) => Value::Button(None),
                Value::Int(n) => PadButton::of(Buttons(n as u32)).map_or(self.default, |b| Value::Button(Some(b))),
                _ => self.default,
            },
        }
    }

    /// Whether `v` is within the setting's range (the console refuses others).
    pub fn in_range(&self, v: Value) -> bool {
        match self.kind {
            Kind::Int { min, max, .. } => (min..=max).contains(&v.as_int()),
            Kind::Float { min, max, .. } => (min..=max).contains(&v.as_float()),
            Kind::Volume => (0..=VOLUME_MAX).contains(&v.as_int()),
            Kind::Key => matches!(v, Value::Key(_)),
            Kind::Button => matches!(v, Value::Button(_)),
            Kind::Choice { picks, other: Other::AsFirst } => picks.iter().any(|p| p.value == v),
            Kind::Switch | Kind::Choice { .. } => v.as_float() >= 0.0,
        }
    }

    /// `v` as the file writes it: a save's value as the number the save
    /// holds, so an older piney reads it too.
    pub fn write(&self, v: Value) -> String {
        match (v, self.save) {
            (Value::Bool(b), Some(_)) => i32::from(b).to_string(),
            (Value::Bool(b), None) => b.to_string(),
            (Value::Int(n), _) => n.to_string(),
            (Value::Float(f), _) => tidy(f).to_string(),
            (Value::Key(k), _) => format!("\"{}\"", k.map_or_else(|| "none".into(), Keycap::name)),
            (Value::Button(b), _) => format!("\"{}\"", b.map_or("none", PadButton::name)),
        }
    }

    /// `v` as a player reads it.
    pub fn show(&self, v: Value) -> String {
        match self.kind {
            Kind::Switch => if v.as_bool() { "On" } else { "Off" }.into(),
            Kind::Choice { picks, other } => match (picks.iter().find(|p| p.value == v), other) {
                (Some(p), _) => p.label.into(),
                (None, Other::AsFirst) => picks.first().map_or("", |p| p.label).into(),
                (None, Other::Number(unit)) => format!("{}{unit}", tidy(v.as_float())),
            },
            Kind::Int { show, .. } | Kind::Float { show, .. } => match show {
                Show::Plain => tidy(v.as_float()).to_string(),
                Show::Signed if v.as_int() == 0 => "0".into(),
                Show::Signed => format!("{:+}", v.as_int()),
                Show::Times => format!("{}x", tidy(v.as_float())),
                Show::Percent => format!("{}%", (v.as_float() * 100.0).round()),
            },
            Kind::Volume => format!("{}%", (v.as_float() * 100.0 / f64::from(VOLUME_MAX)).round()),
            Kind::Key => v.as_key().map_or_else(|| "Not set".into(), Keycap::label),
            Kind::Button => v.as_button().map_or("Not set", PadButton::label).into(),
        }
    }

    /// `v` as the console says it: a switch on or off, else its number.
    pub fn say(&self, v: Value) -> String {
        match v {
            Value::Bool(b) => if b { "on" } else { "off" }.into(),
            Value::Key(k) => k.map_or_else(|| "none".into(), Keycap::name),
            Value::Button(b) => b.map_or("none", PadButton::name).into(),
            _ => match self.kind {
                Kind::Choice { picks, .. } if picks.first().is_some_and(|p| p.value == v) => {
                    format!("{} ({})", self.write(v), self.show(v).to_ascii_lowercase())
                }
                _ => self.write(v),
            },
        }
    }

    /// The value a step up or down from `v` (a page's left and right),
    /// held at the ends; a choice not on its list goes to its nearest.
    pub fn step(&self, v: Value, up: bool) -> Value {
        match self.kind {
            Kind::Switch => Value::Bool(up),
            // A key or a button is set by pressing it, not stepped.
            Kind::Key | Kind::Button => v,
            Kind::Choice { picks, other } => {
                let at = picks.iter().position(|p| p.value == v);
                let i = match (at, other) {
                    (Some(i), _) if up => (i + 1).min(picks.len() - 1),
                    (Some(i), _) => i.saturating_sub(1),
                    (None, Other::AsFirst) => 0,
                    // Numbers listed upward: the next one past `v`.
                    (None, Other::Number(_)) if up => {
                        picks.iter().position(|p| p.value.as_float() > v.as_float()).unwrap_or(picks.len() - 1)
                    }
                    (None, Other::Number(_)) => {
                        picks.iter().rposition(|p| p.value.as_float() < v.as_float()).unwrap_or(0)
                    }
                };
                picks[i].value
            }
            Kind::Int { min, max, step, .. } => {
                let n = v.as_int();
                // Back onto the steps from `min` first, then one step.
                let on = min + (n - min).div_euclid(step) * step;
                let next = match (up, on == n) {
                    (true, _) => on + step,
                    (false, true) => on - step,
                    (false, false) => on,
                };
                Value::Int(next.clamp(min, max))
            }
            Kind::Float { min, max, step, .. } => {
                let i = ((v.as_float() - min) / step).round() + if up { 1.0 } else { -1.0 };
                Value::Float(tidy((min + i * step).clamp(min, max)))
            }
            Kind::Volume => {
                let n = v.as_int();
                let on = n.div_euclid(VOLUME_STEP) * VOLUME_STEP;
                let next = match (up, on == n) {
                    (true, _) => on + VOLUME_STEP,
                    (false, true) => on - VOLUME_STEP,
                    (false, false) => on,
                };
                Value::Int(next.clamp(0, VOLUME_MAX))
            }
        }
    }

    /// The next value round (A on the page): a switch flipped, a choice's
    /// next, from the last back to the first; a range's next step.
    pub fn cycle(&self, v: Value) -> Value {
        match self.kind {
            Kind::Switch => Value::Bool(!v.as_bool()),
            Kind::Choice { picks, .. } => match picks.iter().position(|p| p.value == v) {
                Some(i) => picks[(i + 1) % picks.len()].value,
                None => self.step(v, true),
            },
            _ => self.step(v, true),
        }
    }

    /// A slider's steps: how many places it has, and which `v` is on.
    pub fn slider(&self, v: Value) -> Option<(usize, usize)> {
        let (lo, hi, step) = match self.kind {
            Kind::Int { min, max, step, .. } => (f64::from(min), f64::from(max), f64::from(step)),
            Kind::Float { min, max, step, .. } => (min, max, step),
            Kind::Volume => (0.0, f64::from(VOLUME_MAX), f64::from(VOLUME_STEP)),
            Kind::Switch | Kind::Choice { .. } | Kind::Key | Kind::Button => return None,
        };
        let count = ((hi - lo) / step).round() as usize + 1;
        let at = ((v.as_float().clamp(lo, hi) - lo) / step).round() as usize;
        Some((count, at.min(count - 1)))
    }

    /// The slider's place `i` as a value.
    pub fn slider_value(&self, i: usize) -> Value {
        let i = i as i32;
        match self.kind {
            Kind::Int { min, max, step, .. } => Value::Int((min + i * step).min(max)),
            Kind::Float { min, max, step, .. } => Value::Float(tidy((min + f64::from(i) * step).min(max))),
            Kind::Volume => Value::Int((i * VOLUME_STEP).min(VOLUME_MAX)),
            Kind::Switch | Kind::Choice { .. } | Kind::Key | Kind::Button => self.default,
        }
    }

    /// The value the option block of `volume`'s `save` holds for this
    /// setting, if it is one.
    pub fn of_save(&self, save: &SaveData, volume: Volume) -> Option<Value> {
        let f = self.save?.on(volume)?;
        let raw = match f.width {
            Width::Short => save.i16(f.at),
            Width::Byte => i16::from(save.u8(f.at) as i8),
        };
        Some(self.fit(Value::Int(i32::from(raw))))
    }

    /// `v` into the option block of `volume`'s `save`, if this setting is one
    /// of it; a switch as the game's 1 or 0.
    pub fn into_save(&self, v: Value, save: &mut SaveData, volume: Volume) {
        let Some(f) = self.save.and_then(|f| f.on(volume)) else { return };
        let raw = v.as_int();
        match f.width {
            Width::Short => save.set_i16(f.at, raw as i16),
            Width::Byte => save.set_u8(f.at, raw as u8),
        }
    }
}
