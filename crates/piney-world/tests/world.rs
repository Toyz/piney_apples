//! The World on the disc: Mac Anu entered as a new game, Kite's arrival,
//! walking, the walls and the camera. Skipped without
//! `work/infection/infection.iso`. `tools/test_world_rs.py` checks the same
//! code against the game's own functions frame by frame.

use piney_world::camera::CamId;
use piney_world::world::Request as WReq;
use std::path::Path;
use std::sync::Arc;

use piney_battle::party::collide::Mover;
use piney_battle::world::CharHit;
use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_input::{Pad, Raw};
use piney_render::Cmd;
use piney_world::area::SceneTarget;
use piney_world::chara::motion::act;
use piney_world::hit::{FLOOR, HitModel, Hits, LAND_MASK, WALL};
use piney_world::{FADE_FRAMES, HOLD_FRAMES, Phase, Request, SaveState, World, ee};

const ISO: &str = "../../work/infection/infection.iso";

fn disc() -> Option<(Iso, Arc<Archive>)> {
    if !Path::new(ISO).exists() {
        eprintln!("skipped: no {ISO}");
        return None;
    }
    let mut iso = Iso::open(ISO).unwrap();
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    Some((iso, archive))
}

/// A new game's save: `SaveState::fresh`, then `ccSaveData::NewGame(0)`
/// with the disc's `charTbl`.
fn new_game(iso: &mut Iso) -> SaveState {
    let tables = piney_demo::newgame::NewGameTables::of(iso.volume().unwrap());
    let mut state = SaveState::fresh();
    piney_demo::newgame::new_game(&mut state.save, 0, &tables, piney_demo::newgame::SAVE_VA);
    state
}

/// Kite's record (the battle's character, as in every area).
fn kite(world: &World) -> piney_world::combat::spc::SpcRec {
    world.combat().member_rec(0).expect("Kite is built by the set-up")
}

fn kite_manual(world: &World) -> bool {
    kite(world).ai.is_some_and(|a| a.manual_sw)
}

fn step(world: &mut World, pad: &mut Pad, raw: Raw) -> piney_render::Frame {
    pad.read(&raw);
    world.step(pad)
}

#[test]
fn mac_anu_collision_mesh() {
    let Some((_, archive)) = disc() else { return };
    for stem in ["town01", "town01d"] {
        let f = piney_desktop::assets::SceneFile::read(&archive, stem).unwrap();
        let c = &f.ccs;
        let models = HitModel::read(piney_data::volume::Volume::Inf, &f).unwrap();
        assert_eq!(models.len(), 1, "{stem}");
        let polys = &models[0].polys;
        assert_eq!(polys.len(), 828);
        let floors = polys.iter().filter(|p| p.att & FLOOR != 0).count();
        let walls = polys.iter().filter(|p| p.att & WALL != 0).count();
        assert_eq!((floors, walls), (301, 527), "{stem}");
        assert_eq!(c.object_name(models[0].object), Some("HIT_sr1town1hit"));
        assert_eq!(c.object_name(models[0].parent), Some("MDL_floor_02"));
        // The gate plaza is at 600; a point off the mesh keeps its height.
        let mut hits = Hits::new(piney_data::volume::Volume::Inf, models);
        assert_eq!(ee::f(hits.land(piney_world::START_POS, LAND_MASK)), 600.0);
        let off = [ee::k(20000.0), ee::k(20000.0), ee::k(77.0), ee::ONE];
        assert_eq!(ee::f(hits.land(off, LAND_MASK)), 77.0);
    }
}

#[test]
fn arrival_then_walking() {
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    assert_eq!(world.frame_rate(), 2);
    let mut pad = Pad::default();
    // The fade out and the hold draw only the fader.
    for k in 0..FADE_FRAMES + HOLD_FRAMES {
        let f = step(&mut world, &mut pad, Raw::default());
        assert!(f.cmds.iter().all(|c| matches!(c, Cmd::Prim(_))), "frame {k}");
    }
    assert_eq!(world.phase(), Phase::Play(0));
    let reqs = world.take_requests();
    assert!(reqs.contains(&WReq::Game(Request::SoundFadeOut)) && reqs.contains(&WReq::SqLoad), "{reqs:?}");
    // The arrival: act 13, Kite faded in, then standing in town (act 2).
    // ccSetupGameCtrl's ccSPC::Reboot built Kite with the tasks, arriving
    // (act 13) at the start.
    let p = world.kite().pos();
    assert_eq!(
        (world.kite().built().map_or(0, |k| k.ch.spc_char.act_num), ee::f(p[1]), ee::f(p[2])),
        (act::ARRIVE, 5600.0, 600.0)
    );
    let mut arrived = None;
    for i in 0..120 {
        let f = step(&mut world, &mut pad, Raw::default());
        if i == 0 {
            let p = world.kite().pos();
            assert_eq!(
                (world.kite().built().map_or(0, |k| k.ch.spc_char.act_num), ee::f(p[1]), ee::f(p[2])),
                (act::ARRIVE, 5600.0, 600.0)
            );
        }
        if i > 2 {
            assert!(f.cmds.iter().any(|c| matches!(c, Cmd::Model(_))), "the town draws");
        }
        if arrived.is_none() && world.kite().built().map_or(0, |k| k.ch.spc_char.act_num) == act::IDLE {
            arrived = Some(i);
        }
    }
    // F0 sets up, F1 is the first act-13 frame; it ends on its 74th.
    assert_eq!(arrived, Some(74));
    assert!(world.take_requests().contains(&WReq::Game(Request::Transfer)));
    assert_eq!(ee::f(world.kite().built().map(|k| *k.spc).unwrap_or_default().transparency), 1.0);
    // The camera sits behind him: north of him, looking south.
    let cam = world.camera().list.cam(CamId::Field).pos;
    assert!(ee::f(cam[1]) > 6400.0 && ee::f(cam[2]) > 700.0, "{:?}", cam.map(ee::f));
    // Stick up: he runs south, down the stairs, the camera following.
    for _ in 0..70 {
        step(&mut world, &mut pad, Raw { ly: 0, ..Raw::default() });
        assert_eq!(world.kite().built().map_or(0, |k| k.ch.spc_char.act_num), act::RUN);
    }
    let p = world.kite().pos();
    let (y, z) = (ee::f(p[1]), ee::f(p[2]));
    assert!(y < 4000.0 && z < 350.0, "ran to ({y}, {z})");
    assert!(ee::f(world.camera().list.cam(CamId::Field).pos[1]) > y);
    // Let go: he stops at once and stands.
    step(&mut world, &mut pad, Raw::default());
    assert_eq!(
        (
            world.kite().built().map_or(0, |k| k.ch.spc_char.act_num),
            world.kite().built().is_some_and(|k| k.spc.move_flag)
        ),
        (act::IDLE, false)
    );
}

