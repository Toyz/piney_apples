//! Not the game's: what the rules have done that is not the world's business
//! alone (`piney_world::world::deeds`): who joins has a face on the panels, and
//! a change of place is the mode's.

use piney_data::world::Town;
use piney_fieldui::class;
use piney_rules::{Deed, Way};
use piney_world::area::kind;
use piney_world::world::Joined;

use super::AreaMode;
use crate::mode::SceneTo;

impl AreaMode {
    pub(super) fn rules_deeds(&mut self) {
        for deed in self.world.state_mut().rules.take_deeds() {
            match deed {
                Deed::Join(id) => {
                    self.invite(id);
                }
                deed => self.world.deed(deed),
            }
        }
        self.world.tell_party();
    }

    /// `id` into the party ([`piney_world::World::join`]), with their address
    /// and their face on the panels.
    pub fn invite(&mut self, id: i32) -> Option<Joined> {
        let joined = self.world.join(id);
        if let Some(j) = &joined {
            self.world.state_mut().save.add_party_member(id as usize);
            self.set_menu_face(j.slot, id);
        }
        joined
    }

    /// Those a rule has of another class made so, as soon as the player could
    /// open PERSONAL, where the game has them change what they wear.
    pub(super) fn rules_classes(&mut self) {
        if !self.may_open() {
            return;
        }
        for (member, (class, weapon)) in self.world.state_mut().rules.take_classes() {
            let texts = &self.ui.texts().pers;
            match class::change(texts, self.world.state_mut(), member as usize, class, weapon) {
                Ok(()) => self.world.change_equip(member, class.job().into()),
                Err(why) => tracing::warn!("character {member} is made no {class:?}: {why}"),
            }
        }
    }

    /// Where a rule wants the party, as soon as the player could open
    /// PERSONAL.
    pub(super) fn rules_go(&mut self) {
        if !self.may_open() {
            return;
        }
        match self.world.state_mut().rules.take_way() {
            Some(Way::Town(n)) if Town::from_index(n).is_some() => self.change_area(kind::TOWN, n),
            Some(Way::Area(words)) if self.world.makes_area(words) => {
                let left = self.change_request(SceneTo::Words(words));
                self.events.extend(left);
            }
            Some(way) => tracing::warn!("{way:?} is nowhere"),
            None => {}
        }
    }
}
