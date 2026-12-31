//! `MailList_control` (DESKTOP.PRG, mailer.cpp; constructor 0x004085a0): the
//! inbox, reading a mail, and replying (`docs/engine/desktop.md`, "Mail"). Its
//! layout constants are the class's own: the list frame `laysize` (167, 70,
//! 318 x 250), the scroll bar `scrsize`, the reply window `reLaysize` (90,
//! 270, 224 x 80) and the info window `ressize` (224 x 72). Texts are
//! `ccKanji` `Init(3, 16)` in `ccSpriteColorTable[7]`; icons, cursors and
//! window tiles are cells of `TEX_xddcurs1` (64 x 64).

mod first;

use std::sync::Arc;

use crate::app::{bar_extent, blink_cursor, cell, cursor_alpha, scroll_bar};
use crate::keys::Keys;
use piney_data::keyed::Keyed;
use piney_data::names;
use piney_input::repeat::CurRepeat;

use glam::Vec3;
use piney_data::tables::desktop;
use piney_data::tables::sjis::encode;
use piney_data::volume::{Region, Revision, Volume};
use piney_data::vu0;
use piney_input::{Buttons, Pad};
use piney_render::TexRef;
use piney_rules::Action;
use piney_rules::hook::{Answers, Hook, HookKind, ReplyNamed};

use crate::assets::{Assets, SceneFile};
use crate::content::{self, Mail, ReMail, Rows};
use crate::draw::anm::{Anm, Ctx, Instance, draw_model, draw_model_with};
use crate::draw::kanji::{Fonts, Kanji, Names, dec2sjis};
use crate::draw::layers::{KANJI_LAYER, RES_LAYER, RESK_LAYER};
use crate::draw::sprite::Sprite;
use crate::draw::view::LayerView;
use crate::save::{MAIL_SLOTS, MailState, SaveState};
use crate::{Request, Se};
use piney_data::tables::kanji;

/// `Numremit`: rows the list and a body show.
pub const ROWS: i32 = 14;
/// `shiftRemit`, `UpRemit`: where the list starts scrolling down / up.
pub const SHIFT_REMIT: i32 = 9;
pub const UP_REMIT: i32 = 4;
/// Row pitch of the list and a body.
pub const ROW_H: i32 = 17;

/// Where the mailer's texts go, by region (`WriteTitle`, `WriteMail`,
/// `PreviewRes`; INFJ desktop.prg 0x003ea830, 0x003ea560, 0x003ebff0).
struct Places {
    /// First row of the list and a body.
    row_y: i32,
    body_x: f32,
    title_x: f32,
    from_x: f32,
    /// An open mail's title and sender: their x, and their y.
    head: ([f32; 2], f32),
    /// The first row's read and unread icon.
    icon_y: i32,
    /// The count of new mails.
    count_y: f32,
}

impl Places {
    fn of(region: Region) -> Places {
        region.pick(
            Places {
                row_y: 48,
                body_x: 8.0,
                title_x: 139.0,
                from_x: 20.0,
                head: ([140.0, 22.0], 24.0),
                icon_y: 48,
                count_y: 3.0,
            },
            Places {
                row_y: 44,
                body_x: 15.0,
                title_x: 134.0,
                from_x: 15.0,
                head: ([134.0, 15.0], 22.0),
                icon_y: 47,
                count_y: 1.0,
            },
        )
    }
}

/// `laysize` (x, y, hi, wid): the list's frame on the kanji layer.
pub const LAYSIZE: [f32; 4] = [167.0, 70.0, 250.0, 318.0];
/// `scrsize` (x, y, hi, wid): the scroll bar's travel and width.
pub const SCRSIZE: [f32; 4] = [5.0, 0.0, 224.0, 4.0];
/// `ressize` (x, y, hi, wid): the info windows' size.
pub const RESSIZE: [f32; 4] = [90.0, 230.0, 72.0, 224.0];
/// `reLaysize` (x, y, hi, wid): the reply window's frame.
pub const RELAYSIZE: [f32; 4] = [90.0, 270.0, 80.0, 224.0];
/// `ccView::SetFrame`'s `ay` for every mailer frame: 6/7, square pixels.
pub const AY_SQUARE: f32 = 6.0 / 7.0;
/// Where `InfoWindow` and `InfoWindowEnd` put their window.
pub const INFO_POS: [f32; 2] = [160.0, 50.0];
pub const INFO_END_POS: [f32; 2] = [200.0, 150.0];
/// The unread icon's pulse (`IconScale` in `WriteTitle`): step and top.
pub const ICON_SCALE_STEP: u32 = 0x3c44_9ba6;
pub const ICON_SCALE_TOP: u32 = 0x3fa6_6666;
/// `ANM_xddphot0`, the photo frame, and the object whose position and
/// transparency the sender's photo takes.
pub const PHOT_ANM: &str = names::ANM_XDDPHOT0;
pub const PHOT_OBJ: &str = names::OBJ_XDDPHOTO;

/// The mailer's strings, read once.
#[derive(Clone)]
struct Strings {
    yes: Vec<u8>,
    no: Vec<u8>,
    nores: Vec<u8>,
    send_comp: Vec<u8>,
    sel_remail: Vec<u8>,
    send_mail: Vec<u8>,
    newmail: Vec<u8>,
    mail: Vec<Vec<u8>>,
}

/// The disc's texts, never changed: a state writes none of them.
impl piney_data::keyed::OfVolume for Strings {
    fn of_volume(v: Volume) -> Strings {
        Strings::of(v)
    }
}

impl Strings {
    /// The mailer's `STR_` texts (`piney_data::tables::desktop`'s `MAIL_`); `mail` is "You have ",
    /// " new mail.", "No new mail.", " new mails.".
    fn of(volume: Volume) -> Self {
        let t = desktop::of(volume);
        Strings {
            yes: encode(t.mail_yes),
            no: encode(t.mail_no),
            nores: encode(t.mail_nores),
            send_comp: encode(t.mail_send_comp),
            sel_remail: encode(t.mail_sel_remail),
            send_mail: encode(t.mail_send_mail),
            newmail: encode(t.mail_newmail),
            mail: t.mail_count.iter().map(|s| encode(s)).collect(),
        }
    }
}

/// A mail's `reFlg` and `mailFlg` as the loaded table holds them: the file
/// has every `mailFlg` 0; the desktop sets them as mails are read and
/// replied to, and the table is fresh each time the overlay loads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Flags {
    re_flg: i32,
    mail_flg: i32,
}

/// Mail `m` of the table, or the rule's mail over its slot; a slot of
/// neither shows nothing ([`content::NO_MAIL`]).
fn row<'a>(table: &'a [Mail], port: &'a std::collections::BTreeMap<usize, Mail>, m: usize) -> &'a Mail {
    port.get(&m).or(table.get(m)).unwrap_or(&content::NO_MAIL)
}

