//! What outlives a scene: the modes' seam ([`crate::SaveState`]: the
//! save, eventMng's operations, main's memory and gcmn's data) and the
//! game's objects every area's set-up reads and leaves for the next, held
//! by the [`crate::World`] while a scene runs and by the session between
//! scenes. Each member names where the game keeps it; a soft reset, a log
//! in and each set-up touch them as the game's code does.

use crate::area::{Scene, WorldMan, kind};
use crate::camera::CameraStatics;
use crate::camera::evcam::EventCam;
use crate::chara::party::{self, Spcs};
use crate::dungeon::DungeonArea;
use crate::ee::{F, V4};
use crate::field::area::FieldArea;
use crate::story_map::StoryArea;
use piney_battle::party::frame::SpcThread;
use piney_data::volume::Volume;
use piney_desktop::SaveState;

/// The game's state that outlives a scene, by owner.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Carry {
    /// What every mode reads and writes: `ccSaveData`, eventMng's
    /// operations, main's memory and gcmn's data. The desktop, the top
    /// page and the title are handed it while they run.
    pub state: SaveState,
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
    /// What gcmn's bss holds across scenes, from one load of GCMN.PRG to
    /// the next.
    pub gcmn: GcmnBss,
    /// `eventMng.spcMode[3]` (+0x79c): what `MenuBan` found in each party
    /// slot's `manualSW`. Only `MenuBan` writes it (INF main 0x001b24f4);
    /// `ccEvent::Init` leaves it, so it lasts from boot to power-off.
    pub spc_mode: [bool; party::SLOTS],
    /// `ccThSpc`'s globals in main ([`SpcThread`]): `partyStrategy` (INF
    /// 0x00378ce0, which `ccSpcSetOperation` alone writes, gcmn
    /// 0x005a1974-0x005a19a0, and a new AI takes in `ccAI::ccAI`, so the
    /// members a scene builds before its `ccThSpc` first runs get the scene
    /// before's), `spcOpnCnt`, `spcCheckInBattleOld` and
    /// `spcBattleCondition`, as the executable starts them at power-on.
    pub spc: SpcThread,
    /// `gtHackFlag` (INF main 0x00378a98).
    pub gt_hack: bool,
    /// The boss blur callbacks' function statics (main's memory).
    pub blur: piney_battle::boss::blur::Statics,
    /// `eventMng.cam`, `camTscb` and `normalCamID` (`ccEvent`, made at
    /// boot): the part of the event manager The World runs. `ccEvent::Init`
    /// in each set-up (INF main 0x001a6ca0) ends the task and leaves the
    /// rest, so a `camz_move` before any `camz_set` starts where the last
    /// area's event camera was.
    pub event_cam: EventCam,
    /// camera.cpp's main bss (`tcam`, `memDircZ`): each set-up's
    /// `cameraInit` rewrites it but for what it keeps.
    pub camera: CameraStatics,
    /// `g_entryList` (gcmn's data, INF 0x005d58a0).
    pub entry_list: EntryList,
    /// Not the game's: the dungeon room the party is in, for the rules'
    /// hooks as it is left ([`crate::rules`]).
    #[serde(default)]
    pub rule_room: Option<crate::rules::Room>,
    /// Not the game's: the place the player last could act in, for the
    /// rules' `Arrived` hook; None from leaving The World on.
    #[serde(default)]
    pub rule_place: Option<piney_rules::hook::Place>,
    /// Not the game's: whether that place has been left since, an event's
    /// scenes elsewhere counted: to come back to it is an arrival too.
    #[serde(default)]
    pub rule_away: bool,
    /// Not the game's: the place the rules were last told is made, for their
    /// `PlaceMade` hook; None once it is left.
    #[serde(default)]
    pub rule_made: Option<piney_rules::hook::Place>,
    /// Not the game's: the rules' music and sounds that are heard.
    #[serde(default)]
    pub sounds_told: piney_rules::sound::Told,
    /// Not the game's: the character under the pad ([`crate::world::World::set_lead`]),
    /// 0 Kite, for the next room or floor.
    #[serde(default)]
    pub lead: i32,
}

/// `g_entryList`: what `ccThEntryCtrlDelete` (gcmn 0x00431d10) left of the
/// entry control's lists as the last scene ended, for the next set-up's
/// `restoreEntry` (0x00431070, run by the entry control's constructor
/// once the list's flag is set). The objects stay only for another room
/// of the same dungeon (`!CheckSceneReplace()`); otherwise the delete frees
/// them and the lists it copies are empty. A load of GCMN.PRG makes it
/// anew.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct EntryList {
    pub kept: Option<piney_battle::enemy::entry::KeptEntries>,
    /// The kept objects' actors (their bodies and animation players), in
    /// the kept lists' order.
    pub actors: Vec<Option<crate::combat::Actor>>,
}

