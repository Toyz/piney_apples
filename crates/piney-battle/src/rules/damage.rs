//! Hit and damage: `ccChar::CalcBattleDamage` (gcmn 0x0056d910) with the
//! protect gauge, Exdefense, element absorption and the equipment's effects;
//! `ccSkillDamage` (0x00573e60), a skill on its target or area; and
//! `ccSkillDamageValue` (0x00594e90), the party AI's estimate. Integer
//! arithmetic is the EE's C (products wrap at 32 bits, division truncates,
//! stored fields wrap at 16); `mag` is a float's bits, scaled by `cvt.s.w`,
//! `mul.s` and libgcc `__fixsfsi`.

use piney_data::field::ee;
use piney_data::volume::{Revision, Volume};

use crate::chara::{AffectFunc, Char, Env, cdiv, check_char_attribute};
use crate::event::{Event, Events, Who};
use crate::heal::{self, Origin};
use crate::param::{SkillParam, cond, elm, ty};
use crate::rand::Rng;
use crate::rules::BattleCx;
use crate::rules::skill::{bits, skill_attribute};
use crate::scene::Scene;
use crate::tables::Tables;

/// 2.0f: an attribute critical.
pub const F_TWO: u32 = 0x4000_0000;
/// 0.5f: an area skill's splash (type bit 0x8000) on the others.
pub const F_HALF: u32 = 0x3f00_0000;
use piney_data::vu0::ONE;

/// libgcc's `__fixsfsi` (main 0x00129c18) on a float's bits: truncate,
/// saturate at the int range; exponent 0 is 0.
pub fn fptosi(bits: u32) -> i32 {
    if (bits >> 23) & 0xff == 0 {
        return 0;
    }
    ee::to_int(bits)
}

/// `(int)((float)v * mag)` as the game computes it.
pub fn scale(v: i32, mag: u32) -> i32 {
    fptosi(ee::mul(ee::from_int(v), mag))
}

/// What `CalcBattleDamage` worked out, beyond its return value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Damage {
    /// The return value: the damage, 0 for an immunity or a nullified hit,
    /// -1 for a miss (or no damage at all).
    pub dmg: i32,
    /// `rand() % 101`, when drawn.
    pub roll: Option<i32>,
    /// The roll after the accuracy adjustment.
    pub hit: Option<i32>,
    /// HP the target absorbs (an element at 999 or more).
    pub recover: i32,
    /// Protect damage dealt, when the gauge was filled.
    pub pp: Option<i32>,
}

/// How the hit is decided: the game's `h` argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Roll {
    /// `h < 0`: draw `rand() % 101`, with side effects.
    Draw,
    /// `h == 0`: a sure hit at 100, without side effects.
    Sure,
    /// `h > 0`: this roll, with side effects.
    Given(i32),
    /// This roll without side effects and without the RNG: every `h` from 0
    /// up in Japan's Vol. 1, and for tables of outcomes.
    Quiet(i32),
}

impl Roll {
    pub fn from_h(volume: Volume, h: i32) -> Roll {
        match h {
            h if h < 0 => Roll::Draw,
            h if volume.first() => Roll::Quiet(h),
            0 => Roll::Sure,
            h => Roll::Given(h),
        }
    }
}

/// Mutation's `0x005c24b0(tp, sid)` (from Mutation on): the Exdefense
/// kinds foe `tp` still holds (its row's bits whose defence is not
/// lowered below the table's) that skill `sid` runs into. For sid -1 every
/// one; none for a target off the lists or not a foe, or a skill with type
/// bits 0x70000; else physical and magic by the skill's type, and for a
/// skill from 2 with an element the elements by its type too.
pub fn exdefense_held(t: &Tables, scene: &Scene, tp: usize, sid: i32) -> i32 {
    let ch = &scene.chars[tp];
    if !scene.listed(tp) || ch.ty() & 0xe0 == 0 {
        return 0;
    }
    let (Some(f), Some(p)) = (ch.foe_state(), scene.param(tp)) else { return 0 };
    let ex = i32::from(f.row.exdefense);
    let held = |bits: &[(i32, usize)], stype: i32| {
        bits.iter()
            .filter(|&&(bit, i)| ex & bit != 0 && stype & bit != 0 && p.real[i] >= f.row.elm[i])
            .fold(0, |a, &(bit, _)| a | bit)
    };
    if sid == -1 {
        return held(&EXDEF, -1);
    }
    let Some(sk) = t.skill(sid) else { return 0 };
    let stype = sk.ty;
    if stype & 0x70000 != 0 {
        return 0;
    }
    let mut r = held(&EXDEF[..2], stype);
    if sid >= 2 && skill_attribute(stype) != -1 {
        r |= held(&EXDEF[2..], stype);
    }
    r
}

/// The Exdefense bits of foe `c` whose defence (its `param`'s) is now
/// below its row's: the immunities a lowering broke (the target window
/// strikes them out).
pub fn exdefense_lowered(scene: &Scene, c: usize) -> i32 {
    let (Some(f), Some(p)) = (scene.chars[c].foe_state(), scene.param(c)) else { return 0 };
    EXDEF.iter().filter(|&&(_, i)| p.real[i] < f.row.elm[i]).fold(0, |a, &(bit, _)| a | bit)
}