/// `MailList_control`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Mailer {
    desk: Keyed<SceneFile>,
    #[serde(with = "piney_data::keyed::of_volume")]
    strings: Strings,
    parody: bool,
    volume: Volume,
    /// The volume's own mails ([`content::mail_count`]), `table`'s rows.
    count: usize,
    /// The table, in RAM.
    table: Keyed<Rows<Mail>>,
    /// Not the game's: the rules' mails over the port's slots
    /// ([`content::port_mail`]), as the save state's rules hold them at
    /// the last `AddMailList`.
    port: std::collections::BTreeMap<usize, Mail>,
    flags: Vec<Flags>,
    /// `maillist`: mail numbers, newest first.
    pub list: Vec<usize>,
    /// `NewMailNum` (+0xa2): unread mails listed.
    pub new_mail_num: i16,
    /// +0x128 `mailNO`: the cursor; +0x88 `MinMax`: the top row.
    pub mail_no: i32,
    pub min_max: i32,
    reflg: i32,
    /// `pushflg`, `pushcnt`, `RepeatCount`.
    rep: CurRepeat,
    change_phot: bool,
    icon_scale: f32,
    icon_sflg: bool,
    /// +0x11c: 0 enter, 1 list, 2 reading, 3 a reply mail, 4 leave.
    pub mail_mode: i32,
    pre_mode: i32,
    resub_mode: i32,
    res_mode: i32,
    pre_res_mode: i32,
    pre_pos: i32,
    re_pos: i32,
    pre_res_pos: i32,
    redel: i32,
    res_no: i32,
    check_no: i32,
    lock: i32,
    alpha: i32,
    damyflg: i32,
    resw_rdel: bool,
    resw_del: bool,
    /// +0xec: InfoWindow's frame count (never reset).
    pub counter: i32,
    /// The mail open, as a table index.
    mail: Option<usize>,
    /// SetMailData's text is live (+0xf8, +0x10c).
    mail_text: bool,
    /// PreviewRes's text (+0x104 / +0x110), by the mail and reply it was
    /// made for, and the copy kept after a send (+0x17c / +0x180).
    res_text: Option<(usize, i32)>,
    tmp_res_text: bool,
    /// ResWindow_Control's four kanji (+0x100) exist.
    res_kanji: bool,
    /// Their alphas: the first text's, and the other three's.
    res_kanji_alpha: [u8; 2],
    info_alpha: u8,
    /// The sender's photo (`NowPhot`): a `PhotName` index and where.
    now_phot: Option<(usize, Vec3)>,
    /// Not the game's: a mod's picture in its place.
    own_phot: Option<String>,
    /// Not the game's: [`Mailer::set_answers`], told again each frame.
    #[serde(skip)]
    answers: Arc<Answers>,
    /// `Mailview`: its own ANM_xddphot0.
    mailview: Anm,
    /// The desktop's `mask` (kanji layer) and the mailer's `resmask`.
    pub mask: Sprite,
    resmask: Sprite,
}

impl Mailer {
    /// The constructor (0x004085a0) and the table as the overlay loads it.
    pub fn new(assets: &Assets, save: &SaveState) -> piney_data::Result<Self> {
        let parody = save.parody();
        let count = content::mail_count(assets.volume);
        let table = Keyed::with((assets.volume, parody), Rows(content::mail_table(assets.volume, parody)));
        let flags = (0..MAIL_SLOTS)
            .map(|m| table.get(m).map_or(Flags::default(), |m| Flags { re_flg: m.re_flg, mail_flg: m.mail_flg }))
            .collect();
        let curs = cursor_texture(&assets.desk);
        let mut mailer = Mailer {
            desk: assets.desk.clone(),
            strings: Strings::of(assets.volume),
            parody,
            volume: assets.volume,
            count,
            table,
            port: Default::default(),
            flags,
            list: Vec::new(),
            new_mail_num: 0,
            mail_no: 0,
            min_max: 0,
            reflg: 0,
            rep: CurRepeat::default(),
            change_phot: false,
            icon_scale: 1.0,
            icon_sflg: true,
            mail_mode: 0,
            pre_mode: 5,
            resub_mode: 8,
            res_mode: 8,
            pre_res_mode: 16,
            pre_pos: 0,
            re_pos: 0,
            pre_res_pos: 0,
            redel: 0,
            res_no: 0,
            check_no: 0,
            lock: 0,
            alpha: 0,
            damyflg: 0,
            resw_rdel: false,
            resw_del: false,
            counter: 0,
            mail: None,
            mail_text: false,
            res_text: None,
            tmp_res_text: false,
            res_kanji: false,
            res_kanji_alpha: [128; 2],
            info_alpha: 128,
            now_phot: None,
            own_phot: None,
            answers: Arc::default(),
            mailview: Anm::new(),
            mask: Sprite::mask(KANJI_LAYER, curs.0.clone(), curs.1, 64),
            resmask: Sprite::mask(RES_LAYER, curs.0, curs.1, 300),
        };
        mailer.take_port_mails(save);
        Ok(mailer)
    }

    /// Not the game's: the rules' mails as the save state holds them now,
    /// each new one's flags as a table row's are loaded.
    fn take_port_mails(&mut self, save: &SaveState) {
        for (n, text) in save.rules.mails() {
            let m = usize::from(n);
            if m >= self.flags.len()
                || self.port.get(&m).is_some_and(|row| content::port_mail(self.volume, n, text) == *row)
            {
                continue;
            }
            let row = content::port_mail(self.volume, n, text);
            if !self.port.contains_key(&m) {
                self.flags[m] = Flags { re_flg: row.re_flg, mail_flg: row.mail_flg };
            }
            self.port.insert(m, row);
        }
    }

    /// Not the game's: what the story does for a reply, by mail, for the
    /// rules (the hook `ReplyNamed`).
    pub fn set_answers(&mut self, answers: Arc<Answers>) {
        self.answers = answers;
    }

    /// The colour a rule gives mail `m`'s reply `answer`, None for the game's.
    fn reply_colour(&self, x: &mut MailCtx, m: usize, answer: u8) -> Option<[u8; 3]> {
        if !x.save.rules.listening(HookKind::ReplyNamed) {
            return None;
        }
        let mail = m as u16;
        let port = x.save.rules.mail(mail).map(|(id, _)| id);
        let answers = self.answers.get(&mail).filter(|_| port.is_none()).cloned().unwrap_or_default();
        let named = Hook::ReplyNamed(ReplyNamed { mail, port, answer, answers });
        let mut colour = None;
        for a in x.save.rules.hook(self.volume, &named, &mut x.save.save) {
            match a {
                Action::Colour(rgb) => colour = Some(rgb),
                a => tracing::warn!("{a:?} is not taken at ReplyNamed"),
            }
        }
        colour
    }

    /// Not the game's: a hook of the mailer's ([`piney_rules::Book::tell`]).
    fn tell(&self, save: &mut SaveState, hook: &piney_rules::Hook) {
        let SaveState { rules, save, .. } = save;
        rules.tell(self.volume, hook, save);
    }

    pub fn parody(&self) -> bool {
        self.parody
    }

    /// `AddMailList` (0x00409800), from `Desktop_control::AddAllList`: the
    /// inbox from `mailOrderList`, newest first. Returns 1 when a mail was
    /// never seen before (the new-mail notice).
    pub fn add_mail_list(&mut self, save: &mut SaveState) -> i32 {
        self.take_port_mails(save);
        let mut ret = 0;
        for i in 0..self.count.min(MAIL_SLOTS) {
            let m = save.save.mail_order(i);
            if m < 0 {
                break;
            }
            let m = m as usize;
            let s = MailState::from_byte(save.save.check_mail(m));
            match s {
                MailState::None => continue,
                MailState::New | MailState::Unread => {
                    self.new_mail_num += 1;
                    if s == MailState::New {
                        ret = 1;
                    }
                }
                MailState::Read | MailState::RepliedOne | MailState::RepliedTwo => {
                    if let Some(f) = self.flags.get_mut(m) {
                        *f = Flags { re_flg: 0, mail_flg: 1 };
                    }
                }
                MailState::Other(_) => {}
            }
            if m < MAIL_SLOTS {
                self.list.insert(0, m);
            }
        }
        ret
    }

