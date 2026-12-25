//! The Recorder's page: `RecordMenu` (gcmn 0x00558260, menu 53: Save) and
//! `RecordMenuDisp` (0x00558db0), over `ccSaveSys` (main sdmng.cpp, the
//! desktop Data screen's own: [`piney_desktop::card::savesys::SaveSys`]).
//! `StartReq(3)` starts the `ccThSaveSys` task (priority 20: it runs before
//! `ccThMenu` from the next frame on); the page asks it for each step and
//! follows its `result`: the low 12 bits a `saveSysMsg` message, 0x1000 /
//! 0x2000 one to acknowledge, 0x8000 a YES / NO question, 0x10000 busy.
//! The steps are in docs/engine/field-ui.md (the Recorder's Save).

use piney_data::le::Le;
use piney_data::volume::Volume;
use piney_desktop::card::savesys::{INFO_SIZE, OPERATE_DESKTOP, SaveSys};
use piney_desktop::card::{MemoryCard, NoCard};
use piney_desktop::eef::from_int;

use crate::Request;
use crate::ctrl::{Cont, Ctx, Flow, MenuCtrl, SE_OK};
use crate::menus::system::extract_menu;
use crate::spr::{font_type, make_num, slot_rows};
use crate::talk::{self, MenuTail};
use crate::window::{SelectBox, disp_square, set_type};
use piney_desktop::draw::kanji::slots::{push_slot, slot_bytes, slots};

/// gcmn's ":" and "999:59:59".
pub const STR_COLON: &[u8] = b":";
pub const STR_MAX_TIME: &[u8] = b"999:59:59";
/// A play time at or past this shows "999:59:59".
pub const TIME_LIMIT: i32 = 0x0cdf_e5c4;

/// The page's texts.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Texts {
    pub record_str: Vec<u8>,
    pub colon: Vec<u8>,
    pub max_time: Vec<u8>,
    /// `saveSysMsg` by number: four lines each (`ccKanjiStrSeparate`
    /// 0..3), or `None` where the pointer is null.
    pub messages: Vec<Option<[Vec<u8>; 4]>>,
}

impl Texts {
    /// The volume's: `recordMenuStr`'s slots, and `saveSysMsg`
    /// (`piney_data::tables::title`).
    pub fn of(volume: Volume) -> Texts {
        use crate::tables::piece;
        let record = piney_data::tables::fieldui::of(volume).record_str;
        Texts {
            record_str: slots(volume, record),
            colon: STR_COLON.to_vec(),
            max_time: STR_MAX_TIME.to_vec(),
            messages: piney_data::card_message::all(volume)
                .map(|m| m.map(|l| [piece(l, 0), piece(l, 1), piece(l, 2), piece(l, 3)]))
                .collect(),
        }
    }
}

/// `saveSys` and the cards it writes to: the seam
/// ([`crate::FieldUi::set_card`], [`crate::FieldUi::set_card_position`]).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub save_sys: SaveSys,
    pub card: Box<dyn MemoryCard>,
}

impl Default for State {
    /// Infection's until the field UI is given the disc's volume
    /// ([`crate::FieldUi::new`]).
    fn default() -> Self {
        State { save_sys: SaveSys::new(Volume::default()), card: Box::new(NoCard) }
    }
}

/// `ccThSaveSys`'s frame (priority 20, before `ccThMenu`): `MainProccess`
/// while `StartReq`'s task runs.
pub fn save_sys_task(st: &mut State, state: &piney_desktop::SaveState) {
    if st.save_sys.running {
        st.save_sys.main_proccess(st.card.as_mut(), state);
    }
}

/// What the page does after a breath.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tail {
    /// 101's close: the flips back on, back to the list, then the common
    /// tail.
    Closed,
}

impl MenuTail for Tail {
    /// The page's tails.
    fn run(self, m: &mut MenuCtrl, x: &mut Ctx) -> Option<Cont> {
        match self {
            Tail::Closed => {
                m.still = 0;
                x.req.push(Request::Still(false));
                let i = m.cur();
                m.menu_next = m.lists[i].prev;
                m.menu_status = 3;
                m.proccess = 0;
                m.wait_count = 0;
                m.init_cursors();
                common(m, x);
                None
            }
        }
    }
}

fn sys(m: &mut MenuCtrl) -> &mut SaveSys {
    &mut m.talk.record.save_sys
}

