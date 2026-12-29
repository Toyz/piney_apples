//! The Grunty breeders (`npcTbl` row 10, "Grunt Shop", type 0x8000000):
//! `BreederMenu` (gcmn 0x00543930, menu 27: Talk and the three "About"
//! pages), and Give Food: `BreedingMenu` (0x0054bdd0, 56) with
//! `BreedingMenuDisp` (0x0054cd70), which a Grunty's own menus open
//! ([`super::inu`]), so the Grunty fed is `cmndTargetPrev`, a `ccPGuso`.
//! Its state is the world's ([`Grunty`], [`crate::World::grunty`]); the one
//! write the menu makes to it is a request ([`TalkReq::GruntyGrowth`]). The
//! steps are in docs/engine/field-ui.md.

use piney_battle::rules::item as bitem;
use piney_data::save::Growth;
use piney_data::save::offset::race_record;
use piney_data::tables::fieldui;
use piney_data::volume::Volume;
use piney_desktop::eef::from_int;

use crate::Request;
use crate::ctrl::{Cont, Ctx, Flow, MenuCtrl, SE_BACK, SE_MOVE};
use crate::menus::personal;
use crate::menus::system::{extract_menu, push_msg_requests};
use crate::menus::{about, about_some};
use crate::spr::{Spr, font_type, make_num, slot_rows};
use crate::talk::{self, Base, MenuTail, TalkReq, Then};
use crate::window::{SelectBox, disp_line_h, disp_square, disp_square_sb, set_type};
use piney_desktop::draw::kanji::slots::push_slot;

/// gcmn's literal "STATUS" (`@15433`).
pub const STR_STATUS: &[u8] = b"STATUS";
/// `saveData.impItemList[320]` (+0xcfc): Kite's key items' counts; the
/// foods are 26-41, 49 the breeder's gift.
pub const IMP_ITEM_LIST: usize = 0x0cfc;
pub const FOODS: std::ops::Range<i32> = 26..42;
pub const FOOD_CAT: i32 = 15;
pub const PG_GIFT: i32 = 49;

/// gcmn's literal ":" (`@14442`), between a time's numbers.
pub const COLON: &[u8] = b":";
/// The Flag Race's list (88) and Rankings (89).
pub const MENU_FLAG_RACE: i16 = 88;
pub const MENU_RANKINGS: i16 = 89;

/// The pages' texts, read from the executable once.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Texts {
    pub breeder_rows: [Vec<u8>; 3],
    /// From Mutation on, `breederMenuStr`'s "Flag Race" and "Rankings".
    pub race_rows: [Vec<u8>; 2],
    /// The Flag Race's texts (none on Infection).
    pub race: Option<RaceTexts>,
    pub status_rows: Vec<u8>,
    /// `breedingMenuHelp[0]`'s line: "There is no food." (InuMenu's).
    pub no_food: Vec<u8>,
    pub help: [Vec<u8>; 3],
    pub get_item: [Vec<u8>; 2],
    pub status: Vec<u8>,
}

impl Texts {
    /// The volume's (`piney_data::tables::fieldui`).
    pub fn of(volume: Volume) -> Texts {
        use crate::tables::piece;
        let f = piney_data::tables::fieldui::of(volume);
        let rows = f.breeder_str;
        let help = f.breeding_help;
        Texts {
            breeder_rows: [piece(rows, 0), piece(rows, 1), piece(rows, 2)],
            race_rows: [piece(rows, 3), piece(rows, 4)],
            race: (volume.after_inf()).then(|| RaceTexts::of(f, volume)),
            status_rows: piney_data::tables::sjis::encode(f.breeding_str),
            no_food: piece(help[0], 0),
            help: [piece(help[1], 0), piece(help[1], 1), piece(help[1], 2)],
            get_item: [piece(f.get_item_str, 0), piece(f.get_item_str, 8)],
            status: STR_STATUS.to_vec(),
        }
    }
}

/// The Flag Race's texts and tables (main 0x00353d40 on, gcmn 0x006d8610).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct RaceTexts {
    /// The Rankings page's header: "Rankings", "1st Place" ... in columns
    /// of 16.
    pub rankings: Vec<u8>,
    /// Japan's third piece of a rank: the units its time stands between.
    pub units: Option<Vec<u8>>,
    /// Each town's three racers before the player's (servers 1-4): name,
    /// time in frames, Grunty's `npcTbl` row.
    pub ranks: Vec<[(Vec<u8>, i16, i16); 3]>,
}

