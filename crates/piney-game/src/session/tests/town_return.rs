//! Back in a town from a field: the party's faces, the members' kit and
//! the trade lists as `ccSetupGameCtrl` leaves them.

use piney_world::world::CharId;
use std::path::Path;

use piney_data::volume::Volume;

use crate::session::tests::area15::{disc, hold, playing, start};

use super::*;

/// Orca's, BlackRose's and Mistral's `charTbl` rows.
const ORCA: i32 = 2;
const BLACKROSE: i32 = 15;
const MISTRAL: i32 = 16;

/// The town's world once its set-up is well over.
pub(super) fn in_town(s: &Session) -> Option<&crate::mode::area::AreaMode> {
    match &s.stage {
        Stage::Area(w) if w.in_town() && matches!(w.world().phase(), piney_world::Phase::Play(n) if n > 30) => Some(w),
        _ => None,
    }
}

/// PERSONAL, Party, Add, member `pc`'s face, OK, the greeting closed: the
/// pad for the menus as they stand (`None` once done).
fn invite_pad(w: &crate::mode::area::AreaMode, f: u64, pc: i32) -> Option<Raw> {
    let ui = w.ui();
    let c = &ui.ctrl;
    let still = |b: Buttons| Raw { buttons: b, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let every = |n: u64, b: Buttons| still(if f.is_multiple_of(n) { b } else { Buttons::NONE });
    let go_to_item = |item: i16| {
        let l = c.list();
        match l.items.iter().take(l.y.max(0) as usize).position(|&it| it == item) {
            Some(r) if r as i16 == l.select => Buttons::CROSS,
            Some(r) if (r as i16) > l.select => Buttons::DOWN,
            Some(_) => Buttons::UP,
            None => Buttons::NONE,
        }
    };
    Some(match (ui.menu_type(), c.proccess) {
        (-1, _) if w.world().party().contains(&pc) => return None,
        (-1, _) => every(30, Buttons::TRIANGLE),
        (0, 1) => every(8, go_to_item(9)),
        (9, 1) => every(8, go_to_item(68)),
        (68, 2) if i32::from(c.face_num) == pc => every(8, Buttons::CROSS),
        (68, 2) => every(8, Buttons::DOWN),
        (68, 5) => every(8, Buttons::CROSS),
        (68, p) if p >= 20 => every(24, Buttons::CROSS),
        (0 | 9, _) if w.world().party().contains(&pc) => every(8, Buttons::CIRCLE),
        _ => still(Buttons::NONE),
    })
}

/// Member `pc` called by the Party menu in `s`'s town (his address and
/// Kite's leave to call set first).
fn invite(s: &mut Session, pc: i32) {
    let Stage::Area(w) = &mut s.stage else { panic!("not in a town: {}", Mode::title(s)) };
    if !w.in_town() {
        panic!("not in a town: {}", Mode::title(s))
    }
    let save = &mut w.world_mut().state_mut().save;
    for at in [offset::PARTY_MEMBER_FLAG, offset::PARTY_MEMBER_CALL] {
        save.set_i32(at, save.i32(at) | 1 << pc);
    }
    let mut pad = Pad::default();
    for f in 1..4000u64 {
        let Stage::Area(w) = &s.stage else { panic!("left the town: {}", Mode::title(s)) };
        if !w.in_town() {
            panic!("left the town: {}", Mode::title(s))
        }
        let Some(raw) = invite_pad(w, f, pc) else { return };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    }
    panic!("{pc} never joined: {}", Mode::title(s));
}

/// From the town to story area 14's field, until its fade in.
pub(super) fn to_the_field(s: &mut Session, iso: &Path) {
    let mut d = Iso::open(iso).unwrap();
    s.carry.world_man = crate::mode::area::story_world_man(&mut d, 14, false).unwrap();
    s.change_area_now(1, 14);
    hold(s, 128, 128, 900, |s| playing(s).is_some());
}

/// Back to Mac Anu by the console's `town 0` (a Gate Out), until the
/// town's set-up is over.
pub(super) fn back_to_town(s: &mut Session) {
    s.console("town 0");
    hold(s, 128, 128, 900, |s| in_town(s).is_some());
}

/// Issue #3: Orca called by the Party menu in Mac Anu, taken to a field
/// and back: every member's menu face in each (Kite's own before the
/// bracelet, row 18), which the status page and the panels draw
/// (`ccCheckMenuFaceNameParty` in each scene's `ccMenuCtrl`).
#[test]
fn faces_come_back_from_a_field() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 900, |s| in_town(s).is_some());
    invite(&mut s, ORCA);
    let faces = |party: [i32; 3], tex: [i32; 4]| {
        for (slot, &id) in party.iter().enumerate() {
            assert_eq!(tex[slot], if id == 0 { 18 } else { id }, "slot {slot} of {party:?}");
        }
    };
    let Stage::Area(w) = &s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    assert_eq!(w.world().party(), [0, ORCA, -1]);
    faces(w.world().party(), w.ui().ctrl.face_tex);
    to_the_field(&mut s, &iso);
    let Stage::Area(a) = &s.stage else { unreachable!() };
    if a.in_town() {
        unreachable!()
    }
    faces(a.world().party(), a.ui().ctrl.face_tex);
    back_to_town(&mut s);
    let Stage::Area(w) = &s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    assert_eq!(w.world().party(), [0, ORCA, -1]);
    faces(w.world().party(), w.ui().ctrl.face_tex);
}

