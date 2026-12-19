//! Issues #14 and #15: a party character felled in a fight with Mimics,
//! under confusion or by a member's blow, its condition marker, and its
//! revival with the Resurrect.

use piney_battle::param::cond;

use super::*;

/// Mia's and Elk's `charTbl` rows.
const MIA: i32 = 1;
const ELK: i32 = 10;
/// Mimic, `enemyTbl` row 240 (its spells confuse).
const MIMIC: i32 = 240;
/// The Resurrect (item category 10, id 5), `ccUseItemRequest`'s code.
const RESURRECT: i32 = 10 << 16 | 5;
/// `ccFellow`'s acts: down (9), lying (10).
const DOWN: i16 = 9;
const LYING: i16 = 10;

/// Story 19's save (Mia's and Elk's addresses given) in story area 14's
/// field with Mia and Elk in the party, once the field plays.
pub(super) fn field_with_mia_and_elk() -> Option<Session> {
    let iso = crate::check_image("infection");
    let mut s = story_session_on("infection", 19, |start| {
        let save = &mut start.state.save;
        for at in [offset::PARTY_MEMBER_FLAG, offset::PARTY_MEMBER_CALL] {
            save.set_i32(at, save.i32(at) | 1 << MIA | 1 << ELK);
        }
        let mut scene = piney_world::area::Scene::first_log_in(volume_of(&iso), save);
        scene.change_scene(1, scene.town, 14, -1, -1, -1, save);
        let wm = crate::mode::area::story_world_man(&mut Iso::open(&iso).unwrap(), 14, false).ok();
        let spcs = Some(crate::mode::start::party_of(&[MIA, ELK]));
        start.at = Resume::World(Box::new(InWorld { scene, world_man: wm, spcs }));
    })?;
    for _ in 0..1200 {
        if let Stage::Area(a) = &mut s.stage
            && !a.in_town()
            && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 60)
            && a.world().combat().who(MIA).is_some()
        {
            // The fights below as they go from the game's rand() at 1,
            // whatever the set-up drew before.
            a.world_mut().state_mut().main.gens.rand = piney_data::rand::Rand(1);
            return Some(s);
        }
        step(&mut s, 1);
    }
    panic!("no field with Mia: {}", Mode::title(&s));
}

pub(super) fn step(s: &mut Session, n: u32) {
    let mut pad = Pad::default();
    for _ in 0..n {
        pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        s.step(&pad);
        s.take_events();
    }
}

pub(super) fn area(s: &mut Session) -> &mut crate::mode::area::AreaMode {
    match &mut s.stage {
        Stage::Area(a) if !a.in_town() => a,
        _ => panic!("left the field"),
    }
}

fn char(s: &mut Session, who: usize) -> piney_battle::Char {
    area(s).world().combat().scene.chars[who].clone()
}

/// `who` confused, at 1 HP, a Mimic put beside it, the party's others
/// kept up (`noDeathFlag`); stepped until `who` falls: who felled it. The
/// Mimic's spells confuse the party too, so the blow can be a member's.
fn felled_beside_a_mimic(s: &mut Session, who: usize) -> Option<usize> {
    let w = area(s).world_mut();
    let c = w.combat_mut();
    let party: Vec<usize> = c.members.iter().map(|m| m.1).collect();
    for &p in &party {
        c.scene.chars[p].no_death = p != who;
    }
    let ch = &mut c.scene.chars[who];
    ch.cond.v[cond::CONFUSION] = 3000;
    ch.hp = 1;
    let mut at = ch.pos;
    at[0] = (f32::from_bits(at[0]) + 150.0).to_bits();
    w.put_enemy(MIMIC, at, 0).expect("the Mimic");
    for _ in 0..3000 {
        step(s, 1);
        let ch = char(s, who);
        if ch.cond[cond::DEAD] != 0 {
            return ch.affect.person;
        }
    }
    panic!("{who} never fell: {:?}", char(s, who).cond);
}

/// Kite's Resurrect on `who` as the Items menu uses it
/// (`ccUseItemRequest`, its steps on the world).
fn resurrect(s: &mut Session, who: usize) {
    let w = area(s).world_mut();
    let kite = w.combat().kite.unwrap();
    for st in w.use_item(who, RESURRECT, 0) {
        w.item_step(&st, kite, who);
    }
}

