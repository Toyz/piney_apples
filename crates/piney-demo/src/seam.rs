//! What the title shares with the rest of the game: the memory card
//! (`piney_desktop::card::MemoryCard`, the desktop's seam; [`MemCard`] is an
//! in-memory one) and the system menu (`ccThDtMenu`) the Option item opens
//! ([`TitleMenu`], the desktop's `ccDtMenu` in the title's mode; a
//! stand-in, [`StubMenu`], closes on cancel).

use piney_data::archive::Archive;
use piney_desktop::SaveState;
use piney_desktop::anm::Ctx;
use piney_desktop::card::{MemoryCard, PortState};
use piney_desktop::dtmenu::{DtMenu, MenuCtx};
use piney_desktop::kanji::{Fonts, Names};
use piney_desktop::message::WindowTexture;
use piney_input::Pad;

use crate::Request;

/// The card the title and the tests keep in memory, now the desktop's.
pub use piney_desktop::card::MemCard;

/// `ccDtMenu::CheckMenuType` (0x0016a8e0) while no menu is up.
pub const MENU_NONE: i32 = -1;
/// The menu `PlayOption` opens (`openReqNum = 1`): the title's OPTION list.
pub const MENU_SETTINGS: i32 = 1;
/// `CheckMenuType` while `menu != menuNext` (changing).
pub const MENU_CHANGING: i32 = 12;

/// What the system menu gets each frame.
pub struct MenuFrame<'a> {
    pub pad: &'a Pad,
    /// The save: the options the menu sets (`vibration`, `voice`,
    /// `strWinMode`, the screen offset, the volumes, `camType`).
    pub state: &'a mut SaveState,
    /// What it asks of the game: sounds as [`Request::Se`], the rest as
    /// [`Request::Menu`].
    pub req: &'a mut Vec<Request>,
    pub names: Names,
}

/// The system menu task `ccThDtMenu` (`ccDtMenu`, dtMenu 0x003789d0), which
/// `ccSetupDemo` starts after `ccThDemo` (both priority 33, so it runs
/// after the title each frame) and which opens the options for Option.
pub trait SystemMenu {
    /// `dtMenu->openReqNum = n`.
    fn request(&mut self, n: i16);
    /// `dtMenu->dispFlag`: `ccThDemo` sets it 0 while the logos play and 1
    /// from the title on; the task draws (`Disp`, which also steps the
    /// window's alpha) only while it is set.
    fn set_display(&mut self, on: bool);
    /// `ccDtMenu::CheckMenuType()`.
    fn menu_type(&self) -> i32;
    /// One frame of `ccThDtMenu`, after the title's.
    fn frame(&mut self, x: &mut MenuFrame);
    /// `ccDtMenu::Disp` onto the title's frame, when `dispFlag` is set.
    fn disp(&mut self, _ctx: &mut Ctx, _fonts: &Fonts, _names: &Names) {}
}

/// The title's system menu, one of the [`SystemMenu`]s: the real one or a
/// test's stand-in. Owned plain data, used as the menu it holds.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum Menu {
    Title(Box<TitleMenu>),
    Stub(StubMenu),
}

impl std::ops::Deref for Menu {
    type Target = dyn SystemMenu;
    fn deref(&self) -> &(dyn SystemMenu + 'static) {
        match self {
            Menu::Title(m) => &**m,
            Menu::Stub(m) => m,
        }
    }
}

impl std::ops::DerefMut for Menu {
    fn deref_mut(&mut self) -> &mut (dyn SystemMenu + 'static) {
        match self {
            Menu::Title(m) => &mut **m,
            Menu::Stub(m) => m,
        }
    }
}

/// `ccDtMenu.openReqNum` with nothing asked for.
pub const NO_REQUEST: i16 = -1;

/// The system menu as the title runs it: `piney_desktop::dtmenu`'s
/// `ccDtMenu` with `ccGame.status` 1 (`ccSetupDemo`) and `enableReset` 0,
/// so START opens nothing and the options (list 1: Controller, Vibrate,
/// Adjust Screen, Sound, Voiceover, Movie Text) open over the running
/// title, with the title's sounds and without the desktop's dim.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct TitleMenu {
    pub menu: DtMenu,
    /// `dispFlag`.
    pub display: bool,
}

impl TitleMenu {
    /// `ccThDtMenu`'s `new ccDtMenu`, with the menu window's texture and
    /// the Controller's picture (`XCONTROL.CCS`) from `DATA.BIN`.
    pub fn new(volume: piney_data::volume::Volume, archive: &Archive) -> Self {
        let window = WindowTexture::read(archive);
        let control = WindowTexture::read_named(
            archive,
            piney_desktop::dtmenu::CONTROL_FILE,
            piney_desktop::dtmenu::CONTROL_TEX,
            None,
        );
        let mut menu = DtMenu::new(volume, window, control);
        menu.title = true;
        TitleMenu { menu, display: true }
    }
}

impl SystemMenu for TitleMenu {
    fn request(&mut self, n: i16) {
        self.menu.open_req = n;
    }

    fn set_display(&mut self, on: bool) {
        self.display = on;
    }

    fn menu_type(&self) -> i32 {
        self.menu.check_menu_type()
    }

    fn frame(&mut self, x: &mut MenuFrame) {
        let mut req = Vec::new();
        let mut m = MenuCtx {
            save: &mut *x.state,
            req: &mut req,
            pad: x.pad,
            enable_reset: false,
            names: x.names.clone(),
            save_sys: None,
        };
        self.menu.frame(&mut m);
        for r in req {
            x.req.push(match r {
                piney_desktop::Request::Se(se) => Request::Se(se.0),
                other => Request::Menu(other),
            });
        }
    }

    fn disp(&mut self, ctx: &mut Ctx, fonts: &Fonts, names: &Names) {
        if self.display {
            self.menu.disp(ctx, fonts, names, crate::FRAME_RATE);
        }
    }
}

/// A stand-in menu for tests without the disc: a request opens it the same
/// frame, the cancel button closes it the frame it is pushed. Nothing is
/// drawn.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct StubMenu {
    pub menu: i32,
    /// `openReqNum`.
    pub request: i16,
    pub display: bool,
}

impl Default for StubMenu {
    fn default() -> Self {
        StubMenu { menu: MENU_NONE, request: NO_REQUEST, display: false }
    }
}

impl SystemMenu for StubMenu {
    fn request(&mut self, n: i16) {
        self.request = n;
    }

    fn set_display(&mut self, on: bool) {
        self.display = on;
    }

    fn menu_type(&self) -> i32 {
        self.menu
    }

    fn frame(&mut self, x: &mut MenuFrame) {
        if self.request != NO_REQUEST {
            self.menu = i32::from(self.request);
            self.request = NO_REQUEST;
        } else if self.menu != MENU_NONE && x.pad.push.bits() & x.state.cancel() != 0 {
            self.menu = MENU_NONE;
        }
    }
}
