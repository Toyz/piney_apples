//! Not the game's: save states. A state is the whole running game between
//! two frames ([`Snapshot`]): the session ([`SessionState`]: the stage and
//! its scene, the event task, the carry, the title's and the desktop's
//! modes), the pad as `ccPad` last read it, the motors' queue, the frame
//! count, the picture last drawn and the sound engine at the sample it had
//! reached. Restoring one makes the next frame the one that followed it, so
//! play goes on frame for frame as it would have. Taking one changes
//! nothing: the game never sees it. Its controls, like fast-forward's, are
//! the port's and are taken out of the pad before the game sees it.

pub mod file;

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_controls::{Keycap, PadButton};
use piney_data::archive::Archive;
use piney_input::actuator::Actuator;
use piney_input::{Buttons, Pad, Raw};
use piney_render::Frame;

use crate::mode::Mode;
use crate::session::{SessionState, SessionView};
use crate::settings::{Key, Settings};
use crate::sound::{Audio, AudioState};

/// The slots a run has: 0 to 9.
pub const SLOTS: usize = 10;

/// How long a save or a load's line stays on the screen.
pub const NOTICE_FOR: std::time::Duration = std::time::Duration::from_secs(2);

/// A save state's line (`State 3 saved`) at the window's top left, drawn
/// over the picture by the presenter as fast-forward's mark is.
pub fn notice(
    fonts: &piney_desktop::draw::kanji::Fonts,
    width: u32,
    height: u32,
    line: &str,
) -> Option<piney_render::Overlay> {
    crate::extra::fast::band(fonts, width, height, line, false)
}

/// The running game as a save state holds it.
#[derive(Clone)]
pub struct Snapshot {
    pub session: SessionState,
    /// `ccPad` as the last frame read it: its pushes and repeats are
    /// counted against it.
    pub pad: Pad,
    pub actuator: Actuator,
    /// The window's frame count (the pad log's numbering).
    pub frame_no: u64,
    /// `ccSystem::SetDisplayOffset`'s last place for the picture.
    pub display_offset: (i32, i32),
    /// The frame last drawn: drawn again on a restore, so a frame that
    /// samples the one before it ([`Frame::reads_previous`]) reads it.
    pub picture: Option<Frame>,
    /// None when the run has no sound.
    pub audio: Option<AudioState>,
}

/// The running game borrowed as a [`Snapshot`] holds it: what the rewind
/// writes a state from, nothing copied but the sound's engine (taken under
/// its lock, which the writing would hold too long).
pub struct View<'a> {
    pub session: SessionView<'a>,
    pub pad: &'a Pad,
    pub actuator: &'a Actuator,
    pub frame_no: u64,
    pub display_offset: (i32, i32),
    pub picture: Option<&'a Frame>,
    pub audio: Option<Cow<'a, AudioState>>,
}

impl View<'_> {
    /// The state it borrows, owned.
    pub fn owned(self) -> Snapshot {
        Snapshot {
            session: self.session.owned(),
            pad: *self.pad,
            actuator: self.actuator.clone(),
            frame_no: self.frame_no,
            display_offset: self.display_offset,
            picture: self.picture.cloned(),
            audio: self.audio.map(Cow::into_owned),
        }
    }
}

/// How a state file holds the picture last drawn: as drawn, or, while a
/// movie plays and it is the movie's picture, as that (whose pixels are the
/// disc's, decoded: the load decodes them again with the movie).
#[derive(serde::Serialize, serde::Deserialize)]
enum Picture<F> {
    None,
    Drawn(F),
    Movie,
}

/// A [`Snapshot`] as a file writes it: its fields in order, the picture as
/// a [`Picture`].
#[derive(serde::Serialize)]
struct Writing<'a> {
    session: &'a SessionState,
    pad: &'a Pad,
    actuator: &'a Actuator,
    frame_no: u64,
    display_offset: (i32, i32),
    picture: Picture<&'a Frame>,
    audio: &'a Option<AudioState>,
}

/// [`Writing`] read back.
#[derive(serde::Deserialize)]
struct Read {
    session: SessionState,
    pad: Pad,
    actuator: Actuator,
    frame_no: u64,
    display_offset: (i32, i32),
    picture: Picture<Frame>,
    audio: Option<AudioState>,
}

