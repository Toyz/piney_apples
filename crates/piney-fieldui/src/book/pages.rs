//! Each book's page: `DispNN`, `PadControlNN`, `CheckItemGetNN` and the
//! reward windows `GetBookNNItem`, dispatched by `type` as `BOOK::Draw`,
//! `PadControl` and `CheckItemGet` do.

use piney_data::save::SaveData;
use piney_data::tables::book::{Book as Tables, BookMsg, Bookitem};
use piney_data::tables::sjis::encode;

use piney_desktop::draw::kanji::{Kt, full_width, full_width_marks};

use super::{Book, Env, PAD_DOWN, PAD_UP, SE_MOVE, SE_REWARD, Step, itoa_ns, save, width};
use crate::ctrl::{Ctx, Draw, MenuCtrl};
use piney_data::volume::Volume;

/// A `BOOKITEM` table (`BookNNItem`): a counter's thresholds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Table {
    T10,
    T11,
    T20,
    T21,
    T22,
    T30,
    T31,
    T32,
    T33,
    T40,
    T41,
    T50,
    T60,
    T61,
    T62,
    T70,
    T71,
    T72,
    T80,
    T81,
    T82,
}

impl Table {
    /// Its rows, before the `cnt` -1 one.
    pub fn rows(self, t: &'static Tables) -> &'static [Bookitem] {
        match self {
            Table::T10 => t.items_10,
            Table::T11 => t.items_11,
            Table::T20 => t.items_20,
            Table::T21 => t.items_21,
            Table::T22 => t.items_22,
            Table::T30 => t.items_30,
            Table::T31 => t.items_31,
            Table::T32 => t.items_32,
            Table::T33 => t.items_33,
            Table::T40 => t.items_40,
            Table::T41 => t.items_41,
            Table::T50 => t.items_50,
            Table::T60 => t.items_60,
            Table::T61 => t.items_61,
            Table::T62 => t.items_62,
            Table::T70 => t.items_70,
            Table::T71 => t.items_71,
            Table::T72 => t.items_72,
            Table::T80 => t.items_80,
            Table::T81 => t.items_81,
            Table::T82 => t.items_82,
        }
    }
}

/// A `ccMsgData`'s string `k` (1-3 the window's lines), as bytes.
fn line(m: &BookMsg, k: usize) -> Vec<u8> {
    m.str[k].map(encode).unwrap_or_default()
}

/// `BOOK::DispNN` by `type`.
pub fn disp(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    match b.ty {
        0 => disp01(b, m, x, env, draws),
        1 => disp02(b, m, x, env, draws),
        2 => disp03(b, m, x, env, draws),
        3 => disp04(b, m, x, env, draws),
        4 => disp05(b, m, x, env, draws),
        5 => disp06(b, m, x, env, draws),
        6 => disp07(b, m, x, env, draws),
        7 => disp08(b, m, x, env, draws),
        _ => {}
    }
}

/// `BOOK::PadControlNN` by `type`.
pub fn pad_control(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env) {
    match b.ty {
        0 => pad_rows(b, x, 1),
        1 | 5 | 6 => pad_rows(b, x, 2),
        2 => pad_control03(b, m, x, env),
        3 => pad_control04(b, x),
        4 => pad_control05(b, x, env),
        7 => pad_control08(b, m, x, env),
        _ => {}
    }
}

/// `BOOK::CheckItemGetNN` by `type`: the page's counters against their
/// tables once its opening wait has run down (book I's every frame).
pub fn check_item_get(b: &mut Book, env: &Env) {
    let v = b.check_value;
    let get = |b: &mut Book, t: Table, value: i32, sel: i32| b.get_book_item(env, t, value, sel);
    match b.ty {
        0 if b.wait == 0 || b.wait == 1 => {
            get(b, Table::T10, v[0], 0);
            get(b, Table::T11, v[1], 1);
        }
        1 if b.wait == 1 => {
            get(b, Table::T20, v[0], 0);
            get(b, Table::T21, v[1], 1);
            get(b, Table::T22, v[2], 2);
        }
        // The first call's row is the 1 left in the register of the
        // wait's test; the trades' table then takes row 0.
        2 if b.is_sub_win_open == 0 && b.wait == 1 => {
            get(b, Table::T30, v[0], 1);
            get(b, Table::T32, v[2], 2);
            get(b, Table::T31, v[1], 0);
            get(b, Table::T33, v[3], 3);
        }
        // CheckItemGet04 (0x004118c0): the list's page only.
        3 if b.is_sub_win_open == 0 && b.wait == 1 => {
            get(b, Table::T40, v[0], 0);
            get(b, Table::T41, v[1], 1);
        }
        // CheckItemGet05 (0x004126e0).
        4 if b.wait == 1 => get(b, Table::T50, v[0], 0),
        // CheckItemGet06, 07 (0x00412730, 0x00412890).
        5 if b.wait == 1 => {
            get(b, Table::T60, v[0], 0);
            get(b, Table::T61, v[1], 1);
            get(b, Table::T62, v[2], 2);
        }
        6 if b.wait == 1 => {
            get(b, Table::T70, v[0], 0);
            get(b, Table::T71, v[1], 1);
            get(b, Table::T72, v[2], 2);
        }
        // CheckItemGet08 (0x00412920): the Grunties' sub-window 1 its
        // own table, the food's 2 the other two.
        7 if b.wait == 1 && b.is_sub_win_open == 1 => get(b, Table::T80, v[0], 0),
        7 if b.wait == 1 && b.is_sub_win_open != 0 => {
            get(b, Table::T81, v[0], 1);
            get(b, Table::T82, v[1], 2);
        }
        _ => {}
    }
}

/// `PadControl01` (0x00410eb0), and the other pages of fixed rows: while
/// `wait` counts down nothing; with a reward window up nothing; down and up
/// (pushed) move the row between 0 and `last`.
fn pad_rows(b: &mut Book, x: &mut Ctx, last: i32) {
    if b.wait != 0 {
        b.wait -= 1;
        return;
    }
    if b.msg_disp_flag != 0 {
        return;
    }
    let push = x.pad.push.bits();
    if push & PAD_DOWN != 0 {
        if b.sel != last {
            b.key_wait = 2;
            x.se(SE_MOVE);
            b.sel += 1;
        }
    } else if push & PAD_UP != 0 && b.sel != 0 {
        b.key_wait = 2;
        x.se(SE_MOVE);
        b.sel -= 1;
    }
}

/// The page's title, centred over its window (`strlen / 2` glyphs 20
/// wide), 10 below the window's top, in colour 7 and the large font
/// (`BOOK`'s `ccInitKanji(32, 2)`, 1 in Japan).
fn title(b: &mut Book, m: &MenuCtrl, text: &str, draws: &mut Vec<Draw>) {
    let (y, w, _) = Book::ofs(m, b.ty);
    let raw = encode(text);
    let width = (w + 2) * 14;
    let glyphs = (raw.len() / 2) as i32;
    let x = (512 - width) / 2 + (((width - glyphs * 20) as u32) >> 1) as i32;
    b.title.dx = piney_desktop::eef::from_int(x);
    b.title.dy = piney_desktop::eef::from_int(y + 10);
    b.title.set_colour(super::COL_TEXT);
    Book::text_of(&b.title, draws, raw, Kt::LargeProportional);
}

/// The time `playTime` (frames) makes: hours, minutes, seconds, with a
/// carry where seconds or minutes come to 60.
fn hms(frames: i32) -> (i32, i32, i32) {
    let s = frames / 60;
    let mut h = s / 3600;
    let r = s % 3600;
    let mut mi = r / 60;
    let mut sec = r % 60;
    if sec == 60 {
        mi += 1;
        sec = 0;
    }
    if mi == 60 {
        h += 1;
        mi = 0;
    }
    (h, mi, sec)
}

/// A help line `DispMsg` shows with one of its strings replaced (gcmn's
/// `ccMsgData` patched in place), unless a reward window is up.
fn help(m: &mut MenuCtrl, x: &Ctx, b: &Book, msg: &BookMsg, k: usize, text: Vec<u8>) {
    if b.msg_disp_flag != 0 {
        return;
    }
    let mut lines: [Option<Vec<u8>>; 3] = [1, 2, 3].map(|i| msg.str[i].map(encode));
    lines[k - 1] = Some(text);
    let names = x.save.names();
    let name = msg.str[0].map(encode);
    m.msg.disp_msg(msg.emode, name.as_deref(), [lines[0].as_deref(), lines[1].as_deref(), lines[2].as_deref()], &names);
}

/// `countStopMsg[volumeNum - 1]` in `BookCounterStopHelpMsg`'s third
/// string, while `wait` is 0; the Japanese discs in its second, Vols. 1 and 2
/// at once.
fn counter_stop(m: &mut MenuCtrl, x: &Ctx, b: &Book, env: &Env) {
    if b.wait != 0 && !env.early {
        return;
    }
    let text = usize::try_from(env.volume.number() - 1)
        .ok()
        .and_then(|k| env.t.count_stop.get(k).copied().flatten())
        .map(encode)
        .unwrap_or_default();
    help(m, x, b, &env.t.counter_stop_help, if env.japan { 2 } else { 3 }, text);
}

/// How wide the Japanese discs take `text` to be: `strlen / 2` glyphs of 14.
fn cells(text: &str) -> i32 {
    (encode(text).len() / 2) as i32 * 14
}

/// `before`, `n`, `after` (`"%s%d%s"`) with the number as the disc writes it.
fn counted(env: &Env, before: &str, n: i32, after: &str) -> Vec<u8> {
    [encode(before), env.count(n, after)].concat()
}

/// `Disp01` (0x00410410): book I, the areas visited and the play time.
fn disp01(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    let t = env.t;
    title(b, m, t.title1, draws);
    let (y, w, _) = Book::ofs(m, b.ty);
    let x0 = Book::left(w) + 28;
    let y0 = y + 50;
    let save = &x.save.save;
    let areas = i32::from(save.i16(save::AREA_COUNT));
    b.check_value[0] = b.check_book_limit(env, 0, areas);
    b.at(1, x0, y0);
    if b.sel == 0 {
        b.cur_x = x0;
        b.cur_y = y0;
    }
    b.over_colour(1);
    b.text(draws, 1, encode(t.area_msg), Kt::SmallProportional);
    let area_w = width(x, &encode(t.area_msg));
    // Where the two counts stand.
    let (areas_x, time_x) =
        if env.japan { (cells(t.area_msg) + 14, cells(t.time_msg) + 14) } else { (area_w + 14, area_w - 18) };
    b.at(2, x0 + areas_x, y0);
    b.over_colour(2);
    b.text(draws, 2, env.number(&format!("{areas:5}"), t.cnt0), env.number_kt());
    if b.help_disp != 0 && b.sel == 0 {
        if b.count_over == 0 {
            let line = [counted(env, t.cnt1, areas, t.cnt0), encode(t.cnt2)].concat();
            help(m, x, b, &t.help10, 3, line);
        } else {
            counter_stop(m, x, b, env);
        }
    }
    if b.sel == 1 {
        b.cur_x = x0;
        b.cur_y = y0 + 20;
    }
    let (h, mi, s) = hms(x.save.save.i32(save::PLAY_TIME));
    let value = s + h * 10000 + mi * 100;
    b.check_value[1] = b.check_book_limit(env, 1, value);
    b.at(3, x0, y0 + 20);
    b.over_colour(3);
    b.text(draws, 3, encode(t.time_msg), Kt::SmallProportional);
    let long = env.number(&format!("{h:3}:{mi:02}:{s:02}"), "");
    let short = env.number(&format!("{h}:{mi:02}:{s:02}"), "");
    b.at(4, x0 + time_x, y0 + 20);
    b.over_colour(4);
    b.text(draws, 4, long, env.number_kt());
    if b.help_disp != 0 && b.sel == 1 {
        if b.count_over == 0 {
            let cnt3 = encode(t.cnt3);
            let line = if env.japan { [short, cnt3].concat() } else { [&cnt3[..], &short, b"."].concat() };
            help(m, x, b, &t.help11, 2, line);
        } else {
            counter_stop(m, x, b, env);
        }
    }
}

/// A counter row of books II, VI and VII: the label, its count in fixed
/// digits (`%5d`), its help line with the count (`wrap.0` count
/// `bookCnt0` `wrap.1`) or the counter-stop line at a cap.
#[derive(Clone)]
struct Row<'a> {
    label: &'a str,
    value: i32,
    /// `msg[k]`'s colour is set for the count; Disp02's first row sets
    /// the label's twice and the count's only at a cap.
    number_colour: bool,
    help: &'a BookMsg,
    /// The help's line the count goes in.
    help_line: usize,
    /// The label's x, the row's line and its count's x.
    x: i32,
    y: i32,
    num_x: i32,
    /// Around the count in the help line: `bookCnt1` and `bookCnt2`, or
    /// book VII's `bookEncountMsg` and `bookEncountMsg2`.
    wrap: (&'a str, &'a str),
}

