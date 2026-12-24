//! What Japan's Vol. 1 does in its own way (gcmn 0x005290e0-0x0053bac0 of
//! that disc): the decisions whose shape America's Vol. 1 rewrote. Those that
//! differ in a rule or two are switched where they stand
//! ([`Ctx::first`]). The differences are in docs/engine/japanese-vol1.md
//! ("The party's AI").

use super::*;

/// Who sees to a need: the member itself, another member it asked, or no
/// one.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Me,
    Other,
    NoOne,
}

/// The message kinds of a need, by skill and by item.
#[derive(Clone, Copy)]
struct Kinds {
    skill: i32,
    item: i32,
}

const HEAL: Kinds = Kinds { skill: 0x20000, item: 0x80000 };
const REVIVE: Kinds = Kinds { skill: 0x50000, item: 0xb0000 };

/// The kinds of a cure: Rip Teyn's (178) or Rip Synk's (179).
fn cure_kinds(sid: i32) -> Kinds {
    if sid == 178 { Kinds { skill: 0x30000, item: 0x90000 } } else { Kinds { skill: 0x40000, item: 0xa0000 } }
}

/// Whose attack [`Ctx::attack_first`] is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Attacker {
    /// Kite, his AI driving him: his normal attack starts within
    /// `attackRange`.
    Kite,
    /// A member: within `armsRange`, and its first turn may choose a skill
    /// whatever the `cycle`.
    Member,
}