impl RaceTexts {
    fn of(f: &piney_data::tables::fieldui::FieldUi, volume: Volume) -> RaceTexts {
        use crate::tables::piece;
        RaceTexts {
            rankings: piece(f.race_str.rankings, 0),
            units: volume.japan().then(|| piece(f.race_str.colon, 0)),
            ranks: f
                .race_ranks
                .iter()
                .map(|t| t.map(|r| (piney_data::tables::sjis::encode(r.name), r.time, r.row)))
                .collect(),
        }
    }
}

/// A race time in frames as the Rankings page shows it: minutes, seconds
/// and hundredths (frames x 100 / 30).
fn race_time(t: i32) -> [i32; 3] {
    let (min, rem) = (t / 1800, t % 1800);
    [min, rem / 30, rem % 30 * 100 / 30]
}

/// A Grunty (`ccPGuso`, gcmn pgbreed.cpp) as `BreedingMenu` reads it
/// through `cmndTargetPrev`: the world's, each frame. Another character
/// there reads as an idle Grunty (the game reads its bytes at the same
/// offsets).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Grunty {
    /// The character's handle (as `cmndTargetPrev`).
    pub handle: u32,
    /// Its base: `npcTbl[row]` (Little Grunty, Grunty the Kid ...).
    pub row: i32,
    /// +0x2ae `growthNum`: 0 idle, 1 eating, 2 growing up, 3 it speaks, 4
    /// done (the menu's), 5 gone off (runAway).
    pub growth: i8,
    /// +0x2af `msgNum`: which of its lines it says (growth 3).
    pub msg: i8,
    /// +0x305 `exist`.
    pub exist: u8,
    /// Its record's level (+0x2d0), size (+0x2d2) and food line (+0x2e4):
    /// what `dogAction`'s line (15) reads.
    pub level: i16,
    pub size: i16,
    pub food_num: i32,
    /// +0x306 `chatFlag`, +0x307 `foodMode`: InuMenu's writes.
    pub chat_flag: u8,
    pub food_mode: u8,
    /// Not the game's: its record, where that is not the town's in the save.
    pub own: Option<Growth>,
}

/// The record the menus show: `growth[at]`, or a rule's ranch's.
pub(super) fn record(x: &Ctx, at: i32) -> Growth {
    let own = x.world.grunty.and_then(|g| g.own);
    own.unwrap_or_else(|| Growth::read(&x.save.save, at))
}

/// What the pages do after a breath.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tail {
    /// BreederMenu after its close for a lost target: ccMsg->Close, then
    /// the keys with this frame's pad.
    Keys,
    /// BreederMenu's "About" page after its close for a lost target:
    /// ccMsg->Close, proccess 3.
    TeachClosed,
    /// BreedingMenu after the key item's window: the tasks woken, the
    /// dim out, the fade.
    Woken,
    /// The Flag Race's (menu 88) after its wakes.
    Race(crate::menus::flag_race::Tail),
}

impl MenuTail for Tail {
    /// The pages' tails.
    fn run(self, m: &mut MenuCtrl, x: &mut Ctx) -> Option<Cont> {
        match self {
            Tail::Keys => {
                m.msg.close();
                talk::then(breeder_keys(m, x))
            }
            Tail::TeachClosed => {
                m.msg.close();
                m.proccess += 1;
                None
            }
            Tail::Woken => {
                m.still = 0;
                x.req.push(Request::Still(false));
                m.bg_status = 3;
                m.proccess = 20;
                None
            }
            Tail::Race(t) => {
                crate::menus::flag_race::tail(m, t, x);
                None
            }
        }
    }
}

/// `EntryAffect(cmndTarget, plw, n)`.
fn affect_target(x: &mut Ctx, n: i16) {
    if let Some(t) = x.target.as_ref() {
        let target = t.handle;
        talk::affect(x, target, n);
    }
}

/// `saveData.impItemList[k]`.
fn imp(x: &Ctx, k: i32) -> i32 {
    i32::from(x.save.save.u8(IMP_ITEM_LIST + k as usize) as i8)
}

/// `ccMsg->Check(0)`.
fn check(m: &mut MenuCtrl, x: &mut Ctx) -> i32 {
    let mut req = Vec::new();
    let r = m.msg.check(x.pad.push.bits(), x.pad.repeat.bits(), x.save.ok(), &mut req);
    push_msg_requests(x, req);
    r
}

