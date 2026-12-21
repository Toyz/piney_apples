//! The pad as the desktop's tasks read it each frame: held, pushed,
//! released and repeating bits, with OK and cancel as the save assigns
//! them (`AssignPadOk`, `AssignPadCancel`).

use piney_input::Pad;
use piney_input::repeat::Edges;

use crate::save::SaveState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Keys {
    pub direct: u32,
    pub push: u32,
    pub unpush: u32,
    pub repeat: u32,
    pub ok: u32,
    pub cancel: u32,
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
        }
    }

    /// A probe's pad words: direct, push, unpush, repeat.
    pub fn probe(pad: [u32; 4], save: &SaveState) -> Keys {
        let [direct, push, unpush, repeat] = pad;
        Keys { direct, push, unpush, repeat, ok: save.ok(), cancel: save.cancel() }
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
