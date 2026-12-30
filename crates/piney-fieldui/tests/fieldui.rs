//! The field UI against Infection's disc: the tables it reads, and the
//! PERSONAL, Skills, Items, TARGET and CHAT menus driven by pad input the
//! way the runtime drives them. Skipped when the disc image is not
//! extracted; set PINEY_ISO to point at it elsewhere.
//!
//! The frame-by-frame checks against the game's own code (every state,
//! packet, text and sound) are in tools/test_fieldui_rs.py.

use std::path::PathBuf;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_desktop::SaveState;
use piney_fieldui::items::{self, Item};
use piney_fieldui::{CharInfo, FieldUi, Request, World};
use piney_input::{Buttons, Pad};

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    p.exists().then_some(p)
}

fn member(handle: u32, id: i16, sp: i16, name: &[u8]) -> CharInfo {
    CharInfo {
        handle,
        types: 1,
        id,
        name: name.to_vec(),
        hp: 100,
        sp,
        max_hp: 100,
        max_sp: 80,
        attribute: -1,
        width: 40.0,
        in_view: true,
        ..CharInfo::default()
    }
}

struct Run {
    ui: FieldUi,
    world: World,
    save: SaveState,
    count: u32,
    requests: Vec<Request>,
}

impl Run {
    /// Kite and Orca in a field battle, a goblin in reach.
    fn new() -> Option<Run> {
        let mut iso = Iso::open(iso_path()?).unwrap();
        let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let ui = FieldUi::new(&mut iso, &archive).unwrap();
        let mut world = World { boss_entry: -1, party_id: [0, 2, -1], ..World::default() };
        world.game.status = 5;
        world.game.area = 1;
        world.game.in_battle = 1;
        world.party[0] = Some(member(0x100, 0, 60, b"Kite"));
        world.party[1] = Some(member(0x101, 2, 50, b"Orca"));
        let goblin = CharInfo {
            handle: 0x300,
            types: 0x20,
            id: 10,
            name: b"Goblin".to_vec(),
            hp: 40,
            max_hp: 80,
            cmnd_dist: 300.0,
            width: 50.0,
            in_view: true,
            bar_res: 1,
            attribute: -1,
            ..CharInfo::default()
        };
        world.sorted.push(goblin.clone());
        world.ene_chain.push(goblin);
        let mut save = SaveState::fresh();
        // Saber Dance and Tiger Claws; three Health Drinks.
        for k in 0..20 {
            let v = [6i16, 7].get(k).copied().unwrap_or(-1);
            save.save.set_i16(items::SKILL_LIST + 2 * k, v);
        }
        for k in 0..40 {
            let at = items::ITEM_LIST + 4 * k;
            let (id, cat, num) = if k == 0 { (0, 10, 3) } else { (-1, -1, 0) };
            save.save.set_i16(at, id);
            save.save.set_u8(at + 2, cat as u8);
            save.save.set_u8(at + 3, num as u8);
        }
        Some(Run { ui, world, save, count: 0, requests: Vec::new() })
    }

    fn step(&mut self, push: Buttons, repeat: Buttons) -> piney_render::Frame {
        self.count += 1;
        let pad = Pad { push, repeat, ..Pad::default() };
        let f = self.ui.step(&pad, &self.world, &mut self.save, self.count);
        for r in self.ui.take_requests() {
            // What the runtime does with the target changes.
            match r {
                Request::Target(h) => {
                    let c = self.world.sorted.iter().chain(self.world.party.iter().flatten()).find(|c| c.handle == h);
                    self.world.target_prev = self.world.target.take();
                    self.world.target = c.cloned();
                }
                Request::TargetClear if self.world.target.is_some() => {
                    self.world.target_prev = self.world.target.take();
                }
                _ => {}
            }
            self.requests.push(r);
        }
        f
    }

    fn idle(&mut self, n: usize) {
        for _ in 0..n {
            self.step(Buttons::NONE, Buttons::NONE);
        }
    }

    fn press(&mut self, b: Buttons) {
        self.step(b, Buttons::NONE);
        self.idle(12);
    }

    fn menu(&self) -> i32 {
        self.ui.menu_type()
    }
}

#[test]
fn tables_from_the_disc() {
    let Some(r) = Run::new() else { return };
    let t = r.ui.texts();
    assert_eq!(t.lists.len(), 89);
    // PERSONAL in a field: Skills, Items, Key Items, Discard, Status,
    // Equipment, Area Information, Gate Out.
    assert_eq!(t.lists[1].items, [4, 5, 6, 7, 8, 63, 87, 10]);
    // The menus the events open.
    assert_eq!(t.lists[75].items, [4, 5, 6, 7, 8, 63, 76, 11]);
    assert_eq!(t.lists[80].items[0], 81);
    let s = &t.items;
    assert_eq!(s.skills.len(), piney_battle::tables::SKILLS);
    assert_eq!((s.skills[2].cost, s.skills[2].target_type, s.skills[2].kind), (10, 0xe0, 2));
    assert_eq!(s.skills[180].target_type & 3, 2);
    assert_eq!(s.pages, [-1, 11, 12, 14, -2]);
    assert_eq!(s.items.len(), 16);
    assert_eq!(s.item(10, 0).map(|p| p.skill), Some(150));
    assert_eq!(s.item_icon(10), 14);
    assert_eq!(t.skill_tags.len(), 6);
    assert_eq!(t.item_help.len(), 10);
    assert_eq!(t.virus_col.len(), 6);
    assert_eq!(t.bt_chat_act, [0, 16, 17, 18, 15, 13, 14, 19, 7, 8, 9, 10]);
    assert_eq!(t.town_chat_act, [9, 12]);
    assert_eq!(t.char_names.len(), 18);
    assert_eq!(t.char_names[2], b"Orca");
    assert!(t.tutorial.contains_key(&2) && t.tutorial_parody.contains_key(&4));
}