/// `BreederMenu` (gcmn 0x00543930, menu 27).
pub fn breeder_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    match m.proccess {
        0 => {
            x.req.push(Request::TargetFix(true));
            if x.target.is_none() {
                return talk::close(m, x, Then::Nothing);
            }
            let first = m.lists[i].items.first().copied().unwrap_or(-1);
            let name = m.lists.get(first.max(0) as usize).map(|l| l.name.clone()).unwrap_or_default();
            let mut buf = Vec::new();
            push_slot(x.texts.volume, &mut buf, &name);
            let t = &x.texts.talk.breeder;
            let race = race_offered(m, x);
            let rows = if race { &t.race_rows[..] } else { &t.breeder_rows[..] };
            for r in rows {
                push_slot(x.texts.volume, &mut buf, r);
            }
            // From Mutation on the list's rows are set: Talk and two or three.
            if x.texts.volume.after_inf() {
                m.lists[i].y = 1 + rows.len() as i16;
            }
            extract_menu(m, buf);
            if m.first_time != 0 {
                if let Some(base) = talk::target_base(m, x)
                    && base.msg != 0
                {
                    affect_target(x, 14);
                    let server = x.world.game.server;
                    let rec = x.texts.talk.word(base.msg.wrapping_add(4 * server as u32));
                    talk::open_record(m, x, rec, &base.name, -1, -1);
                }
                m.lists[i].select = 0;
            }
            m.talk.talk_num = if bitem::get_item_num(&x.save.save, 0, FOOD_CAT, PG_GIFT) > 0 { 3 } else { 1 };
            m.map_status = 3;
            talk::req(x, TalkReq::MerchantCamera);
            m.proccess += 1;
            Flow::Done
        }
        1 => {
            m.select(0, 0, false, x);
            if x.target.is_none() {
                talk::req(x, TalkReq::Camera(piney_battle::camera::CamId::Field));
                m.map_status = 1;
                return talk::close(m, x, Then::page(Tail::Keys));
            }
            breeder_keys(m, x)
        }
        2 => {
            if x.target.is_none() {
                talk::req(x, TalkReq::Camera(piney_battle::camera::CamId::Field));
                m.map_status = 1;
                return talk::close(m, x, Then::page(Tail::TeachClosed));
            }
            affect_target(x, 15);
            let base = talk::target_base(m, x).unwrap_or_default();
            // `breedTeachMsgTbl[3]` in town 1, `breedTeachMsgTbl2[3]`
            // elsewhere (Japan's Vol. 1 has the first alone): the "About"
            // pages' records.
            let t = fieldui::of(x.texts.volume);
            let tbl =
                if x.world.game.town == 1 || x.texts.volume.first() { t.breed_teach_va } else { t.breed_teach2_va };
            let sel = i32::from(m.lists[i].select);
            let rec = x.texts.talk.word(tbl.wrapping_add((4 * (sel - 1)) as u32));
            talk::open_record(m, x, rec, &base.name, -1, -1);
            m.proccess += 1;
            Flow::Done
        }
        3 => {
            if m.msg_check(x) {
                m.menu_status = 1;
                m.proccess = 0;
                m.first_time = 0;
            }
            Flow::Done
        }
        _ => Flow::Done,
    }
}

/// BreederMenu's keys (0x00543c80 on).
fn breeder_keys(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let key = x.pushed_key();
    if key == x.save.cancel() {
        affect_target(x, 0);
        talk::req(x, TalkReq::Camera(piney_battle::camera::CamId::Field));
        m.map_status = 1;
        return talk::close(m, x, Then::MsgClose);
    }
    if key == x.save.ok() {
        match (m.lists[i].select, race_offered(m, x)) {
            (0, _) => {}
            (_, false) => {
                m.menu_status = 3;
                m.proccess += 1;
                return Flow::Done;
            }
            (sel, true) => {
                // Flag Race (88) or Rankings (89), back here after.
                let next = if sel == 1 { MENU_FLAG_RACE } else { MENU_RANKINGS };
                m.menu_next = next;
                let n = m.list_at(next);
                m.lists[n].prev = m.menu;
                m.proccess = 0;
                m.wait_count = 0;
                m.menu_status = 3;
                m.first_time = 0;
                m.init_cursors();
                m.msg.close();
                return Flow::Done;
            }
        }
        let flow = m.change_menu(x);
        m.msg.close();
        return flow;
    }
    Flow::Done
}

/// From Mutation on (MUT gcmn 0x005625fc): a grown Grunty in each of the
/// town's three pens when the menu was made, and the race's mail read.
fn race_offered(m: &MenuCtrl, x: &Ctx) -> bool {
    x.texts.volume.after_inf() && m.pg_adult_num >= 3 && x.save.save.mail(piney_data::save::RACE_MAIL) as i8 >= 3
}

