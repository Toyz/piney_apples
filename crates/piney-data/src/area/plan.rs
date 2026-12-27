//! What an area is made as, in words ([`Plan`]), and another way for it
//! ([`Wish`]): the port's, for a rule that wants an address to lead somewhere
//! of its own (piney-rules' `AreaMade` hook, docs/port/areas.md).

use serde::{Deserialize, Serialize};

use super::{AreaCode, AreaFlags, AreaTables};
use crate::dungeon::{Rng, is_lake};
use crate::field::skies;

/// The kinds of field (`fieldType` 0-10), named for what stands in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum FieldKind {
    /// Molten ground under black mountains.
    Lava,
    /// Burnt ground, giant axes and helmets stuck in it.
    Battlefield,
    Cactus,
    Desert,
    /// No field: the gate leads into the woods round a lake.
    Lake,
    Snow,
    Ice,
    /// Bare ground among broken walls hung with banners.
    Ruins,
    Badlands,
    Autumn,
    Meadow,
}

impl FieldKind {
    pub const ALL: [FieldKind; 11] = [
        FieldKind::Lava,
        FieldKind::Battlefield,
        FieldKind::Cactus,
        FieldKind::Desert,
        FieldKind::Lake,
        FieldKind::Snow,
        FieldKind::Ice,
        FieldKind::Ruins,
        FieldKind::Badlands,
        FieldKind::Autumn,
        FieldKind::Meadow,
    ];

    pub fn of(field_type: i32) -> Option<FieldKind> {
        FieldKind::ALL.get(usize::try_from(field_type).ok()?).copied()
    }

    pub fn name(self) -> &'static str {
        match self {
            FieldKind::Lava => "lava field",
            FieldKind::Battlefield => "scorched battlefield",
            FieldKind::Cactus => "cactus land",
            FieldKind::Desert => "desert",
            FieldKind::Lake => "forest lake",
            FieldKind::Snow => "snowfield",
            FieldKind::Ice => "ice field",
            FieldKind::Ruins => "ruined fortress",
            FieldKind::Badlands => "red badlands",
            FieldKind::Autumn => "autumn wood",
            FieldKind::Meadow => "green meadow",
        }
    }
}

/// `WORLD_MAN::GetWeather`'s 0 to 5.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Weather {
    Fine,
    Cloudy,
    Rain,
    Storm,
    LightSnow,
    HeavySnow,
}

/// `WORLD_MAN::GetTime`'s 0 to 2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Time {
    Day,
    Evening,
    Night,
}

/// The rows of its background table each kind of field has: as many as
/// [`super::clamp_weather`] lets through.
fn rows(field: FieldKind) -> u32 {
    match field {
        FieldKind::Lava | FieldKind::Battlefield | FieldKind::Cactus | FieldKind::Desert | FieldKind::Lake => 4,
        FieldKind::Snow | FieldKind::Ice => 6,
        FieldKind::Ruins | FieldKind::Badlands | FieldKind::Autumn | FieldKind::Meadow => 8,
    }
}

/// The weather and the time of a kind of field's background row.
fn sky(field: FieldKind, row: u32) -> (Weather, Time) {
    let skies = skies(field as u32);
    let weather = match skies.weather(row) {
        0 => Weather::Fine,
        1 => Weather::Cloudy,
        2 => Weather::Rain,
        3 => Weather::Storm,
        4 => Weather::LightSnow,
        _ => Weather::HeavySnow,
    };
    let time = match skies.time(row) {
        0 => Time::Day,
        1 => Time::Evening,
        _ => Time::Night,
    };
    (weather, time)
}

/// The background row with this weather at this time; without one, a row
/// with the weather, or one with the time. No field has all of them.
fn row_of(field: FieldKind, weather: Weather, time: Time) -> u32 {
    let find = |wanted: &dyn Fn((Weather, Time)) -> bool| (0..rows(field)).find(|&row| wanted(sky(field, row)));
    find(&|s| s == (weather, time))
        .or_else(|| find(&|s| s.0 == weather))
        .or_else(|| find(&|s| s.1 == time))
        .unwrap_or(0)
}

