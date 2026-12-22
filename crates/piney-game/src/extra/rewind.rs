//! Not the game's: rewind. While play goes on the window keeps a state
//! every [`EVERY`] frames in a [`Ring`]: written as keys (its disc data
//! kept once in a [`Pool`]), the newest whole and each older one as its
//! difference from the next. Held, the rewind steps back through them and
//! shows each one's picture; let go, the state shown is put back, as a
//! load of it would, and play goes on from it. The game is not run while
//! it is held and hears nothing: its sound stands still until the state is
//! put back. Taking the states changes nothing of play.

use std::collections::VecDeque;

use piney_controls::{Keycap, PadButton};
use piney_data::keyed::{self, Against, Pool};
use piney_data::volume::Volume;
use piney_input::actuator::Actuator;
use piney_input::{Buttons, Pad, Raw};
use piney_render::Frame;
use zstd::zstd_safe::{CCtx, CParameter, DCtx, DParameter};

use crate::extra::states::{Snapshot, View};
use crate::session::{SessionState, SessionView};
use crate::settings::{Key, Settings};
use crate::sound::AudioState;

/// A state is kept after every frame whose number this divides: a fourth
/// of a state's cost a frame, and a held rewind still shows a new picture
/// every other frame at twice the game's speed (worklog 652).
pub const EVERY: u64 = 4;

/// zstd as the ring writes a state against the next: level 1 with a table
/// of 2^20, so its matches reach the whole of the next state (the level's
/// own table finds almost none; worklog 652), in a window that holds both.
const LEVEL: i32 = 1;
const HASH_LOG: u32 = 20;
const WINDOW_LOG: u32 = 26;

/// NTSC vertical blanks a second, for how far back the ring goes.
const VBLANK_HZ: f64 = crate::extra::fast::VBLANK_HZ;

/// The player's rewind settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// States are kept (none are while off).
    pub on: bool,
    /// The most the ring holds, in bytes.
    pub budget: usize,
    /// How far back it goes, in seconds of play.
    pub seconds: u32,
    pub key: Option<Keycap>,
    /// The pad's button for it, held with the state hold button, or alone
    /// when there is none.
    pub button: Option<PadButton>,
}

impl Config {
    /// The `rewind*` rows of `s`.
    pub fn of(s: &Settings) -> Config {
        Config {
            on: s.get(Key::Rewind).as_bool(),
            budget: s.get(Key::RewindBudget).as_int().max(1) as usize * 1024 * 1024,
            seconds: s.get(Key::RewindSeconds).as_int().max(1) as u32,
            key: s.get(Key::RewindKey).as_key(),
            button: s.get(Key::RewindButton).as_button(),
        }
    }

    /// Whether the rewind is held this frame: its key, or its button with
    /// the state hold button (`hold`), or alone when there is none, on the
    /// pad as read.
    pub fn held(&self, key_down: bool, raw: &Raw, hold: Option<PadButton>) -> bool {
        let pad = self.button.is_some_and(|b| raw.buttons.contains(b.bits() | PadButton::mask(hold)));
        self.on && (key_down || pad)
    }

    /// The button the game's pad never gets: the rewind's, while it is on
    /// and acts alone (no hold button: with one, the hold lets the pad go).
    pub fn taken(&self, hold: Option<PadButton>) -> Buttons {
        match (self.on, hold) {
            (true, None) => PadButton::mask(self.button),
            _ => Buttons::NONE,
        }
    }

    /// How far back, in vertical blanks.
    fn reach(&self) -> u64 {
        (f64::from(self.seconds) * VBLANK_HZ).round() as u64
    }
}

/// A state as the ring writes it: its picture first, so a rewind shows it
/// without reading the rest ([`Shown`]).
#[derive(serde::Serialize)]
struct Writing<'a> {
    frame_no: u64,
    picture: Option<&'a Frame>,
    session: &'a SessionView<'a>,
    pad: &'a Pad,
    actuator: &'a Actuator,
    display_offset: (i32, i32),
    audio: Option<&'a AudioState>,
}

