//! Area 15's story map through the runtime (`piney_world::story_map::holy_ground`):
//! arriving from the Chaos Gate's words and from a start in the field, the
//! church's door in and out, each a change of scene the session makes.

use std::path::{Path, PathBuf};

use piney_data::iso::Iso;
use piney_input::{Buttons, Raw};
use piney_world::area::SceneTarget;

use super::{KindOf, volume_of};
use crate::session::*;

pub(super) fn disc() -> Option<(PathBuf, Arc<Archive>)> {
    let iso = crate::check_image("infection");
    if !iso.exists() {
        eprintln!("infection.iso not present; skipped");
        return None;
    }
    let mut disc = Iso::open(&iso).unwrap();
    let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    Some((iso, archive))
}

/// A new game's save in `scene`, without the event task, as `--mode`
/// starts it.
pub(super) fn start(iso: &Path, archive: &Arc<Archive>, field: Option<i32>) -> Session {
    let mut d = Iso::open(iso).unwrap();
    let mut state = crate::mode::world::new_game_state(&mut d).unwrap();
    let mut scene = piney_world::area::Scene::first_log_in(volume_of(iso), &mut state.save);
    let mut wm = None;
    if let Some(n) = field {
        wm = Some(crate::mode::area::story_world_man(&mut d, n, false).unwrap());
        scene.change_scene(SceneTarget::field(scene.town, n), &mut state.save);
    }
    Session::in_world(iso.to_path_buf(), archive.clone(), None, state, None, scene, wm).unwrap()
}

/// The area mode's world once its fade in has begun.
pub(super) fn playing(s: &Session) -> Option<&piney_world::world::World> {
    match &s.stage {
        Stage::Area(a) if !a.in_town() && matches!(a.world().phase(), piney_world::Phase::Play(f) if f >= 2) => {
            Some(a.world())
        }
        _ => None,
    }
}

/// A new area mode's world set up, before its tasks' first frame (the
/// scene before plays on under its fade out, the change already made).
fn arrived(s: &Session) -> Option<&piney_world::world::World> {
    match &s.stage {
        Stage::Area(a) if !a.in_town() && matches!(a.world().phase(), piney_world::Phase::Play(0)) => Some(a.world()),
        _ => None,
    }
}

/// Frames with the left stick at (lx, ly) until `done`; the sequence
/// banks the frames asked for.
pub(super) fn hold(
    s: &mut Session,
    lx: u8,
    ly: u8,
    max: u32,
    done: impl Fn(&Session) -> bool,
) -> Vec<piney_sound::SqContext> {
    let mut pad = Pad::default();
    let mut banks = Vec::new();
    for _ in 0..max {
        if done(s) {
            return banks;
        }
        pad.read(&Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() });
        s.step(&pad);
        for e in s.take_events() {
            if let Event::SqLoad(c) = e {
                banks.push(c);
            }
        }
    }
    panic!("not reached in {max} frames: {}", Mode::title(s));
}

/// `n` frames with the left stick at (lx, ly): the last one's picture.
pub(super) fn hold_frame(s: &mut Session, lx: u8, ly: u8, n: u32) -> Frame {
    let mut pad = Pad::default();
    let mut last = Frame::new();
    for _ in 0..n {
        pad.read(&Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() });
        last = s.step(&pad);
        s.take_events();
    }
    last
}

/// Whether Kite stands within a unit of (x, y, z).
fn at(w: &piney_world::world::World, want: [f32; 3]) -> bool {
    let p = w.kite().pos().map(f32::from_bits);
    (0..3).all(|k| (p[k] - want[k]).abs() < 1.0)
}

/// `n` frames with the pad at rest.
pub(super) fn wait(s: &mut Session, n: u32) {
    let mut pad = Pad::default();
    for _ in 0..n {
        pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        s.step(&pad);
        s.take_events();
    }
}

