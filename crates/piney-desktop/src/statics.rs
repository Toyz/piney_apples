//! The draws' function statics the game keeps between scenes, typed by
//! whose they are: the executable's scrolls and minimap pulses
//! ([`ExeStatics`]), `WORLD`'s ambient drawing's counters
//! ([`AmbientStatics`]), and gcmn's `EA_moveTex` rows ([`MoveTex`]).
//! Lanes are float bits, as the game keeps them.

/// The scrolls in main's own small data: the Root Towns' `DrawBG` and
/// `Draw`, `EVENTAREAB0::DrawBG` and `EVENTAREAB8::DrawBG`, `DUNGEON`'s and
/// `WORLD`'s, 0 at power-on and never set again; and the minimaps' arrow
/// pulses ([`Pulses`]). A system names its lanes by [`ExeScroll`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ExeStatics {
    /// `ROOTTOWN01::DrawBG`'s `v$1334`, `Draw`'s `u$1841`.
    pub town01_bg: [u32; 2],
    pub town01_water: u32,
    /// `ROOTTOWN02`'s `v$1346` (two) and `v2$1347`, `u$1777`.
    pub town02_bg: [u32; 3],
    pub town02_water: u32,
    /// `ROOTTOWN03`'s `v$1474`, `u$1875`.
    pub town03_bg: [u32; 2],
    pub town03_water: u32,
    /// `ROOTTOWN04`'s `v$1269`; `ROOTTOWN05`'s `v$1244` (two) and
    /// `v2$1245`; Quarantine's `ROOTTOWN06`'s three.
    pub town04_bg: [u32; 2],
    pub town05_bg: [u32; 3],
    pub town06_bg: [u32; 3],
    /// `EVENTAREAB0::DrawBG`'s `v$1597`.
    pub arena_bg: u32,
    /// `EVENTAREAB8::DrawBG`'s `v` (MUT gp 0x0038ba78) and its first-use
    /// flag (0x0038ba7c): the first call sets `v` to 1.0.
    pub disc_bg: u32,
    pub disc_bg_used: bool,
    /// `DUNGEON::DrawWater`'s `u$8862`, `DrawBG`'s `v$8917`.
    pub dungeon_water: u32,
    pub dungeon_lake: u32,
    /// `WORLD::DrawBG`'s sky `v$4519` (0 on its first use, `init$4520`)
    /// and its layers' turns `rot2$4526.z`, `rot3$4527.z`.
    pub world_bg: u32,
    pub world_bg_turn: [u32; 2],
    /// `WORLD::Draw`'s lake scrolls, `u$4930` and `v$4933`.
    pub world_lake: [u32; 2],
    pub pulses: Pulses,
}

/// The minimaps' arrow pulses, `ccRotate`'s angles: `ROOTTOWN01`-`05`'s
/// `DrawMap` `r$1560`, `r$1488`, `r$1569`, `r$1407`, `r$1313` (INF
/// 0x00378b4c-0x00378ba0) by town, `WORLD::DrawMiniMap`'s `r$3072`
/// (0x00378d04) and `DUNGEON::DrawMap`'s `r$8238` (0x00378d78).
/// Infection's and Mutation's first call sets each to 0 (`init$1561` ..),
/// as it loads. Quarantine's sixth town has none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Pulses {
    pub towns: [u32; 5],
    pub world: u32,
    pub dungeon: u32,
}

/// Whose scroll lanes in [`ExeStatics`] a map's scroll steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ExeScroll {
    Town01Bg,
    Town01Water,
    Town02Bg,
    Town02Water,
    Town03Bg,
    Town03Water,
    Town04Bg,
    Town05Bg,
    Town06Bg,
    ArenaBg,
    DiscBg,
    DungeonWater,
    DungeonLake,
    WorldBg,
    WorldLake,
}