/// `Rankings` (MUT gcmn 0x0058c930, menu 89): the town's three best times
/// on the page ([`rankings_menu_disp`]) until OK or cancel, then the list
/// it came from.
pub fn rankings_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    match m.proccess {
        0 => {
            m.exception_disp = 1;
            x.change_target(None);
            m.proccess += 1;
        }
        1 if x.pushed_key() != 0 => {
            let prev = x.target_prev.clone();
            x.change_target(prev.as_ref());
            x.se(SE_BACK);
            let i = m.cur();
            m.menu_next = m.lists[i].prev;
            m.menu_status = 3;
            m.proccess = 0;
            m.wait_count = 0;
            m.init_cursors();
        }
        _ => {}
    }
    Flow::Done
}

/// The Rankings page (MUT gcmn 0x0058ca90): a window of 24 by 12 with
/// the header's four columns, then each rank's racer and Grunty (the
/// save's time where the player holds the rank, else the town's next
/// racer of `race_ranks`) and its time as minutes:seconds:hundredths in
/// the global `font`, which `Disp` makes the menu's own. Japan's Vol. 3
/// (OUTJ gcmn 0x0058e970) writes the time with units in the rank's text.
pub fn rankings_menu_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    let Some(race) = x.texts.talk.breeder.race.clone() else { return };
    let a = m.alpha;
    m.win.set_colour(7);
    m.kanji.set_colour(7);
    font_type(&mut m.font, 1);
    m.font.set_colour(7);
    m.font.set_alpha(a);
    set_type(&mut m.win, 1);
    (m.win.dx, m.win.dy) = (67.0, 96.0);
    disp_square(&mut m.win, 24, 12, None);
    (m.win.dx, m.win.dy) = (67.0, 128.0);
    disp_line_h(&mut m.win, 24);
    m.setting_text[0] = race.rankings.clone();
    let h = &mut m.setting[0];
    h.set_colour(7);
    h.set_alpha(a);
    slot_rows(h);
    for (k, y) in [112.0, 160.0, 224.0, 288.0].into_iter().enumerate() {
        (h.dx, h.dy) = (95.0, y);
        h.make_packet(k as i32);
    }
    let server = x.world.game.server;
    let racers = usize::try_from(server - 1).ok().and_then(|s| race.ranks.get(s));
    let mut racer = racers.into_iter().flatten();
    let mut y = 176;
    for r in 0..3 {
        let at = race_record(x.texts.volume, server, r);
        let own = (x.save.save.i16(at), x.save.save.i16(at + 2));
        let (name, row, time) = match own {
            (0, _) => match racer.next() {
                Some((name, time, row)) => (name.clone(), *row, *time),
                None => (Vec::new(), 0, 0),
            },
            (time, row) => (x.save.save.name().to_vec(), row, time),
        };
        let mut buf = Vec::new();
        push_slot(x.texts.volume, &mut buf, &name);
        let npc = usize::try_from(row).ok().and_then(|n| x.texts.npc_names.get(n)).cloned().unwrap_or_default();
        push_slot(x.texts.volume, &mut buf, &npc);
        if let Some(units) = &race.units {
            push_slot(x.texts.volume, &mut buf, units);
        }
        m.setting_text[r + 1] = buf;
        let k = &mut m.setting[r + 1];
        k.set_colour(7);
        k.set_alpha(a);
        slot_rows(k);
        let time = race_time(i32::from(time));
        rank_row(k, &mut m.font, y, time);
        // Menu 88's result (`exceptionDisp` 2): the race's new rank drawn
        // again in colour 6, its alpha rising to the menu's and falling
        // over 24 frames (MUT gcmn 0x0058d120).
        let blink = m.exception_disp == 2 && x.world.race.is_some_and(|rc| i32::from(rc.rank) - 1 == r as i32);
        if blink {
            let mut b = (x.count % 24) as i32;
            if b >= 13 {
                b = 24 - b;
            }
            let ba = a * b / 12;
            let k = &mut m.setting[r + 1];
            k.set_colour(6);
            k.set_alpha(ba);
            m.font.set_colour(6);
            m.font.set_alpha(ba);
            rank_row(k, &mut m.font, y, time);
            m.font.set_colour(7);
            m.font.set_alpha(a);
        }
        y += 64;
    }
}

