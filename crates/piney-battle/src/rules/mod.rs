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