#[test]
fn a_skill_on_the_goblin() {
    let Some(mut r) = Run::new() else { return };
    r.idle(2);
    r.ui.open_menu(1);
    r.idle(12);
    assert_eq!(r.menu(), 1);
    r.press(Buttons::CROSS);
    assert_eq!(r.menu(), 4, "Skills");
    r.press(Buttons::CROSS);
    assert_eq!(r.menu(), 65, "TARGET");
    assert_eq!(r.world.target.as_ref().map(|c| c.handle), Some(0x300));
    r.step(Buttons::CROSS, Buttons::NONE);
    assert!(r.requests.contains(&Request::Skill { target: 0x300, skill: 6 }));
    r.idle(20);
    assert_eq!(r.menu(), -1, "shut after the skill");
    assert!(r.requests.contains(&Request::WakeAll));
}

/// An area skill (`type` 0x6000) chosen on the goblin at (1000, 0): the
/// small squares (`subTarget`, drawn at 0x0051f3d8) its other targets
/// get. Beside Kite at the origin stands a goblin at (0, 300), beside the
/// target one at (1000, 300); a third, far off, moves out of reach after.
fn area_marks(skill: i16) -> Option<[Vec<(f32, f32)>; 2]> {
    use piney_fieldui::ctrl::Draw;
    use piney_fieldui::spr::Obj;
    let mut r = Run::new()?;
    for k in 0..20 {
        r.save.save.set_i16(items::SKILL_LIST + 2 * k, if k == 0 { skill } else { -1 });
    }
    let goblin = |handle: u32, x: f32, y: f32, tag: (i32, i32)| CharInfo {
        handle,
        types: 0x20,
        width: 50.0,
        pos_p: [x, y, 0.0],
        tag: Some(tag),
        ..CharInfo::default()
    };
    let t = &mut r.world.ene_chain[0];
    t.pos_p = [1000.0, 0.0, 0.0];
    t.tag = Some((200, 150));
    r.world.sorted[0] = t.clone();
    r.world.ene_chain.push(goblin(0x301, 0.0, 300.0, (100, 150)));
    r.world.ene_chain.push(goblin(0x302, 1000.0, 300.0, (300, 150)));
    let marks = |r: &Run| -> Vec<(f32, f32)> {
        let packets = r.ui.draws().iter().filter_map(|d| match d {
            Draw::Send(p) => Some(p),
            _ => None,
        });
        packets
            .flatten()
            .filter(|p| p.obj == Obj::TargetCursol && p.su == 24 && p.rot == 0.0)
            .map(|p| (p.dx, p.dy))
            .collect()
    };
    r.idle(2);
    r.ui.open_menu(1);
    r.idle(12);
    r.press(Buttons::CROSS);
    assert_eq!(r.menu(), 4, "Skills");
    // The skill's page.
    for _ in 0..6 {
        let l = r.ui.ctrl.list();
        if items::skill_list(&r.ui.texts().items, &r.save, 0, i32::from(l.page))[0] == skill {
            break;
        }
        r.step(Buttons::NONE, Buttons::RIGHT);
        r.idle(4);
    }
    r.press(Buttons::CROSS);
    assert_eq!(r.menu(), 65, "TARGET");
    assert_eq!(r.world.target.as_ref().map(|c| c.handle), Some(0x300));
    let near = marks(&r);
    for c in &mut r.world.ene_chain[1..] {
        c.pos_p[1] = 3000.0;
    }
    r.idle(1);
    Some([near, marks(&r)])
}

/// Issue #6. Tiger Claws (skill 7, type 0x2801, range 400) strikes about
/// Kite (bit 0x2000): the goblin beside him is marked. An attack spell
/// (skill 193, type 0xc106, range 400) strikes about its target (bit
/// 0x4000 alone): the goblin beside the target. Out of reach, no mark.
#[test]
fn an_area_skill_marks_its_other_targets() {
    let Some([art, gone]) = area_marks(7) else { return };
    assert_eq!(art, [(100.0, 150.0)], "about Kite");
    assert_eq!(gone, []);
    let Some([spell, gone]) = area_marks(193) else { return };
    assert_eq!(spell, [(300.0, 150.0)], "about the target");
    assert_eq!(gone, []);
}

