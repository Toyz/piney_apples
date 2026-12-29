//! Not the game's: a mod's own pictures where the game has its icons
//! (docs/port/menus.md, docs/port/mods.md): beside the items' names on every
//! page that has one there, and a mail's sender. `PINEY_SHOTS=DIR` keeps
//! pictures.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Once};

use piney_data::png;
use piney_data::save::bag;
use piney_input::Buttons;
use piney_render::{Cmd, Frame, Packs, Pictures, Renderer, TexRef};
use piney_rules::hook::{HookKind, Item, ItemNamed};
use piney_rules::menu::Icon;
use piney_rules::{Action, Cx, Hook, MailText, Manifest, Note, Order, Rule, State};

use super::no_cheese as nc;
use super::own_menus::shot;
use super::quick_slots::{down, plays, until};
use super::ride::new_game_in_field;
use super::shops;
use super::town06::area_mut;
use super::*;
use crate::render::Kind;

const PAINTER: &str = "icon_painter";
pub(super) const FLASK: &str = "flask";
const SAGE: &str = "sage";

/// Every item has the picture [`FLASK`] but the tools, which have the
/// potions' of the game's; and two mails come with senders of their own, the
/// second's picture nobody has.
struct Painter;

static MANIFEST: Manifest = Manifest {
    id: PAINTER,
    name: "Icon painter",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ItemNamed, HookKind::DesktopEntered],
    settings: &[],
};

impl Rule for Painter {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, _: &mut State) -> Vec<Action> {
        match hook {
            Hook::ItemNamed(ItemNamed { item: Item { cat: 13, .. }, .. }) => vec![Action::Icon(Icon::Item(10))],
            Hook::ItemNamed(_) => vec![Action::Icon(Icon::Picture(FLASK.into()))],
            Hook::DesktopEntered(e) if e.first => [SAGE, "nobody's"].map(letter).into(),
            _ => Vec::new(),
        }
    }
}

fn letter(picture: &str) -> Action {
    let lines = vec![String::new(), "A line.".into()];
    let mail = MailText {
        title: "A letter".into(),
        from: picture.into(),
        photo: 18,
        picture: Some(picture.into()),
        lines,
        replies: Vec::new(),
    };
    Action::Deliver { key: picture.into(), mail, read: false, order: Order::Last }
}

fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Painter).expect("the toy rule"));
}

/// The places of a frame's pictures `which` has, sorted.
fn at(f: &Frame, which: impl Fn(&TexRef, f32) -> bool) -> Vec<[i32; 4]> {
    let place = |c: &Cmd| {
        let Cmd::Prim(p) = c else { return None };
        let least = |of: fn(&piney_render::Vertex) -> f32| p.verts.iter().map(of).fold(f32::MAX, f32::min);
        let most = |of: fn(&piney_render::Vertex) -> f32| p.verts.iter().map(of).fold(f32::MIN, f32::max);
        let tex = p.state.texture.as_ref()?;
        let placed = [least(|v| v.x), least(|v| v.y), most(|v| v.x), most(|v| v.y)];
        which(&tex.tex, least(|v| v.v)).then_some(placed.map(|v| v as i32))
    };
    let mut all: Vec<_> = f.cmds.iter().filter_map(place).collect();
    all.sort_unstable();
    all
}

/// The items' icons of the game's: their two rows of cells on the menus'
/// sheet, 288 to 320 of 512 from its top, which is its last row.
pub(super) fn icons(f: &Frame) -> Vec<[i32; 4]> {
    let all = at(f, |t, v| matches!(t, TexRef::Ccs { file, .. } if file == "xwindow") && (190.0..210.0).contains(&v));
    // The cursor is on them too, and larger.
    all.into_iter().filter(|[l, t, r, b]| (r - l, b - t) == (14, 16)).collect()
}

pub(super) fn flasks(f: &Frame) -> Vec<[i32; 4]> {
    at(f, |t, _| matches!(t, TexRef::Picture { name, .. } if name == FLASK))
}