impl ExeStatics {
    /// The lanes of `k`.
    pub fn lanes(&self, k: ExeScroll) -> &[u32] {
        use ExeScroll::*;
        match k {
            Town01Bg => &self.town01_bg,
            Town01Water => std::slice::from_ref(&self.town01_water),
            Town02Bg => &self.town02_bg,
            Town02Water => std::slice::from_ref(&self.town02_water),
            Town03Bg => &self.town03_bg,
            Town03Water => std::slice::from_ref(&self.town03_water),
            Town04Bg => &self.town04_bg,
            Town05Bg => &self.town05_bg,
            Town06Bg => &self.town06_bg,
            ArenaBg => std::slice::from_ref(&self.arena_bg),
            DiscBg => std::slice::from_ref(&self.disc_bg),
            DungeonWater => std::slice::from_ref(&self.dungeon_water),
            DungeonLake => std::slice::from_ref(&self.dungeon_lake),
            WorldBg => std::slice::from_ref(&self.world_bg),
            WorldLake => &self.world_lake,
        }
    }

    /// The lanes of `k`, to step.
    pub fn lanes_mut(&mut self, k: ExeScroll) -> &mut [u32] {
        use ExeScroll::*;
        match k {
            Town01Bg => &mut self.town01_bg,
            Town01Water => std::slice::from_mut(&mut self.town01_water),
            Town02Bg => &mut self.town02_bg,
            Town02Water => std::slice::from_mut(&mut self.town02_water),
            Town03Bg => &mut self.town03_bg,
            Town03Water => std::slice::from_mut(&mut self.town03_water),
            Town04Bg => &mut self.town04_bg,
            Town05Bg => &mut self.town05_bg,
            Town06Bg => &mut self.town06_bg,
            ArenaBg => std::slice::from_mut(&mut self.arena_bg),
            DiscBg => std::slice::from_mut(&mut self.disc_bg),
            DungeonWater => std::slice::from_mut(&mut self.dungeon_water),
            DungeonLake => std::slice::from_mut(&mut self.dungeon_lake),
            WorldBg => std::slice::from_mut(&mut self.world_bg),
            WorldLake => &mut self.world_lake,
        }
    }

    /// `k`'s statics to step: its lanes, the first-use flag of the scroll
    /// that has one (the disc's) and the turns of the one that has them
    /// (the field's sky).
    pub fn scroll_mut(&mut self, k: ExeScroll) -> ScrollMut<'_> {
        match k {
            ExeScroll::DiscBg => ScrollMut {
                lanes: std::slice::from_mut(&mut self.disc_bg),
                used: Some(&mut self.disc_bg_used),
                turns: None,
            },
            ExeScroll::WorldBg => ScrollMut {
                lanes: std::slice::from_mut(&mut self.world_bg),
                used: None,
                turns: Some(&mut self.world_bg_turn),
            },
            k => ScrollMut { lanes: self.lanes_mut(k), used: None, turns: None },
        }
    }
}

/// One scroll's statics as [`ExeStatics::scroll_mut`] lends them.
pub struct ScrollMut<'a> {
    pub lanes: &'a mut [u32],
    pub used: Option<&'a mut bool>,
    pub turns: Option<&'a mut [u32; 2]>,
}

/// `WORLD`'s ambient drawing's statics, which outlive every field:
/// `DrawRain`'s, `DrawSteam`'s counters and TOBJ's cloth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AmbientStatics {
    pub rain: RainStatics,
    pub steam: SteamStatics,
    pub cloth: ClothStatics,
}

impl AmbientStatics {
    /// As the executable starts them: the first `DrawRain` of the whole
    /// game seeds its thunder's count from `tcnt2` 750; `DrawSteam`'s
    /// `step` is 0.5; the rest 0.
    pub const POWER_ON: AmbientStatics = AmbientStatics {
        rain: RainStatics { tcnt: None, tcnt2: 750, secnt: 0, seflag: false },
        steam: SteamStatics { life: 0, sleep: 0, step: 0x3f00_0000, num: 0 },
        cloth: ClothStatics { u: 0, v: 0, shown: [0; 2] },
    };
}

