//! Not the game's: everybody and everything with a body in a place, and which of
//! them is seen at a place of the picture, for the toolset
//! (docs/port/toolset.md).

use glam::{Vec2, Vec3};
use piney_rules::hook::Target;
use piney_rules::put::Solid;

use super::people::Person;
use super::{CharId, World};
use crate::ee;
use crate::eye::{self, Seen};
use crate::systems::npcs::Npcs;

/// One who is there, or a thing.
#[derive(Clone, Debug, PartialEq)]
pub struct Stood {
    pub who: CharId,
    /// What they are to a rule.
    pub target: Target,
    /// The name the player sees, as the disc's texts are written.
    pub name: Vec<u8>,
    /// Where their feet are, beside the eye.
    pub at: Vec3,
    /// How far they go from their middle, and how high.
    pub width: f32,
    pub height: f32,
}

/// What is seen at a place of the picture.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointed {
    /// The point of something solid.
    pub seen: Option<Seen>,
    /// Who is before it, or whose it is.
    pub whom: Option<Stood>,
    /// Whether they are before it.
    pub before: bool,
}

impl World {
    /// The party, the foes, a field's things, the people of the place and what the
    /// rules have put there.
    pub fn stood(&self) -> Vec<Stood> {
        let scene = &self.combat.scene;
        let fights = scene.pc_list.iter().chain(&scene.ene_list).chain(&scene.obj_list);
        let people = self.cast.npcs().into_iter().flat_map(Npcs::ids).map(CharId::Npc);
        let mut things = Vec::new();
        self.cast.cmnds(self.player().pos(), &mut things);
        let things = things.iter().map(|c| c.who).filter(|who| matches!(who, CharId::Object(_)));
        let all = fights.map(|&i| self.combat.char_id(i)).chain(people).chain(things);
        // Whom an event hides is off the game's lists; a rule's own need not be
        // on them to be there.
        let there = |who: &CharId| self.listed(*who) || matches!(who, CharId::Npc(id) if self.person(*id).is_some());
        all.filter(there).filter_map(|who| self.stood_as(who)).collect()
    }

    fn stood_as(&self, who: CharId) -> Option<Stood> {
        let (at, height) = self.char_place(who)?;
        let at = self.beside(at, eye::raw(self.eye().at));
        let width = match who {
            CharId::Npc(id) => {
                let around = self.person(id).and_then(|p| p.solid).and_then(|s| match s {
                    Solid::Round(r) => Some(r as f32),
                    Solid::Shaped => None,
                });
                around.unwrap_or(ee::f(self.cast.npcs()?.get(id)?.core().ch.width))
            }
            _ => self.scene_index(who).map_or(THING, |i| ee::f(self.combat.scene.chars[i].base().width)),
        };
        let name = self.char_info(who).map(|c| c.name).unwrap_or_default();
        Some(Stood { who, target: self.rules_target(who), name, at: eye::point(at), width, height: ee::f(height) })
    }

    /// What is seen at `at` of the last frame's 512 by 448.
    pub fn pointed_at(&self, at: Vec2) -> Pointed {
        let from = self.eye();
        let way = eye::through(&from, crate::draw::screen(&self.camera.world_screen), at);
        let seen = eye::met(from.at, way, &self.area.core().hits.faces(from.at));
        let far = seen.map_or(f32::MAX, |s| s.at.distance(from.at));
        let shows = |s: &Stood| match s.who {
            CharId::Npc(id) => self.person(id).is_none_or(Person::seen_there),
            _ => true,
        };
        let all = self.stood().into_iter().filter(shows);
        let of = |s: Stood| Some((eye::upright(from.at, way, s.at, [s.width, s.height]).filter(|by| *by < far)?, s));
        let nearest = all.filter_map(of).min_by(|a, b| a.0.total_cmp(&b.0));
        let owner = || self.stood_as(CharId::Npc(seen?.face.whose?.try_into().ok()?));
        Pointed { seen, before: nearest.is_some(), whom: nearest.map(|n| n.1).or_else(owner) }
    }
}

/// How wide a thing of a town's own is taken for: its Chaos Gate.
const THING: f32 = 120.0;