/// PERSONAL, Status, then R1 to party page `page` (`None` once there).
fn status_pad(w: &crate::mode::area::AreaMode, f: u64, page: i16) -> Option<Raw> {
    let c = &w.ui().ctrl;
    let still = |b: Buttons| Raw { buttons: b, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let every = |n: u64, b: Buttons| still(if f.is_multiple_of(n) { b } else { Buttons::NONE });
    Some(match (w.ui().menu_type(), c.proccess) {
        (-1, _) => every(30, Buttons::TRIANGLE),
        (0, 1) => {
            let l = c.list();
            let b = match l.items.iter().take(l.y.max(0) as usize).position(|&it| it == 8) {
                Some(r) if r as i16 == l.select => Buttons::CROSS,
                Some(r) if (r as i16) > l.select => Buttons::DOWN,
                Some(_) => Buttons::UP,
                None => Buttons::NONE,
            };
            every(8, b)
        }
        (8, 1) if c.list().page == page => return None,
        (8, 1) => every(8, Buttons::R1),
        _ => still(Buttons::NONE),
    })
}

/// PERSONAL (menu 1 in a field), Gate Out (10), YES: the pad at frame
/// `f`.
fn gate_out_pad(a: &crate::mode::area::AreaMode, f: u64) -> Raw {
    let ui = a.ui();
    let m = &ui.ctrl;
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let press = |b: Buttons| if f.is_multiple_of(8) { Raw { buttons: b, ..still } } else { still };
    let go_to = |row: i16| match m.list().select {
        r if r == row => Buttons::CROSS,
        r if r < row => Buttons::DOWN,
        _ => Buttons::UP,
    };
    match (ui.menu_type(), m.proccess) {
        // A menu changing (88, 92 from Mutation on): wait.
        _ if m.menu != m.menu_next => still,
        (-1, _) => press(Buttons::TRIANGLE),
        (1 | 2, 1) => {
            let l = m.list();
            match l.items.iter().take(l.y.max(0) as usize).position(|&it| it == 10) {
                Some(r) => press(go_to(r as i16)),
                None => press(Buttons::CIRCLE),
            }
        }
        (10, 1) => press(go_to(0)),
        (10, _) => press(Buttons::CROSS),
        _ => press(Buttons::CIRCLE),
    }
}

/// Issue #3's screen: BlackRose and Mistral called in Mac Anu, a field,
/// back by PERSONAL's Gate Out, and each one's Status page opened:
/// `StatusMenuDisp`'s `FacePanel` sends the member's slot's `menuFace`
/// sprite, whose face is the member's `menuFaceCcsList` row.
#[test]
fn the_status_portraits_come_back_from_a_field() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 900, |s| in_town(s).is_some());
    invite(&mut s, BLACKROSE);
    invite(&mut s, MISTRAL);
    to_the_field(&mut s, &iso);
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let mut pad = Pad::default();
    for f in 0..3000u64 {
        if in_town(&s).is_some() {
            break;
        }
        let raw = match &s.stage {
            Stage::Area(a) if !a.in_town() && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 12) => {
                gate_out_pad(a, f)
            }
            _ => still,
        };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    }
    let Stage::Area(w) = &s.stage else { panic!("not back in Mac Anu: {}", Mode::title(&s)) };
    if !w.in_town() {
        panic!("not back in Mac Anu: {}", Mode::title(&s))
    }
    assert_eq!(w.world().party(), [0, BLACKROSE, MISTRAL]);
    for (page, id) in [(1i16, BLACKROSE), (2, MISTRAL)] {
        for f in 1..3000u64 {
            let Stage::Area(w) = &s.stage else { panic!("left the town: {}", Mode::title(&s)) };
            if !w.in_town() {
                panic!("left the town: {}", Mode::title(&s))
            }
            let Some(raw) = status_pad(w, f, page) else { break };
            pad.read(&raw);
            s.step(&pad);
            s.take_events();
        }
        let Stage::Area(w) = &s.stage else { unreachable!() };
        if !w.in_town() {
            unreachable!()
        }
        let ui = w.ui();
        assert_eq!((ui.ctrl.menu, ui.ctrl.list().page), (8, page), "{id}'s Status page");
        let faces: Vec<u8> = (ui.draws().iter())
            .filter_map(|d| match d {
                piney_fieldui::ctrl::Draw::Send(p) => p.first().and_then(|p| match p.obj {
                    piney_fieldui::spr::Obj::MenuFace(i) => Some(i),
                    _ => None,
                }),
                _ => None,
            })
            .collect();
        assert_eq!(faces, [page as u8], "{id}'s portrait draw");
        assert_eq!(ui.ctrl.face_tex[page as usize], id, "{id}'s face");
    }
}