    /// `SetBack(ccsc, layer, mask)` (0x00408e00): the list's frame on the
    /// kanji layer, and the photo frame's animation started.
    pub fn set_back(&mut self, views: &mut Views) {
        views.kanji = frame(LAYSIZE);
        self.mailview.set(&self.desk, PHOT_ANM);
        self.mailview.forward();
    }

    /// `Resetmail` (0x00409710).
    fn reset(&mut self) {
        self.mail_mode = 0;
        self.pre_res_mode = 16;
        self.res_mode = 8;
        self.resub_mode = 8;
        self.reflg = 0;
        self.mail_no = 0;
        self.rep.push_flg = 0;
        self.rep.push_cnt = 0;
        self.pre_res_pos = 0;
        self.lock = 0;
        self.res_no = 0;
        self.check_no = 0;
        self.re_pos = 0;
        self.redel = 0;
        self.pre_pos = 0;
        self.min_max = 0;
        self.alpha = 0;
        self.mailview = Anm::new();
        self.now_phot = None;
        self.own_phot = None;
    }

    /// `MainMailer` (0x00408350). Returns -1 to leave.
    pub fn main(&mut self, x: &mut MailCtx, pad: &Pad) -> i32 {
        // Every test of the mailer's asks for the menu, but the gate's two.
        let k = x.keys(pad).asked();
        match self.mail_mode {
            0 => {
                if self.list.is_empty() {
                    if k.push & k.cancel != 0 {
                        self.mail_mode = 4;
                    }
                    return 0;
                }
                x.req.push(Request::Se(Se(5)));
                self.set_phot();
                self.mail_mode = 1;
                self.mail_list_frame(x, k);
            }
            1 => self.mail_list_frame(x, k),
            2 => self.preview_mail(x, k),
            3 => self.reply_mail(x, k),
            4 => {
                self.reset();
                return -1;
            }
            _ => {}
        }
        0
    }

    /// `MailList` (0x00409a20): the list's frame.
    fn mail_list_frame(&mut self, x: &mut MailCtx, k: Keys) {
        self.move_line(x, k);
        if self.change_phot {
            self.set_phot();
        }
        self.set_length_list(x, self.min_max);
        self.write_title(x, self.min_max);
        if self.reflg == 1 && k.push & k.ok != 0 {
            x.req.push(Request::Se(Se::OPEN));
            let m = self.list[self.mail_no as usize];
            self.rep.push_flg = 0;
            self.rep.push_cnt = 0;
            self.mail = Some(m);
            // FlgCheck (0x0040d180).
            match self.flags[m].re_flg {
                0 => self.mail_mode = 2,
                1 => self.mail_mode = 3,
                _ => {}
            }
        } else if k.push & k.cancel != 0 {
            self.mail_mode = 4;
        }
    }

    /// The gate both MoveLines start with: OK selects only after it has
    /// been let go once.
    fn gate(&mut self, k: Keys) {
        if self.reflg == 0 && k.direct & k.ok == 0 {
            self.reflg = 1;
        } else if k.any_push & k.cancel != 0 {
            self.rep.push_flg = 0;
            self.rep.push_cnt = 0;
        }
    }

    /// `MoveLine()` (0x0040ca10): the list cursor and scroll.
    fn move_line(&mut self, x: &mut MailCtx, k: Keys) {
        let n = self.list.len() as i32;
        self.change_phot = false;
        let mut d = 0;
        self.gate(k);
        if self.rep.step(&k, Buttons::UP.bits()) {
            d = 2;
            x.req.push(Request::Se(Se(6)));
            self.mail_no -= 1;
            self.change_phot = true;
            if self.mail_no < 0 {
                self.mail_no = n - 1;
                self.min_max = (self.mail_no - ROWS + 1).max(0);
            }
        } else if self.rep.step(&k, Buttons::DOWN.bits()) {
            x.req.push(Request::Se(Se(6)));
            self.mail_no += 1;
            d = 1;
            self.change_phot = true;
            if self.mail_no > n - 1 {
                self.mail_no = 0;
                self.min_max = 0;
            }
        }
        let below = n - (self.min_max + ROWS);
        if self.mail_no - self.min_max > SHIFT_REMIT && d == 1 && below > 0 {
            self.min_max += 1;
        }
        if d == 2 && self.min_max > 0 && self.mail_no - UP_REMIT < self.min_max {
            self.min_max -= 1;
        }
    }

    /// `MoveLine(pos, line)` (0x0040cc10): a body's scroll. Japan's Vol. 1
    /// sounds at its ends too.
    fn move_body(&mut self, x: &mut MailCtx, k: Keys, which: Scroll, line: i32) {
        self.gate(k);
        let mut pos = self.scroll(which);
        let always = self.first();
        if self.rep.step(&k, Buttons::UP.bits()) {
            if pos > 0 || always {
                x.req.push(Request::Se(Se(6)));
            }
            pos = (pos - 1).max(0);
        } else if self.rep.step(&k, Buttons::DOWN.bits()) {
            let more = pos + 1 + ROWS <= line;
            if more || always {
                x.req.push(Request::Se(Se(6)));
            }
            pos = (pos + i32::from(more)).max(0);
        }
        *self.scroll_mut(which) = pos;
    }

    fn scroll(&self, which: Scroll) -> i32 {
        match which {
            Scroll::Pre => self.pre_pos,
            Scroll::Re => self.re_pos,
            Scroll::PreRes => self.pre_res_pos,
        }
    }

    fn scroll_mut(&mut self, which: Scroll) -> &mut i32 {
        match which {
            Scroll::Pre => &mut self.pre_pos,
            Scroll::Re => &mut self.re_pos,
            Scroll::PreRes => &mut self.pre_res_pos,
        }
    }

    /// `SetPhot` (0x00409350): the selected mail's sender photo,
    /// `CMP_xddphot{fromNO + 1}`, at `OBJ_xddphoto`'s position in the frame
    /// animation.
    fn set_phot(&mut self) {
        let Some(&m) = self.list.get(self.mail_no.max(0) as usize) else { return };
        let mail = row(&self.table, &self.port, m);
        let (from, own) = (mail.from_no.max(0) as usize, mail.own_photo.clone());
        self.now_phot = Some((from, self.phot_pos()));
        self.own_phot = own;
    }

    /// `SetResPhot` (0x00409540): the player's photo, `CMP_xddphot01`.
    fn set_res_phot(&mut self) {
        self.now_phot = Some((0, self.phot_pos()));
        self.own_phot = None;
    }

    fn phot_pos(&self) -> Vec3 {
        let obj = self.desk.ccs.find_object(PHOT_OBJ);
        self.mailview
            .instances_all()
            .into_iter()
            .find(|i| Some(i.0) == obj)
            .map_or(Vec3::ZERO, |(_, m, _)| m.w_axis.truncate())
    }

    /// `SetLength(pos)` (0x0040c620): the list's scroll bar.
    fn set_length_list(&mut self, x: &mut MailCtx, pos: i32) {
        let n = self.list.len() as i32;
        let at_end = self.mail_no == n - 1;
        self.scroll_bar(x, n, pos, at_end);
    }

    /// `SetLength(pos, pos2, mail)` (0x0040c770 / 0x0040c8c0): a body's.
    fn set_length_body(&mut self, x: &mut MailCtx, pos: i32, pos2: i32, line: i32) {
        self.scroll_bar(x, line, pos2, pos + ROWS >= line);
    }

