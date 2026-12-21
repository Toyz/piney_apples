//! The battle rules (`common.cpp`, `skill.cpp`, `useitem.cpp`): affects
//! ([`affect`]), hit and damage ([`damage`]), skills' meaning ([`skill`])
//! and life ([`flow`]), items ([`item`]), rewards ([`exp`]), Data Drain
//! ([`drain`]), the Spring of Myst ([`spring`]) and what a scene's set-up
//! puts back in the save ([`restock`]).

pub mod affect;
pub mod damage;
pub mod drain;
pub mod exp;
pub mod flow;
pub mod item;
pub mod restock;
pub mod skill;
pub mod spring;

use crate::chara::Env;
use crate::event::Events;
use crate::rand::Rng;
use crate::scene::Scene;
use crate::tables::Tables;

/// What a rule call on the scene works with: the tables, the scene,
/// newlib's `rand()`, the frame's environment and the events it raises.
pub struct BattleCx<'a> {
    pub t: &'a Tables,
    pub scene: &'a mut Scene,
    pub rng: &'a mut dyn Rng,
    pub env: &'a Env,
    pub ev: &'a mut Events,
}

impl BattleCx<'_> {
    /// The same context for a nested call.
    pub fn reborrow(&mut self) -> BattleCx<'_> {
        BattleCx { t: self.t, scene: self.scene, rng: self.rng, env: self.env, ev: self.ev }
    }
}