/// The Exdefense bits by defence: (bit, stat index).
const EXDEF: [(i32, usize); 8] = [
    (0x01, elm::P_DEF),
    (0x02, elm::M_DEF),
    (0x04, elm::SOIL),
    (0x08, elm::WATER),
    (0x10, elm::FIRE),
    (0x20, elm::WIND),
    (0x40, elm::THUNDER),
    (0x80, elm::DARK),
];

/// One swing of `CalcBattleDamage(t, sk, mag, h)`: the skill, `mag` (a
/// float's bits), how the hit is decided, and `listed`
/// (`ccCheckTarget(this) && ccCheckTarget(t)`: both on the command lists).
/// `self_hit`: the attacker is the target itself (a confused or charmed
/// character's swing on itself), whose drains then read its HP after the
/// HP drain.
#[derive(Clone, Copy)]
pub struct Swing<'s> {
    pub sk: &'s SkillParam,
    pub mag: u32,
    pub roll: Roll,
    pub listed: bool,
    pub self_hit: bool,
    /// The target's index in the scene, for whoever is told what the swing
    /// does.
    pub on: Option<usize>,
}

impl<'s> Swing<'s> {
    /// A swing on another character.
    pub fn new(sk: &'s SkillParam, mag: u32, roll: Roll, listed: bool) -> Swing<'s> {
        Swing { sk, mag, roll, listed, self_hit: false, on: None }
    }
}

/// `ccChar::CalcBattleDamage(t, sk, mag, h)` (gcmn 0x0056d910): `att` hits
/// `tgt` with the swing. Emits the calls the game makes with `att` as
/// [`Who::Me`] and `tgt` as [`Who::Target`], and updates `tgt`'s protect
/// gauge. The roll and the formula are in docs/engine/battle.md ("Hit and
/// damage"). Japan's Vol. 1 (gcmn 0x0051c380) lets no falling character
/// (`dead` 1) hit, and knows neither `mag` nor Exdefense.
pub fn calc_battle_damage(
    t: &Tables,
    att: &Char,
    tgt: &mut Char,
    sw: Swing,
    rng: &mut dyn Rng,
    env: &Env,
    ev: &mut Events,
) -> Damage {
    let Swing { sk, mag, roll, listed, self_hit, .. } = sw;
    let mut r = Damage { dmg: -1, ..Damage::default() };
    if !listed || !can_strike(t.volume, att) || tgt.cond[cond::DEAD] != 0 {
        return r;
    }
    let (mut hit, live) = match roll {
        Roll::Draw => {
            let v = rng.rand() % 101;
            r.roll = Some(v);
            (v, true)
        }
        Roll::Sure => (100, false),
        Roll::Given(h) => (h, true),
        Roll::Quiet(h) => (h, false),
    };
    let mut rec = 0i32;
    let sat = sk.attr;
    let at = att.ty();
    let (bbt, bat): ([i16; 8], [i16; 6]) = if at & (ty::PC | ty::FOE) != 0 {
        let re = att.real();
        (std::array::from_fn(|i| re[i]), std::array::from_fn(|i| re[8 + i]))
    } else {
        // A trap or other object never misses and hits with nothing.
        hit = 100;
        ([0, 0, 999, 0, 0, 0, 999, 0], [0; 6])
    };
    let npd = (at & ty::PC != 0 && att.no_death) || env.menu_forbid != 0;
    let tt = tgt.ty();
    let (tbt, tat): ([i16; 8], [i16; 6]) = {
        let re = tgt.real();
        (std::array::from_fn(|i| re[i]), std::array::from_fn(|i| re[8 + i]))
    };
    let mut adef = 0i32;
    if tt & ty::PC != 0 || (tt & ty::FOE != 0 && t.volume.first()) {
    } else if tt & ty::FOE != 0 {
        let Some(f) = tgt.foe_state() else { return r };
        let base = f.row.elm;
        adef = i32::from(f.row.exdefense);
        let stype = sk.ty;
        let holds = |&&(bit, i): &&(i32, usize)| adef & bit != 0 && stype & bit != 0 && tgt.real()[i] >= base[i];
        if !t.volume.later() {
            // Immune to all of them while any defence the skill works
            // against is not lowered below the table's value.
            if !EXDEF.iter().any(|e| holds(&e)) {
                adef = 0;
            }
        } else {
            // From Mutation on, immune only to those still held; none
            // with bit 0x100.
            let held = EXDEF.iter().filter(holds).fold(0, |a, &(bit, _)| a | bit);
            adef = if adef & 0x100 != 0 { 0 } else { held };
        }
    } else {
        return r;
    }
    let stype = sk.ty;
    let mut el = [0i32; 6];
    let mut elements = |rec: &mut i32| {
        for i in 0..6 {
            if stype & (4 << i) == 0 {
                continue;
            }
            if sat[i] != 0 {
                let a = cdiv(i32::from(sat[i]) + i32::from(bat[i]), 10).max(1);
                let d = cdiv(i32::from(tat[i]), 10).max(1);
                el[i] = cdiv(a.wrapping_mul(a), 2 * d);
            }
            if el[i] < 0 {
                el[i] = 0;
            } else if tat[i] >= 999 {
                let v = cdiv(el[i], 10);
                *rec += if v > 0 { v } else { 1 };
            }
        }
    };
    let kind = if stype & bits::PHYSICAL != 0 {
        Some((elm::P_ATK, elm::P_DEF, elm::P_HIT, elm::P_EVA, 0xfd, true))
    } else if stype & bits::MAGIC != 0 {
        Some((elm::M_ATK, elm::M_DEF, elm::M_HIT, elm::M_EVA, 0xfe, false))
    } else {
        None
    };
    let mut dmg = -1;
    if let Some((atk_i, def_i, hit_i, eva_i, mask, physical)) = kind {
        if hit < 5 {
            dmg = -1;
        } else if hit >= 95 {
            dmg = 1;
            hit = 100;
        } else {
            hit += cdiv(i32::from(bbt[hit_i]) + i32::from(sk.hit) - cdiv(2 * i32::from(tbt[eva_i]), 3), 10);
            if hit < 50 {
                dmg = -1;
                hit = hit.max(0);
            } else {
                dmg = 1;
                hit = hit.min(100);
            }
        }
        r.hit = Some(hit);
        if dmg > 0 {
            let pf = adef & mask;
            if pf == 0 {
                let a = (i32::from(bbt[atk_i]) + i32::from(sk.atk)).max(1);
                let d = i32::from(tbt[def_i]).max(1);
                dmg = cdiv(a.wrapping_mul(a), 2 * d);
                dmg = cdiv(dmg.wrapping_mul(hit), 100);
                if dmg <= 0 {
                    dmg = 1;
                }
                elements(&mut rec);
                dmg = dmg.wrapping_add(el.iter().sum::<i32>());
                dmg = cdiv(dmg.wrapping_mul(i32::from(sk.dmg_rate)), 100);
                dmg = scale(dmg, mag);
                if dmg >= 10000 {
                    dmg = 9999;
                }
            } else {
                if live && adef as u32 & 0xffff_ff03 == 0 {
                    ev.push(Event::AttributeGuard { on: Who::Target, by: Who::Me });
                }
                dmg = 0;
            }
            if live && env.plcol != 0 && pf == 0 {
                let atk = i32::from(bbt[atk_i]);
                let gauge = ProtectIn { hit, adef, npd, el, dmg, atk, physical, att_id: att.id() };
                r.pp = protect(t, tgt, sw, &gauge, ev);
            }
            if stype & bits::PHYSICAL != 0 && live && sk.cost == 0 && pf == 0 {
                dmg = battle_effects(t.volume, att, tgt, dmg, self_hit, rng, ev);
            }
        }
    }
    if live && rec > 0 {
        ev.push(Event::RecoveryReq { on: Who::Target, amount: rec });
    }
    r.dmg = dmg;
    r.recover = rec;
    r
}

/// What the hit worked out that the protect gauge reads: the adjusted
/// roll, the Exdefense kinds held, no protect damage (`npd`), the element
/// damages, the damage, the attacker's attack stat and the kind.
struct ProtectIn {
    hit: i32,
    adef: i32,
    npd: bool,
    el: [i32; 6],
    dmg: i32,
    atk: i32,
    physical: bool,
    att_id: i16,
}

/// The protect gauge (PP): a live hit on a foe fills `ccEnemyParam.PP`
/// by the attack against the row's `pDefPP`/`mDefPP`; full, it breaks for
/// 300 frames (the Data Drain window). A boss takes `hit / 80` instead of
/// `hit / 100`, and a physical hit on a boss is capped at 9999 before
/// `mag` rather than after. The drained form of an enemy never fills.
fn protect(t: &Tables, tgt: &mut Char, sw: Swing, gauge: &ProtectIn, ev: &mut Events) -> Option<i32> {
    let Swing { sk, mag, .. } = sw;
    let &ProtectIn { hit, adef, npd, ref el, dmg, atk, physical, att_id } = gauge;
    let tt = tgt.ty();
    let boss = if tt & ty::ENEMY != 0 {
        if t.check_drain_enemy(i32::from(tgt.id())) {
            return None;
        }
        false
    } else if tt & ty::BOSS != 0 {
        true
    } else {
        return None;
    };
    let hp = i32::from(tgt.hp);
    let (row, f) = crate::chara::row_and_param(tgt.foe_state_mut()?);
    if f.pp_count != 0 || f.pp < 0 || row.max_pp < 0 || npd {
        return None;
    }
    let v = if adef == 0 {
        let a = (atk + i32::from(sk.atk)).max(1);
        let d = i32::from(if physical { row.p_def_pp } else { row.m_def_pp }).max(1);
        let mut v = cdiv(a.wrapping_mul(a), 2 * d);
        v = cdiv(v.wrapping_mul(hit), if boss { 80 } else { 100 });
        if v <= 0 {
            v = 1;
        }
        v = v.wrapping_add(el.iter().sum::<i32>());
        v = cdiv(v.wrapping_mul(i32::from(sk.dmg_rate)), 100);
        if boss && physical {
            if v >= 10000 {
                v = 9999;
            }
            scale(v, mag)
        } else {
            let v = scale(v, mag);
            if v >= 10000 { 9999 } else { v }
        }
    } else {
        0
    };
    f.pp = f.pp.wrapping_add(v as i16);
    if f.pp < row.max_pp {
        return Some(v);
    }
    if !boss {
        f.pp = row.max_pp;
        if hp - dmg <= 0 {
            return Some(v);
        }
        f.pp_count = 300;
        f.pp = 0;
        ev.push(Event::Protect { on: Who::Target, broken: 0, kind: -1 });
    } else {
        f.pp_count = 300;
        f.pp = 0;
        ev.push(Event::Protect { on: Who::Target, broken: 0, kind: if att_id != 0 { 2 } else { 1 } });
    }
    ev.push(Event::SetProtect { state: 0, on: Who::Target });
    if let Some(foe) = crate::chara::foe_of(tgt) {
        piney_events::raise_of(sw.on, piney_events::Event::ProtectBroken { foe });
    }
    Some(v)
}

/// The attacker's equipment effects on a live physical hit by a skill that
/// costs no SP (the normal attack), each `rand() % 100 <= value`:
/// critical doubles; dying raises the damage to 3/4 of the target's HP
/// (not on a boss, but in Japan's Vol. 1); drainHP and drainSP take half the
/// damage as HP or SP.
/// Last, a target with the invincible condition ignores the hit, with the
/// *attacker's* invincible value as the chance (the game's own mix-up).
fn battle_effects(
    volume: Volume,
    att: &Char,
    tgt: &Char,
    mut dmg: i32,
    self_hit: bool,
    rng: &mut dyn Rng,
    ev: &mut Events,
) -> i32 {
    let c = &att.cond;
    if c[cond::CRITICAL] != 0 && rng.rand() % 100 <= i32::from(c[cond::CRITICAL]) {
        dmg = dmg.wrapping_add(dmg);
        ev.push(Event::Critical(Who::Target));
    }
    if c[cond::DYING] != 0
        && (volume.first() || (tgt.ty() & ty::BOSS == 0 && (volume.early() || tgt.ent_root != 0)))
        && rng.rand() % 100 <= i32::from(c[cond::DYING])
    {
        let v = cdiv(i32::from(tgt.hp).wrapping_mul(3), 4);
        if dmg < v {
            dmg = v;
            ev.push(Event::Dying(Who::Target));
        }
    }
    // The target's HP as the drains read it: the game applies the HP
    // drain's EntryAffect on the attacker at once, so on a character hitting
    // itself the SP drain reads the HP the HP drain left.
    let mut tgt_hp = i32::from(tgt.hp);
    let half = |dmg: i32, hp: i32| if hp < dmg { cdiv(hp + 1, 2) } else { cdiv(dmg + 1, 2) };
    if c[cond::DRAIN_HP] != 0 && rng.rand() % 100 <= i32::from(c[cond::DRAIN_HP]) {
        let v = half(dmg, tgt_hp);
        ev.push(Event::affect(Who::Me, Who::Target, 9, v as i16, 0, 0));
        ev.push(Event::DrainCtrl { from: Who::Me, to: Who::Target, kind: 0, a: 5, b: 5 });
        if self_hit {
            tgt_hp = i32::from(hp_after_gain(tgt, v as i16));
        }
    }
    if c[cond::DRAIN_SP] != 0 && rng.rand() % 100 <= i32::from(c[cond::DRAIN_SP]) {
        let mut v = half(dmg, tgt_hp);
        if i32::from(tgt.sp) < v {
            v = i32::from(tgt.sp);
        }
        ev.push(Event::affect(Who::Me, Who::Target, 10, v as i16, 0, 0));
        ev.push(Event::affect(Who::Target, Who::Me, 4, v as i16, 0, 0));
        ev.push(Event::DrainCtrl { from: Who::Me, to: Who::Target, kind: 1, a: 5, b: 5 });
    }
    if tgt.cond[cond::INVINCIBLE] != 0 && rng.rand() % 100 <= i32::from(c[cond::INVINCIBLE]) {
        dmg = 0;
        ev.push(Event::NoDamage(Who::Target));
    }
    dmg
}

/// The HP `EntryAffect(9, v)` leaves on `ch` itself (`ccChar::EntryAffect`
/// 0x0056b020 with the character's `affectFunc`): nothing for a drained
/// foe, a masked kind or no `affectFunc`; an enemy's HP rises to at most
/// its maxHP (`affectEnemy` 0x00433a70); a party member's or Kite's the
/// same unless it is down (`ccFellow::Influence` 0x0041bdb0, `Influence`
/// 0x0059ac50).
fn hp_after_gain(ch: &Char, v: i16) -> i16 {
    let a = &ch.affect;
    if (ch.ty() & ty::FOE != 0 && a.ty == 13) || a.func == AffectFunc::None || a.mask & (1 << 9) != 0 {
        return ch.hp;
    }
    if a.func != AffectFunc::Enemy && ch.dead() {
        return ch.hp;
    }
    ch.hp.wrapping_add(v).min(ch.max_hp)
}

/// Moves a call's events onto scene indices: [`Who::Me`] to `me`,
/// [`Who::Target`] to `target`.
pub fn place(ev: &mut [Event], me: usize, target: usize) {
    for e in ev {
        e.map_who(|w| match w {
            Who::Me => Who::Char(me),
            Who::Target => Who::Char(target),
            c => c,
        });
    }
}

/// `CalcBattleDamage` between two characters of a scene, with the events
/// on their scene indices.
pub fn calc_damage_in(cx: &mut BattleCx, me: usize, target: usize, sk: &SkillParam, mag: u32, roll: Roll) -> Damage {
    let BattleCx { t, scene, rng, env, ev } = cx;
    let listed = scene.listed(me) && scene.listed(target);
    let sw = Swing { sk, mag, roll, listed, self_hit: me == target, on: Some(target) };
    // Both through their `param`s: a sharer's lent its owner's.
    let att = scene.lend(me, |c| c.clone());
    let mut e = Events::new();
    let r = scene.lend(target, |tgt| calc_battle_damage(t, &att, tgt, sw, &mut **rng, env, &mut e));
    heal::mark(scene, Origin::Drain, 0, &mut e);
    place(&mut e, me, target);
    ev.extend(e);
    r
}

/// Whether a character's own state lets it hit: `dead` 0 or, falling, 1
/// (not in Japan's Vol. 1).
pub(crate) fn can_strike(volume: Volume, ch: &Char) -> bool {
    let dead = ch.cond[cond::DEAD];
    dead == 0 || (dead == 1 && !volume.first())
}

/// Whether `ccSkillDamage(attacker, target, ..)` goes on past its first
/// test: both on the lists and [`can_strike`]. Infection also
/// gives up on a downed target here (0x00573ef8); from Mutation on only a
/// single-target skill does, later (MUT gcmn 0x00599988, OUT 0x00595fe8,
/// QUA 0x00488928), so an area one still takes in those around it.
pub(crate) fn skill_damage_starts(volume: Volume, scene: &Scene, me: usize, target: usize) -> bool {
    scene.listed(me)
        && can_strike(volume, &scene.chars[me])
        && scene.listed(target)
        && (volume.after_inf() || !scene.chars[target].dead())
}

/// What `me`'s skill `sk` does to `c` at `mag`. Japan's Vol. 1 scales what
/// the formula gave, so a splash that misses (-1) hits for 0.
pub(crate) fn blow(cx: &mut BattleCx, me: usize, c: usize, sk: &SkillParam, mag: u32, h: Roll) -> i16 {
    let (mag, after) = if cx.t.volume.first() { (ONE, mag) } else { (mag, ONE) };
    let dmg = calc_damage_in(cx, me, c, sk, mag, h).dmg as i16;
    scale(i32::from(dmg), after) as i16
}

/// A skill's damage calls: the attacker, the skill's row and its id.
#[derive(Clone, Copy)]
pub struct Attack<'s> {
    pub me: usize,
    pub sk: &'s SkillParam,
    pub sid: i32,
}