/// A rank's two rows of name and Grunty (`set` at x 123) and its time in
/// the font: two digits each, ":" between (x 291 on), or Japan's units in
/// the text's own third cell.
fn rank_row(set: &mut Spr, font: &mut Spr, y: i32, time: [i32; 3]) {
    for (k, dy) in [0, 16].into_iter().enumerate() {
        (set.dx, set.dy) = (123.0, from_int(y + dy));
        set.make_packet(k as i32);
    }
    let y = from_int(y);
    let japan = set.volume.japan();
    if japan {
        (set.dx, set.dy) = (305.0, y);
        set.make_packet(2);
    }
    let (left, step) = if japan { (279.0, 42.0) } else { (291.0, 32.0) };
    for (k, v) in time.into_iter().enumerate() {
        let x = left + step * k as f32;
        (font.dx, font.dy) = (x, y);
        make_num(font, 2, v + 100);
        if k < 2 && !japan {
            (font.dx, font.dy) = (x + 24.0, y);
            font.make_str(COLON);
        }
    }
}

/// `cmndTargetPrev` as the Grunty: the world's when it is this character
/// (another reads as an idle Grunty: the game reads that character's
/// bytes at the Grunty's offsets).
fn grunty(x: &Ctx) -> Grunty {
    let h = x.target_prev.as_ref().map_or(0, |t| t.handle);
    match x.world.grunty {
        Some(g) if g.handle == h && h != 0 => g,
        _ => Grunty { handle: h, ..Grunty::default() },
    }
}

/// Back to the list the page came from: the Grunty the target again
/// (`ccChangeCmndTarget(cmndTargetPrev)`), `menuNext = prev`.
fn back(m: &mut MenuCtrl, x: &mut Ctx) {
    let prev = x.target_prev.clone();
    x.change_target(prev.as_ref());
    let i = m.cur();
    m.menu_next = m.lists[i].prev;
    m.menu_status = 3;
    m.proccess = 0;
    m.wait_count = 0;
    m.init_cursors();
}

/// The scene dimmed behind an info window, its tasks asleep.
fn dim(m: &mut MenuCtrl, x: &mut Ctx) {
    m.bg_status = 1;
    if m.still == 0 {
        talk::sleep_all(m, x);
    }
}

/// The count (`waitCount`, 1 .. `most`), as the shops'.
fn count_keys(m: &mut MenuCtrl, x: &mut Ctx, most: i32) {
    let rep = x.pad.repeat.bits();
    let most = most as i16;
    if rep & 0x1000 != 0 {
        m.wait_count += 1;
        if most < m.wait_count {
            m.wait_count = most;
        } else {
            x.se(SE_MOVE);
        }
    } else if rep & 0x4000 != 0 {
        m.wait_count -= 1;
        if m.wait_count > 0 {
            x.se(SE_MOVE);
        } else {
            m.wait_count = 1;
        }
    } else if rep & 0x8000 != 0 {
        if m.wait_count < most {
            m.wait_count += 10;
            x.se(SE_MOVE);
            if most < m.wait_count {
                m.wait_count = most;
            }
        } else {
            m.wait_count = most;
        }
    } else if rep & 0x2000 != 0 {
        if m.wait_count >= 2 {
            m.wait_count -= 10;
            x.se(SE_MOVE);
            if m.wait_count <= 0 {
                m.wait_count = 1;
            }
        } else {
            m.wait_count = 1;
        }
    }
}

/// `OpenInfo(l0, l1, 0, 0, -1, -1)`.
fn open_info(m: &mut MenuCtrl, x: &Ctx, l0: &[u8], l1: Option<&[u8]>) {
    m.open_info(x, [Some(l0), l1, None, None]);
}

/// `ccMsg->Open(rec, 0, -1, -1)` / `Change(rec, 0, -1, -1)`: a record with
/// no name.
fn record_nameless(m: &mut MenuCtrl, x: &Ctx, rec: u32, change: bool) {
    let r = x.texts.talk.ev_msg(rec);
    let names = x.save.names();
    let lines: Vec<&[u8]> = r.lines.iter().map(|l| &l[..]).collect();
    if change {
        m.msg.change_record(r.emode, None, &lines, &names);
    } else {
        m.msg.open_record(r.emode, None, &lines, &names);
    }
    m.talk.chain = None;
}