impl serde::Serialize for Snapshot {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let picture = match &self.picture {
            None => Picture::None,
            Some(p) if self.session.movie_frame() == Some(p) => Picture::Movie,
            Some(p) => Picture::Drawn(p),
        };
        Writing {
            session: &self.session,
            pad: &self.pad,
            actuator: &self.actuator,
            frame_no: self.frame_no,
            display_offset: self.display_offset,
            picture,
            audio: &self.audio,
        }
        .serialize(s)
    }
}

impl<'de> serde::Deserialize<'de> for Snapshot {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error as _;
        let Read { session, pad, actuator, frame_no, display_offset, picture, audio } = Read::deserialize(d)?;
        let picture = match picture {
            Picture::None => None,
            Picture::Drawn(p) => Some(p),
            Picture::Movie => {
                Some(session.movie_frame().cloned().ok_or_else(|| D::Error::custom("a movie's picture, no movie"))?)
            }
        };
        Ok(Snapshot { session, pad, actuator, frame_no, display_offset, picture, audio })
    }
}

/// The window's side of a running game: what a [`Snapshot`] is taken from
/// and put back into.
pub struct Live<'a> {
    pub mode: &'a mut dyn Mode,
    pub pad: &'a mut Pad,
    pub actuator: &'a mut Actuator,
    pub frame_no: &'a mut u64,
    pub display_offset: &'a mut (i32, i32),
    pub audio: Option<&'a Audio>,
}

impl Live<'_> {
    /// The game as it stands, `picture` the frame last drawn; None for a
    /// mode that is not the game (the launcher, a loose stream).
    pub fn snapshot(&mut self, picture: Option<&Frame>) -> Option<Snapshot> {
        self.view(picture).map(View::owned)
    }

    /// [`Live::snapshot`] borrowed, not copied.
    pub fn view<'v>(&'v mut self, picture: Option<&'v Frame>) -> Option<View<'v>> {
        let session: &'v crate::session::Session = self.mode.session()?;
        Some(View {
            session: session.view(),
            pad: self.pad,
            actuator: self.actuator,
            frame_no: *self.frame_no,
            display_offset: *self.display_offset,
            picture,
            audio: self.audio.map(|a| Cow::Owned(a.snapshot())),
        })
    }

    /// The game put back as `s` holds it; the picture to draw again.
    /// Refused, with nothing changed, for a mode that is not the game or a
    /// state of another volume.
    pub fn restore(&mut self, s: Snapshot) -> Result<Option<Frame>, String> {
        let Snapshot { session, pad, actuator, frame_no, display_offset, picture, audio } = s;
        let live = self.mode.session().ok_or("no game is running")?;
        if let (Some(a), Some(state)) = (self.audio, &audio)
            && !a.same_volume(state)
        {
            return Err("the state's sound is another volume's".into());
        }
        live.restore(session)?;
        if let (Some(a), Some(state)) = (self.audio, audio) {
            a.restore(state).map_err(|e| e.to_string())?;
        }
        *self.pad = pad;
        *self.actuator = actuator;
        *self.frame_no = frame_no;
        *self.display_offset = display_offset;
        Ok(picture)
    }
}

/// What the controls asked for this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Save,
    Load,
    /// The slot one on (true) or one back.
    Slot(bool),
}

/// The player's save state controls: four keys, and on the pad a hold
/// button and four buttons for the same actions. With the hold button,
/// the four act while it is held; with none, each acts alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub save: Option<Keycap>,
    pub load: Option<Keycap>,
    pub previous: Option<Keycap>,
    pub next: Option<Keycap>,
    /// The pad's hold button, taken from the game's pad; none: the
    /// buttons act alone.
    pub hold: Option<PadButton>,
    /// The pad's buttons in [`Keys`]' order (none: no button).
    pub buttons: [Option<PadButton>; 4],
}