    fn scroll_bar(&mut self, x: &mut MailCtx, count: i32, pos: i32, at_end: bool) {
        use crate::eef::sub;
        let (len, dy) = bar_extent(SCRSIZE[2], ROWS, count, 52.0, pos, at_end);
        scroll_bar(&mut self.mask, [sub(sub(LAYSIZE[3], SCRSIZE[3]), 3.0), dy, SCRSIZE[3], len], &x.views.kanji);
    }

    /// `WriteTitle(top)` (0x0040a3f0): the list's rows, icons, count line
    /// and cursor.
    fn write_title(&mut self, x: &mut MailCtx, top: i32) {
        use crate::eef::{add, from_int, le, lt, mul, sub};
        let step = f32::from_bits(ICON_SCALE_STEP);
        if self.icon_sflg {
            self.icon_scale = add(self.icon_scale, step);
            if !le(self.icon_scale, f32::from_bits(ICON_SCALE_TOP)) {
                self.icon_scale = f32::from_bits(ICON_SCALE_TOP);
                self.icon_sflg = false;
            }
        } else {
            self.icon_scale = sub(self.icon_scale, step);
            if lt(self.icon_scale, 1.0) {
                self.icon_scale = 1.0;
                self.icon_sflg = true;
            }
        }
        let mut sel_row = 0;
        let s = self.icon_scale;
        let view = x.views.kanji;
        let at = Places::of(x.fonts.region());
        for (r, &m) in self.list.iter().skip(top.max(0) as usize).take(ROWS as usize).enumerate() {
            let r = r as i32;
            let y = (at.row_y + ROW_H * r) as f32;
            let mail = row(&self.table, &self.port, m);
            let (mut title, mut from) = (Vec::new(), Vec::new());
            if self.mail_no == top + r {
                title.extend_from_slice(b"#G");
                from.extend_from_slice(b"#G");
                sel_row = r;
            }
            title.extend_from_slice(&mail.title);
            from.extend_from_slice(&mail.from);
            x.text(KANJI_LAYER, &view, at.title_x, y, &title, true);
            x.text(KANJI_LAYER, &view, at.from_x, y, &from, true);
            let mk = &mut self.mask;
            if self.flags[m].mail_flg == 0 {
                let (wu, wv, w, h) = cell::UNREAD;
                mk.cell(wu, wv, w, h);
                mk.sx = mul(13.0, s);
                mk.sy = mul(10.0, s);
                mk.cx = mul(-6.0, s);
                mk.cy = mul(-17.0, s);
                mk.dx = 8.0;
                mk.dy = add(add(from_int(at.icon_y), mul(9.0, sub(s, 1.0))), from_int(ROW_H * (r + 1)));
                mk.make_packet(0, &view);
                mk.cx = 0.0;
                mk.cy = 0.0;
            } else {
                let (wu, wv, w, h) = cell::READ;
                mk.cell(wu, wv, w, h);
                mk.dx = 0.0;
                mk.dy = from_int(at.icon_y + ROW_H * r);
                mk.make_packet(0, &view);
            }
        }
        let line = self.count_line(x.fonts.region());
        let mut k = Kanji::init(3, 16);
        k.dx = at.from_x;
        k.dy = at.count_y;
        x.disp(&mut k, KANJI_LAYER, &view, &line);
        self.time_alpha_cur_draw(x, 0, at.row_y + 5 + ROW_H * sel_row, false, false);
    }

    /// "You have N new mails.", or that there are none (`STR_MAIL`'s pieces:
    /// America's four go around the number, Japan's follow it).
    fn count_line(&self, region: Region) -> Vec<u8> {
        let (st, n) = (&self.strings.mail, self.new_mail_num);
        let num = n.to_string();
        match (region, n > 0) {
            (Region::America, true) => [&st[0], num.as_bytes(), &st[if n == 1 { 1 } else { 3 }]].concat(),
            (Region::America, false) => st[2].clone(),
            (Region::Japan, true) => [&dec2sjis(self.volume, n.into(), 3, 0), st[0].as_slice()].concat(),
            (Region::Japan, false) => st[1].clone(),
        }
    }

    /// `TimeAlphaCurDraw(x, y, small, mask)` (0x00409020): the blinking
    /// cursor, sent with whatever the sprite has queued.
    fn time_alpha_cur_draw(&mut self, x: &mut MailCtx, px: i32, py: i32, small: bool, res: bool) {
        let a = cursor_alpha(x.count, x.frame_rate);
        let (m, view) = if res { (&mut self.resmask, &x.views.res) } else { (&mut self.mask, &x.views.kanji) };
        let c = if small { cell::CURSOR_SMALL } else { cell::CURSOR };
        blink_cursor(m, a, c, (px, py), view, &mut x.ctx.layers);
    }

    /// `SetMailData(mail)` (0x00409b60).
    fn set_mail_data(&mut self) {
        self.mail_text = true;
    }

    /// `WriteMail(pos, mail)` (0x0040a150): a body from line `pos`, the
    /// title and sender (no shadow), and the read / unread icon.
    fn write_mail(&mut self, x: &mut MailCtx, pos: i32, m: usize) {
        let view = x.views.kanji;
        let at = Places::of(x.fonts.region());
        let mail = row(&self.table, &self.port, m);
        for (r, line) in mail.lines.iter().skip(pos.max(0) as usize).take(ROWS as usize).enumerate() {
            x.text(KANJI_LAYER, &view, at.body_x, (at.row_y + ROW_H * r as i32) as f32, line, true);
        }
        let ([title_x, from_x], y) = at.head;
        x.head(&view, title_x, y, &mail.title);
        x.head(&view, from_x, y, &mail.from);
        let (wu, wv, w, h) = if self.flags[m].mail_flg == 0 { cell::UNREAD } else { cell::READ };
        self.mask.cell(wu, wv, w, h);
        self.mask.dx = 0.0;
        self.mask.dy = 27.0;
        self.mask.make_packet(0, &view);
    }

    /// `PreviewMail(mail)` (0x0040aac0): reading a mail that takes no reply.
    fn preview_mail(&mut self, x: &mut MailCtx, k: Keys) {
        let Some(m) = self.mail else { return };
        let line = row(&self.table, &self.port, m).lines.len() as i32;
        if self.pre_mode == 5 {
            self.set_mail_data();
            self.pre_mode = 6;
        }
        match self.pre_mode {
            6 => {
                self.move_body(x, k, Scroll::Pre, line);
                self.set_length_body(x, self.pre_pos, self.pre_pos, line);
                self.write_mail(x, self.pre_pos, m);
                if k.push & k.cancel != 0 {
                    self.pre_mode = 7;
                    x.req.push(Request::Se(Se::CLOSE));
                }
            }
            7 => {
                self.set_length_body(x, self.pre_pos, 0, line);
                if self.redel < 3 {
                    self.redel += 1;
                    return;
                }
                self.redel = 0;
                self.pre_pos = 0;
                let s = x.save.mail(m);
                if s != MailState::RepliedOne && s != MailState::RepliedTwo {
                    x.save.set_mail(m, MailState::Read);
                }
                if x.save.rules.listening(piney_rules::HookKind::MailRead) {
                    let (mail, port) = (m as u16, x.save.rules.mail(m as u16).map(|(id, _)| id));
                    self.tell(x.save, &piney_rules::Hook::MailRead(piney_rules::hook::MailRead { mail, port }));
                }
                if self.flags[m].mail_flg == 0 {
                    self.new_mail_num -= 1;
                }
                self.flags[m].mail_flg = 1;
                self.mail_text = false;
                self.pre_mode = 5;
                self.mail_mode = 1;
            }
            _ => {}
        }
    }