/// Stepped until `who` lies down (`dead` 3, act 10), a few frames more.
fn lying(s: &mut Session, who: usize) {
    for _ in 0..200 {
        step(s, 1);
        if char(s, who).cond[cond::DEAD] == 3 {
            step(s, 5);
            assert_eq!(char(s, who).spc_char.act_num, LYING);
            return;
        }
    }
    panic!("{who} never lay down: {:?}", char(s, who).cond);
}

/// Issue #14: Mia, confused, felled in a fight with a Mimic (its spells
/// turn Kite's blows on her), plays the down act (9, as
/// `ccFellow::Influence` sets it, gcmn 0x0041c07c) and lies down; revived
/// by the Resurrect while she lies, affect 20 (gcmn 0x0041c318) sets act
/// 2, and after `dead` 5's 78 frames she is up. Then the same felled by
/// Elk's blow. The copy of her record the chat lines change
/// (`drain_chats`) wrote her old act back: she never fell and, revived
/// while lying, lay on with full HP.
#[test]
fn a_member_felled_and_revived_while_lying_gets_up() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let (mia, elk) = {
        let c = area(&mut s).world().combat();
        (c.who(MIA).unwrap(), c.who(ELK).unwrap())
    };
    let by = felled_beside_a_mimic(&mut s, mia);
    eprintln!("Mia felled by {by:?}");
    step(&mut s, 10);
    let ch = char(&mut s, mia);
    assert_eq!((ch.cond[cond::DEAD], ch.spc_char.act_num), (2, DOWN), "the down act");
    lying(&mut s, mia);
    resurrect(&mut s, mia);
    step(&mut s, 120);
    let ch = char(&mut s, mia);
    assert_eq!((ch.cond[cond::DEAD], ch.hp), (0, ch.max_hp));
    assert!(!matches!(ch.spc_char.act_num, DOWN | LYING), "Mia still down: act {}", ch.spc_char.act_num);
    // Felled by a member's blow (Elk's EntryAffect(1)).
    area(&mut s).world_mut().entry_affect(mia, Some(elk), 1, [9999, 0, 0]);
    step(&mut s, 1);
    assert_eq!(char(&mut s, mia).spc_char.act_num, DOWN);
    lying(&mut s, mia);
    resurrect(&mut s, mia);
    step(&mut s, 120);
    let ch = char(&mut s, mia);
    assert_eq!(ch.cond[cond::DEAD], 0);
    assert!(!matches!(ch.spc_char.act_num, DOWN | LYING), "Mia still down: act {}", ch.spc_char.act_num);
}

/// Generators following `who` (the condition marker's among them).
pub(super) fn generators_on(s: &mut Session, who: usize) -> usize {
    area(s).world().fx().census().char_generators.iter().filter(|&&g| g as usize == who).count()
}

/// After a fall: no condition effect held and, once the blow's own sparks
/// are done (they outlast the game over's first frames), none drawn.
fn no_marker(s: &mut Session, who: usize, worn: usize, how: &str) {
    step(s, 40);
    let c = area(s).world().combat();
    let act = c.scene.chars[who].spc_char.act_num;
    assert_eq!(c.condition_effect(who), None, "{who} ({how}): its marker outlived the fall (act {act})");
    assert_eq!(generators_on(s, who), 0, "{who} ({how}): its marker still drawn ({worn} generators before)");
}

