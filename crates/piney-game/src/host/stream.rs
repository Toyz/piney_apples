//! An in-engine stream (`ccRequestLoadStream`) as its callers play it (the
//! title's intro, the scripts' `stream`, the Audio screen's movies): the caller
//! holds its work while the stream steps a game frame at a time, and takes it
//! up again at [`done`](StreamPlayer::step). The stream owns SEWORDS channel 0 from
//! `ccPcmSound::Open` to `Close`. The scripts' `stream` ([`StreamPlayer::event`],
//! `ccEventStream(num, 1)`) also shows subtitles and changes the music around
//! it (`ccSndStreamCtrl`, `ccSndStreamBGM`); docs/engine/stream.md.

use std::path::Path;
use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_data::save::SaveData;
use piney_desktop::draw::fade::ScFade;
use piney_desktop::save::SaveState;
use piney_fieldui::book::CoverPalette;
use piney_input::{Buttons, Pad};
use piney_render::Frame;
use piney_sound::stream::{StrBgm, StreamGame};
use piney_stream::event::EventStream;
use piney_stream::file::StreamFile;
use piney_stream::subtitle::Subtitles;
use piney_stream::{Options, Request, SkillNames, Stream};

use crate::mode::Event;

#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct StreamPlayer {
    stream: EventStream,
    num: usize,
    /// The event instruction's stream: the game `ccSndStreamCtrl` reads.
    /// None for the title's and the Audio screen's.
    music: Option<StreamGame>,
}

/// Where a stream plays: the file list it keeps in memory and `scFadeDef`,
/// the game's one screen fader, which goes into the stream and comes back
/// with [`StreamPlayer::screen`].
#[derive(Clone, Copy)]
pub struct Place {
    pub list: FileList,
    pub screen: ScFade,
}

fn options(save: &SaveData, voice: Option<bool>, title_after_desktop: bool) -> Options {
    Options {
        english: crate::mode::voice_english(save, voice),
        cancel: Buttons(u32::from(save.assign_pad_cancel())),
        title_after_desktop,
        skill_names: None,
        parody: save.parody(),
        screen: ScFade::default(),
    }
}

/// The stream demo's effects (`ccThEffectStr`'s `effcStr` and the second
/// particle system, [`piney_effect::StreamEffects`]), which the streams'
/// effect tasks start their hit marks and transfers in, on the volume's
/// tables. None, said, when they cannot be read.
fn stream_effects(disc: &mut Iso, data: &Archive) -> Option<piney_effect::StreamEffects> {
    let made = disc.volume().and_then(|v| piney_effect::StreamEffects::new(data, v));
    made.map_err(|e| tracing::warn!("the stream's effects: {e}")).ok()
}

/// The file list of the place a stream plays in, for the streams' common
/// files it keeps in memory: a scene's `#` objects resolve against them as against its own
/// preloads (`CompleteIndexChunkAdrs`). `strcmnFileList` is `STR8000E.CCS`,
/// `datadrainFileList` `STR8001E.CCS`, `happyakuyujunFileList`
/// `STR8800E.CCS` (`DATA.BIN`'s `str8000e`, `str8001e`, `str8800e`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FileList {
    /// `ccSetFileListTown`: strcmn and happyakuyujun.
    Town,
    /// `ccSetFileListField` and `ccSetFileListDungeon`: strcmn and datadrain.
    Field,
    /// `ccSetFileListDesktop`: strcmn, datadrain and happyakuyujun.
    Desktop,
}

impl FileList {
    /// The files, oldest first, as the list loads them.
    fn resident(self) -> &'static [&'static str] {
        match self {
            FileList::Town => &["str8000e", "str8800e"],
            FileList::Field => &["str8000e", "str8001e"],
            FileList::Desktop => &["str8000e", "str8001e", "str8800e"],
        }
    }

    fn files(self, data: &Archive) -> piney_data::Result<Vec<StreamFile>> {
        self.resident().iter().map(|stem| StreamFile::read(data, stem)).collect()
    }
}

impl StreamPlayer {
    /// The stream's number in the volume's table.
    #[cfg(test)]
    pub fn num(&self) -> usize {
        self.num
    }

