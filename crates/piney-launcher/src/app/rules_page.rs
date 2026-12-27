//! The Rules page: every rule the game knows (`piney_rules::all()`: the
//! bundled ones, then under each mod its own), each a row with its name, its
//! line and its switch, then, set in under it, a row per setting of its own.
//! They are the `rule.` lines of the game's `settings.toml`, read when a
//! game starts; like the game's settings they wait while it runs. A Reset
//! to defaults takes every rule's line out.

use gpui::{AnyElement, ClickEvent, Context, ObjectFit, SharedString, div, img, prelude::*, px};
use piney_rules::{Choice, Kind, Manifest, Setting, Value};

use super::{Block, Focus, Launcher, Look, Target, Tone, banner, game_mode, panel, widgets};
use crate::theme;

/// Rule `i`'s manifest, by its place in the registry.
fn manifest(i: u8) -> Option<&'static Manifest> {
    piney_rules::all().get(usize::from(i)).map(|r| r.manifest())
}

/// Rule `i`'s setting `j`.
fn setting(i: u8, j: u8) -> Option<(&'static Manifest, &'static Setting)> {
    let m = manifest(i)?;
    Some((m, m.settings.get(usize::from(j))?))
}

/// A manifest's line as a sentence: its first letter up, a full stop.
fn sentence(about: &str) -> String {
    let mut c = about.chars();
    let first = c.next().map(|f| f.to_uppercase().collect::<String>()).unwrap_or_default();
    sentence_end(&(first + c.as_str()))
}

/// `s` with a full stop at its end.
pub(super) fn sentence_end(s: &str) -> String {
    if s.ends_with('.') { s.to_string() } else { format!("{s}.") }
}

/// A rule's line. A mod's cheat says that it is one: the bundled ones stand
/// under their own heading.
fn rule_line(i: u8, m: &Manifest) -> String {
    let shipped = piney_mods::shipped().iter().flat_map(|s| &s.rules).any(|r| r.id == m.id);
    let bundled = shipped || usize::from(i) < piney_rules::bundled::ALL.len();
    sentence(m.about) + if m.cheat && !bundled { " A cheat." } else { "" }
}

/// Where `r` stands in the registry.
fn place(all: &[&Manifest], r: &Manifest) -> Option<usize> {
    all.iter().position(|a| a.id == r.id)
}

/// The rules the port brings, bundled and of its own mods, as places in the
/// registry: those above the Cheats heading, and those under it, its own
/// mods' first (Cheats in PERSONAL holds most of the others).
fn ports_own(all: &[&Manifest]) -> (Vec<usize>, Vec<usize>) {
    let shipped = piney_mods::shipped().iter().flat_map(|m| &m.rules).filter_map(|r| place(all, r));
    let (mut cheats, shipped): (Vec<_>, Vec<_>) = shipped.partition(|i| all[*i].cheat);
    let (more, mut rules): (Vec<_>, Vec<_>) = (0..piney_rules::bundled::ALL.len()).partition(|i| all[*i].cheat);
    rules.extend(shipped);
    cheats.extend(more);
    (rules, cheats)
}

impl Launcher {
    /// The page's blocks, top to bottom.
    pub(super) fn rules_blocks(&self) -> Vec<Block> {
        let mut b = vec![Block::RulesNote];
        let all: Vec<&Manifest> = piney_rules::all().iter().map(|r| r.manifest()).collect();
        let rule = |b: &mut Vec<Block>, i: usize| {
            let Ok(place) = u8::try_from(i) else { return };
            b.push(Block::Rule(place));
            let own = all[i].settings.len().min(usize::from(u8::MAX));
            b.extend((0..own as u8).map(|j| Block::RuleSetting(place, j)));
        };
        let (rules, cheats) = ports_own(&all);
        rules.into_iter().for_each(|i| rule(&mut b, i));
        b.push(Block::Cheats);
        cheats.into_iter().for_each(|i| rule(&mut b, i));
        b.push(Block::Mods);
        for (n, m) in (0..=u8::MAX).zip(piney_mods::loaded()) {
            b.push(Block::Mod(n));
            if self.mods_off.contains(&m.id) {
                continue;
            }
            m.rules.iter().filter_map(|r| place(&all, r)).for_each(|i| rule(&mut b, i));
        }
        b
    }

