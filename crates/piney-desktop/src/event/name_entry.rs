//! `NameEntry_Control` (desktop.prg, NameEntry.cpp 0x00414310 - 0x0041b5b0):
//! the new game's name entry, which event 1 opens while the desktop's setup
//! runs (`ccEvent::Execute` case 156, 0x001b2070). [`NameEntry::new`] is the
//! construction (`Init` 0x004195b0), [`NameEntry::step`] one `Main`
//! (0x00414310). America's reaches the information pages, the English grid
//! for the user and character names, the confirmation and `SetSaveData`
//! (`plName`, `plRealName`), all on layer 131. Japan's asks a family name, a
//! given name and a character name, over five grids and a list of kanji by
//! reading ([`kanji_list`]). Texts, the grids and the forbidden names are
//! read from the program image (docs/engine/desktop.md).

mod frame;
mod kanji_list;
mod region;

use crate::keys::Keys;
use piney_input::repeat::CurRepeat;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_data::iso::Iso;
use piney_data::names;
use piney_data::tables::nameentry as ne;
use piney_data::tables::sjis::encode;
use piney_data::volume::{Revision, Volume};
use piney_data::{Error, Result};
use piney_input::{Buttons, Pad};
use piney_render::{Frame, TexRef};

use crate::assets::{FONT_FILE, read_fonts};
use crate::draw::anm::Ctx;
use crate::draw::cursor::bar_fade;
use crate::draw::kanji::{Fonts, Kanji, Kt, Names};
use crate::draw::own;
use crate::draw::sprite::Sprite;
use crate::draw::view::{LayerView, View};
use crate::eef;
use crate::event::message::{MsgDraw, WindowTexture, square};
use crate::save::{SaveState, offset};
use crate::{FRAME_RATE, Request, Se};
use kanji_list::KanjiList;
use piney_data::tables::kanji;
use region::{Block, Layout, Name, Shown};
pub use region::{GAME_MAX, Letters};

/// `ccLayer::Init(131, NULL)`: the entry's layer, framed as the default.
pub const LAYER: i16 = 131;
/// `fontLayer` (`fontInit`: `ccLayer::Init(240, NULL)`), where `fontSend`
/// sends the system font's packets (`fontDef`) every frame.
pub const FONT_LAYER: i16 = 240;

/// The face panel's scene file (`ccFacePanel::ccFacePanel` 0x001bb830);
/// its picture is the volume's (`piney_data::tables::nameentry`: Kite
/// before the bracelet on Infection, with it after).
pub const FACE_FILE: &str = "xwin_f00";

/// The system font's texture (`fontSetup`).
pub const FONT_TEX: &str = names::TEX_XASC00;

/// Bytes of a block row: seven two-byte cells (the copy loop's count).
pub const ROW_BYTES: usize = 14;
/// `m_NowMode`: the grid shown, of [`Layout::blocks`].
pub const MODES: i16 = 5;
/// `m_NowMode`'s English grid, which America's entry starts on, and the
/// kanji by reading.
const LETTERS_MODE: i16 = 2;
const KANJI_MODE: i16 = 4;
/// `m_SubTrans`: the fades' step.
pub const TRANS_STEP: i32 = 10;
/// `NameSelSet`: the `_` blinks every this many frames plus one.
pub const BLINK: i32 = 30;
/// `ccSpcParam` +0x24, +0x26: the face panel's HP and SP bars read them.
pub const SPC_MAX_HP: usize = 0x24;
pub const SPC_MAX_SP: usize = 0x26;
/// The bars' width.
pub const BAR_W: i32 = 56;

/// Sound effects.
pub const SE_MOVE: Se = Se(6);
/// L1 and R1 turn to another grid (Japan).
pub const SE_MODE: Se = Se(2);
pub const SE_OK: Se = Se(4);
pub const SE_BACK: Se = Se(7);
pub const SE_DIALOG_MOVE: Se = Se(17);
/// The dialog's YES / NO decided, an information page turned.
pub const SE_DIALOG_OK: Se = Se(18);
pub const SE_DIALOG_CANCEL: Se = Se(19);

/// `SetALLPos` (0x0041a350).
pub mod pos {
    pub const INFO: (i32, i32) = (120, 170);
    pub const LIST: (i32, i32) = (70, 145);
    pub const MSG_INFO: (i32, i32) = (70, 315);
    pub const F_AFF: (i32, i32) = (150, 200);
    pub const NAME_INFO: (i32, i32) = (150, 50);
    pub const FACE: (i32, i32) = (50, 14);
    /// Japan's: the line of grid names, and the line under the readings.
    pub const MODE: (i32, i32) = (77, 117);
    pub const KANJI_INFO: (i32, i32) = (185, 250);
    /// `m_hi`: a grid row's height.
    pub const HI: i32 = 20;
}

/// `ccMenuWindow::SetType` grids (wu, wv in 1/16 texels; cell w, h; cells
/// a row) and the others the entry's windows cut.
pub mod grid {
    pub type Grid = (i32, i32, i32, i32, i32);
    pub const TYPE_1: Grid = (0, 0, 14, 16, 18);
    pub const TYPE_2: Grid = (0, 768, 16, 16, 16);
    pub const BAR: Grid = (1536, 1536, 16, 20, 3);
    /// The name frame round the name being entered (`DrawWindow`).
    pub const WAKU: Grid = (0, 3456, 16, 16, 4);
    /// `DispTarget(8, 1)`: the panel, the tab and its end.
    pub const TARGET: Grid = (1024, 3072, 90, 44, 2);
    pub const TAB: Grid = (0, 1536, 16, 24, 6);
    pub const TAB_END: Grid = (640, 1536, 8, 24, 1);
    /// The face panel's HP / SP boxes, captions, and bar fill.
    pub const BOX: Grid = (1088, 2048, 8, 16, 2);
    pub const CAPTION: Grid = (0, 2048, 84, 16, 1);
    pub const FILL: Grid = (1344, 2048, 8, 8, 1);
    /// The tabs over a frame, their feet, and the scroll bar (`DispLine`
    /// mode 6, `DispScrollBar`).
    pub const TABS: Grid = (2816, 768, 14, 20, 5);
    pub const TAB_FEET: Grid = (2816, 1088, 14, 16, 5);
    pub const SCROLL: Grid = (3360, 0, 8, 16, 3);
    /// `ccFont::SetType(2)`: 10 x 12 cells from (128, 96), 12 a row.
    pub const FONT_2: Grid = (2048, 1536, 10, 12, 12);
}

/// C's `char *` view of a buffer: up to its first NUL.
fn cstr(b: &[u8]) -> &[u8] {
    &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]
}

/// `strcpy` into a fixed buffer.
fn strcpy(dst: &mut [u8], src: &[u8]) {
    let s = cstr(src);
    let n = s.len().min(dst.len().saturating_sub(1));
    dst[..n].copy_from_slice(&s[..n]);
    if n < dst.len() {
        dst[n] = 0;
    }
}

/// The entry's texts (`piney_data::tables::nameentry`), as the Shift-JIS it
/// draws: alike on America's volumes but for the names refused and the
/// bytes round the English grid.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Texts {
    /// `InfoMsg[0..5]`, lines 0 and 1 (`ccKanjiStrSeparate`).
    info: Vec<[Vec<u8>; 2]>,
    /// `ResetMsg[NameAct]`.
    reset: [Vec<u8>; 3],
    /// `StrMsg[0..4]`, lines 0..4 as `ccKanjiStrSeparate` finds them.
    str_msg: [[Vec<u8>; 4]; 4],
    all_reset: Vec<u8>,
    enter: Vec<u8>,
    affirmation: [Vec<u8>; 2],
    entry_name: Vec<u8>,
    entry_game_name: Vec<u8>,
    yes: Vec<u8>,
    no: Vec<u8>,
    /// `NameInfoBlock[NameAct]`: each name's label.
    labels: [[Vec<u8>; 3]; 3],
    /// `MenuBlockE[CurAct]`.
    menu: [Vec<u8>; 4],
    forbidden: Vec<Vec<u8>>,
    /// The grids by `m_NowMode`: `HiraBlock`, `KanaBlock`, `EigoBlock`,
    /// `KigouBlock`, `KanjiBlock`.
    grids: [Vec<Vec<u8>>; 5],
    /// The three rows before `EigoBlock` and the three past its end, which
    /// `SetBufBlock` copies with the cursor off America's grid: the
    /// volume's bytes there.
    around: [Vec<Vec<u8>>; 2],
    default_game: Vec<u8>,
    dashes: Vec<u8>,
    /// Japan's: `ModeBlock[NowMode]`, `STR_WARNING`, and the kanji.
    modes: Vec<Vec<u8>>,
    warning: Vec<u8>,
    kanji: kanji_list::Texts,
}