/// `id`'s Status page (party page `page`) opened in the town: the slot
/// the page is on (`StatusMenuDisp` walks the occupied slots) sends its
/// `menuFace`, whose face is `id`'s `menuFaceCcsList` row. The menu closed
/// after.
fn portrait(s: &mut Session, page: i16, id: i32) {
    let mut pad = Pad::default();
    for f in 1..3000u64 {
        let Stage::Area(w) = &s.stage else { panic!("left the town: {}", Mode::title(s)) };
        if !w.in_town() {
            panic!("left the town: {}", Mode::title(s))
        }
        let Some(raw) = status_pad(w, f, page) else { break };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    }
    let Stage::Area(w) = &s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    let ui = w.ui();
    assert_eq!((ui.ctrl.menu, ui.ctrl.list().page), (8, page), "{id}'s Status page");
    let slot = w.world().party().iter().position(|&m| m == id).expect("in the party");
    let faces: Vec<u8> = (ui.draws().iter())
        .filter_map(|d| match d {
            piney_fieldui::ctrl::Draw::Send(p) => p.first().and_then(|p| match p.obj {
                piney_fieldui::spr::Obj::MenuFace(i) => Some(i),
                _ => None,
            }),
            _ => None,
        })
        .collect();
    assert!(faces.contains(&(slot as u8)), "{id}'s portrait draw: slot {slot}, sent {faces:?}");
    assert_eq!(ui.ctrl.face_tex[slot], id, "{id}'s face");
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    for f in 0..600u64 {
        let Stage::Area(w) = &s.stage else { break };
        if !w.in_town() {
            break;
        }
        if w.ui().menu_type() == -1 {
            break;
        }
        pad.read(&Raw { buttons: if f % 8 == 0 { Buttons::CIRCLE } else { Buttons::NONE }, ..still });
        s.step(&pad);
        s.take_events();
    }
}

