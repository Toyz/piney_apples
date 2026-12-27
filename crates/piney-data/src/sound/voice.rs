//! Voice lines: `VOICE/` and `VOICE_E/` (`docs/formats/voice.md`).
//!
//! A voice file is headerless mono signed 16-bit little-endian PCM at
//! 48 kHz; the executable's `VOICE_DATA` tables give each line's byte range.
//! The tables and the file names (the event dialogue's, the field's, the
//! food's and the skill words') are generated into
//! [`crate::tables::voice`]; which row a request plays, and how
//! SEWORDS.IRX streams it, is `piney-sound`'s.

use crate::iso::Iso;
use crate::le::Le;
use crate::tables::voice::{Voice, VoiceData, VoiceTable};
use crate::{Error, Result};

/// The event number the port's runtime gives `ccVoicePgFood(food)` (main
/// 0x001800e0): a Grunty food calling out, row `food` of `voiceFoodTbl`
/// (`voiceFoodTblE`) from `FOOD.BIN` (`voiceFile` 18). The game sets the
/// request itself rather than through `ccVoiceRequest` (which has no such
/// group: `Driver::voice_request` plays nothing for it);
/// `piney_sound::Audio::voice` sends it to `Driver::food_voice_request`.
pub const FOOD_GROUP: i32 = -100;

/// What of the save picks a line's table: `saveData.voice` (true for
/// English), `saveData.parodyFlag` and `talkNum` by `charTbl` row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Choice {
    pub english: bool,
    pub parody: bool,
    pub talk_num: [i8; 21],
}

/// A row and the `voiceFile` it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub file: i32,
    /// None past the table's rows. One with `ofs` -1 is no line either.
    pub row: Option<VoiceData>,
}

impl Pick {
    pub fn is_line(&self) -> bool {
        self.row.is_some_and(|r| r.ofs != -1)
    }

    fn of(file: i32, rows: &[VoiceData], msg: i32) -> Pick {
        Pick { file, row: usize::try_from(msg).ok().and_then(|m| rows.get(m)).copied() }
    }

    fn in_table(t: &VoiceTable, msg: i32, c: &Choice) -> Pick {
        Pick::of(t.file, if c.english { t.en } else { t.jp }, msg)
    }
}

impl Voice {
    /// What `ccEvVoiceRequest(event, msg)` picks (`ccVoiceRequest(event, msg)`
    /// for an event below -1); None where the code has no table for it.
    pub fn pick(&self, event: i32, msg: i32, c: &Choice) -> Option<Pick> {
        match event {
            ..-1 => self.pick_field(event, msg, c),
            _ => self.pick_event(usize::try_from(event).ok()?, msg, c),
        }
    }

    /// `ccVoicePgFood(food)`'s ([`FOOD_GROUP`]).
    pub fn pick_food(&self, food: i32, c: &Choice) -> Pick {
        Pick::in_table(&self.food, food, c)
    }

    fn pick_event(&self, event: usize, msg: i32, c: &Choice) -> Option<Pick> {
        let section = self.events.get(event / 100)?;
        let sub = event % 100;
        let b = match sub {
            0..50 if c.parody => section.parody,
            0..50 => section.main,
            _ => section.side,
        }?;
        let table = b.en.filter(|_| c.english).unwrap_or(b.jp);
        let rows = table.get(sub % 50).copied().flatten();
        Some(rows.map_or(Pick { file: b.file, row: None }, |rows| Pick::of(b.file, rows, msg)))
    }

    /// The field's: English when `saveData.voice` is set, no Parody test. From
    /// Mutation on, English messages in a group's `alt` range take
    /// `MIAE.BIN`'s rows while `talkNum[talk]` is set.
    fn pick_field(&self, group: i32, msg: i32, c: &Choice) -> Option<Pick> {
        let g = self.field.iter().find(|g| g.group == group)?;
        let told = |talk| usize::try_from(talk).ok().and_then(|t| c.talk_num.get(t)).is_some_and(|&t| t != 0);
        let alt = g.alt.filter(|a| c.english && (a.first..a.end).contains(&msg) && told(a.talk));
        Some(alt.map_or_else(|| Pick::in_table(&g.table, msg, c), |a| Pick::of(a.file, a.rows, msg + a.add)))
    }
}

/// A line's samples: its `size` bytes as 16-bit little-endian, as
/// `tools/sound.py export-voices` writes them.
pub fn voice_pcm(bytes: &[u8]) -> Vec<i16> {
    bytes.le_iter::<i16>().collect()
}

/// `len` bytes of voice file `path` (`VOICE_E/EVVOL1_E.BIN`) from `ofs` on
/// (fewer at the file's end).
pub fn read_voice(iso: &mut Iso, path: &str, ofs: u64, len: usize) -> Result<Vec<u8>> {
    let e = iso.find(path)?;
    if ofs > e.size as u64 {
        return Err(Error::Format(format!("{path}: offset {ofs} is past the end")));
    }
    iso.read_at(&e, ofs, len)
}

/// Where a voice line streamed from: its file's name as the request sends
/// it, the offset and the bytes the stream can read ([`read_voice`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LineKey {
    pub path: String,
    pub ofs: u64,
    pub len: usize,
}

/// The bytes of a voice line the stream reads, built again from its file
/// on a save state's load.
pub struct Line(pub Vec<u8>);

impl crate::keyed::Disc for Line {
    type Key = LineKey;

    fn build(key: &LineKey, from: &crate::keyed::Source<'_>) -> Result<Line> {
        read_voice(&mut from.open_disc()?, &key.path, key.ofs, key.len).map(Line)
    }
}
