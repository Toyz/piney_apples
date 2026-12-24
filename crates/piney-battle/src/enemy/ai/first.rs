//! What Japan's Vol. 1 does in its own way (gcmn 0x00412080-0x00415bc0 of
//! that disc): the decisions whose shape America's Vol. 1 rewrote. Its foes
//! neither back off nor circle, take an affect in their own frame, and pick
//! among their attacks evenly. Those that differ in a rule or two are
//! switched where they stand ([`Cx::first`]). The differences are in
//! docs/engine/japanese-vol1.md ("The enemies' AI").

use super::*;
use crate::event::Event;
use crate::rules::affect;

/// The frame an act that found no end by itself is ended at (240 from
/// America's Vol. 1 on).
const LIMIT: i16 = 301;

/// `ccRandF()` (main 0x001ceb60) made positive: below 0.5.
fn chance(cc: &mut dyn Rng) -> u32 {
    let v = ee::div(ee::from_int(cc.rand()), 0x4f80_0000);
    if ee::lt(v, 0) { ee::mul(v, MINUS_ONE) } else { v }
}

/// Paralysed, asleep or held: a foe that does nothing.
fn stuck(cx: &Cx) -> bool {
    let c = &cx.ch().cond;
    c[cond::PARALYSIS] != 0 || c[cond::SLEEP] != 0 || c[cond::HOLD] != 0
}

/// `ccEnemy::affectEnemy` (0x00412c70) as `main` runs it on an affect
/// that landed since the last frame, the numbers and marks it shows handed
/// on. Whether it was a Data Drain.
pub(super) fn take_affect(cx: &mut Cx, e: &mut Enemy) -> bool {
    if !cx.ch().enemy_affected() {
        return false;
    }
    let mut ev = Vec::new();
    let drained = affect::affect_enemy(cx.t, cx.scene, cx.me, &mut ev);
    for x in ev {
        match x {
            Event::EnemyRetarget(_) => {
                select_target(cx, e);
            }
            x => cx.out.push(Out::Rule(x)),
        }
    }
    drained
}

/// `ccEnemy::setAct(act)` (0x00412570): an attack with none ready is a
/// wait, and the count restarts even when the act stays.
pub(super) fn set_act(cx: &mut Cx, e: &mut Enemy, a: i16) {
    e.act_num = if a == act::ATTACK && !select_attack(cx, e) { act::WAIT } else { a };
    e.act_cnt = 0;
}

/// `ccEnemy::selectSkillTarget(spp)` (0x00414d20): whom a heal, a buff or a
/// debuff would be cast on within its `triggerRange`: a heal, the foe with
/// the least of its HP left, under half; the others anyone of the side, by
/// the lowest draw, whatever they already have.
pub(super) fn select_skill_target(cx: &mut Cx, sk: &SkillParam) -> Option<usize> {
    let heal = sk.ty & bits::HEAL != 0;
    let list = if heal || sk.ty & bits::BUFF != 0 {
        cx.scene.ene_list.clone()
    } else if sk.ty & bits::DEBUFF != 0 {
        cx.scene.pc_list.clone()
    } else {
        return None;
    };
    let mut best: Option<(usize, u32)> = None;
    for c in list {
        if !check_skill_range(cx.scene, cx.t.volume, cx.me, c, sk.trigger_range) {
            continue;
        }
        let v = if heal {
            let ch = &cx.scene.chars[c];
            let left = ee::div(ee::from_int(i32::from(ch.hp)), ee::from_int(i32::from(ch.max_hp)));
            if !ee::lt(left, F_HALF) {
                continue;
            }
            left
        } else {
            chance(cx.cc)
        };
        // -1 is its "none yet", which a foe below 0 HP can equal.
        if best.is_none_or(|(_, b)| !ee::le(b, v) || ee::cmp(MINUS_ONE, b).is_eq()) {
            best = Some((c, v));
        }
    }
    best.map(|(c, _)| c)
}

/// `ccEnemy::selectAttack` (0x00414fb0): charmed or confused the first slot,
/// a usable heal or revival next, else `ccRand() % n`, which is below 0 for
/// half the draws: then none, unless it divides.
pub(super) fn select_attack(cx: &mut Cx, e: &mut Enemy) -> bool {
    let n = check_skill_list(cx, e);
    let c = &cx.ch().cond;
    if c[cond::CHARM] != 0 || c[cond::CONFUSION] != 0 {
        return take_first_slot(e);
    }
    if n == 0 {
        return false;
    }
    let num = e.skill_num.clamp(0, 6) as usize;
    let list = &e.skill_list[..num];
    let slot = list.iter().position(|s| s.int_flag && s.atk_flag).or_else(|| {
        let k = usize::try_from(cx.cc.rand() % n).ok()?;
        (0..num).filter(|&i| list[i].atk_flag).nth(k)
    });
    slot.map(|i| take_skill(e, i)).is_some()
}

