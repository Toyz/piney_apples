//! What outlives a scene besides the modes' seam ([`crate::SaveState`]:
//! the save, eventMng's operations, main's memory and gcmn's data): the
//! game's objects every area's set-up reads and leaves for the next, held
//! by the [`crate::World`] while a scene runs and by the session between
//! scenes. Each member names where the game keeps it; a soft reset, a log
//! in and each set-up touch them as the game's code does.

use crate::area::{Scene, WorldMan};
use crate::chara::party::Spcs;
use crate::ee::V4;
use crate::story_map::Kept;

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
    /// What `WORLD_MAN` keeps of the area between its scenes
    /// (`dungeon[3]` with `lastRoom`, or area 15's `eventmap`): heap until
    /// `WORLD_MAN::Quit` frees it.
    pub kept: Option<Kept>,
    /// The area file a set-up's `ccFileExistCheck` (INF main 0x001640f0)
    /// keeps resident when the next list holds it too.
    pub resident: Option<Resident>,
    /// `ccSpcManager` and `ccPartyManager` (INF main bss 0x00730340,
    /// 0x00730310).
    pub spcs: Spcs,
    /// `StartPos[0]` (INF main bss 0x00730420) as the last set-up's
    /// `ccGetStartPositions` left it: the leader's place and facing (z).
    pub start_pos: (V4, V4),
    /// `gtHackFlag` (INF main 0x00378a98).
    pub gt_hack: bool,
    /// The boss blur callbacks' function statics (main's memory).
    pub blur: piney_battle::boss::blur::Statics,
}

/// A resident area file: its stem and what the game wrote into its
/// dummies (`AreaCore::written`), which the markers read for as long as
/// the file stays loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct Resident {
    pub stem: String,
    pub written: Vec<(String, V4)>,
}

impl Default for Carry {
    /// As power-on leaves it: `ccGame::Init`'s scene, no area kept, a new
    /// game's party.
    fn default() -> Self {
        Carry {
            scene: Scene::init(),
            setup_mode: false,
            // WORLD_MAN::WORLD_MAN (0x0019c5b0) zeroes the field type, the
            // weather, the dungeon types and the word parameters; what it
            // leaves, nothing reads before log in's Init.
            world_man: WorldMan::default(),
            kept: None,
            resident: None,
            spcs: Spcs::new_game(),
            start_pos: ([0; 4], [0; 4]),
            gt_hack: false,
            blur: Default::default(),
        }
    }
}

impl Carry {
    /// `ccSetupNewGame`'s `ccSPC::Initialise` (gcmn 0x0059f5f0) and
    /// `ccParty::InitParty` (0x0059ce00): a new game's party.
    /// `partyStrategy` (main 0x00378ce0) is main's memory, which only
    /// `ccSpcSetOperation` writes (gcmn 0x005a1974-0x005a19a0): it stays.
    pub fn log_in(&mut self) {
        let party_strategy = self.spcs.party_strategy;
        self.spcs = Spcs { party_strategy, ..Spcs::new_game() };
    }

    /// `ccThMother`'s soft reset (INF main 0x00167b18): `ccGame::Init`
    /// (0x00167180: the scene as `InitScene` makes it, `setupMode` +0x50
    /// 0) and `ccFileExistCheck(0)` on gcmn's list, which frees the area
    /// file. The rest is main's memory or `WORLD_MAN`'s, which the reset
    /// does not touch.
    pub fn soft_reset(&mut self) {
        self.scene = Scene::init();
        self.setup_mode = false;
        self.resident = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Log in makes a new game's party and keeps the strategy main holds.
    #[test]
    fn log_in_keeps_the_party_strategy() {
        let mut c = Carry::default();
        c.spcs.party_strategy = 2;
        c.spcs.num = 3;
        c.log_in();
        assert_eq!(c.spcs, Spcs { party_strategy: 2, ..Spcs::new_game() });
    }
}