#[test]
fn walls_hold_him() {
    let Some((_, archive)) = disc() else { return };
    let f = piney_desktop::assets::SceneFile::read(&archive, "town01").unwrap();
    let mut hits =
        Hits::new(piney_data::volume::Volume::Inf, HitModel::read(piney_data::volume::Volume::Inf, &f).unwrap());
    // Running east from the gate plaza for long enough to cross the town:
    // the plaza's walls stop him well short.
    let mut pos = piney_world::START_POS;
    let mut body = CharHit { kind: 7, height: ee::k(95.0), ..CharHit::default() };
    for _ in 0..200 {
        let mut m = [ee::k(27.5), 0, 0, ee::ONE];
        let kite = Mover {
            who: 0,
            pos,
            width: ee::k(45.0),
            now_speed: ee::k(27.5),
            run: true,
            away: false,
            dead: 0,
            manual: false,
        };
        kite.check(&mut hits, piney_data::volume::Volume::Inf, &mut body, &mut m);
        pos[0] = ee::add(pos[0], m[0]);
        pos[1] = ee::add(pos[1], m[1]);
        pos[2] = hits.land(pos, LAND_MASK);
    }
    assert!(ee::f(pos[0]) < 1500.0, "walked through to {:?}", pos.map(ee::f));
}

#[test]
fn markers_and_event_commands() {
    use piney_event::host::PcCommand;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    // markerEvTbl[0] is DMY_gate, where the Chaos Gate stands.
    let (gate, _) = world.marker_bits(0).unwrap();
    assert_eq!(gate, town(&world).gate().pos);
    // Every Mac Anu event marker the table names.
    let found: Vec<i16> = (0..33).filter(|&n| world.marker_bits(n).is_some()).collect();
    assert!(found.len() > 10, "{found:?}");
    assert!(world.marker_bits(3).is_some(), "event 2 puts Orca at marker 3");
    // pc_turn and pc_put_marker on Kite, at once, once the set-up's
    // Reboot has built him (`GetSpc(0)` before it finds no one).
    assert!(!world.pc_command(PcCommand::Turn { pc: 0, dirc: -32768, chg: 0 }));
    let mut pad = Pad::default();
    // Registered (ccRegisterEventMng), then placed (ccEntryEventMng).
    world.set_spc_entries(&[[1, 2, 3, 5]]);
    world.set_event_entries(Vec::new(), vec![[1, 2, 3, 5]], Vec::new());
    for _ in 0..(FADE_FRAMES + HOLD_FRAMES + 1) {
        step(&mut world, &mut pad, Raw::default());
    }
    assert!(world.pc_command(PcCommand::Turn { pc: 0, dirc: -32768, chg: 0 }));
    assert_eq!(world.kite().dirc()[2], ee::deg2rad(-32768));
    assert!(world.pc_command(PcCommand::PutMarker { pc: 0, marker: 3 }));
    assert_eq!(world.kite().pos(), world.marker_bits(3).unwrap().0);

    // Event 2's `entry 1 2 3 5` (its phase 0 pass), registered, then
    // built and put by the town's set-up: Orca at marker 3, facing its
    // heading, on the party's command list.
    let (at, rot) = world.marker_bits(3).unwrap();
    let party = world.combat();
    let orca = party.member_rec(2).unwrap();
    assert_eq!((orca.listed, party.member_flags(2)), (true, 6));
    assert_eq!(orca.pos, at);
    assert_eq!(orca.dirc[2], ee::deg2rad(ee::rad2deg(rot)));
    assert_eq!(party.member_actor(2).unwrap().ch.anim_name(), Some(party.data.mt.clip(2, orca.act)));
    assert_eq!(world.char_pos(2, 2).unwrap(), at);
    // pc_face of type 1 names no one (1 << 1 is none of GetSpc's 4,
    // GetNpc's 0x18, GetEnemy's 0x60): nothing turns.
    assert!(!world.pc_command(PcCommand::Face { pc: 0, ty: 1, code: 2, chg: 0 }));
    // pc_put on Orca, then remove.
    assert!(world.pc_command(PcCommand::Put { pc: 2, x: 10, y: 0, z: -5 }));
    assert_eq!(world.combat().member_rec(2).unwrap().pos[0], ee::from_int(100));
    world.remove(1, 2);
    assert_eq!(world.combat().party_members().count(), 1);
    world.remove(2, 2);
    assert_eq!(world.combat().party_members().count(), 0);
}

