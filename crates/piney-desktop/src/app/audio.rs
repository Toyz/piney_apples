//! `Audio_control` (DESKTOP.PRG, audio.cpp; constructor 0x00405b70): the Audio
//! screen, a menu of Sound Mode (the desktop music) and Movie Mode (the movies
//! unlocked), and a list for each (`docs/engine/desktop.md`, "Audio"). The
//! frame `laysize` (130, 131, 153 x 305) is on the kanji layer, the scroll bar
//! `scrsize` on `ScrLayer` (129) framed by `Tmpsize`; text is `ccKanji` with
//! the drop shadow in `ccSpriteColorTable[7]`.

use crate::keys::Keys;
use piney_data::tables::desktop;
use piney_data::tables::sjis::encode;
use piney_data::volume::{Region, Revision, Volume};
use piney_input::repeat::CurRepeat;
use piney_input::{Buttons, Pad};
use piney_render::TexRef;

use crate::app::mail::{MailCtx, cursor_texture, frame};
use crate::app::{bar_extent, blink_cursor, cell, cursor_alpha, scroll_bar};
use crate::assets::Assets;
use crate::content::{self, Rows, StrData, WaveData};
use crate::draw::anm::Ctx;
use crate::draw::kanji::dec2sjis;
use crate::draw::layers::{KANJI_LAYER, RESK_LAYER};
use crate::draw::sprite::Sprite;
use crate::draw::view::LayerView;
use crate::save::SaveState;
use crate::{Request, Se, draw::fade};
use piney_data::keyed::Keyed;
use piney_data::tables::kanji;

/// `Numremit`: rows a list shows.
pub const ROWS: i32 = 10;
/// `shiftRemit`, `UpRemit`: where a list starts scrolling down / up.
pub const SHIFT_REMIT: i32 = 7;
pub const UP_REMIT: i32 = 2;
/// Row pitch and first row.
pub const ROW_H: i32 = 17;
pub const ROW_Y: i32 = 5;
pub const TEXT_X: f32 = 32.0;
/// The two info lines (`Infokanji[2]`, `[3]`).
pub const INFO: [(f32, f32); 2] = [(165.0, 140.0), (165.0, 157.0)];
/// Their x on the Japanese discs.
const INFO_X_JAPAN: f32 = 159.0;
/// The menu's two items and their cursor.
pub const MENU: [(f32, f32); 2] = [(34.0, 60.0), (34.0, 95.0)];
pub const MENU_CURSOR: [(i32, i32); 2] = [(21, 65), (21, 100)];
/// The list cursor's x, its y past its row's, and its y with no row
/// selected.
pub const CURSOR_X: i32 = 20;
pub const CURSOR_DY: i32 = 6;
pub const CURSOR_NONE: i32 = 1;
/// `laysize` (x, y, hi, wid) (`ControlDataSet` 0x004062f0:
/// `SetFrame(130, 131, 305, 153, 152.5, 76.5, 1, 6/7)`).
pub const LAYSIZE: [f32; 4] = [130.0, 131.0, 153.0, 305.0];
/// `scrsize` (x, y, hi, wid): the scroll bar; x is never read.
pub const SCRSIZE: [f32; 4] = [246.0, 8.0, 138.0, 5.0];
/// `Tmpsize` (x, y, hi, wid): `ScrLayer`'s frame.
pub const TMPSIZE: [f32; 4] = [130.0, 131.0, 153.0, 155.0];
/// `ScrLayer`'s priority (`Init(129, 0)` in `SetData` 0x00405ee0).
pub const SCR_LAYER: i16 = RESK_LAYER;
/// `MAX_WAVE_NUM`: `Wave[50]`, "Original 01", is always listed.
pub const MAX_WAVE_NUM: usize = 50;
/// The movie's fades: `EntryFlash3(30, 1, 1, 0x80000000, ...)` before and
/// `EntryFlash(30, 0x80000000, ...)` after (`StartStream`, mode 5).
pub const MOVIE_FADE: u32 = 30;
/// The sound for Movie Mode refused in parody mode.
pub const SE_REFUSED: Se = Se(20);