/// `--mode field:15`: the holy ground at DMY_marker01; up the bridge
/// into the church's door (block 1, Kite standing at DMY_marker01_2),
/// and back out of it (block 0, at DMY_marker02), the story map kept
/// through both set-ups.
#[test]
fn the_church_door_in_and_out() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, Some(15));
    let banks = hold(&mut s, 128, 128, 200, |s| playing(s).is_some());
    // ccSndSQLoad(5): the story map's event bank.
    assert!(matches!(banks[..], [piney_sound::SqContext::Event { field: 15, .. }]), "{banks:?}");
    let w = playing(&s).unwrap();
    assert!(
        w.area()
            .kind()
            .story()
            .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
            .is_some_and(|e| e.block == 0)
    );
    assert_eq!((w.scene().field, w.scene().block), (15, -1));
    assert!(at(w, [0.0, -3600.0, 0.0]), "{}", Mode::title(&s));
    // Up the bridge: Enter on the door, the scene's block 1, a new set-up.
    hold(&mut s, 128, 128, 120, |s| {
        playing(s).is_some_and(|w| w.kite().built().map_or(0, |k| k.ch.spc_char.act_num) == 2)
    });
    let banks = hold(&mut s, 128, 0, 1500, |s| arrived(s).is_some_and(|w| w.scene().block == 1));
    assert!(banks.is_empty(), "the same scene: no bank loaded");
    let w = arrived(&s).unwrap();
    assert!(
        w.area()
            .kind()
            .story()
            .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
            .is_some_and(|e| e.block == 1 && e.systems().get::<piney_world::systems::anim::Anim>().is_some())
    );
    assert!(at(w, [0.0, 900.0, 0.0]), "{}", Mode::title(&s));
    assert_eq!(w.kite().built().map_or(0, |k| k.ch.spc_char.act_num), 2, "through the door he stands at once");
    assert_eq!(w.scene().area_prev, 1);
    // Back down the nave and out.
    hold(&mut s, 128, 255, 1500, |s| arrived(s).is_some_and(|w| w.scene().block == 0));
    let w = arrived(&s).unwrap();
    assert!(
        w.area()
            .kind()
            .story()
            .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
            .is_some_and(|e| e.block == 0)
    );
    assert!(at(w, [0.0, 2700.0, 200.0]), "{}", Mode::title(&s));
}

/// `--mode field:16`: area 16's own map, `EVENTAREA07`, at
/// DMY_marker01; up the giant's arm into its doorway, `Enter`'s
/// `ChangeArea(2, 0)` into its dungeon; back out (`GoField`), a new map
/// that stands the party at DMY_marker02, the dungeon's side.
#[test]
fn the_giants_door_to_its_dungeon_and_back() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, Some(16));
    let banks = hold(&mut s, 128, 128, 200, |s| playing(s).is_some());
    assert!(matches!(banks[..], [piney_sound::SqContext::Event { field: 16, .. }]), "{banks:?}");
    let w = playing(&s).unwrap();
    assert!(
        w.area()
            .kind()
            .story()
            .filter(|g| g.def == &piney_world::story_map::giant::GIANT)
            .is_some_and(|g| g.block == 0
                && g.systems().get::<piney_world::systems::clouds::Clouds>().is_some_and(|c| c.clouds.len() == 25))
    );
    assert!(at(w, [0.0, -5400.0, -50.0]), "{}", Mode::title(&s));
    hold(&mut s, 128, 128, 120, |s| {
        playing(s).is_some_and(|w| w.kite().built().map_or(0, |k| k.ch.spc_char.act_num) == 2)
    });
    hold(&mut s, 128, 0, 1500, |s| arrived(s).is_some_and(|w| w.scene().area == 2));
    let w = arrived(&s).unwrap();
    assert_eq!((w.scene().area, w.scene().field), (2, 16), "{}", Mode::title(&s));
    let Stage::Area(a) = &mut s.stage else { panic!("not in the dungeon") };
    if a.in_town() {
        panic!("not in the dungeon")
    }
    assert!(a.world_mut().go_field());
    hold(&mut s, 128, 128, 600, |s| {
        arrived(s)
            .is_some_and(|w| w.area().kind().story().is_some_and(|g| g.def == &piney_world::story_map::giant::GIANT))
    });
    let w = arrived(&s).unwrap();
    assert!(
        w.area().kind().story().is_some_and(|g| g.def == &piney_world::story_map::giant::GIANT && g.block == 0),
        "{}",
        Mode::title(&s)
    );
    assert_eq!(w.scene().area_prev, 2);
    let save = piney_data::save::SaveData::default();
    let mut cc = piney_battle::rand::Genrand::default();
    let mut env = piney_world::story_map::MapEnv {
        archive: &archive,
        volume: piney_data::volume::Volume::Inf,
        field: 16,
        area_prev: 2,
        field_prev: -1,
        server: 0,
        save: &save,
        event_start: [0; 4],
        field_rand: &mut piney_data::dungeon::Rng::new(0),
        def_se: 0,
        kept: &mut None,
        cc: &mut cc,
    };
    let giant = &piney_world::story_map::giant::GIANT;
    let back = piney_world::story_map::StoryArea::new(giant, &mut env).unwrap().core.start.map(f32::from_bits);
    assert!(at(w, [back[0], back[1], back[2]]), "{} (DMY_marker02 {back:?})", Mode::title(&s));
}

