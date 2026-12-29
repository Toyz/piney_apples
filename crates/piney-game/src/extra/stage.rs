//! Not the game's: the game played for another program, the toolset
//! (docs/port/toolset.md), without a window or a sound of its own. That one asks
//! for a frame with a line of JSON ([`Ask`]) and is given what there is to say
//! about it ([`Told`]) and its picture; nothing moves until it asks again.

use std::io::{BufRead, Read, Write};

use piney_input::{Buttons, Pad, Raw};
use piney_render::Renderer;
use piney_rules::hook::Target;
use serde::{Deserialize, Serialize};

use crate::mode::Mode;

/// Before each answer, so that a line somebody prints between two is passed
/// over.
const MARK: [u8; 8] = *b"\0pineyA1";

/// The most bytes an answer may say it has, words or picture.
const MOST: usize = 1 << 28;

/// What is wanted of the next frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ask {
    /// Lines of the console, before the frame.
    pub lines: Vec<String>,
    /// The eye opened where the camera is, or moved from where it is.
    pub eye: Option<Move>,
    /// The eye before a place, as a script has one, looking at it.
    pub look: Option<[i32; 3]>,
    /// Who and what is there?
    pub here: bool,
    /// A place of the picture, 0 to 1 across and down: what is under it?
    pub point: Option<[f32; 2]>,
    /// The game's own buttons and sticks, while no eye is open.
    pub pad: Held,
}

/// The eye turned to the left and up, in radians, and flown ahead, to the right
/// and up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Move {
    pub turned: [f32; 2],
    pub flown: [f32; 3],
}

/// A pad as it is held.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Held {
    pub buttons: Buttons,
    pub left: [u8; 2],
    pub right: [u8; 2],
}

impl Default for Held {
    fn default() -> Held {
        Held { buttons: Buttons::NONE, left: [128; 2], right: [128; 2] }
    }
}

/// What there is to say about a frame.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Told {
    /// What the console said to each line.
    pub answers: Vec<String>,
    /// Why the asking was not understood, and nothing of it done.
    pub fault: Option<String>,
    /// Where the game is, as its window's title has it.
    pub place: String,
    /// Whether an eye is open.
    pub flies: bool,
    /// Who and what is there, when it is asked.
    pub here: Option<Vec<Here>>,
    /// What is under the place asked about.
    pub under: Option<Under>,
    /// How many of the 59.94 vertical blanks of a second the frame is for.
    pub blanks: u32,
    /// How large the picture is that follows, four bytes to each point of it.
    pub size: [u32; 2],
}

/// What is under a place of the picture.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Under {
    /// As a script has a place: where they stand who are there, else the point
    /// of what is solid.
    pub at: [i32; 3],
    /// What of it is solid, in words; nothing of someone.
    pub what: String,
    /// Who it is, or whose that is.
    pub whom: Option<Here>,
}

/// Someone or something in a place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Here {
    /// What they are to a rule, as the hooks tell of them.
    pub what: Target,
    /// The name the player sees.
    pub name: String,
    pub at: [i32; 3],
}

/// A frame for each line of `asks`, until there are no more.
pub(crate) fn run(
    mode: &mut dyn Mode,
    renderer: &mut dyn Renderer,
    asks: impl BufRead,
    mut answers: impl Write,
) -> std::io::Result<()> {
    let mut pad = Pad::default();
    for line in asks.lines() {
        let (ask, fault) = match serde_json::from_str::<Ask>(&line?) {
            Ok(ask) => (ask, None),
            Err(e) => (Ask::default(), Some(e.to_string())),
        };
        let said = ask.lines.iter().map(|l| mode.console(l)).collect();
        if let Some(s) = mode.session() {
            if let Some(there) = ask.look {
                s.look_at(there);
            }
            if let Some(Move { turned, flown }) = ask.eye {
                s.fly_by(turned, flown);
            }
        }
        let Held { buttons, left: [lx, ly], right: [rx, ry] } = ask.pad;
        pad.read(&Raw { analog: true, buttons, lx, ly, rx, ry, ..Raw::default() });
        let frame = mode.step(&pad);
        mode.take_events();
        renderer.set_looks(mode.looks());
        renderer.set_overlay(mode.archive());
        renderer.render(&frame);
        let told = Told {
            answers: said,
            fault,
            place: mode.title(),
            flies: mode.session().is_some_and(|s| s.flies()),
            here: ask.here.then(|| mode.session().map_or_else(Vec::new, |s| s.here())),
            under: ask.point.and_then(|at| mode.session()?.under(at, &frame)),
            blanks: mode.frame_rate(),
            size: renderer.target_size().into(),
        };
        // In one piece, so that nobody's line gets into it.
        let words = serde_json::to_vec(&told)?;
        let mut whole = [&MARK[..], &(words.len() as u32).to_le_bytes(), &words].concat();
        whole.extend(renderer.read_back());
        answers.write_all(&whole)?;
        answers.flush()?;
    }
    Ok(())
}

/// The next answer of `from` and its picture, for the program that asked.
pub fn answer(from: &mut impl BufRead) -> std::io::Result<(Told, Vec<u8>)> {
    let mut seen = 0;
    while seen < MARK.len() {
        let mut byte = [0];
        from.read_exact(&mut byte)?;
        seen = if byte[0] == MARK[seen] { seen + 1 } else { usize::from(byte[0] == MARK[0]) };
    }
    let mut size = [0; 4];
    from.read_exact(&mut size)?;
    let told: Told = serde_json::from_slice(&bytes(from, u32::from_le_bytes(size) as usize)?)?;
    let points = told.size.iter().try_fold(4, |n: usize, &side| n.checked_mul(side as usize));
    let picture = bytes(from, points.unwrap_or(usize::MAX))?;
    Ok((told, picture))
}

/// The next `n` bytes of `from`.
fn bytes(from: &mut impl Read, n: usize) -> std::io::Result<Vec<u8>> {
    if n > MOST {
        return Err(std::io::Error::other(format!("an answer of {n} bytes")));
    }
    let mut out = vec![0; n];
    from.read_exact(&mut out)?;
    Ok(out)
}