    /// `ReplyMail(mail)` (0x0040acb0): a mail that waits for a reply.
    fn reply_mail(&mut self, x: &mut MailCtx, k: Keys) {
        let Some(m) = self.mail else { return };
        match self.pre_mode {
            5 => {
                self.pre_mode = 6;
                self.set_mail_data();
                self.alpha = 0;
                x.views.res = frame(RELAYSIZE);
                self.sub_reply_mail(x, k, m);
            }
            6 => self.sub_reply_mail(x, k, m),
            7 => {
                if self.redel != 1 {
                    self.redel = 1;
                    return;
                }
                if self.lock == 1 {
                    self.reply_mail_del(m);
                } else if k.push & k.ok != 0 {
                    self.set_phot();
                    self.rep.push_flg = 0;
                    self.rep.push_cnt = 0;
                    self.reply_mail_del(m);
                } else {
                    if self.alpha == 0 {
                        x.req.push(Request::Se(Se(15)));
                    }
                    self.alpha = (self.alpha + 5).min(128);
                    self.set_a_info(self.alpha);
                    self.info_window_end(x);
                }
            }
            _ => {}
        }
    }

    /// `ReplyMailDel(mail)` (0x0040ae80). "Don't reply" (lock 1) leaves the
    /// mail unread and waiting.
    fn reply_mail_del(&mut self, m: usize) {
        self.redel = 0;
        self.re_pos = 0;
        self.mail_mode = 1;
        if self.lock != 1 {
            if self.flags[m].mail_flg == 0 {
                self.new_mail_num -= 1;
            }
            self.flags[m] = Flags { re_flg: 0, mail_flg: 1 };
        }
        self.resub_mode = 8;
        self.lock = 0;
        self.mail_text = false;
        self.pre_mode = 5;
    }

    /// `SubReplyMail(mail)` (0x0040af20).
    fn sub_reply_mail(&mut self, x: &mut MailCtx, k: Keys, m: usize) {
        let line = row(&self.table, &self.port, m).lines.len() as i32;
        let mut s0 = -1;
        match self.resub_mode {
            8 | 9 => {
                if self.resub_mode == 8 {
                    self.move_body(x, k, Scroll::Re, line);
                }
                self.damyflg = 1;
                if self.resub_mode == 9 {
                    s0 = self.res_window_control(x, k, m);
                }
                match s0 {
                    0 | 1 => self.resub_mode = 13,
                    2 => self.resub_mode = 8,
                    5 => self.pre_mode = 7,
                    _ => {}
                }
                self.set_length_body(x, self.re_pos, self.re_pos, line);
                self.write_mail(x, self.re_pos, m);
                if self.resub_mode == 8 && k.push & (k.ok | k.cancel) != 0 {
                    // Leaving the chooser is a press too: Japan's first
                    // volume sounds for it before looking.
                    if s0 != 2 || self.first() {
                        x.req.push(Request::Se(Se::OPEN));
                    }
                    if s0 != 2 {
                        self.resub_mode = 9;
                    }
                }
            }
            13 => {
                s0 = self.res_window_control(x, k, m);
                if self.damyflg == 1 {
                    self.set_length_body(x, self.re_pos, 0, line);
                    self.damyflg = 0;
                }
                if s0 == 2 {
                    self.resub_mode = 9;
                } else if k.push & k.ok != 0 {
                    self.resub_mode = 14;
                }
            }
            14 => {
                s0 = self.res_window_control(x, k, m);
                if s0 == 1 {
                    self.resub_mode = 13;
                }
                if s0 == 3 {
                    self.pre_mode = 7;
                }
            }
            _ => {}
        }
    }

    fn chosen(&self, m: usize) -> Option<ReMail> {
        self.reply(m, self.res_no)
    }

    fn reply(&self, m: usize, res_no: i32) -> Option<ReMail> {
        let mail = row(&self.table, &self.port, m);
        match res_no {
            0 => mail.one_res.clone(),
            1 => mail.two_res.clone(),
            _ => None,
        }
    }

    /// `ResWindow_Control(mail)` (0x0040b1a0): the reply chooser, its
    /// preview and the YES / NO confirmation. -1 while running.
    fn res_window_control(&mut self, x: &mut MailCtx, k: Keys, m: usize) -> i32 {
        if self.first() {
            return self.first_res_window_control(x, k, m);
        }
        let ret = self.res_window_state(x, k, m);
        if ret != -1 {
            return ret;
        }
        if k.unpush & (k.ok | k.cancel) != 0 {
            self.lock = 2;
        }
        -1
    }

    /// The mailer is Japan's first volume's ([`first`]).
    fn first(&self) -> bool {
        self.volume.revision() == Revision::InfJp
    }

    /// The chooser's four texts made, and its fade-in begun.
    fn open_replies(&mut self) {
        self.res_kanji = true;
        self.alpha = 0;
        self.res_mode = 10;
        self.resw_rdel = false;
        self.resw_del = false;
    }

    /// A window's alpha a frame on; whether it is all there.
    fn fade_in(&mut self) -> bool {
        self.alpha = (self.alpha + 8).min(128);
        self.alpha == 128
    }

    /// The chooser's cursor: the two replies and "Don't reply".
    fn choose_reply(&mut self, x: &mut MailCtx, k: Keys) {
        for (key, by) in [(Buttons::UP, -1), (Buttons::DOWN, 1)] {
            if self.rep.step(&k, key.bits()) {
                self.res_no += by;
                x.req.push(Request::Se(Se(6)));
            }
        }
        self.res_no = wrap(self.res_no, 3);
    }

    /// The confirmation's cursor: YES 1 above NO 0.
    fn choose_yes_no(&mut self, x: &mut MailCtx, k: Keys) {
        for (key, by) in [(Buttons::UP, 1), (Buttons::DOWN, -1)] {
            if self.rep.step(&k, key.bits()) {
                self.check_no += by;
                x.req.push(Request::Se(Se(6)));
                break;
            }
        }
        self.check_no = wrap(self.check_no, 2);
    }

    /// The chosen reply sent: the mail's state in the save.
    fn answered(&mut self, x: &mut MailCtx, m: usize) {
        x.save.set_mail(m, if self.res_no == 0 { MailState::RepliedOne } else { MailState::RepliedTwo });
        if x.save.rules.listening(piney_rules::HookKind::MailReplied) {
            let (mail, port) = (m as u16, x.save.rules.mail(m as u16).map(|(id, _)| id));
            let answer = u8::from(self.res_no != 0);
            self.tell(x.save, &piney_rules::Hook::MailReplied(piney_rules::hook::MailReplied { mail, port, answer }));
        }
    }

    /// The chooser gone: 3 a reply sent, 5 none, 2 back to the mail.
    fn close_replies(&mut self) -> i32 {
        self.res_mode = 8;
        self.res_no = 0;
        self.check_no = 0;
        self.res_kanji = false;
        match (self.resw_del, self.lock) {
            (true, _) => 3,
            (false, 1) => 5,
            (false, _) => 2,
        }
    }

