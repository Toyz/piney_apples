//! A PSS movie on the screen as the game plays one (`ccDecodeMpeg`): the
//! title's logos and opening, and the launcher's logos.

use std::path::Path;

use piney_data::keyed::{Disc, OwnKey, Source};
use piney_data::pcm::Pcm;
use piney_data::save::SaveData;
use piney_input::{Buttons, Pad};
use piney_mpeg::movie::{Movie, VBLANKS_PER_PICTURE};
use piney_render::Frame;

use crate::mode::Event;

/// A PSS movie as `ccDecodeMpeg` plays it: each picture shown for two
/// frames, the sound started with the first; OK, cancel or START stops it
/// once twelve pictures are decoded. A state on disk holds where it is
/// ([`At`]) and a load opens it again and seeks to that picture.
#[derive(Clone)]
pub struct Playing {
    at: At,
    movie: Movie,
    /// The picture on screen.
    frame: Frame,
}

/// Where a movie is: its disc path, the pictures taken from its decoder
/// since it opened (the first with it), and the frames the last has been
/// up. The decoder, its reference pictures and the picture on screen are
/// a function of these and the disc.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct At {
    path: String,
    pictures: u32,
    shown: u32,
}

impl At {
    /// For the save states' tests: the picture on screen up a frame less
    /// or more ([`VBLANKS_PER_PICTURE`] is two).
    #[cfg(test)]
    pub(crate) fn perturb(&mut self) {
        self.shown = VBLANKS_PER_PICTURE + 1 - self.shown.min(VBLANKS_PER_PICTURE);
    }
}

impl Disc for Playing {
    type Key = At;

    /// The movie opened as [`Playing::open`] opens it, its sound taken
    /// (the sound engine holds it), and sought to picture `at.pictures`
    /// ([`Movie::seek`]): the pictures before it are not made.
    fn build(at: &At, from: &Source<'_>) -> piney_data::Result<Playing> {
        let mut movie = Movie::open(&mut from.open_disc()?, &at.path)?;
        let _ = movie.take_audio();
        let last =
            at.pictures.checked_sub(1).ok_or_else(|| piney_data::Error::Format("a movie at no picture".into()))?;
        movie.seek(last)?;
        let frame = match movie.next_picture()? {
            Some(p) => piney_mpeg::movie::draw(&p),
            // An empty movie shows a blank first frame, then ends.
            None if last == 0 => Frame::new(),
            None => return Err(piney_data::Error::Format(format!("{} ends before picture {}", at.path, last + 1))),
        };
        Ok(Playing { at: at.clone(), movie, frame })
    }
}

impl OwnKey for Playing {
    fn own_key(&self) -> &At {
        &self.at
    }
}

impl serde::Serialize for Playing {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        piney_data::keyed::by_key::serialize(self, s)
    }
}

impl<'de> serde::Deserialize<'de> for Playing {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        piney_data::keyed::by_key::deserialize(d)
    }
}

/// How a frame of a movie went.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum Played {
    Showing(Frame),
    Ended,
    Skipped,
}

impl Playing {
    pub fn open(iso: &Path, path: &str, audio: bool, events: &mut Vec<Event>) -> Result<Playing, String> {
        let mut disc = crate::open_disc(iso).map_err(|e| format!("{}: {e}", iso.display()))?;
        let mut movie = Movie::open(&mut disc, path).map_err(|e| format!("{path}: {e}"))?;
        let first = movie.next_frame().map_err(|e| format!("{path}: {e}"))?.unwrap_or_else(Frame::new);
        if let Some(a) = movie.take_audio().filter(|_| audio) {
            events.push(Event::MovieAudio(Pcm::movie(path, a.samples)));
        }
        Ok(Playing { at: At { path: path.to_string(), pictures: 1, shown: 0 }, movie, frame: first })
    }

    /// The picture on screen.
    pub fn frame(&self) -> &Frame {
        &self.frame
    }

    /// Where it is, for a check to move.
    #[cfg(test)]
    pub(crate) fn at_mut(&mut self) -> &mut At {
        &mut self.at
    }

    /// A frame, OK and cancel as the save assigns them.
    pub fn step(&mut self, pad: &Pad, save: &SaveData) -> Played {
        let stop = u32::from(save.assign_pad_ok()) | u32::from(save.assign_pad_cancel()) | Buttons::START.bits();
        self.step_stopped_by(pad, stop)
    }

    /// A frame, the buttons in `stop` stopping it.
    pub fn step_stopped_by(&mut self, pad: &Pad, stop: u32) -> Played {
        if pad.push.bits() & stop != 0 && self.movie.skippable() {
            return Played::Skipped;
        }
        if self.at.shown == VBLANKS_PER_PICTURE {
            self.at.shown = 0;
            self.at.pictures += 1;
            match self.movie.next_frame() {
                Ok(Some(f)) => self.frame = f,
                Ok(None) => return Played::Ended,
                Err(e) => {
                    tracing::warn!("movie: {e}");
                    return Played::Ended;
                }
            }
        }
        self.at.shown += 1;
        Played::Showing(self.frame.clone())
    }
}
