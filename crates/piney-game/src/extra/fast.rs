//! Not the game's: fast-forward. While it is on, the window runs several
//! of the game's frames for each picture it shows, and draws only what is
//! seen ([`crate::extra::catch_up`]). Every frame is the frame it would be at
//! normal speed: it reads the pad, goes into the pad log and hands its
//! sound on, and the sound engine keeps in step ([`piney_sound::Pace`]).
//! Only how many frames a redraw runs changes ([`Pace`]). Its controls,
//! a key and a pad button, are the port's: the game never sees them.

use std::time::{Duration, Instant};

use piney_controls::{Keycap, PadButton};
use piney_desktop::draw::kanji::Fonts;
use piney_input::Raw;
use piney_render::Overlay;

use crate::extra::console::{PX_LINE, PX_MARGIN, put, text, text_width};
use crate::settings::{Key, Settings};

/// NTSC vertical blanks a second.
pub const VBLANK_HZ: f64 = 59.94;
/// Game frames caught up at most per redraw at normal speed, so a stall
/// does not run the game fast afterwards.
pub const MAX_CATCH_UP: u32 = 4;
/// Max's time for the game's frames in one redraw: the rest of a 60 Hz
/// display's frame is the picture's, so the window keeps answering.
const MAX_BUDGET: Duration = Duration::from_millis(12);
/// The sound engine's fastest under Max: it renders on the output's
/// thread, which must not fall behind the device.
const MAX_SOUND_TIMES: f64 = 8.0;

/// How fast the game runs while fast-forward is on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speed {
    /// This many game frames for each picture.
    Times(u32),
    /// As many as [`MAX_BUDGET`] holds.
    Max,
}

impl Speed {
    /// The corner mark's word: `3x`, `max`.
    pub fn label(self) -> String {
        match self {
            Speed::Times(n) => format!("{n}x"),
            Speed::Max => "max".into(),
        }
    }
}

/// Held while the control is held, or switched by each press.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Hold,
    Toggle,
}

/// The player's fast-forward settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    pub how: How,
    pub speed: Speed,
    pub key: Option<Keycap>,
    /// The pad's button for it, taken from the game's pad.
    pub button: Option<PadButton>,
}

impl Config {
    /// The `fast_forward_*` rows of `s`.
    pub fn of(s: &Settings) -> Config {
        let how = match s.get(Key::FastForwardMode).as_int() {
            1 => How::Toggle,
            _ => How::Hold,
        };
        let speed = match s.get(Key::FastForwardSpeed).as_int() {
            0 => Speed::Max,
            n => Speed::Times(n.clamp(2, 4) as u32),
        };
        Config {
            how,
            speed,
            key: s.get(Key::FastForwardKey).as_key(),
            button: s.get(Key::FastForwardButton).as_button(),
        }
    }
}

/// Fast-forward on or off, from its controls as each frame reads them.
#[derive(Clone, Copy, Debug)]
pub struct FastForward {
    pub config: Config,
    on: bool,
    was_down: bool,
    /// Max's game frames per real one, smoothed, for the sound.
    ratio: f64,
}

impl FastForward {
    pub fn new(config: Config) -> FastForward {
        FastForward { config, on: false, was_down: false, ratio: 1.0 }
    }

    /// A frame's controls: whether the key is held, and the pad as read,
    /// whose fast-forward button is taken out before the game (and the
    /// pad log) sees it.
    pub fn see(&mut self, key_down: bool, raw: &mut Raw) {
        let button = PadButton::mask(self.config.button);
        let down = key_down || raw.buttons.intersects(button);
        raw.buttons = raw.buttons & !button;
        match self.config.how {
            How::Hold => self.on = down,
            How::Toggle if down && !self.was_down => self.on = !self.on,
            How::Toggle => {}
        }
        self.was_down = down;
    }

    /// The speed while on.
    pub fn speed(&self) -> Option<Speed> {
        self.on.then_some(self.config.speed)
    }

    /// New settings (the console's): a toggle left on stays on.
    pub fn set_config(&mut self, config: Config) {
        if config.how == How::Hold {
            self.on = false;
        }
        self.config = config;
    }

    /// The sound's pace for a redraw that ran `ran` vertical blanks of
    /// game frames in `real` vertical blanks of time ([`piney_sound::Pace`]).
    /// A fixed speed is heard at that speed; Max is not heard, its engine
    /// kept near the game's measured pace.
    pub fn sound(&mut self, speed: Option<Speed>, ran: f64, real: f64) -> piney_sound::Pace {
        match speed {
            None => {
                self.ratio = 1.0;
                piney_sound::Pace::Normal
            }
            Some(Speed::Times(n)) => piney_sound::Pace::Fast { times: n, heard: true },
            Some(Speed::Max) => {
                if real > 0.0 {
                    self.ratio = 0.8 * self.ratio + 0.2 * (ran / real);
                }
                let times = self.ratio.round().clamp(1.0, MAX_SOUND_TIMES) as u32;
                piney_sound::Pace::Fast { times, heard: false }
            }
        }
    }
}

