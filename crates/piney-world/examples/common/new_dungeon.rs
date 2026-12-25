//! A dungeon as the harnesses ask for one, read as a probe argument: the
//! numbers `WORLD_MAN::GO(2)` builds it from, all decimal. Included by the
//! probes with `#[path]`.

#![allow(dead_code)]

use piney_data::area::AreaFlags;
use piney_data::volume::Volume;
use piney_world::area::{Scene, WorldMan};

/// `SEED0 SEED1 SEED2 TYPE WEATHER LEVELMAX ROOMMAX HACK EVENT DUNGEON SERVER
/// [CRISIS HEALED]`.
#[derive(piney_probe::Arg)]
#[command(dec)]
pub struct NewDungeon {
    pub seeds: [u32; 3],
    pub field_type: u32,
    pub weather: u32,
    pub level_max: u32,
    pub room_max: u32,
    pub hack: u32,
    pub event: i32,
    pub dungeon: i32,
    pub server: i32,
    /// `saveData.crisis`.
    pub crisis: Option<bool>,
    /// Event 314's flag.
    pub healed: Option<bool>,
}

impl NewDungeon {
    pub fn flags(&self) -> AreaFlags {
        let [crisis, healed] = [self.crisis, self.healed].map(|f| f.unwrap_or(false));
        AreaFlags { crisis, healed, ..AreaFlags::default() }
    }

    pub fn world_man(&self) -> WorldMan {
        WorldMan {
            field_seed: 0,
            dungeon_seed: self.seeds,
            field_type: self.field_type,
            weather: self.weather,
            ground: 0,
            object: 0,
            event: self.event,
            protect: false,
            level_max: self.level_max,
            room_max: self.room_max,
            hack: self.hack,
            field_model: 0,
            dungeon_type: [0; 3],
            words: [0; 3],
            ..WorldMan::default()
        }
    }

    /// The scene on the dungeon's first floor (`game.area` 2).
    pub fn scene(&self, volume: Volume) -> Scene {
        let mut scene = Scene::init(volume);
        scene.area = 2;
        scene.field = self.event;
        scene.dungeon = self.dungeon;
        scene.floor = 0;
        scene.block = 0;
        scene.server = self.server;
        scene
    }
}
