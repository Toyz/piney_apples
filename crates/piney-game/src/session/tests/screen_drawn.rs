//! Not the game's: the rules' `ScreenDrawn` hook (docs/port/screen.md) in
//! story area 14's field with Mia, Elk and a goblin. Two sessions go side by
//! side, one with a toy rule on, and what differs in their frames is what the
//! rule asked for and nothing else. And the same on the title, the desktop and
//! The World's title page. `PINEY_SHOTS=DIR` keeps pictures.

use std::sync::Once;

use piney_input::Buttons;
use piney_render::{Cmd, Frame, Prim};
use piney_rules::hook::{Command, HookKind, Page, PartyOrder, Row, ScreenDrawn, Stage as Shown, Target};
use piney_rules::screen::{Align, Drawing, Figure, Piece};
use piney_rules::{Action, Choice, Cx, Hook, Kind, Manifest, Rule, Setting, State};

use super::quick_slots::{area_mut, down, menus, plays, until};
use super::revive::{area, field_with_mia_and_elk, step};
use super::ride::{field_with_party, new_game_in_field};
use super::shops;
use super::*;

const PAINTER: &str = "painter";
const GOBLIN: i32 = 0;
/// How far it has the map moved.
const MOVED: [i32; 2] = [-100, 50];

/// A page of the game's, with its window at the foot of the screen, and how far
/// it moves: a line that leaves the picture is not drawn.
const PAGE: [Piece; 2] = [Piece::Page, Piece::Message];
const PAGE_MOVED: [i32; 2] = [6, -8];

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
            Choice { name: "sizes", label: "" },
            Choice { name: "hides_the_page", label: "" },
            Choice { name: "moves_the_page", label: "" },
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
            "sizes" => [Piece::Map, Piece::Party].map(|piece| Action::SizePiece { piece, percent: 50 }).into(),
            "hides_the_page" => PAGE.map(Action::HidePiece).into(),
            "moves_the_page" => PAGE.map(|piece| Action::MovePiece { piece, by: PAGE_MOVED }).into(),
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
pub(super) fn differ<'a>(a: &'a Frame, b: &'a Frame) -> [Vec<(&'a Prim, Option<&'a piney_render::Upload>)>; 2] {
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

/// Whether `half` is `whole` drawn half as large in its corner: the map's at
/// the top right, the panels' at the bottom left.
fn halved(whole: &Prim, half: &Prim) -> bool {
    let near = |x: f32, was: f32, corner: f32| (x - (corner + was) / 2.0).abs() < 1.0;
    let mut both = whole.verts.iter().zip(&half.verts);
    [[512.0, 0.0], [0.0, 448.0]]
        .into_iter()
        .any(|[x, y]| both.clone().all(|(was, is)| near(is.x, was.x, x) && near(is.y, was.y, y)))
        && both.next().is_some()
}

pub(super) fn painter(s: &mut Session) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Painter).expect("the toy rule"));
    s.console("rule painter on");
}