    /// Stream `num` from the disc at `iso`, set up from `save` (the voice
    /// language and the cancel button), drawing from the game's `rand()`
    /// as it starts (the constructors below lend it from the mode's state). `title_after_desktop`: the title's
    /// stream once the desktop has run (`DESKTOP_FLG`), which cancel always
    /// skips. No subtitles, no music: the title's stream (0 or 1, which
    /// name nothing outside their own files and start no effect).
    pub fn start(
        iso: &Path,
        num: usize,
        save: &SaveData,
        voice: Option<bool>,
        rand: &mut piney_data::rand::Rand,
        title_after_desktop: bool,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let mut disc = crate::open_disc(iso).map_err(|e| format!("{}: {e}", iso.display()))?;
        let opts = options(save, voice, title_after_desktop);
        let stream = Stream::with_options(&mut disc, num, opts, rand).map_err(|e| format!("stream {num}: {e}"))?;
        // `ccPcmSound::Open`: the channel is the stream's.
        events.extend([Event::VoiceStop, Event::MovieAudioStop]);
        Ok(StreamPlayer { stream: EventStream::with_subtitles(stream, None), num, music: None })
    }

    /// `ccThExecuteStream(num)` over the place's `resident` files with the
    /// stream demo's effects (`RequestStrPlay` starts `ccThEffectStr` for
    /// every stream): no subtitles, no music. `screen`: in the world, None
    /// on the desktop.
    fn over(
        iso: &Path,
        data: &Archive,
        num: usize,
        state: &mut SaveState,
        resident: Vec<StreamFile>,
        screen: Option<ScFade>,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let mut disc = crate::open_disc(iso).map_err(|e| format!("{}: {e}", iso.display()))?;
        let err = |e: piney_data::Error| format!("stream {num}: {e}");
        let volume = disc.volume().map_err(err)?;
        let mut opts = options(&state.save, state.voice, false);
        // The desktop's `game.status` keeps the skills' names off.
        if let Some(screen) = screen {
            opts.skill_names = SkillNames::read(data, volume, num);
            opts.screen = screen;
        }
        let rand = &mut state.main.gens.rand;
        let mut stream = Stream::with_resident(&mut disc, num, opts, rand, resident).map_err(err)?;
        if let Some(fx) = stream_effects(&mut disc, data) {
            stream.set_effects(fx);
        }
        let stream = EventStream::without_window(volume, data, stream).map_err(err)?;
        // `ccPcmSound::Open`: the channel is the stream's.
        events.extend([Event::VoiceStop, Event::MovieAudioStop]);
        Ok(StreamPlayer { stream, num, music: None })
    }

    /// A menu's movie (`ccThExecuteStream`): Data Drain's from
    /// `DataDrainMenu`'s step 0 and `StreamMenu`'s in a field or dungeon,
    /// a Ryu Book's cover in a town. The drain streams' models are
    /// `str8000e`'s and `str8001e`'s, the book's `str8800e`'s.
    pub fn drain(
        iso: &Path,
        data: &Archive,
        num: usize,
        state: &mut SaveState,
        screen: ScFade,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let resident = FileList::Field.files(data).map_err(|e| format!("stream {num}: {e}"))?;
        StreamPlayer::over(iso, data, num, state, resident, Some(screen), events)
    }

    /// `StreamMenu`'s (menu 74): a [`StreamPlayer::drain`] over
    /// the field's files, with the lines America's later discs show.
    pub fn menu(
        iso: &Path,
        data: &Archive,
        num: usize,
        state: &mut SaveState,
        screen: ScFade,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let mut player = StreamPlayer::drain(iso, data, num, state, screen, events)?;
        let volume = player.stream.stream().loaded().volume;
        if volume.later() {
            let lined = player.stream.under_menu(volume, data, &state.save);
            player.stream = lined.map_err(|e| format!("stream {num}: {e}"))?;
        }
        Ok(player)
    }

    /// A Ryu Book's cover (`ccThBook`) over the town's files, the
    /// backdrop's material on `palette`: the last one a book set while
    /// the town's files have been loaded (the first book sets none).
    pub fn cover(
        iso: &Path,
        data: &Archive,
        num: usize,
        state: &mut SaveState,
        palette: Option<CoverPalette>,
        screen: ScFade,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let mut resident = FileList::Town.files(data).map_err(|e| format!("stream {num}: {e}"))?;
        if let Some(p) = palette {
            let changed =
                resident.iter_mut().find(|f| f.stem == p.file).is_some_and(|f| f.change_clut(p.material, p.clut));
            if !changed {
                tracing::warn!("the cover's palette: no {}::{} or {}", p.file, p.material, p.clut);
            }
        }
        StreamPlayer::over(iso, data, num, state, resident, Some(screen), events)
    }