#[test]
fn a_rules_picture_is_where_the_game_has_its_icon() {
    register();
    for disc in ["infection", "infection-jp", "quarantine", "outbreak-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let mut pad = Pad::default();
        until(&mut s, &mut pad, "not in play", plays);
        let order = ride::area(&s).ui().texts().pers.category_order;
        let state = nc::world_mut(&mut s).state_mut();
        // One of many kinds in the bag and at Elf's Haven.
        for k in 0..40 {
            bag::del_item(&mut state.save, 0, 10, k, 99);
        }
        for (cat, id) in [(10, 0), (11, 0), (12, 0), (13, 0), (14, 0), (0, 3), (6, 1)] {
            bag::add_item(&mut state.save, &order, 0, cat, id, 1);
            bag::add_pl_item(&mut state.save, &order, cat, id, 1);
        }
        for (page, name) in [(5, "items"), (8, "status"), (63, "equipment"), (51, "sell"), (52, "buy"), (54, "store")] {
            s.console("rule icon_painter off");
            if page > 50 && page < 60 {
                shops::open(&mut s, &mut pad, page, 0);
            } else {
                open_page(&mut s, &mut pad, page);
            }
            down(&mut s, &mut pad, Buttons::NONE, 40);
            let game = s.step(&Pad::default());
            assert!(!icons(&game).is_empty() && flasks(&game).is_empty(), "{disc}, {name}: the game's own");
            s.console("rule icon_painter on");
            down(&mut s, &mut pad, Buttons::NONE, 1);
            let own = s.step(&Pad::default());
            shot(&mut s, &format!("{disc}-icons-{name}"));
            let mut both = [icons(&own), flasks(&own)].concat();
            both.sort_unstable();
            assert_eq!(both, icons(&game), "{disc}, {name}");
            assert!(!flasks(&own).is_empty(), "{disc}, {name}: none of the mod's");
            if name == "items" {
                assert!(icons(&own).len() >= 2, "{disc}: the wire and the orb");
            }
            area_mut(&mut s).ui_mut().open_menu(-1);
            down(&mut s, &mut pad, Buttons::NONE, 60);
        }
        s.console("rule icon_painter off");
    }
}

/// A page open by itself, whatever step it stands at.
pub(super) fn open_page(s: &mut Session, pad: &mut Pad, page: i16) {
    area_mut(s).ui_mut().open_menu(page);
    area_mut(s).world_mut().wait_for_menu();
    until(s, pad, "no page", |s| {
        let m = quick_slots::menus(s);
        m.menu == page && m.menu_status == 2
    });
}

/// A line at the side has a picture of its own before its text, and a long
/// one only before the first line.
#[test]
fn a_note_has_a_picture() {
    let Some((mut s, _)) = new_game_in_field("infection") else { return };
    let mut pad = Pad::default();
    until(&mut s, &mut pad, "not in play", plays);
    let long = "Someone has left a letter for you at the foot of the old tree by the water.";
    nc::world_mut(&mut s)
        .state_mut()
        .rules
        .write(Note::Pictured { icon: Icon::Picture(FLASK.into()), text: long.into() });
    down(&mut s, &mut pad, Buttons::NONE, 20);
    assert_eq!(flasks(&s.step(&Pad::default())).len(), 1);
    shot(&mut s, "note-picture");
}

/// A folder of the mod's own with one picture, gone at the end.
struct Folder(PathBuf);