/// Issue #3 by the other ways the party changes around a field: Mistral
/// and BlackRose called, BlackRose felled in the field, back by Gate Out;
/// then BlackRose out of the party (`ccParty::DelMember` of her slot,
/// which leaves Mistral in slot 2 behind an empty one), a field and back by
/// `town 0`. Each Status page draws its member's slot's face: the faces
/// follow `memberID` in every scene's `ccMenuCtrl` and every join.
#[test]
fn the_status_portraits_follow_the_slots() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 900, |s| in_town(s).is_some());
    invite(&mut s, BLACKROSE);
    invite(&mut s, MISTRAL);
    to_the_field(&mut s, &iso);
    {
        let Stage::Area(a) = &mut s.stage else { unreachable!() };
        if a.in_town() {
            unreachable!()
        }
        let w = a.world_mut();
        let (br, k) = (w.combat().who(BLACKROSE).expect("BlackRose in the field"), w.combat().kite);
        w.entry_affect(br, k, 1, [9999, 0, 0]);
    }
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let mut pad = Pad::default();
    for f in 0..3000u64 {
        if in_town(&s).is_some() {
            break;
        }
        let raw = match &s.stage {
            Stage::Area(a) if !a.in_town() && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 12) => {
                gate_out_pad(a, f)
            }
            _ => still,
        };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    }
    let Stage::Area(w) = &mut s.stage else { panic!("not back in Mac Anu: {}", Mode::title(&s)) };
    if !w.in_town() {
        panic!("not back in Mac Anu: {}", Mode::title(&s))
    }
    assert_eq!(w.world().party(), [0, BLACKROSE, MISTRAL]);
    portrait(&mut s, 1, BLACKROSE);
    portrait(&mut s, 2, MISTRAL);
    let Stage::Area(w) = &mut s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    w.world_mut().party_remove(BLACKROSE);
    assert_eq!(w.world().party(), [0, -1, MISTRAL]);
    portrait(&mut s, 1, MISTRAL);
    to_the_field(&mut s, &iso);
    back_to_town(&mut s);
    let Stage::Area(w) = &s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    assert_eq!(w.world().party(), [0, -1, MISTRAL]);
    portrait(&mut s, 1, MISTRAL);
}

/// Orca's `spcDefaultItemList` row: (category, id, count).
fn kit(v: Volume) -> Vec<(i32, i32, i32)> {
    let rows = piney_data::tables::battle::of(v).spc_default_items;
    rows[ORCA as usize]
        .iter()
        .filter(|e| e.category >= 0)
        .map(|e| (i32::from(e.category), i32::from(e.id), i32::from(e.num)))
        .collect()
}

/// Issue #4: Orca's kit used up in a field (his address known), and his
/// gold; back in Mac Anu `SetSpcItemTown` has bought it back up to its
/// counts with his own gold, not Kite's.
#[test]
fn the_kit_comes_back_in_town() {
    use piney_battle::rules::item::{del_item, get_item_num};
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, Some(14));
    hold(&mut s, 128, 128, 900, |s| playing(s).is_some());
    let kit = kit(Volume::Inf);
    assert!(!kit.is_empty());
    let gold = piney_data::save::by_id::spc_param(ORCA as usize) + offset::SPC_GOLD;
    let Stage::Area(a) = &mut s.stage else { unreachable!() };
    if a.in_town() {
        unreachable!()
    }
    let save = a.save_mut();
    let kite_gold = save.i32(piney_data::save::by_id::spc_param(0) + offset::SPC_GOLD);
    for at in [offset::PARTY_MEMBER_FLAG, offset::PARTY_MEMBER_CALL] {
        save.set_i32(at, save.i32(at) | 1 << ORCA);
    }
    for &(cat, id, _) in &kit {
        del_item(save, ORCA, cat, id, 99);
        assert_eq!(get_item_num(save, ORCA, cat, id), 0);
    }
    save.set_i32(gold, 5000);
    back_to_town(&mut s);
    let Stage::Area(w) = &s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    let save = &w.world().state().save;
    let mut cost = 0;
    for &(cat, id, n) in &kit {
        assert_eq!(get_item_num(save, ORCA, cat, id), n, "item {cat}/{id}");
        cost += n * piney_battle::rules::restock::item_price(Volume::Inf, cat, id);
    }
    assert_eq!(save.i32(gold), (5000 - cost).max(0), "Orca's gold");
    assert_eq!(save.i32(piney_data::save::by_id::spc_param(0) + offset::SPC_GOLD), kite_gold, "Kite's gold");
}