/// Row `k` of a page of counter rows, the label at x0: `msg[1 + 2k]` the
/// label, `msg[2 + 2k]` the count.
fn counter_row(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>, k: i32, row: &Row) {
    let t = env.t;
    let (x0, y) = (row.x, row.y);
    if b.sel == k {
        b.cur_x = x0;
        b.cur_y = y;
    }
    b.check_value[k as usize] = b.check_book_limit(env, k, row.value);
    let (label, num) = (1 + 2 * k as usize, 2 + 2 * k as usize);
    b.at(label, x0, y);
    b.over_colour(label);
    b.text(draws, label, encode(row.label), Kt::SmallProportional);
    b.at(num, row.num_x, y);
    if row.number_colour {
        b.over_colour(num);
    } else {
        b.over_colour(label);
        if b.count_over != 0 {
            b.msg[num].set_colour(super::COL_OVER);
        }
    }
    b.text(draws, num, env.number(&format!("{:5}", row.value), t.cnt0), env.number_kt());
    if b.help_disp != 0 && b.sel == k {
        if b.count_over == 0 {
            let line = [counted(env, row.wrap.0, row.value, t.cnt0), encode(row.wrap.1)].concat();
            help(m, x, b, row.help, row.help_line, line);
        } else {
            counter_stop(m, x, b, env);
        }
    }
}

/// `Disp02` (0x00413590): book II, the magic portals opened and the
/// fields and dungeons whose portals are all opened.
fn disp02(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    let t = env.t;
    title(b, m, t.title2, draws);
    let (y, w, _) = Book::ofs(m, b.ty);
    let (x0, y0) = (Book::left(w) + 28, y + 50);
    let num_x = if env.japan {
        x0 + cells(t.magic_circle_all_open_msg)
    } else {
        x0 + width(x, &encode(t.magic_circle_all_open_msg2)) + 28
    };
    let save = &x.save.save;
    let counts = [0x6864, 0x6866, 0x6868].map(|a| i32::from(save.i16(a)));
    let rows = [
        (t.magic_circle_msg, &t.help20, false),
        (t.magic_circle_all_open_msg, &t.help21, true),
        (t.magic_circle_all_open_msg2, &t.help22, true),
    ];
    for (k, (label, help, number_colour)) in rows.into_iter().enumerate() {
        let (y, wrap) = (y0 + 20 * k as i32, (t.cnt1, t.cnt2));
        let row = Row { label, value: counts[k], number_colour, help, help_line: 3, x: x0, y, num_x, wrap };
        counter_row(b, m, x, env, draws, k as i32, &row);
    }
}

/// `Disp04` (0x00415790): book IV, the enemies. The kinds slain of the
/// 303 (its cap row 0; all of them row 1's 999999999), then a page of the
/// list, each with its number and how many were slain; with its
/// sub-window open, the enemy's data from `enemyTbl`.
fn disp04(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    let t = env.t;
    title(b, m, t.title4, draws);
    let (y, w, _) = Book::ofs(m, b.ty);
    let left = Book::left(w);
    let x0 = left + 28;
    if b.is_sub_win_open != 0 {
        disp04_sub(b, m, x, env, draws, (x0, y + 50));
        return;
    }
    let pages = b.scroll.page_index_num.max(0);
    let mut yy = y + 90;
    for i in 1..=pages {
        let j = i + b.scroll.page_top - 1;
        let e = b.enemy_data.get(j as usize).cloned().unwrap_or_default();
        let colour = if e.kill_cnt == 0 { 16 } else { super::COL_TEXT };
        let name = i as usize;
        b.at(name, x0, yy);
        b.msg[name].set_colour(colour);
        if b.sel == 1 && b.scroll.all_index == j {
            b.cur_x = x0;
            b.cur_y = yy;
        }
        // The Japanese discs write the number with the name and the count apart,
        // America the number and the count over the name.
        let (row, count_x, count) = if env.japan {
            let row = [format!("{:03}:", j + 1).as_bytes(), &e.name].concat();
            (full_width(&row), 182, env.number(&format!("{:2}", e.kill_cnt), t.cnt0))
        } else {
            let count = format!("{:03}:                      {:2}", j + 1, e.kill_cnt);
            ([b"      ", &e.name[..]].concat(), 0, count.into_bytes())
        };
        b.text(draws, name, row, Kt::SmallProportional);
        let k = (i + pages) as usize;
        b.at(k, x0 + count_x, yy);
        b.msg[k].set_colour(colour);
        b.text(draws, k, count, env.number_kt());
        yy += 20;
    }
    b.now = b.scroll.all_index;
    let slain = b.enemy_data.iter().take(super::ENEMIES).filter(|e| e.kill_cnt != 0).count() as i32;
    b.check_value[0] = b.check_book_limit(env, 0, slain);
    let y0 = y + 50;
    let all = b.enemy_data.iter().take(super::ENEMIES).all(|e| e.kill_cnt != 0);
    b.check_value[1] = if all { 999_999_999 } else { 0 };
    if env.quarantine() {
        b.count_over = i32::from(all);
    }
    b.at(0, x0, y0);
    b.over_colour(0);
    let gap = if env.japan { "" } else { "       " };
    let of = env.number(&format!("{gap}{slain:4}/{}", super::ENEMIES), "");
    b.text(draws, 0, [encode(t.enemy_list), of].concat(), env.number_kt());
    if b.sel == 0 {
        b.cur_x = x0;
        b.cur_y = y0;
    }
    if b.help_disp != 0 && b.sel == 0 {
        if b.count_over == 0 {
            let l1 = counted(env, t.enemy_list_msg0, slain, t.enemy_list_msg1);
            let l2 = (!env.japan).then(|| encode(t.enemy_list_msg2));
            if b.msg_disp_flag == 0 {
                help40(m, x, env, LIST_MODE, &[Some(l1), l2, None]);
            }
        } else {
            counter_stop(m, x, b, env);
        }
    }
    if b.help_disp != 0 && b.sel != 0 {
        let e = b.enemy_data.get(b.now as usize).cloned().unwrap_or_default();
        let slain = itoa_ns(e.kill_cnt);
        let (before, after, ok) = (encode(t.enemy_slain_msg0), encode(t.enemy_slain_msg1), encode(t.char_msg2));
        let lines = if env.japan {
            [Some([e.name, before].concat()), Some([full_width(&slain), after].concat()), Some(ok)]
        } else {
            [Some([&before[..], &e.name, b" ", &slain, &after].concat()), Some(ok), None]
        };
        help40(m, x, env, LIST_MODE, &lines);
        open_button(b, x, env);
    }
    b.win.dx = piney_desktop::eef::from_int(left + 34);
    b.win.dy = piney_desktop::eef::from_int(y + 70);
    crate::window::disp_line_h(&mut b.win, 13);
}