/// `BreedingMenu` (gcmn 0x0054bdd0, menu 56).
pub fn breeding_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    let pg = grunty(x);
    match m.proccess {
        0 => {
            let held = FOODS.filter(|&k| imp(x, k) > 0).count() as i16;
            let l = &mut m.lists[i];
            l.index = 0;
            l.select = 0;
            l.dy = 0;
            l.my = held;
            if l.my > 0 {
                l.y = l.my;
                if l.y >= 9 {
                    l.y = 8;
                }
                m.exception_disp = 1;
                m.proccess += 1;
            } else {
                back(m, x);
            }
        }
        1 => {
            m.select_scr(0, 0, 0, x);
            let key = x.pushed_key();
            if key == x.save.cancel() {
                m.init_cursors();
                back(m, x);
            } else if key == x.save.ok() {
                m.exception_disp = 2;
                m.wait_count = 1;
                m.init_cursors();
                m.proccess += 1;
            }
        }
        2 => {
            let sel = i32::from(m.lists[i].select);
            let mut most = 0;
            let mut seen = 0;
            for k in FOODS {
                let n = imp(x, k);
                if n <= 0 {
                    continue;
                }
                if seen == sel {
                    most = n;
                    m.item_num = (FOOD_CAT << 16) | k;
                    break;
                }
                seen += 1;
            }
            count_keys(m, x, most);
            let key = x.pushed_key();
            if key == x.save.cancel() {
                m.exception_disp = 1;
                m.init_cursors();
                m.proccess = 1;
            } else if key == x.save.ok() {
                m.menu_status = 3;
                m.init_cursors();
                m.proccess += 1;
            }
        }
        3 if m.menu_status == 0 => {
            let item = (m.item_num >> 16, m.item_num & 0xffff);
            let help = &x.texts.talk.breeder.help;
            let s = about_some(x, help, i32::from(m.wait_count), item, &x.texts.talk.talk.end);
            open_info(m, x, &s, None);
            let d = x.texts.dialog_default.clone();
            extract_menu(m, d);
            let l = &mut m.lists[i];
            l.x = 6;
            l.y = 2;
            l.sx = l.select;
            l.select = 0;
            l.disp = 11;
            m.exception_disp = 0;
            m.menu_status = 1;
            m.init_cursors();
            m.proccess += 1;
        }
        4 => {
            m.select(0, 0, false, x);
            let key = x.pushed_key();
            if key == x.save.cancel() {
                m.msg.close();
                m.init_cursors();
                m.proccess += 1;
            } else if key == x.save.ok() {
                m.msg.close();
                if m.lists[i].select == 0 {
                    let (cat, id, n) = (m.item_num >> 16, m.item_num & 0xffff, i32::from(m.wait_count));
                    let food = i32::from((id - 26) as i16);
                    talk::req(x, TalkReq::Feed { target: pg.handle, food, num: n });
                    bitem::del_item(&mut x.save.save, 0, cat, id, n);
                }
                m.init_cursors();
                m.proccess += 1;
            }
        }
        5 => {
            m.menu_status = 3;
            m.proccess += 1;
        }
        6 if m.menu_status == 0 => {
            if pg.growth != 0 {
                m.wait_count = 0;
                m.proccess = 10;
            } else {
                m.lists[i].disp = 4;
                m.menu_status = 1;
                m.init_cursors();
                m.proccess = 0;
            }
        }
        10 => match pg.growth {
            0 => m.proccess += 1,
            2 => {
                match m.wait_count {
                    // `pgEvoMsg[2]`: the two records of a Grunty growing up.
                    0 => record_nameless(m, x, fieldui::of(x.texts.volume).pg_evo_msg_va, false),
                    60 => {
                        let changed = !x.texts.volume.first();
                        record_nameless(m, x, fieldui::of(x.texts.volume).pg_evo_msg_va + 12, changed);
                    }
                    120 => m.msg.close(),
                    _ => {}
                }
                m.wait_count += 1;
            }
            3 => {
                let base = Base::npc(x.texts.volume, pg.row).unwrap_or_default();
                let n = i32::from(pg.msg);
                let rec = base.msg.wrapping_add((12 * n) as u32);
                let grp = crate::menus::talk::check_voice_grp(&x.texts.talk.talk, i32::from(base.id));
                talk::open_record(m, x, rec, &base.name, grp, n);
                m.proccess += 2;
            }
            5 => {
                m.lists[i].index = 1;
                m.proccess = 20;
            }
            _ => {}
        },
        11 => {
            m.lists[i].disp = 4;
            m.menu_status = 1;
            m.init_cursors();
            m.proccess = 0;
        }
        12 => {
            if m.msg_check(x) {
                m.lists[i].index = 1;
                if pg.exist != 0 {
                    m.proccess += 1;
                } else if bitem::get_item_num(&x.save.save, 0, FOOD_CAT, PG_GIFT) > 0 {
                    m.proccess = 20;
                } else {
                    if !x.texts.volume.first() {
                        dim(m, x);
                        m.wait_count = 0;
                    }
                    m.proccess += 2;
                }
                talk::req(x, TalkReq::GruntyGrowth { target: pg.handle, growth: 4 });
            }
        }
        13 => {
            if pg.growth == 5 {
                m.proccess = 20;
            }
        }
        14 => {
            // Nine frames after the scene dims, on Japan's Vol. 1 as it
            // does.
            let w = m.wait_count;
            if x.texts.volume.first() {
                dim(m, x);
            } else {
                m.wait_count += 1;
            }
            if w >= 9 || x.texts.volume.first() {
                let t = x.texts.talk.breeder.clone();
                let name = x.texts.items.item_name(FOOD_CAT, PG_GIFT);
                let s = about(x, &t.get_item[0], &name, &x.texts.gi_bang);
                open_info(m, x, &s, Some(&t.get_item[1]));
                let order = x.texts.talk.shop.order;
                bitem::add_item(&mut x.save.save, &order, 0, FOOD_CAT, PG_GIFT, 1);
                crate::items::got(FOOD_CAT, PG_GIFT, 1, piney_events::Source::Gift);
                x.se(74);
                m.proccess += 1;
            }
        }
        15 => {
            if check(m, x) != 0 {
                m.msg.close();
                x.req.push(Request::WakeAll);
                crate::disp::disp(m, x);
                return talk::breathed(talk::Tail::page(Tail::Woken));
            }
        }
        20 => {
            // menuFade->EntryFade(10, 0, 0x80000000): drawn by Disp.
            m.fade = m.menu_fade.entry(10, 0, 0x8000_0000) as i16;
            m.proccess += 1;
        }
        21 => {
            if !personal::check_fade(m, i32::from(m.fade)) {
                talk::affect(x, pg.handle, 11);
                m.proccess += 1;
            }
        }
        22 => {
            personal::continue_fade(m, i32::from(m.fade), 10, 0);
            m.proccess += 1;
        }
        23 => {
            let id = i32::from(m.fade);
            if !personal::check_fade(m, id) {
                personal::delete_fade(m, id);
                if m.lists[i].index == 0 {
                    back(m, x);
                } else {
                    talk::affect(x, pg.handle, 0);
                    m.map_status = 1;
                    m.cursol_off = 0;
                    return talk::close(m, x, Then::Nothing);
                }
            }
        }
        _ => {}
    }
    Flow::Done
}