/// `ccEnemy::defaultThink` (0x00413770): waiting, a foe chases a target
/// beyond `atkRangeC`, closes in within `atkRangeA`, else attacks; closing
/// in ends beyond `atkRangeB`, a chase within it.
pub(super) fn default_think(cx: &mut Cx, e: &mut Enemy) {
    if !(act::WAIT..=act::DEAD).contains(&e.act_num) {
        return;
    }
    let tp = think(cx.t, e);
    if e.act_cnt == 0 && matches!(e.act_num, act::ATTACK | act::DAMAGE) {
        e.action_flag = false;
    }
    e.act_cnt = e.act_cnt.wrapping_add(1);
    match e.act_num {
        act::WAIT if stuck(cx) => {}
        act::WAIT if e.target_flag => {
            if !ee::le(e.target_dist, tp.atk_range_c) {
                set_act(cx, e, act::CHASE);
            } else if !is_zero(tp.atk_range_a) && ee::lt(e.target_dist, tp.atk_range_a) {
                set_act(cx, e, act::CLOSE);
            } else if e.atk_dellay == 0 {
                set_act(cx, e, act::ATTACK);
            }
        }
        act::WAIT => {
            if select_target(cx, e) {
                set_act(cx, e, act::CHASE);
            } else if e.act_cnt & 0x3f == 0 && cx.cc.rand() & 1 != 0 {
                set_act(cx, e, act::WANDER);
            }
        }
        act::CLOSE => {
            if !e.target_flag {
                set_act(cx, e, act::STOP);
            } else if !ee::le(e.target_dist, tp.atk_range_b) {
                set_act(cx, e, act::ATTACK);
            }
        }
        act::WANDER => {
            if e.act_cnt & 0xff == 0 && cx.cc.rand() & 3 != 0 {
                set_act(cx, e, act::STOP);
            }
            if select_target(cx, e) {
                set_act(cx, e, act::CHASE);
            }
        }
        act::CHASE => {
            if !e.target_flag || ee::lt(e.target_dist, tp.atk_range_b) {
                set_act(cx, e, act::STOP);
            }
            if e.act_cnt >= LIMIT && cx.cc.rand() & 7 == 0 {
                set_act(cx, e, act::ATTACK);
            }
        }
        act::RETURN => {
            let late = e.act_cnt >= LIMIT && e.act_cnt & 0x1f == 0;
            if ee::le(e.base_dist, tp.territory) || (late && cx.cc.rand() & 1 != 0) {
                set_act(cx, e, act::STOP);
            }
        }
        act::STOP => {
            if ee::lt(e.speed, ONE) {
                e.speed = 0;
                set_act(cx, e, act::WAIT);
            }
        }
        act::ATTACK => {
            if (e.atk_num == 4 || e.atk_num == 5)
                && let Some(sk) = e.skill_param.and_then(|r| r.get(cx.t, e.ene_id))
                && skill::range_check(sk, e.target_dist)
            {
                cx.out.push(Out::Hold { target: e.target });
            }
            if e.action_flag || e.act_cnt >= LIMIT {
                set_act(cx, e, act::WAIT);
                e.action_flag = false;
                set_interval(cx, e);
            }
            if !e.target_flag {
                set_act(cx, e, act::WAIT);
            }
        }
        act::DAMAGE => {
            if e.action_flag {
                let strike = !stuck(cx) && e.atk_dellay == 0 && select_target(cx, e);
                set_act(cx, e, if strike { act::ATTACK } else { act::WAIT });
                e.action_flag = false;
            } else if e.act_cnt >= LIMIT {
                set_act(cx, e, act::WAIT);
            }
        }
        _ => {}
    }
}

