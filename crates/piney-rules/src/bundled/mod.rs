//! The rules that come with the port, each off or on by its own default
//! and its own Settings row.

pub mod buy_back;
pub mod cleared_areas;
pub mod dungeons_remember;
pub mod experience;
pub mod fortune_wire;
pub mod glows_fade;
pub mod infection_limit;
pub mod keep_attacking;
pub mod kites_outfit;
pub mod later_drains;
pub mod later_grunties;
pub mod more_room;
pub mod old_worlds;
pub mod orb_on_arrival;
pub mod portals_shown;
pub mod protect_gauge;
pub mod quick_slots;
pub mod quiet_finds;
pub mod reply_hints;
pub mod take_the_lead;
pub mod through_walls;
pub mod unlisted_areas;
pub mod upgrade_hints;

use crate::Rule;

/// The bundled rules, in the order hooks reach them.
pub static ALL: [&dyn Rule; 23] = [
    &dungeons_remember::DungeonsRemember,
    &old_worlds::OldWorlds,
    &fortune_wire::FortuneWire,
    &glows_fade::GlowsFade,
    &upgrade_hints::UpgradeHints,
    &portals_shown::PortalsShown,
    &orb_on_arrival::OrbOnArrival,
    &infection_limit::InfectionLimit,
    &keep_attacking::KeepAttacking,
    &experience::Experience,
    &through_walls::ThroughWalls,
    &kites_outfit::KitesOutfit,
    &cleared_areas::ClearedAreas,
    &later_drains::LaterDrains,
    &unlisted_areas::UnlistedAreas,
    &later_grunties::LaterGrunties,
    &quiet_finds::QuietFinds,
    &quick_slots::QuickSlots,
    &more_room::MoreRoom,
    &buy_back::BuyBack,
    &take_the_lead::TakeTheLead,
    &protect_gauge::ProtectGauge,
    &reply_hints::ReplyHints,
];
