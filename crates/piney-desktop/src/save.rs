//! The seam to the event engine: the game's own `ccSaveData` record
//! ([`piney_data::save::SaveData`], shared with the event scripts) and the two
//! members of `ccEvent` the desktop touches (`operate`, `operateSet`). The
//! scripts deliver mail and unlock wallpapers and music; the desktop marks
//! mail seen, read and replied. It reads and writes `plName`, `plRealName`,
//! `dtWallpaper`, `dtBgm`, the unlock bits, `mailList` ([`MailState`]),
//! `mailOrderList`, `webnewsList`, `assignPADok` / `assignPADcancel` and
//! `parodyFlag` (their offsets are in docs/formats/save.md).

pub use piney_data::save::{InitText, MAIL_SLOTS, MAX_WAVE_NUM, ORIGINAL_WALL_1, SaveData, offset};
/// `assignPADaction` (+0x8404): the first of the eleven button assignments.
pub const ASSIGN_PAD: usize = 0x8404;

/// `mailList[n]`: one mail's state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MailState {
    /// 0: not delivered, or removed (event opcode 110).
    #[default]
    None,
    /// 1: delivered, not yet seen by the desktop (`ccSaveData::NewMail`).
    New,
    /// 2: seen in the list, unread (`ccSaveData::CheckMail` turns 1 to 2).
    Unread,
    /// 4: read (closing a mail; or `ccSaveData::ReadNewMail`).
    Read,
    /// 5: replied with its first reply (`oneRes`).
    RepliedOne,
    /// 6: replied with its second reply (`twoRes`).
    RepliedTwo,
    /// Any other byte (nothing writes 3).
    Other(u8),
}

impl MailState {
    pub fn from_byte(b: u8) -> MailState {
        match b {
            0 => MailState::None,
            1 => MailState::New,
            2 => MailState::Unread,
            4 => MailState::Read,
            5 => MailState::RepliedOne,
            6 => MailState::RepliedTwo,
            x => MailState::Other(x),
        }
    }

    pub fn byte(self) -> u8 {
        match self {
            MailState::None => 0,
            MailState::New => 1,
            MailState::Unread => 2,
            MailState::Read => 4,
            MailState::RepliedOne => 5,
            MailState::RepliedTwo => 6,
            MailState::Other(x) => x,
        }
    }
}

/// What the desktop reads and writes of the game's state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveState {
    /// `ccSaveData`, shared with the event engine.
    pub save: SaveData,
    /// `ccEvent.operate` (+0x770): a bit per operation the events have
    /// locked; the desktop asks about icon `n` and `n + 19`.
    pub operate: u64,
    /// `ccEvent.operateSet` (+0x778): the first operation the player tried
    /// since the events last cleared it, -1 for none; events wait on it.
    pub operate_set: i16,
    /// Main's image and bss: power-on to power-off ([`MainMemory`]).
    pub main: MainMemory,
    /// GCMN.PRG's data: from one load of the overlay to the next
    /// ([`GcmnData`]).
    pub gcmn: GcmnData,
}