/// The two info lines (`Infokanji`).
fn info(x: &mut MailCtx, lines: [&[u8]; 2]) {
    let view = x.views.kanji;
    for ((dx, dy), line) in INFO.into_iter().zip(lines) {
        let dx = x.fonts.region().pick(dx, INFO_X_JAPAN);
        x.text(KANJI_LAYER, &view, dx, dy, line, true);
    }
}

/// The screen's strings (`piney_data::tables::desktop`'s `AUDIO_`). `lock`'s
/// lines: 0 "#YClear the game#W", 1 "for #YVol." 2 "#W movies.", 3-4 "Watch
/// movies " / "you've obtained.", 5-6 "Change desktop " / "music.", 7 "???",
/// 8 "#YClear the game#W.", 9-10 "Cannot be used in" / "Parody Mode.", and
/// from Outbreak on 11-17, what [`crate::app::refusal`] says. Japan words the
/// first three the other way round: "#YVol." and the number, "#W's movies",
/// then "can be seen #Yafter the game is cleared#W".
#[derive(Clone)]
struct Strings {
    snd_mode: Vec<u8>,
    str_mode: Vec<u8>,
    lock: Vec<Vec<u8>>,
}

/// The disc's texts, never changed: a state writes none of them.
impl piney_data::keyed::OfVolume for Strings {
    fn of_volume(v: Volume) -> Strings {
        Strings::of(v)
    }
}

impl Strings {
    fn of(volume: Volume) -> Self {
        let t = desktop::of(volume);
        Strings {
            snd_mode: encode(t.audio_snd_mode),
            str_mode: encode(t.audio_str_mode),
            lock: t.audio_lock.iter().map(|s| encode(s)).collect(),
        }
    }
}

/// A fading element of the movie's (`ccScFade`), and its frames drawn.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
struct Fade {
    c0: u32,
    c1: u32,
    cnt: u32,
}

/// `Audio_control`.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Audio {
    curs: (TexRef, i32),
    #[serde(with = "piney_data::keyed::of_volume")]
    strings: Strings,
    /// The disc's `volumeNum`: Movie Mode opens once it is cleared.
    volume: Volume,
    waves: Keyed<Rows<WaveData>>,
    streams: Keyed<Rows<StrData>>,
    /// `WaveList`: `Wave` indices.
    pub wave_list: Vec<usize>,
    /// `StrList` and `StrNumList`: `Stream` indices and their volumes.
    pub str_list: Vec<(usize, i32)>,
    /// `pushflg`, `pushcnt`, `RepeatCount`.
    rep: CurRepeat,
    /// +0x2c `ClearFlg`: `saveData.clearFlag` as the screen opened.
    clear_flg: i32,
    /// +0x30, +0x44: the cursor and the top row of the list up.
    pub list_no: i32,
    pub min_max: i32,
    /// +0x40: 0 enter, 1 music, 2 the menu, 4 movies, 5 a movie, 6 leave.
    pub mode: i32,
    kill_flg: i8,
    /// +0x4c `NowNum`: the music playing, as a `Wave` index.
    pub now_num: usize,
    /// +0x50 `PreviewCount`: frames since a movie was chosen, -1 none.
    pub preview_count: i32,
    /// +0x90 `AccsMode`: the menu's cursor, 1 Sound, 2 Movie; kept.
    pub accs_mode: i32,
    /// +0xb4 `TempStr`: the movie under the cursor as last drawn.
    temp_str: Option<usize>,
    /// +0xbc `loadFlag`: `BgmRead` runs.
    load_flag: bool,
    mask: Option<Sprite>,
    scrmask: Option<Sprite>,
    scr_view: LayerView,
    fade: Option<Fade>,
    /// A movie without Japanese voices was asked for with them on: the
    /// desktop starts [`crate::app::refusal::Refusal`].
    refused: bool,
}

/// The volumes whose movies Outbreak and Quarantine do not play in Japanese:
/// they send the player to those discs.
const LAST_WITHOUT_JAPANESE: i32 = 2;