    fn res_window_state(&mut self, x: &mut MailCtx, k: Keys, m: usize) -> i32 {
        let chosen = self.chosen(m);
        match self.res_mode {
            8 | 10 => {
                if self.res_mode == 8 {
                    self.open_replies();
                }
                if self.fade_in() && !std::mem::take(&mut self.tmp_res_text) {
                    self.res_mode = 9;
                }
                self.set_a(self.alpha);
                self.res_window(x, Some(RELAYSIZE), 0);
                self.reply_list(x, m);
            }
            9 => {
                self.choose_reply(x, k);
                if self.lock > 0 && k.push & k.ok != 0 {
                    self.rep.push_flg = 0;
                    self.rep.push_cnt = 0;
                    x.req.push(Request::Se(Se::OPEN));
                    if self.res_no == 0 || self.res_no == 1 {
                        self.set_res_phot();
                        self.res_mode = 13;
                        return self.res_no;
                    }
                    self.res_mode = 15;
                    self.lock = 1;
                    return 4;
                }
                if self.lock > 0 && k.push & k.cancel != 0 {
                    x.req.push(Request::Se(Se::CLOSE));
                    self.alpha = 0;
                    self.res_mode = 10;
                    self.lock = 1;
                    return 2;
                }
                self.res_window(x, Some(RELAYSIZE), 0);
                self.reply_list(x, m);
            }
            13 => {
                if let Some(re) = &chosen {
                    self.preview_res(x, k, re, m, -1);
                }
                if k.push & k.ok != 0 {
                    x.req.push(Request::Se(Se::OPEN));
                    self.res_mode = 11;
                    self.alpha = 0;
                } else if k.push & k.cancel != 0 {
                    x.req.push(Request::Se(Se::CLOSE));
                    self.resw_rdel = true;
                    self.alpha = 0;
                    self.res_mode = 10;
                    self.lock = 1;
                    self.set_phot();
                    if let Some(re) = &chosen {
                        self.preview_res(x, k, re, m, -1);
                    }
                    self.resw_rdel = false;
                    return 2;
                }
            }
            11 => {
                if self.fade_in() {
                    self.res_mode = 14;
                }
                self.set_a(self.alpha);
                self.res_window(x, None, 0);
                self.check_list(x);
                if let Some(re) = &chosen {
                    self.preview_res(x, k, re, m, -1);
                }
            }
            14 => {
                self.choose_yes_no(x, k);
                if k.push & k.ok != 0 {
                    x.req.push(Request::Se(Se::OPEN));
                    if self.check_no == 1 {
                        if let Some(re) = &chosen {
                            self.preview_res(x, k, re, m, 1);
                            self.answered(x, m);
                            self.preview_res(x, k, re, m, 1);
                        }
                        self.alpha = 0;
                        self.res_mode = 15;
                        self.resw_del = true;
                    } else {
                        if let Some(re) = &chosen {
                            self.preview_res(x, k, re, m, 0);
                        }
                        self.res_mode = 13;
                        return 1;
                    }
                } else if k.push & k.cancel != 0 {
                    if let Some(re) = &chosen {
                        self.preview_res(x, k, re, m, -1);
                    }
                    x.req.push(Request::Se(Se::CLOSE));
                    self.res_mode = 13;
                    return 1;
                }
                if self.res_mode != 15 {
                    if let Some(re) = &chosen {
                        self.preview_res(x, k, re, m, -1);
                    }
                    self.res_window(x, None, 0);
                    self.check_list(x);
                }
            }
            15 => {
                self.tmp_res_text = false;
                return self.close_replies();
            }
            _ => {}
        }
        -1
    }

    /// `PreviewRes(re, arg)` (0x0040bbf0): the chosen reply's text.
    fn preview_res(&mut self, x: &mut MailCtx, k: Keys, re: &ReMail, m: usize, arg: i32) {
        let line = re.lines.len() as i32;
        match self.pre_res_mode {
            16 | 17 => {
                if self.pre_res_mode == 16 {
                    if self.tmp_res_text {
                        return;
                    }
                    self.res_text = Some((m, self.res_no));
                    self.pre_res_mode = 17;
                }
                self.move_body(x, k, Scroll::PreRes, line);
                let s2 = if self.pre_res_pos > 0 { self.pre_res_pos } else { 0 };
                self.set_length_body(x, self.pre_res_pos, s2, line);
                if self.res_mode == 13 {
                    if k.push & k.ok != 0 {
                        self.pre_res_mode = 18;
                    } else if k.push & k.cancel != 0 {
                        self.pre_res_pos = 0;
                        self.pre_res_mode = 19;
                    }
                }
                if self.pre_res_mode != 19 {
                    self.write_res(x, re);
                }
            }
            18 => {
                if self.res_mode == 14 {
                    if k.push & k.ok != 0 {
                        if arg == 1 {
                            self.pre_res_mode = 19;
                        }
                        if arg == 0 {
                            self.pre_res_mode = 17;
                        }
                    } else if k.push & k.cancel != 0 {
                        self.pre_res_mode = 17;
                    }
                }
                if arg == -1 || arg == 0 {
                    self.write_res(x, re);
                    self.set_length_body(x, self.pre_res_pos, 0, line);
                }
            }
            19 => {
                self.tmp_res_text = self.res_text.take().is_some();
                self.pre_res_mode = 16;
            }
            _ => {}
        }
    }

    /// PreviewRes's text: the body under the title and the sender.
    fn write_res(&mut self, x: &mut MailCtx, re: &ReMail) {
        let view = x.views.kanji;
        let at = Places::of(x.fonts.region());
        for (r, l) in re.lines.iter().skip(self.pre_res_pos.max(0) as usize).take(ROWS as usize).enumerate() {
            x.text(KANJI_LAYER, &view, at.from_x, (at.row_y + ROW_H * r as i32) as f32, l, true);
        }
        x.head(&view, at.title_x, 22.0, &re.title);
        x.head(&view, at.from_x, 22.0, &re.from);
    }

    /// `SetA(kanji, a)` (0x0040c1c0): the reply window's alpha. The window
    /// hands over its first text, which is always set; the others only while
    /// it opens, so they stay at 120.
    fn set_a(&mut self, a: i32) {
        self.resmask.colour[3] = a as u8;
        self.res_kanji_alpha[0] = a as u8;
        self.set_a_opening(a);
    }

    fn set_a_opening(&mut self, a: i32) {
        if self.res_mode == 10 || self.res_mode == 11 {
            self.res_kanji_alpha = [a as u8; 2];
        }
    }

    /// `SetA(InfoKanji, a)`.
    pub fn set_a_info(&mut self, a: i32) {
        self.resmask.colour[3] = a as u8;
        self.info_alpha = a as u8;
        self.set_a_opening(a);
    }

    /// `ReplyList(mail, n)` (0x0040cd80): the two replies, "Don't reply",
    /// the heading, and the small cursor on the reply window.
    fn reply_list(&mut self, x: &mut MailCtx, m: usize) {
        let view = x.views.resk;
        let [first, a] = self.res_kanji_alpha;
        let mail = row(&self.table, &self.port, m);
        let one = mail.one_res.as_ref().map(|r| r.title.clone()).unwrap_or_default();
        let two = mail.two_res.as_ref().map(|r| r.title.clone()).unwrap_or_default();
        let [r, g, b, _] = kanji::shared().sprite_color_table[7];
        let mut title = |answer, y, s: &[u8], a| {
            let [r, g, b] = self.reply_colour(x, m, answer).unwrap_or([r, g, b]);
            x.text_in(RESK_LAYER, &view, [24.0, y], s, [r, g, b, a]);
        };
        title(0, 22.0, &one, first);
        title(1, 40.0, &two, a);
        x.text_a(RESK_LAYER, &view, 24.0, 58.0, &self.strings.nores.clone(), a);
        x.text_a(RESK_LAYER, &view, 10.0, 5.0, &self.strings.sel_remail.clone(), a);
        self.time_alpha_cur_draw(x, 8, 26 + ROW_H * self.res_no, true, true);
    }