#[test]
fn a_health_drink_on_orca() {
    let Some(mut r) = Run::new() else { return };
    r.idle(2);
    r.ui.open_menu(1);
    r.idle(12);
    r.step(Buttons::NONE, Buttons::DOWN);
    r.idle(4);
    r.press(Buttons::CROSS);
    assert_eq!(r.menu(), 5, "Items");
    r.press(Buttons::CROSS);
    assert_eq!(r.menu(), 65, "TARGET");
    r.step(Buttons::NONE, Buttons::DOWN);
    r.idle(4);
    r.step(Buttons::CROSS, Buttons::NONE);
    assert!(r.requests.contains(&Request::UseItem { target: 0x101, code: 0xa0000 }));
    assert_eq!(items::save_item(&r.save, 0, 0), Item { id: 0, cat: 10, num: 2 });
}

#[test]
fn chat_orders_the_party() {
    let Some(mut r) = Run::new() else { return };
    r.idle(2);
    r.ui.open_menu(3);
    r.idle(12);
    assert_eq!(r.menu(), 3);
    r.step(Buttons::CROSS, Buttons::NONE);
    assert!(r.requests.contains(&Request::ChatCmd { member: 0x101, cmd: 0 }));
    assert!(r.requests.iter().any(|q| matches!(q, Request::OpenChat(t) if !t.is_empty())));
    r.idle(8);
    assert_eq!(r.menu(), -1);
}

#[test]
fn frames_draw_the_hud() {
    let Some(mut r) = Run::new() else { return };
    r.idle(2);
    r.ui.open_menu(1);
    r.idle(6);
    let f = r.step(Buttons::NONE, Buttons::NONE);
    assert!(!f.cmds.is_empty(), "the menu layer draws");
}

#[test]
fn gate_and_item_tables_from_the_disc() {
    let Some(r) = Run::new() else { return };
    let t = r.ui.texts();
    // The twelve word tables, 305 words.
    assert_eq!(t.words.words.len(), 305);
    assert!(!t.words.events.is_empty());
    assert_eq!(t.gate_help.len(), 5);
    assert_eq!(t.get_item_str[0], b"You now have ");
    assert_eq!(t.area_items.box_list.len(), 30);
    assert!(t.area_items.box_list.iter().chain(&t.area_items.suka).all(|l| l.len() == 130));
    assert_eq!(t.status_class.len(), 6);
}

/// Kite and Orca in Mac Anu at the Chaos Gate, three words of each part
/// held.
fn at_the_gate(r: &mut Run) {
    let gate = CharInfo { handle: 0x500, types: 0x2000, id: 16, name: b"Chaos Gate".to_vec(), ..CharInfo::default() };
    r.world.game.area = 0;
    r.world.game.in_battle = 0;
    r.world.sorted.clear();
    r.world.target = Some(gate);
    r.world.area_codes = [(-1, -1); 16];
    r.save.save.set_i32(0x523c, 0x0C00_6006);
}

#[test]
fn the_gate_warps_the_party() {
    let Some(mut r) = Run::new() else { return };
    at_the_gate(&mut r);
    r.idle(2);
    r.ui.ctrl.first_time = 1;
    r.ui.open_menu(28);
    r.idle(12);
    assert_eq!(r.menu(), 28);
    assert!(r.requests.contains(&Request::Affect { target: 0x500, kind: 11 }));
    // Random, then Warp.
    r.press(Buttons::CROSS);
    assert_eq!(r.menu(), 57);
    r.press(Buttons::CROSS);
    r.idle(220);
    assert!(r.requests.contains(&Request::TransferOut(0x100)));
    assert!(r.requests.contains(&Request::TransferOut(0x101)));
    let ids = r.requests.iter().find_map(|q| if let Request::GoToArea(w) = q { Some(*w) } else { None });
    let ids = ids.expect("the area change");
    let words = &r.ui.texts().words;
    for (slot, id) in ids.iter().enumerate() {
        assert_eq!(words.part(*id), slot as i32, "word {id} in part {slot}");
    }
    assert!(r.requests.contains(&Request::DeleteNoPartyMember));
}

#[test]
fn the_party_tutorial_adds_orca() {
    let Some(mut r) = Run::new() else { return };
    r.world.party[1] = None;
    r.world.party_id = [0, -1, -1];
    r.world.game.in_battle = 0;
    r.save.save.set_i32(0x2220, 0b101);
    r.idle(2);
    r.ui.open_menu(75);
    r.idle(12);
    r.press(Buttons::TRIANGLE);
    for _ in 0..6 {
        r.step(Buttons::NONE, Buttons::DOWN);
        r.idle(4);
    }
    r.press(Buttons::CROSS);
    assert_eq!(r.menu(), 76);
    for _ in 0..40 {
        if r.menu() == -1 {
            break;
        }
        r.step(Buttons::CROSS, Buttons::NONE);
        r.idle(8);
        if r.requests.contains(&Request::AddMember(2)) && r.world.party[1].is_none() {
            // What the runtime does: Orca made and in slot 1.
            r.world.party[1] = Some(member(0x101, 2, 50, b"Orca"));
            r.world.party_id[1] = 2;
        }
    }
    assert!(r.requests.contains(&Request::AddMember(2)));
    assert_eq!(r.menu(), -1);
}