/// From Mac Anu, the Chaos Gate's warp with area 15's words
/// (`WORLD_MAN::SetGenerateCode`): the story map, not a generated field.
#[test]
fn the_gate_takes_its_words_to_the_holy_ground() {
    let Some((iso, archive)) = disc() else { return };
    let mut d = Iso::open(&iso).unwrap();
    let tables = crate::mode::area::area_tables(&mut d).unwrap();
    let code = piney_data::area::story_area_code(tables, 15, false).unwrap();
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 200, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
    wait(&mut s, 100);
    s.change_request(SceneTo::Words([code.a, code.b, code.c]));
    hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
    let w = playing(&s).unwrap();
    assert_eq!((w.scene().area, w.scene().field), (1, 15));
    assert_eq!(w.world_man().field_model, 1);
    assert!(
        w.area()
            .kind()
            .story()
            .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
            .is_some_and(|e| e.block == 0)
    );
    assert!(at(w, [0.0, -3600.0, 0.0]), "{}", Mode::title(&s));
}

/// The console's `gate` takes the Chaos Gate's own path: area 15's
/// words typed from Mac Anu reach its story field as the gate's do.
#[test]
fn the_console_gate_warps_as_the_gate_does() {
    let Some((iso, archive)) = disc() else { return };
    let mut d = Iso::open(&iso).unwrap();
    let tables = crate::mode::area::area_tables(&mut d).unwrap();
    let code = piney_data::area::story_area_code(tables, 15, false).unwrap();
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 200, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
    wait(&mut s, 100);
    let words = [code.a, code.b, code.c].map(|id| tables.word_by_id(id).unwrap().text.trim().to_string());
    assert!(s.console_line("gate no such words").starts_with("gate A B C"));
    let said = s.console_line(&format!("gate {}", words.join(" ")));
    assert!(said.starts_with("to "), "{said}");
    hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
    let w = playing(&s).unwrap();
    assert_eq!((w.scene().area, w.scene().field), (1, 15));
}