/// An area before anything of it is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub field: FieldKind,
    pub weather: Weather,
    pub time: Time,
    /// `areaLevel`, 1 to 5: 25 rows of the foes' and the treasures' lists
    /// each.
    pub level: i32,
    /// `enemyOfs` and `itemOfs`, -9 to 10: so many rows further along.
    pub foes: i32,
    pub items: i32,
    /// `ground` and `object`: few, some or many (0 to 2) hills, and things
    /// that stand about.
    pub hills: i32,
    pub scenery: i32,
    /// `circleOfs`, 0 to 2.
    pub circles: i32,
    /// Of the dungeon, unless the story made it: its floors, and the fewest
    /// rooms on one (up to four more by chance).
    pub floors: i32,
    pub rooms: i32,
    /// `dungeonType`: 0 to 3 its looks, 4 to 7 the same corrupted.
    pub dungeon: i32,
    /// The sky, the light and the ground of an infected area.
    pub corrupted: bool,
}

/// The same with what is to be different, the rest left as the words have it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wish {
    pub field: Option<FieldKind>,
    pub weather: Option<Weather>,
    pub time: Option<Time>,
    pub level: Option<i32>,
    pub foes: Option<i32>,
    pub items: Option<i32>,
    pub hills: Option<i32>,
    pub scenery: Option<i32>,
    pub circles: Option<i32>,
    pub floors: Option<i32>,
    pub rooms: Option<i32>,
    pub dungeon: Option<i32>,
    pub corrupted: Option<bool>,
    /// Another lie of the land and another dungeon, in place of the ones the
    /// words roll: the same number is the same area always.
    pub seed: Option<i32>,
}

/// What of a wish the game's own functions would work out anew from the
/// words' tables wherever they read it, so that it goes with the area.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Own {
    pub dungeon: Option<u8>,
    pub corrupted: Option<bool>,
}

impl Own {
    /// `dungeonType[0..1]` with these in place of the game's.
    pub fn types(self, mut types: [u8; 2]) -> [u8; 2] {
        let main = usize::from(is_lake(types[0]));
        let corrupt = self.corrupted == Some(true);
        if corrupt && main == 1 {
            types[0] = 9;
        }
        let kind = self.dungeon.unwrap_or(types[main]);
        types[main] = if corrupt { kind | 4 } else { kind };
        types
    }

    /// `hackFlag` with it.
    pub fn hack(self, flag: u32) -> u32 {
        match self.corrupted {
            Some(true) => 3,
            Some(false) => 2,
            None => flag,
        }
    }
}

impl AreaCode {
    /// What the words make, or None past the kinds of field there are.
    pub fn plan(&self, tables: &AreaTables, flags: AreaFlags) -> Option<Plan> {
        let field = FieldKind::of(self.attrs.field_type)?;
        let (weather, time) = sky(field, u32::try_from(self.attrs.weather).unwrap_or(0));
        let main = usize::from(field == FieldKind::Lake);
        let story = tables.event_area_info(self.event, self.flag71).filter(|_| self.event != 0);
        Some(Plan {
            field,
            weather,
            time,
            level: self.attrs.area_level,
            foes: self.attrs.enemy_ofs,
            items: self.attrs.item_ofs,
            hills: self.attrs.ground,
            scenery: self.attrs.object,
            circles: self.attrs.circle_ofs,
            floors: self.level_max,
            rooms: self.room_max,
            dungeon: self.dungeon_type(tables, flags)[main].into(),
            corrupted: self.own.corrupted.unwrap_or(story.is_some_and(|s| s.flag == 3)),
        })
    }