/// `ccEnemyG::thinkEGGold` (0x00423500), a gold goblin's think: it shakes
/// nothing off, and only type 4 ever strikes back; the others turn and run as
/// soon as the target is within `atkRangeC`.
pub(super) fn think_gold(cx: &mut Cx, e: &mut Enemy) {
    if !(act::WAIT..=act::DEAD).contains(&e.act_num) {
        return;
    }
    let tp = think(cx.t, e);
    let strikes = e.ene_type == 4;
    if e.act_num == act::ATTACK && !strikes {
        set_act(cx, e, act::STOP);
        return;
    }
    if e.act_cnt == 0 && matches!(e.act_num, act::ATTACK | act::DAMAGE) {
        e.action_flag = false;
    }
    e.act_cnt = e.act_cnt.wrapping_add(1);
    match e.act_num {
        act::WAIT if cx.ch().cond[cond::HOLD] != 0 => {}
        act::WAIT if e.target_flag => {
            let next = if !ee::le(e.target_dist, tp.atk_range_c) {
                act::CHASE
            } else if ee::lt(e.target_dist, tp.atk_range_a) || !strikes {
                act::CLOSE
            } else if e.atk_dellay == 0 {
                act::ATTACK
            } else {
                act::STOP
            };
            set_act(cx, e, next);
        }
        act::WAIT => {
            if select_target(cx, e) {
                set_act(cx, e, act::CHASE);
            } else if e.act_cnt & 0x3f == 0 && cx.cc.rand() & 1 != 0 {
                set_act(cx, e, act::WANDER);
            }
        }
        act::CLOSE => {
            if !e.target_flag || !ee::le(e.target_dist, tp.atk_range_b) {
                set_act(cx, e, act::STOP);
            }
        }
        act::WANDER => {
            if e.act_cnt & 0xff == 0 && cx.cc.rand() & 3 != 0 {
                set_act(cx, e, act::STOP);
            }
            if select_target(cx, e) {
                set_act(cx, e, act::CHASE);
            }
        }
        act::CHASE => {
            if !e.target_flag {
                set_act(cx, e, act::STOP);
            } else if ee::lt(e.target_dist, tp.atk_range_b) {
                set_act(cx, e, act::WAIT);
            }
        }
        act::RETURN => {
            if ee::lt(e.base_dist, tp.territory) {
                set_act(cx, e, act::STOP);
            }
        }
        act::STOP => {
            if ee::lt(e.speed, ONE) {
                e.speed = 0;
                set_act(cx, e, act::WAIT);
            }
            if e.act_cnt >= 33 && cx.cc.rand() & 3 == 0 {
                match cx.cc.rand() & 3 {
                    0 => set_act(cx, e, act::CHASE),
                    1 => set_act(cx, e, act::CLOSE),
                    _ => {
                        e.speed = 0;
                        set_act(cx, e, act::WAIT);
                    }
                }
            }
        }
        act::ATTACK => {
            if e.action_flag || e.act_cnt >= LIMIT {
                set_act(cx, e, act::WAIT);
                e.action_flag = false;
                set_interval(cx, e);
            }
            if !e.target_flag {
                set_act(cx, e, act::WAIT);
            }
        }
        act::DAMAGE if e.action_flag => {
            set_act(cx, e, act::WAIT);
            e.action_flag = false;
        }
        _ => {}
    }
}

/// `ccEnemy::interruptThink` (0x00413da0): any blow, a miss too, makes a
/// foe that is not attacking flinch, whatever its level; one that has lost
/// itself slows to a stop as its delay runs out.
pub(super) fn interrupt_think(cx: &mut Cx, e: &mut Enemy) {
    let me = cx.me;
    let tp = think(cx.t, e);
    if e.target_flag && e.act_num != act::ATTACK && !ee::le(e.target_dist, tp.view_range) {
        clear_target(e);
        e.speed = 0;
        set_act(cx, e, act::WAIT);
    }
    if !ee::le(e.base_dist, tp.area) && (act::WAIT..=act::CHASE).contains(&e.act_num) {
        let moving = e.act_num != act::WAIT;
        clear_target(e);
        set_act(cx, e, act::RETURN);
        e.act_cnt = i16::from(moving);
    }
    let c = &cx.ch().cond;
    let mad = c[cond::CHARM] != 0 || c[cond::CONFUSION] != 0;
    if std::mem::replace(&mut e.mad_flag, mad) && !mad {
        select_target(cx, e);
    }
    if e.mad_flag {
        select_target(cx, e);
        if e.target == Some(me) {
            if e.atk_dellay > 0 {
                e.atk_dellay -= 1;
            }
            if e.act_num == act::CLOSE || e.act_num == act::CHASE {
                if e.atk_dellay == 0 {
                    set_act(cx, e, act::ATTACK);
                } else if e.atk_dellay < 16 {
                    set_act(cx, e, act::STOP);
                }
            }
        }
    }
    if stuck(cx) && !(act::ATTACK..=act::DEAD).contains(&e.act_num) {
        clear_target(e);
        e.speed = 0;
        set_act(cx, e, act::WAIT);
    }
    if let Some((kind, _)) = cx.scene.chars[me].take_enemy_affect() {
        let gone = cx.ch().hp <= 0;
        match kind {
            1 | 3 if gone => set_act(cx, e, act::DYING),
            1 if e.act_num != act::ATTACK && e.act_num != act::DAMAGE => set_act(cx, e, act::DAMAGE),
            20 if cx.ch().cond[cond::DEAD] == 2 => {
                cx.scene.chars[me].cond[cond::DEAD] = 0;
                set_act(cx, e, act::WAIT);
            }
            _ => {}
        }
    }
    die(cx, e);
    if cx.ch().hp <= 0 && e.act_num < act::DYING {
        set_act(cx, e, act::DYING);
    }
}