    pub(super) fn rules_targets(&self, b: Block) -> Vec<Target> {
        match b {
            Block::RulesNote if !self.options.rules_default() => vec![Target::RulesReset],
            Block::Rule(i) => vec![Target::Rule(i)],
            Block::RuleSetting(i, j) => vec![Target::RuleSetting(i, j)],
            Block::Mod(i) => vec![Target::Mod(i)],
            // A console's shell has no file manager.
            Block::Mods if !game_mode() => vec![Target::AddPack, Target::OpenMods],
            _ => vec![],
        }
    }

    /// Left or right (`Some(up)`) or A (None) on a rule's row: a switch
    /// set that way or flipped, a number a step, a choice the next (A goes
    /// round).
    pub(super) fn change_rule(&mut self, t: Target, step: Option<bool>) {
        let rules = &self.options.rules;
        match t {
            Target::Rule(i) => {
                let Some(m) = manifest(i) else { return };
                self.set_rule(t, Value::Bool(step.unwrap_or(!rules.is_on(m))));
            }
            Target::RuleSetting(i, j) => {
                let Some((m, s)) = setting(i, j) else { return };
                let now = rules.value(m, s);
                self.set_rule(t, step.map_or_else(|| s.kind.cycle(&now), |up| s.kind.step(&now, up)));
            }
            _ => {}
        }
    }

    /// The switch or the setting of `t` set to `v` and stored, if it is
    /// another than it has.
    fn set_rule(&mut self, t: Target, v: Value) {
        if !self.game_free() {
            return;
        }
        let o = &mut self.options;
        let stored = match (t, v) {
            (Target::Rule(i), Value::Bool(on)) => match manifest(i) {
                Some(m) if o.rules.is_on(m) != on => o.set_rule(m, on),
                _ => Ok(()),
            },
            (Target::RuleSetting(i, j), v) => match setting(i, j) {
                Some((m, s)) if o.rules.value(m, s) != v => o.set_rule_setting(m, s.name, v),
                _ => Ok(()),
            },
            _ => Ok(()),
        };
        if let Err(e) = stored {
            self.banner = banner(Tone::Bad, format!("The rule could not be saved: {e}"));
        }
    }

    /// Mod `i` switched on or off, or to what it is not (None).
    pub(super) fn switch_mod(&mut self, i: u8, on: Option<bool>) {
        let Some(m) = piney_mods::loaded().get(usize::from(i)).filter(|_| self.game_free()) else { return };
        let on = on.unwrap_or_else(|| self.mods_off.contains(&m.id));
        if let Err(e) = piney_mods::switch(&self.places.mods(), &m.id, on) {
            self.banner = banner(Tone::Bad, format!("The mod's switch could not be saved: {e}"));
            return;
        }
        if on {
            self.mods_off.remove(&m.id)
        } else {
            self.mods_off.insert(m.id.clone())
        };
    }

