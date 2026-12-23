//! The pad as the desktop's tasks read it each frame: held, pushed,
//! released and repeating bits, with OK and cancel as the save assigns
//! them (`AssignPadOk`, `AssignPadCancel`).

use piney_data::volume::{Revision, Volume};
use piney_input::Pad;
use piney_input::repeat::Edges;

use crate::save::SaveState;

/// Whether the desktop's tests that ask for `CheckMenuType() == -1` pass,
/// with `idle` its answer: Japan's first two volumes never ask.
pub fn menu_free(volume: Volume, idle: bool) -> bool {
    idle || volume.revision() < Revision::Inf
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Keys {
    pub direct: u32,
    pub push: u32,
    pub unpush: u32,
    pub repeat: u32,
    pub ok: u32,
    pub cancel: u32,
    /// `push` still, in the keys [`Keys::asked`] answers.
    pub any_push: u32,
    /// `CheckMenuType()` is -1: no menu is up, opening or closing.
    pub menu_free: bool,
}

impl Keys {
    pub fn of(pad: &Pad, save: &SaveState) -> Keys {
        Keys {
            direct: pad.direct.bits(),
            push: pad.push.bits(),
            unpush: pad.unpush.bits(),
            repeat: pad.repeat.bits(),
            ok: save.ok(),
            cancel: save.cancel(),
            any_push: pad.push.bits(),
            menu_free: true,
        }
    }

    /// The keys as a test that asks for `CheckMenuType() == -1` beside them
    /// reads them: none pushed, released or repeating while a menu goes.
    /// What is held (`direct`) no screen asks it for.
    pub fn asked(self) -> Keys {
        if self.menu_free { self } else { Keys { push: 0, unpush: 0, repeat: 0, ..self } }
    }

    /// A probe's pad words: direct, push, unpush, repeat.
    pub fn probe(pad: [u32; 4], save: &SaveState) -> Keys {
        let [direct, push, unpush, repeat] = pad;
        Keys { direct, push, unpush, repeat, ok: save.ok(), cancel: save.cancel(), any_push: push, menu_free: true }
    }
}

impl Edges for Keys {
    fn push(&self) -> u32 {
        self.push
    }
    fn unpush(&self) -> u32 {
        self.unpush
    }
    fn repeat(&self) -> u32 {
        self.repeat
    }
}