/// [`Writing`] read back.
#[derive(serde::Deserialize)]
struct Read {
    frame_no: u64,
    picture: Option<Frame>,
    session: SessionState,
    pad: Pad,
    actuator: Actuator,
    display_offset: (i32, i32),
    audio: Option<AudioState>,
}

/// The start of [`Writing`]: what a rewind shows.
#[derive(serde::Deserialize)]
struct Shown {
    _frame_no: u64,
    picture: Option<Frame>,
}

/// A state kept: the frame it was taken after, its number in the ring's
/// count, when (the ring's vertical blanks of play), its body's length,
/// and the body as its difference from the next state's (the newest's is
/// the ring's head, whole).
struct Kept {
    frame: u64,
    seq: u64,
    vblanks: u64,
    len: usize,
    delta: Vec<u8>,
}

/// Where a rewind has got to: a kept state, by its place, and its body.
pub struct Back {
    at: usize,
    pub frame: u64,
    body: Vec<u8>,
}

/// The states kept, oldest first, and the disc data they name.
#[derive(Default)]
pub struct Ring {
    kept: VecDeque<Kept>,
    head: Vec<u8>,
    pool: Pool,
    seq: u64,
    vblanks: u64,
    /// The bytes held: the head and the differences.
    held: usize,
    /// The room the next state is written in (the head before), and the
    /// room a difference is made in: kept, so a state taken allocates only
    /// its difference's bytes (worklog 652).
    spare: Vec<u8>,
    scratch: Vec<u8>,
}

impl Ring {
    /// The bytes it holds (its budget's measure).
    pub fn bytes(&self) -> usize {
        self.held
    }

    /// How many states it keeps.
    pub fn len(&self) -> usize {
        self.kept.len()
    }

    /// The frames of the oldest and the newest state kept.
    pub fn span(&self) -> Option<(u64, u64)> {
        Some((self.kept.front()?.frame, self.kept.back()?.frame))
    }

    /// How many disc values its states name.
    pub fn pooled(&self) -> usize {
        self.pool.len()
    }

    /// Nothing kept (a state loaded, another game).
    pub fn clear(&mut self) {
        self.kept.clear();
        self.head = Vec::new();
        self.pool = Pool::default();
        self.held = 0;
    }

    /// `s` kept as the newest state, `rate` the vertical blanks of its
    /// frames; the oldest let go while the ring is over `config`'s budget
    /// or reaches further back. A state of a frame not after the newest's
    /// begins the ring again.
    pub fn take(&mut self, s: &View, volume: Volume, rate: u32, config: &Config) -> Result<(), String> {
        if self.kept.back().is_some_and(|k| k.frame >= s.frame_no) {
            self.clear();
        }
        let w = Writing {
            frame_no: s.frame_no,
            picture: s.picture,
            session: &s.session,
            pad: s.pad,
            actuator: s.actuator,
            display_offset: s.display_offset,
            audio: s.audio.as_deref(),
        };
        keyed::write_pooled(&w, volume, &mut self.pool, self.seq, &mut self.spare)?;
        let body = &self.spare;
        if let Some(newest) = self.kept.back_mut() {
            newest.delta = squeeze(body, &self.head, &mut self.scratch)?;
            self.held = self.held - self.head.len() + newest.delta.len();
            self.vblanks += (s.frame_no - newest.frame) * u64::from(rate);
        }
        let kept = Kept { frame: s.frame_no, seq: self.seq, vblanks: self.vblanks, len: body.len(), delta: Vec::new() };
        self.kept.push_back(kept);
        self.held += body.len();
        std::mem::swap(&mut self.head, &mut self.spare);
        self.seq += 1;
        self.trim(config);
        Ok(())
    }