impl Attack<'_> {
    /// Whether the attacker can still strike: on the lists and
    /// [`can_strike`].
    fn standing(&self, volume: Volume, scene: &Scene) -> bool {
        scene.listed(self.me) && can_strike(volume, &scene.chars[self.me])
    }

    /// The attribute critical on the aimed `target` (`ac_flag` 1): a sure
    /// hit from here on, `ac_flag` left at -1 so later hits are doubled.
    fn crit(&self, scene: &Scene, target: usize, ac_flag: &mut i16, h: &mut Roll, ev: &mut Events) {
        if *ac_flag == 1 {
            ev.push(Event::AttributeCriticalParticle(Who::Char(target)));
            if scene.chars[self.me].id() != 0 {
                ev.push(Event::ChatAttributeCritical(Who::Char(self.me)));
            }
            *h = Roll::Given(100);
            *ac_flag = -1;
        }
    }

    /// `CalcBattleDamage` on `c` and its `EntryAffect(1, dmg, sid)`; the
    /// damage.
    fn land(&self, cx: &mut BattleCx, c: usize, mag: u32, h: Roll) -> i16 {
        let dmg = blow(cx, self.me, c, self.sk, mag, h);
        cx.ev.push(Event::affect(Who::Char(c), Who::Char(self.me), 1, dmg, cx.t.told(self.sid), 0));
        dmg
    }

    /// A party AI's hit on the aimed foe, reported to its AI (not in
    /// Japan's Vol. 1).
    fn chat(&self, cx: &mut BattleCx, c: usize, target: usize, dmg: i16) {
        let (scene, ev) = (&*cx.scene, &mut *cx.ev);
        let a = &scene.chars[self.me];
        if c == target
            && !cx.t.volume.first()
            && a.ty() & 6 != 0
            && a.id() != 0
            && a.party_flag != 0
            && a.has_ai
            && scene.chars[target].ty() & ty::FOE != 0
        {
            ev.push(Event::ChatAttack {
                ai: Who::Char(self.me),
                on: Who::Char(target),
                dmg: i32::from(dmg),
                sid: self.sid,
            });
        }
    }

    /// The x2 of an attribute critical on the aimed target, the x0.5 of a
    /// splash skill's others, else 1.0.
    fn mag(&self, c: usize, target: usize, ac_flag: i16) -> u32 {
        if ac_flag != 0 && c == target {
            F_TWO
        } else if self.sk.ty & bits::SPLASH_HALF != 0 && c != target {
            F_HALF
        } else {
            ONE
        }
    }
}

