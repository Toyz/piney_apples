//! Not the game's: sounds a mod plays when it wants to (docs/port/music.md):
//! music of its own for a place and for the battles there, and recordings
//! heard over the rest, once or again and again. [`crate::own`] has those that
//! stand for one sound of the game's, by its sum; these go by their names.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::own::Recordings;
use crate::recording::{Tape, Turn};

/// How loud to the left and to the right, 256 as it is.
pub type Sides = [u16; 2];

/// What is asked of them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    /// These in place of the place's music and of its battles', None for the
    /// game's own.
    Music([Option<String>; 2]),
    /// All that are to go on and on.
    Lasting(Vec<(String, Sides)>),
    Once(String, Sides),
    /// Whatever of [`Order::Once`] goes by this name.
    Stop(String),
}

/// What the game's music is doing, for a mod's to do in its place.
#[derive(Clone, Copy)]
pub(crate) struct Stage {
    /// The volumes of the first two sequencers, for each that plays music.
    pub(crate) plays: [Option<i32>; 2],
    /// The second one's is the music of the battles, and comes and goes with
    /// them.
    pub(crate) battles: bool,
    /// The game has music for the place, whether or not it plays now.
    pub(crate) has_music: bool,
    /// The place is not being left, nor still being entered.
    pub(crate) here: bool,
    /// The place's music has begun.
    pub(crate) begun: bool,
    pub(crate) fight: bool,
    pub(crate) riding: bool,
    /// The player's volumes.
    pub(crate) music: i32,
    pub(crate) effects: i32,
}

/// Each of [`Order::Music`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Part {
    Place,
    Battle,
}

const PARTS: [Part; 2] = [Part::Place, Part::Battle];

/// How a part of a mod's music is to be heard, up to 256.
enum Heard {
    /// As loud as the game has the sequence it stands for.
    AsTheGames(i32),
    /// So loud when it is its turn, coming and going within half a second.
    InTurn(i32, bool),
    /// The game has stopped its own for now, and it waits.
    Waits,
}

/// How much of a part comes or goes with each tick.
const COMES: f32 = 1.0 / 120.0;
/// How fast a sound takes on another volume, with each sample.
const TURNS: f32 = 1.0 / 512.0;
/// More of them at once than this and the oldest gives way.
const ONCE: usize = 24;

/// A recording by its name, with its place in it.
#[derive(Clone, Serialize, Deserialize)]
struct Reel {
    name: String,
    /// The next frame as of the last tick, for a save state.
    at: usize,
    lasts: bool,
    runs: bool,
    #[serde(skip)]
    tape: Option<Tape>,
}

impl Reel {
    fn new(name: &str, lasts: bool, from: Option<&Arc<Recordings>>) -> Reel {
        let mut reel = Reel { name: name.into(), at: 0, lasts, runs: false, tape: None };
        reel.find(from);
        reel
    }

    /// Taken from `from`, where it is.
    fn find(&mut self, from: Option<&Arc<Recordings>>) {
        let round = self.lasts.then_some(Turn { from: 0, back: None });
        let recording = from.and_then(|f| f.named(&self.name));
        self.tape = recording.map(|r| Tape::new(r, round, self.at, true));
    }

    fn stands(&self) -> bool {
        self.tape.as_ref().is_some_and(Tape::stands)
    }

    fn rewind(&mut self) {
        self.at = 0;
        if let Some(t) = &mut self.tape {
            (t.at, t.running) = (0, true);
        }
    }

    fn next(&mut self, waits: bool) -> [f32; 2] {
        self.tape.as_mut().filter(|_| self.runs).map_or([0.0; 2], |t| t.next(waits))
    }
}

/// One that is heard over the rest.
#[derive(Clone, Serialize, Deserialize)]
struct Sound {
    reel: Reel,
    sides: Sides,
    now: [f32; 2],
    /// It dies away and is gone.
    ends: bool,
}

impl Sound {
    fn new(name: &str, sides: Sides, lasts: bool, from: Option<&Arc<Recordings>>) -> Sound {
        let mut reel = Reel::new(name, lasts, from);
        reel.runs = true;
        Sound { reel, sides, now: [0.0; 2], ends: false }
    }

    /// Its next sample, everything as loud as `volume`.
    fn next(&mut self, volume: f32, waits: bool) -> [f32; 2] {
        let mut next = self.reel.next(waits);
        let volume = if self.ends { 0.0 } else { volume };
        for ((next, now), side) in next.iter_mut().zip(&mut self.now).zip(self.sides) {
            *now += (f32::from(side) / 256.0 * volume - *now) * TURNS;
            *next *= *now;
        }
        next
    }