/// Kite put in front of the Recorder's booth and turned to it (`pc_put`,
/// `pc_face`): the Recorder is the command target, and X opens its shop
/// with its greeting; Kite is held until the menu closes.
#[test]
fn talking_to_the_recorder() {
    use piney_event::host::PcCommand;
    use piney_input::Buttons;
    use piney_world::event::talk::{Shop, TalkRequest};
    use piney_world::world::CharId;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    let mut pad = Pad::default();
    for _ in 0..(FADE_FRAMES + HOLD_FRAMES + 100) {
        step(&mut world, &mut pad, Raw::default());
    }
    assert!(world.take_talk().is_empty());
    assert!(world.pc_command(PcCommand::Put { pc: 0, x: -70, y: 360, z: 30 }));
    // GetNpc finds only a PC or the Administrator (a base type bit 3 or
    // 4): pc_face cannot name the Recorder, so Kite is turned to it.
    assert!(!world.pc_command(PcCommand::Face { pc: 0, ty: 3, code: 4, chg: 0 }));
    let recorder = world.cast().npcs().and_then(|l| l.get(4)).map(|n| n.core().ch.pos).unwrap();
    let dirc = piney_world::event::dirc_to(world.kite().pos(), recorder);
    assert!(world.pc_command(PcCommand::Turn { pc: 0, dirc, chg: 0 }));
    for _ in 0..3 {
        step(&mut world, &mut pad, Raw::default());
    }
    assert_eq!(world.command_target_id(), Some(CharId::Npc(4)));
    // cmndSortRoot: the Recorder nearest, 150 away, straight ahead.
    let (who, dist, _) = world.command_sorted()[0];
    assert_eq!((who, ee::f(dist)), (CharId::Npc(4), 150.0));
    // The target cursor over it and the HUD's names.
    let (x, y, on) = world.tag_pos(CharId::Npc(4), 0.45f32.to_bits(), 0).unwrap();
    eprintln!("recorder tag {x} {y} {on}; kite {:?}", world.tag_pos(CharId::Member(0), 0.45f32.to_bits(), 0));
    assert_eq!(on, 1);
    assert!((0..512).contains(&x) && (0..448).contains(&y));
    assert_eq!(world.char_info(CharId::Npc(4)).unwrap().name, b"Recorder");
    let kite = world.char_info(CharId::Member(0)).unwrap();
    assert_eq!((kite.name.as_slice(), kite.flags), (&b"Kite"[..], 7));
    step(&mut world, &mut pad, Raw { buttons: Buttons::CROSS, ..Raw::default() });
    assert_eq!(world.take_talk(), [TalkRequest::Shop { npc: 4, shop: Shop::Recorder, msg: 0x0063_1a50, line: 0 }]);
    assert!(world.kite().built().is_some_and(|k| k.ch.spc_char.flags & piney_battle::chara::spc_flag::PAUSE != 0));
    world.close_menu();
    assert!(!world.kite().built().is_some_and(|k| k.ch.spc_char.flags & piney_battle::chara::spc_flag::PAUSE != 0));
    // Asleep (a menu's ccSleepAllThread), the stick moves nobody.
    world.set_asleep(true);
    let at = world.kite().pos();
    for _ in 0..10 {
        step(&mut world, &mut pad, Raw { ly: 0, ..Raw::default() });
    }
    assert_eq!(world.kite().pos(), at);
    world.set_asleep(false);
    for _ in 0..10 {
        step(&mut world, &mut pad, Raw { ly: 0, ..Raw::default() });
    }
    assert_ne!(world.kite().pos(), at);
}

/// The entry control's set-up: an event's town PC and the Administrator
/// first (each at its marker), the five merchants, then the walking PCs
/// `ccRegisterRandomNpc` chose with Kite and the three entries counted (12,
/// `ccRegisterEventMng`'s count handed in as the town's set-up does):
/// `entry 4 40` makes nothing but counts all the same. Bodies go on the
/// character list in that order, Kite's after them once he has arrived.
#[test]
fn the_entry_controls_set_up() {
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    assert!(world.event_entry([3, 40, 3, 0]));
    assert!(world.event_entry([4, 29, 5, 0]));
    assert!(!world.event_entry([4, 40, 5, 0]), "ccSetMerchant makes only 29 and 158");
    // ccRegisterEventMng(0) as the set-up's pass runs it, registNpcNum 3.
    let none = [[-1i16, -1, -1, 0]; 16];
    world.set_registry_entries((none, none), &mut 3);
    assert!(town(&world).npcs().merchants().next().is_none() && town(&world).npcs().walkers().next().is_none());
    let mut pad = Pad::default();
    for _ in 0..(FADE_FRAMES + HOLD_FRAMES + 1) {
        step(&mut world, &mut pad, Raw::default());
    }
    let (at, rot) = world.marker_dummy(3).unwrap();
    let ids: Vec<i32> = town(&world).npcs().merchants().map(|m| m.core.code()).collect();
    assert_eq!(ids, [29, 0, 1, 2, 3, 4]);
    assert_eq!(
        (
            town(&world).npcs().merchants().next().unwrap().core.ch.pos,
            town(&world).npcs().merchants().next().unwrap().core.ch.dirc
        ),
        world.marker_dummy(5).unwrap()
    );
    assert_eq!(town(&world).npcs().walkers().count(), 13);
    assert_eq!(
        (
            town(&world).npcs().walkers().next().unwrap().core.row.row,
            town(&world).npcs().walkers().next().unwrap().core.ch.pos,
            town(&world).npcs().walkers().next().unwrap().core.ch.dirc
        ),
        (40, at, rot)
    );
    let kinds: Vec<u32> = world.area().core().hits.chars.iter().map(|b| b.kind).collect();
    assert_eq!(kinds, [2; 19]);
    for _ in 0..100 {
        step(&mut world, &mut pad, Raw::default());
    }
    assert_eq!(world.area().core().hits.chars.last().map(|b| b.kind), Some(7));
}