impl Audio {
    /// The constructor (0x00405b70) and the tables as the overlay loads
    /// them.
    pub fn new(assets: &Assets, save: &SaveState) -> piney_data::Result<Self> {
        let waves = content::rows(assets.volume, content::waves);
        let streams = content::rows(assets.volume, content::streams);
        Ok(Audio {
            curs: cursor_texture(&assets.desk),
            strings: Strings::of(assets.volume),
            volume: assets.volume,
            waves,
            streams,
            wave_list: Vec::new(),
            str_list: Vec::new(),
            rep: CurRepeat::default(),
            clear_flg: 0,
            list_no: 0,
            min_max: 0,
            mode: 0,
            kill_flg: 0,
            now_num: save.dt_bgm(),
            preview_count: -1,
            accs_mode: 1,
            temp_str: None,
            load_flag: false,
            mask: None,
            scrmask: None,
            scr_view: scr_frame(),
            fade: None,
            refused: false,
        })
    }

    /// `AddWaveList` (0x00406450) and `AddStrList` (0x004065b0), from
    /// `AddAllList`: `Wave[i]` for each bit i < 50 of `dtBgmList` set, then
    /// `Wave[50]`; `Stream[i]` for each bit of `dtStrList`, with its volume.
    /// From Mutation on the waves after the original (51 on) are listed by
    /// their bits too: the bound is a global equal to the table's rows (52
    /// on each later disc).
    pub fn add_lists(&mut self, save: &SaveState) {
        let bound = if self.volume.later() { self.waves.len() } else { MAX_WAVE_NUM };
        for i in (0..self.waves.len().min(bound)).filter(|&i| i != MAX_WAVE_NUM) {
            if save.bgm_unlocked(i) {
                self.wave_list.push(i);
            }
        }
        if MAX_WAVE_NUM < self.waves.len() {
            self.wave_list.push(MAX_WAVE_NUM);
        }
        for i in 0..self.streams.len() {
            if save.movie_unlocked(i) {
                self.str_list.push((i, content::stream_volume(self.volume, i)));
            }
        }
    }

    /// `ControlDataSet(kanjilayer)` (0x004062f0), as ChooseMode enters: the
    /// frame on the kanji layer (kept after leaving) and `ClearFlg`.
    pub fn control_data_set(&mut self, x: &mut MailCtx) {
        x.views.kanji = frame(LAYSIZE);
        self.clear_flg = i32::from(x.save.save.u8(piney_data::save::offset::CLEAR_FLAG) as i8);
    }

    /// `MainAudio_control` (0x00405700). Returns -1 to leave.
    pub fn main(&mut self, x: &mut MailCtx, pad: &Pad) -> i32 {
        let k = x.keys(pad);
        match self.mode {
            0 => {
                self.set_data();
                self.mode = 2;
            }
            1 => {
                if self.wave_list.is_empty() {
                    self.empty(x, k);
                    return 0;
                }
                self.wave_frame(x, k);
            }
            2 => {
                let r = self.select_mode(x, k);
                if r != 0 {
                    self.mode = r;
                }
            }
            4 => {
                if self.str_list.is_empty() {
                    self.empty(x, k);
                    return 0;
                }
                self.str_frame(x, k);
            }
            5 => {
                if self.preview_count == 30 {
                    self.draw_back(x);
                    // ccSndMoviePlayer(0, NowNum), SetFrameRate(2), every
                    // task asleep, SimplePlayStream, then back.
                    if let Some(s) = self.temp_str {
                        x.req.push(Request::Movie { stream: self.streams[s].str_num, bgm: self.now_num });
                    }
                    self.fade = Some(Fade { c0: 0x8000_0000, c1: 0, cnt: 0 });
                }
                self.str_frame(x, k);
                self.preview_count -= 1;
                if self.preview_count == -1 {
                    self.mode = 4;
                    self.rep.push_flg = 0;
                    self.rep.push_cnt = 0;
                    x.req.push(Request::EnableReset(true));
                }
            }
            6 => {
                if self.kill_flg == 0 {
                    self.kill_flg += 1;
                } else {
                    // DelData (0x00406370), ResetData (0x00405ea0).
                    self.mask = None;
                    self.scrmask = None;
                    self.rep.push_flg = 0;
                    self.min_max = 0;
                    self.rep.push_cnt = 0;
                    self.list_no = 0;
                    self.mode = 0;
                    self.kill_flg = 0;
                    return -1;
                }
            }
            _ => {}
        }
        self.mode
    }