/// A list row's button, under its help: what opens the row's sub-window.
fn open_button(b: &mut Book, x: &Ctx, env: &Env) {
    let (y, face) = if env.japan { (416.0, 0) } else { (396.0, 3) };
    b.button.dx = env.list_button_x();
    b.button.dy = y;
    crate::window::disp_button(&mut b.button, face, x.count, x.frame_rate);
}

/// The button that goes back to a book's list, at `at`.
fn back_button(b: &mut Book, x: &Ctx, env: &Env, at: (f32, f32)) {
    (b.button.dx, b.button.dy) = at;
    crate::window::disp_button(&mut b.button, if env.japan { 3 } else { 0 }, x.count, x.frame_rate);
}

/// Disp04 with its sub-window open: the enemy `now` from `enemyTbl`
/// (level, HP, SP with an HP of 10000 or more in `cheatHpStr`'s digits,
/// its two spells `mag0`, `mag1`, its three items), its weakness by its
/// protect points, and where one was last slain.
fn disp04_sub(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>, (x0, y0): (i32, i32)) {
    let t = env.t;
    let (y, w, _) = Book::ofs(m, b.ty);
    let left = Book::left(w);
    let now = b.now;
    let e = b.enemy_data.get(now as usize).cloned().unwrap_or_default();
    let tables = piney_data::tables::battle::of(x.texts.volume);
    let row = usize::try_from(now).ok().and_then(|i| tables.enemies.get(i));
    let mut put = |b: &mut Book, k: usize, at: (i32, i32), text: Vec<u8>, kt: Kt| {
        b.at(k, at.0, at.1);
        b.msg[k].set_colour(super::COL_TEXT);
        b.text(draws, k, text, kt);
    };
    let mut name = encode(t.enemy_name);
    name.extend_from_slice(&e.name);
    put(b, 1, (x0 + 42, y0), name, Kt::SmallProportional);
    put(b, 2, (x0, y0 + 40), encode(t.enemy_data), Kt::SmallProportional);
    put(b, 3, (x0, y0 + 60), encode(t.enemy_level), Kt::SmallProportional);
    let level = row.map_or(0, |r| i32::from(r.param.base.level));
    let wide = |text: Vec<u8>| if env.japan { full_width_marks(&text) } else { text };
    put(b, 4, (x0 + 56, y0 + 60), wide(itoa(level)), Kt::SmallProportional);
    put(b, 5, (x0, y0 + 80), encode(t.enemy_hp), Kt::SmallProportional);
    let hp = row.map_or(0, |r| i32::from(r.param.max_hp));
    let hp_text = if hp < 10000 {
        itoa(hp)
    } else {
        let n = hp % 10000;
        let cheat = &x.texts.cheat_hp;
        let d = |k: i32| cheat.get(k as usize).copied().unwrap_or(b' ');
        vec![d(n / 1000), d(n % 1000 / 100), d(n % 100 / 10), d(n % 10)]
    };
    put(b, 6, (x0 + 56, y0 + 80), wide(hp_text), Kt::SmallProportional);
    put(b, 7, (x0, y0 + 100), encode(t.enemy_sp), Kt::SmallProportional);
    let sp = row.map_or(0, |r| i32::from(r.param.max_sp));
    put(b, 8, (x0 + 56, y0 + 100), wide(itoa(sp)), Kt::SmallProportional);
    put(b, 9, (x0, y0 + 140), encode(t.enemy_skill), Kt::SmallProportional);
    let skill = |id: i32| x.texts.items.skill(id).map(|s| s.name.clone()).unwrap_or_default();
    let (mag0, mag1) = row.map_or((0, 0), |r| (r.skill.mag0, r.skill.mag1));
    // Mutation on: bosses 203-206 (`base.id`) show "Unknown" there.
    let unknown = env.later && row.is_some_and(|r| (203..=206).contains(&r.param.base.id));
    let first = if unknown {
        encode(t.unknown)
    } else if mag0 != 0 {
        skill(mag0)
    } else {
        encode(t.nothing)
    };
    put(b, 10, (x0, y0 + 160), first, Kt::SmallProportional);
    if mag1 != 0 {
        put(b, 11, (x0, y0 + 180), skill(mag1), Kt::SmallProportional);
    } else {
        b.at(11, x0, y0 + 180);
        b.msg[11].set_colour(super::COL_TEXT);
    }
    let (xi, yi) = (left + 28 + 126, y + 50);
    put(b, 12, (xi, yi + 40), encode(t.enemy_item), Kt::SmallProportional);
    let items = row.map_or([0; 3], |r| r.param.item);
    for (k, &item) in items.iter().enumerate() {
        let at = (xi, yi + 60 + 20 * k as i32);
        let slot = 13 + k;
        if item != 0 {
            let text = x.texts.items.item_name(item >> 16, item & 0xffff);
            put(b, slot, at, text, Kt::SmallProportional);
        } else if k == 0 {
            put(b, slot, at, encode(t.nothing), Kt::SmallProportional);
        } else {
            b.at(slot, at.0, at.1);
            b.msg[slot].set_colour(super::COL_TEXT);
        }
    }
    b.win.dx = piney_desktop::eef::from_int(left + 34);
    b.win.dy = piney_desktop::eef::from_int(y + 70);
    crate::window::disp_line_h(&mut b.win, 14);
    b.win.dx = piney_desktop::eef::from_int(left + 34);
    b.win.dy = piney_desktop::eef::from_int(y + 170);
    crate::window::disp_line_h(&mut b.win, 6);
    b.win.dx = piney_desktop::eef::from_int(left + 140);
    b.win.dy = piney_desktop::eef::from_int(y + 77);
    crate::window::disp_line_v(&mut b.win, 7);
    let weak = match row.map(|r| (r.param.max_pp, r.param.p_def_pp, r.param.m_def_pp)) {
        Some((-1, _, _)) => t.enemy_weak0,
        Some((_, p, mg)) if p < mg => t.enemy_weak1,
        _ => t.enemy_weak2,
    };
    b.at(16, left + 35, y + 250);
    b.msg[16].set_colour(super::COL_OVER);
    b.text(draws, 16, encode(weak), Kt::SmallProportional);
    // enemyKillArea[now]: the server and the area's three words.
    let save = &x.save.save;
    let at = save::KILL_AREA + 8 * now.max(0) as usize;
    let server = i32::from(save.i16(at));
    let mut l2 = b"#B".to_vec();
    l2.extend_from_slice(
        &usize::try_from(server).ok().and_then(|k| t.server.get(k).copied().flatten()).map(encode).unwrap_or_default(),
    );
    for k in 0..3 {
        if !env.japan {
            l2.push(b' ');
        }
        let id = i32::from(save.i16(at + 2 + 2 * k));
        l2.extend_from_slice(&x.texts.words.word(id).map(|w| w.text.clone()).unwrap_or_default());
    }
    l2.extend_from_slice(b"#W");
    // America from Mutation on spaces the last line in.
    let mut back = if env.american() { b" ".to_vec() } else { Vec::new() };
    back.extend_from_slice(&encode(t.back_msg));
    let (mut l1, mut l2) = (encode(t.enemy_encount_msg0), l2);
    if env.japan {
        // "Last met at" follows the place.
        std::mem::swap(&mut l1, &mut l2);
    }
    help40(m, x, env, SUB_MODE, &[Some(l1), Some(l2), Some(back)]);
    // Mutation on moves it left to 55, as the list's moved right.
    let button_x = match (env.japan, env.later) {
        (true, _) => 61.0,
        (_, true) => 55.0,
        _ => 71.0,
    };
    back_button(b, x, env, (button_x, 416.0));
}

/// `BookHelp40.emode` as America's `Disp04` writes it from Mutation on
/// before each `DispMsg`: 0x100 on the list, 0x1100 in the sub-window (MUT
/// gcmn 0x004298a0, 0x0042ab30); the others keep their table's.
const LIST_MODE: i32 = 0x100;
const SUB_MODE: i32 = 0x1100;

