//! The Rules page: every rule the game knows (`piney_rules::all()`: the
//! bundled ones, and later a mod's), each a row with its name, its line
//! and its switch, then a row per setting of its own. They are the
//! `rule.` lines of the game's `settings.toml`, read when a game starts;
//! like the game's settings they wait while it runs. A Reset to defaults
//! takes every rule's line out.

use gpui::{AnyElement, Context, div, prelude::*, px};
use piney_rules::{Manifest, Setting, Value};

use super::{Block, Launcher, Look, Target, Tone, banner, panel};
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
    let rest: String = c.collect();
    if rest.ends_with('.') { format!("{first}{rest}") } else { format!("{first}{rest}.") }
}

impl Launcher {
    /// The page's blocks, top to bottom.
    pub(super) fn rules_blocks(&self) -> Vec<Block> {
        let mut b = vec![Block::RulesNote];
        for (i, r) in piney_rules::all().iter().enumerate() {
            let Ok(i) = u8::try_from(i) else { break };
            b.push(Block::Rule(i));
            let own = r.manifest().settings.len().min(usize::from(u8::MAX));
            b.extend((0..own as u8).map(|j| Block::RuleSetting(i, j)));
        }
        b
    }

    pub(super) fn rules_targets(&self, b: Block) -> Vec<Target> {
        match b {
            Block::RulesNote if !self.options.rules_default() => vec![Target::RulesReset],
            Block::Rule(i) => vec![Target::Rule(i)],
            Block::RuleSetting(i, j) => vec![Target::RuleSetting(i, j)],
            _ => vec![],
        }
    }

    /// Left or right (`Some(up)`) or A (None) on a rule's row: a switch
    /// set that way or flipped; a number a step (A a step up).
    pub(super) fn change_rule(&mut self, t: Target, step: Option<bool>) {
        if !self.game_free() {
            return;
        }
        let o = &self.options;
        let written = match t {
            Target::Rule(i) => manifest(i).and_then(|m| {
                let on = step.unwrap_or(!o.rules.is_on(m));
                (on != o.rules.is_on(m)).then_some((m, None, Value::Bool(on)))
            }),
            Target::RuleSetting(i, j) => setting(i, j).and_then(|(m, s)| {
                let now = o.rules.setting(m, s.name).unwrap_or(s.default);
                let v = match now {
                    Value::Bool(b) => Value::Bool(step.unwrap_or(!b)),
                    Value::Int(n) => Value::Int(if step == Some(false) { n - 1 } else { n + 1 }),
                };
                (v != now).then_some((m, Some(s.name), v))
            }),
            _ => None,
        };
        let result = match written {
            Some((m, None, Value::Bool(on))) => self.options.set_rule(m, on),
            Some((m, Some(name), v)) => self.options.set_rule_setting(m, name, v),
            _ => Ok(()),
        };
        if let Err(e) = result {
            self.banner = banner(Tone::Bad, format!("The rule could not be saved: {e}"));
        }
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

    /// A rule's row: its name, its line, its switch.
    pub(super) fn rule_row(&self, i: u8, cx: &mut Context<Self>) -> AnyElement {
        let Some(m) = manifest(i) else { return panel().into_any_element() };
        let on = self.options.rules.is_on(m);
        let control = self.switch(Target::Rule(i), on, self.game_free(), cx);
        self.row(Some(Target::Rule(i)), m.name, &sentence(m.about), control)
    }

    /// One of a rule's own settings, under its row: a switch, or its
    /// number (Left and Right, or A a step up).
    pub(super) fn rule_setting_row(&self, i: u8, j: u8, cx: &mut Context<Self>) -> AnyElement {
        let Some((m, s)) = setting(i, j) else { return panel().into_any_element() };
        let v = self.options.rules.setting(m, s.name).unwrap_or(s.default);
        let t = Target::RuleSetting(i, j);
        let control = match v {
            Value::Bool(on) => self.switch(t, on, self.game_free(), cx),
            Value::Int(n) => div().text_size(px(15.)).child(n.to_string()).into_any_element(),
        };
        let label = format!("{}: {}", m.name, s.name.replace('_', " "));
        self.row(Some(t), &label, &sentence(s.help), control)
    }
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
        }
        assert_eq!(sentence("done."), "Done.");
    }
}