/// Issue #15: Kite and Mia, confused (the "?" marker, condition effect 4),
/// felled by poison in their own frames, Mia by a blow of Kite's (the
/// Mimic's spells confuse him), Kite by a Mimic's: `Influence` and
/// `ccFellow::Influence` end the marker at once (`ClearConditionEffect`,
/// gcmn 0x0059afb8), and one down shows none again (`CalcReal(dead)`).
/// The world dropped the call from the frames: Mia's stayed for good.
#[test]
fn the_fallen_keep_no_condition_marker() {
    for kite in [false, true] {
        let Some(mut s) = field_with_mia_and_elk() else { return };
        let who = {
            let c = area(&mut s).world().combat();
            if kite { c.kite.unwrap() } else { c.who(MIA).unwrap() }
        };
        {
            let c = area(&mut s).world_mut().combat_mut();
            let ch = &mut c.scene.chars[who];
            ch.cond.v[cond::CONFUSION] = 3000;
            ch.cond.v[cond::POISON] = 3050;
            ch.hp = 1;
        }
        step(&mut s, 30);
        assert_eq!(area(&mut s).world().combat().condition_effect(who), Some(4), "the confusion's marker");
        let worn = generators_on(&mut s, who);
        for _ in 0..200 {
            step(&mut s, 1);
            if char(&mut s, who).cond[cond::DEAD] != 0 {
                break;
            }
        }
        assert_ne!(char(&mut s, who).cond[cond::DEAD], 0, "{who} not felled by the poison");
        no_marker(&mut s, who, worn, "poison");
    }
    // Whose blow fells her follows the game's one rand(): the first of a
    // few states of it where it is Kite's.
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let (mia, kite) = {
        let c = area(&mut s).world().combat();
        (c.who(MIA).unwrap(), c.kite.unwrap())
    };
    let mut bys = Vec::new();
    let mut s = (0..12u64)
        .find_map(|seed| {
            let mut s = field_with_mia_and_elk()?;
            if seed > 0 {
                area(&mut s).world_mut().state_mut().main.gens.rand = piney_data::rand::Rand(seed);
            }
            let by = felled_beside_a_mimic(&mut s, mia);
            bys.push(by);
            (by == Some(kite)).then_some(s)
        })
        .unwrap_or_else(|| panic!("Mia felled by Kite's blow: {bys:?}"));
    no_marker(&mut s, mia, 0, "Kite's blow");
    // The report's picture: Kite confused, felled by a Mimic's blow in
    // its frame (Mia and Elk down already).
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let elk = area(&mut s).world().combat().who(ELK).unwrap();
    for m in [mia, elk] {
        area(&mut s).world_mut().entry_affect(m, None, 1, [9999, 0, 0]);
    }
    area(&mut s).world_mut().combat_mut().scene.chars[kite].cond.v[cond::CONFUSION] = 3000;
    step(&mut s, 30);
    let worn = generators_on(&mut s, kite);
    let by = felled_beside_a_mimic(&mut s, kite);
    assert!(by.is_some_and(|b| b != mia && b != elk), "Kite felled by {by:?}");
    no_marker(&mut s, kite, worn, "a Mimic's blow");
}

/// The left stick that walks Kite toward heading `h` (radians,
/// `atan2(dx, -dy)`) under a camera at rotation `cam_z`.
fn stick_toward(cam_z: f32, h: f32) -> Raw {
    use std::f32::consts::PI;
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let want = (cam_z - PI - h).rem_euclid(2.0 * PI);
    let mut best = (f32::MAX, still);
    for k in 0..64 {
        let a = k as f32 * PI / 32.0;
        let raw = Raw { lx: (128.0 + 127.0 * a.cos()) as u8, ly: (128.0 + 127.0 * a.sin()) as u8, ..still };
        let mut p = Pad::default();
        p.read(&raw);
        let d = (p.dirc_l.rem_euclid(2.0 * PI) - want).abs();
        let d = d.min(2.0 * PI - d);
        if d < best.0 {
            best = (d, raw);
        }
    }
    best.1
}

/// Issue #36 (and #26's Elk, the report's Gardenia): a member spoken to and
/// left at once froze for good: standing, saying nothing, taking no
/// orders. Opening its menu sends `EntryAffect` 14 (`ccAI::Greeting`:
/// `talkFlag`) and cancelling sends 0 (`talkFlag` off). The greeting sat in
/// the frame's chat queue while the menu slept the tasks, and ran after the
/// talk-off. It now runs inside the affect, as the game's does.
#[test]
fn a_member_spoken_to_and_left_follows_again() {
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let mia = area(&mut s).world().combat().who(MIA).unwrap();
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let mut pad = Pad::default();
    let pos = |s: &mut Session, c: usize| area(s).world().combat().scene.chars[c].pos.map(f32::from_bits);
    let talk_flag = |s: &mut Session| area(s).world().combat().crew.ais.get(&mia).map(|a| a.talk_flag);
    let mut opened = false;
    for f in 0..4000u64 {
        let a = area(&mut s);
        if a.ui().menu_type() == 21 {
            opened = true;
            break;
        }
        let w = a.world();
        let raw = if w.command_target() == Some(mia) {
            Raw { buttons: if f % 30 == 0 { Buttons::CROSS } else { Buttons::NONE }, ..still }
        } else {
            let c = w.combat();
            let (p, q) = (c.scene.chars[c.kite.unwrap()].pos, c.scene.chars[mia].pos);
            let (dx, dy) = (f32::from_bits(q[0]) - f32::from_bits(p[0]), f32::from_bits(q[1]) - f32::from_bits(p[1]));
            stick_toward(f32::from_bits(w.camera().list.rot()[2]), dx.atan2(-dy))
        };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    }
    assert!(opened, "Mia's menu (21) never opened");
    assert_eq!(talk_flag(&mut s), Some(true), "spoken to, she listens");
    // Cancel: the menu shuts.
    for f in 0..120 {
        pad.read(&Raw { buttons: if f % 60 == 0 { Buttons::CIRCLE } else { Buttons::NONE }, ..still });
        s.step(&pad);
        s.take_events();
    }
    assert_eq!(area(&mut s).ui().menu_type(), -1, "the menu shut");
    assert_eq!(talk_flag(&mut s), Some(false), "the talk is over for her");
    // Kite walks away; she follows.
    let kite = area(&mut s).world().combat().kite.unwrap();
    let start = pos(&mut s, mia);
    for _ in 0..240 {
        let w = area(&mut s).world();
        let raw = stick_toward(f32::from_bits(w.camera().list.rot()[2]), 0.0);
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    }
    let (k, m) = (pos(&mut s, kite), pos(&mut s, mia));
    let moved = (m[0] - start[0]).hypot(m[1] - start[1]);
    assert!(moved > 300.0, "Mia stood: moved {moved:.0}, Kite {:.0} away", (k[0] - m[0]).hypot(k[1] - m[1]));
}