/// Issue #9: Orca's Speed Charm and an NPC's restocking trade taken (the
/// trade empties the slot, `DelSpcTradeList`); back in Mac Anu
/// `SetTradeItemTown` has both back, and out to a field again after a
/// second trade, again.
#[test]
fn trades_come_back_each_scene() {
    use piney_data::save::by_id::{npc_trade_list, spc_trade_list};
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, Some(14));
    hold(&mut s, 128, 128, 900, |s| playing(s).is_some());
    let t = piney_data::tables::newgame::of(Volume::Inf);
    let charm = t.spc_trade[ORCA as usize - 1][0];
    assert_ne!(charm.sw, 0, "Orca's first trade restocks");
    let (npc, slot, trade) = t
        .npc_trade
        .iter()
        .enumerate()
        .find_map(|(k, l)| l.iter().take(15).position(|e| e.sw != 0).map(|j| (k, j, l[j].lst)))
        .expect("an NPC's restocking trade");
    let spots = [spc_trade_list(ORCA as usize - 1), npc_trade_list(npc) + 4 * slot];
    let take = |save: &mut SaveData| {
        for at in spots {
            save.set_i16(at, -1);
            save.set_u8(at + 2, 0xff);
            save.set_u8(at + 3, 0);
        }
    };
    let held = |save: &SaveData| spots.map(|at| (save.i16(at), save.u8(at + 2) as i8, save.u8(at + 3) as i8));
    let want = [(charm.lst.id, charm.lst.category, charm.lst.num), (trade.id, trade.category, trade.num)];
    let Stage::Area(a) = &mut s.stage else { unreachable!() };
    if a.in_town() {
        unreachable!()
    }
    take(a.save_mut());
    back_to_town(&mut s);
    let Stage::Area(w) = &mut s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    assert_eq!(held(&w.world().state().save), want, "in Mac Anu");
    take(&mut w.world_mut().state_mut().save);
    to_the_field(&mut s, &iso);
    let Stage::Area(a) = &s.stage else { unreachable!() };
    if a.in_town() {
        unreachable!()
    }
    assert_eq!(held(&a.world().state().save), want, "in the field");
}

/// The town's trades come from the game's one `rand()` as the field left
/// it: `SetTradeItemTown` draws on from the field's last draw. The port
/// had drawn the restocks from a stream of their own from 1, so every
/// boot's towns offered the same whatever was played before.
#[test]
fn the_town_restocks_from_the_rand_the_field_left() {
    use piney_data::save::by_id::npc_trade_list;
    let Some((iso, archive)) = disc() else { return };
    let npcs = piney_data::tables::newgame::of(Volume::Inf).npc_trade.len();
    // Each NPC's last slot back in Mac Anu, the field's rand() at `seed`
    // as Kite leaves.
    let offers = |seed: u64| -> Vec<(i16, u8)> {
        let mut s = start(&iso, &archive, Some(14));
        hold(&mut s, 128, 128, 900, |s| playing(s).is_some());
        let Stage::Area(a) = &mut s.stage else { unreachable!() };
        if a.in_town() {
            unreachable!()
        }
        a.world_mut().state_mut().main.gens.rand = piney_data::rand::Rand(seed);
        back_to_town(&mut s);
        let Stage::Area(w) = &s.stage else { unreachable!() };
        if !w.in_town() {
            unreachable!()
        }
        let save = &w.world().state().save;
        (0..npcs).map(|k| npc_trade_list(k) + 4 * 15).map(|at| (save.i16(at), save.u8(at + 2))).collect()
    };
    let a = offers(7);
    assert_eq!(a, offers(7), "the same draws, the same trades");
    assert_ne!(a, offers(0x1234_5678_9abc), "other draws, other trades");
}

