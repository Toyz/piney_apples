//! .hack//Infection's combat, from `GCMN.PRG`, as logic: the rules (`common.cpp`,
//! `skill.cpp`, `useitem.cpp`, the AI in `personal.cpp` and `enemy.cpp`) and the
//! motion layer that carries them on the field (entries and magic circles, the
//! enemies, Kite, the party members, following, path finding). Nothing here
//! draws: the world's queries go through [`world::World`], and what shows or
//! sounds comes back as outputs in the game's order. Each function is checked
//! against the game's code by `tools/test_battle_*_rs.py`. Addresses are gcmn's
//! unless marked main; docs/engine/battle.md has the rules and the frame order.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod boss;
pub mod camera;
pub mod chara;
pub mod enemy;
pub mod event;
pub mod evparty;
pub mod geom;
pub mod gimmick;
pub mod harm;
pub mod heal;
pub mod marker;
pub mod might;
pub mod pace;
pub mod param;
pub mod party;
pub mod rand;
pub mod rules;
pub mod scene;
pub mod tables;
pub mod world;

pub use chara::{Body, Char, Env, Foe};
pub use event::{Event, Events, Who};
pub use rand::{Genrand, Rand, Rng};
pub use scene::Scene;
pub use tables::Tables;
