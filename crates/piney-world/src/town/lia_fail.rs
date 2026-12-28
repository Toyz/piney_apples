//! Lia Fail, Quarantine's sixth Root Town: `ROOTTOWN06` (`game.town` 5),
//! which no symbol names. Its constructor (QUA gcmn 0x004ec350) is the sixth
//! case of `WORLD_MAN::GO(0)`'s town switch; its `Draw` (0x004ecde0) and the
//! rest come through its vtable (0x002785e0). Three static models, five
//! clumps (`CMP_sr6met1`, `_bac1`, `_cro1`-`3`) and one light; no
//! minimap (its `DrawMap`, 0x004ecdd0, returns at once).
//! docs/engine/root-towns.md.
//! It is the green hill the omega gate opens on once, in event 301; Helba
//! takes the party on to Net Slum (`net_slum.rs`), whose card has the same
//! words, "Relic City Lia Fail".

use piney_data::classes::TownGameClass;
use piney_data::names;
use piney_data::save::SaveData;
use piney_data::statics::DrawPass;
use piney_data::volume::Game;
use piney_desktop::ExeScroll;

use crate::draw::{OBJ_LAYER, REF_LAYER};
use crate::ee::{F, ONE, V4};
use crate::systems::scrolls::ScrollsDef;
use crate::systems::sky::{SkyClump, SkyDef};
use crate::systems::statics::ModelsDef;
use crate::systems::{DRAW_BG, Hook, Kind, PASSES, Step, SystemDef};
use crate::town::{BASE_TOWN, FogParams, TownDef};

/// The light animation and its one light (gp 0x00279038: type 0, the row
/// `WORLD_MAN::SetLightDirection` takes). Its record is a direct light's
/// (0x0605): a round beam from (0, 2650.8, 2500), 23 degrees off upright, down
/// on the plaza, full to 2,300 from its middle and gone at 2,500. Nobody would
/// be lit beyond.
pub const LIGHT_ANIM: &str = names::ANM_SR6TOWN1A;
pub const LIGHTS: [(i32, &str); 1] = [(0, names::LGT_SR6LIG1)];
/// `DrawBG`'s clumps: the first on `bgLayer[0]` (-100), the three crosses
/// on `refLayer` (`SetActiveLayer(6)`, 30); the last (+0x1ac) on
/// `bgLayer[1]` (-90).
pub const BACK: &str = names::CMP_SR6BAC1;
pub const CROSSES: [&str; 3] = [names::CMP_SR6CRO1, names::CMP_SR6CRO2, names::CMP_SR6CRO3];
pub const METEOR: &str = names::CMP_SR6MET1;

/// `SetFog(1500, 10000, 0, 75, 0x00f0c080)` (0x004ec3cc) and the same
/// colour as `ccSys.bgColor`: Net Slum's.
pub const FOG: FogParams =
    FogParams { near: 1500.0, far: 10000.0, near_rate: 0.0, far_rate: 75.0, colour: [0x80, 0xc0, 0xf0] };
pub const BG_COLOR: [u8; 3] = [0x80, 0xc0, 0xf0];

/// Where event 301's block 8 stands Kite (`pc_put 0 30 0`, `pc_turn 0`), three
/// steps before the gate and his back to it: not a start of the game's, whose
/// `SetCharPosition` has none for this town. A visit that is not the story's
/// begins here ([`off_the_story`]).
pub const VISIT: (V4, V4) = ([0, 0x4396_0000, 0, ONE], crate::START_DIRC);

/// The server of such a visit, Net Slum's: the game's is 5 while the story is
/// here, and it has gate lists and areas for 0 to 4.
pub const VISIT_SERVER: i32 = 4;

/// Whether something else than the story took Kite to `town`: it is this one
/// with event 301's flag (`eventStatus[51]`) clear, by which alone the game
/// comes here. A rule's gate may (piney-rules' `TownsListed`).
pub fn off_the_story(town: i32, save: &SaveData) -> bool {
    town == LIA_FAIL.no && save.event_status(51) == 0
}