impl Texts {
    fn new(volume: Volume) -> Texts {
        let e = |s: &str| encode(s);
        let lines = |l: &[&str], k: usize| l.get(k).map_or_else(Vec::new, |s| encode(s));
        let lines4 = |l: &[&str]| [lines(l, 0), lines(l, 1), lines(l, 2), lines(l, 3)];
        let t = ne::of(volume);
        let rows = |grid: &[&str]| -> Vec<Vec<u8>> {
            grid.iter()
                .map(|s| {
                    let mut row = encode(s);
                    row.resize(ROW_BYTES, 0);
                    row
                })
                .collect()
        };
        Texts {
            info: t.info.iter().map(|l| [lines(l, 0), lines(l, 1)]).collect(),
            reset: [e(t.reset[0]), e(t.reset[1]), e(t.reset[2])],
            str_msg: [lines4(t.str_msg[0]), lines4(t.str_msg[1]), lines4(t.str_msg[2]), lines4(t.err_name)],
            all_reset: e(t.all_reset),
            enter: e(t.enter),
            affirmation: [lines(t.affirmation, 0), lines(t.affirmation, 1)],
            entry_name: e(t.entry_name),
            entry_game_name: e(t.entry_game_name),
            yes: e(t.yes),
            no: e(t.no),
            labels: [0, 1, 2].map(|i| [0, 1, 2].map(|k| lines(t.name_info[i], k))),
            menu: [0, 1, 2, 3].map(|i| e(t.menu[i])),
            forbidden: t.forbidden.iter().map(|s| e(s)).collect(),
            grids: [t.hira_block, t.kana_block, t.eigo_block, t.kigou_block, t.kanji_block].map(rows),
            around: [t.eigo_before, t.eigo_past].map(rows),
            default_game: e(t.default_game_name),
            dashes: e(t.face_dashes),
            modes: t.modes.iter().map(|s| e(s)).collect(),
            warning: e(t.warning),
            kanji: kanji_list::Texts::new(t.kanji_code_block, t.kanji_list),
        }
    }

    /// Row `no` of a grid (`char[][14]`): the 14 bytes `SetBufBlock`
    /// copies, its text then NULs. Past `HiraBlock`'s one row America's
    /// game reads its neighbours, which start with a NUL in every row from
    /// -3 to 20 on the two discs that reach it (Infection, Mutation).
    fn row(&self, mode: i16, no: i32) -> Vec<u8> {
        let grid = &self.grids[mode as usize];
        let [before, past] = &self.around;
        let row = if let Ok(no) = usize::try_from(no) {
            let past = || past.get(no - grid.len()).filter(|_| mode == LETTERS_MODE);
            grid.get(no).or_else(past)
        } else {
            before.get((no + before.len() as i32) as usize).filter(|_| mode == LETTERS_MODE)
        };
        row.cloned().unwrap_or_else(|| vec![0; ROW_BYTES])
    }
}

/// The alphas `AllTlans` writes into the entry's sprites (`color[0].a`),
/// 128 as `ccSprite`'s constructor leaves them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Alphas {
    pub info: i32,
    pub menu: i32,
    pub name_prev: i32,
    pub list: i32,
    pub name_info: i32,
    pub real_name: i32,
    pub windows: i32,
    pub waku: i32,
}

impl Default for Alphas {
    fn default() -> Self {
        Alphas {
            info: 128,
            menu: 128,
            name_prev: 128,
            list: 128,
            name_info: 128,
            real_name: 128,
            windows: 128,
            waku: 128,
        }
    }
}

/// `NameEntry_Control`'s members that decide what happens (names by the
/// DWARF), as `Init` (0x004195b0) leaves them.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Logic {
    /// The disc, for the grid the start pages lead to.
    pub volume: Volume,
    /// +0x230 `m_MainAct`, +0x232 `m_TempMainAct`, +0x1e0 `ReserveACT`.
    pub main_act: i16,
    pub temp_main_act: i16,
    pub reserve: i16,
    /// +0x000 `m_NowMode`: the grid; in America always the English one.
    pub now_mode: i16,
    pub tmp_now_mode: i16,
    /// +0x236 `m_CurAct`: 0 the grid, 1-3 the menu row (Default, One Back,
    /// Enter), 4 the dialog, 5 an information page.
    pub cur_act: i16,
    pub tmp_cur_act: i16,
    /// +0x14c `m_CurPos`, +0x154 `m_Max`, +0x15c `m_Min`, +0x1f0 `m_TmpX`.
    pub x: i32,
    pub y: i32,
    pub max: (i32, i32),
    pub min: (i32, i32),
    pub tmp_x: i32,
    /// +0x23a `m_NameAct`: 0 the family name (Japan), 1 the user's or
    /// given name, 2 the character name.
    pub name_act: i16,
    /// +0x240 `m_Q_Act`.
    pub q: i16,
    /// +0x22c `m_StrMaxNum`.
    pub str_max: i16,
    /// +0x23c `m_WinAct`: 0 a page, 1 the grid, 3 the dialog.
    pub win_act: i16,
    pub tmp_win_act: i16,
    /// +0x220 `m_winFlg`: the name frame pulsing up.
    pub win_flg: bool,
    /// +0x10e `m_NameNum`: characters entered.
    pub name_num: i16,
    /// +0x1f4 `m_dialog`: 1 YES, 0 NO.
    pub dialog: i16,
    /// +0x20c `m_InfoCount`: the page shown.
    pub info_count: i32,
    pub play_lock: i32,
    pub move_lock: i32,
    pub all_lock: i16,
    /// +0x21c `m_Err`: 1 no name, 2 no field back, 3 a forbidden name.
    pub err: i32,
    pub time_count: i32,
    pub switch: i32,
    /// +0x242 `m_Tlans_Act`: the fade's step.
    pub tlans: i16,
    /// +0x1f8 `m_Transparency`, +0x1fc `m_SubTrans`, +0x200 `m_winTrans`.
    pub trans: i32,
    pub sub_trans: i32,
    pub win_trans: i32,
    /// +0x21a `m_NameFlg`: the dialog's answer, 1 YES, -1 NO.
    pub name_flg: i16,
    /// `m_PushFlg`, `m_Pushcnt`, `m_RepeatCount`.
    pub rep: CurRepeat<i16>,
    /// +0x148 `m_SW`: 1 decide, -1 cancel this frame.
    pub sw: i16,
    /// +0x004 `m_NO`: the grid row under the cursor.
    pub no: i32,
    /// +0x1e2 `m_cbuf`: the cell under the cursor.
    pub cbuf: Vec<u8>,
    /// `*m_Blockbuf`: the row under the cursor, `#G` round the cell.
    pub blockbuf: Vec<u8>,
    /// `MyName`, `SurName`, `GameName`, by `m_NameAct`.
    pub names: [Name; 3],
    pub temp_name: Name,
    /// `TrueName`, `TrueSurName`: the first two as taken.
    pub true_names: [Name; 2],
    #[serde(with = "piney_data::keyed::array")]
    pub entry_name: [u8; 38],
    #[serde(with = "piney_data::keyed::array")]
    pub entry_game_name: [u8; 38],
    /// +0x16c `m_DispCurPos`: where the cursor goes (set by `KanjiDraw`,
    /// read by the next frame's `DrawCur`).
    pub disp_cur: (i32, i32),
    /// `AllTlans`' writes.
    pub alphas: Alphas,
    /// `ccMenuWindow::InitCursol(0)` on `m_Windows` asked for this frame.
    cursor_reset: bool,
    pub kanji: KanjiList,
}

impl Logic {
    fn new(volume: Volume, t: &Texts) -> Logic {
        let letters = Letters::of(volume);
        let names = [&b""[..], b"", &t.default_game];
        let names = std::array::from_fn(|i| letters.padded(names[i], letters.max[i]));
        let (now_mode, name_act) = volume.region().pick((LETTERS_MODE, 1), (0, 0));
        Logic {
            volume,
            main_act: 0,
            temp_main_act: 0,
            reserve: -1,
            now_mode,
            tmp_now_mode: 0,
            cur_act: 5,
            tmp_cur_act: 0,
            x: 0,
            y: 0,
            max: (0, 0),
            min: (0, 0),
            tmp_x: 0,
            name_act,
            q: name_act,
            str_max: letters.max[name_act as usize],
            win_act: 0,
            tmp_win_act: 0,
            win_flg: true,
            name_num: 0,
            dialog: 0,
            info_count: 0,
            play_lock: 0,
            move_lock: 0,
            all_lock: 1,
            err: 0,
            time_count: 0,
            switch: 1,
            tlans: 2,
            trans: 128,
            sub_trans: TRANS_STEP,
            win_trans: 128,
            name_flg: 0,
            rep: CurRepeat::default(),
            sw: 0,
            no: 0,
            cbuf: Vec::new(),
            blockbuf: t.row(0, 0),
            names,
            temp_name: Name::default(),
            true_names: [Name::default(); 2],
            entry_name: [0; 38],
            entry_game_name: [0; 38],
            disp_cur: (0, 0),
            alphas: Alphas::default(),
            cursor_reset: false,
            kanji: KanjiList::default(),
        }
    }