impl Config {
    /// The `state_*` rows of `s`.
    pub fn of(s: &Settings) -> Config {
        let button = |k| s.get(k).as_button();
        Config {
            save: s.get(Key::SaveStateKey).as_key(),
            load: s.get(Key::LoadStateKey).as_key(),
            previous: s.get(Key::StateSlotPreviousKey).as_key(),
            next: s.get(Key::StateSlotNextKey).as_key(),
            hold: button(Key::StateButton),
            buttons: [
                Key::SaveStateButton,
                Key::LoadStateButton,
                Key::StateSlotPreviousButton,
                Key::StateSlotNextButton,
            ]
            .map(button),
        }
    }

    /// Its keys in [`Keys`]' order.
    pub fn keys(&self) -> [Option<Keycap>; 4] {
        [self.save, self.load, self.previous, self.next]
    }

    /// The buttons the game's pad never gets: the hold button, or with
    /// none the four acting alone.
    pub fn taken(&self) -> Buttons {
        match self.hold {
            Some(h) => h.bits(),
            None => self.buttons.into_iter().fold(Buttons::NONE, |t, b| t | PadButton::mask(b)),
        }
    }
}

/// Which of [`Config::keys`] are held this frame.
pub type Keys = [bool; 4];

/// The controls as each frame reads them: an action on a press, not while
/// held.
#[derive(Clone, Copy, Debug)]
pub struct Controls {
    pub config: Config,
    was: [bool; 4],
}

impl Controls {
    pub fn new(config: Config) -> Controls {
        Controls { config, was: [true; 4] }
    }

    /// A frame's controls: the keys held, and the pad as read. While the
    /// hold button is held the game's pad is let go (its sticks centred,
    /// no button), so the four buttons are the states' alone; with no hold
    /// button they act alone and only they are taken out. The hold button
    /// itself is always taken out.
    pub fn see(&mut self, keys: Keys, raw: &mut Raw) -> Option<Action> {
        let down = |b: PadButton| raw.buttons.intersects(b.bits());
        let held = self.config.hold.is_some_and(down);
        let armed = held || self.config.hold.is_none();
        let now: [bool; 4] = std::array::from_fn(|i| keys[i] || (armed && self.config.buttons[i].is_some_and(down)));
        raw.buttons = raw.buttons & !self.config.taken();
        if held {
            *raw = Raw { analog: raw.analog, ..Raw::default() };
        }
        let pressed = |i: usize| now[i] && !self.was[i];
        let action = [Action::Save, Action::Load, Action::Slot(false), Action::Slot(true)]
            .into_iter()
            .enumerate()
            .find_map(|(i, a)| pressed(i).then_some(a));
        self.was = now;
        action
    }
}

/// The slots' states, one a slot, and the slot chosen. A save is written
/// to the slot's file in the volume's states folder and kept for the run
/// too, so loading it again this run reads nothing; a slot this run did
/// not save is read from its file. With no folder (no port home) a slot
/// lasts the run. A disc booted takes its volume's slots.
pub struct Slots {
    dir: Option<PathBuf>,
    kept: Vec<Option<Snapshot>>,
    pub chosen: usize,
}

impl Default for Slots {
    fn default() -> Slots {
        Slots::new(None)
    }
}

impl Slots {
    /// Slots whose files are in `dir`.
    pub fn new(dir: Option<PathBuf>) -> Slots {
        Slots { dir, kept: vec![None; SLOTS], chosen: 0 }
    }

    /// The home's slots of `volume`'s game.
    pub fn of(volume: piney_data::volume::Volume) -> Slots {
        Slots::new(piney_data::home::places().map(|p| p.states(volume)))
    }

    /// Slot `slot`'s file.
    pub fn file(&self, slot: usize) -> Option<PathBuf> {
        Some(self.dir.as_ref()?.join(format!("slot{slot}.state")))
    }

    /// The slot one on or back, round from 9 to 0.
    pub fn step(&mut self, on: bool) -> usize {
        self.chosen = if on { (self.chosen + 1) % SLOTS } else { (self.chosen + SLOTS - 1) % SLOTS };
        self.chosen
    }