    /// An empty list waits for cancel, back to the menu.
    fn empty(&mut self, x: &mut MailCtx, k: Keys) {
        if k.push & k.cancel != 0 {
            self.mode = 2;
            x.req.push(Request::Se(Se::CLOSE));
        }
    }

    /// `SetData` (0x00405ee0): the kanji, the masks (two packets each),
    /// `ScrLayer`.
    fn set_data(&mut self) {
        let (tex, h) = self.curs.clone();
        self.mask = Some(Sprite::mask(KANJI_LAYER, tex.clone(), h, 2));
        self.scrmask = Some(Sprite::mask(SCR_LAYER, tex, h, 2));
        self.scr_view = scr_frame();
    }

    /// `SelectMode` (0x00406770): the menu. Returns the mode chosen.
    fn select_mode(&mut self, x: &mut MailCtx, k: Keys) -> i32 {
        let mut r = 0;
        if self.rep.step(&k, Buttons::UP.bits()) {
            self.accs_mode -= 1;
            x.req.push(Request::Se(Se(6)));
        } else if self.rep.step(&k, Buttons::DOWN.bits()) {
            self.accs_mode += 1;
            x.req.push(Request::Se(Se(6)));
        }
        if self.accs_mode <= 0 {
            self.accs_mode = 2;
        }
        if self.accs_mode >= 3 {
            self.accs_mode = 1;
        }
        if k.push & k.ok != 0 {
            if self.accs_mode == 2 && x.save.parody() {
                x.req.push(Request::Se(SE_REFUSED));
            } else {
                r = if self.accs_mode == 2 { 4 } else { 1 };
                self.list_no = 0;
                self.min_max = 0;
                x.req.push(Request::Se(Se::OPEN));
            }
        } else if k.push & k.cancel != 0 {
            r = 6;
        }
        let view = x.views.kanji;
        let st = &self.strings;
        let (snd, strm) = if self.accs_mode == 1 {
            ([b"#G".as_slice(), &st.snd_mode].concat(), st.str_mode.clone())
        } else if self.accs_mode == 2 {
            (st.snd_mode.clone(), [b"#G".as_slice(), &st.str_mode].concat())
        } else {
            return r;
        };
        x.text(KANJI_LAYER, &view, MENU[0].0, MENU[0].1, &snd, true);
        x.text(KANJI_LAYER, &view, MENU[1].0, MENU[1].1, &strm, true);
        let (cx, cy) = MENU_CURSOR[(self.accs_mode - 1) as usize];
        self.time_alpha_cur_draw(x, cx, cy);
        let st = &self.strings;
        let lines: [Vec<u8>; 2] = if self.accs_mode == 1 {
            [st.lock[5].clone(), st.lock[6].clone()]
        } else if self.clear_now(x.save) >= self.volume.number() {
            [st.lock[3].clone(), st.lock[4].clone()]
        } else if x.save.parody() {
            [st.lock[9].clone(), st.lock[10].clone()]
        } else {
            let num = dec2sjis(self.volume, self.volume.number(), 2, 0);
            let [a, b, c] = [&st.lock[0], &st.lock[1], &st.lock[2]];
            match self.volume.region() {
                Region::America => [a.clone(), [b, &num[..], c].concat()],
                Region::Japan => [[a, &num[..], b].concat(), c.clone()],
            }
        };
        info(x, [&lines[0], &lines[1]]);
        r
    }

    /// `saveData.clearFlag`, which the menu reads each frame.
    fn clear_now(&self, save: &SaveState) -> i32 {
        i32::from(save.save.u8(piney_data::save::offset::CLEAR_FLAG) as i8)
    }