#[test]
fn the_box_tutorial_gives_its_item() {
    let Some(mut r) = Run::new() else { return };
    r.world.game.in_battle = 0;
    r.world.sorted.clear();
    r.world.target = Some(CharInfo { handle: 0x600, types: 0x4000, item: 0xa0001, ..CharInfo::default() });
    r.idle(2);
    r.ui.open_menu(84);
    r.idle(12);
    for _ in 0..20 {
        if r.menu() == -1 {
            break;
        }
        r.step(Buttons::CROSS, Buttons::NONE);
        r.idle(8);
    }
    assert!(r.requests.contains(&Request::Affect { target: 0x600, kind: 11 }));
    assert_eq!(items::save_item(&r.save, 0, 1), Item { id: 1, cat: 10, num: 1 });
    assert_eq!(r.save.save.i16(0x7440), 1, "itemBoxCount");
}

/// The book's background packets in the last step's drawing.
fn book_backgrounds(ui: &FieldUi) -> usize {
    ui.draws()
        .iter()
        .map(|d| match d {
            piney_fieldui::ctrl::Draw::Send(ps) => {
                ps.iter().filter(|p| p.obj == piney_fieldui::spr::Obj::BookBg).count()
            }
            _ => 0,
        })
        .sum()
}

/// Not the game's: a Ryu Book is drawn exactly once on every frame of a
/// reward. Book I with its first reward due (15 areas visited, past 10),
/// its windows dismissed with OK: the game draws the book twice as a reward
/// starts and not at all as one ends (the user's flicker; the harness's
/// `test_book_1`, `as_the_game`, keeps that), the port once each frame.
#[test]
fn a_ryu_book_reward_draws_the_book_once_a_frame() {
    let Some(mut r) = Run::new() else { return };
    r.world.game.in_battle = 0;
    r.save.save.set_i16(0x6862, 15);
    r.ui.start_book(0);
    let (mut open, mut counts, mut stream) = (0, Vec::new(), None);
    for f in 0..400u32 {
        let push = if open > 0 && f % 20 == 0 { Buttons::CROSS } else { Buttons::NONE };
        r.step(push, Buttons::NONE);
        if stream.is_none() && r.requests.iter().any(|q| matches!(q, Request::BookStream(Some(_)))) {
            stream = Some(f);
        }
        if stream.is_some_and(|s| f == s + 4) {
            r.ui.book_stream_done();
        }
        // From the frame after `BOOK::BOOK`, whose loop draws first after
        // its breath.
        let pages = r.ui.ctrl.book.as_ref().is_some_and(|t| t.book.is_some());
        if pages {
            open += 1;
            if open > 1 {
                counts.push((f, book_backgrounds(&r.ui)));
            }
        }
    }
    assert!(open > 100, "the book never opened ({open} frames)");
    let given = r.save.save.u8(0x685d);
    assert!(given > 0, "no reward given");
    let odd: Vec<_> = counts.iter().filter(|&&(_, n)| n != 1).collect();
    assert!(odd.is_empty(), "frames without exactly one book: {odd:?}");
}

/// The sprite primitives of a frame: (min x, min y, max x, max y).
fn sprite_boxes(f: &piney_render::Frame) -> Vec<[f32; 4]> {
    f.cmds
        .iter()
        .filter_map(|c| match c {
            piney_render::Cmd::Prim(p) if !p.verts.is_empty() => {
                Some(p.verts.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, v| {
                    [b[0].min(v.x), b[1].min(v.y), b[2].max(v.x), b[3].max(v.y)]
                }))
            }
            _ => None,
        })
        .collect()
}

/// Not the game's: `hud_scale` 0.5 draws the party panels at half their
/// size in the screen's bottom left corner, the same primitives in the
/// same order; at 1 the frame is the game's, unchanged.
#[test]
fn the_hud_scale_shrinks_the_panels_into_their_corner() {
    let Some(mut r) = Run::new() else { return };
    // Out of battle: the battle band scrolls.
    r.world.game.in_battle = 0;
    r.idle(30);
    let full = sprite_boxes(&r.step(Buttons::NONE, Buttons::NONE));
    let again = sprite_boxes(&r.step(Buttons::NONE, Buttons::NONE));
    assert_eq!(full, again, "the HUD stands still");
    r.ui.hud_scale = 0.5;
    let half = sprite_boxes(&r.step(Buttons::NONE, Buttons::NONE));
    assert_eq!(full.len(), half.len());
    // The panels: everything wholly in the lower left quarter.
    let mut panels = 0;
    for (a, b) in full.iter().zip(&half) {
        if a[0] >= 0.0 && a[2] <= 256.0 && a[1] >= 300.0 {
            panels += 1;
            let (wa, wb) = (a[2] - a[0], b[2] - b[0]);
            assert!((wb - wa / 2.0).abs() <= 1.0, "width {wa} -> {wb}");
            assert!(b[0] <= a[0] && b[1] >= a[1], "{a:?} -> {b:?}: not toward the corner");
        }
    }
    assert!(panels > 10, "only {panels} panel primitives");
    r.ui.hud_scale = 1.0;
    assert_eq!(sprite_boxes(&r.step(Buttons::NONE, Buttons::NONE)), full);
}