/// `ccSkillDamage(attacker, target, sk, acFlag, sid)` (gcmn 0x00573e60): a
/// single-target skill (`targetRange <= 0`) hits the target; an area skill
/// every living character of the target's side within `targetRange` (less its
/// width) of the centre (the attacker for type bit 0x2000, else the target).
/// Each takes `EntryAffect(1, dmg, sid)`. `ac_flag` 1 (an attribute critical)
/// makes the aimed target a sure hit at x2 and stays -1 so later hits are
/// doubled too; a splash skill's others (bit 0x8000) take x0.5. Returns the
/// number of characters hit.
pub fn skill_damage(cx: &mut BattleCx, at: Attack, target: usize, ac_flag: &mut i16) -> i32 {
    let (me, sk) = (at.me, at.sk);
    if !skill_damage_starts(cx.t.volume, cx.scene, me, target) {
        return 0;
    }
    let down = cx.scene.chars[target].dead();
    let tty = side_types(cx.t.volume, cx.scene.chars[target].ty());
    let mut h = Roll::Draw;
    if ee::le(sk.target_range, 0) {
        if down {
            return 0;
        }
        at.crit(cx.scene, target, ac_flag, &mut h, cx.ev);
        let dmg = at.land(cx, target, at.mag(target, target, *ac_flag), h);
        at.chat(cx, target, target, dmg);
        return 1;
    }
    let centred = sk.ty & bits::CENTRED_ON_USER != 0;
    let centre = if centred { cx.scene.chars[me].pos_p } else { cx.scene.chars[target].pos_p };
    let list: Vec<usize> = if tty & 6 != 0 {
        cx.scene.pc_list.clone()
    } else if tty & ty::FOE != 0 {
        cx.scene.ene_list.clone()
    } else {
        return 0;
    };
    let mut n = 0;
    for c in list {
        let ch = &cx.scene.chars[c];
        if tty & ch.ty() == 0 || ch.cond[cond::DEAD] != 0 {
            continue;
        }
        if !ee::le(ground_distance(cx.t.volume, ch, centre), sk.target_range) {
            continue;
        }
        if c == target {
            at.crit(cx.scene, target, ac_flag, &mut h, cx.ev);
        }
        let dmg = at.land(cx, c, at.mag(c, target, *ac_flag), h);
        at.chat(cx, c, target, dmg);
        n += 1;
    }
    n
}