    /// `ListMove(listNO, MinMax, Number)` (0x00408050).
    fn list_move(&mut self, x: &mut MailCtx, k: Keys, n: i32) {
        if k.push & k.cancel != 0 {
            self.rep.push_flg = 0;
            self.rep.push_cnt = 0;
        }
        if self.load_flag {
            return;
        }
        let mut d = 0;
        if self.rep.step(&k, Buttons::UP.bits()) {
            x.req.push(Request::Se(Se(6)));
            self.list_no -= 1;
            d = 2;
            if self.list_no < 0 {
                self.list_no = n - 1;
                self.min_max = (n - ROWS).max(0);
            }
        } else if self.rep.step(&k, Buttons::DOWN.bits()) {
            x.req.push(Request::Se(Se(6)));
            self.list_no += 1;
            d = 1;
            if self.list_no > n - 1 {
                self.list_no = 0;
                self.min_max = 0;
            }
        }
        if self.list_no - self.min_max > SHIFT_REMIT && d == 1 && n - (self.min_max + ROWS) > 0 {
            self.min_max += 1;
        }
        if d == 2 && self.min_max > 0 && self.list_no - UP_REMIT < self.min_max {
            self.min_max -= 1;
        }
    }

    /// `SetLength(MinMax, Number)` (0x00407730): the bar's (dx, dy, sx, sy).
    fn length_packet(&self, min_max: i32, n: i32) -> [f32; 4] {
        use crate::eef::sub;
        let (len, dy) = bar_extent(SCRSIZE[2], ROWS, n, SCRSIZE[1], min_max, self.list_no == n - 1);
        [sub(sub(TMPSIZE[3], SCRSIZE[3]), 3.0), dy, SCRSIZE[3], len]
    }

    fn set_length(&mut self, min_max: i32, n: i32) {
        let p = self.length_packet(min_max, n);
        let view = self.scr_view;
        let Some(m) = self.scrmask.as_mut() else { return };
        scroll_bar(m, p, &view);
    }

    /// `Wavelist` (0x00407250): the music list's frame.
    fn wave_frame(&mut self, x: &mut MailCtx, k: Keys) {
        let n = self.wave_list.len() as i32;
        self.list_move(x, k, n);
        self.set_length(self.min_max, n);
        self.write_list(x);
        self.change_weve(x, k);
    }

    /// `WriteList` (0x00407db0): the music rows, the selected one's
    /// comment, the cursor.
    fn write_list(&mut self, x: &mut MailCtx) {
        let view = x.views.kanji;
        let mut cur_y = CURSOR_NONE;
        let top = self.min_max.max(0) as usize;
        for (r, &w) in self.wave_list.iter().skip(top).take(ROWS as usize).enumerate() {
            let r = r as i32;
            let y = (ROW_Y + ROW_H * r) as f32;
            let wave = &self.waves[w];
            if self.list_no == self.min_max + r {
                let s = [b"#G".as_slice(), &wave.title].concat();
                x.text(KANJI_LAYER, &view, TEXT_X, y, &s, true);
                info(x, [&wave.comment, &wave.comment2]);
                cur_y = ROW_Y + ROW_H * r + CURSOR_DY;
            } else {
                x.text(KANJI_LAYER, &view, TEXT_X, y, &wave.title, true);
            }
        }
        self.time_alpha_cur_draw(x, CURSOR_X, cur_y);
    }

    /// `ChangeWeve` (0x004072c0): OK on a piece not playing starts
    /// `BgmRead` (`ccSndChangeData(&Wave[n], NowNum)`) and writes `dtBgm`;
    /// the next frame finds it done (the port's load is immediate).
    fn change_weve(&mut self, x: &mut MailCtx, k: Keys) {
        if self.load_flag {
            self.load_flag = false;
            x.req.push(Request::EnableReset(true));
            return;
        }
        if k.asked().push & k.ok != 0 {
            x.req.push(Request::Se(Se::OPEN));
            let Some(&w) = self.wave_list.get(self.list_no as usize) else { return };
            let n = self.waves[w].no.max(0) as usize;
            if n == self.now_num {
                return;
            }
            x.req.push(Request::ChangeBgm { wave: n, old: self.now_num });
            self.load_flag = true;
            self.now_num = n;
            x.save.set_dt_bgm(n as i8);
            x.req.push(Request::EnableReset(false));
        } else if k.push & k.cancel != 0 {
            self.mode = 2;
            x.req.push(Request::Se(Se::CLOSE));
        }
    }

