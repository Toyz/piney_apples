//! `ccEventStream(num, 1)` (0x001b5670): the event instruction `stream`, the
//! stream as the scripts play it - the call [`Stream`] models, the subtitles
//! under it ([`Subtitles`]), the words the scenes' effect tasks put up
//! ([`crate::opening`]) and the background colour 0 for the call. A host
//! builds an `EventStream`, then each game frame calls `step(&pad)` and
//! `take_requests()` until `done()`: the PCM, [`Request::Music`] before the
//! first frame and after the last ([`EventStream::music_bits`]) and
//! [`Request::StreamBgm`] at the notes.

use std::sync::Arc;

use piney_data::Result;
use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::save::SaveData;
use piney_data::volume::Volume;
use piney_desktop::assets::read_fonts;
use piney_desktop::draw::anm::Ctx;
use piney_desktop::draw::kanji::{Fonts, Names};
use piney_desktop::draw::view::View;
use piney_desktop::event::message::MsgDraw;
use piney_input::Pad;
use piney_render::Frame;

use crate::effect::{Rand, task_name};
use crate::opening;
use crate::subtitle::{Look, Subtitles};
use crate::{Options, Request, Stream};

/// Stream `num`'s subtitles with the volume's fonts, None when it has none.
fn drawn_subtitles(volume: Volume, data: &Archive, num: usize, save: &SaveData) -> Result<Option<Subtitles>> {
    let Some(s) = Subtitles::read(volume, num, save)? else { return Ok(None) };
    Ok(Some(s.with_look(Look::read(volume, data)?)))
}

/// The fonts for the words `stream`'s effect tasks put up, None when none of
/// its scenes has any.
fn fonts_for(volume: Volume, data: &Archive, stream: &Stream) -> Result<Option<Fonts>> {
    let texts = piney_data::tables::stream::of(volume).task_texts;
    let speaks = |name: &str| name == opening::STR0710 || texts.iter().any(|t| t.scene == name);
    let any = stream.scenes().iter().any(|e| speaks(&task_name(&e.name)));
    any.then(|| read_fonts(volume, data)).transpose()
}

/// The event instruction's stream, with its subtitles.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct EventStream {
    stream: Stream,
    subtitles: Option<Subtitles>,
    /// The window's `Disp` calls on the last step.
    draws: Vec<MsgDraw>,
    /// The call's pass runs before the scene's task ([`EventStream::under_menu`]).
    before_scene: bool,
    /// What the scenes' own words draw with ([`fonts_for`]).
    text_fonts: Option<Fonts>,
}

impl EventStream {
    /// Stream `num` as `ccEventStream(num, 1)` plays it for `save` (the
    /// voice language and cancel button in `opts`, the Movie Text option,
    /// Parody Mode and the player's names from the save). `data` is
    /// `DATA.BIN` (the fonts and the window's texture).
    pub fn new(
        iso: &mut Iso,
        data: &Archive,
        num: usize,
        save: &SaveData,
        opts: Options,
        rand: &mut Rand,
    ) -> Result<EventStream> {
        let stream = Stream::with_options(iso, num, opts, rand)?;
        EventStream::over(iso, data, stream, save)
    }

    /// [`EventStream::new`] on a stream the caller made (one over the
    /// place's resident files, [`Stream::with_resident`]).
    pub fn over(iso: &mut Iso, data: &Archive, stream: Stream, save: &SaveData) -> Result<EventStream> {
        let volume = iso.volume()?;
        let subtitles = drawn_subtitles(volume, data, stream.def().num, save)?;
        Ok(EventStream { subtitles, ..EventStream::without_window(volume, data, stream)? })
    }

    /// `ccThExecuteStream`'s call, which has no window: only the words the
    /// scenes put up themselves.
    pub fn without_window(volume: Volume, data: &Archive, stream: Stream) -> Result<EventStream> {
        let text_fonts = fonts_for(volume, data, &stream)?;
        Ok(EventStream { text_fonts, ..EventStream::with_subtitles(stream, None) })
    }