    /// The area made another way. Of one of the story's only the sky: its
    /// events count on the rest.
    pub fn wish(&mut self, w: &Wish) {
        let Some(was) = FieldKind::of(self.attrs.field_type) else { return };
        let story = self.event != 0;
        let field = w.field.filter(|_| !story).unwrap_or(was);
        if w.weather.is_some() || w.time.is_some() || field != was {
            let (weather, time) = sky(was, u32::try_from(self.attrs.weather).unwrap_or(0));
            let row = row_of(field, w.weather.unwrap_or(weather), w.time.unwrap_or(time));
            self.attrs.weather = row.cast_signed();
        }
        if story {
            return;
        }
        let a = &mut self.attrs;
        a.field_type = field as i32;
        let numbers = [
            (&mut a.area_level, w.level, 1..=5),
            (&mut a.enemy_ofs, w.foes, -9..=10),
            (&mut a.item_ofs, w.items, -9..=10),
            (&mut a.ground, w.hills, 0..=2),
            (&mut a.object, w.scenery, 0..=2),
            (&mut a.circle_ofs, w.circles, 0..=2),
            (&mut self.level_max, w.floors, 1..=5),
            (&mut self.room_max, w.rooms, 3..=11),
        ];
        for (is, wanted, range) in numbers {
            if let Some(n) = wanted {
                *is = n.clamp(*range.start(), *range.end());
            }
        }
        if let Some(kind) = w.dungeon {
            self.own.dungeon = Some(kind.clamp(0, 7) as u8);
        }
        if w.corrupted.is_some() {
            self.own.corrupted = w.corrupted;
        }
        if let Some(seed) = w.seed {
            // As SimGenerateCode draws them of the words' number.
            let mut rng = Rng::new(seed.cast_unsigned());
            self.field_seed = rng.advance();
            self.dungeon_seed = std::array::from_fn(|_| rng.advance());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sky_is_the_nearest_the_field_has() {
        use FieldKind::{Autumn, Desert, Ice};
        let made = |field, weather, time| sky(field, row_of(field, weather, time));
        assert_eq!(made(Autumn, Weather::Storm, Time::Night), (Weather::Storm, Time::Night));
        assert_eq!(made(Autumn, Weather::Storm, Time::Evening), (Weather::Storm, Time::Day));
        assert_eq!(made(Ice, Weather::HeavySnow, Time::Night), (Weather::HeavySnow, Time::Night));
        assert_eq!(made(Ice, Weather::Rain, Time::Evening), (Weather::LightSnow, Time::Evening));
        assert_eq!(made(Desert, Weather::HeavySnow, Time::Night), (Weather::Fine, Time::Night));
    }

    /// Every row a field has is one the game's own check lets through, and
    /// there are no more.
    #[test]
    fn a_field_has_the_rows_the_game_lets_through() {
        for field in FieldKind::ALL {
            let through = (0..10).map(|w| super::super::clamp_weather(field as i32, w)).max();
            assert_eq!(through, Some(rows(field) as i32 - 1), "{field:?}");
        }
    }

    #[test]
    fn a_wish_changes_what_it_names() {
        let mut code = AreaCode { field_seed: 7, level_max: 2, room_max: 5, ..AreaCode::default() };
        code.attrs = super::super::WordAttrs { field_type: 3, weather: 2, area_level: 1, ..Default::default() };
        let words = code;
        code.wish(&Wish::default());
        assert_eq!(code, words);
        code.wish(&Wish { field: Some(FieldKind::Snow), level: Some(99), floors: Some(4), ..Wish::default() });
        assert_eq!((code.attrs.field_type, code.attrs.area_level, code.level_max, code.room_max), (5, 5, 4, 5));
        assert_eq!(sky(FieldKind::Snow, code.attrs.weather as u32), (Weather::LightSnow, Time::Night), "still night");
        assert_eq!(code.field_seed, 7);
        code.wish(&Wish { seed: Some(3), ..Wish::default() });
        assert_ne!(code.field_seed, 7);

        let mut story = AreaCode { event: 14, ..words };
        story.wish(&Wish { field: Some(FieldKind::Snow), time: Some(Time::Day), level: Some(5), ..Wish::default() });
        assert_eq!((story.attrs.field_type, story.attrs.weather, story.attrs.area_level), (3, 0, 1));
    }

    #[test]
    fn a_corrupted_area_has_the_corrupted_look() {
        let own = |dungeon, corrupted| Own { dungeon, corrupted };
        assert_eq!(own(None, None).types([8, 2]), [8, 2]);
        assert_eq!(own(None, Some(true)).types([8, 2]), [9, 6]);
        assert_eq!(own(Some(3), Some(true)).types([0, 0]), [7, 0]);
        assert_eq!(own(Some(1), None).types([8, 2]), [8, 1]);
        assert_eq!([None, Some(true), Some(false)].map(|c| own(None, c).hack(3)), [3, 3, 2]);
    }
}