    /// The oldest states let go while it holds more than `config` allows.
    pub fn trim(&mut self, config: &Config) {
        let newest = self.kept.back().map_or(0, |k| k.vblanks);
        while let Some(oldest) = self.kept.front() {
            if self.held <= config.budget && newest - oldest.vblanks <= config.reach() {
                break;
            }
            if self.kept.len() == 1 {
                self.clear();
                return;
            }
            self.held -= oldest.delta.len();
            self.kept.pop_front();
        }
        if let Some(first) = self.kept.front() {
            self.pool.keep_from(first.seq);
        }
    }

    /// The frame of the newest state taken before frame `now`.
    pub fn frame_before_now(&self, now: u64) -> Option<u64> {
        self.kept.iter().rev().map(|k| k.frame).find(|&f| f < now)
    }

    /// The newest state taken before frame `now` (the one being played).
    pub fn newest_before(&mut self, now: u64) -> Result<Option<Back>, String> {
        let Some(newest) = self.kept.back() else { return Ok(None) };
        let mut back = Back { at: self.kept.len() - 1, frame: newest.frame, body: self.head.clone() };
        while back.frame >= now {
            if !self.older(&mut back)? {
                return Ok(None);
            }
        }
        Ok(Some(back))
    }

    /// The frame of the state before `back`, if one is kept.
    pub fn frame_before(&self, back: &Back) -> Option<u64> {
        Some(self.kept.get(back.at.checked_sub(1)?)?.frame)
    }

    /// `back` a state further back; false at the oldest.
    pub fn older(&mut self, back: &mut Back) -> Result<bool, String> {
        let Some(at) = back.at.checked_sub(1) else { return Ok(false) };
        let k = &self.kept[at];
        back.body = unsqueeze(&back.body, &k.delta, k.len)?;
        back.at = at;
        back.frame = k.frame;
        Ok(true)
    }

    /// The picture `back`'s state was taken on.
    pub fn picture(&mut self, back: &Back, against: Against) -> Result<Option<Frame>, String> {
        keyed::read_pooled::<Shown>(&back.body, against, &mut self.pool).map(|s| s.picture)
    }

    /// `back`'s state read, and the ring cut back to it: the states after
    /// it let go, it the newest. Nothing changes if it cannot be read.
    pub fn land(&mut self, back: Back, against: Against) -> Result<Snapshot, String> {
        let r: Read = keyed::read_pooled(&back.body, against, &mut self.pool)?;
        self.kept.truncate(back.at + 1);
        if let Some(newest) = self.kept.back_mut() {
            newest.delta = Vec::new();
        }
        self.spare = std::mem::replace(&mut self.head, back.body);
        self.held = self.head.len() + self.kept.iter().map(|k| k.delta.len()).sum::<usize>();
        Ok(Snapshot {
            session: r.session,
            pad: r.pad,
            actuator: r.actuator,
            frame_no: r.frame_no,
            display_offset: r.display_offset,
            picture: r.picture,
            audio: r.audio,
        })
    }

    /// The state taken after frame `frame`, found from the newest back
    /// (the pad log's `rewind_to`), landed on ([`Ring::land`]).
    pub fn land_at(&mut self, frame: u64, against: Against) -> Result<Snapshot, String> {
        let missing = || format!("no state of frame {frame} is kept");
        let newest = self.kept.back().ok_or_else(missing)?;
        let mut back = Back { at: self.kept.len() - 1, frame: newest.frame, body: self.head.clone() };
        while back.frame > frame && self.older(&mut back)? {}
        if back.frame != frame {
            return Err(missing());
        }
        self.land(back, against)
    }
}

/// zstd's reason for a code.
fn zstd_says(code: usize) -> String {
    format!("zstd: {}", zstd::zstd_safe::get_error_name(code))
}