/// `BookHelp40` with its three lines written (America's from Mutation on
/// its `emode` too), then `DispMsg`.
fn help40(m: &mut MenuCtrl, x: &Ctx, env: &Env, emode: i32, lines: &[Option<Vec<u8>>; 3]) {
    let msg = &env.t.help40;
    let emode = if env.american() { emode } else { msg.emode };
    let names = x.save.names();
    let name = msg.str[0].map(encode);
    m.msg.disp_msg(emode, name.as_deref(), [lines[0].as_deref(), lines[1].as_deref(), lines[2].as_deref()], &names);
}

/// `saveData` +0x7474: the nine Grunties' counts (`ccGetNpcParam(145 +
/// i)`), +0x7446 the sixteen foods' (`gimmickTbl[22 + i]`).
const GRUNTY: usize = 0x7474;
const FOOD: usize = 0x7446;

/// `Disp08` (0x00419740): book VIII. Its menu (the Grunties, their food),
/// then the Grunties met and how often (row 0's reward all nine), or the
/// food given in all (its cap) and a page of the sixteen foods.
fn disp08(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    let t = env.t;
    title(b, m, t.title8, draws);
    let (y, w, _) = Book::ofs(m, b.ty);
    let left = Book::left(w);
    let (x0, y0) = (left + 28, y + 50);
    let save = &x.save.save;
    let hidden = encode(t.hidden_name);
    match b.is_sub_win_open {
        0 => {
            for (k, (label, help)) in
                [(t.puchi_list, &t.help80), (t.puchi_food_list, &t.help81)].into_iter().enumerate()
            {
                let yy = y0 + 20 * k as i32;
                b.at(k, x0, yy);
                b.msg[k].set_colour(super::COL_TEXT);
                b.text(draws, k, encode(label), Kt::SmallProportional);
                if b.sel == k as i32 {
                    b.cur_x = x0;
                    b.cur_y = yy;
                    b.button.dx = env.list_button_x();
                    b.button.dy = 394.0;
                    crate::window::disp_button(&mut b.button, if env.japan { 0 } else { 3 }, x.count, x.frame_rate);
                    let lines = [help.str[1].map(encode), Some(encode(t.char_msg2)), help.str[3].map(encode)];
                    disp_help(m, x, help, &lines);
                }
            }
        }
        1 => {
            // The headings' x, their second column's and the counts'.
            let (head_x, cnt_x, num_x) =
                if env.japan { (x0 - 14, x0 + 140, x0 + 126) } else { (x0, x0 + 126, x0 + 182) };
            for (k, (label, at)) in
                [(t.puchi_list, (head_x, y0)), (t.puchi_name, (head_x, y0 + 20)), (t.puchi_cnt, (cnt_x, y0 + 20))]
                    .into_iter()
                    .enumerate()
            {
                let i = 20 + k;
                b.at(i, at.0, at.1);
                b.msg[i].set_colour(super::COL_TEXT);
                b.text(draws, i, encode(label), Kt::SmallProportional);
            }
            let all = (0..9).all(|i| save.i16(GRUNTY + 2 * i) != 0);
            // Mutation on: all nine met is `countOver`, the names in its
            // colour (from Outbreak on the counts too).
            if env.later {
                b.count_over = i32::from(all);
            }
            let count_over = b.count_over != 0;
            let over = |on: bool, colour| if on && count_over { super::COL_OVER } else { colour };
            let mut yy = y0 + 40;
            for i in 0..9usize {
                let cnt = i32::from(save.i16(GRUNTY + 2 * i));
                let colour = if cnt == 0 { 16 } else { super::COL_TEXT };
                let (name_colour, count_colour) = (over(env.later, colour), over(env.outbreak(), colour));
                b.at(i, x0, yy);
                b.msg[i].set_colour(if cnt == 0 { 16 } else { name_colour });
                let name =
                    if cnt != 0 { x.texts.npc_names.get(145 + i).cloned().unwrap_or_default() } else { hidden.clone() };
                b.text(draws, i, name, Kt::SmallProportional);
                b.at(10 + i, num_x, yy);
                b.msg[10 + i].set_colour(if cnt == 0 { 16 } else { count_colour });
                b.text(draws, 10 + i, env.number(&format!("{cnt:5}"), t.cnt0), env.number_kt());
                yy += 20;
            }
            b.check_value[0] = if all { 999_999_999 } else { 0 };
            // Outbreak on: no help under the first reward, and the
            // counter's stop once all are met.
            match (env.outbreak(), b.reward08, b.count_over != 0) {
                (true, true, _) => {}
                (true, false, true) => counter_stop(m, x, b, env),
                _ => {
                    help82(m, x, env, &[Some(encode(t.back_msg)), None, None]);
                    back_button(b, x, env, (env.list_button_x(), 372.0));
                }
            }
        }
        2 => {
            let food = |k: i32| i32::from(save.i16(FOOD + 2 * k.max(0) as usize));
            let total: i32 = (0..16).map(food).sum();
            let gimmicks = piney_data::tables::battle::of(x.texts.volume).gimmicks;
            let gim_name = |k: i32| {
                usize::try_from(22 + k)
                    .ok()
                    .and_then(|i| gimmicks.get(i))
                    .and_then(|g| g.param.base.name)
                    .map(encode)
                    .unwrap_or_default()
            };
            let pages = b.scroll.page_index_num.max(0);
            let mut yy = y0 + 40;
            for s in 0..pages {
                let j = s + b.scroll.page_top;
                if b.sel != 0 && b.scroll.all_index == j {
                    b.cur_x = x0;
                    b.cur_y = yy;
                    b.now = b.scroll.all_index;
                }
                let cnt = food(j);
                let colour = if cnt == 0 { 16 } else { super::COL_TEXT };
                let k = s as usize;
                b.at(k, x0, yy);
                b.msg[k].set_colour(colour);
                b.text(draws, k, if cnt == 0 { hidden.clone() } else { gim_name(j) }, Kt::SmallProportional);
                let n = (s + pages) as usize;
                b.at(n, x0 + 154, yy);
                b.msg[n].set_colour(colour);
                b.text(draws, n, amount(env, &format!("{cnt:5}"), t.puchi_num), env.number_kt());
                yy += 20;
            }
            b.check_value[0] = b.check_book_limit(env, 0, total);
            b.at(33, x0, y0);
            b.over_colour(33);
            if env.japan {
                let sum = env.number(&format!("{total:6}"), t.puchi_num);
                b.text(draws, 33, [encode(t.puchi_food_total), sum].concat(), Kt::SmallProportional);
            } else {
                b.text(draws, 33, encode(t.puchi_food_total), Kt::SmallProportional);
                b.at(34, x0 + 146, y0);
                b.over_colour(34);
                b.text(draws, 34, format!("{total:6}").into_bytes(), Kt::SmallProportional);
            }
            if b.sel == 0 {
                b.cur_x = x0;
                b.cur_y = y0;
            }
            if b.help_disp != 0 {
                let button = (env.list_button_x(), if env.japan { 416.0 } else { 396.0 });
                let back = Some(encode(t.back_msg));
                if b.sel == 0 {
                    if b.count_over == 0 {
                        let (sum, what) = (env.count(total, t.puchi_num), encode(t.puchi_food_total2));
                        let sum = [sum, encode(t.cnt2)].concat();
                        back_button(b, x, env, button);
                        let lines = if env.japan {
                            [Some(what), Some(sum), back]
                        } else {
                            [Some([sum, what].concat()), back, None]
                        };
                        if b.msg_disp_flag == 0 {
                            help82(m, x, env, &lines);
                        }
                    } else {
                        counter_stop(m, x, b, env);
                    }
                } else {
                    // America's count is overwritten by the strcpy that
                    // follows its sprintf: its line is the food's name and
                    // `bookPuchiFood` alone.
                    let name = [gim_name(b.now), encode(t.puchi_food)].concat();
                    back_button(b, x, env, button);
                    let lines = if env.japan {
                        [Some(name), Some(env.count(food(b.now), t.puchi_food_num)), back]
                    } else {
                        [Some(name), back, None]
                    };
                    if b.msg_disp_flag == 0 {
                        help82(m, x, env, &lines);
                    }
                }
            }
            let all = (0..16).all(|k| food(k) != 0);
            b.check_value[1] = if all { 999_999_999 } else { 0 };
            b.win.dx = piney_desktop::eef::from_int(left + 34);
            b.win.dy = piney_desktop::eef::from_int(y + 70);
            crate::window::disp_line_h(&mut b.win, if env.japan { 14 } else { 11 });
        }
        _ => {}
    }
}

/// A list row's amount with its unit, which America writes in ASCII digits.
fn amount(env: &Env, ascii: &str, unit: &str) -> Vec<u8> {
    if env.japan { env.number(ascii, unit) } else { [ascii.as_bytes(), &encode(unit)].concat() }
}

/// `msg`'s `DispMsg` with its three lines as given (the game patched
/// some of them in place).
fn disp_help(m: &mut MenuCtrl, x: &Ctx, msg: &BookMsg, lines: &[Option<Vec<u8>>; 3]) {
    let names = x.save.names();
    let name = msg.str[0].map(encode);
    m.msg.disp_msg(msg.emode, name.as_deref(), [lines[0].as_deref(), lines[1].as_deref(), lines[2].as_deref()], &names);
}

/// `BookHelp82` with its three lines written, then `DispMsg`.
fn help82(m: &mut MenuCtrl, x: &Ctx, env: &Env, lines: &[Option<Vec<u8>>; 3]) {
    disp_help(m, x, &env.t.help82, lines);
}