/// `ccSkillDamage(attacker, pos, ttype, sk, sid)` (gcmn 0x005743c0): an
/// area skill around a point (`pos` in the player's frame, or the
/// attacker for type bit 0x2000) on the living characters of type
/// `ttype`; the others of a splash skill take x0.5 (there is no aimed
/// target here, so every one of them does), no attribute critical.
/// Nothing for a single-target skill. Returns the number hit.
pub fn skill_damage_at(cx: &mut BattleCx, at: Attack, pos: [u32; 4], ttype: i32) -> i32 {
    let sk = at.sk;
    if !at.standing(cx.t.volume, cx.scene) || ee::le(sk.target_range, 0) {
        return 0;
    }
    let centre = if sk.ty & bits::CENTRED_ON_USER != 0 { cx.scene.chars[at.me].pos_p } else { pos };
    let Some(list) = cx.scene.side(ttype) else { return 0 };
    let ttype = side_types(cx.t.volume, ttype);
    let mag = if sk.ty & bits::SPLASH_HALF != 0 { F_HALF } else { ONE };
    let mut n = 0;
    for c in list {
        let ch = &cx.scene.chars[c];
        if ttype & ch.ty() == 0
            || ch.cond[cond::DEAD] != 0
            || !ee::le(ground_distance(cx.t.volume, ch, centre), sk.target_range)
        {
            continue;
        }
        at.land(cx, c, mag, Roll::Draw);
        n += 1;
    }
    n
}