/// `RecordMenu`.
pub fn record_menu(m: &mut MenuCtrl, x: &mut Ctx) -> Flow {
    let i = m.cur();
    match m.proccess {
        0 | 1 => {
            if m.proccess == 0 {
                sys(m).start_req(OPERATE_DESKTOP);
                m.menu_status = 0;
                m.bg_status = 1;
                let (port, file) = (sys(m).port, sys(m).file_num);
                let l = &mut m.lists[i];
                l.disp = 4;
                l.index = port as i16;
                l.page = file as i16;
                l.select = l.index;
                l.sx = 4;
                m.wait_count = 0;
                m.proccess += 1;
            }
            if m.menu_status == 0 && m.wait_count == 0 {
                m.exception_disp = 1;
                m.menu_status = 1;
                let l = &mut m.lists[i];
                l.disp = 4;
                l.x = slots_wide(x);
                l.y = 2;
                sys(m).slot_select_req();
                m.cursor.init(true);
                m.proccess += 1;
            }
        }
        2 => {
            let l = &mut m.lists[i];
            l.select = l.index;
            m.select(0, 0, false, x);
            let l = &mut m.lists[i];
            l.index = l.select;
            let key = x.pushed_key();
            if key == x.save.ok() {
                m.cursor.init(true);
                let port = i32::from(m.lists[i].index);
                sys(m).load_info_req(port);
                m.menu_status = 3;
                m.lists[i].select = 0;
                m.wait_count = 10;
                m.proccess += 1;
            } else if key == x.save.cancel() {
                m.cursor.init(true);
                m.proccess = 100;
            }
        }
        3 | 6 => {
            if sys(m).result == 1 {
                m.proccess += 1;
            }
        }
        4 => {
            if m.menu_status == 0 && m.wait_count == 0 {
                m.exception_disp = 0;
                let l = &mut m.lists[i];
                l.disp = 4;
                l.x = 27;
                l.y = 12;
                l.select = l.page;
                m.cursor.init(true);
                sys(m).save_select_req();
                m.proccess += 1;
            }
        }
        5 => {
            if sys(m).result == 25 {
                m.exception_disp = 2;
                m.menu_status = 1;
                let l = &mut m.lists[i];
                l.select = l.page;
                m.select(0, 0, false, x);
                let l = &mut m.lists[i];
                l.page = l.select;
                let key = x.pushed_key();
                if key == x.save.ok() {
                    m.cursor.init(true);
                    let file = i32::from(m.lists[i].page);
                    sys(m).save_data_req(file);
                    m.menu_status = 3;
                    m.lists[i].select = 0;
                    m.wait_count = 10;
                    m.proccess += 1;
                } else if key == x.save.cancel() {
                    m.cursor.init(true);
                    m.menu_status = 3;
                    m.wait_count = 10;
                    m.proccess = 1;
                }
            }
        }
        7 => {
            if m.wait_count == 0 && sys(m).result == 1 {
                m.proccess = 4;
            }
        }
        100 => {
            sys(m).end_req();
            m.menu_status = 3;
            m.bg_status = 3;
            m.proccess += 1;
        }
        101 if m.menu_status == 0 => {
            m.exception_disp = 0;
            let prev = x.target_prev.clone();
            x.change_target(prev.as_ref());
            x.req.push(Request::WakeAll);
            crate::disp::disp(m, x);
            return talk::breathed(talk::Tail::page(Tail::Closed));
        }
        _ => {}
    }
    common(m, x);
    Flow::Done
}