/// `Disp05` (0x00417170): book V, the presents. The gold given to the
/// seventeen members in all (the `present`s summed, its cap row 0), then a
/// page of the members, each with what was given; on a member's row, its
/// help: the gold given, the time in the party, the friendliness.
fn disp05(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    let t = env.t;
    title(b, m, t.title5, draws);
    let (y, w, _) = Book::ofs(m, b.ty);
    let left = Book::left(w);
    let x0 = left + 28;
    let pages = b.scroll.page_index_num.max(0);
    let mut yy = y + 90;
    for i in 1..=pages {
        let j = i + b.scroll.page_top - 1;
        if b.sel == 1 && b.scroll.all_index == j {
            b.now = b.scroll.all_index;
            b.cur_x = x0;
            b.cur_y = yy;
        }
        let c = b.char_data.get(j as usize).cloned().unwrap_or_default();
        let colour = if c.is_friend == -1 { 0 } else { super::COL_TEXT };
        let name = i as usize;
        b.at(name, x0, yy);
        b.msg[name].set_colour(colour);
        b.text(draws, name, c.name.clone(), Kt::SmallProportional);
        let k = (i + pages) as usize;
        b.at(k, x0 + if env.japan { 168 } else { 154 }, yy);
        b.msg[k].set_colour(colour);
        b.text(draws, k, amount(env, &format!("{:7}", c.present), t.gp), env.number_kt());
        yy += 20;
    }
    let money: i32 = b.char_data.iter().take(env.members()).map(|c| c.present).sum();
    let y0 = y + 50;
    if b.sel == 0 {
        b.cur_x = x0;
        b.cur_y = y0;
    }
    b.check_value[0] = b.check_book_limit(env, 0, money);
    b.at(0, x0, y0);
    b.over_colour(0);
    if env.japan {
        let total = env.number(&format!(" {money:9}"), t.gp);
        b.text(draws, 0, [encode(t.present_total), total].concat(), Kt::SmallProportional);
    } else {
        b.over_colour(1);
        b.text(draws, 0, encode(t.present_total), Kt::SmallProportional);
        b.at(1, x0 + 138, y0);
        b.text(draws, 1, amount(env, &format!("{money:9}"), t.gp), Kt::SmallFixed);
    }
    // America ends its lines with a full stop.
    let stop: &[u8] = if env.japan { b"" } else { b"." };
    if b.help_disp != 0 && b.sel == 0 {
        if b.count_over == 0 {
            // BookHelp50's strings after these are left NULL.
            let (what, sum) = (encode(t.present_total2), env.count(money, t.gp));
            let lines = if env.japan {
                [Some(what), Some([sum, encode(t.cnt2)].concat()), None]
            } else {
                [Some([&what[..], &sum, stop].concat()), None, None]
            };
            if b.msg_disp_flag == 0 {
                help50(m, x, env, &lines);
            }
        } else {
            counter_stop(m, x, b, env);
        }
    }
    if b.help_disp != 0 && b.sel != 0 {
        let c = b.char_data.get(b.now as usize).cloned().unwrap_or_default();
        let (h, mi, s) = hms(c.party_time * 60);
        let l1 = [&counted(env, t.present2, c.present, t.gp)[..], stop].concat();
        let time = env.number(&format!("{h}:{mi:02}:{s:02}"), "");
        let l2 = [encode(t.play_time), time, encode(t.time)].concat();
        let l3 = counted(env, t.friendly, c.friendship, t.friendly1);
        if b.msg_disp_flag == 0 {
            help50(m, x, env, &[Some(l1), Some(l2), Some(l3)]);
        }
    }
    b.win.dx = piney_desktop::eef::from_int(left + 34);
    b.win.dy = piney_desktop::eef::from_int(y + 70);
    crate::window::disp_line_h(&mut b.win, if env.japan { 18 } else { 13 });
}

/// `BookHelp50` with its three lines written, then `DispMsg`.
fn help50(m: &mut MenuCtrl, x: &Ctx, env: &Env, lines: &[Option<Vec<u8>>; 3]) {
    let msg = &env.t.help50;
    let names = x.save.names();
    let name = msg.str[0].map(encode);
    m.msg.disp_msg(msg.emode, name.as_deref(), [lines[0].as_deref(), lines[1].as_deref(), lines[2].as_deref()], &names);
}

/// `Disp06` (0x00417d80): book VI, the boxes opened (`saveData` +0x7440),
/// the objects broken (+0x7442) and the idols opened (+0x746e), each
/// count 250 past the labels.
fn disp06(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    let t = env.t;
    title(b, m, t.title6, draws);
    let (y, w, _) = Book::ofs(m, b.ty);
    let (x0, y0) = (Book::left(w) + 28, y + 50);
    let save = &x.save.save;
    let counts = [0x7440, 0x7442, 0x746e].map(|a| i32::from(save.i16(a)));
    let rows = [(t.box_open, &t.help60), (t.break_cnt, &t.help61), (t.idol_cnt, &t.help62)];
    for (k, (label, help)) in rows.into_iter().enumerate() {
        let (y, num_x, wrap) = (y0 + 20 * k as i32, x0 + 250, (t.cnt1, t.cnt2));
        let row = Row { label, value: counts[k], number_colour: true, help, help_line: 3, x: x0, y, num_x, wrap };
        counter_row(b, m, x, env, draws, k as i32, &row);
    }
}

/// `Disp07` (0x00418a60): book VII, under `bookFountain` (`msg[7]`) the
/// encounters at the springs (`saveData` +0x7470) and with the mushrooms'
/// grandfather (+0x7472), and a line lower the symbols (+0x7444), each
/// count 182 past the labels.
fn disp07(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    let t = env.t;
    title(b, m, t.title7, draws);
    let (y, w, _) = Book::ofs(m, b.ty);
    let (x0, y0) = (Book::left(w) + 28, y + 50);
    b.at(7, x0, y0);
    b.msg[7].set_colour(super::COL_TEXT);
    b.text(draws, 7, encode(t.fountain), Kt::SmallProportional);
    let save = &x.save.save;
    let counts = [0x7470, 0x7472, 0x7444].map(|a| i32::from(save.i16(a)));
    let encount = (t.encount_msg, t.encount_msg2);
    // The Japanese discs say the springs' encounters in one line less.
    let (num_x, met) = if env.japan { (x0 + 168, 2) } else { (x0 + 182, 3) };
    let rows = [
        (t.mush, &t.help70, met, y0 + 20, encount),
        (t.granpa, &t.help71, met, y0 + 40, encount),
        (t.symbl, &t.help72, 3, y0 + 80, (t.cnt1, t.cnt2)),
    ];
    for (k, (label, help, help_line, y, wrap)) in rows.into_iter().enumerate() {
        let row = Row { label, value: counts[k], number_colour: true, help, help_line, x: x0, y, num_x, wrap };
        counter_row(b, m, x, env, draws, k as i32, &row);
    }
}