/// What the game keeps in main's own image and bss (its generators and
/// the draws' function statics): set once at power-on (`_start` zeroes bss,
/// INF main 0x00100008; the image holds the start values) and never reset.
/// Nothing loads main again (`LoadExecPS2` and `ExecPS2` have no callers),
/// and `ccThMother`'s soft reset (INF main 0x00167b18) re-Inits only the
/// heap's `game`, `saveData` and `eventMng`, so a soft reset keeps it all.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainMemory {
    /// newlib's `rand()` state (`*_impure_ptr + 168`): one generator for
    /// the whole game, from 1 at power-on; only the staff roll reseeds it
    /// (`ccThStaffRollCtrl`, desktop.prg 0x0041270c). Each mode draws from
    /// it and hands it on.
    pub rand: piney_data::rand::Rand,
    /// `lastRnd` (INF main 0x00378aec, MUT 0x0038ba6c, OUT 0x00386e34, QUA
    /// 0x00279734), `ccRandS`'s state and the only writer of it: 0 at
    /// power-on. Each scene's `ccInitRand` moves it on by the frames since
    /// power-on, and a field's foods, fountains and gold goblins draw from it.
    pub rand_s: u16,
    /// `ccRand`'s state (`mt`, INF main 0x003ff400; `mti`, 0x00377fd0) as
    /// the last scene left it: each set-up's `ccInitRand` makes it anew, and
    /// the desktop's staff roll draws on from it.
    pub cc: piney_data::rand::Genrand,
    /// `fieldrand`'s `seed` and `randcnt`: one stream for the whole game.
    /// `WORLD_MAN::Init` and `SimGenerateCode` seed it, `GO` seeds it for a
    /// generated field or a new dungeon, and the towns', fields', dungeons'
    /// and story maps' draws move it on; each mode hands it on.
    pub field_rand: piney_data::dungeon::Rng,
    /// The draws' scroll statics in the executable's own small data (the
    /// Root Towns' `DrawBG` and `Draw`, `EVENTAREAB0::DrawBG` and
    /// `EVENTAREAB8::DrawBG`, `DUNGEON`'s and `WORLD`'s, and the minimaps'
    /// pulses): 0 at power-on and never set again ([`SCROLL_STATICS`]).
    pub scroll_statics: [u32; SCROLL_STATICS],
    /// `WORLD`'s ambient drawing's function statics (rain, thunder, steam,
    /// the balloon's cloth) as the last field left them, the executable's
    /// start values ([`FIELD_AMBIENT_POWER_ON`]) before any field has
    /// drawn. piney-world's `field::ambient::statics` lays them out.
    pub field_ambient: [u32; FIELD_AMBIENT],
}

impl MainMemory {
    /// As power-on leaves it.
    pub fn power_on() -> MainMemory {
        MainMemory {
            rand: piney_data::rand::Rand(1),
            rand_s: 0,
            cc: Default::default(),
            field_rand: piney_data::dungeon::Rng::POWER_ON,
            scroll_statics: [0; SCROLL_STATICS],
            field_ambient: FIELD_AMBIENT_POWER_ON,
        }
    }
}

/// What GCMN.PRG's own data holds of the game's state, which lives from
/// one load of the overlay to the next: `ccSetupNewGame` at log in and the
/// scripts' `overlay 3` load it (worklog 592); a soft reset loads DEMO.PRG
/// over the window and nothing reads these until the next log in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GcmnData {
    /// The `EA_moveTex` rows' scroll (u, v) as the story maps'
    /// `MoveTexture` left them ([`MOVE_TEX_ROWS`]).
    pub move_tex: [[u32; 2]; MOVE_TEX_ROWS],
    /// `RT01ICONPOS` - `RT05ICONPOS`: each town class's signs as its
    /// `DrawMap` left them, None while the file's own rows hold
    /// ([`TownSigns`]).
    pub town_signs: TownSigns,
}

impl GcmnData {
    /// As the file holds it: the scrolls at 0, every town's signs its own.
    pub const FILE: GcmnData = GcmnData { move_tex: [[0; 2]; MOVE_TEX_ROWS], town_signs: [None; SIGN_TABLES] };
}

/// One town's signs (`ICONPOS[6]`, 216 bytes).
pub type Signs = [piney_data::tables::types::Iconpos; 6];

/// gcmn.prg's sign tables, `RT01ICONPOS` (INF gcmn 0x005d4ad0) to
/// `RT05ICONPOS` (0x005d57c0), by class; piney-world's `SignTable` names
/// them.
pub type TownSigns = [Option<Signs>; SIGN_TABLES];

/// The five Root Town classes' sign tables, on every volume (Quarantine's
/// sixth town's `DrawMap` returns at once and has none).
pub const SIGN_TABLES: usize = 5;

/// The scroll statics the port keeps (piney-world's `town::statics` names
/// them).
pub const SCROLL_STATICS: usize = 35;

/// The words of a field's ambient statics ([`MainMemory::field_ambient`]).
pub const FIELD_AMBIENT: usize = 17;

