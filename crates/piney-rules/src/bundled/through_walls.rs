//! "Walk through walls" (issue #96): no wall stops Kite. He stays on the
//! ground, and at the height he had where there is none.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind};
use crate::{Cx, Manifest, Rule};

pub const ID: &str = "through_walls";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Walk through walls",
    about: "No wall stops Kite, in towns, fields and dungeons",
    on_by_default: false,
    cheat: true,
    carries: false,
    hooks: &[HookKind::WallMet],
    settings: &[],
};

pub struct ThroughWalls;

impl Rule for ThroughWalls {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::WallMet(_) if cx.on => vec![Action::Pass],
            _ => Vec::new(),
        }
    }
}
