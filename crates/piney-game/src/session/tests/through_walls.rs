//! Not the game's: the rules' `WallMet` hook (docs/port/rules.md) in a
//! town, a field and a dungeon, by the bundled rule Walk through walls.

use std::f32::consts::PI;

use super::area15::start;
use super::no_cheese as nc;
use super::*;

/// The walls Kite's own check asks for (`HitCheck`'s line).
const WALLS: (u32, i32) = (0x4000_0001, 1);

fn world(s: &Session) -> &piney_world::World {
    let Stage::Area(a) = &s.stage else { panic!("left the area: {}", Mode::title(s)) };
    a.world()
}

fn kite(s: &Session) -> [f32; 3] {
    let p = world(s).kite().pos().map(f32::from_bits);
    [p[0], p[1], p[2]]
}

/// `n` frames with the stick towards heading `h`.
fn walk(s: &mut Session, pad: &mut Pad, h: f32, n: u32) {
    for _ in 0..n {
        let cam_z = f32::from_bits(world(s).camera().list.rot()[2]);
        pad.read(&survey::run_toward(cam_z, h));
        s.step(pad);
        s.take_events();
    }
}

/// The heading, of 32, whose wall is nearest to Kite.
fn to_a_wall(s: &Session) -> f32 {
    let p = kite(s);
    let mut hits = world(s).area().core().hits.clone();
    let at = |x: f32, y: f32| [x, y, p[2] + 60.0, 1.0].map(f32::to_bits);
    (0..32)
        .map(|k| k as f32 * PI / 16.0)
        .filter_map(|h| {
            let end = at(p[0] + 6000.0 * h.sin(), p[1] - 6000.0 * h.cos());
            let (_, d) = hits.line(at(p[0], p[1]), end, WALLS.0, WALLS.1)?;
            Some((f32::from_bits(d), h))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("a wall within 6,000 units")
        .1
}

/// How far `b` is from `a` along heading `h`.
fn along(a: [f32; 3], b: [f32; 3], h: f32) -> f32 {
    (b[0] - a[0]) * h.sin() - (b[1] - a[1]) * h.cos()
}

/// Up to the wall nearest to him, where he stops; the rule put on, straight
/// on through it; back without the rule; then `on` frames through it and on,
/// wherever that is.
fn through(s: &mut Session, on: u32) {
    let mut pad = Pad::default();
    let h = to_a_wall(s);
    let mut stopped = false;
    for _ in 0..40 {
        let from = kite(s);
        walk(s, &mut pad, h, 30);
        stopped = along(from, kite(s), h) < 20.0;
        if stopped {
            break;
        }
    }
    assert!(stopped, "no wall stopped him");
    let from = kite(s);
    s.console("rule through_walls on");
    walk(s, &mut pad, h, 12);
    let behind = kite(s);
    assert!(along(from, behind, h) > 200.0, "{from:?} to {behind:?}");
    // A wall stops from its front alone: he comes back by himself.
    s.console("rule through_walls off");
    walk(s, &mut pad, h + PI, 16);
    let back = kite(s);
    assert!(along(from, back, h) < 0.0, "{behind:?} to {back:?}");
    s.console("rule through_walls on");
    walk(s, &mut pad, h, on);
    s.console("rule through_walls off");
}

/// The pad at rest until `there`.
fn until(s: &mut Session, there: impl Fn(&Session) -> bool) {
    for _ in 0..200 {
        if there(s) {
            return;
        }
        area15::wait(s, 10);
    }
    panic!("still {}", Mode::title(s));
}

/// The members' places, in the party's order.
fn party(s: &Session) -> Vec<[f32; 3]> {
    let c = world(s).combat();
    c.members.iter().map(|&(_, k)| [0, 1, 2].map(|i| f32::from_bits(c.scene.chars[k].pos[i]))).collect()
}

/// A town with a member invited, a field by its gate and the dungeon there.
#[test]
fn through_the_walls_of_a_town_a_field_and_a_dungeon() {
    let Some((iso, archive)) = area15::disc() else { return };
    let mut s = start(&iso, &archive, None);
    area15::wait(&mut s, 300);
    s.console("invite_party 15");
    through(&mut s, 1200);

    let [a, b, c] = nc::candidates(&iso, 1)[0];
    s.console(&format!("gate {a} {b} {c}"));
    until(&mut s, |s| nc::in_field(s, 120));
    through(&mut s, 1200);

    nc::world_mut(&mut s).change_area(piney_world::area::kind::DUNGEON, 0);
    until(&mut s, |s| nc::dungeon_at(s, 120).is_some());
    through(&mut s, 2400);
    let places = party(&s);
    assert!(places.len() == 2 && places.iter().flatten().all(|v| v.is_finite()), "{places:?}");
}