/// Event 2 ("MG0020 TEACH_T") as it drives the characters through the
/// World: the phase 0 pass (`entry 2 2 3 5`, `pc_mode -3 6`), the town's
/// set-up (Kite out of sight under manual control, Orca standing at marker
/// 3), then the play pass (`menu_ban`, Orca facing Kite, `pc_act 0 3`, Kite
/// turning to Orca at 64, Orca joining). `tools/test_evchar_rs.py` checks
/// the same code frame by frame against the game.
#[test]
fn event_two_characters() {
    use piney_event::host::PcCommand;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    let mut pad = Pad::default();
    // Registered (ccRegisterEventMng), then placed (ccEntryEventMng).
    world.set_spc_entries(&[[2, 2, 3, 5]]);
    world.set_event_entries(Vec::new(), vec![[2, 2, 3, 5]], Vec::new());
    assert!(world.pc_command(PcCommand::Mode { pc: -3, param: 6 }));
    let r = world.spcs().registry;
    assert_eq!((r[0].id, r[0].boot_param, r[1].id, r[1].boot_param), (0, 6, 2, 5));
    assert_eq!(world.party(), [0, -1, -1]);
    for _ in 0..(FADE_FRAMES + HOLD_FRAMES + 1) {
        step(&mut world, &mut pad, Raw::default());
    }
    // The town's set-up: Kite out of sight (act 14, cloak 0) under manual
    // control and off the command list; Orca standing at marker 3 facing
    // its heading, manual, listed, his body on the character list.
    let p = kite(&world);
    assert_eq!((p.act, p.cloak, kite_manual(&world), p.listed), (act::HIDDEN, 0, true, false));
    let (at, rot) = world.marker_bits(3).unwrap();
    let orca = world.combat().member_rec(2).unwrap();
    let ai = orca.ai.as_ref().unwrap();
    assert_eq!((orca.act, ai.manual_sw, orca.listed), (2, true, true));
    assert_eq!(orca.pos, at);
    assert_eq!(ai.g_deg, ee::rad2deg(rot) as u16);
    assert!(orca.hit.sw);
    // The play pass.
    world.menu_ban_party(true);
    let orca = world.combat().member_rec(2).unwrap();
    assert!(!orca.listed && !orca.trans_dist);
    assert!(world.pc_command(PcCommand::Face { pc: 2, ty: 2, code: 0, chg: 0 }));
    for _ in 0..80 {
        step(&mut world, &mut pad, Raw::default());
        assert!(!world.kite().built().is_some_and(|k| k.actor.is_some_and(|a| a.drawn)));
    }
    assert!(world.pc_command(PcCommand::Act { pc: 0, act: 3 }));
    for _ in 0..80 {
        step(&mut world, &mut pad, Raw::default());
    }
    let p = kite(&world);
    assert_eq!((p.act, p.cloak, kite_manual(&world)), (act::IDLE, ee::ONE, true));
    assert!(world.kite().built().is_some_and(|k| k.actor.is_some_and(|a| a.drawn)) && p.hit.sw);
    // Turning to Orca a quarter of the way a frame.
    let before = p.dirc[2];
    assert!(world.pc_command(PcCommand::Face { pc: 0, ty: 2, code: 2, chg: 64 }));
    let want = piney_world::event::dirc_to(world.kite().pos(), world.combat().member_rec(2).unwrap().pos) as u16;
    assert_eq!(kite(&world).ai.unwrap().g_deg, want);
    for _ in 0..60 {
        step(&mut world, &mut pad, Raw::default());
    }
    let turned = world.kite().dirc()[2];
    assert_ne!(turned, before);
    // It stops 8 short: once ccSetDirc's step is 1, RAD2DEG(DEG2RAD(s + 1))
    // truncates back to s (the game does the same, checked in eemu).
    assert_eq!(ee::rad2deg(turned), want as i16 + 8);
    assert!(kite(&world).ai.unwrap().remote_flag);
    // The pad does nothing under manual control.
    let pos = world.kite().pos();
    let raw = Raw { ly: 0, ..Raw::default() };
    for _ in 0..10 {
        step(&mut world, &mut pad, raw);
    }
    assert_eq!(world.kite().pos(), pos);
    // Orca joins (the menu's ccParty::AddMember).
    assert_eq!(world.party_add(2), 1);
    assert_eq!(world.party(), [0, 2, -1]);
    assert_eq!(world.combat().member_rec(2).unwrap().party_flag, 1);
    // The second menu_ban, now with Orca in slot 1.
    world.menu_ban_party(true);
    // The end: both turned at once.
    assert!(world.pc_command(PcCommand::Turn { pc: 0, dirc: -32768, chg: 0 }));
    assert!(world.pc_command(PcCommand::Turn { pc: 2, dirc: 28672, chg: 0 }));
    assert_eq!(world.kite().dirc()[2], ee::deg2rad(-32768));
    assert_eq!(world.combat().member_rec(2).unwrap().dirc[2], ee::deg2rad(28672));
    // menu_clear hands Kite back to the pad; Orca stays as menu_ban found
    // him (manual).
    world.menu_ban_party(false);
    let orca = world.combat().member_rec(2).unwrap();
    assert!(!kite_manual(&world) && orca.ai.as_ref().is_some_and(|a| a.manual_sw));
    assert!(world.kite().built().is_some_and(|k| k.listed) && orca.listed);
}