    /// The Audio screen's movie (`SimplePlayStream`, desktop.prg
    /// 0x00407100): `ccThExecuteStream(num)` over the desktop's files, with
    /// its effects; no subtitles, no music. `game.status` is the desktop's
    /// 2, so `Func_str9000` (stream 20) makes no banner; what it leaves on
    /// the screen fader goes with it (QUA desktop.prg 0x00306ea0: `Init`).
    pub fn movie(
        iso: &Path,
        data: &Archive,
        num: usize,
        state: &mut SaveState,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let resident = FileList::Desktop.files(data).map_err(|e| format!("stream {num}: {e}"))?;
        StreamPlayer::over(iso, data, num, state, resident, None, events)
    }

    /// `ccEventStream(num, 1)`, the event instruction `stream`: stream `num`
    /// with its subtitles (`evStrMsgTbl[num]`, shown as the save's Movie
    /// Text option says; drawn with `data`, `DATA.BIN`'s fonts and window,
    /// or not drawn without it) and the music around it on the loaded bank,
    /// `game` being what `ccSndStreamCtrl` reads (`game.status`, and the
    /// story area in `game.field`), over `list`'s files.
    pub fn event(
        iso: &Path,
        data: Option<&Archive>,
        num: usize,
        state: &mut SaveState,
        game: StreamGame,
        place: Place,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let SaveState { save, main, voice, .. } = state;
        let (save, rand) = (&*save, &mut main.gens.rand);
        let mut disc = crate::open_disc(iso).map_err(|e| format!("{}: {e}", iso.display()))?;
        let err = |e: piney_data::Error| format!("stream {num}: {e}");

        let volume = disc.volume().map_err(err)?;
        let skill_names = data.and_then(|d| SkillNames::read(d, volume, num));
        let opts = Options { skill_names, screen: place.screen, ..options(save, *voice, false) };
        let mut stream = match data {
            Some(data) => place.list.files(data).and_then(|resident| {
                let s = Stream::with_resident(&mut disc, num, opts, rand, resident)?;
                EventStream::over(&mut disc, data, s, save)
            }),
            None => Stream::with_options(&mut disc, num, opts, rand)
                .and_then(|s| Ok(EventStream::with_subtitles(s, Subtitles::read(volume, num, save)?))),
        }
        .map_err(err)?;
        if let Some(fx) = data.and_then(|d| stream_effects(&mut disc, d)) {
            stream.stream_mut().set_effects(fx);
        }
        // `ccPcmSound::Open`: the channel is the stream's.
        events.extend([Event::VoiceStop, Event::MovieAudioStop]);
        Ok(StreamPlayer { stream, num, music: Some(game) })
    }

    /// `ccRequestLoadStreamGateHack(107, town, field)` (0x00199f00; 113 from
    /// Mutation on), as `ccSetupGameCtrl` plays it after a gate hack
    /// (`setupMode` 1): the Chaos Gate's movie from `town` to `field`
    /// ([`piney_stream::Stream::gate_hack`]), with the gate stream's music
    /// around it; no subtitles. `crisis`: `saveData` +0x6772.
    pub fn gate_hack(
        iso: &Path,
        town: i32,
        field: i32,
        crisis: bool,
        state: &mut SaveState,
        game: StreamGame,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let save = &state.save;
        let mut disc = crate::open_disc(iso).map_err(|e| format!("{}: {e}", iso.display()))?;
        let volume = disc.volume().map_err(|e| format!("{}: {e}", iso.display()))?;
        let num = piney_data::streams::gate(volume);
        let err = |e: piney_data::Error| format!("stream {num} (the gate hack): {e}");
        let opts = options(save, state.voice, false);
        let rand = &mut state.main.gens.rand;
        let stream = Stream::gate_hack(&mut disc, town, field, crisis, opts, rand).map_err(err)?;
        events.extend([Event::VoiceStop, Event::MovieAudioStop]);
        Ok(StreamPlayer { stream: EventStream::with_subtitles(stream, None), num, music: Some(game) })
    }