    /// A click that sets `t` to `v`; None while the game runs.
    fn sets(&self, t: Target, v: Value, cx: &mut Context<Self>) -> Option<widgets::OnClick> {
        self.game_free().then(|| {
            Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.show_focus = false;
                this.focus = Focus::On(t);
                this.set_rule(t, v.clone());
                cx.notify();
            })) as widgets::OnClick
        })
    }

    /// Every rule back to its default.
    pub(super) fn reset_rules(&mut self) {
        if !self.game_free() {
            return;
        }
        if let Err(e) = self.options.reset_rules() {
            self.banner = banner(Tone::Bad, format!("The rules could not be saved: {e}"));
        }
        self.focus = self.first_focus();
    }

    /// The page's note, and its Reset to defaults when a rule is set.
    pub(super) fn rules_note(&self, cx: &mut Context<Self>) -> AnyElement {
        let mut text = String::from(
            "Rules change how the game plays. Off plays as the PS2 game did. A change takes effect the next time a game starts.",
        );
        if !self.game_free() {
            text.push_str(" The rules wait while the game runs.");
        }
        let reset = (!self.options.rules_default())
            .then(|| self.small_button(Target::RulesReset, "Reset to defaults", Look::Secondary, self.game_free(), cx));
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_4()
            .px_1()
            .pb_2()
            .child(div().text_size(px(14.)).text_color(theme::muted_light()).child(text))
            .children(reset)
            .into_any_element()
    }

    /// The mods' heading: what they are, and the folder they go in.
    pub(super) fn mods_heading(&self, cx: &mut Context<Self>) -> AnyElement {
        let (text, colour) = match (self.pack_running(), &self.pack_done) {
            (Some(text), _) => (text, theme::muted_light()),
            (None, Some(b)) => (b.text.clone(), if b.tone == Tone::Bad { theme::warn() } else { theme::muted_light() }),
            (None, None) => {
                let text = "Rules, textures, sounds and translations made by players. A mod put into the mods folder is read when piney apples starts.";
                (text.to_string(), theme::muted_light())
            }
        };
        let buttons = (!game_mode()).then(|| {
            let free = self.pack_can_be_added();
            let pack = self.small_button(Target::AddPack, "Add PCSX2 texture pack", Look::Secondary, free, cx);
            let folder = self.small_button(Target::OpenMods, "Open mods folder", Look::Secondary, true, cx);
            div().flex().flex_none().gap_2().child(pack).child(folder)
        });
        div()
            .flex()
            .items_end()
            .justify_between()
            .gap_4()
            .mt_5()
            .px_1()
            .pb_2()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(widgets::heading("Mods"))
                    .child(div().text_size(px(14.)).text_color(colour).child(text)),
            )
            .children(buttons)
            .into_any_element()
    }

    /// A mod over its rules: its name and version, who made it, its line or why
    /// it is not loaded, and its switch.
    pub(super) fn mod_row(&self, i: u8, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = piney_mods::loaded().get(usize::from(i)) else { return div().into_any_element() };
        let off = self.mods_off.contains(&m.id);
        let by = if m.author.is_empty() { String::new() } else { format!("by {}", m.author) };
        let (line, colour) = mod_line(m, off);
        let small = |text: String| div().text_size(px(13.)).text_color(theme::muted_light()).child(text);
        let brings = [
            (
                m.textures.is_some(),
                "Brings textures of its own, drawn while Textures of mods is on (Settings, Display).",
            ),
            (!m.models.is_empty(), "Brings models of its own, drawn while Models of mods is on (Settings, Display)."),
            (m.sounds.is_some(), "Brings sounds of its own, played while Sounds of mods is on (Settings, Sound)."),
            (!m.tables.is_empty(), "Changes numbers of the game's own."),
            (m.text.is_some(), "Brings a translation, shown while Texts of mods is on (Settings, Gameplay)."),
        ];
        let words = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_0p5()
            .child(
                div()
                    .flex()
                    .items_baseline()
                    .gap_2()
                    .child(div().text_size(px(16.)).child(m.name.clone()))
                    .child(small(m.version.clone()))
                    .child(small(by)),
            )
            .when(!line.is_empty(), |d| d.child(div().text_size(px(13.)).text_color(colour).child(line)))
            .children(brings.into_iter().filter(|b| b.0 && !off).map(|b| small(b.1.into())));
        let icon = m.icon.clone().map(|path| {
            let picture = img(path).size(px(40.)).flex_none().rounded_sm().object_fit(ObjectFit::Contain);
            picture.when(off, |d| d.opacity(0.4))
        });
        let t = Target::Mod(i);
        div()
            .flex()
            .items_center()
            .gap_6()
            .mt_2()
            .px_4()
            .border_2()
            .border_color(if self.lit(t) { theme::focus() } else { theme::clear() })
            .children(icon)
            .child(words)
            .child(self.switch(t, !off, self.game_free(), cx))
            .into_any_element()
    }

    /// A rule's row: its name, its line, its switch.
    pub(super) fn rule_row(&self, i: u8, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = manifest(i) else { return panel().into_any_element() };
        let on = self.options.rules.is_on(m);
        let control = self.switch(Target::Rule(i), on, self.game_free(), cx);
        self.row(Some(Target::Rule(i)), m.name, &rule_line(i, m), control)
    }

    /// One of a rule's own settings, set in under its row; quiet while the
    /// rule is off, though it can be set then too.
    pub(super) fn rule_setting_row(&self, i: u8, j: u8, cx: &mut Context<Self>) -> AnyElement {
        let Some((m, s)) = setting(i, j) else { return panel().into_any_element() };
        let v = self.options.rules.value(m, s);
        let t = Target::RuleSetting(i, j);
        let control = match (&s.kind, &v) {
            (Kind::Choice(all), _) => self.rule_choice(t, all, &v, cx),
            (Kind::Number { .. }, _) => self.rule_number(t, &s.kind, &v, cx),
            (Kind::Switch(_), v) => self.switch(t, *v == Value::Bool(true), self.game_free(), cx),
        };
        div()
            .pl_6()
            .when(!self.options.rules.is_on(m), |d| d.opacity(0.6))
            .child(self.row(Some(t), s.label, &sentence(s.help), control))
            .into_any_element()
    }

    /// A choice's names side by side, as Settings has them.
    fn rule_choice(&self, t: Target, all: &[Choice], v: &Value, cx: &mut Context<Self>) -> AnyElement {
        let parts = all.iter().map(|c| {
            let value = Value::Word(c.name.to_string());
            widgets::Segment {
                id: SharedString::from(format!("{t:?}-{}", c.name)),
                label: c.label.into(),
                chosen: value == *v,
                lit: false,
                on: self.sets(t, value, cx),
            }
        });
        widgets::segmented(parts.collect()).when(!self.game_free(), |d| d.opacity(0.5)).into_any_element()
    }

    /// A number between its two arrows, as Settings has them.
    fn rule_number(&self, t: Target, kind: &Kind, v: &Value, cx: &mut Context<Self>) -> AnyElement {
        let mut arrow = |up: bool| {
            let to = kind.step(v, up);
            if to == *v { None } else { self.sets(t, to, cx) }
        };
        let (down, up) = (arrow(false), arrow(true));
        widgets::stepper(&format!("{t:?}"), v.to_string(), down, up)
            .when(!self.game_free(), |d| d.opacity(0.5))
            .into_any_element()
    }
}