/// A registered character's menu (Talk / Trade / Gift) in a town: the
/// menu's `EntryAffect(14)` on Orca reaches his `ccFellow::Influence`,
/// whose `ccAI::Greeting` sets his talkFlag and his gDeg toward Kite
/// (`RAD2DEG(atan2f(d.x, -d.y))`), so his AI stands facing Kite; the
/// menu's close (0) clears the flag.
#[test]
fn a_member_spoken_to_stands_facing_kite() {
    use piney_world::world::CharId;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    let mut pad = Pad::default();
    // Registered (ccRegisterEventMng), then placed (ccEntryEventMng).
    world.set_spc_entries(&[[2, 2, 3, 5]]);
    world.set_event_entries(Vec::new(), vec![[2, 2, 3, 5]], Vec::new());
    // The town's set-up, then a few frames of his Main (posP, which
    // Greeting measures from, is his place in Kite's frame as the last
    // Main left it).
    for _ in 0..(FADE_FRAMES + HOLD_FRAMES + 10) {
        step(&mut world, &mut pad, Raw::default());
    }
    let talking = |w: &World| w.combat().member_rec(2).unwrap().ai.unwrap().talk_flag;
    assert!(!talking(&world));
    world.affect(CharId::Member(2), 14, [0; 2]);
    step(&mut world, &mut pad, Raw::default());
    let orca = world.combat().member_rec(2).unwrap();
    assert!(talking(&world));
    let want = piney_world::event::dirc_to(orca.pos, world.kite().pos()) as u16;
    assert_eq!(orca.ai.unwrap().g_deg, want);
    let pos = orca.pos;
    for _ in 0..30 {
        step(&mut world, &mut pad, Raw::default());
    }
    assert!(talking(&world));
    assert_eq!(world.combat().member_rec(2).unwrap().pos, pos);
    world.affect(CharId::Member(2), 0, [0; 2]);
    step(&mut world, &mut pad, Raw::default());
    assert!(!talking(&world));
}

/// A member called by his address comes in at the Chaos Gate with a called
/// one's AI (`inviteSpc`: `inviteFlag`, no arrival line): he walks up to
/// Kite and greets him there, once.
#[test]
fn a_member_called_walks_up_and_greets_kite() {
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    let mut pad = Pad::default();
    for _ in 0..(FADE_FRAMES + HOLD_FRAMES + 10) {
        step(&mut world, &mut pad, Raw::default());
    }
    assert_eq!(world.party_add(2), 1);
    let ai = |w: &World| w.combat().member_rec(2).unwrap().ai.unwrap();
    assert!(ai(&world).invite_flag);
    assert_eq!(ai(&world).arrival_chat_cnt, -1);
    let apart = |w: &World| {
        let (o, k) = (w.combat().member_rec(2).unwrap().pos, w.kite().pos());
        let d = |i: usize| f32::from_bits(o[i]) - f32::from_bits(k[i]);
        d(0).hypot(d(1))
    };
    let start = apart(&world);
    let greeted = (0..2000).find(|_| {
        step(&mut world, &mut pad, Raw::default());
        !ai(&world).invite_flag
    });
    eprintln!("greeted after {greeted:?} frames, {start} apart at first, {} then", apart(&world));
    assert!(greeted.is_some_and(|f| f > 60), "{greeted:?}");
    assert!(apart(&world) < 300.0 && start > 300.0);
}

/// A timed buff Kite brought from a field times out in a town: his
/// stand-in's `CalcReal(dead)` each frame (`ccPlayer::Main`, gcmn
/// 0x005983c8) counts `ccSpcParam.time` down, the buff's `temp` cleared at
/// 0, and the record goes back into the save.
#[test]
fn kites_buff_times_out_in_town() {
    use piney_battle::param::SpcParam;
    let Some((mut iso, archive)) = disc() else { return };
    let mut save = new_game(&mut iso);
    let mut p = SpcParam::from_save(&save.save, 0);
    (p.temp[0], p.time[0]) = (10, 60);
    p.store(&mut save.save, 0);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    let mut pad = Pad::default();
    let buff = |w: &World| {
        let p = SpcParam::from_save(&w.state().save, 0);
        (p.temp[0], p.time[0])
    };
    // The town's tasks start after the fade.
    let mut frames = 0;
    while buff(&world).1 == 60 {
        step(&mut world, &mut pad, Raw::default());
        frames += 1;
        assert!(frames < 400, "the timer never ran");
    }
    let (temp, time) = buff(&world);
    assert_eq!((temp, time), (10, 59));
    for _ in 0..time {
        step(&mut world, &mut pad, Raw::default());
    }
    assert_eq!(buff(&world), (0, 0));
}

/// Kite's first normal attack and his run played one frame a step through
/// `Play::forward_notes`: the notes `NoteProcess` hands on, as the game's
/// own `_AnimateForward` / `NoteProcess` give them (`tools/test_anim.py`
/// checks the model against them).
#[test]
fn kites_notes() {
    let Some((_, archive)) = disc() else { return };
    let file = piney_desktop::assets::SceneFile::read(&archive, "ctu1body").unwrap();
    let run = |name: &str, steps: u32| {
        let mut play = piney_world::chara::pose::Play::new(&file, name).unwrap();
        let mut out = Vec::new();
        for i in 1..=steps {
            let (ended, notes) = play.forward_notes(&file);
            if !notes.is_empty() || ended {
                out.push((i, play.time >> 8, ended, notes));
            }
            if ended {
                break;
            }
        }
        out
    };
    // The hit (0x8005) lands on frame 5, handed on before the swing's sound
    // that precedes it in the file.
    assert_eq!(
        run("ANM_ctu1atc0", 40),
        vec![
            (1, 1, false, vec![(2, 0)]),
            (5, 5, false, vec![(0x8005, 1), (2, 2)]),
            (7, 7, false, vec![(2, 7)]),
            (20, 20, true, vec![]),
        ]
    );
    // The run loops over frames 1..20: footsteps on 7 and 17 every pass.
    assert_eq!(
        run("ANM_ctu1run0", 40),
        vec![
            (7, 7, false, vec![(2, 0)]),
            (17, 17, false, vec![(2, 0)]),
            (27, 7, false, vec![(2, 0)]),
            (37, 17, false, vec![(2, 0)]),
        ]
    );
}