    /// Not the game's: `entries` of the archive at `path` on the disc, which
    /// no stream table lists ([`piney_stream::load::scan`]), played as the
    /// title's stream is: no subtitles, no music, English voices; `rand`
    /// the player's own, no game's.
    pub fn loose(
        iso: &Path,
        path: &str,
        entries: Vec<piney_stream::table::Entry>,
        rand: &mut piney_data::rand::Rand,
        events: &mut Vec<Event>,
    ) -> Result<StreamPlayer, String> {
        let mut disc = crate::open_disc(iso).map_err(|e| format!("{}: {e}", iso.display()))?;
        let opts = Options { english: true, ..Options::default() };
        let stream = Stream::loose(&mut disc, path, entries, opts, rand).map_err(|e| format!("{path}: {e}"))?;
        events.extend([Event::VoiceStop, Event::MovieAudioStop]);
        Ok(StreamPlayer { stream: EventStream::with_subtitles(stream, None), num: 0, music: None })
    }

    /// `scFadeDef` as the stream has it, for the place it played in.
    pub fn screen(&self) -> ScFade {
        self.stream.stream().screen()
    }

    /// The scene playing is the one the reader paused before (`CheckPause`:
    /// the Chaos Gate's loop), and how far into it (its frame, and its
    /// last).
    pub fn at_pause(&self) -> Option<(u32, u32)> {
        let s = self.stream.stream();
        if !s.at_pause() {
            return None;
        }
        s.scene().map(|sc| (sc.frame_now, sc.frame_end))
    }

    /// The name of the scene playing (or next).
    #[cfg(test)]
    pub fn entry_name(&self) -> Option<String> {
        self.stream.stream().entry().map(|e| e.name.clone())
    }

    /// `ResetPause` with `WaitEnd` waiting on it: the paused scene ends as
    /// a skip ends it, and the stream goes on.
    pub fn reset_pause(&mut self) {
        self.stream.stream_mut().exit();
    }

    /// One game frame: the frame to show, or None once the call has
    /// returned (the channel closed).
    /// `rand` is the game's `rand()`, which the stream's effects draw from.
    pub fn step(&mut self, pad: &Pad, rand: &mut piney_data::rand::Rand, events: &mut Vec<Event>) -> Option<Frame> {
        self.step_with(pad, rand, events, &mut |_, _, _| {})
    }

    /// [`StreamPlayer::step`] with another task drawing into the scene
    /// (`piney_stream::Stream::step_with`).
    pub fn step_with(
        &mut self,
        pad: &Pad,
        rand: &mut piney_data::rand::Rand,
        events: &mut Vec<Event>,
        extra: &mut piney_stream::Extra,
    ) -> Option<Frame> {
        if self.stream.done() {
            events.push(Event::MovieAudioStop);
            return None;
        }
        let frame = self.stream.step_with(pad, rand, extra);
        for r in self.stream.take_requests() {
            match r {
                Request::Pcm(pcm) => events.push(Event::StreamPcm(pcm)),
                // The samples play as they are queued; the last ones drain
                // before the channel closes at the end.
                Request::PcmStart | Request::PcmEnd => {}
                Request::PcmStop => events.push(Event::MovieAudioStop),
                Request::Music { num, after } => {
                    if let Some(game) = self.music {
                        events.push(Event::StreamMusic { num, size: self.stream.music_bits(), after, game });
                    }
                }
                Request::StreamBgm { record: Some(r), .. } if self.music.is_some() => {
                    events.push(Event::StreamBgm(StrBgm { sq: r.sq, sq2: r.sq2, time: r.time, vol: r.vol, cmd: r.cmd }))
                }
                // Reports of what the stream drew itself: the subtitles, the
                // effect tasks with their hit marks and transfers (the
                // stream demo's effects, `stream_effects`), and the near
                // clip, which its scene takes.
                Request::StreamBgm { .. }
                | Request::Message(_)
                | Request::Effect { .. }
                | Request::HitMark { .. }
                | Request::Transfer { .. }
                | Request::DivZ(_) => {}
            }
        }
        Some(frame)
    }

    /// `ccGetStreamFrame()`: the scene frame the last step drew, and
    /// whether any step has run.
    pub fn frame(&self) -> (u32, bool) {
        let s = self.stream.stream();
        (s.frame(), s.steps() > 0)
    }

    /// The stream under the player (the launcher holds its last frame).
    pub fn stream_mut(&mut self) -> &mut piney_stream::Stream {
        self.stream.stream_mut()
    }

    /// The stream's own files, which its frames name.
    pub fn archive(&self) -> Arc<Archive> {
        self.stream.archive()
    }

