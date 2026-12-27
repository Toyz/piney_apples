//! Not the game's: the rules' `ScreenDrawn` hook (docs/port/screen.md) in
//! story area 14's field with Mia, Elk and a goblin. Two sessions go side by
//! side, one with a toy rule on, and what differs in their frames is what the
//! rule asked for and nothing else. `PINEY_SHOTS=DIR` keeps a picture.

use std::sync::Once;

use piney_render::{Cmd, Frame, Prim};
use piney_rules::hook::{HookKind, ScreenDrawn, Target};
use piney_rules::screen::{Align, Drawing, Figure, Piece};
use piney_rules::{Action, Choice, Cx, Hook, Kind, Manifest, Rule, Setting, State};

use super::revive::{area, field_with_mia_and_elk, step};
use super::*;

const PAINTER: &str = "painter";
const GOBLIN: i32 = 0;
/// How far it has the map moved.
const MOVED: [i32; 2] = [-100, 50];

/// Draws, hides or moves, as it is set, and writes down what it was told.
struct Painter;

static MANIFEST: Manifest = Manifest {
    id: PAINTER,
    name: "Painter",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[Setting {
        name: "does",
        label: "",
        help: "",
        kind: Kind::Choice(&[
            Choice { name: "nothing", label: "" },
            Choice { name: "draws", label: "" },
            Choice { name: "hides", label: "" },
            Choice { name: "moves", label: "" },
        ]),
    }],
};

fn drawn(at: [i32; 2], what: Figure) -> Action {
    Action::Show(Drawing { at, colour: [9, 99, 119], alpha: 96, behind: false, what })
}

impl Rule for Painter {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let Hook::ScreenDrawn(screen) = hook else { return Vec::new() };
        state.set_saved(screen);
        let text = |text: &str| Figure::Text { text: text.into(), align: Align::Centre, large: false };
        match cx.choice("does").as_str() {
            "draws" => vec![
                drawn([200, 100], Figure::Window([90, 60])),
                drawn([210, 110], Figure::Box([40, 10])),
                drawn([245, 130], text("two\nlines")),
                drawn([210, 140], Figure::Icon(10)),
            ],
            "hides" => vec![Action::HidePiece(Piece::Party), Action::HidePiece(Piece::Map)],
            "moves" => vec![Action::MovePiece { piece: Piece::Map, by: MOVED }],
            _ => Vec::new(),
        }
    }
}

/// The primitives of `f`, each text's picture in the place of its number,
/// which another text before it changes.
fn prims(f: &Frame) -> Vec<(&Prim, Option<&piney_render::Upload>)> {
    f.cmds
        .iter()
        .filter_map(|c| {
            let Cmd::Prim(p) = c else { return None };
            let text = p.state.texture.as_ref().and_then(|t| match t.tex {
                piney_render::TexRef::Upload(id) => f.uploads.iter().find(|u| u.id == id),
                _ => None,
            });
            Some((p, text))
        })
        .collect()
}

/// Whether `a` is `b` moved by `by`.
fn same(
    (a, a_text): (&Prim, Option<&piney_render::Upload>),
    (b, b_text): (&Prim, Option<&piney_render::Upload>),
    by: [f32; 2],
) -> bool {
    let places =
        |p: &Prim, [x, y]: [f32; 2]| p.verts.iter().map(|v| (v.x + x, v.y + y, v.u, v.v, v.rgba)).collect::<Vec<_>>();
    let state = |p: &Prim| {
        let t = p
            .state
            .texture
            .clone()
            .map(|t| if matches!(t.tex, piney_render::TexRef::Upload(_)) { None } else { Some(t) });
        (p.kind, p.gouraud, p.state.blend, t)
    };
    state(a) == state(b)
        && a_text.map(|t| &t.pixels) == b_text.map(|t| &t.pixels)
        && places(a, [0.0; 2]) == places(b, by)
}

/// Those of `a` that `b` has not, and of `b` that `a` has not, both in one
/// order.
fn differ<'a>(a: &'a Frame, b: &'a Frame) -> [Vec<(&'a Prim, Option<&'a piney_render::Upload>)>; 2] {
    let (a, b) = (prims(a), prims(b));
    let mut left = b.clone();
    let mut gone = Vec::new();
    for p in a {
        match left.iter().position(|q| same(p, *q, [0.0; 2])) {
            Some(i) => drop(left.remove(i)),
            None => gone.push(p),
        }
    }
    [gone, left]
}

fn frame(s: &mut Session) -> Frame {
    let mut pad = Pad::default();
    pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
    let f = s.step(&pad);
    s.take_events();
    f
}