impl Ctx<'_> {
    /// `ccAI::SelectAttackSkill(tp)` (gcmn 0x0053add0): the skill to open on
    /// `tp` with, or none. One candidate is kept where America's keeps four:
    /// no items, no chance of a lesser one, and `mercy` holds from the first
    /// action on.
    pub(super) fn select_attack_skill_first(&mut self, me: usize, tp: usize) -> Option<i32> {
        let body = self.ai(me).body;
        let list = self.skill_list(self.body_id(me)).map(i32::from);
        let able = |&s: &i32| s != -1 && matches!(skill_check_type(self.t, s), 0 | 1) && self.cost_ok(body, s);
        if !list.iter().any(able) {
            return None;
        }
        let hp = i32::from(self.scene.chars[tp].hp).wrapping_sub(self.crew.sys.calc_estimate_damage(tp, 5));
        if hp <= 0 {
            return None;
        }
        let prm = param_of(self.t, self.ai(me));
        let mercy = prm.mercy != 0;
        let blade = self.scene.chars[body].spc().is_some_and(|p| p.job == 5);
        if hp < self.value(body, tp, 1).wrapping_mul(3) && mercy && !blade {
            return None;
        }
        let limit = self.sp_limit(body, i32::from(prm.saving_sp))?;
        let mask = self.ai(me).skill_mask;
        let (mut best, mut best_cost, mut chosen) = (0, 99999, None);
        for (kind, allowed) in [(1, mask & 2 != 0), (0, !blade && mask & 1 != 0)] {
            if !allowed {
                continue;
            }
            for s in list {
                if s == -1 || skill_check_type(self.t, s) != kind || (kind == 1 && (2..=5).contains(&s)) {
                    continue;
                }
                let cost = self.t.skill(s).map_or(0, |p| p.cost);
                if limit < cost {
                    continue;
                }
                let dmg = self.value(body, tp, s);
                let dearer = best_cost < cost && ee_div(dmg, best) < ee_div(cost, best_cost);
                let overkill = !blade && mercy && hp < best && hp < dmg;
                if dmg < best || dearer || overkill {
                    continue;
                }
                (best, best_cost, chosen) = (dmg, cost, Some(s));
            }
        }
        chosen
    }

    /// `ccFellow::Attack(tp, n)` (gcmn 0x003fe7c0) and `ccPlayer::Attack`
    /// (0x005404b0), as `by` says: being able (`CheckAction(3)`) is asked
    /// once, first; no item; the normal attack has one range, moving or not.
    /// With no skill chosen it asks for skill 0, which has no range.
    pub(crate) fn attack_first(&mut self, body: usize, tp: usize, by: Attacker) -> i32 {
        if self.scene.chars[body].skill_id >= 2 {
            return 1;
        }
        if !self.can_act(body, 3) {
            return 0;
        }
        let me = body;
        let mut sid = 1;
        let first_time = by == Attacker::Member && std::mem::take(&mut self.ai_mut(me).first_time);
        let cycle = self.crew.spc.get(&body).map_or(0, |s| s.cycle);
        if first_time || cmod(cycle, 180) == 0 {
            let c = &self.scene.chars[body].cond;
            if c[cond::CONFUSION] == 0 && c[cond::CHARM] == 0 && self.check_skill_mask(me) & 3 != 0 {
                sid = self.select_attack_skill_first(me, tp).unwrap_or(0);
            }
        }
        self.crew.spc.entry(body).or_default().target_char = Some(tp);
        let dist = distance_to_target(self.t.volume, self.scene, body, Some(tp));
        let falling = self.scene.chars[tp].cond[cond::DEAD] == 1;
        let request = |ctx: &mut Self, sid| ctx.call(Call::SkillRequest { me: body, target: Some(tp), sid });
        let near = if sid == 1 {
            if self.scene.chars[body].skill_id == 1 {
                if falling {
                    request(self, 0);
                }
                return 1;
            }
            if falling {
                return 0;
            }
            let a = self.ai(me);
            let unknown = ee::cmp(MINUS_ONE, dist) == std::cmp::Ordering::Equal;
            let p = param_of(self.t, a);
            let range = if by == Attacker::Kite { p.attack_range } else { p.arms_range };
            ee::le(if unknown { a.dist_tg } else { dist }, range)
        } else {
            self.t.skill(sid).is_some_and(|k| crate::rules::skill::range_check(k, dist))
        };
        if !near {
            return -1;
        }
        if falling {
            return 0;
        }
        request(self, sid);
        let a = self.ai_mut(me);
        a.atk_target_cnt = a.atk_target_cnt.wrapping_add(1);
        if sid != 1 {
            self.announce(me, tp, sid);
        }
        1
    }

    /// The damage of `sid` on `tp`, told to itself at once (0x10008).
    fn announce(&mut self, me: usize, tp: usize, sid: i32) {
        let body = self.ai(me).body;
        let id = self.crew.sys_msg_id(body) as u16;
        let dmg = self.value(body, tp, sid);
        self.crew.send(SysMsg::new(0x10008, id, id).carrying(dmg, Some(tp)), 0);
    }

    /// `checkSkillOtherSPC(ch, sid)` (gcmn 0x0053b810): in a party of three,
    /// the other AI-driven member with the skill and the SP, whatever its
    /// condition. The flag is always 0, its own skill.
    pub(super) fn check_skill_other_first(&mut self, me: usize, sid: i32) -> Option<usize> {
        self.crew.check_skill_other_flag = 0;
        self.others_first(me).find(|&c| self.check_skill_list(c, sid) && self.cost_ok(c, sid))
    }

    /// `checkHealSkillOtherSPC(ch)` (gcmn 0x0053b960): the same for a heal,
    /// by skill or, with the flag 1, by item.
    pub(super) fn check_heal_skill_other_first(&mut self, me: usize) -> Option<usize> {
        let by_skill = |ctx: &Self, c: usize| ctx.check_heal_hp_skill(c) != 0;
        let found = self.others_first(me).find(|&c| by_skill(self, c) || self.search_item_list_by_heal(c, 1) != -1);
        self.crew.check_heal_skill_other_flag = i32::from(found.is_some_and(|c| !by_skill(self, c)));
        found
    }

    /// The members of slots 1 and 2 other than `me`, in a party of three.
    fn others_first(&self, me: usize) -> impl Iterator<Item = usize> + use<> {
        let mine = self.party.slot_of(i32::from(self.body_id(me)));
        let full = self.party.num >= 3;
        let members = self.party.members;
        (1..3usize).filter(move |&n| full && n as i32 != mine).filter_map(move |n| members[n])
    }

    /// `ccAI::ChatCommandHealPlz` (gcmn 0x0052fa50): a member allowed to
    /// heal, able and not in a skill sees to one need: the dead, itself, the
    /// member with the least HP, its own condition, the others'. Out of
    /// battle the command is then done, whatever it was. Always returns 0:
    /// the member goes on to act in the same frame.
    pub(super) fn chat_command_heal_plz_first(&mut self, me: usize) -> i32 {
        let body = self.ai(me).body;
        let ch = &self.scene.chars[body];
        if self.ai(me).skill_mask & 4 == 0 || !free(ch) || ch.cond[cond::DEAD] != 0 || ch.skill_id >= 2 {
            return 0;
        }
        if self.see_to_needs(me) == Seen::Me {
            self.done_first(me);
        }
        self.duty_over(me);
        0
    }

    /// The end of a heal, buff or debuff duty out of battle: nothing more
    /// allowed, the command dropped, the first turn over.
    fn duty_over(&mut self, me: usize) {
        if self.game.in_battle != 1 {
            let a = self.ai_mut(me);
            a.skill_mask = 0;
            a.drop_chat_cmd();
            a.first_time = false;
        }
    }

    /// The needs of [`Ctx::chat_command_heal_plz_first`] in their order, down
    /// to the first the member sees to itself. Asked of another member, a
    /// need is passed over and the next is looked at; but an ailment of
    /// another member's, once passed on, is the last.
    fn see_to_needs(&mut self, me: usize) -> Seen {
        let body = self.ai(me).body;
        let alone = self.ai(me).self_flag;
        if !alone && self.revive_first(me) == Seen::Me {
            return Seen::Me;
        }
        let whole = i32::from(self.ai(me).chat_cmd_flag == 2);
        let hurt = |ctx: &Self, c: usize| {
            ctx.check_need_healing(me, Some(c), whole) && !ctx.check_solution(HEAL.skill, Some(c))
        };
        let alive = |ctx: &Self, c: usize| ctx.scene.chars[c].cond[cond::DEAD] == 0;
        if hurt(self, body) && self.heal_first(me, body) == Seen::Me {
            return Seen::Me;
        }
        if !alone {
            // Of two with as little HP the later one.
            let hp = |c: usize| self.scene.chars[c].hp;
            let worst = self
                .fellows_first(me)
                .rev()
                .filter(|&c| alive(self, c) && hurt(self, c) && hp(c) <= 9999)
                .min_by_key(|&c| hp(c));
            if let Some(c) = worst
                && self.heal_first(me, c) == Seen::Me
            {
                return Seen::Me;
            }
        }
        if self.cure_first(me, body) == Seen::Me {
            return Seen::Me;
        }
        if alone {
            return Seen::NoOne;
        }
        for c in self.fellows_first(me) {
            if alive(self, c) {
                let seen = self.cure_first(me, c);
                if seen != Seen::NoOne {
                    return seen;
                }
            }
        }
        Seen::NoOne
    }

    /// The party's characters but the member itself, by slot.
    fn fellows_first(&self, me: usize) -> impl DoubleEndedIterator<Item = usize> + use<> {
        let id = i32::from(self.body_id(me));
        let (ids, members) = (self.party.ids, self.party.members);
        let n = self.party.num.clamp(0, 3) as usize;
        (0..n).filter(move |&n| ids[n] != id).filter_map(move |n| members[n])
    }

    /// Plan the use of the skill of a kind on `c` in 30 frames.
    fn plan_skill(&mut self, me: usize, kind: i32, c: usize) {
        let id = self.crew.sys_msg_id(me) as u16;
        let name = i32::from(self.crew.sys_msg_id(c)) | kind;
        self.crew.send(SysMsg::new(name, id, id), 30);
    }

    /// Plan the use of `item` on `c` in 60 frames; or, out of battle and half
    /// the time, ask `other` to see to it by its own skill or item (`flag`).
    /// The message to it carries the asking member's item and, for an
    /// ailment, `named`: the asking member's id in place of `c`'s.
    fn plan_item(
        &mut self,
        me: usize,
        kinds: Kinds,
        c: usize,
        item: i32,
        other: impl Fn(&mut Self) -> (Option<usize>, bool),
        named: usize,
    ) -> Seen {
        let id = self.crew.sys_msg_id(me) as u16;
        if self.game.in_battle == 0
            && let (Some(o), by_item) = other(self)
            && (self.rng.rand() >> 3) & 1 != 0
        {
            let name = i32::from(self.crew.sys_msg_id(named)) | if by_item { kinds.item } else { kinds.skill };
            let to = self.crew.sys_msg_id(o) as u16;
            self.crew.send(SysMsg::new(name, id, to).carrying(item, None), 60);
            return Seen::Other;
        }
        let name = i32::from(self.crew.sys_msg_id(c)) | kinds.item;
        self.crew.send(SysMsg::new(name, id, id).carrying(item, None), 60);
        Seen::Me
    }

    /// The first of the dead no one sees to, by Rip Maen (180) or its item.
    fn revive_first(&mut self, me: usize) -> Seen {
        let skill = self.check_skill_list(me, 180) && self.cost_ok(me, 180);
        let item = self.search_item_list_by_skill(me, 180);
        if !skill && item == -1 {
            return Seen::NoOne;
        }
        let dead = self
            .fellows_first(me)
            .find(|&c| self.scene.chars[c].cond[cond::DEAD] != 0 && !self.check_solution(REVIVE.skill, Some(c)));
        let Some(c) = dead else { return Seen::NoOne };
        let seen = if skill {
            self.plan_skill(me, REVIVE.skill, c);
            Seen::Me
        } else {
            let other = |ctx: &mut Self| (ctx.check_skill_other_first(me, 180), ctx.crew.check_skill_other_flag != 0);
            self.plan_item(me, REVIVE, c, item, other, c)
        };
        if seen == Seen::Me {
            self.chat(me, Chat::ResurrectStart);
        }
        seen
    }

    /// Heal `c` (the member itself without a word) by skill or item.
    fn heal_first(&mut self, me: usize, c: usize) -> Seen {
        let seen = if self.check_heal_hp_skill(me) != 0 {
            self.plan_skill(me, HEAL.skill, c);
            Seen::Me
        } else {
            let ch = &self.scene.chars[c];
            let item = self.search_item_list_by_heal(me, i32::from(ch.max_hp) - i32::from(ch.hp));
            if item == -1 {
                return Seen::NoOne;
            }
            let other =
                |ctx: &mut Self| (ctx.check_heal_skill_other_first(me), ctx.crew.check_heal_skill_other_flag != 0);
            self.plan_item(me, HEAL, c, item, other, c)
        };
        if seen == Seen::Me && c != self.ai(me).body {
            self.chat(me, Chat::HealStart);
        }
        seen
    }

    /// Cure what ails `c`. A cure of its own already planned sends the member
    /// to its items, one of another's leaves that member be.
    fn cure_first(&mut self, me: usize, c: usize) -> Seen {
        let ails = self.check_condition_minus(me, Some(c), -3);
        if ails == 0 {
            return Seen::NoOne;
        }
        let own = c == self.ai(me).body;
        let sid = crate::rules::skill::recovery_check(ails);
        let kinds = cure_kinds(sid);
        let planned = |ctx: &Self, kind: i32| {
            let name = i32::from(ctx.crew.sys_msg_id(c)) | kind;
            ctx.crew.sys.search_history(name, 90).is_some() || ctx.crew.sys.search_delay(name)
        };
        let able = self.check_skill_list(me, sid) && self.cost_ok(me, sid);
        let by_skill = able && !planned(self, kinds.skill);
        if able && !by_skill && !own {
            return Seen::NoOne;
        }
        let seen = if by_skill {
            self.plan_skill(me, kinds.skill, c);
            Seen::Me
        } else {
            let item = self.search_item_list_by_skill(me, sid);
            if item <= 0 || planned(self, kinds.item) {
                return Seen::NoOne;
            }
            let other = |ctx: &mut Self| (ctx.check_skill_other_first(me, sid), ctx.crew.check_skill_other_flag != 0);
            self.plan_item(me, kinds, c, item, other, me)
        };
        if seen == Seen::Me && !own {
            self.chat(me, Chat::CureStart);
        }
        seen
    }

    /// The tail of `ccAI::ChatCommandDeBuffPlz` (gcmn 0x00530e70) and
    /// `ChatCommandBuffPlz` (0x00531270): the first use planned ends the turn
    /// (1) and the first turn, but for the skill of the field's own element,
    /// which leaves `firstTime`; with none the duty is over.
    pub(super) fn plz_first(&mut self, me: usize, buff: bool) -> i32 {
        for (sid, own) in self.plz_tries(me, buff) {
            let planned =
                if buff { self.buff_for_unused_fellow(me, sid, 0) } else { self.debuff_for_unused_enemy(me, sid, 0) };
            if planned != 0 {
                if !own {
                    self.done_first(me);
                }
                return 1;
            }
        }
        self.duty_over(me);
        0
    }

    /// `ccAI::ReadSysMsg` (gcmn 0x005357e0): the queue is read as in
    /// America's, each message by its own sender; a use out of reach is not
    /// asked again, no use is remarked on, and of the broadcasts only 1 and 4
    /// are answered. Always returns 0.
    pub(super) fn read_sys_msg_first(&mut self, me: usize) -> i32 {
        let body = self.ai(me).body;
        while self.ai(me).sys_msg.msg_num != 0 {
            let e = &self.ai(me).sys_msg;
            let m = e.msg[e.msg_top as usize];
            let me_id = e.id as u16;
            let own = i32::from(m.sender) == i32::from(e.id);
            let low = m.name & 0xffff;
            let answer = |ctx: &mut Self| {
                if !own {
                    ctx.crew.send(SysMsg::new(0x10002, me_id, m.sender), 0);
                }
            };
            match (m.name as u32) >> 16 {
                0 if low == 6 && self.can_act(body, 5) => {
                    self.crew.spc.entry(body).or_default().act_num = 1;
                    answer(self);
                }
                0 if low == 7 => {
                    self.call(Call::TransferOut { ch: body });
                    answer(self);
                }
                1 if matches!(low, 1 | 4) => self.read_broadcast(me, &m, low, own),
                kind @ 2..=5 => {
                    let tp = self.crew.entry_char(low);
                    let sid = match kind {
                        2 => self.search_heal_skill_of(me, tp),
                        3 => 178,
                        4 => 179,
                        _ => 180,
                    };
                    self.use_skill(me, sid, tp);
                    self.done_command(me, &[16]);
                }
                6 => {
                    self.use_skill(me, m.param, m.pointer);
                    self.done_command(me, &[18, 17]);
                }
                kind @ 7..=0xb => {
                    let tp = if kind == 7 { m.pointer } else { self.crew.entry_char(low) };
                    self.use_item(me, m.param, tp);
                    self.done_command(me, &[16]);
                }
                _ => {}
            }
            self.ai_mut(me).sys_msg.drop_front();
        }
        0
    }

    /// `ccAI::Reconnoiter` (gcmn 0x005393f0): the target by strategy as in
    /// America's (4 keeps the one it has); then the member goes for a target
    /// within its `territory`, and for any other but a player character's
    /// kind too, as the test meant for bosses asks only for a type.
    /// Neither turns the navigation over.
    pub(super) fn reconnoiter_first(&mut self, me: usize) -> i32 {
        const FOES: i32 = 224;
        let body = self.ai(me).body;
        let flag = party_flag(&self.scene.chars[body]);
        let ours = flag == 1;
        let kite = self.party.members[0];
        let kites = kite.and_then(|k| self.crew.spc.get(&k)).copied().unwrap_or_default();
        let a = self.ai(me);
        let tgt = match a.strategy {
            _ if !ours => self.search_target(me, FOES, 0),
            _ if a.go_back_flag => None,
            0 | 3 => self.search_target(me, FOES, 0),
            1 => {
                let foe = kites.target_char.filter(|&t| {
                    let c = &self.scene.chars[t];
                    self.scene.listed(t) && c.ty() as u32 & 0x0700_000f == 0 && matches!(c.cond[cond::DEAD], 0 | 1)
                });
                foe.or_else(|| self.search_target(me, FOES, 0))
            }
            2 => {
                let wait = matches!(a.mode, 1 | 3) && (kite.is_some_and(|k| self.can_act(k, 4)) || kites.stop_cnt < 15);
                if wait { None } else { self.search_target(me, FOES, 0) }
            }
            4 => a.target,
            _ => None,
        };
        let able = self.can_act(body, 0);
        let Some(tgt) = tgt else {
            if matches!(self.ai(me).mode, 1 | 5) || !able {
                return 0;
            }
            self.go_for(me, None);
            return self.enter(me, 1);
        };
        if !able {
            return 0;
        }
        let strategy = self.ai(me).strategy;
        if flag != 0 && matches!(strategy, 3 | 4) {
            self.aim(me, Some(tgt));
            let d = self.dist(me, Some(tgt));
            self.ai_mut(me).dist_tg = d;
            return 0;
        }
        let prm = param_of(self.t, self.ai(me));
        let d = self.dist(me, Some(tgt));
        let typed = self.scene.chars[tgt].ty() != 0;
        let mut mode = 3;
        if flag != 0 && strategy != 1 && !ee::le(d, prm.territory) {
            if self.ai(me).mode == 2 && typed && !ee::le(d, prm.caution_range) {
                self.go_for(me, None);
                return self.enter(me, 1);
            }
            mode = if typed { 3 } else { 2 };
        }
        self.go_for(me, Some(tgt));
        self.ai_mut(me).dist_tg = d;
        let changed = self.enter(me, mode);
        if changed != 0 && mode == 3 && ours {
            self.chat(me, Chat::AttackTarget(Some(tgt)));
        }
        changed
    }

    /// [`Ctx::aim`] at `tgt`, no longer following Kite.
    fn go_for(&mut self, me: usize, tgt: Option<usize>) {
        self.aim(me, tgt);
        self.ai_mut(me).follow_sw = false;
    }
}