/// `f` as a picture called `name`, where `PINEY_SHOTS` names a folder.
pub(super) fn keep(s: &Session, f: &Frame, name: &str) {
    let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
    let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
    gs.render(f);
    let (w, h) = gs.target_size();
    let to = std::path::Path::new(&dir).join(format!("{name}.png"));
    std::fs::write(to, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
}

pub(super) fn frame(s: &mut Session) -> Frame {
    let mut pad = Pad::default();
    pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
    let f = s.step(&pad);
    s.take_events();
    f
}

#[test]
fn a_rule_draws_hides_and_moves_and_nothing_else_changes() {
    let (Some(mut plain), Some(mut s)) = (field_with_mia_and_elk(), field_with_mia_and_elk()) else { return };
    painter(&mut s);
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

    // Half as large: as many primitives, each half as far from its corner.
    s.console("rule painter does sizes");
    let (a, b) = (frame(&mut plain), frame(&mut s));
    keep(&s, &b, "screen_sized");
    let [whole, half] = differ(&a, &b);
    assert!(whole.len() > map.len() + 12 && whole.len() == half.len(), "{} {}", whole.len(), half.len());
    for ((was, _), (is, _)) in whole.into_iter().zip(half) {
        assert!(halved(was, is), "{:?}\nand {:?}", was.verts, is.verts);
    }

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
    keep(&s, &b, "screen_drawn");
}

/// The rules' book of the stage before The World.
fn book(s: &mut Session) -> &piney_rules::Book {
    match &mut s.stage {
        Stage::Title(t) => &t.state.rules,
        Stage::Desktop(d) => &d.save_state_mut().expect("its save").rules,
        Stage::TopPage(t) => &t.state_mut().expect("its save").rules,
        Stage::Area(_) | Stage::Gone => panic!("in The World"),
    }
}

/// From the title to The World's title page, two sessions side by side: silent
/// the rule changes no frame, and what it draws is there and nothing else.
#[test]
fn a_rule_draws_on_the_title_and_the_desktop() {
    for disc in ["infection", "outbreak", "quarantine-jp"] {
        let start = || Some((session_on(disc, false, Some(empty_card()))?, Pad::default()));
        let (Some(mut plain), Some(mut s)) = (start(), start()) else { continue };
        let volume = s.0.env.volume;
        let (ok, back) = (confirm(volume), cancel(volume));
        painter(&mut s.0);
        let look = |plain: &mut (Session, Pad), s: &mut (Session, Pad), stage: Shown, page: Option<Page>| {
            let at = format!("{disc}, {stage:?}, {page:?}");
            s.0.console("rule painter does nothing");
            let [gone, new] = differ(&frame(&mut plain.0), &frame(&mut s.0)).map(|d| d.len());
            assert_eq!([gone, new], [0, 0], "{at}: told and silent, it changes the frame");
            let told: Option<ScreenDrawn> = book(&mut s.0).state(PAINTER).expect("told").saved();
            let told = told.expect("told");
            assert_eq!((told.stage, told.page, told.event), (stage, page, false), "{at}");
            assert!(told.at.is_none() && told.menu && told.seen.is_empty() && told.party.is_empty(), "{told:?}");
            // The frame's own pieces of the display are not there to hide.
            s.0.console("rule painter does hides");
            let [gone, new] = differ(&frame(&mut plain.0), &frame(&mut s.0)).map(|d| d.len());
            assert_eq!([gone, new], [0, 0], "{at}");
            s.0.console("rule painter does draws");
            let (a, b) = (frame(&mut plain.0), frame(&mut s.0));
            let [gone, new] = differ(&a, &b);
            assert_eq!((gone.len(), new.len()), (0, 9 + 1 + 2 * 2 + 1), "{at}");
            keep(&s.0, &b, &format!("drawn-{disc}-{stage:?}-{page:?}"));
        };

        for (s, pad) in [&mut plain, &mut s] {
            to_menu(s, pad, drop);
            run(s, pad, 0..20, &[]);
        }
        look(&mut plain, &mut s, Shown::Title, None);

        for (s, pad) in [&mut plain, &mut s] {
            run(s, pad, 0..40, &[(10, Buttons::UP), (20, ok)]);
            while title(s).is_some() {
                press(s, pad, Buttons::NONE);
            }
            settle(s, pad);
            run(s, pad, 0..425, &[]);
        }
        look(&mut plain, &mut s, Shown::Desktop, None);

        // The mailer, on which the cursor begins.
        for (s, pad) in [&mut plain, &mut s] {
            tap(s, pad, ok);
            run(s, pad, 0..40, &[]);
        }
        look(&mut plain, &mut s, Shown::Desktop, Some(Page::Mailer));
        for (s, pad) in [&mut plain, &mut s] {
            tap(s, pad, back);
            run(s, pad, 0..40, &[]);
            tap(s, pad, Buttons::START);
            run(s, pad, 0..30, &[]);
        }
        look(&mut plain, &mut s, Shown::Desktop, Some(Page::System));
        for (s, pad) in [&mut plain, &mut s] {
            tap(s, pad, back);
            run(s, pad, 0..30, &[]);
            tap(s, pad, Buttons::UP);
            run(s, pad, 0..20, &[]);
            tap(s, pad, ok);
        }

        // On the way out the fade is over what the rule draws.
        run(&mut plain.0, &mut plain.1, 0..12, &[]);
        run(&mut s.0, &mut s.1, 0..11, &[]);
        let f = frame(&mut s.0);
        let is_box = |c: &Cmd| matches!(c, Cmd::Prim(p) if p.verts.iter().any(|v| v.rgba.0 == [9, 99, 119, 96]));
        let shown = f.cmds.iter().rposition(is_box).expect("drawn");
        let Some(Cmd::Prim(fade)) = f.cmds.last() else { panic!("{disc}: no fade") };
        assert!(shown + 1 < f.cmds.len() && fade.state.texture.is_none() && fade.verts[0].rgba.0[3] > 20, "{fade:?}");

        for (s, pad) in [&mut plain, &mut s] {
            let mut n = 0;
            while !matches!(s.stage, Stage::TopPage(_)) {
                press(s, pad, Buttons::NONE);
                n += 1;
                assert!(n < 200, "{disc}: no title page: {}", Mode::title(s));
            }
            run(s, pad, 0..3, &[]);
            tap(s, pad, back);
            run(s, pad, 0..40, &[]);
        }
        look(&mut plain, &mut s, Shown::TopPage, None);
        for (s, pad) in [&mut plain, &mut s] {
            tap(s, pad, Buttons::DOWN);
            run(s, pad, 0..10, &[]);
            tap(s, pad, ok);
            run(s, pad, 0..60, &[]);
        }
        look(&mut plain, &mut s, Shown::TopPage, Some(Page::Board));
    }
}

/// Not a check: the example mod of `mods/desk-card` on the desktop, in either
/// corner.
#[test]
#[ignore = "pictures to look at, of PINEY_SHOTS"]
fn the_desk_card() {
    crate::test_mods::load();
    for disc in ["infection", "quarantine-jp"] {
        let Some(mut s) = session_on(disc, false, Some(empty_card())) else { continue };
        let mut pad = Pad::default();
        s.console("rule desk_card on");
        new_game(&mut s, &mut pad);
        settle(&mut s, &mut pad);
        run(&mut s, &mut pad, 0..425, &[]);
        if let Some(save) = s.save_mut() {
            save.set_i32(piney_data::save::by_id::spc_param(0) + offset::SPC_GOLD, 12_345);
        }
        for corner in ["lower", "upper"] {
            s.console(&format!("rule desk_card corner {corner}"));
            let f = frame(&mut s);
            keep(&s, &f, &format!("desk_card-{disc}-{corner}"));
        }
    }
}

/// Not a check: the example mod of `mods/foe-health` over three foes with a
/// third, two thirds and all of their HP, kept as `foe_health.png` in the
/// folder `PINEY_SHOTS` names.
#[test]
#[ignore = "a picture to look at, of PINEY_SHOTS"]
fn foe_health_in_a_field() {
    let Ok(dir) = std::env::var("PINEY_SHOTS") else { return };
    crate::test_mods::load();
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

/// What the painter was told of the last frame.
pub(super) fn told(s: &mut Session) -> ScreenDrawn {
    let Stage::Area(a) = &s.stage else { panic!("not in The World") };
    a.world().state().rules.state(PAINTER).expect("told").saved::<Option<ScreenDrawn>>().expect("told")
}

/// The page `menu` open, as from PERSONAL.
fn up(s: &mut Session, pad: &mut Pad, menu: i16) {
    let a = area_mut(s);
    // Equipment then begins with the piece worn.
    a.ui_mut().ctrl.first_time = 1;
    a.ui_mut().open_menu(menu);
    a.world_mut().wait_for_menu();
    until(s, pad, "no page", |s| menus(s).page().is_some() && menus(s).menu_status == 2);
    area_mut(s).ui_mut().ctrl.lists[menu as usize].prev = 0;
    down(s, pad, Buttons::NONE, 12);
}

/// Out of every menu.
fn leave(s: &mut Session, pad: &mut Pad) {
    let v = volume_of(&s.env.iso);
    for _ in 0..4 {
        down(s, pad, cancel(v), 1);
        down(s, pad, Buttons::NONE, 20);
    }
    until(s, pad, "the menus stay", plays);
}

/// On every disc a rule is told which of the game's pages is up, what its
/// cursor is on and whose page it is, and nothing once it is gone.
#[test]
fn a_page_is_told_with_what_its_cursor_is_on() {
    const PAGES: [(i16, Page, Option<i32>); 5] = [
        (4, Page::Skills, Some(0)),
        (5, Page::Items, Some(0)),
        (63, Page::Equipment, Some(0)),
        (3, Page::Chat, None),
        (12, Page::Options, None),
    ];
    for v in Volume::PLAYED {
        let disc = piney_data::pack::disc_name(v).trim_end_matches(".disc");
        let Some((mut s, _)) = field_with_party(disc, &[1, 10]) else { continue };
        painter(&mut s);
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        down(&mut s, &mut pad, Buttons::NONE, 3);
        let play = told(&mut s);
        assert_eq!((play.menu, play.page, play.on, play.whose), (false, None, None, None), "{disc}");
        for (menu, page, whose) in PAGES {
            up(&mut s, &mut pad, menu);
            let up = told(&mut s);
            assert_eq!((up.menu, up.page, up.whose), (true, Some(page), whose), "{disc}");
            let is_right = match page {
                Page::Skills => matches!(up.on, Some(Row::Skill(_))),
                Page::Items => matches!(up.on, Some(Row::Item { item, .. }) if item.count > 0),
                Page::Equipment => matches!(up.on, Some(Row::Item { item, .. }) if item.cat < 6),
                Page::Chat => up.on == Some(Row::Order(PartyOrder { to: None, order: Command::Skills })),
                _ => up.on.is_none(),
            };
            assert!(is_right, "{disc}: {page:?} on {:?}", up.on);
            leave(&mut s, &mut pad);
            down(&mut s, &mut pad, Buttons::NONE, 3);
            let play = told(&mut s);
            assert_eq!((play.page, play.on), (None, None), "{disc}: after {page:?}");
        }
        // A merchant's, by itself, and how many are asked for.
        shops::open(&mut s, &mut pad, 52, 1);
        let up = told(&mut s);
        let Some(Row::Item { item, .. }) = up.on else { panic!("{disc}: {:?}", up.on) };
        assert_eq!((up.page, up.whose, item.count), (Some(Page::Buy), None, 0), "{disc}");
        down(&mut s, &mut pad, confirm(v), 1);
        down(&mut s, &mut pad, Buttons::NONE, 12);
        assert_eq!((menus(&s).proccess, told(&mut s).on), (2, up.on), "{disc}: while it is counted");
    }
}

/// The page and the window at the foot are moved and hidden, all of them and
/// nothing beside them.
#[test]
fn a_page_is_moved_and_hidden() {
    for menu in [5, 63, 3] {
        let two = || Some((field_with_party("quarantine", &[1, 10])?.0, Pad::default()));
        let (Some(mut plain), Some(mut ruled)) = (two(), two()) else { return };
        painter(&mut ruled.0);
        for (s, pad) in [&mut plain, &mut ruled] {
            until(s, pad, "not in play", plays);
            up(s, pad, menu);
        }
        let mut both = |does: &str| {
            ruled.0.console(&format!("rule painter does {does}"));
            (frame(&mut plain.0), frame(&mut ruled.0))
        };
        let (a, b) = both("nothing");
        assert_eq!(differ(&a, &b).map(|d| d.len()), [0, 0], "menu {menu}");
        let (a, b) = both("moves_the_page");
        let [page, moved] = differ(&a, &b);
        assert!(page.len() > 20 && page.len() == moved.len(), "menu {menu}: {} {}", page.len(), moved.len());
        let by = PAGE_MOVED.map(|v| v as f32);
        assert!(page.iter().all(|p| moved.iter().any(|q| same(*q, *p, by))), "menu {menu}: not moved alike");
        let count = page.len();
        let (a, b) = both("hides_the_page");
        let [gone, new] = differ(&a, &b).map(|d| d.len());
        assert_eq!([gone, new], [count, 0], "menu {menu}");
    }
}

/// The example `mods/appraiser` at a merchant's and in a trade: nothing beside
/// what is no gear. `PINEY_SHOTS=DIR` keeps the pictures.
#[test]
fn the_appraiser_stands_beside_the_lists() {
    crate::test_mods::load();
    for disc in ["infection", "infection-jp", "quarantine"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        s.console("rule appraiser on");
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        let drawn = |s: &Session| menus(s).screen.over.len();
        // The shop's first page is weapons, of Kite's kind among them.
        let most = |s: &mut Session, pad: &mut Pad, menu| {
            (0..8)
                .map(|row| {
                    shops::open(s, pad, menu, row);
                    let n = drawn(s);
                    let f = frame(s);
                    keep(s, &f, &format!("appraiser-{disc}-{menu}-{row}"));
                    leave(s, pad);
                    n
                })
                .max()
        };
        assert!(most(&mut s, &mut pad, 52) > Some(2), "{disc}: nothing beside the wares");
        up(&mut s, &mut pad, 5);
        let on_gear = matches!(told_on(&s), Some(Row::Item { item, .. }) if item.cat < 10);
        assert_eq!(drawn(&s) > 0, on_gear, "{disc}: in the bag");
    }
}

fn told_on(s: &Session) -> Option<Row> {
    menus(s).under_cursor()
}