/// The ambient statics as the executable starts them, which live as long as
/// the game does (the first `DrawRain` of the whole game seeds its
/// thunder's count): `DrawRain`'s `tcnt` (unset), `tcnt2` 750, `secnt`,
/// `seflag`; `DrawSteam`'s `life`, `sleep`, `step` 0.5, `num`, `pos`;
/// TOBJ's cloth scrolls and what they last showed.
pub const FIELD_AMBIENT_POWER_ON: [u32; FIELD_AMBIENT] =
    [0, 0, 750, 0, 0, 0, 0, 0x3f00_0000, 0, 0, 0, 0, 0, 0, 0, 0, 0];

/// The `EA_moveTex` rows gcmn holds: `EA_moveTex02`'s two, `04`, `05`,
/// `06`, and `07`'s two (piney-world's `evarea::scroll` names them).
pub const MOVE_TEX_ROWS: usize = 7;

impl SaveState {
    /// What memory holds across `ccThMother`'s soft reset, which boots
    /// nothing again: main's memory whole, and gcmn's data (nothing reads
    /// it before the next log in loads GCMN.PRG).
    pub fn carry_memory(&mut self, from: &SaveState) {
        self.main = from.main.clone();
        self.gcmn = from.gcmn;
    }

    /// GCMN.PRG loaded again (`ccSetupNewGame` at log in, or an event's
    /// `overlay 3`): gcmn's data as the file holds it.
    pub fn load_gcmn(&mut self) {
        self.gcmn = GcmnData::FILE;
    }

    pub fn new(save: SaveData) -> Self {
        SaveState { save, operate: 0, operate_set: -1, main: MainMemory::power_on(), gcmn: GcmnData::FILE }
    }

    /// The save the port starts from when it does not boot through the
    /// title: [`SaveData::boot`] (`ccThMother`'s `ccSaveData`: zeroed,
    /// `Init(0)`, `Init(1)`), with the player named Kite, as `NewGame` names
    /// him from `charTbl`. Init's one piece of text, the time idols'
    /// default ranks, needs the executable; this leaves those strings
    /// empty. [`SaveState::fresh_with`] has them.
    pub fn fresh() -> Self {
        Self::fresh_with(&InitText::default())
    }

    /// [`SaveState::fresh`] with Init's text ([`InitText::from_disc`]).
    pub fn fresh_with(text: &InitText) -> Self {
        let mut s = SaveData::boot(text);
        s.bytes_mut()[offset::PL_NAME..offset::PL_NAME + 4].copy_from_slice(b"Kite");
        SaveState::new(s)
    }

    pub fn dt_wallpaper(&self) -> usize {
        (self.save.u8(offset::DT_WALLPAPER) as i8).max(0) as usize
    }

    pub fn dt_bgm(&self) -> usize {
        (self.save.u8(offset::DT_BGM) as i8).max(0) as usize
    }

    /// `dtWallpaper = (char)No` (`Acces_control::ChangeWall`).
    pub fn set_dt_wallpaper(&mut self, no: i8) {
        self.save.set_u8(offset::DT_WALLPAPER, no as u8);
    }

    /// `dtBgm = n` (`Audio_control::ChangeWeve`).
    pub fn set_dt_bgm(&mut self, n: i8) {
        self.save.set_u8(offset::DT_BGM, n as u8);
    }

    /// Bit `k` of `dtWallpaperList`: `WallTbl[k]` unlocked.
    pub fn wallpaper_unlocked(&self, k: usize) -> bool {
        k < 96 && self.save.dt_wallpaper_list(k >> 5) as u32 & (1 << (k & 31)) != 0
    }

    /// Bit `i` of `dtBgmList`: `Wave[i]` unlocked.
    pub fn bgm_unlocked(&self, i: usize) -> bool {
        i < 96 && self.save.dt_bgm_list(i >> 5) as u32 & (1 << (i & 31)) != 0
    }

    /// Bit `i` of `dtStrList`: `Stream[i]` (a movie) unlocked.
    pub fn movie_unlocked(&self, i: usize) -> bool {
        i < 160 && self.save.dt_str_list(i >> 5) as u32 & (1 << (i & 31)) != 0
    }