/// `ccFont::MakeSignedNum(n, v)` (main 0x0015cdd0): `sdec2str(n, v)` (main
/// 0x0015cfc0), `n + 1` cells: the sign (a space for 0 and up) before
/// the first digit shown, the leading zeros but the last blank; a value
/// wider than `n` digits keeps its last `n` with the sign first.
pub fn make_signed_num(s: &mut Spr, n: i32, v: i32) {
    let n = if n >= 127 { 126 } else { n.max(0) } as usize;
    let (sign, mut v) = if v < 0 { (b'-', -i64::from(v)) } else { (b' ', i64::from(v)) };
    let mut buf = vec![b'0'; n + 1];
    for k in (1..=n).rev() {
        buf[k] = b'0' + (v % 10) as u8;
        v /= 10;
    }
    if v != 0 {
        buf[0] = sign;
    } else {
        let mut k = 0;
        while k < n && buf[k] == b'0' {
            buf[k] = b' ';
            k += 1;
        }
        if k > 0 {
            buf[k - 1] = sign;
        }
    }
    s.make_str(&buf);
}

/// `BreedingMenuDisp` (gcmn 0x0054cd70): the foods held (name and count,
/// 8 rows from `dy`), the STATUS window (the six stats of the server's
/// Grunty, `growth[game.server]`; while counting, what the food would
/// make of them, coloured by the food's sign), and the count's window.
pub fn breeding_menu_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    let i = m.cur();
    let l = m.lists[i].clone();
    let a = m.alpha;
    let fr = x.frame_rate;
    let c = if m.exception_disp == 1 { 7 } else { 0 };
    m.win.set_colour(c);
    m.kanji.set_colour(c);
    m.font.set_colour(c);
    m.win.set_alpha(a);
    m.kanji.set_alpha(a);
    slot_rows(&mut m.kanji);
    m.font.set_alpha(a);
    font_type(&mut m.font, 1);
    m.win.dx = 39.0;
    m.win.dy = 36.0;
    let title = if l.title.is_empty() { None } else { Some(&l.title[..]) };
    if l.y < l.my {
        disp_square_sb(&mut m.win, 11, i32::from(l.y), i32::from(l.dy), i32::from(l.my), title);
    } else {
        disp_square(&mut m.win, 11, i32::from(l.y), title);
    }
    // The foods from dy: name, count; the cursor's food.
    let mut buf = Vec::new();
    let (mut seen, mut row) = (0i32, 0i32);
    let mut food = -1;
    for k in FOODS {
        let n = imp(x, k);
        if n <= 0 {
            continue;
        }
        if seen >= i32::from(l.dy) {
            push_slot(x.texts.volume, &mut buf, &x.texts.items.item_name(FOOD_CAT, k));
            let y = row * 20 + 52;
            if row == i32::from(l.select) - i32::from(l.dy) {
                let df = if m.exception_disp == 2 { 2 } else { 3 };
                m.cursor.disp(&mut m.win, SelectBox { x: 39.0, y: from_int(y), w: 11, sn: row, alpha: a, df }, fr);
                food = k;
            }
            m.font.dx = 175.0;
            m.font.dy = from_int(y);
            make_num(&mut m.font, 3, n);
            m.kanji.dx = 53.0;
            m.kanji.dy = from_int(y);
            m.kanji.make_packet(row);
            row += 1;
            if row >= 8 {
                break;
            }
        }
        seen += 1;
    }
    extract_menu(m, buf);
    // STATUS.
    m.win.set_colour(7);
    m.win.set_alpha(a);
    m.win.dx = 336.0;
    m.win.dy = 36.0;
    let status = x.texts.talk.breeder.status.clone();
    disp_square(&mut m.win, 9, 6, Some(&status));
    let s0 = &mut m.setting[0];
    s0.set_colour(7);
    s0.set_alpha(a);
    slot_rows(s0);
    m.setting_text[0] = x.texts.talk.breeder.status_rows.clone();
    for k in 0..6 {
        let s0 = &mut m.setting[0];
        s0.dx = 350.0;
        s0.dy = from_int(k * 20 + 52);
        s0.make_packet(k);
    }
    let stats = record(x, x.world.game.server).shown().map(i32::from);
    let rows = [52.0, 72.0, 92.0, 112.0, 132.0, 152.0];
    if m.exception_disp == 2 {
        // `foodTbl[food - 26]`: what the food does to the six stats.
        let f = usize::try_from(food - 26).ok().and_then(|k| fieldui::of(x.texts.volume).food.get(k));
        for (j, &y) in rows.iter().enumerate() {
            let d = f.map_or(0, |f| i32::from([f.size, f.smell, f.crooked, f.cruel, f.iq, f.pure][j]));
            m.font.set_colour(if d < 0 {
                23
            } else if d > 0 {
                20
            } else {
                7
            });
            m.font.set_alpha(a);
            m.font.dx = 434.0;
            m.font.dy = y;
            make_signed_num(&mut m.font, 3, d.wrapping_mul(i32::from(m.wait_count)).wrapping_add(stats[j]));
        }
    } else {
        m.font.set_colour(7);
        m.font.set_alpha(a);
        for (j, &y) in rows.iter().enumerate() {
            m.font.dx = 434.0;
            m.font.dy = y;
            make_signed_num(&mut m.font, 3, stats[j]);
        }
    }
    if m.exception_disp != 2 {
        return;
    }
    // The count's window beside the row.
    let s1 = (i32::from(l.select) - i32::from(l.dy)) * 20 + 54;
    m.win_pr.set_colour(7);
    m.win_pr.set_alpha(a);
    m.win_pr.dx = 257.0;
    m.win_pr.dy = from_int(s1 - 16);
    disp_square(&mut m.win_pr, 2, 1, None);
    let sn = i32::from(l.select) - i32::from(l.dy);
    m.cursor_pr.disp(&mut m.win_pr, SelectBox { x: 257.0, y: from_int(s1), w: 2, sn, alpha: a, df: 6 }, fr);
    m.font.set_colour(22);
    m.font.set_alpha(a);
    m.font.dx = 277.0;
    m.font.dy = from_int(s1);
    make_num(&mut m.font, 2, i32::from(m.wait_count));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spr::Obj;

    fn text(n: i32, v: i32) -> Vec<u8> {
        let mut s = Spr::new(piney_data::volume::Volume::Inf, Obj::MenuFont, 4);
        make_signed_num(&mut s, n, v);
        s.queue[0].text.clone().unwrap_or_default()
    }

    #[test]
    fn signed_numbers() {
        // sdec2str: n + 1 cells, the sign before the first digit shown.
        assert_eq!(text(3, 5), b"   5");
        assert_eq!(text(3, 0), b"   0");
        assert_eq!(text(3, -12), b" -12");
        assert_eq!(text(3, 120), b" 120");
        assert_eq!(text(3, -999), b"-999");
        assert_eq!(text(3, 1234), b" 234");
        assert_eq!(text(3, -1234), b"-234");
    }
}