/// `data` written as its difference from `base`, made in `room`.
fn squeeze(base: &[u8], data: &[u8], room: &mut Vec<u8>) -> Result<Vec<u8>, String> {
    let mut c = CCtx::create();
    c.set_parameter(CParameter::CompressionLevel(LEVEL)).map_err(zstd_says)?;
    c.set_parameter(CParameter::WindowLog(WINDOW_LOG)).map_err(zstd_says)?;
    c.set_parameter(CParameter::HashLog(HASH_LOG)).map_err(zstd_says)?;
    c.ref_prefix(base).map_err(zstd_says)?;
    room.clear();
    room.reserve(zstd::zstd_safe::compress_bound(data.len()));
    c.compress2(room, data).map_err(zstd_says)?;
    // Only its bytes kept, not the room a whole state needs: kept, that
    // room made a ten-minute run grow 1 GiB (worklog 652).
    Ok(room.as_slice().to_vec())
}

/// [`squeeze`]'s `delta` from `base` back, `len` bytes.
fn unsqueeze(base: &[u8], delta: &[u8], len: usize) -> Result<Vec<u8>, String> {
    let mut d = DCtx::create();
    d.set_parameter(DParameter::WindowLogMax(WINDOW_LOG)).map_err(zstd_says)?;
    d.ref_prefix(base).map_err(zstd_says)?;
    let mut out = Vec::with_capacity(len);
    d.decompress(&mut out, delta).map_err(zstd_says)?;
    if out.len() != len {
        return Err(format!("a kept state of {} bytes, not {len}", out.len()));
    }
    Ok(out)
}

/// How fast a held rewind goes back, in the game's frames for each of its
/// frames held: two, then four after three seconds and eight after six.
pub fn speed(held_for: u32, rate: u32) -> u64 {
    match f64::from(held_for * rate.max(1)) / VBLANK_HZ {
        s if s < 3.0 => 2,
        s if s < 6.0 => 4,
        _ => 8,
    }
}

/// A held rewind: where it has got to (none before its first step), the
/// game frames it owes going back, how many of the game's frames it has
/// been held, and the game's sound held still meanwhile.
pub struct Holding {
    pub back: Option<Back>,
    owed: u64,
    held_for: u32,
    sound: Option<crate::sound::Hold>,
}

impl Holding {
    pub fn new(sound: Option<crate::sound::Hold>) -> Holding {
        Holding { back: None, owed: 0, held_for: 0, sound }
    }

    /// Where it got to, and the sound's hold, to be let go after the state
    /// is put back.
    pub fn finish(self) -> (Option<Back>, Option<crate::sound::Hold>) {
        (self.back, self.sound)
    }

    /// The speed now ([`speed`]).
    pub fn speed(&self, rate: u32) -> u64 {
        speed(self.held_for, rate)
    }

    /// One of the game's frames held: `ring` stepped back as far as the
    /// speed owes from frame `now` (the one being played), stopping at the
    /// oldest state. True when it moved, so the picture changed.
    pub fn step(&mut self, ring: &mut Ring, now: u64, rate: u32) -> Result<bool, String> {
        self.owed += self.speed(rate);
        self.held_for += 1;
        let mut moved = false;
        loop {
            let at = self.back.as_ref().map_or(now, |b| b.frame);
            let before = match &self.back {
                Some(b) => ring.frame_before(b),
                None => ring.frame_before_now(now),
            };
            let Some(before) = before else {
                self.owed = 0;
                return Ok(moved);
            };
            if self.owed < at - before {
                return Ok(moved);
            }
            self.owed -= at - before;
            match &mut self.back {
                Some(b) => {
                    ring.older(b)?;
                }
                None => self.back = ring.newest_before(now)?,
            }
            moved = true;
        }
    }
}

/// The mark while the rewind is held (`<< 2x`), where fast-forward's goes.
pub fn mark(
    fonts: &piney_desktop::draw::kanji::Fonts,
    width: u32,
    height: u32,
    speed: u64,
) -> Option<piney_render::Overlay> {
    crate::extra::fast::band(fonts, width, height, &format!("<< {speed}x"), true)
}

#[cfg(test)]
pub(crate) mod tests;