    /// Which stream, and its frame (`ccGetStreamFrame`).
    pub fn status(&self) -> String {
        format!("stream {} frame {}", self.num, self.stream.stream().frame())
    }
}

#[cfg(test)]
mod tests {
    use piney_data::volume::Volume;
    use piney_stream::Options;

    use super::*;
    use crate::testing::check_disc;

    /// The `#` objects of stream `num`'s files that neither another of its
    /// files nor `list`'s define, by name.
    fn unresolved(disc: &mut Iso, data: &Archive, num: usize, list: FileList) -> Vec<String> {
        let s = Stream::with_options(disc, num, Options::default(), &mut piney_data::rand::Rand(1)).unwrap();
        let mut own: Vec<StreamFile> = Vec::new();
        for e in &s.def().entries {
            if !own.iter().any(|f| f.stem == e.name) {
                own.push(StreamFile::read(&s.archive(), &e.name).unwrap());
            }
        }
        let resident = list.files(data).unwrap();
        let defines = |g: &StreamFile, name: &str| g.sf.ccs.find_object(name).is_some_and(|o| !g.external(o));
        let mut out = Vec::new();
        for f in &own {
            for obj in (1..f.sf.ccs.objects.len() as u32).filter(|&o| f.external(o)) {
                let name = f.name(obj).unwrap_or_default();
                let mut others = own.iter().filter(|g| g.stem != f.stem).chain(&resident);
                if !others.any(|g| defines(g, name)) {
                    out.push(format!("{}:{name}", f.stem));
                }
            }
        }
        out
    }

    /// Every `#` object of the streams a place plays is defined there, on
    /// each volume: the Audio screen's movies on the disc over the
    /// desktop's list (#54), the drains (and Infection's `StreamMenu`)
    /// over a field's, the Ryu Books' covers (`str8801`-`str8808`, the
    /// backdrop `str8800e`'s) over a town's, numbered from the volume's
    /// `cover_stream` (#61).
    #[test]
    fn every_hash_object_resolves_where_its_stream_plays() {
        for v in Volume::PLAYED {
            let Some(iso) = check_disc(v) else { continue };
            let mut disc = crate::open_disc(&iso).unwrap();
            let data = Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap();
            let mut on_disc = |n: usize| {
                let def = piney_stream::table::Def::read(v, n, Default::default()).unwrap();
                def.archive().is_some_and(|a| disc.find(a).is_ok())
            };
            let movies = piney_desktop::content::streams(v).into_iter().map(|m| m.str_num as usize);
            let drains = piney_fieldui::menus::drain::movies(v).into_iter().map(|n| n as usize);
            let menu = (!v.later()).then_some(20);
            let covers = piney_data::streams::book_covers(v);
            let first = covers.start;
            let cases: Vec<(FileList, usize)> = movies
                .map(|n| (FileList::Desktop, n))
                .chain(drains.chain(menu).map(|n| (FileList::Field, n)))
                .filter(|&(_, n)| on_disc(n))
                .chain(covers.map(|n| (FileList::Town, n)))
                .collect();
            for &(list, num) in &cases {
                let def = piney_stream::table::Def::read(v, num, Default::default()).unwrap();
                if list == FileList::Town {
                    let book = num - first + 1;
                    assert_eq!(def.header.name.trim_end_matches('E'), format!("str880{book}"), "{v:?} book {book}");
                }
                let missing = unresolved(&mut disc, &data, num, list);
                assert!(missing.is_empty(), "{v:?} stream {num} over {list:?}: {missing:?}");
            }
            let count = |l: FileList| cases.iter().filter(|c| c.0 == l).count();
            eprintln!(
                "{v:?}: {} desktop, {} field, {} town",
                count(FileList::Desktop),
                count(FileList::Field),
                count(FileList::Town)
            );
            // Without the lists: the book's first cover over a field's.
            assert!(!unresolved(&mut disc, &data, first, FileList::Field).is_empty());
            // The scripts' last streams (events 359 and 360 play 134-138),
            // past Infection's 134.
            for n in 134..piney_stream::table::count(v) {
                assert!(
                    Stream::with_options(&mut disc, n, Options::default(), &mut piney_data::rand::Rand(1)).is_ok(),
                    "{v:?} stream {n}"
                );
            }
            if v == Volume::Inf {
                assert_eq!(cases.len(), 18 + 5 + 8);
                assert!(!unresolved(&mut disc, &data, 18, FileList::Town).is_empty());
            }
        }
    }
}
