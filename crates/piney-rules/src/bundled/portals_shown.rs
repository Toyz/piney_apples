//! "Portals shown": a field's map shows its magic portals whether or not a
//! Fairy's Orb was spent on the area - the consumable reveal
//! (`WORLD::ShowMap`'s `mapFlag`, the one kind of map content the game
//! gates) answered always. The portals were never hidden from the world,
//! only from the map, so the rule tells the player nothing he could not
//! see by walking the field; what it costs is the orb's place in the
//! economy, which is why it is off by default. It listens to the map being
//! drawn and answers with the reveal, every frame; it keeps no state.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind};
use crate::{Cx, Manifest, Rule};

pub const ID: &str = "portals_shown";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Portals shown",
    about: "a field's map shows its magic portals without a Fairy's Orb",
    on_by_default: false,
    carries: false,
    hooks: &[HookKind::MapDrawn],
    settings: &[],
};

pub struct PortalsShown;

impl Rule for PortalsShown {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::MapDrawn(_) if cx.on => vec![Action::Reveal],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Book, Config, Volume};

    /// What the rules answer the field's map being drawn with two portals
    /// left out, with the rule's `lines` given.
    fn answered(lines: &[&str]) -> Vec<Action> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule portals_shown {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::MapDrawn), lines.contains(&"on"), "reached when on only");
        let drawn = crate::hook::MapDrawn { portals: vec![[100, 200], [300, 400]] };
        book.hook(Volume::Inf, &Hook::MapDrawn(drawn), &mut piney_data::save::SaveData::new())
    }

    #[test]
    fn the_map_drawn_is_answered_with_the_reveal() {
        assert_eq!(answered(&["on"]), vec![Action::Reveal], "on: show it anyway");
        assert!(answered(&[]).is_empty(), "off by default, the PS2's game");
    }
}