#[test]
fn a_rule_draws_hides_and_moves_and_nothing_else_changes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Painter).expect("the toy rule"));
    let (Some(mut plain), Some(mut s)) = (field_with_mia_and_elk(), field_with_mia_and_elk()) else { return };
    s.console("rule painter on");
    for s in [&mut plain, &mut s] {
        // The story has the map come later in this field.
        area(s).ui_mut().map_on();
        step(s, 40);
    }

    let [gone, new] = differ(&frame(&mut plain), &frame(&mut s)).map(|d| d.len());
    assert_eq!([gone, new], [0, 0], "told and silent, it changes the frame");

    // Moved: every primitive of the map is there again, so much further on.
    s.console("rule painter does moves");
    let (a, b) = (frame(&mut plain), frame(&mut s));
    let [map, moved] = differ(&a, &b);
    assert!(map.len() > 3 && map.len() == moved.len(), "{} {}", map.len(), moved.len());
    let by = MOVED.map(|v| v as f32);
    assert!(map.iter().all(|p| moved.iter().any(|q| same(*q, *p, by))), "not all of it is moved alike");

    // Hidden: the map and the panels are not there, and are back at once.
    s.console("rule painter does hides");
    let (a, b) = (frame(&mut plain), frame(&mut s));
    let [gone, new] = differ(&a, &b);
    assert!(new.is_empty() && gone.len() > map.len() + 12, "{} {}", gone.len(), new.len());
    s.console("rule painter off");
    let [gone, new] = differ(&frame(&mut plain), &frame(&mut s)).map(|d| d.len());
    assert_eq!([gone, new], [0, 0]);

    // A fight, in which the game has no map.
    for s in [&mut plain, &mut s] {
        let w = area(s).world_mut();
        let mut at = w.kite().pos();
        at[1] = (f32::from_bits(at[1]) - 300.0).to_bits();
        w.put_enemy(GOBLIN, at, 0).expect("the goblin");
        step(s, 40);
    }
    s.console("rule painter on");
    s.console("rule painter does nothing");
    let [gone, new] = differ(&frame(&mut plain), &frame(&mut s)).map(|d| d.len());
    assert_eq!([gone, new], [0, 0], "told and silent, it changes the fight's frame");
    let told: Option<ScreenDrawn> = area(&mut s).world().state().rules.state(PAINTER).expect("told").saved();
    let told = told.expect("told");
    assert!(matches!(told.at, Some(piney_rules::hook::Place::Field { .. })), "{told:?}");
    assert_eq!((told.margin, told.scale, told.menu, told.event), (0, 100, false, false));
    let who: Vec<_> = told.seen.iter().map(|p| p.who.clone()).collect();
    assert_eq!(who[..3], [0, 1, 10].map(Target::Member), "{told:?}");
    let one = Target::Foe { boss: false, row: GOBLIN, rule: None, who: None };
    let goblin = told.seen.iter().find(|p| p.who == one).expect("the goblin");
    assert!(goblin.hp > 0 && goblin.hp == goblin.max_hp && !goblin.name.is_empty(), "{goblin:?}");
    assert_eq!(told.party.len(), 3);

    // Drawn: the window's nine cells, the box, two lines, each with its shadow,
    // and the icon.
    s.console("rule painter does draws");
    let (a, b) = (frame(&mut plain), frame(&mut s));
    let [gone, new] = differ(&a, &b);
    assert_eq!((gone.len(), new.len()), (0, 9 + 1 + 2 * 2 + 1));
    let flat = new.iter().find(|p| p.0.state.texture.is_none()).expect("the box");
    let corners = [flat.0.verts[0], flat.0.verts[3]].map(|v| (v.x.round(), v.y.round(), v.rgba.0));
    assert_eq!(corners, [(210.0, 110.0), (250.0, 120.0)].map(|(x, y)| (x, y, [9, 99, 119, 96])));
    if let Ok(dir) = std::env::var("PINEY_SHOTS") {
        let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
        gs.render(&b);
        let (w, h) = gs.target_size();
        let to = std::path::Path::new(&dir).join("screen_drawn.png");
        std::fs::write(to, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
    }
}

/// Not a check: the example mod of `mods/foe-health` over three foes with a
/// third, two thirds and all of their HP, kept as `foe_health.png` in the folder `PINEY_SHOTS` names. By
/// itself, since a process reads its mods once.
#[test]
#[ignore = "a picture to look at, of PINEY_SHOTS"]
fn foe_health_in_a_field() {
    let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
    let mods = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mods");
    piney_mods::load(std::path::Path::new(mods));
    let Some(mut s) = field_with_mia_and_elk() else { return };
    s.console("rule foe_health on");
    let w = area(&mut s).world_mut();
    let kite = w.kite().pos();
    for (i, [x, z]) in [[-120.0, -260.0], [40.0, -320.0], [170.0, -240.0]].into_iter().enumerate() {
        let by = |v: u32, by: f32| (f32::from_bits(v) + by).to_bits();
        let foe = w.put_enemy(GOBLIN, [by(kite[0], x), by(kite[1], z), kite[2], kite[3]], 0).expect("the goblin");
        let hp = &mut w.combat_mut().scene.chars[foe].hp;
        *hp = (*hp * (i as i16 + 1) / 3).max(1);
    }
    step(&mut s, 40);
    let f = frame(&mut s);
    let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
    gs.set_pictures(crate::render::pictures(&crate::settings::Settings::default().display(), true));
    gs.render(&f);
    let (w, h) = gs.target_size();
    let to = std::path::Path::new(&dir).join("foe_health.png");
    std::fs::write(to, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
}