/// `ccSkillDamage2(attacker, target, pos, ttype, sk, acFlag, sid)` (gcmn
/// 0x005746d0), what the spell effects (falls, upheavals, summons) call as
/// they land: [`skill_damage`] with the area around `pos` (or the
/// attacker) over characters of type `ttype`; the aimed `target` gets the
/// attribute critical if it is listed. A single-target call hits `target`
/// if it is listed, in Japan's Vol. 1 nobody. Returns the number hit.
pub fn skill_damage2(
    cx: &mut BattleCx,
    at: Attack,
    target: usize,
    pos: [u32; 4],
    ttype: i32,
    ac_flag: &mut i16,
) -> i32 {
    let sk = at.sk;
    if !at.standing(cx.t.volume, cx.scene) {
        return 0;
    }
    let mut h = Roll::Draw;
    if ee::le(sk.target_range, 0) {
        if !cx.scene.listed(target) || cx.t.volume.first() {
            return 0;
        }
        at.crit(cx.scene, target, ac_flag, &mut h, cx.ev);
        let dmg = at.land(cx, target, at.mag(target, target, *ac_flag), h);
        at.chat(cx, target, target, dmg);
        return 1;
    }
    let centre = if sk.ty & bits::CENTRED_ON_USER != 0 { cx.scene.chars[at.me].pos_p } else { pos };
    let Some(list) = cx.scene.side(ttype) else { return 0 };
    let ttype = side_types(cx.t.volume, ttype);
    let mut n = 0;
    for c in list {
        let ch = &cx.scene.chars[c];
        if ttype & ch.ty() == 0
            || ch.cond[cond::DEAD] != 0
            || !ee::le(ground_distance(cx.t.volume, ch, centre), sk.target_range)
        {
            continue;
        }
        if c == target && cx.scene.listed(target) {
            at.crit(cx.scene, target, ac_flag, &mut h, cx.ev);
        }
        let dmg = at.land(cx, c, at.mag(c, target, *ac_flag), h);
        at.chat(cx, c, target, dmg);
        n += 1;
    }
    n
}