/// Issue #2, as the report shows it: Mistral in the party (with
/// BlackRose) runs off through Mac Anu to a shop, and Kite goes up to her
/// and presses the action button. Her menu (`SpcMenu`, 21) sends
/// `EntryAffect` 14 (`ccAI::Greeting`: talkFlag, gDeg); she stops where it
/// found her and turns to face Kite, and stays stopped through Talk (47).
/// A member just called greets Kite and follows him (worklog 742), so the
/// party comes back to the town first: there each goes his own way.
#[test]
fn mistral_spoken_to_while_running_stands_facing_kite() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 900, |s| in_town(s).is_some());
    invite(&mut s, BLACKROSE);
    invite(&mut s, MISTRAL);
    s.console("town 0");
    hold(&mut s, 128, 128, 900, |s| in_town(s).is_none());
    hold(&mut s, 128, 128, 900, |s| in_town(s).is_some());
    // Her place, heading, act and flags, the heading from her to Kite, the menu.
    let mistral = |s: &Session| {
        let Stage::Area(w) = &s.stage else { panic!("left the town: {}", Mode::title(s)) };
        if !w.in_town() {
            panic!("left the town: {}", Mode::title(s))
        }
        let tp = w.world().combat();
        let k = tp.who(MISTRAL).expect("Mistral in town");
        let (at, dirc) = tp.member_place(MISTRAL).unwrap();
        let sp = tp.crew.spc.get(&k).copied().unwrap_or_default();
        let kite = w.world().kite().pos();
        let (dx, dy) =
            (f32::from_bits(kite[0]) - f32::from_bits(at[0]), f32::from_bits(kite[1]) - f32::from_bits(at[1]));
        let moving = sp.move_flag || sp.run_flag;
        (at, f32::from_bits(dirc[2]), sp.act_num, moving, dx.atan2(-dy), w.ui().ctrl.menu)
    };
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let mut pad = Pad::default();
    let mut opened = None;
    for f in 0..6000u64 {
        let (at, _, act, _, _, menu) = mistral(&s);
        if menu == 21 {
            opened = Some((f, at));
            break;
        }
        let Stage::Area(w) = &s.stage else { unreachable!() };
        if !w.in_town() {
            unreachable!()
        }
        let world = w.world();
        let raw = if f < 300 || act != piney_battle::party::fellow::act::RUN {
            still
        } else if world.command_target_id() == Some(CharId::Member(MISTRAL)) {
            Raw { buttons: if f % 30 == 0 { Buttons::CROSS } else { Buttons::NONE }, ..still }
        } else {
            let kite = world.kite().pos();
            let (dx, dy) =
                (f32::from_bits(at[0]) - f32::from_bits(kite[0]), f32::from_bits(at[1]) - f32::from_bits(kite[1]));
            stick_toward(f32::from_bits(world.camera().list.rot()[2]), dx.atan2(-dy))
        };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    }
    let (f0, at0) = opened.expect("Mistral's menu never opened");
    let mut step = |s: &mut Session, b: Buttons| {
        pad.read(&Raw { buttons: b, ..still });
        s.step(&pad);
        s.take_events();
    };
    for f in 0..40 {
        step(&mut s, Buttons::NONE);
        let (at, _, act, _, _, _) = mistral(&s);
        let d = (0..2).map(|k| (f32::from_bits(at[k]) - f32::from_bits(at0[k])).powi(2)).sum::<f32>().sqrt();
        assert!(d < 1.0, "Mistral ran {d:.0} on, {f} frames into her menu (act {act}, opened at {f0})");
    }
    let (_, dirc, act, _, to_kite, _) = mistral(&s);
    assert!((dirc - to_kite).abs() < 0.01, "Mistral faces {dirc:.3}, Kite is at {to_kite:.3} (act {act})");
    // Talk: she stays stopped while it is up.
    step(&mut s, Buttons::CROSS);
    for f in 0..300 {
        step(&mut s, Buttons::NONE);
        let (_, _, act, moving, _, menu) = mistral(&s);
        assert!(
            !moving && act != piney_battle::party::fellow::act::RUN,
            "Mistral moves {f} frames into Talk (act {act})"
        );
        assert!(menu == 47 || f < 10, "not in her Talk page: menu {menu}");
    }
}