/// The frame's common tail (0x00558838 on): the wait counted down, and for
/// proccess 1-99 `ccSaveSys`'s result followed.
fn common(m: &mut MenuCtrl, x: &mut Ctx) {
    let i = m.cur();
    if m.wait_count > 0 {
        m.wait_count -= 1;
    } else {
        m.wait_count = 0;
    }
    if m.proccess == 0 || m.proccess >= 100 {
        return;
    }
    let s0 = m.talk.record.save_sys.result;
    let n = s0 & 0xfff;
    let last = m.lists[i].sx as u16 as u32 | if m.lists[i].sx < 0 { 0xffff_0000 } else { 0 };
    let new = s0 != last;
    if n == 0 && m.proccess != 1 {
        m.talk.record.save_sys.next_proccess(0);
        m.menu_status = 3;
        m.wait_count = 10;
        m.proccess = 1;
    }
    if n == 2 {
        let port = i32::from(m.lists[i].index);
        m.talk.record.save_sys.load_info_req(port);
    }
    if matches!(n, 28 | 38 | 34) {
        if new {
            x.se(74);
            m.wait_count = piney_desktop::card::savesys::saved_hold(&m.talk.record.save_sys, x.pad);
        }
    } else if matches!(n, 0 | 29 | 24 | 39 | 35) && new {
        m.wait_count = 10;
    }
    let ack = s0 & 0x3000;
    if ack != 0 {
        if m.menu_status != 0 && m.menu_status != 3 {
            m.menu_status = 3;
            m.wait_count = 10;
        }
        if m.wait_count == 0 && x.pushed_ok() {
            x.se(SE_OK);
            m.talk.record.save_sys.next_proccess(0);
            m.wait_count = 10;
            m.msg.cursol = 0;
        }
    }
    let question = s0 & 0x8000;
    if question != 0 {
        if m.menu_status == 0 && m.wait_count == 0 {
            m.exception_disp = 0;
            m.menu_status = 1;
            let l = &mut m.lists[i];
            l.disp = 11;
            l.x = 6;
            l.y = 2;
            l.select = 1;
            m.cursor.init(true);
            let d = x.texts.dialog_default.clone();
            extract_menu(m, d);
        }
        if m.wait_count == 0 {
            m.select(0, 0, false, x);
            let key = x.pushed_key();
            if key == x.save.ok() {
                let sel = i32::from(m.lists[i].select);
                m.talk.record.save_sys.next_proccess(1 - sel);
                m.menu_status = 3;
                m.wait_count = 10;
            } else if key == x.save.cancel() {
                m.talk.record.save_sys.next_proccess(0);
                m.menu_status = 3;
                m.wait_count = 10;
            }
        }
    }
    m.lists[i].sx = s0 as i16;
    if m.wait_count != 0 {
        return;
    }
    let Some(Some(lines)) = x.texts.talk.record.messages.get((s0 & 0xfff) as usize).cloned() else { return };
    let names = x.save.names();
    if s0 & 0x1b000 != 0 {
        let l = |k: usize| Some(&lines[k][..]).filter(|s| !s.is_empty());
        m.msg.disp_info([l(0), l(1), l(2), l(3)], &names);
        if ack != 0 {
            m.msg.cursol = 1;
        } else if question == 0 {
            m.msg.cursol = 3;
        }
    } else if m.menu_status != 0 {
        m.msg.disp_msg(0x100, None, [Some(&lines[0]), Some(&lines[1]), Some(&lines[2])], &names);
    }
}

/// The card slots' window, in cells.
fn slots_wide(x: &Ctx) -> i16 {
    if x.texts.volume.early() { 9 } else { 11 }
}

/// `RecordMenuDisp`: the card slots (exceptionDisp 1) or the twelve files
/// with each record's name, level and play time (2).
pub fn record_menu_disp(m: &mut MenuCtrl, x: &mut Ctx) {
    let i = m.cur();
    let l = m.lists[i].clone();
    let a = m.alpha;
    let rs = x.texts.talk.record.record_str.clone();
    extract_menu(m, rs);
    slot_rows(&mut m.kanji);
    m.kanji.set_colour(7);
    m.kanji.set_alpha(a);
    let fr = x.frame_rate;
    match m.exception_disp {
        1 => {
            set_type(&mut m.win, 1);
            m.win.set_colour(7);
            m.win.set_alpha(a);
            m.win.dx = 39.0;
            m.win.dy = 96.0;
            disp_square(&mut m.win, i32::from(l.x), i32::from(l.y), None);
            for s0 in 0..i32::from(l.y) {
                if i32::from(l.index) == s0 {
                    m.cursor.disp(
                        &mut m.win,
                        SelectBox {
                            x: 39.0,
                            y: from_int(s0 * 20 + 112),
                            w: i32::from(slots_wide(x)),
                            sn: i32::from(l.index),
                            alpha: a,
                            df: 3,
                        },
                        fr,
                    );
                }
                m.kanji.dx = 53.0;
                // "Slot" and its number: one text on Japan's Vols. 1 and 2.
                if !x.texts.volume.early() {
                    m.kanji.dy = from_int(s0 * 20 + 112);
                    m.kanji.make_packet(4);
                    m.kanji.dx = 149.0;
                }
                m.kanji.dy = from_int(s0 * 20 + 112);
                m.kanji.make_packet(s0);
            }
        }
        2 => files(m, x, &l),
        _ => {}
    }
}

