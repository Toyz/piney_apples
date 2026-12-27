//! "Fortune Wire at hand" (issue #86): the action button on a trapped box
//! with a Fortune Wire in the bag uses the wire on it first, as the Items
//! menu would (one wire, "Disarmed trap."), instead of opening it as it is
//! and setting the trap off: the [`Hook::Operate`] hook on a trapped box. The box left is untrapped, and opening it
//! draws from the danger list, as a box disarmed by hand does. With no
//! wire the box opens as the game opens it.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, ObjectKind, Operate, Target};
use crate::{Cx, Manifest, Rule};

pub const ID: &str = "fortune_wire";

/// The Fortune Wire: tool 0.
pub const WIRE: (i32, i32) = (13, 0);

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Fortune Wire at hand",
    about: "opening a trapped chest with a Fortune Wire in the bag uses the wire first, so the trap does not go off",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Operate],
    settings: &[],
};

pub struct FortuneWire;

impl Rule for FortuneWire {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            // The port uses it only when the bag holds one.
            Hook::Operate(Operate { target: Target::Object { kind: ObjectKind::TrappedBox, .. }, .. }) if cx.on => {
                vec![Action::UseItem { cat: WIRE.0, id: WIRE.1 }]
            }
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::Trap;
    use crate::{Book, Config, Volume};

    fn operate(book: &mut Book, kind: ObjectKind) -> Vec<Action> {
        let target = Target::Object { kind, row: 1, trap: Some(Trap::PoisonGas) };
        let hook = Hook::Operate(Operate { target, menu: 0x1021 });
        book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new())
    }

    #[test]
    fn a_trapped_box_asks_for_the_wire_only_with_the_rule_on() {
        let mut book = Book::default();
        assert!(!book.listening(HookKind::Operate), "off by default");
        assert!(operate(&mut book, ObjectKind::TrappedBox).is_empty());
        let mut c = Config::default();
        c.apply_line("rule fortune_wire on").unwrap();
        book.configure(&c);
        assert!(book.listening(HookKind::Operate));
        assert_eq!(operate(&mut book, ObjectKind::TrappedBox), vec![Action::UseItem { cat: 13, id: 0 }]);
        assert!(operate(&mut book, ObjectKind::Box).is_empty(), "a plain box opens as ever");
    }
}