/// `WORLD_MAN`'s maps of the area: the generated field (`WORLD`, +0x434),
/// `dungeon[3]` (+0x438) and the story map (`eventmap`, +0x444). While a
/// scene runs, the one it plays is the World's area, out of these; as it
/// ends the area goes back among them and the next set-up's
/// [`KeptMaps::quit`] frees what `WORLD_MAN::Quit` frees.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct KeptMaps {
    pub field: Option<Box<FieldArea>>,
    pub dungeons: [Option<Box<DungeonArea>>; 3],
    pub event_map: Option<Box<StoryArea>>,
}

/// What `WORLD_MAN::Quit` (INF main 0x0019c740, MUT 0x001b1080, OUT
/// 0x001a6dd0, QUA 0x001ae5e0) keeps of the maps, by `game.area` (the next
/// scene's at a set-up), `game.dungeon`, `game.dungeonPrev` and
/// `eventAreaNumber` (+0x120, the scene's before `GO` sets it). It frees
/// the Root Town whatever the area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Quit {
    pub field: bool,
    pub event_map: bool,
    pub dungeons: [bool; 3],
}

impl Quit {
    /// Area 1 (0x0019c974) keeps the field, and the story map only when
    /// `eventAreaNumber` is 15 (0x0019ca08); area 2 (0x0019ca6c) keeps
    /// the dungeons but `dungeon[dungeonPrev]` when `CompDungeon`
    /// (0x00167680: dungeon equals dungeonPrev) is 0 (0x0019cb3c); area 0
    /// (0x0019c874) and any other (0x0019cb90) keep nothing.
    pub fn by(scene: &Scene, event_area: i32) -> Quit {
        match scene.area {
            kind::FIELD => Quit { field: true, event_map: event_area == 15, ..Quit::default() },
            kind::DUNGEON => {
                let mut dungeons = [true; 3];
                if scene.dungeon != scene.dungeon_prev
                    && let Some(d) = usize::try_from(scene.dungeon_prev).ok().and_then(|p| dungeons.get_mut(p))
                {
                    *d = false;
                }
                Quit { dungeons, ..Quit::default() }
            }
            _ => Quit::default(),
        }
    }
}

impl KeptMaps {
    /// `WORLD_MAN::Quit` on the maps: each one [`Quit::by`] does not keep
    /// is freed.
    pub fn quit(&mut self, scene: &Scene, event_area: i32) {
        let q = Quit::by(scene, event_area);
        if !q.field {
            self.field = None;
        }
        if !q.event_map {
            self.event_map = None;
        }
        for (d, keep) in self.dungeons.iter_mut().zip(q.dungeons) {
            if !keep {
                *d = None;
            }
        }
    }
}

/// gcmn's bss that outlives a scene: `mwLoadOverlay` (INF main
/// 0x001002c0) zeroes the overlay's bss as it loads GCMN.PRG and runs its
/// static constructors, so a load at log in or by the scripts' `overlay 3`
/// resets all of it ([`GcmnBss::loaded`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GcmnBss {
    /// `ccSpcManager`, `ccPartyManager` and `storeCondition`.
    pub spcs: Spcs,
    /// `StartPos[]` (INF gcmn 0x00730420, MUT 0x00774900, OUT 0x00773610,
    /// QUA 0x00670190) as the last set-up's `ccGetStartPositions` left it.
    pub start_pos: StartPos,
}

impl GcmnBss {
    /// As the load leaves it: the party as `__sinit_spc.cpp` makes it
    /// ([`Spcs::loaded`]) and `StartPos` zeroed.
    pub fn loaded() -> Self {
        GcmnBss { spcs: Spcs::loaded(), start_pos: StartPos::default() }
    }
}

/// `StartPos[]`: where `ccGetStartPositions` stands the party, the leader
/// with his facing (z), then the members.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Resident {
    pub files: std::collections::BTreeSet<String>,
    pub area: Option<AreaFile>,
}

/// A resident area file: its stem and what was written into its dummies.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct AreaFile {
    pub stem: String,
    pub written: Vec<(String, V4)>,
}

impl Carry {
    /// As power-on leaves it on `exe`'s code: `ccThMother`'s save
    /// ([`SaveState::fresh`]), `ccGame::Init`'s scene, no area kept, a new
    /// game's party.
    pub fn power_on(exe: Volume) -> Self {
        Carry::with_state(exe, SaveState::fresh())
    }

    /// [`Carry::power_on`] with `state` as the save and memory.
    pub fn with_state(exe: Volume, state: SaveState) -> Self {
        Carry {
            state,
            scene: Scene::init(exe),
            setup_mode: false,
            // WORLD_MAN::WORLD_MAN (0x0019c5b0) zeroes the field type, the
            // weather, the dungeon types and the word parameters; what it
            // leaves, nothing reads before log in's Init.
            world_man: WorldMan::default(),
            maps: KeptMaps::default(),
            resident: Resident::default(),
            gcmn: GcmnBss { spcs: Spcs::new_game(), start_pos: StartPos::default() },
            spc_mode: [false; party::SLOTS],
            spc: SpcThread::default(),
            gt_hack: false,
            blur: Default::default(),
            event_cam: EventCam::new(),
            camera: CameraStatics::default(),
            entry_list: EntryList::default(),
            rule_room: None,
            rule_place: None,
            rule_made: None,
            rule_away: false,
            sounds_told: Default::default(),
            lead: 0,
        }
    }