/// The types an area skill takes in on the side it is aimed at: from
/// Outbreak on, every foe type (0xe0) once the foes' list is the one
/// walked; before it, only the types aimed at. OUT gcmn: the damages
/// 0x00595dac, 0x005962f8, 0x0059664c; `ccSkillHold` 0x00597200,
/// 0x00597478; `ccSkillModifyCondition` 0x00597684, 0x005979dc (QUA the
/// same, 0x004886ec on).
pub(crate) fn side_types(volume: Volume, tyb: i32) -> i32 {
    if volume.revision() >= Revision::Out && tyb & 6 == 0 && tyb & ty::FOE != 0 { ty::FOE } else { tyb }
}

/// A character's distance on the ground from a point, less its width:
/// `sqrtf(|posP - centre|^2 with the third lane zeroed) - base.width`
/// (`sceVu0SubVector`, `sceVu0InnerProduct`, the volume's `sqrtf`).
pub fn ground_distance(volume: Volume, ch: &Char, centre: [u32; 4]) -> u32 {
    ee::sub(crate::geom::plane_dist(volume, ch.pos_p, centre), ch.base().width)
}

/// The AI's hit count for a physical art, by job and art bit (tested in
/// this order), and for spells by skill.
const ART_HITS: [&[(i32, i32)]; 6] = [
    &[(0x400, 4), (0x800, 6), (0x1000, 16)],
    &[(0x400, 2), (0x1000, 4)],
    &[(0x800, 3), (0x1000, 3)],
    &[(0x800, 2)],
    &[(0x400, 3), (0x800, 4), (0x1000, 2)],
    &[],
];

/// The hits `ccSkillDamageValue` counts for a spell.
pub fn spell_hits(sid: i32) -> i32 {
    const RUNS: [(i32, [i32; 3]); 8] = [
        (192, [194, 195, 196]),
        (224, [226, 227, 228]),
        (256, [258, 259, 260]),
        (272, [274, 275, 276]),
        (200, [202, 203, 204]),
        (216, [218, 219, 220]),
        (248, [250, 251, 252]),
        (280, [282, 283, 284]),
    ];
    for (base, ids) in RUNS {
        if ids.contains(&sid) {
            return sid - base;
        }
    }
    const NINE: [i32; 20] =
        [197, 198, 199, 200, 209, 210, 211, 212, 229, 230, 231, 232, 241, 242, 243, 244, 261, 262, 263, 264];
    if NINE.contains(&sid) { 9 } else { 1 }
}

/// What [`skill_damage_value`] returns and leaves in its globals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DamageValue {
    pub dmg: i32,
    /// `SkillDamageValueAttributeCritical`: the skill's element opposes the
    /// target's strongest.
    pub critical: bool,
    /// `SkillDamageValueAttributeGuard`: the skill's element is the
    /// target's strongest.
    pub guard: bool,
}

/// `ccSkillDamageValue(cp, tp, sid)` (gcmn 0x00594e90), the party AI's
/// estimate of a skill: `CalcBattleDamage` as a sure hit (no RNG, no side
/// effects), x2 when the skill's element opposes the target's strongest
/// (an attribute critical), times the hits the AI counts for the art or
/// spell. 0 for a target off the command lists (`tp_listed`,
/// `ccCheckTarget(tp)`) or down; -1 times the hits when the caster is off
/// them (`cp_listed`: `CalcBattleDamage` checks both). Japan's Vol. 1 (gcmn
/// 0x0053b390) has -1 times the hits for either, and no attribute critical.
pub fn skill_damage_value(
    t: &Tables,
    cp: &Char,
    tp: &Char,
    sid: i32,
    cp_listed: bool,
    tp_listed: bool,
    env: &Env,
) -> DamageValue {
    let mut out = DamageValue::default();
    let first = t.volume.first();
    if !first && (!tp_listed || tp.dead()) {
        return out;
    }
    let Some(sk) = t.skill(sid) else { return out };
    let mut mag = ONE;
    if !first && cp.ty() & 5 != 0 && tp.ty() & ty::FOE != 0 {
        let a = skill_attribute(sk.ty);
        if a != -1 {
            if a == check_char_attribute(tp, 1) {
                mag = F_TWO;
                out.critical = true;
            } else if a == check_char_attribute(tp, 0) {
                out.guard = true;
            }
        }
    }
    let mut tp2 = tp.clone();
    let mut none = || 0;
    let mut ev = Events::new();
    let sw = Swing::new(sk, mag, Roll::Sure, cp_listed && tp_listed);
    let dmg = calc_battle_damage(t, cp, &mut tp2, sw, &mut none, env, &mut ev).dmg;
    out.dmg = dmg.wrapping_mul(counted_hits(cp, sk, t.skill_like(sid)));
    out
}

/// The hits `ccSkillDamageValue` counts for skill `sid` of `cp`, by the
/// number of the one it is like.
fn counted_hits(cp: &Char, sk: &SkillParam, sid: i32) -> i32 {
    if sk.ty & bits::PHYSICAL != 0 {
        let job = cp.spc().map_or(0, |p| p.job as usize);
        let arts = ART_HITS.get(job).copied().unwrap_or_default();
        arts.iter().find(|(bit, _)| sk.ty & bit != 0).map_or(1, |&(_, n)| n)
    } else if sk.ty & bits::MAGIC != 0 {
        spell_hits(sid)
    } else {
        1
    }
}