    fn letters(&self) -> &'static Letters {
        Letters::of(self.volume)
    }

    /// The grid of a mode.
    fn block(&self, mode: i16) -> &'static Block {
        Layout::of(self.volume).blocks[mode as usize]
    }

    /// The name `NameAct` picks.
    fn name_mut(&mut self) -> &mut Name {
        &mut self.names[self.name_act as usize]
    }

    fn name(&self) -> &Name {
        &self.names[self.name_act as usize]
    }

    /// `NameAct` on another name, the count at its first blank.
    fn turn_to(&mut self, name_act: i16) {
        self.name_act = name_act;
        self.q = name_act;
        self.str_max = self.letters().max[name_act as usize];
        self.name_num = self.letters().entered(self.name(), self.str_max);
    }

    /// `InitCursol(0)`, and the cursor back on the grid's first cell.
    fn cursor_home(&mut self) {
        self.cursor_reset = true;
        self.cur_act = 0;
        (self.x, self.y) = (0, 0);
    }

    /// What Enter and One Back keep of the screen while the fade runs.
    fn keep_screen(&mut self) {
        self.temp_main_act = self.main_act;
        self.tmp_win_act = self.win_act;
        self.tmp_now_mode = self.now_mode;
        self.sw = 0;
    }

    fn restore_screen(&mut self) {
        self.main_act = self.temp_main_act;
        self.win_act = self.tmp_win_act;
        self.now_mode = self.tmp_now_mode;
    }

    fn set_max(&mut self, mx: i32, my: i32) {
        self.max = (mx, my);
        self.min = (0, 0);
    }

    /// One `Main` (0x00414310) up to the draws: true when it returns 1
    /// from `SetSaveData`.
    fn main(&mut self, k: &Keys, t: &Texts, req: &mut Vec<Request>) -> bool {
        self.change_act();
        match self.main_act {
            // SetStartInfoMsg.
            0 => self.main_act = 1,
            1 => self.play_info(2),
            // SetHira, SetKana, SetEigo, SetKigou, SetKanji and their
            // Play halves.
            a @ (2 | 4 | 6 | 8 | 10) => self.set_grid(a / 2 - 1),
            a @ (3 | 5 | 7 | 9) => self.play_grid(a / 2 - 1),
            11 => self.play_kanji(&t.kanji),
            // SetNameOne, SetNameTwo.
            12 | 14 => self.take_name(),
            16 => self.set_name_three(),
            17 => self.play_name_three(),
            // SetInfoMsg.
            18 => {
                self.cur_act = 5;
                self.main_act = 19;
                self.win_act = 0;
            }
            19 => self.play_info(5),
            20 => return true,
            // PlayNameOne and PlayNameTwo (13, 15) are not reached.
            _ => {}
        }
        self.move_cur(&t.kanji, k, req);
        self.name_sel_set();
        if self.all_lock == 0 {
            self.judgment(t);
            self.set_buf_block(t);
            self.sel_name(t);
        }
        self.all_tlans();
        false
    }

    /// `ChangeACT` (0x0041a4a0).
    fn change_act(&mut self) {
        if self.reserve != -1 {
            self.main_act = self.reserve;
            self.reserve = -1;
            self.kanji.skip_blank = false;
            self.x = 0;
            self.y = 0;
            self.cur_act = 0;
            self.all_lock = 0;
        }
    }

    /// `PlayStartInfoMsg` (0x0041adf0, pages 0-1) and `PlayInfoMsg`
    /// (0x0041aeb0, pages 2-4): a decide fades the page out, and the next
    /// comes up as it fades in.
    fn play_info(&mut self, end: i32) {
        match self.sw {
            -1 => self.sw = 0,
            1 => self.tlans = 1,
            _ => {}
        }
        if self.tlans == 3 {
            self.info_count += 1;
        }
        if end == 2 {
            if self.info_count >= 2 {
                self.tlans = 2;
                // Infection and Mutation go to SetHira, whose PlayHira
                // sends NowMode 2 on to SetEigo; from Outbreak straight to
                // SetEigo (desktop.prg OUT 0x0042a708, QUA 0x0031b0e8).
                self.main_act = if self.volume.revision() >= Revision::Out { 6 } else { 2 };
                self.win_act = 1;
                self.cur_act = 0;
                let (x, y) = self.block(0).max;
                self.set_max(x, y);
            }
        } else if self.info_count >= end {
            self.main_act = 20;
        }
    }

    /// `SetHira` (0x0041aff0), `SetEigo` (0x0041b0c0) and the others: the
    /// mode's grid.
    fn set_grid(&mut self, mode: i16) {
        self.main_act = 2 * mode + 3;
        self.all_lock = 0;
        let (x, y) = self.block(mode).max;
        self.set_max(x, y);
        self.kanji.skip_blank |= mode == KANJI_MODE;
    }

    /// `PlayHira` (0x0041b030) and the others: on to the grid `NowMode` has
    /// turned to.
    fn play_grid(&mut self, mode: i16) {
        if self.now_mode != mode {
            self.reserve = 2 * self.now_mode + 2;
            self.all_lock = 1;
        }
    }

    /// `SetNameTwo` (0x0041a870), Japan's `SetNameOne`: a name taken, on to
    /// the next.
    fn take_name(&mut self) {
        self.dialog = 0;
        let taken = self.name_act;
        // strncpy(SurName, TempName, NameNum): the blanks after it stay.
        let n = self.name_num.max(0) as usize * self.letters().width;
        let temp = self.temp_name;
        self.name_mut()[..n].copy_from_slice(&temp[..n]);
        self.true_names[taken as usize] = *self.name();
        self.cursor_home();
        self.info_count = 2;
        self.turn_to(taken + 1);
        self.restore_screen();
        self.set_grid(self.now_mode);
    }

    /// `SetNameThree` (0x0041ab60): both names taken, the dialog.
    fn set_name_three(&mut self) {
        self.tmp_win_act = self.win_act;
        self.main_act = 17;
        self.win_act = 3;
        self.cur_act = 4;
        self.dialog = 0;
        let l = self.letters();
        let [family, given] = &self.true_names;
        let user = l.filled(given, l.max[1]);
        // Japan's is the family name, a space and the given name.
        let user = self.volume.region().pick(user.to_vec(), [l.filled(family, l.max[0]), b"\x81\x40", user].concat());
        self.entry_name = [0; 38];
        strcpy(&mut self.entry_name, &user);
        self.str_max = l.max[2];
        self.entry_game_name = [0; 38];
        strcpy(&mut self.entry_game_name, l.filled(&self.names[2], l.max[2]));
    }

    /// `PlayNameThree` (0x0041acc0): YES on to the last pages, NO (or
    /// cancel) back to Enter.
    fn play_name_three(&mut self) {
        match self.sw {
            1 => {
                self.name_flg = if self.dialog != 0 { 1 } else { -1 };
                self.tlans = 1;
            }
            -1 => {
                self.name_flg = -1;
                self.tlans = 1;
                self.sw = 0;
            }
            _ => {}
        }
        if self.name_flg != 0 && self.tlans == 3 {
            self.cursor_home();
            match self.name_flg {
                1 => {
                    self.name_num = 0;
                    self.main_act = 18;
                }
                -1 => {
                    self.main_act = self.temp_main_act;
                    self.win_act = self.tmp_win_act;
                    self.cur_act = 3;
                }
                _ => {}
            }
        }
    }

    /// `MoveCur` (0x004145d0).
    fn move_cur(&mut self, t: &kanji_list::Texts, k: &Keys, req: &mut Vec<Request>) {
        self.sw = 0;
        if self.play_lock == 1 || self.move_lock == 1 {
            return;
        }
        if region::japan(self.volume) {
            return self.move_cur_japan(t, k, req);
        }
        if self.tlans != 0 {
            return;
        }
        match self.cur_act {
            0 => self.normal_move(k, req),
            1..=3 => self.menu_move(k, req),
            // DiaMoveCur (0x00415040).
            4 => {
                if self.rep.step(k, Buttons::UP.bits()) {
                    self.dialog = 1;
                    req.push(Request::Se(SE_DIALOG_MOVE));
                } else if self.rep.step(k, Buttons::DOWN.bits()) {
                    self.dialog = 0;
                    req.push(Request::Se(SE_DIALOG_MOVE));
                } else if k.push & k.ok != 0 {
                    self.sw = 1;
                    req.push(Request::Se(SE_DIALOG_OK));
                } else if k.push & k.cancel != 0 {
                    self.sw = -1;
                    req.push(Request::Se(SE_DIALOG_CANCEL));
                }
            }
            // InfoMoveCur (0x00415130).
            5 if k.push & k.ok != 0 => {
                self.sw = 1;
                req.push(Request::Se(SE_DIALOG_OK));
            }
            _ => {}
        }
    }

    /// Off the grid's top or bottom onto the menu row, the item under the
    /// block the cursor was in.
    fn onto_menu(&mut self) {
        let third = (self.max.0 + 1) / 3;
        self.cur_act = if self.x < third {
            1
        } else if self.x < 2 * third {
            2
        } else {
            3
        };
        self.tmp_cur_act = self.cur_act;
        self.tmp_x = self.x;
    }

    /// `NormalMoveCur` (0x004146b0): the grid.
    fn normal_move(&mut self, k: &Keys, req: &mut Vec<Request>) {
        let mut moved = true;
        if self.rep.step(k, Buttons::UP.bits()) {
            self.y -= 1;
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, Buttons::DOWN.bits()) {
            self.y += 1;
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, Buttons::LEFT.bits()) {
            self.x -= 1;
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, Buttons::RIGHT.bits()) {
            self.x += 1;
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, k.ok) {
            self.sw = 1;
            req.push(Request::Se(SE_OK));
        } else if self.rep.step(k, k.cancel) {
            self.sw = -1;
            req.push(Request::Se(SE_BACK));
        } else {
            moved = false;
        }
        if !moved && self.rep.step(k, Buttons::START.bits()) {
            self.y = self.max.1;
            self.cur_act = 3;
            req.push(Request::Se(SE_MOVE));
        }
        if self.y > self.max.1 || self.y < self.min.1 {
            self.onto_menu();
        }
        self.wrap_x();
    }

    fn wrap_x(&mut self) {
        if self.x > self.max.0 {
            self.x = self.min.0;
        }
        if self.x < self.min.0 {
            self.x = self.max.0;
        }
    }

    /// Back onto the grid from the menu row: where the cursor left it, or
    /// the middle of the item's block.
    fn back_x(&mut self) {
        let block = self.max.0 / 3;
        let h = block / 2;
        if self.tmp_cur_act == self.cur_act {
            self.x = self.tmp_x;
        } else {
            match self.cur_act {
                1 => self.x = h,
                2 => self.x = block + h,
                3 => self.x = h + 2 * block,
                _ => {}
            }
        }
    }

    /// `MenuMoveCUr` (0x00414a70): the menu row.
    fn menu_move(&mut self, k: &Keys, req: &mut Vec<Request>) {
        if self.rep.step(k, Buttons::UP.bits()) {
            self.back_x();
            self.cur_act = 0;
            self.y = self.max.1;
            self.err = 0;
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, Buttons::DOWN.bits()) {
            self.back_x();
            self.cur_act = 0;
            self.y = self.min.1;
            self.err = 0;
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, Buttons::LEFT.bits()) {
            self.cur_act -= 1;
            self.err = 0;
            if self.cur_act <= 0 {
                self.cur_act = 3;
            }
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, Buttons::RIGHT.bits()) {
            self.cur_act += 1;
            self.err = 0;
            if self.cur_act >= 4 {
                self.cur_act = 1;
            }
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, Buttons::START.bits()) {
            self.err = 0;
            self.cur_act = 3;
            req.push(Request::Se(SE_MOVE));
        } else if self.rep.step(k, k.ok) {
            self.sw = 1;
            req.push(Request::Se(SE_OK));
        } else if self.rep.step(k, k.cancel) {
            self.sw = -1;
            req.push(Request::Se(SE_BACK));
        }
    }

    /// `NameSelSet` (0x004152f0): `TempName`, the name being entered with
    /// the next place blinking `_` / space.
    fn name_sel_set(&mut self) {
        if self.play_lock != 0 || self.cur_act == 4 {
            return;
        }
        let old = self.time_count;
        self.time_count += 1;
        if old == BLINK {
            self.time_count = 0;
            self.switch = -self.switch;
        }
        let l = self.letters();
        self.temp_name = *self.name();
        if self.name_num < self.str_max {
            l.put(&mut self.temp_name, self.name_num, if self.switch == 1 { l.blank } else { l.blink });
        }
    }

    /// `JudgmentProcess` (0x00418960): Enter and One Back.
    fn judgment(&mut self, t: &Texts) {
        if self.cur_act == 3 && self.sw == 1 {
            if self.name_num <= 0 {
                self.err = 1;
            } else {
                let l = self.letters();
                match check_name(l, l.filled(self.name(), self.str_max), self.name_act, &t.forbidden) {
                    Verdict::Empty => self.err = 1,
                    Verdict::Refused => self.err = 3,
                    Verdict::Taken => {
                        self.keep_screen();
                        if self.play_lock == 0 {
                            self.tlans = if self.name_act == 2 { 1 } else { 3 };
                            self.play_lock = 1;
                        }
                    }
                }
            }
        } else if self.cur_act == 2 && self.sw == 1 {
            // Nothing before the first name asked for.
            if self.name_act <= self.volume.region().pick(1, 0) {
                self.err = 2;
            } else {
                self.keep_screen();
                self.temp_name = self.names[self.name_act as usize - 1];
                if self.play_lock == 0 {
                    self.tlans = 3;
                    self.play_lock = 2;
                }
            }
        }
        if self.play_lock == 1 && self.tlans == 3 {
            match self.q {
                0 => self.main_act = 12,
                1 => self.main_act = 14,
                2 => self.main_act = 16,
                _ => {}
            }
            self.play_lock = 0;
        }
        if self.play_lock == 2 && self.tlans == 3 {
            self.cursor_home();
            self.turn_to(self.q - 1);
            self.restore_screen();
            self.set_grid(self.now_mode);
            self.play_lock = 0;
        }
    }

    /// `SetBufBlock` (0x00418f10): the row under the cursor into
    /// `m_Blockbuf`, and on the grid `CutInBlock` round its cell.
    fn set_buf_block(&mut self, t: &Texts) {
        let grid = match self.main_act {
            11 if self.kanji.open => {
                self.no = self.y;
                self.blockbuf = t.kanji.row(self.no);
                return if self.cur_act == 0 {
                    self.cut_in_block(self.x)
                };
            }
            a @ (3 | 5 | 7 | 9 | 11) => a / 2 - 1,
            _ => return,
        };
        self.no = self.block(grid).row(self.x, self.y);
        self.blockbuf = t.row(grid, self.no);
        if self.cur_act == 0 {
            self.cut_in_block(self.x % 5);
        }
    }

    /// `CutInBlock(cblk, point)` (0x00419390): `prefix #G cell #W rest`,
    /// the cell also into `m_cbuf` (a full-width space shows as a square).
    fn cut_in_block(&mut self, point: i32) {
        let b = self.blockbuf.clone();
        let at = |i: usize| b.get(i).copied().unwrap_or(0);
        let p = (2 * point).max(0) as usize;
        let prefix = &cstr(&b)[..cstr(&b).len().min(p)];
        let mut sel = cstr(&[at(p), at(p + 1)]).to_vec();
        self.cbuf = sel.clone();
        if sel == b"\x81\x40" {
            // A blank is not a reading, nor a kanji: neither can be decided.
            if self.kanji.open || (self.kanji.skip_blank && self.sw == 1) {
                self.sw = 0;
            }
            if !self.kanji.open {
                sel = b"\x81\xa1".to_vec();
            }
        }
        let rest: Vec<u8> = (p + 2..).map(at).take_while(|&c| c != 0).take(64).collect();
        let mut out = prefix.to_vec();
        out.extend_from_slice(b"#G");
        out.extend_from_slice(&sel);
        out.extend_from_slice(b"#W");
        out.extend_from_slice(&rest);
        self.blockbuf = out;
    }

    /// `SelName` (0x00415430): a cell entered, a character deleted, Default.
    fn sel_name(&mut self, t: &Texts) {
        let l = self.letters();
        if self.sw == 1 && self.cur_act == 0 {
            if self.main_act == 11 && self.now_mode != KANJI_MODE {
                return;
            }
            // A reading is not a letter: it opens the list.
            let reading = self.now_mode == KANJI_MODE && !self.kanji.open;
            if !reading && self.name_num < self.str_max {
                let (n, cell) = (self.name_num, self.cbuf.clone());
                l.put(self.name_mut(), n, &cell);
                self.name_num += 1;
            }
            if self.name_num == self.str_max {
                self.y = self.max.1;
                self.cur_act = 3;
            }
        } else if self.sw == -1 && self.cur_act != 4 && !self.kanji.open {
            let n = self.name_num;
            l.put(self.name_mut(), n - 1, l.blank);
            self.name_num = (n - 1).max(0);
        }
        if self.sw == 1 && self.cur_act == 1 {
            let (n, name): (i16, &[u8]) = if self.name_act == 2 { (l.default_len, &t.default_game) } else { (0, b"") };
            self.name_num = n;
            *self.name_mut() = l.padded(name, l.max[self.name_act as usize]);
        }
    }

    /// `AllTlans` (0x00415830): the fade's step (`m_Tlans_Act` 2 in from
    /// 0, 1 out then 3, 3 in, 4-9 settle, 0 still), the name frame's pulse,
    /// and the alphas of what the screen draws.
    fn all_tlans(&mut self) {
        match self.tlans {
            1 => {
                self.tlans = 5;
                self.move_lock = 1;
            }
            2 => {
                self.trans = 0;
                self.tlans = 6;
                self.move_lock = 1;
            }
            3 => self.tlans = 6,
            4 => self.tlans = 9,
            5 => {
                if self.win_act == 0 {
                    self.trans = 128;
                    self.tlans = 3;
                } else {
                    self.trans -= self.sub_trans;
                }
                if self.trans < 0 {
                    self.trans = 0;
                    self.tlans = 3;
                }
            }
            6 => {
                self.trans += self.sub_trans;
                if self.trans > 128 {
                    self.trans = 128;
                    self.tlans = 4;
                }
            }
            9 => {
                self.move_lock = 0;
                self.tlans = 0;
            }
            _ => {}
        }
        let a = &mut self.alphas;
        let t = self.trans;
        match self.win_act {
            0 => {
                a.info = t;
                a.windows = t;
            }
            1 => {
                a.info = t;
                a.menu = t;
                a.name_prev = t;
                a.list = t;
                if self.win_flg {
                    self.win_trans += self.sub_trans >> 1;
                    if self.win_trans > 128 {
                        self.win_trans = 128;
                        self.win_flg = false;
                    }
                } else {
                    self.win_trans -= self.sub_trans >> 1;
                    if self.win_trans < 0 {
                        self.win_trans = 0;
                        self.win_flg = true;
                    }
                }
                if t < 128 {
                    a.waku = t;
                    self.win_trans = 128;
                } else {
                    a.waku = self.win_trans;
                }
                a.windows = t;
            }
            2 => {
                a.menu = t;
                a.info = t;
                a.list = t;
                a.windows = t;
            }
            3 => {
                a.menu = t;
                a.info = t;
                a.name_info = t;
                a.real_name = t;
                a.list = t;
                a.windows = t;
            }
            _ => {}
        }
    }
}