/// Not the game's: on a picture 85 columns wider at each side the party's
/// panels stand in its corner, 85 to the left, and nothing changes size.
#[test]
fn a_wider_picture_has_the_panels_in_its_corner() {
    let Some(mut r) = Run::new() else { return };
    r.world.game.in_battle = 0;
    r.idle(30);
    let game = sprite_boxes(&r.step(Buttons::NONE, Buttons::NONE));
    r.ui.ctrl.margin = 85;
    let wide = sprite_boxes(&r.step(Buttons::NONE, Buttons::NONE));
    assert_eq!(game.len(), wide.len());
    let moved = |a: &[f32; 4]| [a[0] - 85.0, a[1], a[2] - 85.0, a[3]];
    let panels = game.iter().zip(&wide).filter(|(a, _)| a[1] >= 300.0);
    assert!(panels.clone().count() > 10);
    for (a, b) in panels {
        assert_eq!(*b, moved(a));
    }
    r.ui.ctrl.margin = 0;
    assert_eq!(sprite_boxes(&r.step(Buttons::NONE, Buttons::NONE)), game);
}

/// Not the game's: the target's plate is the head of an open menu's list,
/// so a wider picture and a smaller HUD both leave it where the list is;
/// the list shut, it goes to its corner.
#[test]
fn the_target_s_plate_stays_with_an_open_list() {
    let plate = |list: bool, margin: u16, scale: f32| {
        let mut r = Run::new()?;
        r.world.game.in_battle = 0;
        r.world.target = r.world.party[1].clone();
        (r.ui.ctrl.margin, r.ui.hud_scale) = (margin, scale);
        r.idle(2);
        if list {
            r.ui.open_menu(1);
            r.idle(12);
            r.step(Buttons::NONE, Buttons::DOWN);
            r.idle(4);
            r.press(Buttons::CROSS);
            r.press(Buttons::CROSS);
            assert_eq!(r.menu(), 65, "TARGET");
            r.step(Buttons::NONE, Buttons::DOWN);
        }
        r.idle(12);
        let boxes = sprite_boxes(&r.step(Buttons::NONE, Buttons::NONE));
        // What stands where the plate does, a list's window with it (the
        // enemy's bar is just above).
        let near = |b: &&[f32; 4]| b[1] >= 96.0 && b[3] <= 224.0 && b[2] <= 230.0;
        Some(boxes.iter().filter(near).copied().collect::<Vec<_>>())
    };
    let Some(game) = plate(true, 0, 1.0) else { return };
    assert!(game.len() > 10, "{game:?}");
    assert_eq!(plate(true, 85, 1.0).unwrap(), game);
    assert_eq!(plate(true, 0, 0.5).unwrap(), game);
    let shut = plate(false, 0, 1.0).unwrap();
    assert!(!shut.is_empty());
    let left: Vec<_> = shut.iter().map(|b| [b[0] - 85.0, b[1], b[2] - 85.0, b[3]]).collect();
    assert_eq!(plate(false, 85, 1.0).unwrap(), left);
}

/// One step of keys: pushed, then repeated.
type Push = (Buttons, Buttons);
const DOWN: Push = (Buttons::NONE, Buttons::DOWN);
const OK: Push = (Buttons::CROSS, Buttons::NONE);
const LEFT_TAB: Push = (Buttons::NONE, Buttons::L1);
/// The field menu's way to Items, Status and Equipment, and their numbers.
const ITEMS_PAGE: (&[Push], i32) = (&[DOWN, OK, LEFT_TAB], 5);
const STATUS_PAGE: (&[Push], i32) = (&[DOWN, DOWN, DOWN, DOWN, OK], 8);
const EQUIPMENT_PAGE: (&[Push], i32) = (&[DOWN, DOWN, DOWN, DOWN, DOWN, OK], 63);
const BETTER: [u8; 3] = [72, 128, 72];
const WORSE: [u8; 3] = [128, 80, 16];

/// `page` under the rules' `lines`, Kite wearing `knives` and nothing on his
/// head, Orca sword 9, with `bag` in the bag; None with no disc.
fn hints_page(lines: &[&str], knives: i16, bag: &[(u8, i16)], page: (&[Push], i32)) -> Option<piney_render::Frame> {
    use piney_fieldui::menus::status::{SPC_EQUIPMENT, SPC_PARAM, SPC_SIZE};
    let mut r = Run::new()?;
    r.world.game.in_battle = 0;
    for (id, worn) in [(0, [-1, 0, 0, 0, knives]), (2, [0, 0, 0, 0, 9])] {
        for (k, v) in worn.into_iter().enumerate() {
            r.save.save.set_i16(SPC_PARAM + id * SPC_SIZE + SPC_EQUIPMENT + 2 * k, v);
        }
    }
    for (k, &(cat, id)) in bag.iter().enumerate() {
        let at = items::ITEM_LIST + 4 * k;
        r.save.save.set_i16(at, id);
        r.save.save.set_u8(at + 2, cat);
        r.save.save.set_u8(at + 3, 1);
    }
    let mut rules = piney_rules::Config::default();
    for l in lines {
        rules.apply_line(&format!("rule upgrade_hints {l}")).unwrap();
    }
    r.save.rules.configure(&rules);
    r.idle(2);
    r.ui.open_menu(1);
    r.idle(12);
    for &(push, repeat) in page.0 {
        r.step(push, repeat);
        r.idle(12);
    }
    assert_eq!(r.menu(), page.1);
    Some(r.step(Buttons::NONE, Buttons::NONE))
}

