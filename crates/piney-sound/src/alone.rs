//! One sequence of the disc's played by itself from its start, as a player
//! takes it out to make a recording of their own from (docs/port/sounds.md).

use piney_data::keyed::KeyedSync;
use piney_data::sound::{BankKey, SqLoad};

use crate::audio::Audio;
use crate::backend::AudioBackend;
use crate::driver::Command;
use crate::engine::Engine;
use crate::midi::Course;
use crate::recording::{TAIL, Turn};
use crate::{RATE, Result};

/// How long what rings on after the last note may last.
const RINGING: usize = 10 * RATE as usize;

/// A piece of music with nothing around it.
pub struct Piece {
    /// What it is known by ([`piney_data::sound::sum`]).
    pub sum: u32,
    /// 48 kHz, interleaved stereo.
    pub pcm: Vec<i16>,
    /// Where it goes round; None for one that ends.
    pub turn: Option<Turn>,
}

impl<B: AudioBackend> Audio<B> {
    /// Sequence `n` of the bank `row` places, at full volume, the backend
    /// `modern` or not; None if the bank has no such sequence. Once through
    /// and [`TAIL`] more, or to its end; what [`Audio`] itself plays is left
    /// alone.
    pub fn alone(&self, row: &SqLoad, n: usize, modern: bool) -> Result<Option<Piece>> {
        let snd = self.snddata();
        let common = KeyedSync::made_by(BankKey::Common, |k| snd.bank(k))?;
        let mut e = Engine::<B>::new(common, snd.tables(), snd.volume());
        e.spu.set_modern(modern);
        e.apply(snd, vec![Command::Load(*row), Command::Seq(n)], Vec::new());
        if e.seq[n].data().is_empty() {
            return Ok(None);
        }
        let sum = piney_data::sound::sum(e.seq[n].data());
        let course = Course::of(&e.seq[n]);
        let turn = course.back.map(|b| Turn { from: b + TAIL, back: Some(course.end + TAIL) });
        e.apply(snd, vec![Command::PortVolume(n + 1, 0x100), Command::Play(n)], Vec::new());
        let mut pcm = vec![0; 2 * turn.map_or(course.end, |_| course.end + TAIL)];
        e.render(&mut pcm);
        if turn.is_none() {
            let mut more = vec![0; 2 * RINGING];
            e.render(&mut more);
            let heard = more.iter().rposition(|s| s.unsigned_abs() > 1).map_or(0, |last| last / 2 + 1);
            pcm.extend(&more[..2 * heard]);
        }
        Ok(Some(Piece { sum, pcm, turn }))
    }
}