    /// `CheckList(n)` (0x0040ced0): "Send e-mail?", YES, NO.
    fn check_list(&mut self, x: &mut MailCtx) {
        let view = x.views.resk;
        let [first, a] = self.res_kanji_alpha;
        x.text_a(RESK_LAYER, &view, 10.0, 10.0, &self.strings.send_mail.clone(), first);
        x.text_a(RESK_LAYER, &view, 24.0, 28.0, &self.strings.yes.clone(), a);
        x.text_a(RESK_LAYER, &view, 24.0, 46.0, &self.strings.no.clone(), a);
        self.time_alpha_cur_draw(x, 8, 49 - ROW_H * self.check_no, true, true);
    }

    /// `ResWindow(rect, y0)` (0x0040c250): a window of 8 x 8 tiles on the
    /// reply layer.
    fn res_window(&mut self, x: &mut MailCtx, rect: Option<[f32; 4]>, y0: i32) {
        let view = x.views.res;
        let (h, w) = match rect {
            Some(r) => (r[2], r[3]),
            None => (RESSIZE[2], RESSIZE[3]),
        };
        let m = &mut self.resmask;
        m.sx = 8.0;
        m.su = 8;
        m.sy = 8.0;
        m.sv = 8;
        m.wi = 1;
        let tile = |m: &mut Sprite, col: i32, row: usize, px: i32, py: i32| {
            m.wu = col;
            m.wv = cell::WIN_ROWS[row];
            m.dx = px as f32;
            m.dy = py as f32;
            m.make_packet(0, &view);
        };
        let col = |px: i32, middle_left: bool| {
            let mut c = if (middle_left && px == 0) || (!middle_left && px < 8) {
                cell::WIN_COLS[0]
            } else {
                cell::WIN_COLS[1]
            };
            if (px as f32) >= w - 8.0 {
                c = cell::WIN_COLS[2];
            }
            c
        };
        let mut px = 0;
        while px as f32 <= w {
            tile(m, col(px, false), 0, px, y0);
            px += 8;
        }
        let mut py = 8;
        while (py as f32) < h - 8.0 {
            let mut px = 0;
            while px as f32 <= w {
                tile(m, col(px, true), 1, px, py + y0);
                px += 8;
            }
            py += 8;
        }
        let mut px = 0;
        while px as f32 <= w {
            tile(m, col(px, false), 2, px, (h - 8.0 + y0 as f32) as i32);
            px += 8;
        }
    }

    /// `InfoWindow` (0x0040cfe0): "You have new mail." in a window at
    /// (160, 50). Returns the frame count.
    pub fn info_window(&mut self, x: &mut MailCtx) -> i32 {
        x.views.res = LayerView::frame(INFO_POS[0], INFO_POS[1], RESSIZE[3], RESSIZE[2], 1.0, AY_SQUARE);
        let view = x.views.res;
        let [dx, dy] = x.fonts.region().pick([48.0, 28.0], [24.0, 25.0]);
        x.text_a(RES_LAYER, &view, dx, dy, &self.strings.newmail.clone(), self.info_alpha);
        self.res_window(x, None, 0);
        self.resmask.send(&mut x.ctx.layers);
        self.counter += 1;
        self.counter
    }

    /// `InfoWindowEnd` (0x0040d0c0): "Reply sent." at (200, 150).
    fn info_window_end(&mut self, x: &mut MailCtx) {
        x.views.res = LayerView::frame(INFO_END_POS[0], INFO_END_POS[1], RESSIZE[3], RESSIZE[2], 1.0, AY_SQUARE);
        let view = x.views.res;
        let dx = x.fonts.region().pick(72.0, 50.0);
        x.text_a(RES_LAYER, &view, dx, 30.0, &self.strings.send_comp.clone(), self.info_alpha);
        self.res_window(x, None, 0);
    }

    /// `MailList_control::DrawBack` (0x00408f40): the photo with the frame
    /// object's transparency, the frame animation, then the two masks.
    pub fn draw_back(&mut self, x: &mut MailCtx) {
        if let Some((phot, pos)) = self.now_phot {
            let tp = self.phot_alpha();
            self.draw_photo(x.ctx, phot, pos, tp);
        }
        if self.mailview.is_set() {
            self.mailview.forward();
            self.mailview.draw(x.ctx);
        }
        self.mask.send(&mut x.ctx.layers);
        self.resmask.send(&mut x.ctx.layers);
    }

    fn phot_alpha(&self) -> f32 {
        let obj = self.desk.ccs.find_object(PHOT_OBJ);
        self.mailview.instances_all().into_iter().find(|i| Some(i.0) == obj).map_or(1.0, |i| i.2)
    }

    /// `ccClump::Draw` of `CMP_xddphotNN` placed at `pos` (`SetPhot`'s
    /// `sceVu0UnitMatrix` and `TransMatrix`).
    fn draw_photo(&self, ctx: &mut Ctx, phot: usize, pos: Vec3, tp: f32) {
        let file = &self.desk;
        let name = format!("CMP_xddphot{:02}", phot + 1);
        let Some(clump) = file.ccs.find_object(&name) else { return };
        let Some((_, nodes)) = file.scene.clumps.iter().find(|(c, _)| *c == clump) else { return };
        let view = ctx.view.clone();
        let rows = std::collections::HashMap::new();
        let world = vu0::to_mat4(&vu0::translation([pos.x, pos.y, pos.z, 1.0].map(f32::to_bits)));
        for &node in nodes {
            let Some(&model) = file.obj_model.get(&node) else { continue };
            let inst = Instance { object: node, model, world, alpha: tp };
            match &self.own_phot {
                Some(own) => draw_model_with(ctx, &view, file, &inst, own),
                None => draw_model(ctx, &view, file, &inst, 1.0, &rows),
            }
        }
    }

    /// The mail open, for tests and the report.
    pub fn open_mail(&self) -> Option<usize> {
        self.mail
    }

    /// A reply mail's steps (PreMode, ResubMode, ResMode, ResNo, and
    /// checkNo: the confirmation's YES 1, NO 0), for tests and the report.
    pub fn reply_state(&self) -> (i32, i32, i32, i32, i32) {
        (self.pre_mode, self.resub_mode, self.res_mode, self.res_no, self.check_no)
    }
}

/// A cursor of `n` places, past one end back at the other.
fn wrap(at: i32, n: i32) -> i32 {
    match at {
        i32::MIN..0 => n - 1,
        at if at >= n => 0,
        at => at,
    }
}

#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
enum Scroll {
    Pre,
    Re,
    PreRes,
}

/// `laysize`-style (x, y, hi, wid) to a `SetFrame(x, y, wid, hi, wid / 2,
/// hi / 2, 1, 6/7)` view.
pub fn frame(r: [f32; 4]) -> LayerView {
    LayerView::frame(r[0], r[1], r[3], r[2], 1.0, AY_SQUARE)
}

/// `xddesk01::TEX_xddcurs1`, with the palette its chunk names, and its
/// height.
pub(crate) fn cursor_texture(desk: &SceneFile) -> (TexRef, i32) {
    let tex = desk.ccs.find_object(names::TEX_XDDCURS1).unwrap_or(0);
    let clut = piney_data::texture::clut_of(&desk.ccs, tex).unwrap_or(0);
    (TexRef::Ccs { file: desk.stem.clone(), texture: tex, clut }, 64)
}

/// The views of the layers the mailer draws on.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Views {
    /// Layer 127, `Desktop_control.kanjilayer`.
    pub kanji: LayerView,
    /// Layer 128, `resLayer`.
    pub res: LayerView,
    /// Layer 129, `reskLayer`.
    pub resk: LayerView,
}