/// `--dvd`: the Chaos Gate's warp to area 15 waits for its files under
/// the loading display (the area's card fading in, the scene not yet
/// stepped), then plays. The wait is the disc's time in vertical blanks,
/// so at the field's two a frame it takes half as many frames (issue
/// #81: it took one frame a blank, twice the disc's time).
#[test]
fn a_warp_waits_for_the_disc_under_the_loading_display() {
    let Some((iso, archive)) = disc() else { return };
    let mut d = Iso::open(&iso).unwrap();
    let tables = crate::mode::area::area_tables(&mut d).unwrap();
    let code = piney_data::area::story_area_code(tables, 15, false).unwrap();
    let mut s = start(&iso, &archive, None);
    s.options.dvd = Some(crate::extra::dvd::Dvd { rate: 3.0 * 1_385_000.0, seek: 0.12 });
    hold(&mut s, 128, 128, 200, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
    wait(&mut s, 100);
    s.change_request(SceneTo::Words([code.a, code.b, code.c]));
    hold(&mut s, 128, 128, 400, |s| s.hold > 0);
    let (blanks, rate) = (s.hold, Mode::frame_rate(&s));
    assert_eq!(rate, 2, "the field's frame rate");
    let frames = blanks.div_ceil(rate);
    eprintln!("area 15 from Mac Anu: {blanks} vertical blanks of disc, {frames} frames");
    assert!(s.load_disp.is_some(), "no loading display");
    assert!(playing(&s).is_none());
    wait(&mut s, frames - 1);
    assert!((1..=rate).contains(&s.hold), "{} blanks left a frame before the end", s.hold);
    assert!(!s.load_started, "the scene ran during the load");
    wait(&mut s, 1);
    assert_eq!(s.hold, 0);
    hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
}

/// The game over in area 14's field, forced as a lost key item forces it
/// (`compulsionGameOver`): the next frame `ccThGameCtrl` closes the menu,
/// the one after it holds Kite and takes him off the lists, then
/// `ccSndGameOver`, `ccThGameOver`'s noise and the television switching off
/// (sound 90), the field's tasks gone, the GAME OVER clip,
/// and the soft reset to the title, which keeps main's memory: the title
/// holds `lastRnd` and `ccRand` as the field's last frame left them.
#[test]
fn a_game_over_ends_at_the_title() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, Some(14));
    hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
    wait(&mut s, 30);
    let Stage::Area(a) = &mut s.stage else { panic!("not in the field") };
    if a.in_town() {
        panic!("not in the field")
    }
    a.world_mut().compulsion_game_over = true;
    let (mut sound, mut tv, mut title_at) = (None, None, None);
    let mut pad = Pad::default();
    let mut main = None;
    for f in 0..1500u32 {
        pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        s.step(&pad);
        for e in s.take_events() {
            match e {
                Event::SoundGameOver { .. } => sound = sound.or(Some(f)),
                Event::Se(90) => tv = tv.or(Some(f)),
                _ => {}
            }
        }
        match &s.stage {
            Stage::Area(a) => {
                main = Some(a.world().state().main.clone());
                let kite = a.world().combat().member_rec(0).unwrap();
                let held = kite.ai.as_ref().is_some_and(|ai| ai.manual_sw);
                assert_eq!((held, kite.listed), (f > 0, f == 0), "frame {f}");
                let c = &a.ui().ctrl;
                assert!(c.forbid == 1 && matches!(c.panel_status, 0 | 3) && matches!(c.map_status, 0 | 3), "frame {f}");
            }
            Stage::Title(t) => {
                let main = main.as_ref().expect("the field's memory");
                assert_ne!(main.gens.rand_s, 0, "ccInitRand moved lastRnd on");
                assert_eq!((t.state.main.gens.rand_s, &t.state.main.gens.cc), (main.gens.rand_s, &main.gens.cc));
                title_at = Some(f);
                break;
            }
            _ => {}
        }
    }
    eprintln!("game over: sound {sound:?}, the TV off {tv:?}, the title {title_at:?}");
    let (sound, tv, title) =
        (sound.expect("no ccSndGameOver"), tv.expect("no sound 90"), title_at.expect("never at the title"));
    // CloseMenu breathes a frame inside the task (INF gcmn 0x00517944).
    assert_eq!(sound, 2);
    // ccThGameOver waits 180 frames, then the noise's phases 1 and 2
    // (51 and 41 frames) before the TV squeezes to its line (9 frames).
    assert!(tv > sound + 180 + 92, "{sound} {tv}");
    assert!(title > tv + 40, "{tv} {title}");
}

/// Pictures of the game over (`a_game_over_ends_at_the_title`'s run):
/// `PINEY_SHOTS=DIR cargo test --release -p piney-game game_over_shots
/// -- --ignored` (default `/mnt/data/claude/scratch/gameover`).
#[test]
#[ignore]
fn game_over_shots() {
    let Some((iso, archive)) = disc() else { return };
    let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/gameover".into());
    std::fs::create_dir_all(&dir).unwrap();
    let mut gs = crate::render::headless(archive.clone()).unwrap();
    let mut s = start(&iso, &archive, Some(14));
    hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
    wait(&mut s, 30);
    let Stage::Area(a) = &mut s.stage else { panic!("not in the field") };
    if a.in_town() {
        panic!("not in the field")
    }
    a.world_mut().compulsion_game_over = true;
    let mut pad = Pad::default();
    for f in 0..470u32 {
        pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        let frame = s.step(&pad);
        s.take_events();
        gs.set_overlay(Mode::archive(&s));
        gs.render(&frame);
        if [150, 200, 250, 276, 283, 286, 292, 300, 360, 400, 440].contains(&f) {
            let (w, h) = gs.target_size();
            std::fs::write(format!("{dir}/over-{f:03}.png"), piney_data::png::encode(w, h, &gs.read_back())).unwrap();
        }
        if matches!(s.stage, Stage::Title(_)) {
            break;
        }
    }
}

