//! Not the game's: the healing done in a fight as the player's rules have it,
//! told to them with the skills used in it (docs/port/healing.md). The
//! battle's part is [`piney_battle::heal`].

use piney_battle::heal;
use piney_battle::rules::skill::{ANTIDOTE, RESURRECT, bits};
use piney_battle::tables::Tables;
use piney_rules::healing::{Origin, Pool, Share};
use piney_rules::hook::{Healed, SkillPage, SkillUsed, Target};
use piney_rules::{Hook, HookKind};

use super::World;
use super::harm::{SHARES, side};

fn share(s: &Share) -> heal::Share {
    let from = |o| match o {
        Origin::Spell => heal::Origin::Spell,
        Origin::Item => heal::Origin::Item,
        Origin::Regeneration => heal::Origin::Regeneration,
        Origin::Time => heal::Origin::Time,
        Origin::Drain => heal::Origin::Drain,
        Origin::Element => heal::Origin::Element,
    };
    let pool = |p| match p {
        Pool::Hp => heal::Pool::Hp,
        Pool::Sp => heal::Pool::Sp,
    };
    let percent = s.percent.clamp(SHARES[0], SHARES[1]);
    heal::Share { by: side(s.by), on: side(s.on), from: s.from.map(from), pool: s.pool.map(pool), percent }
}

/// The healings, by the skill whose like a skill is.
fn heals(t: &Tables, sid: i32) -> bool {
    matches!(t.skill_like(sid), 150..=155 | 295)
}

/// The page of the Skills menu that would have the skill (`SetSkillList`).
fn page(t: &Tables, sid: i32) -> SkillPage {
    let kind = t.skill(sid).map_or(0, |s| s.ty);
    match t.skill_like(sid) {
        2..=5 => SkillPage::Drain,
        ANTIDOTE..=RESURRECT => SkillPage::Recovery,
        _ if kind & bits::HEAL != 0 => SkillPage::Recovery,
        _ if kind & bits::BUFF != 0 => SkillPage::Strengthen,
        _ if kind & bits::DEBUFF != 0 => SkillPage::Weaken,
        _ if kind & bits::MAGIC != 0 => SkillPage::Magic,
        _ => SkillPage::Attack,
    }
}

/// What there is of `list` stays in it while it is wanted.
fn keep<T>(list: &mut Option<Vec<T>>, wanted: bool) {
    *list = wanted.then(|| list.take().unwrap_or_default());
}

fn taken<T>(list: &mut Option<Vec<T>>) -> Vec<T> {
    list.as_mut().map(std::mem::take).unwrap_or_default()
}

impl World {
    /// How much healing there is as the rules have it from here on, and
    /// whether one of them is to hear of it and of the skills used.
    pub(super) fn rules_healing(&mut self) {
        let rules = &self.carry.state.rules;
        let scene = &mut self.combat.scene;
        scene.care.shares.clear();
        scene.care.shares.extend(rules.healing().map(share));
        keep(&mut scene.care.healings, rules.listening(HookKind::Healed));
        keep(&mut scene.uses, rules.listening(HookKind::SkillUsed));
    }

    /// The skills begun in the frame told to the rules, in order.
    pub(super) fn rules_skills(&mut self) {
        for u in taken(&mut self.combat.scene.uses) {
            let t = &self.combat.data.t;
            let hook = Hook::SkillUsed(SkillUsed {
                by: self.fighter_told(u.by),
                on: u.on.map(|on| self.fighter_told(on)),
                skill: u.sid,
                page: page(t, u.sid),
                heals: heals(t, u.sid),
                cost: t.skill(u.sid).map_or(0, |s| s.cost),
                at: self.rules_place(),
            });
            self.rules_told(&hook);
        }
    }

    /// What was given back in the frame, likewise.
    pub(super) fn rules_healed(&mut self) {
        for h in taken(&mut self.combat.scene.care.healings) {
            let ch = &self.combat.scene.chars[h.on];
            let (pool, most) = match h.pool {
                heal::Pool::Hp => (Pool::Hp, ch.max_hp),
                heal::Pool::Sp => (Pool::Sp, ch.max_sp),
            };
            let from = match h.from {
                heal::Origin::Spell => Origin::Spell,
                heal::Origin::Item => Origin::Item,
                heal::Origin::Regeneration => Origin::Regeneration,
                heal::Origin::Time => Origin::Time,
                heal::Origin::Drain => Origin::Drain,
                heal::Origin::Element => Origin::Element,
            };
            let hook = Hook::Healed(Healed {
                by: h.by.map(|by| self.fighter_told(by)),
                on: self.fighter_told(h.on),
                from,
                skill: h.skill.map(i32::from),
                pool,
                amount: h.amount,
                had: h.had,
                most: most.into(),
                at: self.rules_place(),
            });
            self.rules_told(&hook);
        }
    }

    /// The one of scene index `i`, as a rule is told of them.
    fn fighter_told(&self, i: usize) -> Target {
        crate::rules::of_scene(&self.combat, i, self.combat.scene.chars[i].ty() as u32)
    }

    /// A hook that takes no action of its own.
    fn rules_told(&mut self, hook: &Hook) {
        let state = &mut self.carry.state;
        for a in state.rules.hook(self.volume, hook, &mut state.save) {
            tracing::warn!("{a:?} is not taken at {}", hook.kind().name());
        }
    }
}