/// The names the rule colours on a page: how far down each is, and its
/// colour. Nothing else of the page changes.
fn hinted(lines: &[&str], knives: i16, bag: &[(u8, i16)], page: (&[Push], i32)) -> Option<Vec<(f32, [u8; 3])>> {
    Some(recoloured(&hints_page(&[], knives, bag, page)?, &hints_page(lines, knives, bag, page)?))
}

/// What `on` draws in another colour than `off`: how far down each is, and
/// its colour. All else has to be the same.
fn recoloured(off: &piney_render::Frame, on: &piney_render::Frame) -> Vec<(f32, [u8; 3])> {
    assert_eq!(off.cmds.len(), on.cmds.len());
    let changed = off.cmds.iter().zip(&on.cmds).filter(|(a, b)| a != b).map(|(a, b)| {
        let (piney_render::Cmd::Prim(a), piney_render::Cmd::Prim(b)) = (a, b) else { panic!("{a:?}, {b:?}") };
        let [r, g, bl, _] = b.verts[0].rgba.0;
        let mut plain = b.clone();
        plain.verts.iter_mut().zip(&a.verts).for_each(|(v, was)| v.rgba = was.rgba);
        assert_eq!(*a, plain, "more than the colour");
        (b.verts[0].y, [r, g, bl])
    });
    changed.collect()
}

/// Not the game's: with the rule "Upgrade hints" on, a page is the same but
/// for the colours of names. Kite wears knives 5; the bag holds knives 1 and
/// 9, sword 5 and headgear 0.
#[test]
fn the_upgrade_hints_colour_names_alone() {
    const BAG: [(u8, i16); 4] = [(0, 1), (0, 9), (1, 5), (6, 0)];
    let hinted = |lines: &[&str], page| hinted(lines, 5, &BAG, page);
    let Some(items) = hinted(&["on"], ITEMS_PAGE) else { return };
    // Names 20 lines apart from 110, each with its count: knives 9 and the
    // headgear, as dark as the grey of all equipment there.
    let rows: std::collections::BTreeSet<i32> = items.iter().map(|(y, _)| (y - 110.0) as i32 / 20).collect();
    assert!(rows == [1, 3].into() && items.iter().all(|&(_, c)| c == [49, 88, 49]), "{items:?}");
    let status = hinted(&["on"], STATUS_PAGE).unwrap();
    assert_eq!(status, [(180.0, WORSE), (214.0, BETTER), (231.0, BETTER), (248.0, BETTER)]);
    let weapons = hinted(&["on"], EQUIPMENT_PAGE).unwrap();
    assert_eq!(weapons, [(106.0, WORSE), (125.0, BETTER)]);
    // Its settings: the lists of everyone's things, and the lesser pieces.
    assert_eq!(hinted(&["on", "lists off"], ITEMS_PAGE).unwrap(), []);
    assert_eq!(hinted(&["on", "lists off"], EQUIPMENT_PAGE).unwrap(), weapons);
    assert_eq!(hinted(&["on", "lesser off"], EQUIPMENT_PAGE).unwrap(), weapons[1..]);
    assert_eq!(hinted(&["on", "lesser off"], STATUS_PAGE).unwrap(), status);
}

/// Knives of a lower level and more attack than the ones Kite wears: lesser
/// by level, better by stats.
#[test]
fn the_upgrade_hints_go_by_level_or_by_stats() {
    use piney_battle::param::{elm, named_level};
    let Some(iso) = iso_path() else { return };
    let volume = Iso::open(iso).and_then(|mut iso| iso.volume()).unwrap();
    let knives = &piney_battle::Tables::of(volume).weapons[0];
    let of = |k: usize| (named_level(&knives[k].str[0]).unwrap(), knives[k].elm[elm::P_ATK]);
    let pairs = (0..knives.len()).flat_map(|worn| (0..worn).map(move |held| (worn, held)));
    let (worn, held) = { pairs }.find(|&(w, h)| of(h).0 < of(w).0 && of(h).1 > of(w).1).unwrap();
    let says = |lines: &[&str]| hinted(lines, worn as i16, &[(0, held as i16)], EQUIPMENT_PAGE).unwrap();
    assert_eq!(says(&["on"]), [(106.0, WORSE)]);
    assert_eq!(says(&["on", "by stats"]), [(106.0, BETTER)]);
}

/// Two areas out of the words [`at_the_gate`] has.
const AREAS: [[i32; 3]; 2] = [[1, 13, 26], [2, 14, 27]];

