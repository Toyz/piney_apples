//! Issue #76: an Antidote or a Restorative used from PERSONAL in a field:
//! its `ccUseItemRequest` (gcmn 0x0057aa80) asks `ccItemSkillRequest(plw,
//! plw, 178 or 179, 0)`, stype 1, whose `_ccSkillRequest` calls
//! `effSkillStart(plw, sid, 1, 0)` (gcmn 0x00572b58) and so `ccSeOn3D(104,
//! pos)` (main 0x001d3970).

use piney_battle::party::ai::SysMsg;
use piney_input::{Buttons, Raw};

use super::ride::{area, in_field, raw};
use super::*;

/// Kite's first item, `id` of category `cat`, used on him from
/// PERSONAL, Items; the sounds asked for from the use on, and the energy
/// heard over 120 frames with every event routed but SE `drop`.
fn sounds_of_use(cat: u8, id: i16, drop: Option<usize>) -> Option<(Vec<usize>, i64)> {
    let (mut s, _) = in_field()?;
    let audio = crate::sound::Audio::headless(&s.env.iso).ok()?;
    let mut buf = vec![0i16; 2 * 800];
    let mut energy = 0i64;
    let mut pad = Pad::default();
    let (mut given, mut used, mut heard) = (false, None, Vec::new());
    for f in 0..2000u32 {
        let ready = match &s.stage {
            Stage::Area(a) => matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 90),
            _ => false,
        };
        if ready && !given {
            let Stage::Area(a) = &mut s.stage else { unreachable!() };
            if a.in_town() {
                unreachable!()
            }
            let save = &mut a.world_mut().state_mut().save;
            save.set_i16(offset::ITEM_LIST, id);
            save.set_u8(offset::ITEM_LIST + 2, cat);
            save.set_u8(offset::ITEM_LIST + 3, 1);
            given = true;
        }
        let b = if !ready || !given || !f.is_multiple_of(8) || used.is_some() {
            Buttons::NONE
        } else {
            let a = area(&s);
            let c = &a.ui().ctrl;
            match (a.ui().menu_type(), c.proccess) {
                (-1, _) => Buttons::TRIANGLE,
                (1, 1) if c.list().select < 1 => Buttons::DOWN,
                _ => Buttons::CROSS,
            }
        };
        pad.read(&raw(b, 128));
        s.step(&pad);
        let events = s.take_events();
        let routed: Vec<Event> =
            events.iter().filter(|e| !matches!(e, Event::Se3d { n, .. } if Some(*n) == drop)).cloned().collect();
        crate::handle(routed, Some(&audio));
        audio.frame();
        audio.render(&mut buf);
        if given && used.is_none() {
            let a = area(&s);
            if a.world().state().save.u8(offset::ITEM_LIST + 3) == 0 {
                used = Some(f);
            }
        }
        if used.is_some() {
            energy += buf.iter().map(|&x| i64::from(x).abs()).sum::<i64>();
            heard.extend(events.iter().filter_map(|e| match e {
                Event::Se3d { n, .. } => Some(*n),
                Event::Se(n) => usize::try_from(*n).ok(),
                _ => None,
            }));
        }
        if used.is_some_and(|u| f > u + 120) {
            break;
        }
    }
    used.map(|_| (heard, energy))
}

/// Issue #76: the Antidote's and the Restorative's one sound, the skill
/// start's 104 (`effCure` and `effSanity` make none, main 0x001cef50 and
/// 0x001cf0d0), asked for and heard over the field.
#[test]
fn the_cures_sound_the_skill_start() {
    for (id, what) in [(3, "antidote"), (4, "restorative")] {
        let Some((heard, energy)) = sounds_of_use(10, id, None) else { return };
        let Some((_, without)) = sounds_of_use(10, id, Some(104)) else { return };
        assert!(heard.contains(&104), "{what}: no effSkillStart sound: {heard:?}");
        assert!(energy > without, "{what}: 104 not heard ({energy} against {without})");
    }
}

/// The same from power-on: a player's log (`PINEY_PADLOG`, row
/// `PINEY_LAUNCHER_ROW`) replayed through the launcher to `PINEY_FROM`, in a
/// field or dungeon, then an Antidote given and used there; the sound's
/// energy over the 120 frames after, with every event routed from power-on,
/// and again with SE 104 held back.
/// Whether the item list holds item `id` of category `cat`.
fn holds(save: &piney_data::save::SaveData, cat: u8, id: i16) -> bool {
    (0..40).any(|k| {
        let at = offset::ITEM_LIST + 4 * k;
        save.i16(at) == id && save.u8(at + 2) == cat && save.u8(at + 3) > 0
    })
}

