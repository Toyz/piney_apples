//! What a frame costs the CPU, scene by scene (plans/modern.md, "Measure
//! first"): the step and the draw's encode apart, in the thread's own CPU
//! time, so a busy machine does not count. A diagnostic, on a release build:
//! `cargo test --release -p piney-game --lib frame_times -- --ignored
//! --nocapture`. `PINEY_SCENE=NAME,..` runs those scenes, `PINEY_FRAMES=N`
//! that many frames of each (600), `PINEY_REACH=N` at that draw distance in
//! percent (100), and `PINEY_TIMES=FILE` keeps a row a frame.

use std::io::Write as _;

use piney_input::{Buttons, Raw};

use super::arena::{EVENT_307, EVENT_310, EVENT_312, EVENT_313, EVENT_313_THIRD, arena_session};
use super::*;

/// Where a scene is measured from: the world playing, or its boss made.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Since {
    World,
    Boss,
}

/// Who holds the pad.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Player {
    /// The stick turned slowly round: Kite and the camera cross the place.
    Walks,
    /// Up to the nearest enemy of another race, and at it.
    Hunts,
    /// Still, the event's lines moved on.
    Stands,
}

pub(super) struct Case {
    pub(super) name: &'static str,
    pub(super) make: fn() -> Option<Session>,
    pub(super) since: Since,
    pub(super) player: Player,
}

const fn case(name: &'static str, make: fn() -> Option<Session>, since: Since, player: Player) -> Case {
    Case { name, make, since, player }
}

pub(super) const CASES: &[Case] = &[
    case("mac-anu", || in_town("infection", 0), Since::World, Player::Walks),
    case("dun-loireag", || in_town("infection", 1), Since::World, Player::Walks),
    case("carmina-gadelica", || in_town("quarantine", 2), Since::World, Player::Walks),
    case("fort-ouph", || in_town("quarantine", 3), Since::World, Player::Walks),
    case("net-slum", || in_town("quarantine", 4), Since::World, Player::Walks),
    case("lia-fail", || in_town("quarantine", 5), Since::World, Player::Walks),
    case("field", || field(|c| c.attrs.area_level < 3), Since::World, Player::Hunts),
    case("field-high", || field(|c| c.attrs.area_level >= 3), Since::World, Player::Hunts),
    case("dungeon", || dungeon(0, 0), Since::World, Player::Walks),
    case("dungeon-theta", || dungeon(1, 3), Since::World, Player::Walks),
    case("skeith", super::skeith::event_30_arena, Since::Boss, Player::Stands),
    case("innis", super::skeith::event_107_arena, Since::Boss, Player::Stands),
    case("magus", super::skeith::event_115_session, Since::Boss, Player::Stands),
    case("fidchell", super::fidchell::event_207_arena, Since::Boss, Player::Stands),
    case("gorre", super::boss_fx::event_218_arena, Since::Boss, Player::Stands),
    case("macha", || arena_session(&EVENT_307, &[15, 6]), Since::Boss, Player::Stands),
    case("tarvos", || arena_session(&EVENT_310, &[15, 6]), Since::Boss, Player::Stands),
    case("kyvia-fourth", || arena_session(&EVENT_312, &[15, 6]), Since::Boss, Player::Stands),
    case("corbenik", || arena_session(&EVENT_313, &[15, 6]), Since::Boss, Player::Stands),
    case("corbenik-third", || arena_session(&EVENT_313_THIRD, &[15, 6]), Since::Boss, Player::Stands),
];