    /// This stream as `StreamMenu` (menu 74) plays it from America's
    /// Mutation on: with `evStrMsgTbl`'s lines (Quarantine's 85, 88 and 94
    /// have some), each a frame after its note, the menu's task (34)
    /// running before the stream's (65).
    pub fn under_menu(mut self, volume: Volume, data: &Archive, save: &SaveData) -> Result<EventStream> {
        self.subtitles = drawn_subtitles(volume, data, self.stream.def().num, save)?;
        self.before_scene = true;
        Ok(self)
    }

    /// A stream with subtitles built by the caller (or none) and no fonts:
    /// for checks, and for the streams whose scenes have no words.
    pub fn with_subtitles(stream: Stream, subtitles: Option<Subtitles>) -> EventStream {
        EventStream { stream, subtitles, draws: Vec::new(), before_scene: false, text_fonts: None }
    }

    /// One game frame: the stream's step, then the call's pass - the line
    /// `ccGetStreamDemoMsg` answers, the window's `Disp` - drawn on layer
    /// 242 over the stream. Once the stream has returned the window closes
    /// without being drawn, and the frame is the stream's (empty).
    pub fn step(&mut self, pad: &Pad, rand: &mut Rand) -> Frame {
        self.step_with(pad, rand, &mut |_, _, _| {})
    }

    /// [`EventStream::step`] with another task drawing into the scene
    /// ([`Stream::step_with`]).
    pub fn step_with(&mut self, pad: &Pad, rand: &mut Rand, extra: &mut crate::Extra) -> Frame {
        self.draws.clear();
        if self.stream.done() {
            if let Some(s) = &mut self.subtitles {
                s.close();
            }
            return self.stream.step_with(pad, rand, extra);
        }
        let noted = self.before_scene.then(|| self.stream.demo_msg());
        let mut f = self.stream.step_with(pad, rand, extra);
        let msg = noted.unwrap_or_else(|| self.stream.demo_msg());
        if let Some(s) = &mut self.subtitles {
            self.draws = s.pass(msg);
            s.draw_into(&self.draws, &mut f);
        }
        self.draw_text(&mut f);
        f
    }

    /// The scenes' own words (`ccKanji::Disp` on layer 1000, over the
    /// window's 242).
    fn draw_text(&self, f: &mut Frame) {
        let (Some(fonts), Some(task), Some(scene)) = (&self.text_fonts, self.stream.effect(), self.stream.scene())
        else {
            return;
        };
        let lines = task.text_draws();
        if lines.is_empty() {
            return;
        }
        let mut ctx = Ctx::new(View::default());
        let view = scene.frame.layer();
        for l in lines {
            ctx.disp(fonts, &mut l.kanji(), opening::TEXT_LAYER, &view, &l.text, &Names::default());
        }
        let t = ctx.finish();
        f.uploads.extend(t.uploads);
        f.cmds.extend(t.cmds);
    }

    /// The window's `Disp` calls on the last step (none without a table).
    pub fn window_draws(&self) -> &[MsgDraw] {
        &self.draws
    }

    /// The call has returned.
    pub fn done(&self) -> bool {
        self.stream.done()
    }

    /// What the steps since the last call asked for, in order.
    pub fn take_requests(&mut self) -> Vec<Request> {
        self.stream.take_requests()
    }

    /// `sd->size` of the stream's header: the music bits `ccSndStreamCtrl`
    /// reads (bit 0 before, bit 1 after).
    pub fn music_bits(&self) -> i32 {
        self.stream.def().header.size
    }

    /// The stream's own files, which its frames name (look them up before
    /// `DATA.BIN`).
    pub fn archive(&self) -> Arc<Archive> {
        self.stream.archive()
    }

    pub fn stream(&self) -> &Stream {
        &self.stream
    }

    pub fn stream_mut(&mut self) -> &mut Stream {
        &mut self.stream
    }

    pub fn subtitles(&self) -> Option<&Subtitles> {
        self.subtitles.as_ref()
    }
}