/// `pc_walk_pos` on Kite in Mac Anu (events 21 and 30 walk their
/// characters in a town): his AI under manual control walks him by
/// `MoveP2P` to the goal, stops within 50 of it and ends the command.
#[test]
fn kite_walks_to_an_event_goal() {
    use piney_event::host::PcCommand;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let mut world = World::log_in(&mut iso, archive, save).unwrap();
    let mut pad = Pad::default();
    for _ in 0..200 {
        step(&mut world, &mut pad, Raw::default());
    }
    let start = world.kite().pos();
    let tenth = |v: u32| (ee::f(v) / 10.0).round() as i16;
    let (x, y, z) = (tenth(start[0]), tenth(start[1]) - 30, tenth(start[2]));
    assert!(world.pc_command(PcCommand::WalkPos { pc: 0, x, y, z, run: false }));
    let goal = [f32::from(x) * 10.0, f32::from(y) * 10.0];
    let dist = |w: &World| {
        let p = w.kite().pos();
        ((ee::f(p[0]) - goal[0]).powi(2) + (ee::f(p[1]) - goal[1]).powi(2)).sqrt()
    };
    let before = dist(&world);
    let mut arrived = None;
    for f in 0..300 {
        step(&mut world, &mut pad, Raw::default());
        let ai = kite(&world).ai.unwrap();
        if ai.remote_cmd == 0 {
            arrived = Some(f);
            break;
        }
    }
    let f = arrived.expect("the walk never ended");
    assert!(before > 250.0, "{before}");
    // MoveP2P measures the ground distance less the body's radius, which
    // running widens (45 standing, 72.5 on the run): he stops once that is
    // under 50, about 107 short of the goal here.
    let after = dist(&world);
    assert!(after < 125.0 && before - after > 150.0, "{after} from the goal after {f} frames");
    assert!(kite(&world).ai.unwrap().remote_flag);
    assert!(!world.kite().built().is_some_and(|k| k.spc.move_flag));
}

/// Mac Anu after the arrival with the save's Controller setting (`camType`)
/// `cam`, then `raw` held for 20 frames: the town camera's turn (`deg[0]`),
/// tilt (`deg[1]`) and distance before and after.
fn camera_under(iso: &mut Iso, archive: &Arc<Archive>, cam: u8, raw: Raw) -> ([i16; 2], f32, [i16; 2], f32) {
    let mut save = new_game(iso);
    save.save.set_u8(piney_data::save::offset::CAM_TYPE, cam);
    let mut world = World::log_in(iso, archive.clone(), save).unwrap();
    assert_eq!(world.camera().scheme, piney_world::camera::Scheme::new(i32::from(cam)));
    let mut pad = Pad::default();
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    for _ in 0..FADE_FRAMES + HOLD_FRAMES + 150 {
        step(&mut world, &mut pad, still);
    }
    let t = world.camera().list.cam(CamId::Field);
    let before = (t.deg, ee::f(t.dist));
    for _ in 0..20 {
        step(&mut world, &mut pad, Raw { analog: true, ..raw });
    }
    let t = world.camera().list.cam(CamId::Field);
    (before.0, before.1, t.deg, ee::f(t.dist))
}

/// The Controller setting drives the camera as `setCameraCtrlType` sets
/// it up (0 A-1, 1 A-2, 2 B-1, 3 B-2):
/// - R1: A turns the camera (A-2 the other way from A-1) and keeps its
///   distance; B zooms in and does not turn.
/// - The right stick pushed up: A zooms; B tilts.
#[test]
fn the_controller_scheme_drives_the_camera() {
    let Some((mut iso, archive)) = disc() else { return };
    let r1 = Raw { lx: 128, ly: 128, rx: 128, ry: 128, buttons: piney_input::Buttons::R1, ..Raw::default() };
    let up = Raw { lx: 128, ly: 128, rx: 128, ry: 0, ..Raw::default() };
    let turn = |(b, _, a, _): ([i16; 2], f32, [i16; 2], f32)| a[0].wrapping_sub(b[0]);
    let zoom = |(_, b, _, a): ([i16; 2], f32, [i16; 2], f32)| a - b;
    let tilt = |(b, _, a, _): ([i16; 2], f32, [i16; 2], f32)| a[1].wrapping_sub(b[1]);

    let a1 = camera_under(&mut iso, &archive, 0, r1);
    let a2 = camera_under(&mut iso, &archive, 1, r1);
    let b1 = camera_under(&mut iso, &archive, 2, r1);
    assert!(turn(a1) != 0 && zoom(a1) == 0.0, "A-1, R1 turns: {a1:?}");
    assert!(turn(a2).signum() == -turn(a1).signum(), "A-2 turns the other way: {a1:?} {a2:?}");
    assert!(turn(b1) == 0 && zoom(b1) < 0.0, "B-1, R1 zooms in: {b1:?}");

    let a1 = camera_under(&mut iso, &archive, 0, up);
    let b1 = camera_under(&mut iso, &archive, 2, up);
    assert!(zoom(a1) != 0.0 && tilt(a1) == 0, "A-1, the stick up zooms: {a1:?}");
    assert!(tilt(b1) != 0, "B-1, the stick up tilts: {b1:?}");
}

/// The town's cast (tests read a cast's type through `<dyn Cast>::get`).
fn town(w: &piney_world::world::World) -> &piney_world::town::cast::TownCast {
    w.cast().get().expect("a town's cast")
}

