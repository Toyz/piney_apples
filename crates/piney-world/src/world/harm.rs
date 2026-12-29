//! Not the game's: the harm done in a fight as the player's rules have it, and
//! told to them (docs/port/blows.md). The battle's part is
//! [`piney_battle::harm`].

use piney_battle::harm;
use piney_battle::pace::Pace;
use piney_rules::harm::{Fighter, Share, Side};
use piney_rules::hook::BlowLanded;
use piney_rules::{Action, Hook, HookKind};

use super::World;
use super::deeds::MOST;

/// `EntryAffect`'s kind for a blow.
const DAMAGE: i16 = 1;
/// How much of the game's harm there can be, in percent.
pub(super) const SHARES: [i32; 2] = [0, 1000];

pub(super) fn side(s: Side) -> harm::Side {
    match s {
        Side::Any => harm::Side::Any,
        Side::Party => harm::Side::Party,
        Side::Foes => harm::Side::Foes,
        Side::Member(id) => harm::Side::Member(id),
        Side::Poison => harm::Side::Poison,
    }
}

fn share(s: &Share) -> harm::Share {
    harm::Share { by: side(s.by), on: side(s.on), percent: s.percent.clamp(SHARES[0], SHARES[1]) }
}

impl World {
    /// How much harm is done and how fast as the rules have it from here on, and whether
    /// one of them is to hear of the blows.
    pub(super) fn rules_harm(&mut self) {
        let rules = &self.carry.state.rules;
        let harm = &mut self.combat.scene.harm;
        harm.told = rules.listening(HookKind::BlowLanded);
        harm.shares.clear();
        harm.shares.extend(rules.shares().map(share));
        let paces = &mut self.combat.scene.paces;
        paces.clear();
        paces.extend(rules.paces().map(|p| Pace { who: side(p.who), percent: p.percent }));
    }

    /// Everybody of the party moves by the set the rules have them move by, and
    /// Kite on his Grunty by his.
    pub(super) fn rules_moves(&mut self) {
        let rules = &self.carry.state.rules;
        for &(member, who) in &self.combat.members {
            if let Some(actor) = self.combat.cast.get_mut(who) {
                actor.ch.move_as(rules.moves_as(member));
            }
        }
        if let Some(ride) = &mut self.combat.ride.obj {
            ride.kite.move_as(rules.moves_as(0));
        }
    }

    /// The frame's blows told to the rules, in the order they fell.
    pub(super) fn rules_blows(&mut self) {
        let blows = std::mem::take(&mut self.combat.scene.harm.blows);
        for b in blows {
            let chars = &self.combat.scene.chars;
            let who = |i: usize| crate::rules::of_scene(&self.combat, i, chars[i].ty() as u32);
            let hook = Hook::BlowLanded(BlowLanded {
                by: b.by.map(who),
                on: who(b.on),
                poison: b.poison,
                amount: b.amount,
                hp: b.hp,
                max_hp: chars[b.on].max_hp.into(),
                at: self.rules_place(),
            });
            let state = &mut self.carry.state;
            for a in state.rules.hook(self.volume, &hook, &mut state.save) {
                match a {
                    Action::Harm { whom: Fighter::On, hp } => self.harm(Some(b.on), b.by, hp),
                    Action::Harm { whom: Fighter::By, hp } => self.harm(b.by, Some(b.on), hp),
                    a => tracing::warn!("{a:?} is not taken at BlowLanded"),
                }
            }
        }
    }

    /// `hp` of damage to `on`, who stands, as by a blow of `by`'s. Being a
    /// rule's or the console's it is as much as they say, and no blow to tell
    /// a rule of, which might answer it with another.
    pub(super) fn harm(&mut self, on: Option<usize>, by: Option<usize>, hp: i32) {
        if let Some(on) = on.filter(|&on| hp > 0 && !self.combat.dead(on)) {
            self.combat.scene.harm.own = true;
            self.entry_affect(on, by, DAMAGE, [hp.min(MOST) as i16, 0, 0]);
            self.combat.scene.harm.own = false;
        }
    }
}
