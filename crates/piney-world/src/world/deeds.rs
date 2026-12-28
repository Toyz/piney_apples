//! Not the game's: what the rules have done to the party and to the foes
//! ([`Deed`]), and whom they keep from harm. Each is done as the game does it,
//! by its own affects. The console's `heal`, `god`, `kill`, `protect` and
//! `invite_party` are these too.

use piney_battle::event::{Event as Rule, Who};
use piney_battle::param::cond;
use piney_data::area::AreaTables;
use piney_data::store::Table;
use piney_rules::Deed;

use super::{World, kind};
use crate::combat::Show;

/// `EntryAffect`'s kinds.
const HP: i16 = 7;
const SP: i16 = 8;
const REVIVAL: i16 = 20;

/// The most HP and SP there are.
pub(super) const MOST: i32 = 9999;

/// The frames a broken Protect stays so here: a minute.
const BROKEN: i16 = 1800;

/// One who has joined the party.
pub struct Joined {
    pub slot: usize,
    /// They come with the next place, not here.
    pub later: bool,
}

impl World {
    /// `deed` done, as far as it can be here.
    pub fn deed(&mut self, deed: Deed) {
        match deed {
            Deed::Heal { member, hp, sp } => self.heal(member, hp, sp),
            Deed::Revive(member) => {
                if let Some(who) = self.fighter(member).filter(|&w| self.combat.dead(w)) {
                    self.entry_affect(who, None, REVIVAL, [0; 3]);
                }
            }
            Deed::Join(id) => {
                self.join(id);
            }
            Deed::Part(id) => self.party_remove(id),
            Deed::HarmFoes(hp) => {
                self.harm_foes(hp);
            }
            Deed::BreakProtects => {
                self.break_protects();
            }
        }
    }

    /// The rules told who is in the party, under a menu too, where a rule may
    /// have changed it.
    pub fn tell_party(&mut self) {
        self.carry.state.rules.party = self.party().into_iter().filter(|&id| id >= 0).collect();
    }

    /// The scene index of `id` of the party, where there is fighting.
    fn fighter(&self, id: i32) -> Option<usize> {
        let party = &self.combat.party;
        let slot = party.ids.iter().position(|&i| i == id).filter(|_| self.carry.scene.area != kind::TOWN)?;
        party.members[slot]
    }

    fn heal(&mut self, member: i32, hp: i32, sp: i32) {
        let Some(who) = self.fighter(member).filter(|&w| !self.combat.dead(w)) else { return };
        // As much as was said, and nothing to tell a rule of.
        self.combat.scene.harm.own = true;
        for (kind, n) in [(HP, hp), (SP, sp)].into_iter().filter(|g| g.1 > 0) {
            self.entry_affect(who, None, kind, [n.min(MOST) as i16, 0, 0]);
        }
        self.combat.scene.harm.own = false;
    }

    /// `id` into the party whatever the story says. In a Root Town they join
    /// at once (`ccParty::AddMember`, one the registry does not hold built at
    /// the Chaos Gate by `inviteSpc`); elsewhere they are registered with a
    /// slot and come with the next place. None where they are in it already
    /// or it is full.
    pub fn join(&mut self, id: i32) -> Option<Joined> {
        if self.party().contains(&id) {
            return None;
        }
        if let Ok(slot) = usize::try_from(self.party_add(id)) {
            return Some(Joined { slot, later: false });
        }
        let slot = usize::try_from(self.invite_next_area(id)).ok()?;
        Some(Joined { slot, later: true })
    }

    /// Whether the three keywords, by their numbers, make an area: each is one
    /// of its own place in an address.
    pub fn makes_area(&self, words: [i32; 3]) -> bool {
        let tables = AreaTables::of(self.volume);
        (0..).zip(words).all(|(slot, id)| tables.word(slot, id).is_some())
    }

    /// `hp` of damage from Kite to each foe standing, as by a blow of his:
    /// one it fells gives its experience and its drops. How many it hit.
    pub fn harm_foes(&mut self, hp: i32) -> usize {
        let c = &self.combat;
        let Some(kite) = c.kite.filter(|_| hp > 0) else { return 0 };
        let foes: Vec<usize> = c.enemies().into_iter().filter(|&e| !c.dead(e)).collect();
        for &e in &foes {
            self.harm(Some(e), Some(kite), hp);
        }
        foes.len()
    }

    /// Each foe's Protect broken for a minute, so that Data Drain takes it,
    /// with what a breaking hit raises (`CalcBattleDamage`): the effect, the
    /// sound and the marks. How many.
    pub fn break_protects(&mut self) -> usize {
        let c = &mut self.combat;
        let mut n = 0;
        for e in c.enemies() {
            let Some(foe) = c.scene.param_mut(e) else { continue };
            (foe.pp_count, foe.pp) = (BROKEN, 0);
            c.shows.push(Show::Rule(Rule::Protect { on: Who::Char(e), broken: 0, kind: -1 }));
            c.shows.push(Show::Rule(Rule::SetProtect { state: 0, on: Who::Char(e) }));
            n += 1;
        }
        n
    }

    /// The party at their full HP and SP, the fallen left down. How many.
    pub fn heal_party(&mut self) -> usize {
        let all: Vec<usize> = self.combat.members.iter().map(|m| m.1).collect();
        self.fill(&all)
    }

    /// Those a rule keeps from harm (`piney_rules::Action::Unharmed`), or
    /// with the console's `god` the whole party: at their full HP and SP, and
    /// got up where one frame's blows were more than those.
    pub fn keep_well(&mut self, all: bool) {
        let rules = &self.carry.state.rules;
        let kept = self.combat.members.iter().filter(|m| all || rules.is_unharmed(m.0));
        let kept: Vec<usize> = kept.map(|m| m.1).collect();
        self.get_up(&kept);
        self.fill(&kept);
    }

    fn fill(&mut self, who: &[usize]) -> usize {
        let mut n = 0;
        for &w in who {
            if let Some(ch) = self.combat.scene.chars.get_mut(w).filter(|ch| ch.hp > 0) {
                (ch.hp, ch.sp) = (ch.max_hp, ch.max_sp);
                n += 1;
            }
        }
        n
    }

    /// The fallen of `who` got up by the game's revival (condition 5 and its
    /// 78 frames), their HP back: by Kite, and he by one who stands.
    fn get_up(&mut self, who: &[usize]) {
        let down = |w: usize| {
            let ch = self.combat.scene.chars.get(w);
            ch.is_some_and(|ch| ch.hp <= 0 && !matches!(ch.cond[cond::DEAD], 0 | 5))
        };
        let kite = self.combat.kite;
        let mut up = self.combat.members.iter().map(|m| m.1).filter(|&m| !down(m));
        let standing = up.find(|&m| Some(m) != kite);
        let fallen: Vec<usize> = who.iter().copied().filter(|&w| down(w)).collect();
        for w in fallen {
            let by = if Some(w) == kite { standing } else { kite };
            self.entry_affect(w, by, REVIVAL, [0; 3]);
            if let Some(ch) = self.combat.scene.chars.get_mut(w) {
                ch.hp = ch.max_hp;
            }
        }
    }
}