    /// `Strlist` (0x00406ef0): the movie list's frame.
    fn str_frame(&mut self, x: &mut MailCtx, k: Keys) {
        let n = self.str_list.len() as i32;
        if self.mode == 4 {
            self.start_stream(x, k);
            if self.preview_count == -1 {
                self.list_move(x, k, n);
            }
        }
        self.set_length(self.min_max, n);
        self.write_str_list(x);
    }

    /// A movie of `vol` has English voices alone while the save wants
    /// Japanese ones (`saveData.voice` 0), which Outbreak and Quarantine say
    /// rather than play it.
    fn english_only(&self, save: &SaveState, vol: i32) -> bool {
        self.volume.revision() >= Revision::Out
            && save.save.u8(piney_data::save::offset::VOICE) == 0
            && vol <= LAST_WITHOUT_JAPANESE
    }

    /// Whether the last frame refused a movie, once.
    pub fn take_refusal(&mut self) -> bool {
        std::mem::take(&mut self.refused)
    }

    /// `StartStream` (0x00406f90): OK on a movie the save may watch fades
    /// out over 30 frames, then mode 5 plays it.
    fn start_stream(&mut self, x: &mut MailCtx, k: Keys) {
        if self.preview_count == -1 && k.asked().push & k.ok != 0 {
            let vol = self.str_list.get(self.list_no as usize).map_or(i32::MAX, |s| s.1);
            if vol <= self.clear_flg && self.english_only(x.save, vol) {
                self.refused = true;
                return;
            }
            if vol <= self.clear_flg {
                self.preview_count = 0;
                self.fade = Some(Fade { c0: 0, c1: 0x8000_0000, cnt: 0 });
                x.req.push(Request::EnableReset(false));
            }
        } else if self.preview_count == -1 && k.push & k.cancel != 0 {
            self.mode = 2;
            x.req.push(Request::Se(Se::CLOSE));
        }
        if self.preview_count >= 0 {
            self.preview_count += 1;
        }
        if self.preview_count == 30 {
            self.mode = 5;
        }
    }

    /// A movie row's text and colour of `ccSpriteColorTable`: grey (0) while
    /// the save's clear flag is below its volume, `#G` under the cursor. From
    /// Outbreak on the cursor's row takes a colour too, green (20) or a dark
    /// green (12) for one that will not play, and the others' grey is also a
    /// movie's without the voices asked for.
    fn row_text(&self, save: &SaveState, name: &[u8], vol: i32, selected: bool) -> (Vec<u8>, usize) {
        let plays = vol <= self.clear_flg && !self.english_only(save, vol);
        match (selected, plays) {
            (true, _) if self.volume.revision() < Revision::Out => ([b"#G".as_slice(), name].concat(), 7),
            (true, true) => (name.to_vec(), 20),
            (true, false) => (name.to_vec(), 12),
            (false, true) => (name.to_vec(), 7),
            (false, false) => (name.to_vec(), 0),
        }
    }

    /// `WriteStrList(listNO, MinMax)` (0x00407860): the movie rows, the
    /// selected one's comment or "???", the cursor.
    fn write_str_list(&mut self, x: &mut MailCtx) {
        let view = x.views.kanji;
        let mut cur_y = CURSOR_NONE;
        let top = self.min_max.max(0) as usize;
        let rows: Vec<(usize, i32)> = self.str_list.iter().skip(top).take(ROWS as usize).copied().collect();
        for (r, (s, vol)) in rows.into_iter().enumerate() {
            let r = r as i32;
            let y = (ROW_Y + ROW_H * r) as f32;
            let strm = &self.streams[s];
            let selected = self.list_no == self.min_max + r;
            let (name, colour) = self.row_text(x.save, &strm.name, vol, selected);
            x.text_rgb(KANJI_LAYER, &view, TEXT_X, y, &name, kanji::shared().sprite_color_table[colour]);
            if selected {
                self.temp_str = Some(s);
                let (a, b) = if vol <= self.clear_flg {
                    (strm.comment.clone(), strm.comment2.clone())
                } else {
                    (self.strings.lock[7].clone(), self.strings.lock[8].clone())
                };
                info(x, [&a, &b]);
                cur_y = ROW_Y + ROW_H * r + CURSOR_DY;
            }
        }
        self.time_alpha_cur_draw(x, CURSOR_X, cur_y);
    }