/// `Disp03` (0x00414250): book III, the characters met and their trades;
/// with its sub-window open, the character's trade items.
fn disp03(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>) {
    let t = env.t;
    title(b, m, t.title3, draws);
    let (y, w, _) = Book::ofs(m, b.ty);
    let left = Book::left(w);
    let x0 = left + 28;
    let y0 = y + 50;
    if b.is_sub_win_open != 0 {
        disp03_sub(b, m, x, env, draws, (x0, y0));
        return;
    }
    let names = x.save.names();
    let pages = b.scroll.page_index_num.max(0) as usize;
    let trades: i32 = b.char_data.iter().take(env.chars()).map(|c| c.trade_num).sum();
    let mut yy = y0 + 60;
    for s in 0..pages {
        let idx = s as i32 + b.scroll.page_top;
        let c = b.char_data.get(idx as usize).cloned().unwrap_or_default();
        let hidden = c.is_friend == -1;
        b.at(s, x0, yy);
        b.msg[s].set_colour(super::COL_TEXT);
        if hidden {
            b.msg[s].set_colour(16);
        }
        if b.sel == 2 && b.scroll.all_index == idx {
            b.cur_x = x0;
            b.cur_y = yy;
        }
        // As book IV's rows.
        let (row, count_x, count) = if env.japan {
            let row = [format!("{:02}:", idx + 1).as_bytes(), &c.name].concat();
            (full_width(&row), 168, env.number(&format!("{:2}", c.trade_num), t.cnt0))
        } else {
            let count = format!("{:02}:                       {:2}", idx + 1, c.trade_num);
            ([b"     ", &c.name[..]].concat(), 0, count.into_bytes())
        };
        b.text(draws, s, row, Kt::SmallProportional);
        let k = s + pages;
        b.at(k, x0 + count_x, yy);
        b.msg[k].set_colour(super::COL_TEXT);
        if hidden {
            b.msg[k].set_colour(16);
        }
        b.text(draws, k, count, env.number_kt());
        yy += 20;
    }
    let _ = names;
    b.now = b.scroll.all_index;
    let friends = b.char_data.iter().take(env.chars()).filter(|c| c.is_friend != -1).count() as i32;
    b.check_value[0] = b.check_book_limit(env, 0, friends);
    // Quarantine's counters stop with everyone met, then traded with
    // (volumeNum 4: QUA gcmn 0x00316258, 0x003167e8), each with its reward.
    let quarantine = env.quarantine();
    if quarantine && friends == env.chars() as i32 {
        b.count_over = 1;
    }
    let yy = y + 50;
    if b.sel == 0 {
        b.cur_x = x0;
        b.cur_y = yy;
    }
    let (l0, n0, l1, n1) = (pages * 2, pages * 2 + 1, pages * 2 + 2, pages * 2 + 3);
    b.at(l0, x0, yy);
    b.over_colour(l0);
    b.text(draws, l0, encode(t.char_list), Kt::SmallProportional);
    let (friends_x, trades_x) = if env.japan {
        (cells(t.char_list) + 42, cells(t.trade_total) + 14)
    } else {
        let total_w = width(x, &encode(t.trade_total));
        (total_w, total_w + 24)
    };
    b.at(n0, x0 + friends_x, yy);
    b.over_colour(n0);
    b.text(draws, n0, env.number(&format!("{friends:4}/{}", env.chars()), ""), env.number_kt());
    if b.help_disp != 0 && b.sel == 0 {
        if b.count_over == 0 {
            let line = counted(env, t.char_msg0, friends, t.char_msg1);
            if b.msg_disp_flag == 0 {
                help30(m, x, b, env, &[Some(line), None, None]);
            }
        } else {
            counter_stop(m, x, b, env);
        }
    }
    if quarantine && b.count_over != 0 {
        b.check_value[2] = 999_999_999;
    }
    if b.sel == 1 {
        b.cur_x = x0;
        b.cur_y = yy + 20;
    }
    b.check_value[1] = b.check_book_limit(env, 1, trades);
    if b.count_over == 0 && quarantine {
        let data = &b.char_data[..env.chars().min(b.char_data.len())];
        if data.iter().all(|c| c.is_friend != -1) && data.iter().all(|c| c.trade_num > 0) {
            b.check_value[3] = 999_999_999;
            b.count_over = 1;
        }
    }
    b.at(l1, x0, yy + 20);
    b.over_colour(l1);
    b.text(draws, l1, encode(t.trade_total), Kt::SmallProportional);
    b.at(n1, x0 + trades_x, yy + 20);
    b.over_colour(n1);
    b.text(draws, n1, env.number(&format!("{trades:4}"), t.cnt0), env.number_kt());
    if b.help_disp != 0 && b.sel == 1 {
        if b.count_over == 0 {
            let line = counted(env, t.trade_msg0, trades, t.trade_msg1);
            if b.msg_disp_flag == 0 {
                help30(m, x, b, env, &[Some(line), None, None]);
            }
        } else {
            counter_stop(m, x, b, env);
        }
    }
    let now = b.char_data.get(b.now as usize).cloned().unwrap_or_default();
    if b.help_disp != 0 && b.sel == 2 {
        let n = itoa_ns(now.trade_num);
        let (msg2, msg3, ok) = (encode(t.trade_msg2), encode(t.trade_msg3), encode(t.char_msg2));
        let lines = if env.japan {
            [Some([now.name, msg2].concat()), Some([full_width(&n), msg3].concat()), Some(ok)]
        } else {
            [Some([&msg2[..], &n, &msg3, &now.name, b"."].concat()), Some(ok), None]
        };
        if b.msg_disp_flag == 0 {
            help30(m, x, b, env, &lines);
            open_button(b, x, env);
        }
    }
    b.win.dx = piney_desktop::eef::from_int(left + 34);
    b.win.dy = piney_desktop::eef::from_int(y + 90);
    crate::window::disp_line_h(&mut b.win, if env.japan { 12 } else { 13 });
}

/// Disp03 with its sub-window open: the character, "Online" while it is,
/// and its sixteen trade items in two columns.
fn disp03_sub(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env, draws: &mut Vec<Draw>, (x0, y0): (i32, i32)) {
    let t = env.t;
    let c = b.char_data.get(b.now as usize).cloned().unwrap_or_default();
    b.at(1, x0, y0);
    b.msg[1].set_colour(super::COL_TEXT);
    b.text(draws, 1, c.name.clone(), Kt::SmallProportional);
    if c.is_online > 0 {
        b.at(2, x0 + if env.japan { 126 } else { 196 }, y0);
        b.msg[2].set_colour(2);
        b.text(draws, 2, encode(t.on_line), Kt::SmallProportional);
    }
    let (_, w, _) = Book::ofs(m, b.ty);
    let width = (w + 2) * 14;
    let head = encode(t.trade_item);
    let glyphs = (head.len() / 2) as i32;
    let hx = (512 - width) / 2 + (((width - glyphs * 14) as u32) >> 1) as i32;
    b.at(3, hx, y0 + 20);
    b.msg[3].set_colour(17);
    b.text(draws, 3, head, Kt::SmallProportional);
    let mut y = y0 + 40;
    let x2 = Book::left(w) + 28;
    for k in 0..8usize {
        for (row, item, dx) in [(4 + k, c.item[k], 0), (12 + k, c.item[k + 8], 140)] {
            b.at(row, x2 + dx, y);
            b.msg[row].set_colour(super::COL_TEXT);
            if item.0 != -1 {
                let name = x.texts.items.item_name(i32::from(item.1), i32::from(item.0));
                b.text(draws, row, name, Kt::SmallProportional);
            }
        }
        y += 20;
    }
    help30(m, x, b, env, &[Some(encode(t.back_msg)), None, None]);
    back_button(b, x, env, (env.list_button_x(), 372.0));
}

/// `BookHelp30` with its three lines written (`DispMsg`, whatever
/// `msgDispFlag` says: the callers test it where the game does).
fn help30(m: &mut MenuCtrl, x: &Ctx, b: &Book, env: &Env, lines: &[Option<Vec<u8>>; 3]) {
    let _ = b;
    let msg = &env.t.help30;
    let names = x.save.names();
    let name = msg.str[0].map(encode);
    m.msg.disp_msg(msg.emode, name.as_deref(), [lines[0].as_deref(), lines[1].as_deref(), lines[2].as_deref()], &names);
}

/// `itoa(buf, n)` (gcmn 0x0040c270): `n` in four places, the leading zeros
/// spaces.
fn itoa(n: i32) -> Vec<u8> {
    format!("{n:4}").into_bytes()
}

/// A list page's move to row `target` (`PadControl03`'s and the others'
/// loops): the cursor moves within the page, then the page scrolls. A
/// row it cannot reach would loop for ever in the game; here it stops.
fn scroll_to(b: &mut Book, target: i32) {
    let s = &mut b.scroll;
    while s.all_index != target {
        let before = (s.page_index, s.all_index, s.page_top);
        if target < s.all_index {
            if s.page_index != 0 {
                s.page_index -= 1;
                s.all_index -= 1;
            } else if s.all_index != 0 {
                s.all_index -= 1;
                s.page_top -= 1;
            }
        } else if s.page_index != s.page_index_num - 1 {
            s.page_index += 1;
            s.all_index += 1;
        } else if s.all_index != s.all_index_num - 1 {
            s.all_index += 1;
            s.page_top += 1;
        }
        if before == (s.page_index, s.all_index, s.page_top) {
            break;
        }
    }
}

/// The next row at or after `from` (below `end`, the search's own bound)
/// whose `known` holds; -1 for none (`from` at or past `limit` too).
fn next_row(from: i32, limit: i32, end: i32, known: impl Fn(i32) -> bool) -> i32 {
    if from >= limit {
        return -1;
    }
    (from..end).find(|&i| known(i)).unwrap_or(-1)
}

/// The previous row at or before `from` whose `known` holds; -1 for none.
fn prev_row(from: i32, known: impl Fn(i32) -> bool) -> i32 {
    if from < 0 {
        return -1;
    }
    (0..=from).rev().find(|&i| known(i)).unwrap_or(-1)
}

/// `PadControl03` (0x004111a0): book III's rows, its list of characters
/// met (the cursor skips the unknown), and their sub-window.
fn pad_control03(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env) {
    let cancel = x.save.cancel();
    let push = x.pad.push.bits();
    let width = (b.ty * 3 + 1) as usize;
    if b.is_sub_win_open != 0 {
        if push & cancel != 0 {
            // The Japanese discs' is a cell wider while the items show.
            m.book_ofs[width] = if env.japan { m.book_ofs[width] - 1 } else { 19 };
            x.se(super::SE_BACK);
            b.cancel_flag = 1;
            b.is_sub_win_open = 0;
            b.key_wait = 0;
        }
        return;
    }
    if b.wait != 0 {
        b.wait -= 1;
        return;
    }
    if b.msg_disp_flag != 0 {
        return;
    }
    let chars = env.chars() as i32;
    let data = b.char_data.clone();
    let known = |i: i32| data.get(i as usize).is_some_and(|c| c.is_friend > 0);
    if b.sel != b.sel_max {
        if push & PAD_DOWN != 0 {
            b.key_wait = 2;
            x.se(SE_MOVE);
            b.sel += 1;
            if b.sel == 2 {
                let target = next_row(b.scroll.all_index, chars, chars, known);
                if target != -1 && b.scroll.all_index != target {
                    scroll_to(b, target);
                }
            }
        } else if push & PAD_UP != 0 && b.sel != 0 {
            b.key_wait = 2;
            x.se(SE_MOVE);
            b.sel -= 1;
        }
        return;
    }
    if push & x.save.ok() != 0 {
        m.book_ofs[width] = if env.japan { m.book_ofs[width] + 1 } else { 19 };
        x.se(super::SE_OPEN);
        b.is_sub_win_open = 1;
        b.key_wait = 0;
    }
    let rep = x.pad.repeat.bits();
    if rep & PAD_DOWN != 0 {
        let target = next_row(b.scroll.all_index + 1, chars, chars, known);
        b.key_wait = 2;
        x.se(SE_MOVE);
        if target != -1 && b.scroll.all_index != target {
            scroll_to(b, target);
        }
    } else if rep & PAD_UP != 0 {
        let target = prev_row(b.scroll.all_index - 1, known);
        x.se(SE_MOVE);
        if target == -1 {
            scroll_to(b, 0);
            b.sel -= 1;
        } else {
            if b.scroll.all_index != target {
                scroll_to(b, target);
            }
            b.key_wait = 2;
        }
    }
}