    /// `s` into `slot`, kept for the run and written to its file for
    /// `disc`'s game; why it is kept for the run only, if it is (no folder,
    /// or the file could not be written: the file keeps what it held).
    pub fn put(&mut self, slot: usize, s: Snapshot, disc: &Path) -> Option<String> {
        let written = match self.file(slot) {
            Some(path) => file::Here::of(disc).and_then(|here| file::save(&path, &s, &here)).err(),
            None => Some("no folder to write it to (no port home, or no --states)".into()),
        };
        self.kept[slot] = Some(s);
        written
    }

    /// Slot `slot`'s state: as this run kept it, else read from its file
    /// into the running game.
    pub fn get(&self, slot: usize, into: file::Loading) -> Result<Snapshot, String> {
        if let Some(s) = self.kept.get(slot).and_then(Option::as_ref) {
            return Ok(s.clone());
        }
        let path = self.file(slot).filter(|p| p.exists()).ok_or(format!("state {slot} is empty"))?;
        let here = file::Here::of(into.disc)?;
        file::load(&path, &here, into).map_err(|e| e.to_string())
    }

    pub fn is_empty(&self, slot: usize) -> bool {
        self.kept.get(slot).is_none_or(Option::is_none) && self.file(slot).is_none_or(|p| !p.exists())
    }
}

/// A run with no window's states (`--replay` of a pad log with
/// `state_save` and `state_load` lines): no motors or sound, the frames
/// counted by the run, the slots in `--states`' folder or the run's own.
#[derive(Default)]
pub struct Headless {
    pub slots: Slots,
    actuator: Actuator,
    frame_no: u64,
    display_offset: (i32, i32),
}

impl Headless {
    /// A run's states in `slots`.
    pub fn new(slots: Slots) -> Headless {
        Headless { slots, ..Headless::default() }
    }

    /// A frame of the game run: counted, as the window counts them.
    pub fn stepped(&mut self) {
        self.frame_no += 1;
    }

    /// The frames run, as the window counts them (the pad log's numbering).
    pub fn frame_no(&self) -> u64 {
        self.frame_no
    }

    /// The running game `mode` with this run's side of it.
    pub fn live<'a>(&'a mut self, mode: &'a mut dyn Mode, pad: &'a mut Pad) -> Live<'a> {
        Live {
            mode,
            pad,
            actuator: &mut self.actuator,
            frame_no: &mut self.frame_no,
            display_offset: &mut self.display_offset,
            audio: None,
        }
    }

    /// `line` done on `disc`'s game (`archive` its `DATA.BIN`, `card` its
    /// memory card folder): a save (Ok(None)) or a load (the picture to draw
    /// again, Ok(Some)), or why not.
    pub fn line(
        &mut self,
        mode: &mut dyn Mode,
        pad: &mut Pad,
        line: &str,
        picture: Option<&Frame>,
        (archive, disc, card): (&Arc<Archive>, &Path, Option<&Path>),
    ) -> Result<Option<Frame>, String> {
        let w: Vec<&str> = line.split_whitespace().collect();
        let slot = console_slot(w.get(1).copied(), self.slots.chosen)?;
        let mut live = Live {
            mode,
            pad,
            actuator: &mut self.actuator,
            frame_no: &mut self.frame_no,
            display_offset: &mut self.display_offset,
            audio: None,
        };
        match w.first().copied() {
            Some("state_save") => {
                let s = live.snapshot(picture).ok_or("no game is running")?;
                match self.slots.put(slot, s, disc) {
                    Some(why) => Err(format!("kept for this run only: {why}")),
                    None => Ok(None),
                }
            }
            Some("state_load") => {
                let into = file::Loading { archive: archive.clone(), disc, card: card.map(Path::to_path_buf) };
                let s = self.slots.get(slot, into)?;
                live.restore(s)
            }
            _ => Err(format!("{line}: not a save state's line")),
        }
    }
}

/// A console line's slot: `state_save`, `state_load` or `state_slot` and
/// an optional slot number (the chosen one without).
pub fn console_slot(arg: Option<&str>, chosen: usize) -> Result<usize, String> {
    match arg {
        None => Ok(chosen),
        Some(a) => a.parse().ok().filter(|&n| n < SLOTS).ok_or(format!("{a}: want a slot, 0 to {}", SLOTS - 1)),
    }
}

#[cfg(test)]
pub(crate) mod tests;