#[test]
#[ignore]
fn an_antidote_sounds_from_power_on() {
    let Some(log) = std::env::var_os("PINEY_PADLOG") else { return };
    let log = log.into_string().unwrap();
    let from = std::env::var("PINEY_FROM").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(7400);
    // PINEY_ITEM=ID of category 10 (3 the Antidote), PINEY_DROP=SE.
    let item = std::env::var("PINEY_ITEM").ok().and_then(|v| v.parse::<i16>().ok()).unwrap_or(3);
    let held = std::env::var("PINEY_DROP").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(104);
    let run = |drop: Option<usize>| {
        use std::cell::Cell;
        let (given, used) = (Cell::new(false), Cell::new(None::<u32>));
        let (mut energy, mut heard) = (0i64, Vec::new());
        let mut buf = vec![0i16; 2 * 800];
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let pad_of = |f: u32, mode: &mut dyn Mode, raw: Raw| {
            if f < from || used.get().is_some_and(|u| f > u + 120) {
                return raw;
            }
            let Some(s) = mode.session() else { return raw };
            let Stage::Area(a) = &mut s.stage else { return raw };
            if a.in_town() {
                return raw;
            }
            if !given.get() {
                let save = &mut a.world_mut().state_mut().save;
                save.set_i16(offset::ITEM_LIST, item);
                save.set_u8(offset::ITEM_LIST + 2, 10);
                save.set_u8(offset::ITEM_LIST + 3, 1);
                given.set(true);
            }
            if used.get().is_some() || !f.is_multiple_of(8) {
                return still;
            }
            let c = &a.ui().ctrl;
            // PERSONAL (2) at its Items row, the list (5) at its top.
            let b = match (a.ui().menu_type(), c.list().select) {
                (-1, _) => Buttons::TRIANGLE,
                (2, s) if s < 1 => Buttons::DOWN,
                (2, s) if s > 1 => Buttons::UP,
                (5, s) if s > 0 => Buttons::UP,
                _ => Buttons::CROSS,
            };
            Raw { buttons: b, ..still }
        };
        let routed = |e: &Event| !matches!(e, Event::Se3d { n, .. } if Some(*n) == drop);
        crate::mode::launcher::replay_pad_log_with(&log, pad_of, routed, |f, mode, events, audio, _| {
            audio.render(&mut buf);
            if given.get() && used.get().is_none() {
                let gone = mode.session().is_some_and(|s| match &s.stage {
                    Stage::Area(a) if !a.in_town() => !holds(&a.world().state().save, 10, item),
                    _ => false,
                });
                if gone {
                    used.set(Some(f));
                }
            }
            if used.get().is_some_and(|u| f <= u + 120) {
                energy += buf.iter().map(|&x| i64::from(x).abs()).sum::<i64>();
                heard.extend(events.iter().filter_map(|e| match e {
                    Event::Se3d { n, .. } => Some(*n),
                    Event::Se(n) => usize::try_from(*n).ok(),
                    _ => None,
                }));
            }
        });
        (used.get(), heard, energy)
    };
    let (used, heard, energy) = run(None);
    let (_, _, without) = run(Some(held));
    println!("used at {used:?}: {heard:?} energy {energy}, without {held} {without}");
}

/// What a member's use of a cure was heard as, from the session's first
/// frame: the 3D sounds asked for from the order on, with their places,
/// the energy over the 120 frames after the use, Orca's place, and
/// whether Kite's condition went.
struct MemberCure {
    sounds: Vec<(usize, [u32; 4])>,
    energy: i64,
    orca: [u32; 4],
    cured: bool,
}

/// Orca, in a field of disc `disc` at event `event`, holding one item
/// `id` of category 10, ordered by CHAT's Designate Skill (`RequestChatCmd`
/// 5) to cast `sid` on Kite, who has condition `cond`: his AI finds the
/// item for the skill (`SearchItemListBySkill`) and uses it
/// (`ccAI::UseItem`, gcmn 0x00589410). Every event routed to a headless
/// engine from the first frame, SE `drop` held back.
fn member_cure(disc: &str, event: i32, id: i16, sid: i32, cond: usize, drop: Option<usize>) -> Option<MemberCure> {
    let (mut s, _) = ride::in_field_on(disc, event)?;
    let audio = crate::sound::Audio::headless(&s.env.iso).ok()?;
    let mut buf = vec![0i16; 2 * 800];
    let mut pad = Pad::default();
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let (mut ordered, mut used) = (None::<u32>, None::<u32>);
    let mut out = MemberCure { sounds: Vec::new(), energy: 0, orca: [0; 4], cured: false };
    for f in 0..3000u32 {
        if let Stage::Area(a) = &mut s.stage
            && !a.in_town()
            && ordered.is_none()
            && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 90)
        {
            let save = &mut a.world_mut().state_mut().save;
            let at = piney_data::save::by_id::item_list(2);
            save.set_i16(at, id);
            save.set_u8(at + 2, 10);
            save.set_u8(at + 3, 1);
            let c = a.world_mut().combat_mut();
            let (Some(k), Some(o)) = (c.kite, c.party.members[1]) else { panic!("no Orca in {disc}'s party") };
            c.scene.chars[k].cond[cond] = 5400;
            a.world_mut().chat_cmd(o, 5, Some(k), sid);
            ordered = Some(f);
        }
        pad.read(&still);
        s.step(&pad);
        let events = s.take_events();
        if ordered.is_some() {
            out.sounds.extend(events.iter().filter_map(|e| match e {
                Event::Se3d { n, pos, .. } => Some((*n, *pos)),
                _ => None,
            }));
        }
        let routed = events.into_iter().filter(|e| !matches!(e, Event::Se3d { n, .. } if Some(*n) == drop));
        crate::handle(routed.collect(), Some(&audio));
        audio.frame();
        audio.render(&mut buf);
        if let Stage::Area(a) = &s.stage
            && ordered.is_some()
        {
            let c = a.world().combat();
            let (Some(k), Some(o)) = (c.kite, c.party.members[1]) else { return None };
            let left = a.world().state().save.u8(piney_data::save::by_id::item_list(2) + 3);
            if used.is_none() && left == 0 {
                used = Some(f);
                out.orca = c.scene.chars[o].pos;
            }
            out.cured = c.scene.chars[k].cond[cond] == 0;
        }
        if let Some(u) = used {
            out.energy += buf.iter().map(|&x| i64::from(x).abs()).sum::<i64>();
            if f > u + 120 {
                break;
            }
        }
    }
    used.map(|_| out)
}