/// `eventMng` is made at boot and `ccEvent::Init` at each set-up ends only
/// the camera's task: the event camera's control and `normalCamID` come
/// through a change of scene in the carry, and so do camera.cpp's `tcam`
/// and `memDircZ` for `cameraInit` to keep what it keeps.
#[test]
fn the_event_camera_and_tcam_outlive_the_scene() {
    use piney_world::camera::evcam::Task;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let world = World::log_in(&mut iso, archive.clone(), save).unwrap();
    let mut carry = world.leave();
    carry.event_cam.ctrl.vp_ctrl = 5;
    carry.event_cam.normal_cam_id = CamId::Event;
    carry.event_cam.task = Task::Started;
    carry.camera.mem_dirc_z = 0x1234;
    carry.camera.tcam.reset_dirc = 0x4000_0000;
    let world = World::enter(&mut iso, archive, carry, piney_world::Arrival::default()).map_err(|(e, _)| e).unwrap();
    let ev = world.event_cam();
    assert_eq!((ev.ctrl.vp_ctrl, ev.normal_cam_id, ev.task), (5, CamId::Event, Task::None));
    let carry = world.leave();
    assert_eq!((carry.event_cam.ctrl.vp_ctrl, carry.camera.mem_dirc_z), (5, 0x1234));
    assert_eq!(carry.camera.tcam.reset_dirc, 0x4000_0000);
}

/// `WORLD_MAN::EntryGimmick` in a dungeon (INF main 0x001a1f74-
/// 0x001a2094) draws from the one `fieldrand`: `SetItemBox` (gcmn
/// 0x005bec6c) and `EntryBreakObjectMain` (0x005bfe50) call the global
/// `fieldrand__FUi`, so the entry control's first slice, which runs alone
/// on [`Phase::Play`] 0, moves the stream the room's next frames go on
/// from. The port had drawn them on a copy it threw away.
#[test]
fn a_dungeons_gimmicks_draw_from_fieldrand() {
    use piney_world::area::{Scene, WorldMan};
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let world = World::log_in(&mut iso, archive.clone(), save).unwrap();
    let mut carry = world.leave();
    let seed = 0x1234_5677;
    carry.world_man = WorldMan {
        dungeon_seed: [seed, seed ^ 0x55, seed ^ 0xaa],
        field_type: 2,
        level_max: 3,
        room_max: 7,
        hack: 2,
        ..WorldMan::default()
    };
    let mut scene = Scene::init(piney_data::volume::Volume::Inf);
    (scene.area, scene.field, scene.dungeon, scene.floor, scene.block) = (2, 0, 0, 0, 0);
    carry.scene = scene;
    let mut world =
        World::enter(&mut iso, archive, carry, piney_world::Arrival::default()).map_err(|(e, _)| e).unwrap();
    let mut pad = Pad::default();
    while world.phase() != Phase::Play(0) {
        step(&mut world, &mut pad, Raw::default());
    }
    let before = world.state().main.field_rand;
    step(&mut world, &mut pad, Raw::default());
    let after = world.state().main.field_rand;
    assert!(after.count > before.count, "the gimmicks drew nothing from fieldrand ({before:?})");
}

/// `WORLD::Init` calls `DrawSteam(0)` for a type 0 field (gcmn
/// 0x005a6868-0x005a6884: asleep 0, `step` 0.5, `num` 0), and only a new
/// `WORLD` runs `Init`: `GO(1)` goes on with the one `Quit` kept without it
/// (INF main 0x001a0700), so the steam's counters, the function's statics,
/// go on from where they stood. The port had reset them at every set-up.
#[test]
fn a_kept_fields_steam_goes_on() {
    use piney_desktop::SteamStatics;
    use piney_world::area::{Scene, WorldMan};
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let world = World::log_in(&mut iso, archive.clone(), save).unwrap();
    let mut carry = world.leave();
    carry.world_man =
        WorldMan { field_seed: 0x1234_5677, field_type: 0, ground: 1, object: 1, hack: 2, ..WorldMan::default() };
    let mut scene = Scene::init(piney_data::volume::Volume::Inf);
    (scene.area, scene.field) = (1, 0);
    carry.scene = scene;
    let steam = SteamStatics { life: 20, sleep: 7, step: 0, num: 3 };
    carry.state.main.ambient.steam = steam;
    let enter = |iso: &mut Iso, carry| {
        World::enter(iso, archive.clone(), carry, piney_world::Arrival::default()).map_err(|(e, _)| e).unwrap()
    };
    let world = enter(&mut iso, carry);
    let made = SteamStatics { sleep: 0, step: 0x3f00_0000, num: 0, ..steam };
    assert_eq!(world.state().main.ambient.steam, made, "a new WORLD's Init");
    let mut carry = world.leave();
    assert!(carry.maps.field.is_some(), "Quit keeps the WORLD for a field");
    carry.state.main.ambient.steam = steam;
    let world = enter(&mut iso, carry);
    assert_eq!(world.state().main.ambient.steam, steam, "the kept WORLD has no Init");
}

/// `ccThSpc`'s globals are main's (`partyStrategy` 0x00378ce0, `spcOpnCnt`
/// 0x003782c0, `spcCheckInBattleOld` 0x00378cfc, `spcBattleCondition`
/// 0x00378d00) and outlive the scene: Kite's AI, made at the set-up before
/// `ccThSpc` first runs, takes the strategy the scene before left
/// (`ccAI::ccAI`), and the frames write them where the carry holds them.
#[test]
fn the_spc_globals_outlive_the_scene() {
    use piney_battle::party::frame::SpcThread;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let world = World::log_in(&mut iso, archive.clone(), save).unwrap();
    let mut carry = world.leave();
    carry.spc = SpcThread { in_battle_old: 0, opn_cnt: 7, battle_condition: 5, party_strategy: 2 };
    let mut world =
        World::enter(&mut iso, archive, carry, piney_world::Arrival::default()).map_err(|(e, _)| e).unwrap();
    let mut pad = Pad::default();
    let kite = loop {
        if let Some(k) = world.combat().kite {
            break k;
        }
        step(&mut world, &mut pad, Raw::default());
    };
    assert_eq!(world.combat().crew.ais[&kite].strategy, 2, "the scene before's partyStrategy");
    for _ in 0..30 {
        step(&mut world, &mut pad, Raw::default());
    }
    // In the Root Town ccSpcShoutOperationName puts spcOpnCnt back to 60,
    // and ccSpcSetOperation takes the save's operation.
    let carry = world.leave();
    assert_eq!((carry.spc.opn_cnt, carry.spc.party_strategy, carry.spc.battle_condition), (60, 0, 0));
}