/// A new game on `disc` logged in to Root Town `town`.
fn in_town(disc: &str, town: u8) -> Option<Session> {
    let iso = crate::check_image(disc);
    if !iso.exists() {
        return None;
    }
    let mut d = Iso::open(&iso).unwrap();
    let archive = Arc::new(Archive::new(d.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let mut state = crate::mode::world::new_game_state(&mut d).unwrap();
    state.save.set_u8(offset::LAST_TOWN, town);
    let scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
    Some(Session::in_world(iso, archive, None, state, None, scene, None).unwrap())
}

/// The first field of Δ whose code `pred` takes.
fn field(pred: fn(&piney_data::area::AreaCode) -> bool) -> Option<Session> {
    super::field_gims::in_random_field(super::field_gims::field_area_by(0, false, pred)?)
}

/// A random dungeon of type `dtype` from Root Town `town`'s server.
fn dungeon(town: i32, dtype: u8) -> Option<Session> {
    let words = *super::dressing::random_areas(town, &[dtype]).first()?;
    super::dressing::in_random_dungeon(town, words)
}

/// The thread's CPU time, in milliseconds (the clock's, where there is none).
#[cfg(unix)]
fn cpu_ms() -> f64 {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
}

#[cfg(not(unix))]
fn cpu_ms() -> f64 {
    static START: std::sync::LazyLock<std::time::Instant> = std::sync::LazyLock::new(std::time::Instant::now);
    START.elapsed().as_secs_f64() * 1e3
}

/// The party's HP kept full, and the pad for frame `f`.
pub(super) fn play(s: &mut Session, player: Player, f: u32) -> Raw {
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let Stage::Area(a) = &mut s.stage else { return still };
    if !a.in_town() {
        let c = a.world_mut().combat_mut();
        for &(_, k) in &c.members {
            c.scene.chars[k].max_hp = 9999;
            c.scene.chars[k].hp = 9999;
        }
    }
    if a.vm().is_some_and(|v| v.playing().is_some()) || a.ui().ctrl.check_menu_type() != -1 {
        return if f.is_multiple_of(8) { Raw { buttons: Buttons::CROSS, ..still } } else { still };
    }
    match player {
        Player::Stands => still,
        Player::Hunts => super::field_gims::toward_other(s, f).0,
        Player::Walks => {
            let (y, x) = (f as f32 / 60.0).sin_cos();
            Raw { lx: (128.0 + 120.0 * x) as u8, ly: (128.0 + 120.0 * y) as u8, ..still }
        }
    }
}

pub(super) fn begun(s: &Session, since: Since) -> bool {
    let Stage::Area(a) = &s.stage else { return false };
    match since {
        Since::World => matches!(a.world().phase(), piney_world::Phase::Play(t) if t > 60),
        Since::Boss => !a.in_town() && a.world().combat().boss.is_some(),
    }
}

/// One frame's cost.
#[derive(Clone, Copy)]
struct Row {
    frame: u32,
    step: f64,
    encode: f64,
    cmds: usize,
    verts: usize,
    uploads: usize,
}

fn measure(c: &Case, frames: u32) -> Option<Vec<Row>> {
    let mut s = (c.make)()?;
    let reach = std::env::var("PINEY_REACH").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(100.0);
    s.set_hud(crate::mode::Hud { draw_distance: reach / 100.0, ..Default::default() });
    let mut gs = match crate::render::headless(s.env.archive.clone()) {
        Ok(gs) => gs,
        Err(e) => {
            eprintln!("no GPU ({e}); skipped");
            return None;
        }
    };
    let mut pad = Pad::default();
    let (mut rows, mut from) = (Vec::new(), None);
    for f in 0..frames + 16_000 {
        pad.read(&play(&mut s, c.player, f));
        let t0 = cpu_ms();
        let frame = s.step(&pad);
        let t1 = cpu_ms();
        s.take_events();
        if from.is_none() && begun(&s, c.since) {
            from = Some(f);
        }
        let Some(at) = from.map(|n| f - n) else { continue };
        if at >= frames {
            break;
        }
        let t2 = cpu_ms();
        gs.set_overlay(Mode::archive(&s));
        gs.render(&frame);
        let encode = cpu_ms() - t2;
        // The driver kept in step, or a slow one's frames pile up.
        let _ = gs.gpu().device.poll(wgpu::PollType::wait_indefinitely());
        rows.push(Row {
            frame: at,
            step: t1 - t0,
            encode,
            cmds: frame.cmds.len(),
            verts: gs.vertices(),
            uploads: frame.uploads.len(),
        });
    }
    Some(rows)
}

/// The median, the 99th in a hundred and the most.
fn spread(rows: &[Row], of: impl Fn(&Row) -> f64) -> [f64; 3] {
    let mut v: Vec<f64> = rows.iter().map(of).collect();
    v.sort_by(f64::total_cmp);
    let at = |k: usize| v.get(k).copied().unwrap_or(0.0);
    [at(v.len() / 2), at(v.len() * 99 / 100), at(v.len().saturating_sub(1))]
}

#[test]
#[ignore = "a measurement, for a release build"]
fn frame_times() {
    let wanted = std::env::var("PINEY_SCENE").unwrap_or_default();
    let frames = std::env::var("PINEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(600);
    let mut kept = std::env::var_os("PINEY_TIMES").map(|p| std::fs::File::create(p).unwrap());
    if let Some(f) = &mut kept {
        writeln!(f, "scene,frame,step_ms,encode_ms,cmds,verts,uploads").unwrap();
    }
    println!("| scene | frames | commands | vertices | step ms: median, p99, most | encode ms: median, p99, most |");
    println!("| --- | --- | --- | --- | --- | --- |");
    for c in CASES.iter().filter(|c| wanted.is_empty() || wanted.split(',').any(|w| w == c.name)) {
        let Some(rows) = measure(c, frames) else { continue };
        let (cmds, verts) = (spread(&rows, |r| r.cmds as f64), spread(&rows, |r| r.verts as f64));
        let (step, encode) = (spread(&rows, |r| r.step), spread(&rows, |r| r.encode));
        println!(
            "| {} | {} | {:.0} | {:.0} | {:.2}, {:.2}, {:.2} | {:.2}, {:.2}, {:.2} |",
            c.name,
            rows.len(),
            cmds[0],
            verts[0],
            step[0],
            step[1],
            step[2],
            encode[0],
            encode[1],
            encode[2]
        );
        if let Some(f) = &mut kept {
            for r in &rows {
                writeln!(
                    f,
                    "{},{},{:.4},{:.4},{},{},{}",
                    c.name, r.frame, r.step, r.encode, r.cmds, r.verts, r.uploads
                )
                .unwrap();
            }
        }
    }
}