/// Issue #76: a member's Antidote (Rip Teyn, 178, on a poisoned Kite) or
/// Restorative (Rip Synk, 179, on a sleeping one) sounds the skill start's
/// 104 at the member, as the game's `_ccSkillRequest` makes it at the
/// AI's call (gcmn 0x00572b58), and it is heard. The port carried the use
/// out after the frame, past the effect task: its `effSkillStart` was
/// dropped, and a member's cure made no sound at all. Every volume.
#[test]
fn a_members_cure_sounds_the_skill_start() {
    use piney_battle::param::cond;
    for (disc, event) in [("infection", 25), ("mutation", 105), ("outbreak", 205), ("quarantine", 305)] {
        for (id, sid, c) in [(3, 178, cond::POISON), (4, 179, cond::SLEEP)] {
            let what = format!("{disc}, item {id}");
            let Some(heard) = member_cure(disc, event, id, sid, c, None) else { return };
            let Some(without) = member_cure(disc, event, id, sid, c, Some(104)) else { return };
            assert!(heard.cured, "{what}: Kite not cured");
            assert!(
                heard.sounds.contains(&(104, heard.orca)),
                "{what}: no effSkillStart sound at Orca {:x?}: {:x?}",
                heard.orca,
                heard.sounds
            );
            assert!(
                heard.energy > without.energy,
                "{what}: 104 not heard ({} against {})",
                heard.energy,
                without.energy
            );
        }
    }
}

/// A member's soul, whose `ccUseItemRequest` affects first and then calls
/// `effHeal` (gcmn 0x0057aa80, ids 18 to 20): Orca, holding a Mage's Soul
/// (18), told by a system message of kind 7 (`ccAI::ReadSysMsg`'s use of
/// `param` on `pointer`) to use it on Kite, whose SP is low. The affect and
/// what follows are the runtime's, after the frame; the effHeal they make
/// reaches the effect task, which sounds its 75 at Kite. Its show went
/// past the effect task and was dropped before.
#[test]
fn a_members_soul_sounds_its_heal() {
    let Some((mut s, _)) = ride::in_field_on("infection", 25) else { return };
    let Ok(audio) = crate::sound::Audio::headless(&s.env.iso) else { return };
    let mut buf = vec![0i16; 2 * 800];
    let mut pad = Pad::default();
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let (mut sent, mut heard, mut kite, mut sp) = (None::<u32>, Vec::new(), [0; 4], (0, 0));
    for f in 0..600u32 {
        if let Stage::Area(a) = &mut s.stage
            && sent.is_none()
            && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 90)
        {
            let save = &mut a.world_mut().state_mut().save;
            let at = piney_data::save::by_id::item_list(2);
            save.set_i16(at, 18);
            save.set_u8(at + 2, 10);
            save.set_u8(at + 3, 1);
            let c = a.world_mut().combat_mut();
            let (Some(k), Some(o)) = (c.kite, c.party.members[1]) else { panic!("no Orca in the party") };
            c.scene.chars[k].sp = 0;
            let id = c.crew.sys_msg_id(o) as u16;
            c.crew.send(SysMsg::new(7 << 16, id, id).carrying(10 << 16 | 18, Some(k)), 0);
            sent = Some(f);
        }
        pad.read(&still);
        s.step(&pad);
        let events = s.take_events();
        if sent.is_some() {
            heard.extend(events.iter().filter_map(|e| match e {
                Event::Se3d { n, pos, .. } => Some((*n, *pos)),
                _ => None,
            }));
        }
        crate::handle(events, Some(&audio));
        audio.frame();
        audio.render(&mut buf);
        if let Stage::Area(a) = &s.stage
            && let Some(k) = a.world().combat().kite
        {
            let ch = &a.world().combat().scene.chars[k];
            (kite, sp) = (ch.pos, (ch.sp, ch.max_sp));
        }
        if sent.is_some_and(|t| f > t + 240) {
            break;
        }
    }
    assert!(sp.0 > 0, "Kite's SP not restored: {sp:?}");
    assert!(heard.contains(&(75, kite)), "no effHeal sound at Kite {kite:x?}: {heard:x?}");
}