/// `DrawBG`'s scrolls a frame (QUA gp 0x00279980..0x00279988, read by
/// nothing): 0.01, 0.02 and 0.001, each back to 0 past 1.
pub const BG_STEP: [F; 3] = [0x3c23_d70a, 0x3ca3_d70a, 0x3a83_126f];

static MODELS: ModelsDef = ModelsDef::on("RT_MODELTABLE06", OBJ_LAYER);
static SCROLLS: ScrollsDef = ScrollsDef::statics(&BG_STEP, ExeScroll::Town06Bg, &[]);
static SKY_CLUMPS: SkyDef = SkyDef {
    clumps: &[
        SkyClump::on(BACK, -100),
        SkyClump::on(CROSSES[0], REF_LAYER),
        SkyClump::on(CROSSES[1], REF_LAYER),
        SkyClump::on(CROSSES[2], REF_LAYER),
        SkyClump::on(METEOR, -90),
    ],
};

/// `ROOTTOWN06` (`town06`, no crisis variant): its
/// `Draw` is `DrawBG`, then `SetActiveLayer(1)`, `DrawObj2` (type 3),
/// `DrawObj` (type 2), `DrawFloor` (type 1), `DrawMap` (nothing) and the
/// type-0 rows. `SetCharPosition` has no case for it.
pub static LIA_FAIL: TownDef = TownDef {
    no: 5,
    class: TownGameClass::Roottown06,
    name: "Lia Fail",
    games: &[Game::Quarantine],
    file: "town06",
    light_anim: LIGHT_ANIM,
    lights: &LIGHTS,
    fog: FOG,
    clear: Some(BG_COLOR),
    systems: &[SystemDef::Models(&MODELS), SystemDef::Scrolls(&SCROLLS), SystemDef::Sky(&SKY_CLUMPS)],
    order: &[DRAW_BG, PASSES, Step::Run(Kind::Models, Hook::Pass(DrawPass::Other))],
    ..BASE_TOWN
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::MapView;
    use crate::systems::scrolls::Scrolls;
    use crate::systems::sky::Sky;
    use crate::systems::statics::StaticModels;
    use crate::systems::{Drawn, Piece};
    use crate::town::Town;
    use piney_data::volume::Volume;

    fn town() -> Option<Town> {
        let archive = crate::town::tests::archive_of("quarantine")?;
        Some(Town::open(&archive, Volume::Qua, 5, false).unwrap())
    }

    /// The constructor's pieces: 3 model rows (floor, obj, obj2), the five
    /// clumps, the one light, and the fog and background colour.
    #[test]
    fn constructor() {
        let Some(t) = town() else { return };
        assert_eq!(t.def.no, 5);
        let models = t.systems().get::<StaticModels>().unwrap();
        assert_eq!((0..3).filter(|&r| models.model(r).is_some()).count(), 3);
        assert!((0..5).all(|k| t.systems().get::<Sky>().unwrap().made(k)));
        assert_eq!(t.core.lights.lights.len(), 1);
        assert_eq!(t.def.clear, Some(BG_COLOR));
    }

    /// Each frame: the back, the three crosses and the meteor, then the
    /// rows by pass (type 3, 2, 1; no type 0).
    #[test]
    fn a_frame() {
        let Some(mut t) = town() else { return };
        let cams = crate::camera::CamList::default();
        let mut state = piney_desktop::SaveState::fresh();
        t.step(&MapView::new(&cams, &crate::systems::NO_SCREEN), &mut crate::systems::Carried::of(&mut state));
        let clump = |k: usize| Drawn::Piece(Kind::Sky, Piece::Clump(k));
        let model = |row: usize| Drawn::Piece(Kind::Models, Piece::Model(row));
        assert_eq!(t.frame(), [clump(0), clump(1), clump(2), clump(3), clump(4), model(2), model(1), model(0)]);
        assert_eq!(t.systems().get::<Scrolls>().unwrap().v, BG_STEP);
    }
}
