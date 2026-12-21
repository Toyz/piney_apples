//! Kite's acts and the animation of each (`playerAnimTbl`, gcmn
//! 0x006f0560). His `ccPlayer::AnimCtrl` is the battle's
//! (`piney_battle::party::kite`), in every area.

use piney_data::names;

/// `playerAnimTbl`: the animation of each act (26 entries of 21 bytes).
pub const PLAYER_ANIM_TBL: [&str; 26] = [
    names::ANM_CTU1NUT0,
    names::ANM_CTU1NUT1,
    names::ANM_CTU1NUT2,
    names::ANM_CTU1NUT3,
    names::ANM_CTU1NUT4,
    names::ANM_CTU1RUN0,
    names::ANM_CTU1WAL0,
    names::ANM_CTU1DMG0,
    names::ANM_CTU1DMG1,
    names::ANM_CTU1DWN0,
    names::ANM_CTU1DWN0,
    names::ANM_CTU1NUT2,
    names::ANM_CTU1NUT2,
    names::ANM_CTU1NUT2,
    names::ANM_CTU1NUT2,
    names::ANM_CTU1ATC0,
    names::ANM_CTU1ATC1,
    names::ANM_CTU1MAG0,
    names::ANM_CTU1MAG1,
    names::ANM_CTU1SKI2,
    names::ANM_CTU1SKI3,
    names::ANM_CTU1SKI4,
    names::ANM_CTU1NUT2,
    names::ANM_CTU1NUT2,
    names::ANM_CTU1HAC4B,
    names::ANM_CTU1ATC0,
];

/// The acts the town reaches.
pub mod act {
    /// Field idle (`nut0`).
    pub const IDLE_FIELD: i16 = 0;
    pub const FIDGET_FIELD: i16 = 1;
    /// Town idle (`nut2`, looping).
    pub const IDLE: i16 = 2;
    /// The fidget after 451 frames standing (`nut3`, once), then `nut4`.
    pub const FIDGET: i16 = 3;
    pub const FIDGET_LOOP: i16 = 4;
    pub const RUN: i16 = 5;
    pub const WALK: i16 = 6;
    /// Leaving through a gate (`ccSpcChar::TransferOut`): `nut2` with the
    /// fade-out, then out of sight.
    pub const LEAVE: i16 = 12;
    /// Arriving at a town or gate: `nut2` with the fade-in.
    pub const ARRIVE: i16 = 13;
    /// Out of sight (`SetBootStatus` bit 1, the departure's end).
    pub const HIDDEN: i16 = 14;
}
