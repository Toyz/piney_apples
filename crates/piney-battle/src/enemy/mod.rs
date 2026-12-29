//! The enemies (`ccEnemy`, `enemy.cpp` and `enemy1.cpp` - `enemyZ.cpp`):
//! how they appear ([`entry`]: the entry control and the magic portal),
//! their races' constructors ([`races`]) and the blocks those point at
//! ([`blocks`]), their decisions ([`ai`]), movement and frame ([`motion`]),
//! and what they carry: the fire breath ([`breath`]) and the weapon trails
//! ([`weapon`]).

pub mod ai;
pub mod blocks;
pub mod breath;
pub mod entry;
pub mod motion;
pub mod own;
pub mod races;
pub mod weapon;