/// What `CheckName` says of a name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Taken,
    Refused,
    Empty,
}

/// `CheckName` (0x00418db0) of a name's letters: whether it is only spaces,
/// or a character name that is one of the forbidden. Spaces do not count,
/// nor does the case of America's.
fn check_name(l: &Letters, name: &[u8], name_act: i16, forbidden: &[Vec<u8>]) -> Verdict {
    let space: &[u8] = if l.width == 1 { b" " } else { b"\x81\x40" };
    let mut s = name.chunks(l.width).filter(|&c| c != space).collect::<Vec<_>>().concat();
    if l.width == 1 {
        s.make_ascii_lowercase();
    }
    if s.is_empty() {
        Verdict::Empty
    } else if name_act == 2 && forbidden.iter().any(|f| cstr(f) == &s[..]) {
        Verdict::Refused
    } else {
        Verdict::Taken
    }
}

/// `ccMenuWindow::DispSelectCursol`'s state (+0xd0 on): the fading bars and
/// the wing.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct SelectCursor {
    sel: i16,
    idx: usize,
    a: [i16; 12],
    w: [f32; 12],
    x: [f32; 12],
    y: [f32; 12],
    wx: [f32; 6],
    wy: [f32; 6],
}

impl SelectCursor {
    /// `InitCursol(0)` (0x001b78b0).
    fn new() -> Self {
        SelectCursor {
            sel: -2,
            idx: 0,
            a: [0; 12],
            w: [0.0; 12],
            x: [0.0; 12],
            y: [0.0; 12],
            wx: [0.0; 6],
            wy: [0.0; 6],
        }
    }

