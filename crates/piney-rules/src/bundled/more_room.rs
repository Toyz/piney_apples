//! "More room at Elf's Haven" (issue #92): more kinds of item kept there than
//! the 99 a PS2 save has places for. The port keeps what is past them with
//! the save ([`crate::haven`]); the rule says only how much room there is.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind};
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "more_room";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "More room at Elf's Haven",
    about: "it keeps more kinds of item than 99; a PS2 save taken from the port has the first 99 of them",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::StorageListed],
    settings: &[Setting {
        name: "kinds",
        label: "Kinds of item",
        help: "how many it has room for, up to 99 of each as before",
        kind: Kind::Number { default: 300, from: 150, to: 950, step: 50 },
    }],
};

pub struct MoreRoom;

impl Rule for MoreRoom {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::StorageListed(_) if cx.on => vec![Action::Room(cx.number("kinds") as i32)],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::StorageListed;
    use crate::{Book, Config, Volume};

    #[test]
    fn as_much_room_as_its_setting() {
        for (lines, want) in [(&[][..], None), (&["on"], Some(300)), (&["on", "kinds 950"], Some(950))] {
            let (mut book, mut config) = (Book::default(), Config::default());
            for l in lines {
                config.apply_line(&format!("rule more_room {l}")).unwrap();
            }
            book.configure(&config);
            assert_eq!(book.listening(HookKind::StorageListed), want.is_some());
            let hook = Hook::StorageListed(StorageListed { kept: Vec::new(), room: 99 });
            let said = book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new());
            assert_eq!(said, want.map(Action::Room).into_iter().collect::<Vec<_>>());
        }
    }
}
