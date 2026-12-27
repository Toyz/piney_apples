//! A player's own words in the game's place. The tables' types mark what a
//! player reads (`#[store(text)]` and its like, `piney-derive`), and a table
//! read while a [`Words`] is in use ([`use_words`]) asks it about every such
//! text: a translation answers with its own, the export writes them down.
//! What names a file, a texture or a clip is never asked about. The event
//! scripts' messages (`piney-event`) are asked about in the same way.

use std::fmt;
use std::sync::{Arc, Mutex};

use crate::store::Reader;
use crate::volume::{PerVolume, Volume};

/// How much room a text has where the game shows it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    /// One line.
    Line,
    /// Lines, at most this many.
    Lines(usize),
    /// As many lines as it wants: a mail, a post on the board.
    Page,
}

/// What a player reads, and answers to a text of the game's.
pub trait Words: Send + Sync {
    /// The text to show for `text` at `place`, its lines parted by `\n`; None
    /// leaves the game's. The answer is written as the tables are: every
    /// character one `tables::sjis::encode` knows.
    fn say(&self, place: &Place, room: Room, text: &str) -> Option<String>;

    /// The game's text that [`Words::say`] has answered with `said`.
    fn meant(&self, _said: &str) -> Option<String> {
        None
    }
}

/// The words in use, by volume.
static WORDS: Mutex<PerVolume<Option<Arc<dyn Words>>>> = Mutex::new(PerVolume::new([const { None }; 8]));

/// `words` for what is read of volume `v` from here on: a table already read
/// keeps the texts it has.
pub fn use_words(v: Volume, words: Arc<dyn Words>) {
    WORDS.lock().unwrap()[v] = Some(words);
}

/// The words in use for volume `v`.
pub fn of(v: Volume) -> Option<Arc<dyn Words>> {
    WORDS.lock().unwrap()[v].clone()
}

/// A text of volume `v` as its disc has it, whatever words are in use.
pub fn on_the_disc(v: Volume, said: String) -> String {
    of(v).and_then(|words| words.meant(&said)).unwrap_or(said)
}

/// What a recording of a line is named after (docs/port/voices.md): the
/// CRC-32 of the words, behind the speaker's name and a line of its own
/// where someone is named.
pub fn line_sum(speaker: Option<&str>, text: &str) -> u32 {
    let named = speaker.map(|name| format!("{name}\n{text}"));
    crate::sound::sum(named.as_deref().unwrap_or(text).as_bytes())
}

/// One step on the way to a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Name(&'static str),
    Row(usize),
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Step::Name(name) => f.write_str(name),
            Step::Row(row) => write!(f, "{row}"),
        }
    }
}

impl Step {
    pub(crate) fn is(self, key: &str) -> bool {
        match self {
            Step::Name(name) => name == key,
            Step::Row(row) => row.to_string() == key,
        }
    }
}

/// Where a text is: the group's name, then the fields and rows down to it
/// (`mail.mails.12.title`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place(pub Vec<Step>);

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, step) in self.0.iter().enumerate() {
            if i > 0 {
                f.write_str(".")?;
            }
            write!(f, "{step}")?;
        }
        Ok(())
    }
}

/// What a marked field may hold: a text, or texts in lists.
pub trait Shown: Copy + 'static {
    /// The value with the words in use in it.
    fn said(self, r: &mut Reader, room: Room) -> Self;

    /// A list of them.
    fn list_said(list: &'static [Self], r: &mut Reader, room: Room) -> &'static [Self] {
        each(list, r, room)
    }
}

fn each<T: Shown>(list: &'static [T], r: &mut Reader, room: Room) -> &'static [T] {
    let said: Vec<T> = list.iter().enumerate().map(|(i, x)| r.under(Step::Row(i), |r| x.said(r, room))).collect();
    Box::leak(said.into_boxed_slice())
}

impl Shown for &'static str {
    fn said(self, r: &mut Reader, _: Room) -> Self {
        // A line alone stays one, whatever the answer has.
        let most = self.split('\n').count();
        let Some(said) = r.ask(Room::Line, self) else { return self };
        let end = said.match_indices('\n').nth(most - 1).map_or(said.len(), |(at, _)| at);
        &said.leak()[..end]
    }

    /// A field marked as lines: the list is one text.
    fn list_said(list: &'static [Self], r: &mut Reader, room: Room) -> &'static [Self] {
        let room = match room {
            Room::Line => return each(list, r, room),
            Room::Lines(n) => Room::Lines(n.max(list.len())),
            Room::Page => room,
        };
        // A window's empty lines at the end say nothing.
        let text = list.join("\n");
        let text = if room == Room::Page { &text[..] } else { text.trim_end_matches('\n') };
        let Some(said) = r.ask(room, text) else { return list };
        let mut lines: Vec<&'static str> = said.leak().split('\n').collect();
        if let Room::Lines(most) = room {
            // Fewer are made up with empty ones: a window may take them by
            // their places.
            let len = lines.len().clamp(list.len(), most);
            lines.resize(len, "");
        }
        lines.leak()
    }
}

impl<T: Shown> Shown for &'static [T] {
    fn said(self, r: &mut Reader, room: Room) -> Self {
        T::list_said(self, r, room)
    }
}

impl<T: Shown, const N: usize> Shown for [T; N] {
    fn said(self, r: &mut Reader, room: Room) -> Self {
        let mut i = 0;
        self.map(|x| {
            i += 1;
            r.under(Step::Row(i - 1), |r| x.said(r, room))
        })
    }
}

impl<T: Shown> Shown for Option<T> {
    fn said(self, r: &mut Reader, room: Room) -> Self {
        self.map(|x| x.said(r, room))
    }
}
