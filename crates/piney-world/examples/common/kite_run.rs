//! Kite as the probes run him: the battle's `ccPlayer` (`Combat::add_kite`,
//! one in every area) beside the camera; a frame is `cameraMain` (40) then
//! the battle's tasks (`Combat::frame`: ccThSpc, ccThPlayer, ...) as the
//! world runs them. Included by the probes with `#[path]`.

#![allow(dead_code)]

use piney_battle::party::collide::Mover;
use piney_battle::party::kite::Out;
use piney_battle::world::CharHit;
use piney_data::rand::Gens;
use piney_data::save::{SaveData, offset};
use piney_world::Rand;
use piney_world::area::{Scene, WorldMan};
use piney_world::camera::{CamPad, Camera, Scheme};
use piney_world::chara::body::Body;
use piney_world::chara::party::Spcs;
use piney_world::combat::spc::SpcRec;
use piney_world::combat::{Arrival, BattleData, Combat, KiteBody, MemberSpawn, NoFx, Show, Tasks};
use piney_world::ee::V4;
use piney_world::hit::{self, Hits};

/// `X Y Z DIRCZ SCHEME MODE SEED`: where Kite starts, arriving.
#[derive(piney_probe::Arg)]
pub struct Begin {
    pub pos: [u32; 3],
    pub dirc_z: u32,
    pub scheme: i32,
    pub mode: i8,
    pub seed: u32,
}

impl Begin {
    /// The start in `area` (`game.area`).
    pub fn start(&self, area: i32) -> Start {
        let [x, y, z] = self.pos;
        let (dirc_z, scheme, mode, seed) = (self.dirc_z, self.scheme, self.mode, self.seed);
        Start { pos: [x, y, z, piney_world::ee::ONE], dirc_z, scheme, mode, seed, area, arriving: true }
    }
}

/// Where and how Kite starts: `area` is `game.area` (0 a town, 1 a field,
/// 2 a dungeon); `arriving` his arrival (act 13) rather than standing.
pub struct Start {
    pub pos: V4,
    pub dirc_z: u32,
    pub scheme: i32,
    pub mode: i8,
    pub seed: u32,
    pub area: i32,
    pub arriving: bool,
}

pub struct KiteRun {
    pub combat: Combat,
    /// The registry and the party: Kite alone.
    pub spcs: Spcs,
    /// The boss blur callbacks' statics (main's memory: power-on's).
    pub blur: piney_battle::boss::blur::Statics,
    /// `ccThSpc`'s globals (main's memory: power-on's).
    pub spc: piney_battle::party::frame::SpcThread,
    /// The game's generators (main's memory).
    pub gens: Gens,
    pub save: SaveData,
    pub camera: Camera,
    pub mode: i8,
    area: i32,
    /// This frame's first `ArmsEffect` / `ClearArmsEffect`, as the
    /// harnesses report it.
    pub arms: &'static str,
    /// `WORLD_MAN::Enter` this frame.
    pub enter: bool,
    /// [`Hits::attribute_qualified`] after the frame.
    pub qualified: bool,
}

impl KiteRun {
    /// Kite's record as the harnesses' machine has it (flags 7, height
    /// 160, width 45, velocity 27.5), built by `ccSPC::Reboot` at `s`.
    pub fn new(
        data: &piney_data::keyed::Keyed<BattleData>,
        body: &piney_data::keyed::Shared<Body>,
        hits: &mut Hits,
        s: &Start,
    ) -> KiteRun {
        let mut save = SaveData::new();
        let at = offset::SPC_PARAM;
        save.set_i32(at + 8, 7);
        save.set_i32(at + 0x18, 0x4320_0000);
        save.set_i32(at + 0x1c, 0x4234_0000);
        save.set_i32(at + 0xd4, 0x41dc_0000);
        let mut combat = Combat::new(data.clone());
        let dirc = [0, 0, s.dirc_z, 0];
        // Kite built on rand() from 1, then the case's seed.
        let mut gens = Gens::default();
        let spawn = MemberSpawn {
            id: 0,
            list_num: 0,
            pos: s.pos,
            rot: s.dirc_z,
            boot: 0,
            party_flag: 1,
            party_strategy: 0,
            area: s.area,
        };
        combat.entrance.arrival = if s.arriving { Arrival::Gate } else { Arrival::Stand };
        combat.add_kite(&mut gens, &save, &spawn, KiteBody { body: body.clone(), swaps: Vec::new() }, hits);
        gens.rand = Rand(u64::from(s.seed));
        let mut spcs = Spcs::new_game();
        spcs.set_party();
        combat.set_party(spcs.party());
        KiteRun {
            combat,
            spcs,
            blur: Default::default(),
            spc: Default::default(),
            gens,
            save,
            camera: Camera::new(hits.volume, s.pos, dirc, s.mode, Scheme::new(s.scheme)),
            mode: s.mode,
            area: s.area,
            arms: "none",
            enter: false,
            qualified: true,
        }
    }