impl Folder {
    /// [`SAGE`] red above and blue below.
    fn new() -> Folder {
        let dir = std::env::temp_dir().join(format!("piney-own-icons-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let rgba = [[255, 0, 0, 255], [0, 0, 255, 255]].map(|c: [u8; 4]| c.repeat(30 * 16)).concat();
        std::fs::write(dir.join(format!("{SAGE}.png")), png::encode(30, 32, &rgba)).unwrap();
        Folder(dir)
    }

    fn pictures(&self) -> Pictures {
        Pictures { packs: Arc::new(Packs::of([self.0.as_path()])), waits: true, ..Pictures::default() }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The box around the pixels of `rgba` that are `like`, 512 across, and how
/// many they are.
fn box_of(rgba: &[u8], like: impl Fn([u8; 3]) -> bool) -> ([usize; 4], usize) {
    let mut found = ([usize::MAX, usize::MAX, 0, 0], 0);
    for (i, _) in rgba.as_chunks::<4>().0.iter().enumerate().filter(|(_, p)| like([p[0], p[1], p[2]])) {
        let (x, y) = (i % 512, i / 512);
        let ([l, t, r, b], n) = found;
        found = ([l.min(x), t.min(y), r.max(x), b.max(y)], n + 1);
    }
    found
}

/// On the desktop: the sender's picture is where the game has the photo, the
/// right way up; and where no mod has one of that name the photo of nobody
/// is, as though none had been asked for.
#[test]
fn a_mails_sender_is_a_mods_picture() {
    register();
    let folder = Folder::new();
    for disc in ["infection", "quarantine-jp"] {
        let Some(mut s) = session_on(disc, true, Some(empty_card())) else { continue };
        s.console("rule icon_painter on");
        let mut pad = Pad::default();
        new_game(&mut s, &mut pad);
        settle(&mut s, &mut pad);
        for (key, frame) in mails_open(&mut s) {
            let name = if key == SAGE { "own" } else { "none" };
            for kind in [Kind::Classic, Kind::Modern] {
                let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
                let gs = gs.as_mut();
                gs.set_pictures(folder.pictures());
                let own = drawn(gs, &frame, &format!("{disc}-mail-{name}-{kind:?}"));
                gs.set_pictures(Pictures::default());
                let without = drawn(gs, &frame, &format!("{disc}-mail-{name}-{kind:?}-without"));
                if name == "none" {
                    assert!(own == without, "{disc}, {kind:?}");
                    continue;
                }
                let (red, reds) = box_of(&own, |[r, g, b]| r > 200 && g < 40 && b < 40);
                let (blue, blues) = box_of(&own, |[r, g, b]| b > 200 && g < 40 && r < 40);
                println!("{disc}, {kind:?}: red {red:?} {reds}, blue {blue:?} {blues}");
                assert!(reds > 1000 && blues > 1000, "{disc}, {kind:?}: {reds}, {blues}");
                assert!(red[3] <= blue[1] + 1 && red[0].abs_diff(blue[0]) < 2 && red[2].abs_diff(blue[2]) < 2);
                let changed = own.as_chunks::<4>().0.iter().zip(without.as_chunks::<4>().0);
                let outside = changed.enumerate().filter(|(i, (a, b))| {
                    let (x, y) = (i % 512, i / 512);
                    a != b && !((red[0] - 1..=red[2] + 1).contains(&x) && (red[1] - 1..=blue[3] + 1).contains(&y))
                });
                assert_eq!(outside.count(), 0, "{disc}, {kind:?}: beside the photo");
            }
        }
    }
}

/// Each of the rule's mails read, by its key: the frame with it open and its
/// photo all there.
fn mails_open(s: &mut Session) -> Vec<(String, Frame)> {
    let mut left = rules::desktop_state(s).rules.state(PAINTER).unwrap().mails().to_vec();
    let mut out = Vec::new();
    let mut pad = Pad::default();
    let v = volume_of(&s.env.iso);
    for f in 0..20_000 {
        let Stage::Desktop(d) = &s.stage else { panic!("left the desktop: {}", Mode::title(s)) };
        let open = d.desktop().and_then(|d| d.mailer().open_mail());
        let mut raw = desktop_player(d, f);
        // The player's OK and cancel are America's.
        raw.buttons = match raw.buttons {
            Buttons::CROSS => confirm(v),
            Buttons::CIRCLE => cancel(v),
            other => other,
        };
        if let Some(i) = left.iter().position(|m| Some(usize::from(m.slot)) == open) {
            let mut frame = Frame::new();
            for _ in 0..40 {
                pad.read(&ride::raw(Buttons::NONE, 128));
                frame = s.step(&pad);
                s.take_events();
            }
            out.push((left.remove(i).key, frame));
        }
        if left.is_empty() {
            break;
        }
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
    }
    assert!(left.is_empty(), "not read: {left:?}");
    out
}

fn drawn(gs: &mut dyn Renderer, frame: &Frame, name: &str) -> Vec<u8> {
    gs.render(&Frame::new());
    gs.render(frame);
    let (w, h) = gs.target_size();
    let rgba = gs.read_back();
    if let Ok(dir) = std::env::var("PINEY_SHOTS") {
        std::fs::write(Path::new(&dir).join(format!("{name}.png")), png::encode(w, h, &rgba)).unwrap();
    }
    rgba
}
