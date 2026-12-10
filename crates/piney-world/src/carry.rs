//! What outlives a scene besides the modes' seam ([`crate::SaveState`]:
//! the save, eventMng's operations, main's memory and gcmn's data): the
//! game's objects every area's set-up reads and leaves for the next, held
//! by the [`crate::World`] while a scene runs and by the session between
//! scenes. Each member names where the game keeps it; a soft reset, a log
//! in and each set-up touch them as the game's code does.

use crate::area::{Scene, WorldMan};
use crate::chara::party::Spcs;
use crate::dungeon::Dungeons;
use crate::ee::{F, V4};
use crate::story_map::StoryArea;
use piney_data::volume::Volume;

/// The game's state that outlives a scene, by owner.
pub struct Carry {
    /// `ccGame`'s scene (`*game`, INF main 0x003789cc: made by `ccThMother`
    /// at boot, `Init` at a soft reset).
    pub scene: Scene,
    /// `ccGame.setupMode` (+0x50): the gate hack's movie plays while the
    /// next set-up loads.
    pub setup_mode: bool,
    /// `*worldman` (INF main 0x00378a7c): made at static init
    /// (`__sinit_world_man.cpp`, 0x00375740), `Init` at log in.
    pub world_man: WorldMan,
    /// What `WORLD_MAN` keeps of the area between its scenes: heap until
    /// `WORLD_MAN::Quit` frees it.
    pub maps: KeptMaps,
    /// The files the last set-up loaded, which the next set-up's
    /// `ccFileExistCheck` (INF main 0x001640f0) keeps when its list holds
    /// them too.
    pub resident: Resident,
    /// `ccSpcManager` and `ccPartyManager` (INF main bss 0x00730340,
    /// 0x00730310).
    pub spcs: Spcs,
    /// `StartPos[]` (INF main bss 0x00730420) as the last set-up's
    /// `ccGetStartPositions` left it.
    pub start_pos: StartPos,
    /// `gtHackFlag` (INF main 0x00378a98).
    pub gt_hack: bool,
    /// The boss blur callbacks' function statics (main's memory).
    pub blur: piney_battle::boss::blur::Statics,
}

/// `WORLD_MAN`'s maps of the area: `dungeon[3]` with `lastRoom` (+0x438,
/// +0x100) and area 15's `eventmap` (+0x444). While a scene runs, the one
/// it plays is the World's area, out of these.
#[derive(Default)]
pub struct KeptMaps {
    pub dungeons: Dungeons,
    pub event_map: Option<Box<StoryArea>>,
}

/// `StartPos[]`: where `ccGetStartPositions` stands the party, the leader
/// with his facing (z), then the members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StartPos {
    pub lead: V4,
    pub rot: F,
    pub members: [V4; 3],
}

impl StartPos {
    /// The leader's place and his facing as a heading (z).
    pub fn lead(&self) -> (V4, V4) {
        (self.lead, [0, 0, self.rot, 0])
    }
}

/// The resident files: what the last set-up read (`loadCheck`: a set-up
/// that reads nothing new puts up no loading card, and `--dvd` times only
/// what it reads anew), and of them the area file with what the game wrote
/// into its dummies (`AreaCore::written`), which the markers read for as
/// long as the file stays loaded.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resident {
    pub files: std::collections::BTreeSet<String>,
    pub area: Option<AreaFile>,
}

/// A resident area file: its stem and what was written into its dummies.
#[derive(Clone, Debug, PartialEq)]
pub struct AreaFile {
    pub stem: String,
    pub written: Vec<(String, V4)>,
}

impl Carry {
    /// As power-on leaves it on `exe`'s code: `ccGame::Init`'s scene, no
    /// area kept, a new game's party.
    pub fn power_on(exe: Volume) -> Self {
        Carry {
            scene: Scene::init(exe),
            setup_mode: false,
            // WORLD_MAN::WORLD_MAN (0x0019c5b0) zeroes the field type, the
            // weather, the dungeon types and the word parameters; what it
            // leaves, nothing reads before log in's Init.
            world_man: WorldMan::default(),
            maps: KeptMaps::default(),
            resident: Resident::default(),
            spcs: Spcs::new_game(),
            start_pos: StartPos::default(),
            gt_hack: false,
            blur: Default::default(),
        }
    }

    /// `ccSetupNewGame`'s `ccSPC::Initialise` (gcmn 0x0059f5f0) and
    /// `ccParty::InitParty` (0x0059ce00): a new game's party.
    /// `partyStrategy` (main 0x00378ce0) is main's memory, which only
    /// `ccSpcSetOperation` writes (gcmn 0x005a1974-0x005a19a0): it stays.
    pub fn log_in(&mut self) {
        let party_strategy = self.spcs.party_strategy;
        self.spcs = Spcs { party_strategy, ..Spcs::new_game() };
    }

    /// `WORLD_MAN::Quit` with `game.area` -1 (INF main 0x0019cb90, after
    /// a `ChangeRequest`'s `InitScene`) or for a new area: every map it
    /// kept freed.
    pub fn quit_maps(&mut self) {
        self.maps = KeptMaps::default();
    }

    /// `ccThMother`'s soft reset (INF main 0x00167b18): `ccGame::Init`
    /// (0x00167180: the scene as `InitScene` makes it, `setupMode` +0x50
    /// 0) and `ccFileExistCheck(0)` on gcmn's list, which frees the area
    /// file. The rest is main's memory or `WORLD_MAN`'s, which the reset
    /// does not touch.
    pub fn soft_reset(&mut self) {
        self.scene = Scene::init(self.scene.exe);
        self.setup_mode = false;
        self.resident = Resident::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Log in makes a new game's party and keeps the strategy main holds.
    #[test]
    fn log_in_keeps_the_party_strategy() {
        let mut c = Carry::power_on(Volume::Inf);
        c.spcs.party_strategy = 2;
        c.spcs.num = 3;
        c.log_in();
        assert_eq!(c.spcs, Spcs { party_strategy: 2, ..Spcs::new_game() });
    }
}
