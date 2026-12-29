//! Not the game's: the rules' `Chord` and `ButtonHeld` hooks
//! (docs/port/rules.md), a face button pressed while a shoulder button is
//! held, in play or over a row of a page.

use piney_data::save::offset;
use piney_fieldui::menus::quick::{Quick, What};
use piney_input::chord::{Chord, Chords, SHOULDERS};
use piney_input::{Buttons, Pad};
use piney_rules::hook::{self, Button, ButtonHeld, Row};
use piney_rules::{Action, Hook, HookKind};

use super::AreaMode;

/// The pad's chords, and what a rule uses this frame.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Heard {
    chords: Chords,
    asked: Option<Quick>,
}

fn button(b: Buttons) -> Option<Button> {
    Some(match b {
        Buttons::L1 => Button::L1,
        Buttons::R1 => Button::R1,
        Buttons::L2 => Button::L2,
        Buttons::R2 => Button::R2,
        Buttons::TRIANGLE => Button::Triangle,
        Buttons::CIRCLE => Button::Circle,
        Buttons::CROSS => Button::Cross,
        Buttons::SQUARE => Button::Square,
        _ => return None,
    })
}

/// Where a chord is made: over a row of a page, or in play.
#[derive(Clone, Copy)]
struct Place(Option<Row>);

impl AreaMode {
    /// The pad as this frame's tasks are to hear it. With no rule listening
    /// it is the player's.
    pub(super) fn rules_chords(&mut self, pad: &Pad) -> Pad {
        self.ui.ctrl.offers.clear();
        let rules = &self.world.state().rules;
        if !rules.listening(HookKind::Chord) && !rules.listening(HookKind::ButtonHeld) {
            self.heard = Heard::default();
            return *pad;
        }
        let place = self.chord_place();
        let (mut heard, chord) = self.heard.chords.read(pad, self.taps(place));
        let Some(Place(on)) = place else { return heard };
        if let Some(c) = chord.filter(|&c| self.rules_chord(c, on)) {
            self.heard.chords.take(c);
            heard = heard.without(c.hold | c.press);
        }
        if let Some(button) = self.heard.chords.held().and_then(button) {
            let hook = Hook::ButtonHeld(ButtonHeld { button, on, party: self.world.party_members() });
            for a in self.told(&hook) {
                match a {
                    Action::Offer { press, what } => self.ui.ctrl.offers.push((press, what)),
                    a => tracing::warn!("{a:?} is not taken at ButtonHeld"),
                }
            }
        }
        heard
    }

    /// The use a rule asked for at this frame's chord, its page asked for in
    /// this frame's menu task.
    pub(super) fn rules_use(&mut self) {
        if let Some(q) = self.heard.asked.take()
            && self.ui.use_quick(q)
        {
            self.world.wait_for_menu();
        }
    }

    /// Whether a menu could come up now, but for what the game has to say.
    fn no_menu(&self) -> bool {
        self.ui.menu_type() == -1 && self.ui.ctrl.open_req < 0 && !self.world.pg_ride()
    }

    /// Whether the player could open PERSONAL now.
    pub(super) fn may_open(&self) -> bool {
        self.no_menu() && self.world.may_open_menu()
    }

    /// An order a rule gives those with Kite, as soon as the player could open
    /// CHAT.
    pub(super) fn rules_order(&mut self) {
        if self.no_menu()
            && self.world.may_open_chat()
            && let Some(order) = self.world.state_mut().rules.take_order()
            && self.ui.use_quick(Quick { what: What::Order(order), ask: false, pushed: false })
        {
            self.world.wait_for_menu();
        }
    }

    /// The menu a rule has asked for, as soon as the player could open
    /// PERSONAL.
    pub(super) fn rules_menu(&mut self) {
        if self.may_open()
            && let Some(asked) = self.world.state_mut().rules.take_menu()
        {
            self.ui.open_own(asked);
            self.world.wait_for_menu();
        }
    }

    /// What the rules have done about a hook.
    pub(super) fn told(&mut self, hook: &Hook) -> Vec<Action> {
        let volume = self.world.volume();
        let state = self.world.state_mut();
        state.rules.hook(volume, hook, &mut state.save)
    }

    fn chord_place(&self) -> Option<Place> {
        if let Some(row) = self.ui.ctrl.row() {
            return Some(Place(Some(row)));
        }
        let plays = self.ui.menu_type() == -1 && !self.world.pg_ride();
        (plays && (self.world.may_open_menu() || self.world.may_open_chat())).then_some(Place(None))
    }

    /// The shoulders that do something at their push: all on a page, which
    /// they turn; in play the camera's type and its reset, by its scheme.
    fn taps(&self, place: Option<Place>) -> Buttons {
        match place {
            None => Buttons::NONE,
            Some(Place(Some(_))) => SHOULDERS,
            Some(Place(None)) => {
                let resets = if self.world.state().save.u8(offset::CAM_TYPE) < 2 { Buttons::R2 } else { Buttons::L1 };
                Buttons::L2 | resets
            }
        }
    }

    /// The `Chord` hook: whether a rule took the two buttons.
    fn rules_chord(&mut self, c: Chord, on: Option<Row>) -> bool {
        let (Some(hold), Some(press)) = (button(c.hold), button(c.press)) else { return false };
        let (mut taken, mut what, mut ask) = (false, None, true);
        let party = self.world.party_members();
        for a in self.told(&Hook::Chord(hook::Chord { hold, press, on, party })) {
            match a {
                Action::Taken => taken = true,
                Action::Unasked => ask = false,
                Action::UseItem { cat, id } if on.is_none() => what = Some(What::Item(cat, id)),
                Action::UseSkill(n) if on.is_none() => what = Some(What::Skill(n)),
                Action::OrderParty(o) if on.is_none() => what = Some(What::Order(o)),
                a => tracing::warn!("{a:?} is not taken at this Chord"),
            }
        }
        let taken = taken || what.is_some();
        // Kite asleep or down can still give an order, and do nothing else.
        let may = |w: &What| match w {
            What::Order(_) => self.world.may_open_chat(),
            What::Item(..) | What::Skill(_) => self.world.may_open_menu(),
        };
        self.heard.asked = what.filter(may).map(|what| Quick { what, ask, pushed: true });
        taken
    }
}
