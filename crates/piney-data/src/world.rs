//! The World's fixed sets: its five servers and its five root towns. The
//! game numbers them (a server 0-4 in `EVENTAREA_INFO +0x10`, a town type in
//! `ccScene`); their data (the servers' symbols, the towns' names) are
//! methods generated in `crate::tables`.

/// A server of The World, by the game's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Server {
    Delta,
    Theta,
    Lambda,
    Sigma,
    Omega,
}

impl Server {
    pub const ALL: [Server; 5] = [Server::Delta, Server::Theta, Server::Lambda, Server::Sigma, Server::Omega];

    /// The server the game's number names (0 Delta .. 4 Omega).
    pub fn from_index(n: i32) -> Option<Server> {
        Self::ALL.get(usize::try_from(n).ok()?).copied()
    }
}

/// A root town, by the game's town type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Town {
    MacAnu,
    DunLoireag,
    CarminaGadelica,
    FortOuph,
    LiaFail,
}

impl Town {
    pub const ALL: [Town; 5] = [Town::MacAnu, Town::DunLoireag, Town::CarminaGadelica, Town::FortOuph, Town::LiaFail];

    /// The town the game's town type names (0 Mac Anu .. 4 Lia Fail).
    pub fn from_index(n: i32) -> Option<Town> {
        Self::ALL.get(usize::try_from(n).ok()?).copied()
    }
}

/// The fifty walking PCs `ccRegisterRandomNpc` (INF main 0x001b7660, MUT
/// 0x001ccdf0) draws a root town's from, by `npcTbl` id: row `r` of its
/// draw is id `30 + r`. The trading PCs (66-79) are among them.
pub const WALKING_PCS: std::ops::Range<i32> = 30..80;

/// From Mutation on, the event each of `ccRegisterRandomNpc`'s rows past
/// the fifty waits for (`walk_extra_rows`' order; `eventFlag[n]` done, the
/// `ld` at saveData +0x5e58, +0x6028, +0x5ed0): 300 for PCs 180, 181
/// and 183, 358 for 182, 315 for 120 and 121.
pub const EXTRA_WALKER_EVENTS: [usize; 6] = [300, 300, 300, 358, 315, 315];

/// The grown Grunty `ccSetChibiGuso` (gcmn 0x0050f0b0) places in town
/// `town` for the kind in slot `kind` (0-2) of the town's record: slot 0
/// is `npcTbl` row 145 in any town, slots 1 and 2 rows `144 + 2 town` and
/// `145 + 2 town` in towns 1-4.
pub fn grown_grunty(kind: usize, town: i32) -> Option<i32> {
    match (kind, town) {
        (0, _) => Some(145),
        (1, 1..=4) => Some(144 + 2 * town),
        (2, 1..=4) => Some(145 + 2 * town),
        _ => None,
    }
}

/// Where `ccGame::ChangeScene(a, t, fd, d, f, b)` goes: each of the scene's
/// fields, set when -1 or more and kept below that.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneTarget {
    pub area: i32,
    pub town: i32,
    pub field: i32,
    pub dungeon: i32,
    pub floor: i32,
    pub block: i32,
}

impl SceneTarget {
    /// A Root Town: area 0, no field, dungeon, floor or block.
    pub fn town(town: i32) -> Self {
        SceneTarget { area: 0, town, field: -1, dungeon: -1, floor: -1, block: -1 }
    }

    /// A field of town `town`'s server: area 1, no dungeon, floor or block.
    pub fn field(town: i32, field: i32) -> Self {
        SceneTarget { area: 1, town, field, dungeon: -1, floor: -1, block: -1 }
    }
}