    /// `TimeAlphaCurDraw(x, y, 0)` (0x00407470).
    fn time_alpha_cur_draw(&mut self, x: &mut MailCtx, px: i32, py: i32) {
        let Some(m) = self.mask.as_mut() else { return };
        let a = cursor_alpha(x.count, x.frame_rate);
        blink_cursor(m, a, cell::CURSOR, (px, py), &x.views.kanji, &mut x.ctx.layers);
    }

    /// `DrawBack` (0x004076e0): both masks.
    pub fn draw_back(&mut self, x: &mut MailCtx) {
        if let Some(m) = self.mask.as_mut() {
            m.send(&mut x.ctx.layers);
        }
        if let Some(m) = self.scrmask.as_mut() {
            m.send(&mut x.ctx.layers);
        }
    }

    /// The movie's fade, if one is up, drawn by `ccScFade` on the font layer.
    pub fn draw_fade(&mut self, ctx: &mut Ctx) {
        if let Some(f) = self.fade.as_mut() {
            fade::draw_colours(ctx, f.c0, f.c1, f.cnt, MOVIE_FADE);
            f.cnt += 1;
            if f.c1 == 0 && f.cnt > MOVIE_FADE {
                self.fade = None;
            }
        }
    }

    /// A piece of music's `Wave` entry.
    pub fn wave(&self, i: usize) -> Option<&WaveData> {
        self.waves.get(i)
    }
}

/// `ScrLayer`'s `SetFrame(130, 131, 155, 153, 77.5, 76.5, 1, 1)`.
fn scr_frame() -> LayerView {
    LayerView::frame(TMPSIZE[0], TMPSIZE[1], TMPSIZE[3], TMPSIZE[2], 1.0, 1.0)
}

/// Hooks for `tools/test_desktop_rs.py`: the list cursor, the scroll bar
/// and the list builds on given states, without drawing.
#[cfg(feature = "trace")]
pub mod probe {
    use super::*;

    impl Audio {
        /// A fresh cursor, `BgmRead` running or not.
        pub fn probe_reset(&mut self, loading: bool) {
            (self.list_no, self.min_max, self.rep) = (0, 0, CurRepeat::default());
            self.load_flag = loading;
        }

        /// ListMove over `n` entries with the pad (direct, push, unpush,
        /// repeat): (listNO, MinMax, pushflg, pushcnt, RepeatCount) after.
        pub fn probe_move(&mut self, x: &mut MailCtx, pad: [u32; 4], n: i32) -> (i32, i32, i32, i32, i16) {
            let k = Keys::probe(pad, x.save);
            self.list_move(x, k, n);
            (self.list_no, self.min_max, self.rep.push_flg, self.rep.push_cnt, self.rep.repeat_count)
        }

        /// The members `tools/test_desktop_apps_rs.py` follows, in its order,
        /// and the save's music.
        pub fn probe_all(&self, save: &SaveState) -> Vec<i32> {
            vec![
                self.rep.push_flg,
                self.rep.push_cnt,
                self.clear_flg,
                self.list_no,
                self.mode,
                self.min_max,
                i32::from(self.kill_flg),
                self.now_num as i32,
                self.preview_count,
                i32::from(self.rep.repeat_count),
                self.accs_mode,
                i32::from(self.load_flag),
                save.dt_bgm() as i32,
            ]
        }

        /// SetLength(MinMax, Number) with the cursor at `list_no`: (dx, dy,
        /// sx, sy).
        pub fn probe_length(&mut self, list_no: i32, min_max: i32, n: i32) -> [f32; 4] {
            self.list_no = list_no;
            self.length_packet(min_max, n)
        }

        /// AddWaveList and AddStrList over fresh lists.
        pub fn probe_add(&mut self, save: &SaveState) -> (Vec<usize>, Vec<(usize, i32)>) {
            self.wave_list.clear();
            self.str_list.clear();
            self.add_lists(save);
            (self.wave_list.clone(), self.str_list.clone())
        }
    }
}