    /// The save handed to a mode that owns it while it runs (the desktop,
    /// the top page, the title); the carry holds a power-on save in its
    /// place until the save comes back for The World's next set-up.
    pub fn lend_state(&mut self) -> SaveState {
        std::mem::replace(&mut self.state, SaveState::fresh())
    }

    /// A load of GCMN.PRG (`ccSetupNewGame`, or the scripts' `overlay 3`
    /// on the desktop): gcmn's bss as the load leaves it. eventMng's
    /// `spcMode` and main's `partyStrategy` stay.
    pub fn load_gcmn(&mut self) {
        self.gcmn = GcmnBss::loaded();
        self.entry_list = EntryList::default();
    }

    /// The rest of `ccSetupNewGame` after its load of GCMN.PRG:
    /// `ccSPC::Initialise` (gcmn 0x0059f5f0) again and `ccParty::InitParty`
    /// (0x0059ce00), Kite alone in the party.
    pub fn log_in(&mut self) {
        self.gcmn.spcs.initialise();
        self.gcmn.spcs.init_party();
    }

    /// `WORLD_MAN::Quit` on the carry's scene and `eventAreaNumber`:
    /// `ccThFieldDisp`'s delete as a scene ends (INF main 0x001a440c, the
    /// scene already the next one's; after a `ChangeRequest`'s `InitScene`
    /// its area is -1 and every map goes), or the scripts' `area n` for a
    /// story area 1-13 (0x001b0514).
    pub fn quit_maps(&mut self) {
        self.maps.quit(&self.scene, self.world_man.event);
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

    /// A load of GCMN.PRG resets gcmn's bss whole (the party as
    /// `Initialise` leaves it, nothing stored, `StartPos` zero) and its
    /// data's `g_entryList`, and keeps eventMng's `spcMode` and main's
    /// `partyStrategy`; log in then makes a new game's party.
    #[test]
    fn a_gcmn_load_resets_its_bss_alone() {
        let mut c = Carry::power_on(Volume::Inf);
        c.spc.party_strategy = 2;
        c.spc_mode = [false, true, true];
        c.gcmn.spcs.num = 3;
        c.gcmn.spcs.member_id = [0, 4, 5];
        c.gcmn.start_pos.rot = 0x4000_0000;
        c.entry_list.kept = Some(Default::default());
        c.load_gcmn();
        assert_eq!(c.gcmn, GcmnBss::loaded());
        assert!(c.entry_list.kept.is_none(), "g_entryList is the overlay's data");
        assert_eq!((c.gcmn.spcs.member_id, c.gcmn.spcs.num, c.gcmn.spcs.registry_num), ([0; 3], 0, 1));
        assert_eq!((c.spc.party_strategy, c.spc_mode), (2, [false, true, true]));
        c.log_in();
        assert_eq!(c.gcmn.spcs, Spcs::new_game());
        assert_eq!((c.gcmn.spcs.member_id, c.gcmn.spcs.num), ([0, -1, -1], 1));
    }

    /// Quit by area: a field keeps the WORLD and area 15's story map, a
    /// dungeon all three but the one left for another, anything else
    /// nothing.
    #[test]
    fn quit_by_the_next_area() {
        let mut sc = Scene::init(Volume::Inf);
        let mut at = |area, dungeon, dungeon_prev, event| {
            (sc.area, sc.dungeon, sc.dungeon_prev) = (area, dungeon, dungeon_prev);
            Quit::by(&sc, event)
        };
        let field = Quit { field: true, ..Quit::default() };
        assert_eq!(at(kind::FIELD, -1, -1, 14), field);
        assert_eq!(at(kind::FIELD, -1, -1, 15), Quit { event_map: true, ..field });
        assert_eq!(at(kind::DUNGEON, 1, 0, 33).dungeons, [false, true, true], "the lake's stairs down");
        assert_eq!(at(kind::DUNGEON, 0, 1, 33).dungeons, [true, false, true], "and back up");
        assert_eq!(at(kind::DUNGEON, 0, 0, 15), Quit { dungeons: [true; 3], ..Quit::default() });
        assert_eq!(at(kind::DUNGEON, 0, -1, 15).dungeons, [true; 3], "dungeonPrev -1 frees none");
        assert_eq!(at(kind::TOWN, 0, 0, 15), Quit::default());
        assert_eq!(at(-1, 0, 0, 15), Quit::default());
    }
}