    fn init(&mut self) {
        self.sel = -2;
        self.idx = 0;
        self.a = [0; 12];
    }
}

/// `ccMenuWindow` +0x1ac, +0x1ae: `DispPageCursol`'s alpha and its step.
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
struct PageCursor {
    a: i16,
    da: i16,
}

/// A trace event, built only when the `trace` feature records it.
fn event(f: impl FnOnce() -> String) {
    #[cfg(feature = "trace")]
    trace::push(f);
    #[cfg(not(feature = "trace"))]
    let _ = f;
}

fn hex(s: &[u8]) -> String {
    s.iter().map(|b| format!("{b:02x}")).collect()
}

/// One of the screen's `ccKanji`s: its name and index in the trace, its
/// type, its colour in `ccSpriteColorTable`, its drop shadow and its alpha.
#[derive(Clone, Copy)]
struct Line<'a> {
    name: &'a str,
    i: Option<usize>,
    kt: Kt,
    ink: usize,
    shadow: bool,
    alpha: i32,
}

impl<'a> Line<'a> {
    fn new(name: &'a str, i: Option<usize>, kt: Kt, alpha: i32) -> Line<'a> {
        Line { name, i, kt, ink: 7, shadow: true, alpha }
    }
}

/// An object's name for the trace: `List[3]`, `Windows`.
fn label(name: &str, i: Option<usize>) -> String {
    match i {
        Some(i) => format!("{name}[{i}]"),
        None => name.to_string(),
    }
}

/// A sprite of the entry's and its name for the trace.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Spr {
    s: Sprite,
    #[serde(with = "piney_data::keyed::name")]
    name: piney_data::keyed::Name,
}

impl Spr {
    fn new(name: &'static str, layer: i16, tex: TexRef, tex_h: i32, packet_max: usize) -> Spr {
        Spr { s: Sprite::mask(layer, tex, tex_h, packet_max), name }
    }

    fn grid(&mut self, g: grid::Grid) {
        (self.s.wu, self.s.wv, self.s.su, self.s.sv, self.s.wi) = g;
    }

    fn at(&mut self, dx: f32, dy: f32) {
        self.s.dx = dx;
        self.s.dy = dy;
    }

    fn size(&mut self, sx: f32, sy: f32) {
        self.s.sx = sx;
        self.s.sy = sy;
    }

    fn rgb(&mut self, c: [u8; 4]) {
        self.s.colour[..3].copy_from_slice(&c[..3]);
    }

    fn alpha(&mut self, a: i32) {
        self.s.colour[3] = a as u8;
    }

    /// `ccSprite::MakePacket(code, 1)`.
    fn pkt(&mut self, code: u8, view: &LayerView) {
        let s = &self.s;
        let name = self.name;
        event(|| {
            let f = [s.dx, s.dy, s.sx, s.sy, s.cx, s.cy].map(f32::to_bits);
            format!(
                "[\"pkt\",\"{name}\",{code},[{},{},{},{},{},{}],{},{},{},{},{},[{},{},{},{}],{}]",
                f[0],
                f[1],
                f[2],
                f[3],
                f[4],
                f[5],
                s.su,
                s.sv,
                s.wu,
                s.wv,
                s.wi,
                s.colour[0],
                s.colour[1],
                s.colour[2],
                s.colour[3],
                s.flip_u as i32
            )
        });
        self.s.make_packet(code, view);
    }

    /// `ccSprite::SendPacket`.
    fn send(&mut self, ctx: &mut Ctx) {
        event(|| format!("[\"send\",\"{}\"]", self.name));
        self.s.send(&mut ctx.layers);
    }

    /// `ccMenuWindow::DispSquare(w, h, NULL)` at (dx, dy) (message.rs'
    /// port of it), in the sprite's colour.
    fn square(&mut self, w: i32, h: i32, view: &LayerView) {
        let mut cells = Vec::new();
        square(&mut cells, self.s.dx, self.s.dy, w, h, self.s.colour[3]);
        for c in cells {
            if let MsgDraw::Cell { code, dx, dy, sx, sy, grid, .. } = c {
                self.grid(grid);
                self.at(dx, dy);
                self.size(sx, sy);
                self.pkt(code, view);
            }
        }
    }
}

/// The system font's `MakePacketStr(str, 0)`: a cell for each byte in
/// 0x21-0x7f, every byte a cell's width on.
fn font_str(f: &mut Spr, text: &[u8], view: &LayerView) {
    let s = &f.s;
    let name = f.name;
    event(|| {
        let v = [s.dx, s.dy, s.sx, s.sy].map(f32::to_bits);
        format!(
            "[\"str\",\"{name}\",[{},{},{},{}],{},{},{},{},{},[{},{},{},{}],\"{}\"]",
            v[0],
            v[1],
            v[2],
            v[3],
            s.su,
            s.sv,
            s.wu,
            s.wv,
            s.wi,
            s.colour[0],
            s.colour[1],
            s.colour[2],
            s.colour[3],
            hex(text)
        )
    });
    for &c in cstr(text) {
        if (0x21..0x80).contains(&c) {
            f.s.make_packet(c - 0x20, view);
        } else {
            f.s.dx = eef::add(f.s.dx, f.s.sx);
        }
    }
}

/// The C remainder and quotient of a hardware `div` by zero as the EE gives
/// them (LO -1 for a dividend at or above zero, else 1).
fn div_ee(n: i32, d: i32) -> i32 {
    if d == 0 { if n < 0 { 1 } else { -1 } } else { n.wrapping_div(d) }
}

/// The new game's name entry.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct NameEntry {
    fonts: Fonts,
    texts: Texts,
    logic: Logic,
    view: LayerView,
    /// `m_Windows`, `m_WinWaku`, `m_Face`'s two sprites (the picture, and
    /// the panel cut from the window texture), and the system font.
    windows: Spr,
    waku: Spr,
    face0: Spr,
    face1: Spr,
    font: Spr,
    /// `m_Windows`' cursor states.
    cursor: SelectCursor,
    page: PageCursor,
    done: bool,
    requests: Vec<Request>,
}

/// A texture of a scene file in `DATA.BIN` and its height, drawn through
/// its own palette.
fn texture(archive: &Archive, file: &str, name: &str) -> Result<(TexRef, i32)> {
    let ccs = Ccs::parse(archive.inflate_named(file)?)?;
    let object = ccs.find_object(name).ok_or_else(|| Error::NotFound(format!("{file}::{name}")))?;
    let (textures, _) = piney_data::texture::read(&ccs)?;
    let t = textures.iter().find(|t| t.object == object).ok_or_else(|| Error::NotFound(name.to_string()))?;
    Ok((TexRef::Ccs { file: file.to_string(), texture: object, clut: t.clut }, 1 << t.th))
}

impl NameEntry {
    /// `new NameEntry_Control; Init()`: the disc's volume for the fonts,
    /// and the textures (`xwindow`, `xwin_f00`, `xasc00`).
    pub fn new(iso: &mut Iso, archive: &Arc<Archive>, state: &SaveState) -> Result<NameEntry> {
        NameEntry::of(iso.volume()?, archive, state)
    }

    /// As [`NameEntry::new`] for a volume.
    pub fn of(volume: Volume, archive: &Archive, _state: &SaveState) -> Result<NameEntry> {
        let fonts = read_fonts(volume, archive)?;
        let texts = Texts::new(volume);
        let win = WindowTexture::read(archive).ok_or_else(|| Error::NotFound("xwindow::TEX_xwindo00".into()))?;
        let (face_tex, face_h) = texture(archive, FACE_FILE, ne::of(volume).face_tex)?;
        let (font_tex, font_h) = texture(archive, FONT_FILE, FONT_TEX)?;
        let logic = Logic::new(volume, &texts);
        let mut windows = Spr::new("Windows", LAYER, win.tex.clone(), win.tex_h, 300);
        windows.grid(grid::TYPE_1);
        let mut waku = Spr::new("WinWaku", LAYER, win.tex.clone(), win.tex_h, 300);
        waku.grid(grid::TYPE_1);
        let face0 = Spr::new("Face.spr0", LAYER, face_tex, face_h, 2);
        let face1 = Spr::new("Face.spr1", LAYER, win.tex, win.tex_h, 32);
        let font = Spr::new("font", FONT_LAYER, font_tex, font_h, 1024);
        Ok(NameEntry {
            fonts,
            texts,
            logic,
            view: LayerView::default_layer(),
            windows,
            waku,
            face0,
            face1,
            font,
            cursor: SelectCursor::new(),
            page: PageCursor::default(),
            done: false,
            requests: Vec::new(),
        })
    }

