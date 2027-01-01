//! Not the game's: the options kept across the parts, and the rules'
//! switches handed to the stage's saves.

use super::*;
use piney_desktop::SaveState;
use piney_desktop::draw::signs::Signs;
use piney_rules::hook::{Draw, Stage as DrawStage};
use piney_rules::{Action, Book, Config, Drawn, Hook, HookKind, Look, Note, Paint, State};

/// What the rules were asked their looks of: the hook, the switches, and what
/// each that hears it had kept once it had answered.
pub(super) struct Asked {
    of: Draw,
    rules: Config,
    kept: Vec<(&'static str, Option<State>)>,
}

impl Asked {
    fn of(of: Draw, rules: &Config, book: &Book) -> Asked {
        let kept = book.hearing(HookKind::Draw).map(|(id, state)| (id, state.cloned())).collect();
        Asked { of, rules: rules.clone(), kept }
    }

    /// Whether they would be asked the same again.
    fn still(&self, of: Draw, rules: &Config, book: &Book) -> bool {
        let kept = self.kept.iter().map(|(id, state)| (*id, state.as_ref()));
        self.of == of && self.rules == *rules && kept.eq(book.hearing(HookKind::Draw))
    }
}

impl Session {
    /// The options kept across the parts ([`crate::settings`]): in a new
    /// mode the kept ones put into its save (a mode's set-up may have made
    /// its own); else, when the save's differ from those last seen, a menu
    /// changed them, and the file takes them.
    pub(super) fn keep_settings(&mut self) {
        use crate::settings::Settings;
        let Some(path) = self.settings_path.clone() else { return };
        let volume = self.env.volume;
        let stage = match &self.stage {
            Stage::Title(_) => 0,
            Stage::Desktop(_) => 1,
            Stage::TopPage(_) => 2,
            Stage::Area(_) => 3,
            Stage::Gone => return,
        };
        let kept = self.settings;
        let fresh = stage != self.settings_stage;
        self.settings_stage = stage;
        let save = match &mut self.stage {
            Stage::Title(t) => Some(t.demo.save_mut()),
            _ => self.save_mut(),
        };
        let Some(save) = save else { return };
        let now = Settings::of(save, volume);
        match kept {
            Some(k) if fresh && k != now => k.apply(save, volume),
            Some(k) if k != now => {
                if let Err(e) = now.store(&path, Settings::save_keys(volume)) {
                    tracing::warn!("{}: {e}", path.display());
                }
                self.settings = Some(now);
            }
            Some(_) => {}
            None => self.settings = Some(now),
        }
    }

    /// Not the game's: the rules' switches and settings, what they have given
    /// since the last frame, the buttons' signs and `--voice`, into every save
    /// state the stage holds (the title's demo keeps only a book; its stream
    /// is told the voice as it starts).
    pub(super) fn configure_states(&mut self) {
        let (c, voice, hands, volume) = (&self.rules, self.options.voice, &self.hands, self.env.volume);
        let frame = self.sys_frames;
        let replaced = std::mem::take(&mut self.replaced);
        let set = |s: &mut SaveState| {
            s.rules.configure(c);
            if replaced {
                s.rules.rules_replaced();
            }
            s.rules.settle(&mut s.save);
            s.rules.frame = frame;
            s.voice = voice;
            s.signs = Signs::of(&s.rules, hands, volume);
        };
        // The one played with, and not the copies of it that wait: what a rule
        // does as it is told is done once.
        let played = |s: &mut SaveState| {
            set(s);
            s.rules.tell_settings(volume, &mut s.save);
        };
        match &mut self.stage {
            Stage::Title(t) => {
                set(&mut t.state);
                t.demo.rules_mut().configure(c);
                t.demo.rules_mut().rules_replaced();
            }
            Stage::Desktop(d) => d.save_state_mut().into_iter().for_each(played),
            Stage::TopPage(t) => t.state_mut().into_iter().for_each(played),
            Stage::Area(a) => played(a.world_mut().state_mut()),
            Stage::Gone => {}
        }
        set(&mut self.carry.state);
    }

    /// Not the game's: the switches and settings the rules have asked for in
    /// The World, set for the frames from here on.
    pub(super) fn rules_set(&mut self) {
        let Stage::Area(a) = &mut self.stage else { return };
        for line in a.world_mut().state_mut().rules.take_lines() {
            match self.rules.apply_line(&line) {
                Ok(said) => self.rule_lines.push(said),
                Err(e) => tracing::warn!("{line}: {e}"),
            }
        }
    }

    /// What the rules have switched and set since the last call, as the
    /// console's `rule` lines.
    pub fn take_rule_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.rule_lines)
    }

    /// Not the game's: a line at the side of the screen, in The World.
    pub fn note(&mut self, text: String) {
        if let Stage::Area(a) = &mut self.stage {
            a.world_mut().state_mut().rules.write(Note::Text(text));
        }
    }

    /// Other rules are in the registry now: every book is to look at them, and
    /// they are asked anew what they draw.
    pub(super) fn rules_replaced(&mut self) {
        self.replaced = true;
        self.looks_asked = None;
    }

    /// Not the game's: the [`Draw`] hook asked where what it is asked of has
    /// changed, its looks kept for the frames until then.
    pub(super) fn ask_looks(&mut self) {
        // The scene is the next one's, and the last one's picture still fades.
        if self.leaving.is_some() {
            return;
        }
        let (stage, at, state) = match &mut self.stage {
            Stage::Title(t) => (DrawStage::Title, None, Some(&mut t.state)),
            Stage::Desktop(d) => (DrawStage::Desktop, None, d.save_state_mut()),
            Stage::TopPage(t) => (DrawStage::TopPage, None, t.state_mut()),
            Stage::Area(a) => (DrawStage::Area, a.world().rules_place(), Some(a.world_mut().state_mut())),
            Stage::Gone => return,
        };
        let Some(state) = state else { return };
        let of = Draw { stage, at };
        if self.looks_asked.as_ref().is_some_and(|asked| asked.still(of, &self.rules, &state.rules)) {
            return;
        }
        let mut looks = piney_render::Looks::default();
        let mut paints = std::collections::BTreeMap::new();
        if state.rules.listening(HookKind::Draw) {
            let hook = Hook::Draw(of);
            for a in state.rules.hook(self.env.volume, &hook, &mut state.save) {
                match a {
                    Action::Look(Look::Fog { drawn, colour }) => {
                        let drawn = match drawn {
                            Drawn::Opaque => piney_render::Drawn::Opaque,
                            Drawn::Mixed => piney_render::Drawn::Mixed,
                            Drawn::Added => piney_render::Drawn::Added,
                            Drawn::Subtracted => piney_render::Drawn::Subtracted,
                        };
                        looks.fog[drawn as usize] = Some(colour);
                    }
                    Action::Look(Look::Picture { name, paint }) => {
                        let Paint { instead, hue, saturation, light, unlike, hues } = paint;
                        paints.insert(name, piney_render::Paint { instead, hue, saturation, light, unlike, hues });
                    }
                    Action::Look(Look::Model { name, instead }) => {
                        looks.models.insert(name, instead);
                    }
                    Action::Look(Look::Beside { name, shape }) => {
                        let shapes = looks.beside.entry(name).or_default();
                        if !shapes.contains(&shape) {
                            shapes.push(shape);
                        }
                    }
                    a => tracing::warn!("{a:?} is not taken at {:?}", hook.kind()),
                }
            }
        }
        looks.paints = paints.into();
        self.looks = looks;
        self.looks_asked = Some(Asked::of(of, &self.rules, &state.rules));
    }
}