/// Issue #26: Elk felled three times in one fight and raised each time by
/// the Resurrect (while down, lying, and as a ghost) keeps what his AI is
/// made with (`manualSW`, `talkFlag`, the strategy, his registry slot, the
/// party flag), and then takes a direct order: Repth on Kite (CHAT's
/// Designate Skill, `RequestChatCmd(5)`), which he casts.
#[test]
fn elk_raised_again_and_again_takes_orders() {
    const REPTH: i16 = 150;
    let Some(mut s) = field_with_mia_and_elk() else { return };
    let (mia, elk, kite) = {
        let c = area(&mut s).world().combat();
        (c.who(MIA).unwrap(), c.who(ELK).unwrap(), c.kite.unwrap())
    };
    let made = |s: &mut Session| {
        let c = area(s).world().combat();
        let (a, sp) = (&c.crew.ais[&elk], &c.crew.spc[&elk]);
        (a.manual_sw, a.talk_flag, a.strategy, sp.spc_list_num, c.scene.chars[elk].party_flag & 7)
    };
    let before = made(&mut s);
    for how in ["down", "lying", "a ghost"] {
        area(&mut s).world_mut().entry_affect(elk, Some(mia), 1, [9999, 0, 0]);
        step(&mut s, 1);
        assert_ne!(char(&mut s, elk).cond[cond::DEAD], 0, "Elk not felled");
        match how {
            "down" => step(&mut s, 5),
            "lying" => lying(&mut s, elk),
            _ => {
                for _ in 0..600 {
                    step(&mut s, 1);
                    if char(&mut s, elk).cond[cond::DEAD] == 4 {
                        break;
                    }
                }
                assert_eq!(char(&mut s, elk).cond[cond::DEAD], 4, "Elk never a ghost");
            }
        }
        resurrect(&mut s, elk);
        step(&mut s, 120);
        assert_eq!(char(&mut s, elk).cond[cond::DEAD], 0, "Elk raised while {how}");
        assert_eq!(made(&mut s), before, "Elk's AI after he was raised while {how}");
    }
    {
        let w = area(&mut s).world_mut();
        let save = &mut w.state_mut().save;
        let at = piney_fieldui::items::SKILL_LIST + 40 * ELK as usize;
        if !(0..20).any(|k| save.i16(at + 2 * k) == REPTH) {
            let free = (0..20).find(|&k| save.i16(at + 2 * k) < 0).unwrap();
            save.set_i16(at + 2 * free, REPTH);
        }
        let c = w.combat_mut();
        c.scene.chars[elk].sp = c.scene.chars[elk].max_sp.max(60);
        c.scene.chars[kite].hp = (c.scene.chars[kite].max_hp / 3).max(1);
        w.chat_cmd(elk, 5, Some(kite), i32::from(REPTH));
    }
    for _ in 0..600 {
        step(&mut s, 1);
        if char(&mut s, elk).skill_id == REPTH {
            return;
        }
    }
    panic!("Elk never cast Repth on Kite: {:?}", made(&mut s));
}