/// Issue #2, a member running after Kite: BlackRose and Mistral told to
/// follow him (the CHAT order 9: `ActInTown`'s `actType` 3, then 94);
/// Kite runs off and stops, turns to Mistral and speaks to her while she
/// runs up. Her menu (21) stops her where it found her, facing Kite.
#[test]
fn mistral_running_after_kite_stops_when_spoken_to() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 900, |s| in_town(s).is_some());
    invite(&mut s, BLACKROSE);
    invite(&mut s, MISTRAL);
    let Stage::Area(w) = &mut s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    for id in [BLACKROSE, MISTRAL] {
        if let Some(m) = w.world().combat().who(id) {
            w.world_mut().chat_cmd(m, 9, None, 0);
        }
    }
    // Her place, heading, act and actType, the heading from Kite to her,
    // the menu.
    let mistral = |s: &Session| {
        let Stage::Area(w) = &s.stage else { panic!("left the town: {}", Mode::title(s)) };
        if !w.in_town() {
            panic!("left the town: {}", Mode::title(s))
        }
        let tp = w.world().combat();
        let k = tp.who(MISTRAL).expect("Mistral in town");
        let (at, dirc) = tp.member_place(MISTRAL).unwrap();
        let sp = tp.crew.spc.get(&k).copied().unwrap_or_default();
        let act_type = tp.crew.ais.get(&k).map_or(-1, |a| a.act_type);
        let kite = w.world().kite().pos();
        let (dx, dy) =
            (f32::from_bits(at[0]) - f32::from_bits(kite[0]), f32::from_bits(at[1]) - f32::from_bits(kite[1]));
        (at, f32::from_bits(dirc[2]), (sp.act_num, act_type), dx.atan2(-dy), w.ui().ctrl.menu)
    };
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let mut pad = Pad::default();
    let mut step = |s: &mut Session, raw: Raw| {
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    };
    // Kite runs off along a heading for 400 frames, then stands and turns
    // to her as she runs up (a tap every 6 frames), speaking once she is
    // the target; another heading each try.
    let mut opened = None;
    'tries: for k in 0..8u64 {
        for _ in 0..400 {
            let Stage::Area(w) = &s.stage else { unreachable!() };
            if !w.in_town() {
                unreachable!()
            }
            let cam = f32::from_bits(w.world().camera().list.rot()[2]);
            step(&mut s, stick_toward(cam, k as f32 * 2.1));
        }
        for f in 0..400u64 {
            let (at, _, (act, act_type), from_kite, menu) = mistral(&s);
            if menu == 21 {
                opened = Some((f, at));
                break 'tries;
            }
            let Stage::Area(w) = &s.stage else { unreachable!() };
            if !w.in_town() {
                unreachable!()
            }
            let world = w.world();
            let kite = world.kite().pos();
            let near =
                (0..2).map(|j| (f32::from_bits(at[j]) - f32::from_bits(kite[j])).powi(2)).sum::<f32>() < 500.0 * 500.0;
            let running = act == piney_battle::party::fellow::act::RUN && matches!(act_type, 3 | 94);
            let raw = if !running {
                still
            } else if world.command_target_id() == Some(CharId::Member(MISTRAL)) {
                Raw { buttons: if f % 2 == 0 { Buttons::CROSS } else { Buttons::NONE }, ..still }
            } else if near && f % 6 == 0 {
                stick_toward(f32::from_bits(world.camera().list.rot()[2]), from_kite)
            } else {
                still
            };
            step(&mut s, raw);
        }
    }
    let (f0, at0) = opened.expect("Mistral's menu never opened while she ran after Kite");
    for f in 0..40 {
        step(&mut s, still);
        let (at, _, act, _, _) = mistral(&s);
        let d = (0..2).map(|k| (f32::from_bits(at[k]) - f32::from_bits(at0[k])).powi(2)).sum::<f32>().sqrt();
        assert!(d < 1.0, "Mistral ran {d:.0} on, {f} frames into her menu (act {act:?}, opened at {f0})");
    }
    let (_, dirc, act, from_kite, _) = mistral(&s);
    let tau = 2.0 * std::f32::consts::PI;
    let d = (dirc.rem_euclid(tau) - (from_kite + std::f32::consts::PI).rem_euclid(tau)).abs();
    assert!(d.min(tau - d) < 0.01, "Mistral faces {dirc:.3}, not Kite (act {act:?})");
}