/// How many game frames a redraw runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Due {
    Ticks(u32),
    /// At least one, then until this time.
    Until(Instant),
}

impl Due {
    /// Whether another frame runs after `done`.
    pub fn another(&self, done: u32) -> bool {
        match *self {
            Due::Ticks(n) => done < n,
            Due::Until(t) => done == 0 || Instant::now() < t,
        }
    }
}

/// The game's clock against the window's: vertical blanks not yet spent
/// on a game frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct Pace {
    vblanks: f64,
    /// The redraws since the last game frame.
    redraws: u32,
    /// The redraws the last game frame stayed up; 0 before the first.
    held: u32,
}

impl Pace {
    /// How far the first frame of a redraw may be from its time. The
    /// display's 60 Hz slides past the game's 59.94, and while the two are
    /// in step, a redraw a little early or late would show one frame too
    /// short and the next too long, for seconds. So the frame comes on the
    /// redraw the last one came on, until that is a quarter of a redraw out:
    /// one frame then stays up a redraw longer, and the speed is the game's.
    fn slack(&self, elapsed: f64, rate: f64) -> f64 {
        let quarter = elapsed.min(rate) / 4.0;
        match self.held {
            0 => 0.0,
            held if self.redraws >= held => -quarter,
            _ => quarter,
        }
    }

    /// The frames due after `elapsed`, a frame every `rate` vertical
    /// blanks, at `speed` (None: normal). At normal speed at most
    /// [`MAX_CATCH_UP`], and `speed` times as many when fast; at the cap
    /// what is still owed is dropped to one frame's worth.
    pub fn due(&mut self, elapsed: Duration, rate: f64, speed: Option<Speed>, now: Instant) -> Due {
        let times = match speed {
            None => 1,
            Some(Speed::Times(n)) => n,
            Some(Speed::Max) => {
                self.clear();
                return Due::Until(now + MAX_BUDGET);
            }
        };
        let elapsed = elapsed.as_secs_f64() * VBLANK_HZ * f64::from(times);
        self.vblanks += elapsed;
        self.redraws += 1;
        let first = rate + self.slack(elapsed, rate);
        let cap = MAX_CATCH_UP * times;
        let mut n = 0;
        while self.vblanks >= if n == 0 { first } else { rate } && n < cap {
            self.vblanks -= rate;
            n += 1;
        }
        if n == cap {
            self.vblanks = self.vblanks.min(rate);
        }
        if let Some(held) = self.redraws.checked_div(n) {
            self.held = held.max(1);
            self.redraws = 0;
        }
        Due::Ticks(n)
    }

    /// Nothing owed (a new disc booted).
    pub fn clear(&mut self) {
        *self = Pace::default();
    }
}

/// The text's colour, and the box's behind it.
const INK: [u8; 3] = [0xff, 0xdc, 0x78];
const BOX: [u8; 4] = [0x0c, 0x0c, 0x14, 0xc0];

/// The corner mark while fast-forward is on (`>> 3x`): a band across the
/// window's top, clear but for the mark in its right corner, drawn over
/// the picture by the presenter, never into the game's frame.
pub fn mark(fonts: &Fonts, width: u32, height: u32, speed: Speed) -> Option<Overlay> {
    band(fonts, width, height, &format!(">> {}", speed.label()), true)
}

/// A line in a box at the window's top, right or left, on a band clear
/// but for it (the fast-forward mark, a save state's notice).
pub fn band(fonts: &Fonts, width: u32, height: u32, line: &str, right: bool) -> Option<Overlay> {
    let scale = (height / 720).max(1);
    let (w, h) =
        (text_width(fonts, line.as_bytes(), scale) + 2 * PX_MARGIN * scale, PX_LINE * scale + PX_MARGIN * scale);
    let band = h + 2 * PX_MARGIN * scale;
    if width < w + 2 * PX_MARGIN * scale || height < band {
        return None;
    }
    let mut o = Overlay { width, height: band, rgba: vec![0; (width * band * 4) as usize] };
    let x0 = if right { width - w - 2 * PX_MARGIN * scale } else { 2 * PX_MARGIN * scale };
    let y0 = 2 * PX_MARGIN * scale;
    for y in y0..y0 + h {
        for x in x0..x0 + w {
            put(&mut o, x, y, BOX);
        }
    }
    text(fonts, &mut o, x0 + PX_MARGIN * scale, y0 + PX_MARGIN * scale / 2 + 1, line.as_bytes(), INK, scale);
    Some(o)
}

#[cfg(test)]
mod tests;
