//! The rules that come with the port, each off or on by its own default
//! and its own Settings row.

pub mod dungeons_remember;
pub mod fortune_wire;
pub mod glows_fade;
pub mod old_worlds;
pub mod upgrade_hints;

use crate::Rule;

/// The bundled rules, in the order hooks reach them.
pub static ALL: [&dyn Rule; 5] = [
    &dungeons_remember::DungeonsRemember,
    &old_worlds::OldWorlds,
    &fortune_wire::FortuneWire,
    &glows_fade::GlowsFade,
    &upgrade_hints::UpgradeHints,
];
