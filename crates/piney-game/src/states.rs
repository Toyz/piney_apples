//! Not the game's: save states. A state is the whole running game between
//! two frames ([`Snapshot`]): the session ([`SessionState`]: the stage and
//! its scene, the event task, the carry, the title's and the desktop's
//! modes), the pad as `ccPad` last read it, the motors' queue, the frame
//! count, the picture last drawn and the sound engine at the sample it had
//! reached. Restoring one makes the next frame the one that followed it, so
//! play goes on frame for frame as it would have. Taking one changes
//! nothing: the game never sees it.

use piney_audio::{Audio, AudioState};
use piney_draw::Frame;
use piney_input::Pad;
use piney_input::actuator::Actuator;

use crate::mode::Mode;
use crate::session::SessionState;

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
        let session = self.mode.session()?.snapshot();
        Some(Snapshot {
            session,
            pad: *self.pad,
            actuator: self.actuator.clone(),
            frame_no: *self.frame_no,
            display_offset: *self.display_offset,
            picture: picture.cloned(),
            audio: self.audio.map(Audio::snapshot),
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
            a.restore(state)?;
        }
        *self.pad = pad;
        *self.actuator = actuator;
        *self.frame_no = frame_no;
        *self.display_offset = display_offset;
        Ok(picture)
    }
}

#[cfg(test)]
pub(crate) mod tests;