/// [`skill_damage_value`]'s damage between two characters of `scene`. With
/// no target it is 0, and on Japan's Vol. 1 -1 times the hits, as for any
/// target off the command lists.
pub fn estimate(t: &Tables, scene: &Scene, me: usize, target: Option<usize>, sid: i32) -> i32 {
    let cp = scene.view(me);
    match target {
        Some(tp) => {
            let (a, b) = (scene.listed(me), scene.listed(tp));
            skill_damage_value(t, &cp, &scene.view(tp), sid, a, b, &Env::default()).dmg
        }
        None if t.volume.first() => t.skill(sid).map_or(0, |sk| -counted_hits(&cp, sk, t.skill_like(sid))),
        None => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An area skill at the foes' side around a point where a plain
    /// enemy (type 0x20) and a Data Bug (0x40) stand, aimed at type 0x20:
    /// Mutation's takes in the enemy alone, Outbreak's and Quarantine's
    /// both (`ttype` made 0xe0).
    fn taken_in(volume: Volume) -> i32 {
        let t = Tables::of(volume);
        let bug = t.enemies.iter().position(|e| e.param.base.ty == ty::MIDDLE_BOSS).expect("a Data Bug row");
        let mut scene = Scene::default();
        let me = scene.add(Char::pc(t.chars[0].param), 0);
        scene.add(Char::foe(t.enemies[1].param.clone()), 1);
        scene.add(Char::foe(t.enemies[bug].param.clone()), 1);
        let mut sk = t.skill(1).unwrap().clone();
        sk.target_range = 100f32.to_bits();
        let (mut none, env, mut ev) = (|| 0, Env::default(), Events::new());
        let mut cx = BattleCx { t: &t, scene: &mut scene, rng: &mut none, env: &env, ev: &mut ev };
        skill_damage_at(&mut cx, Attack { me, sk: &sk, sid: 1 }, [0; 4], 0x20)
    }

    /// An area skill aimed at a downed enemy with another beside it:
    /// Infection's hits no one, Mutation's the other.
    fn around_a_downed_target(volume: Volume) -> i32 {
        let t = Tables::of(volume);
        let mut scene = Scene::default();
        let me = scene.add(Char::pc(t.chars[0].param), 0);
        let down = scene.add(Char::foe(t.enemies[1].param.clone()), 1);
        scene.add(Char::foe(t.enemies[1].param.clone()), 1);
        scene.chars[down].cond[cond::DEAD] = 2;
        let mut sk = t.skill(1).unwrap().clone();
        sk.target_range = 100f32.to_bits();
        let (mut none, mut ac, env, mut ev) = (|| 0, 0, Env::default(), Events::new());
        let mut cx = BattleCx { t: &t, scene: &mut scene, rng: &mut none, env: &env, ev: &mut ev };
        skill_damage(&mut cx, Attack { me, sk: &sk, sid: 1 }, down, &mut ac)
    }

    #[test]
    fn an_area_skill_at_a_downed_foe_hits_those_around_it_from_mutation_on() {
        if !Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        assert_eq!(around_a_downed_target(Volume::Inf), 0);
        assert_eq!(around_a_downed_target(Volume::Mut), 1);
    }

    /// A sure hit's damage from Kite with skill `sid` on Outbreak's `row`,
    /// its defence `def` lowered by `by`.
    fn sure_hit(row: usize, sid: i32, def: usize, by: i16) -> i32 {
        let t = Tables::of(Volume::Out);
        let kite = Char::pc(t.chars[0].param);
        let mut foe = Char::foe(t.enemies[row].param.clone());
        foe.real_mut()[def] -= by;
        let (sk, mut none) = (t.skill(sid).unwrap().clone(), || 0);
        let env = Env::default();
        let sw = Swing::new(&sk, ONE, Roll::Quiet(100), true);
        calc_battle_damage(&t, &kite, &mut foe, sw, &mut none, &env, &mut Events::new()).dmg
    }

    /// Exdefense (docs/engine/battle.md): Black Death (row 176, 2) takes
    /// nothing from a spell (Juk Kruz, 245) while its magic defence holds
    /// and takes a blow (ATTACK, 1); Gaia Turtle (114, 1) the reverse. Once
    /// the defence is below the table's, it no longer guards.
    #[test]
    fn exdefense_bars_a_kind_while_its_defence_holds() {
        if !piney_data::volume::Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        assert_eq!(sure_hit(176, 245, elm::M_DEF, 0), 0);
        assert!(sure_hit(176, 1, elm::M_DEF, 0) > 0);
        assert!(sure_hit(176, 245, elm::M_DEF, 1) > 0);
        assert_eq!(sure_hit(114, 1, elm::P_DEF, 0), 0);
        assert!(sure_hit(114, 245, elm::P_DEF, 0) > 0);
        assert!(sure_hit(114, 1, elm::P_DEF, 1) > 0);
    }

    #[test]
    fn an_area_skill_takes_in_every_foe_type_from_outbreak_on() {
        if !Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        assert_eq!(taken_in(Volume::Mut), 1);
        assert_eq!(taken_in(Volume::Out), 2);
        assert_eq!(taken_in(Volume::Qua), 2);
    }
}
