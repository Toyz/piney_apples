//! Not the game's: the quit prompt. Escape or the window's close button
//! opens the desktop menu's own confirmation window (`ccDtMenu`'s Reset,
//! menu 6, with the port's lines, [`piney_desktop::event::dtmenu::QUIT_INFO`]) over
//! the game, which stands still under it, picture and sound: its last
//! picture, put aside by the renderer, is shown each frame (drawing the game
//! again would feed the window back through `TexRef::PreviousFrame`), and
//! its sound is held on the sample it reached ([`crate::sound::Hold`]),
//! the window's own sounds played apart. OK closes the port; Cancel or
//! Escape goes back, a second close quits. Enter counts as OK.

use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::save::{SaveData, offset};
use piney_data::volume::Volume;
use piney_desktop::SaveState;
use piney_desktop::draw::anm::Ctx;
use piney_desktop::draw::kanji::{Fonts, Names};
use piney_desktop::draw::view::View;
use piney_desktop::event::dtmenu::{DtMenu, MenuCtx, Pictures};
use piney_input::{Buttons, Pad, Raw};
use piney_render::{
    AlphaTest, Cmd, Depth, DrawState, Filter, Frame, Prim, PrimKind, Renderer, Rgba, SCREEN_WIDTH, Scissor, TexFunc,
    TexRef, TexState, Vertex, Wrap,
};

use crate::sound::Audio;

#[derive(Clone)]
pub struct QuitPrompt {
    menu: DtMenu,
    save: SaveState,
    fonts: Fonts,
    pad: Pad,
    /// The game's picture as the prompt found it, as a frame that draws it
    /// under the window.
    held: Option<Frame>,
    /// The game's sound held while the prompt is open; dropped with it.
    sound: Option<crate::sound::Hold>,
}

/// What a frame of the prompt came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Open,
    Quit,
    Back,
}

impl QuitPrompt {
    /// The window opening over the game. `save`: the game's, for its OK and
    /// Cancel buttons (a new game's when there is none yet).
    pub fn open(volume: Volume, archive: &Arc<Archive>, fonts: Fonts, save: Option<SaveData>) -> Self {
        let save = save.unwrap_or_else(|| default_save(volume));
        let mut menu = DtMenu::new(volume, Pictures::read(archive));
        menu.open_quit();
        QuitPrompt { menu, save: SaveState::new(save), fonts, pad: Pad::default(), held: None, sound: None }
    }

    /// Whether the game's picture has been kept yet.
    pub fn holding(&self) -> bool {
        self.held.is_some()
    }

    /// Keeps the game's last finished picture to draw under the window:
    /// `renderer` puts it aside (without one: black), and one sprite over the
    /// screen draws it, texel on pixel. The game's sound, when there is any,
    /// is held from here until the prompt goes.
    pub fn hold(&mut self, renderer: Option<&mut (dyn Renderer + 'static)>, audio: Option<&Audio>) {
        self.sound = audio.map(Audio::hold);
        let mut f = Frame::new();
        f.clear = Rgba::BLACK;
        if let Some(renderer) = renderer {
            renderer.keep();
            let (w, h) = renderer.target_size();
            // As wide as the game's was.
            f.width = (w * u32::from(f.height) / h.max(1)) as u16;
            let state = DrawState {
                blend: None,
                alpha_test: AlphaTest::Off,
                depth: Depth::NONE,
                texture: Some(TexState {
                    tex: TexRef::Kept,
                    func: TexFunc::Decal,
                    use_alpha: false,
                    filter: Filter::Nearest,
                    wrap: Wrap::Clamp,
                }),
                scissor: Scissor { x1: f.width - 1, ..Scissor::FULL },
                fog: None,
            };
            // The GS reads a pixel's corner: half a pixel on is its middle.
            let (right, bottom) = (f32::from(f.width), f32::from(f.height));
            let half = 0.5 * bottom / h.max(1) as f32;
            let at = |x: f32, y: f32| Vertex { x, y, z: 0, u: x + half, v: y + half, rgba: Rgba::NEUTRAL };
            let verts = vec![at(0.0, 0.0), at(right, bottom)];
            f.cmds.push(Cmd::Prim(Prim { kind: PrimKind::Sprite, gouraud: false, state, verts }));
        }
        self.held = Some(f);
    }

    /// The held picture alone, drawn once as the prompt closes: the GS's
    /// previous picture is then the game's again, not the window's, for
    /// the game's first frame back to sample.
    pub fn backdrop(&self) -> Frame {
        self.held.clone().unwrap_or_default()
    }

    /// A frame of `ccThDtMenu` on `raw` (Enter as OK). The sounds the
    /// window asks for play on the port's own voices, not the game's.
    pub fn frame(&mut self, raw: &Raw) -> Answer {
        let mut raw = *raw;
        if raw.buttons.contains(Buttons::START) {
            raw.buttons = (raw.buttons & !Buttons::START) | Buttons(self.save.ok());
        }
        self.pad.read(&raw);
        let mut req = Vec::new();
        let mut x = MenuCtx {
            save: &mut self.save,
            req: &mut req,
            pad: &self.pad,
            enable_reset: false,
            names: Names::default(),
            save_sys: None,
        };
        self.menu.frame(&mut x);
        if let Some(hold) = &self.sound {
            for r in req {
                if let piney_desktop::Request::Se(piney_desktop::Se(n)) = r {
                    hold.se_on(n as usize);
                }
            }
        }
        if self.menu.quit_ok {
            Answer::Quit
        } else if self.menu.closed() {
            Answer::Back
        } else {
            Answer::Open
        }
    }

    /// The picture: the game's kept one with the window drawn over it.
    pub fn picture(&mut self, frame_rate: u32) -> Frame {
        let mut frame = self.held.clone().unwrap_or_default();
        let mut ctx = Ctx::new(View::default());
        self.menu.disp(&mut ctx, &self.fonts, &Names::default(), frame_rate);
        let mut m = ctx.finish();
        m.widen((frame.width - SCREEN_WIDTH) / 2);
        frame.uploads = m.uploads;
        frame.cmds.extend(m.cmds);
        frame
    }
}

/// A save with `ccSaveData::Init`'s buttons (OK Cross and Cancel Circle,
/// the other way round in Japan), for a prompt before any game.
fn default_save(volume: Volume) -> SaveData {
    let (ok, cancel) = volume.region().pick((Buttons::CROSS, Buttons::CIRCLE), (Buttons::CIRCLE, Buttons::CROSS));
    let mut s = SaveData::new();
    s.set_i16(offset::ASSIGN_PAD_OK, ok.bits() as i16);
    s.set_i16(offset::ASSIGN_PAD_CANCEL, cancel.bits() as i16);
    s
}