    /// One `Main`. On the frame it returns 1 the names are written into the
    /// save (`SetSaveData`: `plName` the character name, `plRealName` the
    /// user name) and nothing is drawn; after that it does nothing. `count`
    /// is `ccSys.count`, which Japan's button pictures pulse by.
    pub fn step(&mut self, pad: &Pad, state: &mut SaveState, count: u32) -> Frame {
        let mut ctx = Ctx::new(View::default());
        if self.done {
            return ctx.finish();
        }
        if state.save.u8(offset::NEW_GAME_FLAG) != 0 {
            self.done = true;
            return ctx.finish();
        }
        let keys = Keys::of(pad, state);
        let finished = self.logic.main(&keys, &self.texts, &mut self.requests);
        if std::mem::take(&mut self.logic.cursor_reset) {
            self.cursor.init();
            self.page = PageCursor::default();
        }
        if finished {
            self.set_save_data(state);
            self.done = true;
            return ctx.finish();
        }
        let names = state.names();
        let spc = offset::SPC_PARAM;
        let bars = (state.save.i16(spc + SPC_MAX_HP), state.save.i16(spc + SPC_MAX_SP));
        self.draw_cur(&mut ctx);
        self.kanji_draw(&mut ctx, &names);
        self.draw_window(&mut ctx, &names, bars, count);
        ctx.finish()
    }

    /// `Main` has returned 1.
    pub fn done(&self) -> bool {
        self.done
    }

    /// The sound effects the frames since the last call asked for.
    pub fn take_requests(&mut self) -> Vec<Request> {
        std::mem::take(&mut self.requests)
    }

    /// The logic's state, for inspection.
    pub fn logic(&self) -> &Logic {
        &self.logic
    }

    /// `SetSaveData` (0x004152a0): `strcpy(plName, EntryGameName)`,
    /// `strcpy(plRealName, EntryName)`.
    fn set_save_data(&self, state: &mut SaveState) {
        let b = state.save.bytes_mut();
        strcpy(&mut b[offset::PL_NAME..offset::PL_NAME + 24], &self.logic.entry_game_name);
        strcpy(&mut b[offset::PL_REAL_NAME..offset::PL_REAL_NAME + 24], &self.logic.entry_name);
    }

    /// A `ccKanji::Disp(text, -1)` on the layer, which sends at once.
    fn kanji(&self, ctx: &mut Ctx, names: &Names, line: Line, (dx, dy): (i32, i32), text: &[u8]) {
        let Line { name, i, kt, ink, shadow, alpha } = line;
        let text = cstr(text);
        let c = kanji::shared().sprite_color_table[ink];
        let colour = [c[0], c[1], c[2], alpha as u8];
        let (fx, fy) = (eef::from_int(dx), eef::from_int(dy));
        event(|| {
            format!(
                "[\"kanji\",\"{}\",{},{},{},{},[{},{},{},{}],\"{}\"]",
                label(name, i),
                kt as i32,
                shadow as i32,
                fx.to_bits(),
                fy.to_bits(),
                colour[0],
                colour[1],
                colour[2],
                colour[3],
                hex(text)
            )
        });
        let mut k = Kanji::init(3, 16);
        k.kt = kt;
        k.colour = colour;
        k.shadow = shadow;
        k.dx = fx;
        k.dy = fy;
        ctx.disp(&self.fonts, &mut k, LAYER, &self.view, text, names);
    }

    /// `DrawCur` (0x00418860): on the grid, the cursor 20 right and down of
    /// where the last `KanjiDraw` put it (in the kanji list only down), the
    /// wing only.
    fn draw_cur(&mut self, ctx: &mut Ctx) {
        if self.logic.win_act != 1 {
            return;
        }
        let (x, y) = self.logic.disp_cur;
        let on = |v| eef::to_int(eef::add(eef::from_int(v), 20.0));
        self.logic.disp_cur = (if self.logic.kanji.open { x } else { on(x) }, on(y));
        let t = self.logic.trans;
        if t != 0 || self.logic.volume.early() {
            let (x, y) = self.logic.disp_cur;
            self.select_cursor(eef::from_int(x), eef::from_int(y), 1, 1, t, 1);
            self.windows.send(ctx);
        }
    }

    /// `m_Windows->DispSelectCursol(x, y, w, sn, a, bits)` (0x001b7910):
    /// bit 2 the bars (a new one on the item `sn` when it changes, the old
    /// fading), bit 1 the six-feather wing chasing the item.
    fn select_cursor(&mut self, x: f32, y: f32, w: i32, sn: i16, alpha: i32, bits: u32) {
        use eef::{add, div, from_int, mul, sub};
        let fr = FRAME_RATE as i32;
        let (view, volume) = (self.view, self.logic.volume);
        let c = &mut self.cursor;
        let win = &mut self.windows;
        if c.sel == -2 {
            c.wx = [sub(x, 16.0); 6];
            c.wy = [sub(y, 18.0); 6];
        }
        if sn != c.sel {
            c.sel = sn;
            let mut m = 255;
            for j in 0..12 {
                if c.a[j] < m {
                    m = c.a[j];
                    c.idx = j;
                }
            }
            c.a[c.idx] = 128;
            c.w[c.idx] = from_int((w - 1) * 14);
            c.x[c.idx] = add(6.0, x);
            c.y[c.idx] = sub(y, 2.0);
        }
        win.grid(grid::BAR);
        for s in 0..12 {
            if c.a[s] == 0 {
                continue;
            }
            let a = i32::from(c.a[s]);
            if s == c.idx {
                if a < 48 {
                    c.a[s] = 96;
                } else {
                    let mut step = (32 - a) / 16 / (3 - fr);
                    if step >= 0 {
                        step = -1;
                    }
                    c.a[s] = (a + step) as i16;
                }
            } else {
                c.a[s] -= bar_fade(volume, c.a[s], FRAME_RATE);
                if c.a[s] < 8 {
                    c.a[s] = 0;
                    continue;
                }
            }
            if alpha < i32::from(c.a[s]) {
                c.a[s] = alpha as i16;
            }
            if bits & 2 != 0 {
                win.alpha(i32::from(c.a[s]));
                win.size(16.0, 20.0);
                win.at(c.x[s], c.y[s]);
                win.pkt(0, &view);
                win.size(c.w[s], 20.0);
                win.at(add(16.0, c.x[s]), c.y[s]);
                win.pkt(1, &view);
                win.size(16.0, 20.0);
                win.at(add(add(16.0, c.x[s]), c.w[s]), c.y[s]);
                win.pkt(2, &view);
            }
        }
        if bits & 1 != 0 {
            win.alpha(alpha);
            win.grid(grid::TYPE_2);
            win.size(20.0, 20.0);
            let mut f = from_int(i32::from(c.a[c.idx]));
            f = if eef::lt(96.0, f) { div(f, 10.0) } else { sub(div(f, 12.0), 4.0) };
            let tx = add(x, sub(f, 16.0));
            let ty = add(y, sub(f, 18.0));
            for k in (0..6).rev() {
                if k > 0 {
                    let d = mul(sub(10.0, from_int(k as i32)), sub(3.0, from_int(fr)));
                    c.wx[k] = add(c.wx[k - 1], div(sub(tx, c.wx[k - 1]), d));
                    c.wy[k] = add(c.wy[k - 1], div(sub(ty, c.wy[k - 1]), d));
                    let g = (128 - 8 * k) as u8;
                    win.rgb([g, g, g, 0]);
                    win.alpha((48 - 8 * k as i32).min(alpha));
                } else {
                    let d = div(4.5, from_int(fr));
                    c.wx[0] = add(c.wx[0], div(sub(tx, c.wx[0]), d));
                    c.wy[0] = add(c.wy[0], div(sub(ty, c.wy[0]), d));
                    win.rgb(kanji::shared().sprite_color_table[7]);
                    win.alpha(alpha);
                }
                win.at(c.wx[k], c.wy[k]);
                win.pkt(10, &view);
            }
        }
    }

    /// `KanjiDraw` (0x004166b0): the screen's text, and `m_DispCurPos`.
    fn kanji_draw(&mut self, ctx: &mut Ctx, names: &Names) {
        let l = self.logic.clone();
        let act = if matches!(l.main_act, 12 | 14 | 16) { l.temp_main_act } else { l.main_act };
        match act {
            1 | 19 => self.draw_page(ctx, names),
            17 => {
                self.draw_question(ctx, names);
                if l.name_act == 2 {
                    let (nx, ny) = pos::NAME_INFO;
                    for (i, (dy, name)) in [(20, &l.entry_name), (70, &l.entry_game_name)].into_iter().enumerate() {
                        let line = Line::new("RealName", Some(i), Kt::LargeFixed, l.alphas.real_name);
                        self.kanji(ctx, names, line, (nx, ny + dy), name);
                    }
                }
            }
            3 | 5 | 7 | 9 | 11 => {
                if l.kanji.open {
                    self.draw_kanji_list(ctx, names);
                } else {
                    self.draw_grid(ctx, names, act / 2 - 1);
                }
                if region::japan(l.volume) {
                    let line = Line::new("menu", None, Kt::SmallProportional, l.alphas.menu);
                    self.kanji(ctx, names, line, pos::MODE, &self.texts.modes[l.now_mode as usize]);
                }
                if !l.kanji.open {
                    self.draw_menu(ctx, names);
                }
                self.draw_message(ctx, names);
                self.draw_names(ctx, names);
            }
            _ => {}
        }
    }