/// `PadControl05` (0x00412050): book V's total and its list of the
/// seventeen members (the cursor only on those met). Off the list the held
/// buttons (`ccSys` +0x2cc) move the cursor, `keyWait` letting a held one
/// through every third frame; down onto the list goes to the first member
/// met from where the list stands, or nowhere with none. On it, repeat.
fn pad_control05(b: &mut Book, x: &mut Ctx, env: &Env) {
    if b.wait != 0 {
        b.wait -= 1;
        return;
    }
    if b.msg_disp_flag != 0 {
        return;
    }
    let data = b.char_data.clone();
    let known = |i: i32| data.get(i as usize).is_some_and(|c| c.is_friend > 0);
    pad_list(b, x, env.members() as i32 + 1, env.members() as i32, known);
}

/// `PadControl04` (0x00411940): book IV's list as book V's (each enemy
/// slain known; the search's bounds 304, one past the list, where the
/// game reads `checkValue[2]` as the 304th's count, which `Draw` has
/// zeroed), and OK on the list opens the enemy's sub-window, cancel
/// closes it.
fn pad_control04(b: &mut Book, x: &mut Ctx) {
    if b.is_sub_win_open != 0 {
        if x.pad.push.bits() & x.save.cancel() != 0 {
            x.se(super::SE_BACK);
            b.cancel_flag = 1;
            b.is_sub_win_open = 0;
            b.key_wait = 0;
        }
        return;
    }
    if b.wait != 0 {
        b.wait -= 1;
        return;
    }
    if b.msg_disp_flag != 0 {
        return;
    }
    if b.sel == b.sel_max && x.pad.push.bits() & x.save.ok() != 0 {
        x.se(super::SE_OPEN);
        b.is_sub_win_open = 1;
        b.key_wait = 0;
    }
    let data = b.enemy_data.clone();
    let known = |i: i32| data.get(i as usize).is_some_and(|e| e.kill_cnt > 0);
    pad_list(b, x, 304, 304, known);
}

/// `BookOfs[type]` set: the window's top, width and height.
fn set_ofs(b: &Book, m: &mut MenuCtrl, (y, w, h): (i32, i32, i32)) {
    let k = (b.ty * 3) as usize;
    m.book_ofs[k] = y;
    m.book_ofs[k + 1] = w;
    m.book_ofs[k + 2] = h;
}

/// Back from book VIII's pages to its menu (row `sel`): the window as it
/// was, the button let go first (`cancelFlag`).
fn back08(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, sel: i32) {
    b.sel = sel;
    b.win_cursor.init(false);
    x.se(super::SE_BACK);
    set_ofs(b, m, (80, 12, 4));
    b.is_sub_win_open = 0;
    b.cancel_flag = 1;
    b.key_wait = 0;
}

/// `PadControl08` (0x00412aa0): book VIII's menu (up and down pushed, OK
/// opens a page, the window grown for it, `wait` 15), the Grunties' page
/// (cancel back), and the food page: its total (down by repeat, up held,
/// with `keyWait`) and its list of the sixteen foods given (bounds 16;
/// none above sets `keyWait` too); cancel back to the menu's food row.
fn pad_control08(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, env: &Env) {
    if env.volume.first() {
        pad_control08_first(b, m, x);
        return;
    }
    let (grunties, foods) = if env.japan { ((40, 16, 13), (30, 19, 12)) } else { ((40, 17, 13), (40, 17, 12)) };
    let push = x.pad.push.bits();
    let cancel = push & x.save.cancel() != 0;
    match b.is_sub_win_open {
        0 => {
            if b.wait != 0 {
                b.wait -= 1;
                return;
            }
            if push & PAD_DOWN != 0 {
                if b.sel != 1 {
                    x.se(SE_MOVE);
                    b.sel += 1;
                }
            } else if push & PAD_UP != 0 && b.sel != 0 {
                x.se(SE_MOVE);
                b.sel -= 1;
            }
            if push & x.save.ok() == 0 {
                return;
            }
            if b.sel == 0 {
                x.se(super::SE_OPEN);
                set_ofs(b, m, grunties);
                b.is_sub_win_open = 1;
            } else {
                b.sel = 0;
                b.win_cursor.init(false);
                b.scroll = FOOD_PAGE;
                x.se(super::SE_OPEN);
                set_ofs(b, m, foods);
                b.is_sub_win_open = 2;
            }
            b.wait = 15;
        }
        1 => {
            if b.wait != 0 {
                b.wait -= 1;
            } else if cancel {
                back08(b, m, x, 0);
            }
        }
        _ => {
            if b.wait != 0 {
                b.wait -= 1;
                return;
            }
            if b.sel == 0 {
                if cancel {
                    // Mutation's and Quarantine's go back to the menu's
                    // food row, Infection's and Outbreak's to its first.
                    back08(b, m, x, i32::from(matches!(env.volume, Volume::Mut | Volume::Qua)));
                } else if x.pad.repeat.bits() & PAD_DOWN != 0 {
                    food_enter(b, x);
                } else if x.pad.direct.bits() & PAD_UP != 0 && b.sel != 0 {
                    b.key_wait = 2;
                    x.se(SE_MOVE);
                    b.sel -= 1;
                }
                return;
            }
            if cancel {
                back08(b, m, x, 1);
                return;
            }
            food_keys(b, x);
        }
    }
}

/// The food page's list as it opens: eight of the sixteen foods.
const FOOD_PAGE: super::Scroll =
    super::Scroll { page_index_num: 8, page_index: 0, all_index_num: 16, all_index: 0, page_top: 0 };

/// Which foods the book has been given: the rows its cursor stops at.
fn food_known(x: &Ctx) -> impl Fn(i32) -> bool + use<> {
    let counts: [i16; 16] = std::array::from_fn(|k| x.save.save.i16(FOOD + 2 * k));
    move |i| counts.get(i as usize).is_some_and(|&c| c > 0)
}

/// Down from the food page's total onto its list; false with no food given.
fn food_enter(b: &mut Book, x: &mut Ctx) -> bool {
    b.key_wait = 2;
    x.se(SE_MOVE);
    let target = next_row(b.scroll.all_index, 16, 16, food_known(x));
    if target == -1 {
        return false;
    }
    b.sel += 1;
    if b.scroll.all_index != target {
        scroll_to(b, target);
    }
    true
}

/// Up and down on the food page's list, up past its first off it.
fn food_keys(b: &mut Book, x: &mut Ctx) {
    let known = food_known(x);
    let rep = x.pad.repeat.bits();
    if rep & PAD_DOWN != 0 {
        let target = next_row(b.scroll.all_index + 1, 16, 16, known);
        b.key_wait = 2;
        x.se(SE_MOVE);
        if target != -1 && b.scroll.all_index != target {
            scroll_to(b, target);
        }
    } else if rep & PAD_UP != 0 {
        let target = prev_row(b.scroll.all_index - 1, known);
        x.se(SE_MOVE);
        b.key_wait = 2;
        if target == -1 {
            scroll_to(b, 0);
            b.sel -= 1;
        } else if b.scroll.all_index != target {
            scroll_to(b, target);
        }
    }
}

/// Up and down between book VIII's two menu rows.
fn menu_keys08(b: &mut Book, x: &mut Ctx) {
    let push = x.pad.push.bits();
    let down = push & PAD_DOWN != 0;
    if down && b.sel != 1 {
        x.se(SE_MOVE);
        b.sel += 1;
    } else if !down && push & PAD_UP != 0 && b.sel != 0 {
        x.se(SE_MOVE);
        b.sel -= 1;
    }
}