    fn is_over(&self) -> bool {
        let silent = self.now.iter().all(|&n| n < 1.0 / 1024.0);
        !self.reel.stands() || self.reel.tape.as_ref().is_some_and(|t| !t.running) || (self.ends && silent)
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct Brought {
    /// The second is None too where the battles go on with the place's.
    music: [Option<Reel>; 2],
    through: bool,
    /// How far each part has come in, and how loud that makes it.
    come: [f32; 2],
    level: [f32; 2],
    /// Which sequencers are not heard for it.
    hushed: [bool; 2],
    lasting: Vec<Sound>,
    once: Vec<Sound>,
    /// How loud the player has the sound effects, and how loud that leaves
    /// what goes on and on.
    effects: f32,
    lasts: f32,
}

impl Brought {
    pub(crate) fn order(&mut self, order: Order, from: Option<&Arc<Recordings>>) {
        match order {
            Order::Music([place, battle]) => {
                self.through = place.is_some() && place == battle;
                let wanted = [place, battle.filter(|_| !self.through)];
                for (reel, name) in self.music.iter_mut().zip(wanted) {
                    if reel.as_ref().map(|r| &r.name) != name.as_ref() {
                        *reel = name.map(|n| Reel::new(&n, true, from));
                    }
                }
            }
            Order::Lasting(all) => {
                for s in &mut self.lasting {
                    let sides = all.iter().find(|(name, _)| *name == s.reel.name).map(|(_, sides)| *sides);
                    s.ends = sides.is_none();
                    s.sides = sides.unwrap_or(s.sides);
                }
                let new = all.iter().filter(|(name, _)| !self.lasting.iter().any(|s| s.reel.name == *name));
                let new: Vec<_> = new.map(|(name, sides)| Sound::new(name, *sides, true, from)).collect();
                self.lasting.extend(new);
            }
            Order::Once(name, sides) => {
                if self.once.len() == ONCE {
                    self.once.remove(0);
                }
                let mut sound = Sound::new(&name, sides, false, from);
                sound.now = sides.map(|s| f32::from(s) / 256.0 * self.effects);
                self.once.push(sound);
            }
            Order::Stop(name) => {
                let named = self.once.iter_mut().filter(|s| s.reel.name.eq_ignore_ascii_case(&name));
                named.for_each(|s| s.ends = true);
            }
        }
    }

    /// The recordings are `from` here from now on.
    pub(crate) fn set(&mut self, from: Option<&Arc<Recordings>>) {
        let sounds = self.lasting.iter_mut().chain(&mut self.once).map(|s| &mut s.reel);
        self.music.iter_mut().flatten().chain(sounds).for_each(|r| r.find(from));
    }

    /// The game has silenced all it plays.
    pub(crate) fn all_off(&mut self) {
        self.once.clear();
    }

    fn stands(&self, part: Part) -> bool {
        let n = if part == Part::Battle && !self.through { 1 } else { 0 };
        self.music[n].as_ref().is_some_and(Reel::stands)
    }

    fn heard(&self, part: Part, s: &Stage) -> Heard {
        let battle = s.fight && self.stands(Part::Battle);
        let turn = battle == (part == Part::Battle);
        let plays = if s.battles { s.plays[part as usize] } else { s.plays[0].max(s.plays[1]) };
        match plays {
            Some(volume) if s.battles => Heard::AsTheGames(volume),
            Some(volume) => Heard::InTurn(volume, turn),
            None if s.has_music || (s.battles && part == Part::Battle) => Heard::Waits,
            // A place that is silent, or has nothing but its wind.
            None => Heard::InTurn(s.music, s.here && s.begun && !s.riding && turn && !(s.battles && s.fight)),
        }
    }

    /// One tick, the game's music as in `s`.
    pub(crate) fn tick(&mut self, s: &Stage) {
        self.effects = s.effects as f32 / 256.0;
        self.lasts = if s.here { self.effects } else { 0.0 };
        self.lasting.retain(|s| !s.ends || !s.is_over());
        self.once.retain(|s| !s.is_over());
        self.music_tick(s);
        let sounds = self.lasting.iter_mut().chain(&mut self.once).map(|s| &mut s.reel);
        for r in self.music.iter_mut().flatten().chain(sounds) {
            r.at = r.tape.as_ref().map_or(r.at, |t| t.at);
        }
    }

    fn music_tick(&mut self, s: &Stage) {
        if self.music.iter().all(Option::is_none) {
            (self.come, self.level, self.hushed) = Default::default();
            return;
        }
        let at_once = self.come == [0.0; 2];
        let heard = PARTS.map(|p| self.heard(p, s));
        let mut runs = [false; 2];
        for (n, heard) in heard.into_iter().enumerate() {
            let (come, volume) = match heard {
                Heard::AsTheGames(volume) => (1.0, volume),
                Heard::InTurn(volume, true) if at_once => (1.0, volume),
                Heard::InTurn(volume, true) => (self.come[n] + COMES, volume),
                Heard::InTurn(volume, false) => (self.come[n] - COMES, volume),
                Heard::Waits => (0.0, 0),
            };
            self.come[n] = come.clamp(0.0, 1.0);
            self.level[n] = self.come[n] * volume as f32 / 256.0;
            runs[n] = self.come[n] > 0.0;
        }
        if self.through {
            self.level = [self.level.iter().sum::<f32>().min(1.0), 0.0];
            runs = [runs[0] || runs[1], false];
        }
        if let Some(battle) = self.music[1].as_mut().filter(|r| runs[1] && !r.runs) {
            battle.rewind();
        }
        for (reel, runs) in self.music.iter_mut().zip(runs) {
            reel.iter_mut().for_each(|r| r.runs = runs);
        }
        let [place, battle] = PARTS.map(|p| self.stands(p));
        self.hushed = if s.battles { [place, battle] } else { [place || (s.fight && battle); 2] };
    }

    /// Whether sequencer `n` is not heard, a mod's music being there for it.
    pub(crate) fn hushes(&self, n: usize) -> bool {
        self.hushed.get(n).is_some_and(|&h| h)
    }

    /// The next sample of all of them.
    pub(crate) fn sample(&mut self, waits: bool) -> [f32; 2] {
        let mut out = [0.0; 2];
        for (reel, level) in self.music.iter_mut().zip(self.level) {
            if let Some(reel) = reel {
                let next = reel.next(waits);
                out = [out[0] + next[0] * level, out[1] + next[1] * level];
            }
        }
        let lasting = self.lasting.iter_mut().map(|s| (s, self.lasts));
        for (sound, volume) in lasting.chain(self.once.iter_mut().map(|s| (s, self.effects))) {
            let next = sound.next(volume, waits);
            out = [out[0] + next[0], out[1] + next[1]];
        }
        out
    }
}