    fn info(&self, i: usize) -> Line<'static> {
        Line::new("Info", Some(i), Layout::of(self.logic.volume).text, self.logic.alphas.info)
    }

    /// An information page (`InfoMsg[m_InfoCount]`).
    fn draw_page(&self, ctx: &mut Ctx, names: &Names) {
        let i = self.logic.info_count.max(0) as usize;
        let Some((page, at)) = self.texts.info.get(i).zip(Layout::of(self.logic.volume).pages.get(i)) else { return };
        let (x, y) = pos::INFO;
        for (i, (text, &(dx, dy))) in page.iter().zip(*at).enumerate() {
            self.kanji(ctx, names, self.info(i), (x + dx, y + dy), text);
        }
    }

    /// The question of the names taken, and its answers.
    fn draw_question(&self, ctx: &mut Ctx, names: &Names) {
        let t = &self.texts;
        let (nx, ny) = pos::NAME_INFO;
        let (fx, fy) = pos::F_AFF;
        let kt = Layout::of(self.logic.volume).heads;
        let head = |i| Line::new("NameInfo", Some(i), kt, self.logic.alphas.name_info);
        self.kanji(ctx, names, head(0), (nx, ny), &t.entry_name);
        self.kanji(ctx, names, head(1), (nx, ny + 50), &t.entry_game_name);
        self.kanji(ctx, names, self.info(0), (fx, fy), &t.affirmation[0]);
        self.kanji(ctx, names, self.info(1), (fx, fy + 20), &t.affirmation[1]);
        self.kanji(ctx, names, self.info(2), (fx + 80, fy + 70), &t.yes);
        self.kanji(ctx, names, self.info(3), (fx + 80, fy + 90), &t.no);
    }

    /// A grid's rows, the one under the cursor with its cell in green; on
    /// the way to another grid through the sprites that do not fade.
    fn draw_grid(&mut self, ctx: &mut Ctx, names: &Names, mode: i16) {
        let l = &self.logic;
        let b = l.block(mode);
        let (name, alpha) = if l.reserve == -1 { ("List", l.alphas.list) } else { ("DamyList", 128) };
        let (lx, ly) = pos::LIST;
        let mut cursor = None;
        for i in 0..b.rows {
            let (col, row) = b.place(i as i32);
            let (x, y) = (lx + b.step * col, ly + pos::HI * row);
            let under = i as i32 == l.no;
            if under {
                cursor = Some((x + b.cursor.0 + b.cell * (l.x % 5), y + b.cursor.1));
            }
            let text = if under { l.blockbuf.clone() } else { self.texts.row(mode, i as i32) };
            let line = Line::new(name, Some(i), Kt::LargeFixed, alpha);
            self.kanji(ctx, names, line, (x + b.at.0, y + b.at.1), &text);
        }
        if mode == KANJI_MODE {
            let line = Line {
                ink: 18,
                shadow: false,
                ..Line::new("KanjiInfo", None, Kt::SmallProportional, self.logic.alphas.menu)
            };
            self.kanji(ctx, names, line, pos::KANJI_INFO, &self.texts.warning);
        }
        self.logic.disp_cur = cursor.unwrap_or(self.logic.disp_cur);
    }

    /// The menu row (Default, One Back, Enter), and the cursor on it.
    fn draw_menu(&mut self, ctx: &mut Ctx, names: &Names) {
        let Layout { menu: (x, y), menu_cursor, .. } = Layout::of(self.logic.volume);
        let item = self.logic.cur_act.max(0) as usize;
        let line = Line::new("EnterEnd", None, Kt::SmallProportional, self.logic.alphas.menu);
        self.kanji(ctx, names, line, (*x, *y), self.texts.menu.get(item).map_or(&[], |m| &m[..]));
        if let Some((dx, dy)) = item.checked_sub(1).and_then(|i| menu_cursor.get(i)) {
            self.logic.disp_cur = (x + dx, y + dy);
        }
    }

    /// What is asked, or why it was refused.
    fn draw_message(&self, ctx: &mut Ctx, names: &Names) {
        let (l, t) = (&self.logic, &self.texts);
        let act = l.name_act as usize;
        let refused = &t.str_msg[3];
        let lines: &[&Vec<u8>] = match (l.err, l.cur_act) {
            (1, _) => &[&refused[0]],
            (2, _) => &[&refused[1]],
            (3, _) => &[&refused[2], &refused[3]],
            (_, 1) => &[&t.reset[act]],
            (_, 2) => &[&t.all_reset],
            (_, 3) => &[&t.enter],
            _ => &[&t.str_msg[act][0], &t.str_msg[act][1]],
        };
        let (x, y) = pos::MSG_INFO;
        for (i, text) in lines.iter().enumerate() {
            self.kanji(ctx, names, self.info(i), (x + 7, y + 20 * i as i32), text);
        }
    }

    /// The names so far under their labels, the one being entered with its
    /// blinking place.
    fn draw_names(&self, ctx: &mut Ctx, names: &Names) {
        let l = &self.logic;
        let layout = Layout::of(l.volume);
        let (x, y) = layout.names;
        let line = |i, kt| Line::new("NamePrev", Some(i), kt, l.alphas.name_prev);
        for &Shown { name: i, label: (dx, dy), .. } in layout.shown {
            let label = &self.texts.labels[l.name_act as usize][i];
            self.kanji(ctx, names, line(i, Kt::SmallProportional), (x + dx, y + dy), label);
        }
        for &Shown { name: i, at: (dx, dy), .. } in layout.shown {
            let name = if i == l.name_act as usize { &l.temp_name } else { &l.names[i] };
            self.kanji(ctx, names, line(3 + i, Kt::LargeFixed), (x + dx, y + dy), name);
        }
    }

    /// `DrawWindow` (0x00415ed0): the windows of the screen, the frame round
    /// the name being entered and the face panel, then the two window
    /// sprites sent.
    fn draw_window(&mut self, ctx: &mut Ctx, names: &Names, bars: (i16, i16), count: u32) {
        let view = self.view;
        self.windows.grid(grid::TYPE_1);
        self.waku.grid(grid::TYPE_1);
        let l = &self.logic;
        let layout = Layout::of(l.volume);
        let (s0, s1, f) = layout.frame[l.name_act as usize];
        self.windows.alpha(l.alphas.windows);
        self.waku.alpha(l.alphas.waku);
        let fi = eef::from_int;
        match l.win_act {
            0 => {
                let (ix, iy) = pos::INFO;
                self.windows.at(fi(ix - 49), fi(iy - 14));
                self.windows.square(25, 2, &view);
                self.windows.at(fi(ix + 140), fi(iy + 40));
                self.page_cursor();
            }
            1 => {
                let (lx, ly) = pos::LIST;
                let (mx, my) = pos::MSG_INFO;
                let w = &mut self.windows;
                let ((dx, dy), cells) = layout.names_window;
                w.at(fi(layout.names.0 + dx), fi(layout.names.1 + dy));
                w.square(cells, 4, &view);
                w.at(fi(lx - 14), fi(ly - 14));
                if region::japan(l.volume) {
                    w.tab_square(27, 7, i32::from(l.now_mode), i32::from(MODES), 4, &view);
                    if l.kanji.open {
                        w.at(fi(lx - 14), fi(ly - 14));
                        let over = if l.volume.early() { 0.0 } else { 0.5 };
                        w.scroll_bar(27, [7, l.kanji.top, self.texts.kanji.lines()], over, &view);
                    }
                } else {
                    w.square(27, 7, &view);
                }
                w.at(fi(mx - 14), fi(my - 14));
                w.square(27, 2, &view);
                if region::japan(l.volume) && !l.kanji.open {
                    let (x, y) = pos::MODE;
                    for (button, x) in [(frame::Shoulder::L1, x - 20), (frame::Shoulder::R1, x + 384)] {
                        // Not the game's: it as a rule has it.
                        if let Some(sign) = names.signs.get(button.of_the_pad()) {
                            let on = own::On { layer: LAYER, view: &view, at: [fi(x), fi(y - 7)], half: 16.0 };
                            let looks = (frame::pulse(count), l.alphas.windows.clamp(0, 128) as u8);
                            own::button(ctx, &self.fonts, names, sign, on, looks);
                            continue;
                        }
                        w.at(fi(x), fi(y - 7));
                        w.shoulder_button(button, count, &view);
                    }
                }
                let k = &mut self.waku;
                k.grid(grid::WAKU);
                k.at(fi(s0), fi(s1));
                k.size(16.0, 16.0);
                k.pkt(0, &view);
                k.size(f, 16.0);
                k.pkt(4, &view);
                k.size(16.0, 16.0);
                k.pkt(1, &view);
                k.at(fi(s0), fi(s1 + 16));
                k.size(16.0, 16.0);
                k.pkt(2, &view);
                k.at(fi(eef::to_int(eef::add(fi(s0 + 16), f))), fi(s1 + 16));
                k.size(16.0, 16.0);
                k.pkt(3, &view);
                k.at(fi(s0), fi(s1 + 32));
                k.size(16.0, 16.0);
                k.pkt(6, &view);
                k.size(f, 16.0);
                k.pkt(5, &view);
                k.size(16.0, 16.0);
                k.pkt(7, &view);
                let (fx, fy) = pos::FACE;
                let t = l.trans;
                self.face_panel(ctx, fi(fx), fi(fy), t, bars);
            }
            3 => {
                let (fx, fy) = pos::F_AFF;
                let (nx, ny) = pos::NAME_INFO;
                let w = &mut self.windows;
                w.at(fi(fx - 14), fi(fy - 14));
                w.square(17, 2, &view);
                w.at(fi(nx - 14), fi(ny - 14));
                w.square(17, 5, &view);
                w.at(fi(fx + 55), fi(fy + 60));
                w.square(6, 2, &view);
                let (dy, sn) = if l.dialog == 0 { (92, 0) } else { (72, 1) };
                let t = l.trans;
                self.select_cursor(fi(fx + 55), fi(fy + dy), 6, sn, t, 3);
            }
            // WinAct 2 (the kanji grid's) is not reached.
            _ => {}
        }
        self.waku.send(ctx);
        self.windows.send(ctx);
    }

    /// `m_Windows->DispPageCursol(0)` (0x001baa10) at the sprite's (dx,
    /// dy): cell 24, its width and drop following an alpha that climbs by
    /// 8 and falls by 4.
    fn page_cursor(&mut self) {
        use eef::{add, div, from_int, mul, sub};
        let view = self.view;
        let p = &mut self.page;
        p.a += p.da;
        if p.a <= 0 {
            p.da = if FRAME_RATE == 2 { 16 } else { 8 };
            p.a = 0;
        } else if p.a >= 128 {
            p.da = if FRAME_RATE == 2 { -8 } else { -4 };
            p.a = 128;
        }
        let af = from_int(i32::from(p.a));
        let w = div(mul(20.0, af), 128.0);
        let d = div(mul(6.0, af), 128.0);
        let win = &mut self.windows;
        win.grid(grid::TYPE_1);
        win.alpha(i32::from(p.a));
        win.size(w, 20.0);
        let (x, y) = (win.s.dx, win.s.dy);
        win.at(sub(x, div(w, 2.0)), add(y, d));
        win.pkt(24, &view);
    }

    /// `ccFacePanel::Draw(x, y, alpha)` (main 0x001bba30): the panel
    /// (`DispTarget(8, 1)`), the HP and SP boxes and bars, "---/---" in the
    /// system font (the numbers themselves on the Japanese Vol. 1), the
    /// face; then the panel and the face sent.
    fn face_panel(&mut self, ctx: &mut Ctx, x: f32, y: f32, alpha: i32, (hp, sp): (i16, i16)) {
        use eef::{add, from_int, sub};
        let view = self.view;
        let c7 = kanji::shared().sprite_color_table[7];
        let p = &mut self.face1;
        p.rgb(c7);
        p.alpha(alpha);
        p.at(x, y);
        // DispTarget(8, 1) (0x001ba660).
        p.grid(grid::TARGET);
        p.size(90.0, 44.0);
        p.at(x, add(44.0, y));
        p.pkt(1, &view);
        p.at(x, y);
        p.pkt(0, &view);
        p.grid(grid::TAB);
        p.at(sub(add(90.0, x), 40.0), y);
        let mut rest = 100.0;
        let tab = self.logic.volume.region().pick(sub(eef::mul(8.0, 7.0), 4.0), add(4.0, eef::mul(14.0, 7.0)));
        if !eef::le(tab, 0.0) {
            p.size(tab, 24.0);
            p.pkt(4, &view);
            rest = sub(rest, tab);
        }
        p.size(16.0, 24.0);
        p.pkt(5, &view);
        if !eef::le(rest, 0.0) {
            p.size(rest, 24.0);
            p.pkt(1, &view);
        }
        p.grid(grid::TAB_END);
        p.size(8.0, 24.0);
        p.pkt(0, &view);
        // The HP and SP boxes.
        let f20 = add(74.0, x);
        let f23 = add(24.0, y);
        let f21 = add(6.0, f23);
        let f24 = add(52.0, y);
        let f22 = add(6.0, f24);
        p.grid(grid::BOX);
        p.size(8.0, 25.0);
        p.s.flip_u = true;
        p.at(f20, f21);
        p.pkt(1, &view);
        let f27 = add(10.0, f20);
        p.at(f27, f22);
        p.pkt(1, &view);
        p.s.flip_u = false;
        p.size(80.0, 25.0);
        let f28 = add(8.0, f20);
        p.at(f28, f21);
        p.pkt(0, &view);
        p.size(60.0, 25.0);
        let f27 = add(8.0, f27);
        p.at(f27, f22);
        p.pkt(0, &view);
        p.size(8.0, 25.0);
        p.at(add(80.0, f28), f21);
        p.pkt(1, &view);
        p.at(add(60.0, f27), f22);
        p.pkt(1, &view);
        // "HP", "SP".
        p.grid(grid::CAPTION);
        p.size(84.0, 16.0);
        let f20 = add(6.0, f20);
        p.at(f20, f23);
        p.pkt(0, &view);
        p.at(f20, f24);
        p.pkt(1, &view);
        // The bars: maxHP * 56 / maxHP of them full, the rest empty.
        p.grid(grid::FILL);
        let bar_x = sub(sub(add(84.0, f20), 56.0), 2.0);
        for (v, dy, rgb) in [(hp, f23, [48, 128, 80, 0]), (sp, f24, [48, 80, 128, 0])] {
            let v = i32::from(v);
            let full = div_ee(v.wrapping_mul(BAR_W), v);
            p.size(from_int(full), 8.0);
            p.at(bar_x, add(4.0, dy));
            p.rgb(rgb);
            p.alpha(alpha);
            p.pkt(0, &view);
            if full < BAR_W {
                p.size(from_int(BAR_W - full), 8.0);
                p.rgb(kanji::shared().sprite_color_table[18]);
                p.alpha(alpha);
                p.pkt(0, &view);
            }
        }
        p.rgb(c7);
        // font->SetType(2), in ccSpriteColorTable[22].
        let fnt = &mut self.font;
        fnt.grid(grid::FONT_2);
        fnt.size(10.0, 12.0);
        for (v, dy) in [(hp, 38.0), (sp, 66.0)] {
            fnt.rgb(kanji::shared().sprite_color_table[22]);
            fnt.alpha(alpha);
            if self.logic.volume.revision() == Revision::InfJp {
                // `MakeNum` twice over a "/": two to four digits, further
                // left the more there are.
                let digits = match v {
                    1000.. => 4,
                    100.. => 3,
                    _ => 2,
                };
                fnt.at(sub(add(16.0, f20), eef::mul(10.0, from_int(digits - 2))), add(dy, y));
                let number = format!("{v:>w$}", w = digits as usize).into_bytes();
                for text in [&number[..], b"/", &number] {
                    font_str(fnt, text, &view);
                }
            } else {
                fnt.at(sub(add(16.0, f20), 10.0), add(dy, y));
                font_str(fnt, &self.texts.dashes, &view);
            }
        }
        // The face, 96 x 96.
        let f = &mut self.face0;
        f.rgb(c7);
        f.alpha(alpha);
        f.at(x, y);
        f.s.su = 96;
        f.s.sv = 96;
        f.size(96.0, 96.0);
        f.pkt(0, &view);
        self.face1.send(ctx);
        self.face0.send(ctx);
        // fontSend, from ccSystem::Ctrl, sends the font's packets with the
        // frame's.
        self.font.s.send(&mut ctx.layers);
    }
}