/// The heading over the bundled rules that are cheats.
pub(super) fn cheats_heading() -> AnyElement {
    let text = "These make the game easier, or harder, than it was made to be.";
    div()
        .flex()
        .flex_col()
        .gap_0p5()
        .mt_5()
        .px_1()
        .pb_2()
        .child(widgets::heading("Cheats"))
        .child(div().text_size(px(14.)).text_color(theme::muted_light()).child(text))
        .into_any_element()
}

/// What a mod's row says under its name.
fn mod_line(m: &piney_mods::Mod, off: bool) -> (String, gpui::Rgba) {
    let line = match &m.fault {
        // Read as the launcher started: its rules are known from the next.
        _ if m.off && !off => "On in the next game. Its rules show here the next time piney apples starts.".into(),
        _ if off => m.about.clone(),
        Some(fault) => return (format!("Not loaded: {}", sentence_end(&fault.to_string())), theme::warn()),
        None => m.about.clone(),
    };
    (line, theme::muted_light())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_has_a_row_and_a_sentence() {
        for (i, r) in piney_rules::all().iter().enumerate() {
            let m = r.manifest();
            assert_eq!(manifest(i as u8).map(|x| x.id), Some(m.id));
            let s = sentence(m.about);
            assert!(s.starts_with(|c: char| c.is_uppercase()) && s.ends_with('.'), "{s}");
            for s in m.settings {
                // A skill's name may begin with a number (2128 Drain).
                assert!(!s.label.starts_with(char::is_lowercase) && !s.help.is_empty(), "{}: {s:?}", m.id);
            }
        }
        assert_eq!(sentence("done."), "Done.");
    }

    /// A mod the port brings stands by what its rule is, not among the cheats
    /// for being a mod.
    #[test]
    fn only_cheats_are_under_the_cheats_heading() {
        piney_mods::load_shipped();
        let all: Vec<&Manifest> = piney_rules::all().iter().map(|r| r.manifest()).collect();
        let (rules, cheats) = ports_own(&all);
        assert!(rules.iter().all(|i| !all[*i].cheat) && cheats.iter().all(|i| all[*i].cheat));
        assert_eq!(rules.last().map(|i| all[*i].name), Some("Cut scene models"));
        assert_eq!(cheats.first().map(|i| all[*i].name), Some("Cheats in PERSONAL"));
        let brought =
            piney_rules::bundled::ALL.len() + piney_mods::shipped().iter().map(|m| m.rules.len()).sum::<usize>();
        assert_eq!(rules.len() + cheats.len(), brought);
    }
}