/// `DrawRain`'s (main 0x00378d24-40): the thunder's countdown (None until
/// first set), its next reach, the hiss's count and flag.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RainStatics {
    pub tcnt: Option<i32>,
    pub tcnt2: i32,
    pub secnt: i32,
    pub seflag: bool,
}

/// `DrawSteam`'s in main (0x00378d5c-74): the last puff's life, the sleep,
/// `step` and the burst's count. Its `pos` is gcmn's bss (0x00730580).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SteamStatics {
    pub life: i32,
    pub sleep: i32,
    pub step: u32,
    pub num: i32,
}

impl SteamStatics {
    /// `DrawSteam(0)` (INF gcmn 0x005ad664-0x005ad678): asleep 0, `step`
    /// 0.5, no burst under way; `life` stays.
    pub fn draw_steam_0(&mut self) {
        (self.sleep, self.step, self.num) = (0, 0x3f00_0000, 0);
    }
}

/// TOBJ's cloth scrolls `u`, `v` (0x00378da0, 0x00378da8), and what the
/// last `Move` wrote into the balloon's cloths before stepping them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClothStatics {
    pub u: u32,
    pub v: u32,
    pub shown: [i32; 2],
}

/// gcmn's `EA_moveTex` tables' scrolls, each row's (u, v) as the story
/// maps' `MoveTexture` left them: `EA_moveTex02`'s two rows (gcmn
/// 0x005d1d50), `04`, `05`, `06`, and `07`'s two (0x005d2240).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MoveTex {
    pub ea02: [[u32; 2]; 2],
    pub ea04: [[u32; 2]; 1],
    pub ea05: [[u32; 2]; 1],
    pub ea06: [[u32; 2]; 1],
    pub ea07: [[u32; 2]; 2],
}

/// Which `EA_moveTex` table a story map scrolls.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MoveTexTable {
    Ea02,
    Ea04,
    Ea05,
    Ea06,
    Ea07,
}

impl MoveTex {
    /// As the file holds them: every scroll at 0.
    pub const FILE: MoveTex =
        MoveTex { ea02: [[0; 2]; 2], ea04: [[0; 2]], ea05: [[0; 2]], ea06: [[0; 2]], ea07: [[0; 2]; 2] };

    /// The rows of table `t`.
    pub fn rows(&self, t: MoveTexTable) -> &[[u32; 2]] {
        match t {
            MoveTexTable::Ea02 => &self.ea02,
            MoveTexTable::Ea04 => &self.ea04,
            MoveTexTable::Ea05 => &self.ea05,
            MoveTexTable::Ea06 => &self.ea06,
            MoveTexTable::Ea07 => &self.ea07,
        }
    }

    /// The rows of table `t`, to step.
    pub fn rows_mut(&mut self, t: MoveTexTable) -> &mut [[u32; 2]] {
        match t {
            MoveTexTable::Ea02 => &mut self.ea02,
            MoveTexTable::Ea04 => &mut self.ea04,
            MoveTexTable::Ea05 => &mut self.ea05,
            MoveTexTable::Ea06 => &mut self.ea06,
            MoveTexTable::Ea07 => &mut self.ea07,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each key names its own lanes: stepping one leaves every other.
    #[test]
    fn each_scroll_its_own_lanes() {
        use ExeScroll::*;
        let keys = [
            Town01Bg,
            Town01Water,
            Town02Bg,
            Town02Water,
            Town03Bg,
            Town03Water,
            Town04Bg,
            Town05Bg,
            Town06Bg,
            ArenaBg,
            DiscBg,
            DungeonWater,
            DungeonLake,
            WorldBg,
            WorldLake,
        ];
        for (n, &k) in keys.iter().enumerate() {
            let mut s = ExeStatics::default();
            s.lanes_mut(k).fill(n as u32 + 1);
            for &o in &keys {
                let want = if o == k { n as u32 + 1 } else { 0 };
                assert!(s.lanes(o).iter().all(|&x| x == want), "{k:?} wrote {o:?}");
            }
        }
    }
}