    /// His scene index.
    pub fn kite(&self) -> usize {
        self.combat.kite.expect("built at start")
    }

    pub fn pos(&self) -> V4 {
        self.combat.scene.chars[self.kite()].pos
    }

    pub fn dirc(&self) -> V4 {
        self.combat.kite_ref().map_or([0; 4], |k| k.spc.dirc)
    }

    /// `ccAI` +0 `manualSW`: his body passes through the walking PCs.
    pub fn set_manual(&mut self, on: bool) {
        let k = self.kite();
        if let Some(a) = self.combat.crew.ais.get_mut(&k) {
            a.manual_sw = on;
        }
    }

    /// One frame: `cameraMain`, then the battle's tasks.
    pub fn frame(&mut self, pad: CamPad, hits: &mut Hits) {
        let heading = self.dirc()[2];
        self.camera.main(&pad, piney_battle::camera::button::CROSS as u16, heading, true, false, &mut self.mode);
        self.combat.shows.clear();
        self.combat.enter = false;
        let mut scene = Scene::init(hits.volume);
        scene.area = self.area;
        let mut x = Tasks {
            hits,
            camera: &mut self.camera,
            pad,
            save: &mut self.save,
            scene,
            wm: WorldMan::default(),
            menu_type: -1,
            menu_forbid: false,
            puppet_show: false,
            cmnd_target: false,
            count: 0,
            event_area: false,
            dungeon: [0; 4],
            map2d: Vec::new(),
            map2d_info: [0; 3],
            path_map: false,
            effect_sw: true,
            tint: true,
            spcs: Some(&mut self.spcs),
            blur: &mut self.blur,
            spc: &mut self.spc,
            gens: &mut self.gens,
            own: None,
            rules: None,
        };
        self.combat.frame(&mut x, &mut NoFx);
        self.qualified = x.hits.attribute_qualified();
        self.enter = self.combat.enter;
        self.arms = self
            .combat
            .shows
            .iter()
            .find_map(|s| match s {
                Show::Kite(_, Out::ArmsEffect) => Some("effect"),
                Show::Kite(_, Out::ClearArmsEffect) => Some("clear"),
                _ => None,
            })
            .unwrap_or("none");
    }