/// Menu `menu` of Mac Anu's gate under the rule Cleared areas' `lines`, or
/// the address of its first row: [`AREAS`] in the history, and the Word List's
/// first area, the first of the history and that one cleared, the second with
/// a chest left in it.
fn gate_page(lines: &[&str], menu: i16, picked: bool) -> Option<piney_render::Frame> {
    use piney_rules::Hook;
    use piney_rules::hook::{DungeonKey, DungeonLeft, Object, Thing};
    let mut r = Run::new()?;
    at_the_gate(&mut r);
    let (server, volume) = (r.world.game.server, r.ui.texts().volume);
    let words = &r.ui.texts().words;
    let story = words.events.iter().filter(|e| e.server == server);
    let story = { story }.find_map(|e| e.words.as_ref().map(|w| (e.code as i16, w.each_ref().map(|t| words.id_of(t)))));
    let (code, listed) = story.expect("a story area on the server");
    let s = &mut r.save;
    for k in 0..64 {
        s.save.set_i16(0x5278 + 2 * k, if k == 0 { code } else { -1 });
    }
    for k in 0..20 {
        let code = AREAS.get(k).map_or(-1, |[a, b, c]| a * 1_000_000 + b * 1000 + c);
        s.save.set_i32(0x50ac + 4 * k, code);
    }
    let mut rules = piney_rules::Config::default();
    for l in lines {
        rules.apply_line(&format!("rule cleared_areas {l}")).unwrap();
    }
    s.rules.configure(&rules);
    let chest = Thing { object: Object::Gimmick, row: 0, floor: 0, block: 1, at: [0; 2] };
    for (words, standing) in [(AREAS[0], vec![]), (AREAS[1], vec![chest]), (listed, vec![])] {
        let key = DungeonKey { server, words, dungeon: 0, seed: 0 };
        s.rules.tell(volume, &Hook::DungeonLeft(DungeonLeft { key, standing }), &mut s.save);
    }
    r.idle(2);
    r.ui.open_menu(menu);
    r.idle(12);
    if picked {
        r.press(Buttons::CROSS);
        r.idle(12);
    }
    assert_eq!(r.menu(), i32::from(menu));
    Some(r.step(Buttons::NONE, Buttons::NONE))
}

/// Not the game's: with the rule "Cleared areas" on, the gate's pages are the
/// same but for the colours of the words of areas the party has been to.
#[test]
fn the_gate_colours_the_areas_cleared() {
    const LIST: i16 = 59;
    const HISTORY: i16 = 60;
    // The rows that have another colour, 20 lines apart from 112, by colour.
    let rows = |lines: &[&str], menu| {
        let (off, on) = (gate_page(&[], menu, false)?, gate_page(lines, menu, false)?);
        let row = |(y, c): (f32, _)| ((y - 106.0) as i32 / 20, c);
        Some(recoloured(&off, &on).into_iter().map(row).collect::<std::collections::BTreeSet<_>>())
    };
    let Some(history) = rows(&["on"], HISTORY) else { return };
    assert_eq!(history, [(0, BETTER)].into());
    assert_eq!(rows(&["on", "unfinished on"], HISTORY).unwrap(), [(0, BETTER), (1, WORSE)].into());
    assert_eq!(rows(&["on"], LIST).unwrap(), [(0, BETTER)].into());
    for menu in [LIST, HISTORY] {
        let (off, on) = (gate_page(&[], menu, true).unwrap(), gate_page(&["on"], menu, true).unwrap());
        let address = recoloured(&off, &on);
        assert!(!address.is_empty() && address.iter().all(|&(y, c)| y < 112.0 && c == BETTER), "{menu}: {address:?}");
    }
}

/// What the rule "porter" lets anyone carry, by the test that asks.
mod porter {
    use std::cell::RefCell;
    use std::sync::Once;

    use piney_rules::carry::{Goods, Limit};
    use piney_rules::{Action, Config, Cx, Hook, HookKind, Manifest, Rule, State};

    use super::Run;

    thread_local!(static LIMITS: RefCell<Vec<Limit>> = const { RefCell::new(Vec::new()) });

    struct Porter;

    static MANIFEST: Manifest = Manifest {
        id: "porter",
        name: "Porter",
        about: "a test's",
        on_by_default: false,
        cheat: false,
        carries: false,
        hooks: &[HookKind::SettingsChanged],
        settings: &[],
    };

    impl Rule for Porter {
        fn manifest(&self) -> &'static Manifest {
            &MANIFEST
        }

        fn hook(&self, _: &Cx<'_>, _: &Hook, _: &mut State) -> Vec<Action> {
            LIMITS.with_borrow(|all| all.iter().cloned().map(Action::CarryLimit).collect())
        }
    }

    /// Nobody in `r` is given more than `most` of item `id` of `cat`.
    pub fn allows(r: &mut Run, (cat, id): (i32, i32), most: i32) {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| piney_rules::register(&Porter).unwrap());
        LIMITS.set(vec![Limit { member: None, of: Goods::Item { cat, id }, most: Some(most) }]);
        let mut rules = Config::default();
        rules.apply_line("rule porter on").unwrap();
        r.save.rules.configure(&rules);
        r.save.rules.tell_settings(r.ui.texts().volume, &mut r.save.save);
    }
}

const DRINK: (i32, i32) = (10, 0);

fn held(r: &Run, member: i32, (cat, id): (i32, i32)) -> i32 {
    piney_data::save::bag::get_item_num(&r.save.save, member, cat, id)
}

