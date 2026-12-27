//! "Portals shown": a field's map shows its magic portals without a Fairy's
//! Orb spent on the area; by its setting `dungeons`, a dungeon's map those of
//! the rooms not entered yet too. The portals stand in the open, so a field's
//! are nothing a walk would not find: what the rule costs is the orb's place
//! in the economy. Off, the maps are the game's.

use crate::action::Action;
use crate::book::State;
use crate::hook::{Hook, HookKind, Map, Mark, Object};
use crate::{Cx, Kind, Manifest, Rule, Setting};

pub const ID: &str = "portals_shown";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Portals shown",
    about: "a field's map shows its magic portals without a Fairy's Orb",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::MapDrawn],
    settings: &[Setting {
        name: "dungeons",
        label: "In dungeons too",
        help: "a dungeon's map shows the portals of the floor's rooms you have not entered yet",
        kind: Kind::Switch(false),
    }],
};

pub struct PortalsShown;

impl Rule for PortalsShown {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::MapDrawn(drawn) if cx.on && (drawn.map != Map::Dungeon || cx.switch("dungeons")) => (0..)
                .zip(&drawn.hidden)
                .filter(|(_, mark)| matches!(mark, Mark::Thing(t) if t.object == Object::Portal))
                .map(|(place, _)| Action::Reveal(place))
                .collect(),
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{MapDrawn, Thing};
    use crate::{Book, Config, Volume};

    /// What the rules answer a map that leaves out a box, a portal, the
    /// stairs down and another portal, with the rule's `lines` given.
    fn answered(map: Map, lines: &[&str]) -> Vec<Action> {
        let (mut book, mut config) = (Book::default(), Config::default());
        for l in lines {
            config.apply_line(&format!("rule portals_shown {l}")).unwrap();
        }
        book.configure(&config);
        assert_eq!(book.listening(HookKind::MapDrawn), lines.contains(&"on"), "off by default");
        let thing = |object, row| Mark::Thing(Thing { object, row, floor: 0, block: 3, at: [0; 2] });
        let hidden =
            vec![thing(Object::Gimmick, 0), thing(Object::Portal, 15), Mark::StairsDown, thing(Object::Portal, 2)];
        let hook = Hook::MapDrawn(MapDrawn { map, hidden });
        book.hook(Volume::Inf, &hook, &mut piney_data::save::SaveData::new())
    }

    #[test]
    fn the_portals_alone_are_revealed() {
        let portals = vec![Action::Reveal(1), Action::Reveal(3)];
        assert_eq!(answered(Map::Field, &["on"]), portals);
        assert_eq!(answered(Map::Field, &[]), []);
    }

    #[test]
    fn a_dungeon_s_portals_only_when_asked_for() {
        assert_eq!(answered(Map::Dungeon, &["on"]), []);
        assert_eq!(answered(Map::Dungeon, &["on", "dungeons on"]).len(), 2);
    }
}
