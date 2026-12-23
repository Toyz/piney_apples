//! What Outbreak and Quarantine say to a movie of the first two volumes
//! asked for with Japanese voices on: a task of its own (OUT DESKTOP.PRG
//! 0x00416040, QUA 0x00308940; Infection and Mutation have none), started by
//! `Audio_control::StartStream` with priority 2, before every other task,
//! and flag 2, so the fade menu does not put it to sleep. Three windows, one
//! after another, each until OK (`docs/engine/desktop.md`, "Audio").

use piney_data::tables::desktop;
use piney_data::tables::sjis::encode;
use piney_data::volume::Volume;
use piney_input::Pad;

use crate::draw::kanji::Names;
use crate::event::dtmenu::{DtMenu, SE_OPEN};
use crate::{Request, SaveState};

/// Each window's lines of `STR_STR_LOCK`.
const WINDOWS: [std::ops::Range<usize>; 3] = [11..13, 13..16, 16..18];

/// Frames from a window opening to its first `Check` (`Breath(5)`).
const HOLD: u8 = 5;

/// The task, from the frame after it is started.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Refusal {
    volume: Volume,
    /// The window up, none before the first frame.
    window: Option<usize>,
    /// Frames left before the window is asked.
    hold: u8,
}

impl Refusal {
    pub fn new(volume: Volume) -> Refusal {
        Refusal { volume, window: None, hold: 0 }
    }

    /// The next window opened (`ccMsg->ChangeInfo`), or the last one closed
    /// and the fade menu told (`dtMenu +0x10`). Whether there was a next.
    fn turn(&mut self, menu: &mut DtMenu, names: &Names) -> bool {
        let next = self.window.map_or(0, |w| w + 1);
        let Some(range) = WINDOWS.get(next).cloned() else {
            menu.msg.close();
            menu.extern_flag = true;
            return false;
        };
        let text: Vec<Vec<u8>> = desktop::of(self.volume).audio_lock[range].iter().map(|s| encode(s)).collect();
        menu.msg.change_info(std::array::from_fn(|i| text.get(i).map(Vec::as_slice)), names);
        (self.window, self.hold) = (Some(next), HOLD);
        true
    }

    /// A frame of the task. Whether it goes on.
    pub fn frame(&mut self, menu: &mut DtMenu, save: &SaveState, pad: &Pad, req: &mut Vec<Request>) -> bool {
        if self.window.is_none() {
            req.push(Request::Se(SE_OPEN));
            return self.turn(menu, &save.names());
        }
        self.hold = self.hold.saturating_sub(1);
        if self.hold > 0 || menu.msg.check(pad.push.bits(), pad.repeat.bits(), save.ok(), req) == 0 {
            return true;
        }
        self.turn(menu, &save.names())
    }
}
