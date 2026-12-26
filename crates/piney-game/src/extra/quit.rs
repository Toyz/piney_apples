//! Not the game's: the quit prompt. Escape or the window's close button
//! opens the desktop menu's own confirmation window (`ccDtMenu`'s Reset,
//! menu 6, with the port's lines, [`piney_desktop::event::dtmenu::QUIT_INFO`]) over
//! the game, which stands still under it, picture and sound: its last
//! picture, read back from the GS once, is shown each frame (drawing the
//! game again would feed the window back through `TexRef::PreviousFrame`),
//! and its sound is held on the sample it reached ([`crate::sound::Hold`]),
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
    AlphaTest, Cmd, Depth, DrawState, Filter, Frame, Prim, PrimKind, Rgba, SCREEN_WIDTH, Scissor, TexFunc, TexRef,
    TexState, Upload, UploadFormat, Vertex, Wrap,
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

    /// Keeps the game's last finished picture (`width` x `height` RGBA, as
    /// the GS reads it back; None: black) to draw under the window: one
    /// upload, 0, and one sprite over the screen, as the movie player
    /// draws a picture. The window's uploads are numbered after it. The
    /// game's sound, when there is any, is held from here until the prompt
    /// goes.
    pub fn hold(&mut self, picture: Option<(u16, u16, Vec<u8>)>, audio: Option<&Audio>) {
        self.sound = audio.map(Audio::hold);
        let mut f = Frame::new();
        f.clear = Rgba::BLACK;
        if let Some((w, h, mut rgba)) = picture {
            // As wide as the game's was.
            f.width = (u32::from(w) * u32::from(f.height) / u32::from(h.max(1))) as u16;
            // PSMCT32's alpha is in GS units; DECAL without TCC ignores it.
            for px in rgba.as_chunks_mut::<4>().0 {
                px[3] = 0x80;
            }
            f.uploads.push(Upload {
                id: 0,
                width: w,
                height: h,
                format: UploadFormat::Psmct32,
                pixels: rgba,
                clut: None,
            });
            let state = DrawState {
                blend: None,
                alpha_test: AlphaTest::Off,
                depth: Depth::NONE,
                texture: Some(TexState {
                    tex: TexRef::Upload(0),
                    func: TexFunc::Decal,
                    use_alpha: false,
                    filter: Filter::Linear,
                    wrap: Wrap::Clamp,
                }),
                scissor: Scissor { x1: f.width - 1, ..Scissor::FULL },
                fog: None,
            };
            let v = |x: f32, y: f32, u: f32, v: f32| Vertex { x, y, z: 0, u, v, rgba: Rgba::NEUTRAL };
            f.cmds.push(Cmd::Prim(Prim {
                kind: PrimKind::Sprite,
                gouraud: false,
                state,
                verts: vec![
                    v(0.0, 0.0, 0.5, 0.5),
                    v(f32::from(f.width), f32::from(f.height), f32::from(w) + 0.5, f32::from(h) + 0.5),
                ],
            }));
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

    /// The picture: the game's kept one with the window drawn over it (its
    /// texts' uploads after the picture's, `Ctx::disp` numbering them by
    /// count).
    pub fn picture(&mut self, frame_rate: u32) -> Frame {
        let mut frame = self.held.clone().unwrap_or_default();
        let mut ctx = Ctx::new(View::default());
        ctx.uploads = std::mem::take(&mut frame.uploads);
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