/// The CHAT menu's Operation outlasts the scene (issue #7's path): with
/// "Union Battle" in the save (operation 8), Orca's AI in the next field
/// starts with strategy 1, the `partyStrategy` the town's `ccThSpc` last
/// set (`ccAI::ccAI` reads the global before the field's `ccThSpc` runs).
#[test]
fn the_operation_holds_from_a_field_s_start() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 900, |s| in_town(s).is_some());
    invite(&mut s, ORCA);
    let Stage::Area(w) = &mut s.stage else { unreachable!() };
    if !w.in_town() {
        unreachable!()
    }
    w.world_mut().state_mut().save.set_u8(piney_battle::party::frame::SAVE_OPERATION, 8);
    let mut pad = Pad::default();
    for _ in 0..5 {
        pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        s.step(&pad);
        s.take_events();
    }
    to_the_field(&mut s, &iso);
    let Stage::Area(a) = &s.stage else { unreachable!() };
    if a.in_town() {
        unreachable!()
    }
    let c = a.world().combat();
    let orca = c.who(ORCA).expect("Orca in the field");
    let ai = &c.crew.ais[&orca];
    assert_eq!((ai.strategy, ai.strategy_cmd), (1, 1), "Orca's strategy as the field starts");
}

/// Issue #3 on every volume: a field with the event's party, then a Root
/// Town (`town 0`, as a Gate Out). Each scene's new `ccMenuCtrl` sets
/// every slot's `menuFace` from `memberID` (`ccCheckMenuFaceNameParty`,
/// called by the constructor: INF gcmn 0x0051c7fc, MUT 0x0053a944, OUT
/// 0x00535c8c, QUA 0x0042859c), so each member's face, which the Status
/// page draws, is there in the town as it was in the field.
#[test]
fn the_members_faces_come_back_on_every_volume() {
    for (disc, event) in [("infection", 25), ("mutation", 105), ("outbreak", 205), ("quarantine", 305)] {
        let Some((mut s, _)) = super::ride::in_field_on(disc, event) else { continue };
        let field = |s: &Session| match &s.stage {
            Stage::Area(a) => !a.in_town() && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 30),
            _ => false,
        };
        hold(&mut s, 128, 128, 2000, field);
        let faces = |s: &Session| {
            let Stage::Area(a) = &s.stage else { panic!("{disc}: not in The World: {}", Mode::title(s)) };
            let (party, tex) = (a.world().party(), a.ui().ctrl.face_tex);
            (party, (1..3).map(|slot| tex[slot]).collect::<Vec<_>>())
        };
        let (party, worn) = faces(&s);
        assert!(field(&s), "{disc}: never in the field");
        assert!(party[1] > 0, "{disc}: no member in the field's party: {party:?}");
        assert_eq!(worn, party[1..], "{disc}: the field's faces");
        back_to_town(&mut s);
        assert!(in_town(&s).is_some(), "{disc}: not back in a town: {}", Mode::title(&s));
        let (back, worn) = faces(&s);
        assert_eq!(back, party, "{disc}: the town's party");
        assert_eq!(worn, party[1..], "{disc}: the members' faces back in town");
    }
}