/// The file list (0x00559020 on).
fn files(m: &mut MenuCtrl, x: &mut Ctx, l: &crate::tables::MenuList) {
    let a = m.alpha;
    let fr = x.frame_rate;
    let s1 = 256 - ((i32::from(l.x) + 2) * 14) / 2;
    set_type(&mut m.win, 1);
    m.win.set_colour(7);
    m.win.set_alpha(a);
    m.win.dx = from_int(s1);
    m.win.dy = 64.0;
    disp_square(&mut m.win, i32::from(l.x), i32::from(l.y), None);
    font_type(&mut m.font, 1);
    m.font.shadow = false;
    let t = x.texts.talk.record.clone();
    let lv = x.texts.gt_lv.clone();
    let info = m.talk.record.save_sys.info;
    let mut s6 = 0usize;
    let mut buf = Vec::new();
    for s0 in 0..12i32 {
        let s5 = s0 & 7;
        if s5 == 0 {
            buf.clear();
            slot_rows(&mut m.setting[s6]);
        }
        if i32::from(l.page) == s0 {
            m.cursor.disp(
                &mut m.win,
                SelectBox {
                    x: from_int(s1),
                    y: from_int(s0 * 20 + 80),
                    w: i32::from(l.x),
                    sn: i32::from(l.page),
                    alpha: a,
                    df: 3,
                },
                fr,
            );
        }
        let rec = &info[INFO_SIZE * s0 as usize..INFO_SIZE * (s0 as usize + 1)];
        let c = if i32::from(rec[2] as i8) >= m.talk.record.save_sys.volume.number() {
            6
        } else if rec[3] != 0 {
            18
        } else {
            7
        };
        m.kanji.set_colour(c);
        m.setting[s6].set_colour(c);
        m.font.set_colour(c);
        m.kanji.set_alpha(a);
        m.setting[s6].set_alpha(a);
        m.font.set_alpha(a);
        let y = s0 * 20 + 80;
        m.kanji.dx = from_int(s1 + 14);
        m.kanji.dy = from_int(y);
        m.kanji.make_packet(3);
        m.font.dx = from_int(s1 + 56);
        m.font.dy = from_int(y);
        if s0 < 9 {
            make_num(&mut m.font, 1, 0);
            make_num(&mut m.font, 1, s0 + 1);
        } else {
            make_num(&mut m.font, 2, s0 + 1);
        }
        m.font.make_str(&t.colon);
        if rec[0] != 0 {
            push_slot(x.texts.volume, &mut buf, &rec[4..]);
            m.setting[s6].dx = from_int(s1 + 95);
            m.setting[s6].dy = from_int(y);
            m.setting[s6].make_packet(s5);
            m.font.dx = from_int(s1 + 220);
            m.font.dy = from_int(y);
            m.font.make_str(&lv);
            m.font.dx = from_int(s1 + 250);
            m.font.dy = from_int(y);
            let level = i32::from(rec[1] as i8);
            if level < 10 {
                make_num(&mut m.font, 1, 0);
                make_num(&mut m.font, 1, level);
            } else {
                make_num(&mut m.font, 2, level);
            }
            m.font.dx = from_int(s1 + 282);
            m.font.dy = from_int(y);
            let time = rec.read_le::<i32>(24);
            if time < TIME_LIMIT {
                let h = time / 216_000;
                let rem = time - h * 216_000;
                let mut mm = rem / 3600;
                let mut ss = (rem - mm * 3600) / 60;
                if mm < 10 {
                    mm += 100;
                }
                if ss < 10 {
                    ss += 100;
                }
                make_num(&mut m.font, 3, h);
                m.font.make_str(&t.colon);
                make_num(&mut m.font, 2, mm);
                m.font.make_str(&t.colon);
                make_num(&mut m.font, 2, ss);
            } else {
                m.font.make_str(&t.max_time);
            }
        } else {
            push_slot(x.texts.volume, &mut buf, t.record_str.get(2 * slot_bytes(x.texts.volume)..).unwrap_or(&[]));
            m.setting[s6].dx = from_int(s1 + 95);
            m.setting[s6].dy = from_int(y);
            m.setting[s6].make_packet(s5);
        }
        if s5 == 7 {
            m.setting_text[s6] = std::mem::take(&mut buf);
            s6 += 1;
        }
    }
    if 12 & 7 != 0 {
        m.setting_text[s6] = buf;
    }
}