    pub fn ok(&self) -> u32 {
        u32::from(self.save.assign_pad_ok())
    }

    pub fn cancel(&self) -> u32 {
        u32::from(self.save.assign_pad_cancel())
    }

    pub fn parody(&self) -> bool {
        self.save.parody()
    }

    /// `#0` and `#1`.
    pub fn names(&self) -> crate::kanji::Names {
        crate::kanji::Names { name: self.save.name().to_vec(), real: self.save.real_name().to_vec() }
    }

    pub fn mail(&self, n: usize) -> MailState {
        if n < MAIL_SLOTS { MailState::from_byte(self.save.mail(n)) } else { MailState::None }
    }

    pub fn set_mail(&mut self, n: usize, s: MailState) {
        if n < MAIL_SLOTS {
            self.save.set_mail(n, s.byte());
        }
    }

    /// `ccEvent::CheckOperate(n, 0)` (0x001b32f0): whether operation `n` is
    /// allowed; records `n` in `operateSet` when that is negative.
    pub fn check_operate(&mut self, n: i32) -> bool {
        if n < 0 {
            return true;
        }
        if self.operate_set < 0 {
            self.operate_set = n as i16;
        }
        !(self.operate != 0 && n < 64 && self.operate & (1u64 << n) != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The soft reset keeps main's memory and gcmn's data whole (the
    /// generators `lastRnd` and `ccRand` too) and nothing of the save or
    /// eventMng.
    #[test]
    fn a_soft_reset_carries_memory() {
        let mut old = SaveState::fresh();
        old.main.rand = piney_data::rand::Rand(77);
        old.main.rand_s = 0x1234;
        old.main.cc.mti = 3;
        old.main.cc.mt[0] = 0xdead;
        old.main.field_rand = piney_data::dungeon::Rng { seed: 5, count: 9 };
        old.main.field_ambient[2] = 12;
        old.gcmn.move_tex[3] = [1, 2];
        old.main.scroll_statics[6] = 0x3f00_0000;
        old.gcmn.town_signs[1] = Some([sign(40); 6]);
        old.save.set_u8(0, 0x5a);
        old.operate = 5;
        let mut new = SaveState::fresh();
        new.carry_memory(&old);
        assert_eq!((&new.main, new.gcmn), (&old.main, old.gcmn));
        assert_eq!((&new.save, new.operate), (&SaveState::fresh().save, 0));
    }

    fn sign(alpha: i32) -> piney_data::tables::types::Iconpos {
        piney_data::tables::types::Iconpos {
            x: 65,
            y: 58,
            u: 231,
            v: 120,
            tmpx: 380,
            tmpy: 60,
            tmpx2: 395,
            tmpy2: 74,
            alpha,
        }
    }

    /// GCMN.PRG's load brings back its own data: the scrolls and the
    /// signs, and only those.
    #[test]
    fn loading_gcmn_brings_back_its_data() {
        let mut s = SaveState::fresh();
        s.gcmn.move_tex[0] = [3, 4];
        s.gcmn.town_signs[4] = Some([sign(12); 6]);
        s.main.scroll_statics[2] = 9;
        s.load_gcmn();
        assert_eq!(s.gcmn, GcmnData::FILE);
        assert_eq!(s.main.scroll_statics[2], 9);
    }

    #[test]
    fn fresh_game() {
        let s = SaveState::fresh();
        assert_eq!((s.dt_wallpaper(), s.dt_bgm()), (49, 50));
        assert_eq!((s.ok(), s.cancel()), (0x40, 0x20));
        assert_eq!(s.save.mail_order(0), -1);
        assert_eq!(s.mail(4), MailState::None);
    }

    #[test]
    fn operate_records_first_try() {
        let mut s = SaveState::fresh();
        s.operate = 1 << 1;
        assert!(!s.check_operate(1));
        assert!(s.check_operate(2));
        assert_eq!(s.operate_set, 1);
        assert!(s.check_operate(-1));
    }
}