/// The box with a drink in it, opened with three in the bag, up to its end;
/// whether a window has said `line`.
fn a_box_of_drinks(most: Option<i32>, line: &[u8]) -> Option<(i32, bool)> {
    let mut r = Run::new()?;
    r.world.game.in_battle = 0;
    r.world.sorted.clear();
    r.world.target = Some(CharInfo { handle: 0x600, types: 0x4000, item: 0xa0000, ..CharInfo::default() });
    r.idle(2);
    if let Some(most) = most {
        porter::allows(&mut r, DRINK, most);
    }
    r.ui.open_menu(84);
    let mut said = false;
    for k in 0..600 {
        r.step(if k % 9 == 8 { Buttons::CROSS } else { Buttons::NONE }, Buttons::NONE);
        said |= (0..4).any(|n| r.ui.ctrl.msg.line(n).is_some_and(|l| l.windows(line.len()).any(|w| w == line)));
        if k > 20 && r.menu() == -1 {
            return Some((held(&r, 0, DRINK), said));
        }
    }
    panic!("the window stays");
}

/// Not the game's: with a limit of a rule's met, a box's drink is not taken,
/// and the game's own words for 99 say how many there may be.
#[test]
fn a_box_holds_more_than_one_may_carry() {
    let Some(taken) = a_box_of_drinks(None, b"already have") else { return };
    assert_eq!(taken, (4, false));
    assert_eq!(a_box_of_drinks(Some(4), b"already have"), Some((4, false)));
    assert_eq!(a_box_of_drinks(Some(3), b"already have 3 "), Some((3, true)));
    assert_eq!(a_box_of_drinks(Some(2), b"already have 2 "), Some((3, true)), "what one has stays");
}

/// Withdraw Items with fifty drinks in the storage and three in the bag: ten
/// more asked for at once. How many are in the bag then, and in the storage.
fn withdrawn(most: i32) -> Option<[i32; 2]> {
    use piney_data::save::{Stock, bag};
    let mut r = Run::new()?;
    r.world.game.area = 0;
    r.world.game.in_battle = 0;
    let (at, places) = Stock::Storage.place();
    for k in 0..places {
        r.save.save.set_i16(at + 4 * k, if k == 0 { 0 } else { -1 });
        r.save.save.set_u8(at + 4 * k + 2, if k == 0 { 10 } else { 0xff });
        r.save.save.set_u8(at + 4 * k + 3, if k == 0 { 50 } else { 0 });
    }
    porter::allows(&mut r, DRINK, most);
    r.idle(2);
    r.ui.open_menu(55);
    r.idle(12);
    r.press(Buttons::CROSS);
    r.step(Buttons::NONE, Buttons::LEFT);
    for _ in 0..3 {
        r.press(Buttons::CROSS);
        r.idle(12);
    }
    Some([held(&r, 0, DRINK), bag::get_pl_item_num(&r.save.save, 10, 0)])
}

#[test]
fn no_more_is_withdrawn_than_one_may_carry() {
    let Some(all) = withdrawn(99) else { return };
    assert_eq!(all, [14, 39], "one, and ten more");
    assert_eq!(withdrawn(5), Some([5, 48]));
    assert_eq!(withdrawn(3), Some([3, 50]));
}

/// Kite gives Orca all three of his drinks; what they have after it.
fn given(orcas: i32, most: i32) -> Option<[i32; 2]> {
    use piney_data::save::{Stock, bag, by_id};
    use piney_fieldui::talk::{Speaker, TalkTarget};
    let mut r = Run::new()?;
    r.world.game.in_battle = 0;
    let (at, places) = Stock::Bag(2).place();
    for k in 0..places {
        r.save.save.set_i16(at + 4 * k, -1);
        r.save.save.set_u8(at + 4 * k + 2, 0xff);
        r.save.save.set_u8(at + 4 * k + 3, 0);
    }
    let order = bag::category_order(r.ui.texts().volume);
    bag::add_item(&mut r.save.save, &order, 2, 10, 0, orcas);
    porter::allows(&mut r, DRINK, most);
    r.world.target_prev = r.world.party[1].clone();
    r.ui.talk_to(Some(TalkTarget { handle: 0x101, who: Speaker::Spc(2) }));
    // Orca's record's `id`, by which the menu knows whom it gives to.
    r.save.save.set_i16(by_id::spc_param(2) + 0x0c, 2);
    r.idle(2);
    r.ui.open_menu(50);
    r.idle(12);
    r.press(Buttons::CROSS);
    r.step(Buttons::NONE, Buttons::LEFT);
    // How many, whether really, and what is said to it.
    for _ in 0..12 {
        r.press(Buttons::CROSS);
        r.idle(24);
    }
    Some([held(&r, 0, DRINK), held(&r, 2, DRINK)])
}

#[test]
fn no_more_is_given_than_they_may_carry() {
    let Some(all) = given(4, 99) else { return };
    assert_eq!(all, [0, 7]);
    assert_eq!(given(4, 6), Some([1, 6]), "the rest stays with Kite");
    assert_eq!(given(4, 4), Some([3, 4]));
    assert_eq!(given(98, 99), Some([0, 99]), "the game takes them all, and sells what is past 99");
    assert_eq!(given(99, 99), Some([0, 99]));
}