/// A record of the entry's text, packets and sends, in call order, as JSON
/// arrays, for `tools/test_desktop_name_rs.py`.
#[cfg(feature = "trace")]
pub mod trace {
    use crate::trace::Recorder;

    thread_local! {
        static LOG: Recorder<String> = const { Recorder::new() };
    }

    pub fn start() {
        LOG.with(Recorder::start);
    }

    pub fn stop() -> Vec<String> {
        LOG.with(Recorder::stop)
    }

    pub(super) fn push(e: impl FnOnce() -> String) {
        LOG.with(|l| l.record(e));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked() {
        let f = vec![b"mia".to_vec(), b"balmung".to_vec()];
        let a = Letters::of(Volume::Inf);
        assert_eq!(check_name(a, b"   ", 2, &f), Verdict::Empty);
        assert_eq!(check_name(a, b"bal Mung", 2, &f), Verdict::Refused);
        assert_eq!(check_name(a, b"bal Mung", 1, &f), Verdict::Taken);
        assert_eq!(check_name(a, b"Mia", 2, &f), Verdict::Refused);
        assert_eq!(check_name(a, b"Kite", 2, &f), Verdict::Taken);
        let j = Letters::of(Volume::InfJp);
        let f = vec![b"\x83\x7e\x83\x41".to_vec()];
        assert_eq!(check_name(j, b"\x81\x40", 0, &f), Verdict::Empty);
        assert_eq!(check_name(j, b"\x83\x7e\x81\x40\x83\x41", 2, &f), Verdict::Refused);
        assert_eq!(check_name(j, b"\x83\x7e\x83\x41", 1, &f), Verdict::Taken);
    }
}