    /// Kite's state under the names the harnesses read from `ccPlayer`.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        let c = &self.combat;
        let k = self.kite();
        let s = c.crew.spc.get(&k).copied().unwrap_or_default();
        let r = SpcRec::read(&c.scene, &c.crew, k, c.kite, true);
        let a = c.cast.get(k);
        let (time, frame_spd) = a.map_or((0, 0), |a| (a.ch.play.time, a.ch.play.frame_spd));
        let p = &c.player;
        vec![
            ("pos", list(&c.scene.chars[k].pos)),
            ("dirc", list(&s.dirc)),
            ("move", list(&s.move_pos)),
            ("now_speed", s.now_speed.to_string()),
            ("speed_rate", s.speed_rate.to_string()),
            ("move_flag", b(r.move_flag)),
            ("run_flag", b(r.run_flag)),
            ("stop_flag", b(r.stop_flag)),
            ("restraint", b(r.restraint)),
            ("act", r.act.to_string()),
            ("act_old", r.act_old.to_string()),
            ("act_cnt", r.act_cnt.to_string()),
            ("anm_flag", r.anm_flag.to_string()),
            ("react_cnt", s.react_cnt.to_string()),
            ("transfer_lag", r.transfer_lag.to_string()),
            ("walk_run_cnt", s.walk_run_cnt.to_string()),
            ("cloak", r.cloak.to_string()),
            ("transparency", s.transparency.to_string()),
            ("frame_spd", frame_spd.to_string()),
            ("time", time.to_string()),
            ("attribute", s.hit_attribute.to_string()),
            ("stop_cnt", s.stop_cnt.to_string()),
            ("drawn", b(a.is_some_and(|a| a.drawn))),
            ("arms", format!("{:?}", self.arms)),
            ("target_count", p.target_count.to_string()),
            ("angle", list(&p.angle)),
            ("stress", p.stress.to_string()),
            ("hitpos", list(&s.body_hit.pos)),
            ("hitsw", b(s.body_hit.sw)),
        ]
    }

    /// The field camera's state under the harnesses' names.
    pub fn camera_fields(&self) -> Vec<(&'static str, String)> {
        let (c, t) = (&self.camera, self.camera.list.cam(piney_world::camera::CamId::Field));
        vec![
            ("cam_pos", list(&t.pos)),
            ("cam_view", list(&t.view)),
            ("cam_rot", list(&t.rot)),
            ("cam_rot2", list(&t.rot2)),
            ("cam_rot3", list(&t.rot3)),
            ("cam_dist", t.dist.to_string()),
            ("cam_deg", format!("[{}, {}]", t.deg[0], t.deg[1])),
            ("cam_type", t.kind.to_string()),
            ("cam_reset_flag", b(t.reset_flag)),
            ("cam_reset_dirc", t.reset_dirc.to_string()),
            ("resetting", b(c.resetting)),
            ("mem_dirc_z", c.mem_dirc_z.to_string()),
            ("mode", self.mode.to_string()),
            ("world_view", list(&c.world_view.iter().flatten().copied().collect::<Vec<_>>())),
            ("world_screen", list(&c.world_screen.iter().flatten().copied().collect::<Vec<_>>())),
        ]
    }

    /// [`KiteRun::fields`] and [`KiteRun::camera_fields`] as one JSON
    /// object, `extra` after them.
    pub fn json(&self, extra: &[(&str, String)]) -> String {
        let mut kv = self.fields();
        kv.extend(self.camera_fields());
        let mut body: Vec<String> = kv.iter().map(|(k, v)| format!("\"{k}\": {v}")).collect();
        body.extend(extra.iter().map(|(k, v)| format!("\"{k}\": {v}")));
        format!("{{{}}}", body.join(", "))
    }
}

pub fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

pub fn b(v: bool) -> String {
    u8::from(v).to_string()
}

/// Kite's body (`ctu1body`, the trail clump).
pub fn body(archive: &std::sync::Arc<piney_data::archive::Archive>) -> piney_data::keyed::Shared<Body> {
    piney_data::keyed::Shared::new(Body::read(archive, "ctu1body", piney_world::chara::body::TRALL).unwrap())
}

/// The battle's tables, once per probe.
pub fn data(iso: &mut piney_data::iso::Iso) -> piney_data::keyed::Keyed<BattleData> {
    let volume = iso.volume().unwrap();
    piney_data::keyed::Keyed::made_by(volume, |_| BattleData::read(iso)).unwrap()
}

/// Kite's `ccCharHit` as his constructor leaves it, not yet on the list.
pub fn kite_body() -> CharHit {
    CharHit { kind: 7, mask2: hit::WALL_MASK, height: 0x42be_0000, ..CharHit::default() }
}

/// Kite standing at `pos`, alive and on the pad, for `HitCheck` alone.
pub fn standing(pos: V4) -> Mover {
    Mover { who: 0, pos, width: 0x4234_0000, now_speed: 0, run: false, away: false, dead: 0, manual: false }
}