/// `ccRestoreSpcCondition` (gcmn 0x0056cfc0) copies the character's row of
/// `storeCondition[18]` (gcmn bss 0x0072fb00) whatever it holds once its
/// test passes (0x0056cfc0-0x0056d004: not in a town, not after log in, not
/// field 13 under `eventStatus[39]`): a row never stored is the bss's
/// zeros, so the party character it is restored into stands as a ghost
/// with no HP. The port had kept a row unstored as None and restored
/// nothing.
#[test]
fn a_row_never_stored_restores_its_zeros() {
    use piney_world::area::{Scene, WorldMan};
    use piney_world::chara::party::StoredCondition;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let world = World::log_in(&mut iso, archive.clone(), save).unwrap();
    let mut carry = world.leave();
    carry.gcmn.spcs.store[0] = StoredCondition::ZERO;
    carry.world_man =
        WorldMan { field_seed: 0x1234_5677, field_type: 2, ground: 1, object: 1, hack: 2, ..WorldMan::default() };
    let mut scene = Scene::init(piney_data::volume::Volume::Inf);
    (scene.area, scene.area_prev, scene.field) = (1, 0, 0);
    carry.scene = scene;
    let mut world =
        World::enter(&mut iso, archive, carry, piney_world::Arrival::default()).map_err(|(e, _)| e).unwrap();
    let mut pad = Pad::default();
    let k = loop {
        if let Some(k) = world.combat().kite {
            break k;
        }
        step(&mut world, &mut pad, Raw::default());
    };
    let ch = &world.combat().scene.chars[k];
    assert_eq!((ch.hp, ch.max_hp, ch.sp), (0, 0, 0));
    assert_ne!(ch.spc_char.flags & piney_battle::chara::spc_flag::GHOST, 0, "a ghost");
}

/// What outlives a scene is plain owned data in the carry: a carry left at
/// a scene change, its `Quit` keeping the field's `WORLD` or the dungeons,
/// cloned, plays on the same from the clone as from itself, frame for
/// frame and to the carry each leaves.
#[test]
fn a_cloned_carry_plays_on_the_same() {
    use piney_data::area::{AreaTables, sim_generate_code};
    use piney_data::store::Table;
    use piney_world::area::{Scene, WorldMan};
    use piney_world::carry::Carry;
    let Some((mut iso, archive)) = disc() else { return };
    let save = new_game(&mut iso);
    let base = World::log_in(&mut iso, archive.clone(), save).unwrap().leave();
    // The first random area of Delta's words (no story area).
    let t = AreaTables::of(piney_data::volume::Volume::Inf);
    let ids = |slot: usize| t.words.iter().filter(|w| w.slot == slot).map(|w| w.id).collect::<Vec<_>>();
    let (a, b, c) = (ids(0), ids(1), ids(2));
    let (a, b) = (&a, &b);
    let words = c
        .iter()
        .flat_map(|&z| b.iter().flat_map(move |&y| a.iter().map(move |&x| [x, y, z])))
        .find(|&[x, y, z]| sim_generate_code(t, x, y, z, 0, false).is_some_and(|code| code.event == 0))
        .expect("a random area");
    let mut play = |carry: Carry, frames: usize| {
        let mut world = World::enter(&mut iso, archive.clone(), carry, piney_world::Arrival::default())
            .map_err(|(e, _)| e)
            .unwrap();
        let mut pad = Pad::default();
        let mut drawn = Vec::new();
        while world.phase() != Phase::Play(0) {
            drawn.push(step(&mut world, &mut pad, Raw::default()));
        }
        // Run ahead and turn, so the party, the camera and the area move.
        for i in 0..frames {
            let raw =
                Raw { ly: if i % 40 < 30 { 0 } else { 128 }, lx: if i % 50 < 10 { 0 } else { 128 }, ..Raw::default() };
            drawn.push(step(&mut world, &mut pad, raw));
        }
        (drawn, world.leave())
    };
    for (name, area) in [("field", 1), ("dungeon", 2)] {
        let mut carry = base.clone();
        let (wm, _) = WorldMan::set_generate_code(t, words, carry.scene.server, &carry.state.save).expect("the words");
        carry.world_man = wm;
        let mut scene: Scene = carry.scene;
        scene.change_scene(SceneTarget::field(scene.town, 0), &mut carry.state.save);
        scene.change_area(area, 0, &mut carry.state.save);
        carry.scene = scene;
        let (_, left) = play(carry, 60);
        let kept = if area == 1 { left.maps.field.is_some() } else { left.maps.dungeons[0].is_some() };
        assert!(kept, "{name}: Quit keeps the area");
        let twin = left.clone();
        let (frames, carry) = play(left, 90);
        let (twin_frames, twin_carry) = play(twin, 90);
        assert_eq!(frames.len(), twin_frames.len(), "{name}");
        for (i, (a, b)) in frames.iter().zip(&twin_frames).enumerate() {
            assert!(a == b, "{name}: frame {i} differs");
        }
        assert!(carry.state == twin_carry.state, "{name}: the state left differs");
        assert_eq!((carry.scene, carry.world_man, carry.spc), (twin_carry.scene, twin_carry.world_man, twin_carry.spc));
    }
}