/// Kite's shadow: in story area 14's field and in Mac Anu, once he
/// walks, the frame carries the characters' shadow packet (256 x 256,
/// darkness 0x30, on priority 2) holding his volume at full alpha, and
/// the CPU GS darkens the ground with it.
#[test]
fn kite_casts_his_shadow() {
    let Some((iso, archive)) = disc() else { return };
    let mut soft_assets = piney_desktop::draw::soft::Assets::new(archive.clone());
    for (name, field) in [("field", Some(14)), ("town", None)] {
        let mut s = start(&iso, &archive, field);
        if field.is_some() {
            hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
        } else {
            wait(&mut s, 200);
        }
        let frame = hold_frame(&mut s, 200, 40, 120);
        let pass = frame
            .cmds
            .iter()
            .find_map(|c| match c {
                piney_render::Cmd::Shadow(p) => Some(p),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{name}: no shadow pass"));
        assert_eq!((pass.width, pass.height, pass.darkness), (256, 256, 0x30), "{name}");
        let tris: usize = pass.groups.iter().map(|g| g.tris.len()).sum();
        assert!(pass.groups.iter().any(|g| g.alpha == 128) && tris > 100, "{name}: {tris} triangles");
        let mut render = |f: &Frame| {
            let mut c = piney_desktop::draw::soft::Canvas::new(512, 448, f.clear);
            c.draw(f, &mut soft_assets);
            c.rgba()
        };
        let with = render(&frame);
        let mut bare = frame.clone();
        bare.cmds.retain(|c| !matches!(c, piney_render::Cmd::Shadow(_)));
        let without = render(&bare);
        let dark = (0..512 * 448).filter(|&i| with[4 * i] < without[4 * i]).count();
        eprintln!("{name}: {tris} triangles, {dark} pixels darkened");
        assert!(dark > 300, "{name}: {dark}");
    }
}

/// Pictures of Kite and the party in story area 14's field and walking
/// on, their shadows on the ground: `PINEY_SHOTS=DIR cargo test
/// --release -p piney-game field_shadow_shots -- --ignored` (default
/// `/mnt/data/claude/scratch/shadow/shots`).
#[test]
#[ignore]
fn field_shadow_shots() {
    let Some((iso, archive)) = disc() else { return };
    let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/shadow/shots".into());
    std::fs::create_dir_all(&dir).unwrap();
    let mut gs = crate::render::headless(archive.clone()).unwrap();
    for (name, field) in [("field", Some(14)), ("town", None)] {
        let mut s = start(&iso, &archive, field);
        if field.is_some() {
            hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
        } else {
            wait(&mut s, 200);
        }
        let mut pad = Pad::default();
        for f in 0..160u32 {
            // Still, then walking up and to the right.
            let (lx, ly) = if f < 60 { (128, 128) } else { (200, 40) };
            pad.read(&Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() });
            let frame = s.step(&pad);
            s.take_events();
            gs.set_overlay(Mode::archive(&s));
            gs.render(&frame);
            if [59, 150].contains(&f) {
                let (w, h) = gs.target_size();
                let with = gs.read_back();
                std::fs::write(format!("{dir}/{name}-{f:03}.png"), piney_data::png::encode(w, h, &with)).unwrap();
                let mut bare = frame;
                bare.cmds.retain(|c| !matches!(c, piney_render::Cmd::Shadow(_)));
                gs.render(&bare);
                let without = gs.read_back();
                let n = (0..(w * h) as usize).filter(|&i| with[4 * i..4 * i + 3] != without[4 * i..4 * i + 3]).count();
                eprintln!("{name} frame {f}: {n} pixels in shadow");
            }
        }
    }
}

/// From Mac Anu, the gate's warp with "Chronicling" (131) as the first
/// word, "Passed Over" and "Aqua Field": `WORLD_MAN.timeSym`, the
/// field's `gameCnt[2]` running from the gate, and in its dungeon
/// `SetIDOL` making each idol the Zeit statue (row 44).
#[test]
fn chronicling_leads_to_the_zeit_statue() {
    let Some((iso, archive)) = disc() else { return };
    let mut s = start(&iso, &archive, None);
    hold(&mut s, 128, 128, 200, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
    wait(&mut s, 100);
    s.change_request(SceneTo::Words([131, 13, 26]));
    hold(&mut s, 128, 128, 400, |s| playing(s).is_some());
    let w = playing(&s).unwrap();
    assert!(w.world_man().time_sym());
    let since_gate = w.scene().game_cnt[2];
    assert!((1..400).contains(&since_gate), "gameCnt {:?}", w.scene().game_cnt);
    s.change_area_now(piney_world::area::kind::DUNGEON, 0);
    hold(&mut s, 128, 128, 400, |s| playing(s).is_some_and(|w| w.scene().area == 2));
    wait(&mut s, 30);
    let w = playing(&s).unwrap();
    assert!(w.scene().game_cnt[2] > since_gate, "gameCnt {:?}", w.scene().game_cnt);
    let c = w.combat();
    let idols: Vec<i32> = c
        .ctrl
        .list(piney_battle::enemy::entry::Kind::Gimmick)
        .into_iter()
        .filter_map(|g| match c.ctrl.objs.get(g) {
            // The idols: the spring (20), the Gott statues (38-43), Zeit (44).
            Some(piney_battle::enemy::entry::Obj::Gimmick(o)) if matches!(o.ent.id, 20 | 38..=44) => Some(o.ent.id),
            _ => None,
        })
        .collect();
    eprintln!("idols {idols:?}, {}", Mode::title(&s));
    assert!(!idols.is_empty() && idols.iter().all(|&i| i == 44), "{idols:?}");
}

/// `--mode story:11` (Mac Anu at event 11, the event task with it), then
/// the gate's warp with the words BlackRose gives: the holy ground's
/// set-up runs event 11's passes there and play begins.
#[test]
fn story_11_warps_to_the_holy_ground() {
    let Some((iso, archive)) = disc() else { return };
    let mut d = Iso::open(&iso).unwrap();
    let tables = crate::mode::area::area_tables(&mut d).unwrap();
    let code = piney_data::area::story_area_code(tables, 15, false).unwrap();
    let mut start = crate::mode::start::build(&iso, 11).unwrap();
    start.vm.trace = Some(Vec::new());
    let crate::mode::start::Start { state, vm, at: resume } = start;
    let mut s = Session::resume(iso, archive, None, state, vm, resume).unwrap();
    hold(&mut s, 128, 128, 300, |s| matches!(&s.stage, Stage::Area(t) if t.in_town()));
    // Event 11's first line in Mac Anu, closed as a player would (the
    // gate's menu would not open over it).
    let mut pad = Pad::default();
    for n in 0..240 {
        let buttons = if n % 40 == 39 { Buttons::CROSS } else { Buttons::NONE };
        pad.read(&Raw { buttons, analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        s.step(&pad);
        s.take_events();
    }
    s.change_request(SceneTo::Words([code.a, code.b, code.c]));
    hold(&mut s, 128, 128, 600, |s| playing(s).is_some());
    let w = playing(&s).unwrap();
    assert_eq!((w.scene().area, w.scene().field), (1, 15));
    assert!(
        w.area()
            .kind()
            .story()
            .filter(|a| a.def == &piney_world::story_map::holy_ground::HOLY_GROUND)
            .is_some_and(|e| e.block == 0)
    );
    assert!(at(w, [0.0, -3600.0, 0.0]), "{}", Mode::title(&s));
    // The event task's passes there are over: play goes on, the events
    // at phase 5.
    wait(&mut s, 60);
    let Stage::Area(a) = std::mem::replace(&mut s.stage, Stage::Gone) else { panic!("left the holy ground") };
    if a.in_town() {
        panic!("left the holy ground")
    }
    let vm = a.leave().0.unwrap();
    let passes: Vec<i32> = vm
        .trace
        .iter()
        .flatten()
        .filter_map(|t| match *t {
            piney_event::vm::Trace::Pass { phase, .. } => Some(phase),
            _ => None,
        })
        .collect();
    assert!(passes.ends_with(&[5, 5, 5]), "{:?}", &passes[passes.len().saturating_sub(8)..]);
}