/// `PadControl08` on Japan's Vol. 1 (INFJ gcmn 0x003f36c0): what is open,
/// its menu without a wait, then once more what is open by then: cancel
/// closes a page while it still waits (a cell wider), and the menu a page
/// just closed to takes the frame's other buttons too, its windows' sizes
/// other than the first time's.
fn pad_control08_first(b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx) {
    let push = x.pad.push.bits();
    let (ok, cancel) = (push & x.save.ok() != 0, push & x.save.cancel() != 0);
    let close = |b: &mut Book, m: &mut MenuCtrl, x: &mut Ctx, width: i32| {
        x.se(super::SE_BACK);
        set_ofs(b, m, (80, width, 4));
        b.is_sub_win_open = 0;
        b.cancel_flag = 1;
        b.key_wait = 0;
    };
    match b.is_sub_win_open {
        0 => {
            menu_keys08(b, x);
            if ok {
                x.se(super::SE_OPEN);
                if b.sel == 0 {
                    set_ofs(b, m, (40, 16, 13));
                    b.is_sub_win_open = 1;
                } else {
                    b.sel = 0;
                    b.win_cursor.init(false);
                    b.scroll = FOOD_PAGE;
                    set_ofs(b, m, (30, 19, 12));
                    b.is_sub_win_open = 2;
                }
                b.wait = 15;
            }
        }
        _ if b.wait != 0 => b.wait -= 1,
        1 if cancel => {
            b.sel = 0;
            close(b, m, x, 12);
        }
        1 => {}
        _ if b.sel == 0 => {
            if x.pad.repeat.bits() & PAD_DOWN != 0 && !food_enter(b, x) {
                return;
            }
        }
        _ => {
            if cancel {
                b.sel = 1;
                close(b, m, x, 12);
                b.win_cursor.init(false);
            }
            food_keys(b, x);
        }
    }
    if b.is_sub_win_open != 0 {
        if cancel {
            b.win_cursor.init(false);
            close(b, m, x, 13);
        }
    } else if b.wait != 0 {
        b.wait -= 1;
    } else if push & (PAD_DOWN | PAD_UP) != 0 {
        menu_keys08(b, x);
    } else if ok {
        x.se(super::SE_OPEN);
        if b.sel == 0 {
            set_ofs(b, m, (80, 16, 13));
            b.is_sub_win_open = 1;
        } else {
            b.win_cursor.init(false);
            set_ofs(b, m, (30, 16, 19));
            b.is_sub_win_open = 2;
        }
    }
}

/// A list page's keys (`PadControl04`, `05`): off the list the held
/// buttons with `keyWait`, down onto it to the first `known` row from where
/// it stands (`limit`, `end` the search's bounds) or nowhere with none; on
/// it repeat, up past its first known row off it.
fn pad_list(b: &mut Book, x: &mut Ctx, limit: i32, end: i32, known: impl Fn(i32) -> bool) {
    if b.sel != b.sel_max {
        if b.key_wait != 0 {
            b.key_wait -= 1;
            return;
        }
        let held = x.pad.direct.bits();
        if held & PAD_DOWN != 0 {
            b.key_wait = 2;
            x.se(SE_MOVE);
            b.sel += 1;
            if b.sel == 1 {
                let target = next_row(b.scroll.all_index, limit, end, &known);
                if target == -1 {
                    b.sel -= 1;
                } else if b.scroll.all_index != target {
                    scroll_to(b, target);
                }
            }
        } else if held & PAD_UP != 0 && b.sel != 0 {
            b.key_wait = 2;
            x.se(SE_MOVE);
            b.sel -= 1;
        }
        return;
    }
    let rep = x.pad.repeat.bits();
    if rep & PAD_DOWN != 0 {
        let target = next_row(b.scroll.all_index + 1, limit, end, &known);
        b.key_wait = 2;
        x.se(SE_MOVE);
        if target != -1 && b.scroll.all_index != target {
            scroll_to(b, target);
        }
    } else if rep & PAD_UP != 0 {
        let target = prev_row(b.scroll.all_index - 1, known);
        x.se(SE_MOVE);
        if target == -1 {
            scroll_to(b, 0);
            b.sel -= 1;
        } else {
            if b.scroll.all_index != target {
                scroll_to(b, target);
            }
            b.key_wait = 2;
        }
    }
}

/// The reward flash: SE 94, then twice `EntryFlash` and five frames.
fn flash() -> Vec<Step> {
    vec![Step::Se(SE_REWARD), Step::Flash, Step::Frames(5), Step::Flash, Step::Frames(5)]
}

/// `OpenInfo(head + number + tail, "", 0, 0)`: a reward's first window. In
/// Japanese the count stands in the second line, `over` after it.
fn count_info(env: &Env, msg: &BookMsg, number: &[u8], over: &str) -> Step {
    if env.japan {
        let count = [full_width(number), encode(over)].concat();
        return Step::Info([msg.str[1].map(encode), Some(count), msg.str[3].map(encode)]);
    }
    let mut l = line(msg, 1);
    l.extend_from_slice(number);
    l.extend_from_slice(&line(msg, 2));
    Step::Info([Some(l), Some(Vec::new()), None])
}

/// `OpenInfo(str[1], str[2], 0, 0)`: a book's own reward window.
fn msg_info(msg: &BookMsg) -> Step {
    Step::Info([Some(line(msg, 1)), Some(line(msg, 2)), None])
}

/// `GetBookNNItem(row, value, type, sel, num)`: unless the row's reward
/// was given (`hyProccess`), the flash, the book's windows, `BookAddItem`,
/// and the row marked given.
pub fn row_steps(b: &Book, env: &Env, save: &SaveData, row: Bookitem, sel: i32, num: i32) -> Vec<Step> {
    if b.progress(save, sel) >= num {
        return Vec::new();
    }
    let t = env.t;
    let c = row.cnt;
    let n = itoa_ns(c);
    let all = c == 999_999_999;
    // Its strings as they stand.
    let as_is = |m: &BookMsg| Step::Info([1, 2, 3].map(|k| m.str[k].map(encode)));
    let comp = |m: &BookMsg| {
        if env.japan { as_is(m) } else { Step::Info([Some(line(m, 1)), Some(Vec::new()), None]) }
    };
    let count = |m: &BookMsg, over: &str| count_info(env, m, &n, over);
    // A count line with the message's third string as the window's second.
    let count3 = |m: &BookMsg, over: &str| match count(m, over) {
        Step::Info([l, _, _]) if !env.japan => Step::Info([l, Some(line(m, 3)), None]),
        step => step,
    };
    let mut out = flash();
    let (first, own): (Option<Step>, Option<&BookMsg>) = match b.ty {
        // GetBook01Item (0x0040ddd0): the areas, or the time as h:mm:ss.
        0 => {
            let f = match sel {
                0 => Some(count(&t.item_msg10, t.over_times)),
                1 => {
                    let time = format!("{}:{:02}:{:02}", c / 10000, c % 10000 / 100, c % 100);
                    Some(count_info(env, &t.item_msg11, time.as_bytes(), t.over_hours))
                }
                _ => None,
            };
            (f, Some(&t.item_msg1))
        }
        // GetBook02Item (0x0040e220).
        1 => {
            let f = match sel {
                0 => Some(count(&t.item_msg20, t.over_times)),
                1 => Some(count3(&t.item_msg21, t.over_times)),
                2 => Some(count3(&t.item_msg22, t.over_times)),
                _ => None,
            };
            (f, Some(&t.item_msg2))
        }
        // GetBook03Item (0x0040e6f0): every character met or traded with
        // (999999999) as its own line.
        2 => {
            let f = match sel {
                0 if all => Some(comp(&t.item_msg31_comp)),
                0 => Some(count(&t.item_msg31, t.over_times)),
                1 => Some(count(&t.item_msg30, t.over_people)),
                2 => Some(comp(&t.item_msg30_comp)),
                3 => Some(comp(&t.item_msg31_comp)),
                _ => None,
            };
            (f, Some(&t.item_msg3))
        }
        // GetBook04Item (0x0040eca0): another row has no window of its own.
        3 => match sel {
            0 if all => (Some(comp(&t.item_msg40_comp)), Some(&t.item_msg4)),
            0 => (Some(count(&t.item_msg40, t.over_foes)), Some(&t.item_msg4)),
            1 => (Some(comp(&t.item_msg40_comp)), Some(&t.item_msg4)),
            _ => (None, None),
        },
        // GetBookItem's own (0x004100d8): the count with `%d`.
        4 => (Some(count_info(env, &t.item_msg50, c.to_string().as_bytes(), t.over_gp)), Some(&t.item_msg5)),
        // GetBook06Item (0x0040f100).
        5 => {
            let f = match sel {
                0 => Some(count(&t.item_msg60, t.over_times)),
                1 => Some(count3(&t.item_msg61, t.over_times)),
                2 => Some(count(&t.item_msg62, t.over_times)),
                _ => None,
            };
            (f, Some(&t.item_msg6))
        }
        // GetBook07Item (0x0040f5d0).
        6 => {
            let f = match sel {
                0 => Some(count(&t.item_msg70, t.over_times)),
                1 => Some(count(&t.item_msg71, t.over_times)),
                2 => Some(count(&t.item_msg72, t.over_times)),
                _ => None,
            };
            (f, Some(&t.item_msg7))
        }
        // GetBook08Item (0x0040faa0).
        7 => {
            if sel == 0 && env.later {
                out.extend([Step::Reward08(true), Step::Close]);
            }
            let f = match sel {
                // Its three strings as they stand (Outbreak's third is null).
                0 => Some(as_is(&t.item_msg80)),
                1 | 2 if all => {
                    Some(Step::Info([Some(line(&t.item_msg81_comp, 1)), Some(line(&t.item_msg81_comp, 2)), None]))
                }
                1 | 2 => Some(count(&t.item_msg81, t.over_things)),
                _ => None,
            };
            (f, Some(&t.item_msg8))
        }
        _ => (None, None),
    };
    out.extend(first);
    out.extend(own.map(msg_info));
    out.extend(super::add_item_steps(save, env));
    out.push(Step::Progress { sel, num });
    if b.ty == 7 && env.later {
        out.push(Step::Reward08(false));
    }
    out
}