impl Default for Views {
    fn default() -> Self {
        Views { kanji: LayerView::default_layer(), res: frame(RELAYSIZE), resk: frame(RELAYSIZE) }
    }
}

/// What one mailer call needs from its caller.
pub struct MailCtx<'a> {
    pub ctx: &'a mut Ctx,
    pub fonts: &'a Fonts,
    pub names: Names,
    pub save: &'a mut SaveState,
    pub req: &'a mut Vec<Request>,
    pub views: &'a mut Views,
    /// `ccSys.count`: frames since boot.
    pub count: u32,
    pub frame_rate: u32,
    /// `CheckMenuType()` is -1, or the program never asks: see
    /// [`Keys::asked`].
    pub menu_free: bool,
}

impl MailCtx<'_> {
    /// The pad this frame, with whether a menu is in the way.
    pub(crate) fn keys(&self, pad: &Pad) -> Keys {
        Keys { menu_free: self.menu_free, ..Keys::of(pad, self.save) }
    }

    /// A kanji in `ccSpriteColorTable[7]`, sent at (dx, dy).
    pub(crate) fn text(&mut self, layer: i16, view: &LayerView, dx: f32, dy: f32, s: &[u8], shadow: bool) {
        let mut k = Kanji::init(3, 16);
        k.colour = kanji::shared().sprite_color_table[7];
        k.shadow = shadow;
        k.dx = dx;
        k.dy = dy;
        self.ctx.disp(self.fonts, &mut k, layer, view, s, &self.names);
    }

    /// An open mail's title or sender, as `SetMailData` leaves them.
    fn head(&mut self, view: &LayerView, dx: f32, dy: f32, s: &[u8]) {
        self.dark_text(view, dx, dy, s, false);
    }

    /// A text on the list's layer that is black in Japan (an open mail's
    /// head, the headlines), white in America.
    pub(crate) fn dark_text(&mut self, view: &LayerView, dx: f32, dy: f32, s: &[u8], shadow: bool) {
        let mut k = Kanji::init(3, 16);
        k.colour = kanji::shared().sprite_color_table[self.fonts.region().pick(7, 15)];
        k.shadow = shadow;
        k.dx = dx;
        k.dy = dy;
        self.ctx.disp(self.fonts, &mut k, KANJI_LAYER, view, s, &self.names);
    }

    /// A kanji in another colour of `ccSpriteColorTable` (its RGB; the
    /// alpha stays 0x80), with the drop shadow.
    pub(crate) fn text_rgb(&mut self, layer: i16, view: &LayerView, dx: f32, dy: f32, s: &[u8], rgba: [u8; 4]) {
        let mut k = Kanji::init(3, 16);
        k.colour = [rgba[0], rgba[1], rgba[2], 0x80];
        k.dx = dx;
        k.dy = dy;
        self.ctx.disp(self.fonts, &mut k, layer, view, s, &self.names);
    }

    fn text_a(&mut self, layer: i16, view: &LayerView, dx: f32, dy: f32, s: &[u8], a: u8) {
        let [r, g, b, _] = kanji::shared().sprite_color_table[7];
        self.text_in(layer, view, [dx, dy], s, [r, g, b, a]);
    }

    fn text_in(&mut self, layer: i16, view: &LayerView, at: [f32; 2], s: &[u8], colour: [u8; 4]) {
        let mut k = Kanji::init(3, 16);
        k.colour = colour;
        [k.dx, k.dy] = at;
        self.ctx.disp(self.fonts, &mut k, layer, view, s, &self.names);
    }

    fn disp(&mut self, k: &mut Kanji, layer: i16, view: &LayerView, s: &[u8]) {
        self.ctx.disp(self.fonts, k, layer, view, s, &self.names);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TimeAlphaCurDraw's closed form, checked in eemu by the mail
    /// investigation (count 0..299 and the wrap, both frame rates).
    #[test]
    fn cursor_blinks_like_the_game() {
        let one: Vec<u8> = (0..32).map(|c| cursor_alpha(c, 1)).collect();
        assert_eq!(&one[..4], &[48, 53, 58, 63]);
        assert_eq!(one[16], 128);
        assert_eq!(one[31], 53);
        assert_eq!(cursor_alpha(64, 2), 112);
        assert_eq!(cursor_alpha(0, 2), 48);
    }
}

/// Hooks for `tools/test_desktop_rs.py`: the mailer's cursor, scroll and
/// scroll-bar logic on a list of `n` mails, without drawing.
#[cfg(feature = "trace")]
pub mod probe {
    use super::*;

    /// The fields MoveLine and CurRepeat touch.
    pub type ListState = (i32, i32, i32, i32, i32, i16);

    impl Mailer {
        pub fn probe_list(&mut self, n: usize) {
            self.list = (0..n).collect();
        }

        /// (mailNO, MinMax, reflg, pushflg, pushcnt, RepeatCount).
        pub fn probe_state(&self) -> ListState {
            (self.mail_no, self.min_max, self.reflg, self.rep.push_flg, self.rep.push_cnt, self.rep.repeat_count)
        }

        pub fn probe_set(&mut self, s: ListState) {
            (self.mail_no, self.min_max, self.reflg, self.rep.push_flg, self.rep.push_cnt, self.rep.repeat_count) = s;
        }

        /// The members `tools/test_desktop_apps_rs.py` follows, in its order,
        /// and the photo shown.
        pub fn probe_all(&self) -> Vec<i32> {
            let photo = self.now_phot.map_or(-1, |(n, _)| n as i32);
            vec![
                self.mail_mode,
                self.pre_mode,
                self.resub_mode,
                self.res_mode,
                self.pre_res_mode,
                self.pre_pos,
                self.re_pos,
                self.pre_res_pos,
                self.res_no,
                self.check_no,
                self.lock,
                self.alpha,
                self.mail_no,
                self.min_max,
                self.reflg,
                self.rep.push_flg,
                self.rep.push_cnt,
                i32::from(self.rep.repeat_count),
                i32::from(self.new_mail_num),
                photo,
            ]
        }

        /// A fresh inbox (the table's flags as loaded).
        pub fn probe_reset_inbox(&mut self) {
            self.list.clear();
            self.new_mail_num = 0;
            for (n, f) in self.flags.iter_mut().enumerate() {
                let m = row(&self.table, &self.port, n);
                *f = Flags { re_flg: m.re_flg, mail_flg: m.mail_flg };
            }
        }

        /// (reFlg, mailFlg) of mail `m` in RAM.
        pub fn probe_flags(&self, m: usize) -> (i32, i32) {
            (self.flags[m].re_flg, self.flags[m].mail_flg)
        }

        pub fn probe_pre_pos(&self) -> i32 {
            self.pre_pos
        }

        pub fn probe_set_pre_pos(&mut self, p: i32) {
            self.pre_pos = p;
        }

        /// One MoveLine() with the pad (direct, push, unpush, repeat).
        pub fn probe_move_list(&mut self, x: &mut MailCtx, pad: [u32; 4]) {
            let k = Keys::probe(pad, x.save);
            self.move_line(x, k);
        }

        /// One MoveLine(PrePos, line).
        pub fn probe_move_body(&mut self, x: &mut MailCtx, pad: [u32; 4], line: i32) {
            let k = Keys::probe(pad, x.save);
            self.move_body(x, k, Scroll::Pre, line);
        }

        /// SetLength(MinMax) on the list: the scroll bar's (dy, sy).
        pub fn probe_length(&mut self, x: &mut MailCtx, top: i32) -> (f32, f32) {
            self.set_length_list(x, top);
            let _ = self.mask.queued_len();
            (self.mask.dy, self.mask.sy)
        }
    }
}
