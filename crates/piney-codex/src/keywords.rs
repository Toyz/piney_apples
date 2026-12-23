//! The Chaos Gate's keywords (`word_a1` .. `word_c4`) and the areas three
//! of them make on a server, through the game's own generator
//! (`piney_data::area::sim_generate_code`, `WORLD_MAN::SimGenerateCode`):
//! the field's kind, weather and time, its element and battle level as the
//! gate's screen shows them, the dungeon's floors, the enemies each place
//! registers and the items each of its lists can give, and the field
//! itself (`piney_data::field::generate`) for a map.

use piney_battle::enemy::entry::{self, EnemyLists};
use piney_battle::rules::exp::{self, AreaInfo};
use piney_data::area::{self, AreaCode, AreaTables, UNSET, WordAttrs};
use piney_data::field;
use piney_data::volume::Volume;
use piney_data::world::Server;

use crate::items::ItemId;
use crate::sources::AreaList;
use crate::text::Text;

/// A word's place in an address.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Slot {
    A,
    B,
    C,
}

impl Slot {
    pub const ALL: [Slot; 3] = [Slot::A, Slot::B, Slot::C];

    fn of(n: usize) -> Slot {
        Slot::ALL[n.min(2)]
    }

    pub fn letter(self) -> char {
        ['A', 'B', 'C'][self as usize]
    }
}

/// The kinds of field (`fieldType` 0-10), named for what stands in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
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

    /// The food `WORLD::SetFood` lays in it (none for the lake).
    pub fn food(self) -> Option<ItemId> {
        (self != FieldKind::Lake).then(|| ItemId::of_food(entry::field_food(self as i32)))
    }
}

/// What a word pins of the area (`WORDPARAM +0x0c .. +0x2c`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    FieldType(i32),
    DungeonSize(i32),
    Weather(i32),
    Ground(i32),
    Objects(i32),
    AreaLevel(i32),
    EnemyOffset(i32),
    ItemOffset(i32),
    CircleOffset(i32),
}

impl Pin {
    /// What it sets, in a player's words (the number where it is one a
    /// player can weigh).
    pub fn name(self) -> String {
        match self {
            Pin::FieldType(n) => {
                FieldKind::of(n).map_or("the kind of field".into(), |k| format!("the kind of field ({})", k.name()))
            }
            Pin::DungeonSize(_) => "the dungeon's size".into(),
            Pin::Weather(_) => "the sky".into(),
            Pin::Ground(_) => "the hills".into(),
            Pin::Objects(_) => "the scenery".into(),
            Pin::AreaLevel(n) => format!("the area level ({n})"),
            Pin::EnemyOffset(n) => format!("the enemies' strength ({n:+})"),
            Pin::ItemOffset(n) => format!("the treasure's worth ({n:+})"),
            Pin::CircleOffset(_) => "the magic circles".into(),
        }
    }
}

/// A keyword.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Word {
    /// `+0x04`, unique across the slots: the id the address is made of.
    pub id: i32,
    pub slot: Slot,
    /// 1-4: the table `word_<slot><group>` it is in.
    pub group: u8,
    pub text: Text,
    /// `+0x08`: of the three, the higher's pins win.
    pub priority: i32,
    pub pins: Vec<Pin>,
}

impl Word {
    fn of(w: &area::WordParam) -> Word {
        let a = &w.attrs;
        let set = |v: i32| (v != UNSET).then_some(v);
        let pins = [
            set(a.field_type).map(Pin::FieldType),
            (a.dungeon_size != 0).then_some(Pin::DungeonSize(a.dungeon_size)),
            set(a.weather).map(Pin::Weather),
            set(a.ground).map(Pin::Ground),
            set(a.object).map(Pin::Objects),
            set(a.area_level).map(Pin::AreaLevel),
            set(a.enemy_ofs).map(Pin::EnemyOffset),
            set(a.item_ofs).map(Pin::ItemOffset),
            set(a.circle_ofs).map(Pin::CircleOffset),
        ];
        Word {
            id: w.id,
            slot: Slot::of(w.slot),
            group: w.group,
            text: Text::read(w.text),
            priority: w.pri,
            pins: pins.into_iter().flatten().collect(),
        }
    }
}

/// A story area (`EVENTAREA_INFO`): fixed, made by its own address on its
/// own server, or (with none) by the story's `area` instruction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Story {
    /// `+0x00`, the event area number.
    pub code: i32,
    pub server: Option<Server>,
    /// The word ids of its address, where all three are keywords.
    pub words: Option<[i32; 3]>,
    /// `IsProtectArea`: `protect[1]` is set.
    pub protected: bool,
}

/// Where in an area: its field (or, with none, the lake its gate leads
/// into), or a floor of its dungeon (0 the first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Field,
    /// Field type 4's first dungeon, one floor (`game.dungeon` 0); its
    /// stairs down lead into the second, whose floors are the `Floor`s.
    Lake,
    Floor(u8),
}

impl Place {
    /// `ccGame.floor` there: -1 in a field (`ChangeArea(1, n)`), 0 in
    /// the lake.
    fn floor(self) -> i32 {
        match self {
            Place::Field => -1,
            Place::Lake => 0,
            Place::Floor(f) => i32::from(f),
        }
    }

    /// `ccGame.area` there: 1 a field, 2 a dungeon.
    fn area(self) -> i32 {
        match self {
            Place::Field => 1,
            Place::Lake | Place::Floor(_) => 2,
        }
    }

    pub fn name(self) -> String {
        match self {
            Place::Field => "field".into(),
            Place::Lake => "lake".into(),
            Place::Floor(f) => format!("floor {}", f + 1),
        }
    }

    /// Its column in the area's tables of enemies and treasure.
    pub fn column(self) -> String {
        match self {
            Place::Field => "Field".into(),
            Place::Lake => "Lake".into(),
            Place::Floor(f) => format!("F{}", f + 1),
        }
    }
}

/// How the area's dungeon is made, which decides its floors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dungeon {
    /// The story's own (`EditDungeon`): its floors down to the first
    /// without stairs down.
    Story,
    /// Generated (`DUNGEON::Generate`): `dungeonData[dungeonSize]`'s
    /// floors, four for the four-floor word.
    Random,
}

/// The weather `WORLD_MAN::GetWeather` gives.
pub fn weather_name(w: u32) -> &'static str {
    ["fine", "cloudy", "rain", "storm", "light snow", "heavy snow"].get(w as usize).copied().unwrap_or("fine")
}

/// The time `WORLD_MAN::GetTime` gives.
pub fn time_name(t: u32) -> &'static str {
    ["day", "evening", "night"].get(t as usize).copied().unwrap_or("night")
}

/// An area's Grunty foods (`GetFood()`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Foods {
    /// Lying about its field: none with a lake for one, or on a story map.
    pub field: Option<ItemId>,
    /// In its lake's box places.
    pub lake: Option<ItemId>,
    /// In its dungeon's.
    pub dungeon: ItemId,
}

/// The food of every lake (dungeon types 8 and 9).
pub fn lake_food() -> ItemId {
    ItemId::of_food(entry::dungeon_food(8))
}

/// An area an address makes on a server.
#[derive(Clone, Debug, PartialEq)]
pub struct Area {
    pub server: Server,
    pub words: [i32; 3],
    /// What the generator leaves: the merged attributes, the seeds.
    pub code: AreaCode,
    /// The story area these words make on this server.
    pub story: Option<i32>,
    /// `WORLD_MAN::GetFieldAttrb`: the element the gate shows, and the
    /// enemy and item lists' (type 6 for a story area's enemies).
    pub element: crate::Element,
    pub weather: u32,
    pub time: u32,
    /// The battle level the gate's screen shows (`ccAnalyzeEnemyList`).
    pub level: i32,
    /// The floors of the dungeon a player walks down (the second, below
    /// the lake, for field type 4), and how it is made.
    pub floors: u32,
    pub dungeon: Dungeon,
    pub foods: Foods,
    /// The `enemyTbl` rows each place registers (`ccRegisterEnemyList`).
    pub enemies: Vec<(Place, Vec<u16>)>,
    /// The items each area list can give at each place (`AreaItem`).
    pub items: Vec<(AreaList, Place, Vec<ItemId>)>,
    /// The story area's field is a map of its own (`EVENTAREA_INFO.model`
    /// set: `WORLD_MAN.eventmap`), not a generated one.
    pub story_map: bool,
    /// What `WORLD::Generate` takes, None for field type 4 (no field) and
    /// for a story map.
    pub field: Option<field::Params>,
    /// The Spring of Myst: in the place whose dungeon is of a lake type
    /// (8, 9), its kind the area's `bgnum`.
    pub spring: Option<crate::spring::Spring>,
}

impl Area {
    /// Field type 4: no field, the gate leads into a lake, a dungeon of
    /// one floor whose stairs down lead into the area's dungeon.
    pub fn lake(&self) -> bool {
        self.code.attrs.field_type == 4
    }

    /// The address as the console's `gate` takes it: its words, or their
    /// ids where a slot holds one of its texts twice (under two ids).
    pub fn console(&self, words: &[Word]) -> String {
        let text = |id: i32| words.iter().find(|w| w.id == id).map(|w| w.text.plain().trim().to_string());
        let texts = self.words.map(|id| text(id).unwrap_or_default());
        let twice = self.words.iter().zip(&texts).any(|(&id, t)| {
            let slot = words.iter().find(|w| w.id == id).map(|w| w.slot);
            words.iter().filter(|w| Some(w.slot) == slot && w.text.plain().trim().eq_ignore_ascii_case(t)).count() > 1
        });
        match twice {
            true => format!("gate {} {} {}", self.words[0], self.words[1], self.words[2]),
            false => format!("gate {}", texts.join(" ")),
        }
    }
}

/// The volume's keywords and story areas, and what makes areas of them.
#[derive(Debug)]
pub struct Keywords {
    volume: Volume,
    tables: &'static AreaTables,
    lists: EnemyLists,
    pub words: Vec<Word>,
    pub stories: Vec<Story>,
}

impl Keywords {
    pub(crate) fn of(v: Volume) -> Keywords {
        let tables = <AreaTables as piney_data::store::Table>::of(v);
        let words: Vec<Word> = tables.words.iter().map(Word::of).collect();
        let stories = tables
            .events
            .iter()
            .take(tables.search())
            .map(|e| {
                let ids = [0, 1, 2].map(|p| tables.word_from_event(e.code, p, false).map(|w| w.id));
                Story {
                    code: e.code,
                    server: e.has_words().then(|| Server::from_index(e.server)).flatten(),
                    words: match ids {
                        [Some(a), Some(b), Some(c)] => Some([a, b, c]),
                        _ => None,
                    },
                    protected: e.protect[1] != 0,
                }
            })
            .collect();
        Keywords { volume: v, tables, lists: EnemyLists::of(v), words, stories }
    }

    pub fn word(&self, id: i32) -> Option<&Word> {
        self.words.iter().find(|w| w.id == id)
    }

    /// The word of `slot` whose text is `text`, in any case (some end in
    /// a space, which is not typed).
    pub fn word_named(&self, slot: Slot, text: &str) -> Option<&Word> {
        let text = text.trim();
        self.words.iter().find(|w| w.slot == slot && w.text.plain().trim().eq_ignore_ascii_case(text))
    }

    /// An address typed: three keywords in order (a keyword may be two
    /// words, so every split is tried), or their three ids.
    pub fn parse_address(&self, text: &str) -> Option<[i32; 3]> {
        let t: Vec<&str> = text.split_whitespace().collect();
        let ids: Vec<i32> = t.iter().filter_map(|w| w.parse().ok()).collect();
        if let [a, b, c] = ids[..]
            && t.len() == 3
        {
            let ok = [a, b, c].iter().zip(Slot::ALL).all(|(&id, s)| self.word(id).is_some_and(|w| w.slot == s));
            return ok.then_some([a, b, c]);
        }
        let n = t.len();
        (1..n).flat_map(|i| (i + 1..n).map(move |j| (i, j))).find_map(|(i, j)| {
            let a = self.word_named(Slot::A, &t[..i].join(" "))?;
            let b = self.word_named(Slot::B, &t[i..j].join(" "))?;
            let c = self.word_named(Slot::C, &t[j..].join(" "))?;
            Some([a.id, b.id, c.id])
        })
    }

    /// The area `words` make on `server` (`SimGenerateCode` with the save
    /// flag area 71 reads clear), None where a word is not in its slot.
    pub fn area(&self, server: Server, words: [i32; 3]) -> Option<Area> {
        let t = self.tables;
        let s = server as i32;
        let code = area::sim_generate_code(t, words[0], words[1], words[2], s, false)?;
        let a = &code.attrs;
        let story = (code.event != 0).then_some(code.event);
        let info = story.and_then(|e| t.event_area_info(e, false));
        let attr = field_attr(a);
        let by_level = 25 * (a.area_level - 1) + 10;
        // The gate's level and the field's enemies: a story area's list 6
        // at its own rank (by the level where it has none), held at 0.
        let ev_enemy = info.map_or(UNSET, |e| e.enemy);
        let (kind, rank) = match story {
            Some(_) => (6, (if ev_enemy != UNSET { ev_enemy } else { by_level + a.enemy_ofs }).max(0)),
            None => (attr, by_level + a.enemy_ofs),
        };
        let level_of = |id: i32| {
            let rows = piney_data::tables::battle::of(self.volume).enemies;
            usize::try_from(id).ok().and_then(|i| rows.get(i)).map(|r| i32::from(r.param.base.level))
        };
        let level = entry::analyze_levels(self.volume, &self.lists, s, kind, rank, entry::REGISTER_RANGE, level_of);
        let has_field = a.field_type != 4;
        // The dungeon below: `game.dungeon` 0, or 1 under field type 4's
        // lake (`DUNGEON::DUNGEON` clears `isEventArea` for that lake).
        let main = usize::from(!has_field);
        let types = code.dungeon_type(t, false);
        let dt = piney_data::dungeon::tables_of(self.volume);
        let story_floors = story.and_then(|e| piney_data::dungeon::story_floors(dt, e, main as i32));
        let (dungeon, floors) = match story_floors {
            Some(n) => (Dungeon::Story, n),
            None => {
                let max = u32::try_from(code.level_max).unwrap_or(0);
                (Dungeon::Random, piney_data::dungeon::random_floors(types[main], max, words[0] as u32))
            }
        };
        let places: Vec<Place> = [if has_field { Place::Field } else { Place::Lake }]
            .into_iter()
            .chain((0..floors.min(u32::from(u8::MAX))).map(|f| Place::Floor(f as u8)))
            .collect();
        // ccRegisterDifficultyEnemy reads dungeonType[game.dungeon].
        let type_at = |p: Place| match p {
            Place::Floor(_) => types[main],
            Place::Field | Place::Lake => types[0],
        };
        let spring = places.iter().find_map(|&p| {
            let lake = p != Place::Field && piney_data::dungeon::is_lake(type_at(p));
            lake.then_some(crate::spring::Spring { place: p, bgnum: a.weather })
        });
        let enemies = places
            .iter()
            .map(|&p| {
                let dungeon_type = i32::from(type_at(p));
                let d = entry::DifficultyIn {
                    area: p.area(),
                    server: s,
                    field: code.event,
                    floor: p.floor(),
                    dungeon_type,
                    area_level: a.area_level,
                    enemy_ofs: a.enemy_ofs,
                    ev_enemy,
                    field_attr: attr,
                };
                let rows = entry::difficulty(self.volume, &d).map_or_else(Vec::new, |(sv, ty, rank)| {
                    entry::list_rows(self.volume, &self.lists, sv, ty, rank, entry::REGISTER_RANGE)
                });
                (p, rows.into_iter().filter_map(|r| u16::try_from(r).ok()).collect())
            })
            .collect();
        // AreaItem: a story field's own item level, else the words'.
        let base = match info {
            Some(e) if story.is_some() => e.item,
            _ => by_level + a.item_ofs,
        };
        let f = piney_data::tables::fieldui::of(self.volume);
        let lists = [
            f.item_box_list,
            f.danger_item_box_list,
            f.suka_item_box_list,
            f.area_item_list,
            f.idol_item_list,
            f.idol_sub_item_list,
        ];
        let mut items = Vec::new();
        for (list, table) in AreaList::ALL.into_iter().zip(lists) {
            for &p in &places {
                let at = AreaInfo { server: s, field_attr: attr, floor: p.floor(), base };
                let mut got: Vec<ItemId> = (0..5)
                    .map(|roll| {
                        let (_, row, n) = exp::area_entry(list.kind(), &at, roll);
                        exp::list_entry(table, row, n)
                    })
                    .filter_map(ItemId::of_code)
                    .collect();
                got.sort();
                got.dedup();
                items.push((list, p, got));
            }
        }
        let story_map = story.is_some() && info.is_some_and(|e| e.model != 0);
        let field = (has_field && !story_map).then(|| field::Params {
            seed: code.field_seed,
            field_type: a.field_type as u32,
            weather: a.weather as u32,
            ground: a.ground as u32,
            object: a.object as u32,
            event: code.event,
            protect: t.is_protect_area(code.event, false),
            skip_init: false,
        });
        let field_food = FieldKind::of(a.field_type).filter(|_| !story_map).and_then(FieldKind::food);
        let foods = Foods {
            field: field_food,
            lake: (!has_field && piney_data::dungeon::is_lake(types[0])).then(lake_food),
            dungeon: ItemId::of_food(entry::dungeon_food(types[main])),
        };
        let skies = field::skies(a.field_type as u32);
        Some(Area {
            server,
            words,
            story,
            element: crate::Element::from_index(attr as usize).unwrap_or(crate::Element::Earth),
            weather: skies.weather(a.weather as u32),
            time: skies.time(a.weather as u32),
            level,
            floors,
            dungeon,
            foods,
            enemies,
            items,
            story_map,
            field,
            spring,
            code,
        })
    }

    /// The food in the box places of a generated dungeon under a field of
    /// `kind` (below the lake for a lake's).
    pub fn dungeon_food(&self, kind: FieldKind) -> ItemId {
        let types = self.tables.dungeon_rule().types(kind as u32, 0, 0, false);
        ItemId::of_food(entry::dungeon_food(types[usize::from(kind == FieldKind::Lake)]))
    }

    /// Whether story area `code` has no field but a lake (field type 4):
    /// its first dungeon is the lake.
    pub fn story_lake(&self, code: i32) -> bool {
        let t = self.tables;
        match self.stories.iter().find(|s| s.code == code).and_then(|s| Some((s.server?, s.words?))) {
            Some((server, [a, b, c])) => {
                area::sim_generate_code(t, a, b, c, server as i32, false).is_some_and(|x| x.attrs.field_type == 4)
            }
            None => t.event_area_info(code, false).is_some_and(|e| e.field_type == 4),
        }
    }

    /// The story area `code`'s own area, on its server.
    pub fn story_area(&self, code: i32) -> Option<Area> {
        let s = self.stories.iter().find(|s| s.code == code)?;
        self.area(s.server?, s.words?)
    }
}

/// `WORLD_MAN::GetFieldAttrb()` on the merged attributes.
fn field_attr(a: &WordAttrs) -> i32 {
    piney_data::area::field_attr(a.field_type, a.weather)
}

/// A field map's side, in height cells.
pub const CELLS: usize = field::MAP;

/// The map's colours: the ground in five bands of height, low to high,
/// then the scenery's chips, the dungeon's entrance and the start.
pub const GROUND: [[u8; 3]; 5] = [[22, 58, 40], [34, 84, 52], [52, 112, 64], [86, 140, 78], [132, 170, 104]];
pub const SCENERY: [u8; 3] = [92, 64, 44];
pub const ENTRANCE: [u8; 3] = [232, 72, 72];
pub const START: [u8; 3] = [255, 224, 122];
const EDGE: [u8; 3] = [16, 16, 16];

/// A field's map: the generated heights in [`GROUND`]'s five bands, the
/// scenery's chips, the dungeon's entrance and the start as marks three
/// chips wide with a dark rim; a colour per height cell, `CELLS` x
/// `CELLS` with y down the rows. Or why the generator gave up.
pub fn field_map(v: Volume, p: &field::Params) -> Result<Vec<[u8; 3]>, String> {
    let t = field::tables_of(v);
    let f = field::generate(t, p).map_err(|e| e.to_string())?;
    let heights = f.heights();
    let (lo, hi) = heights.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &h| (lo.min(h), hi.max(h)));
    let span = (hi - lo).max(1.0);
    let mut px = vec![[0u8; 3]; CELLS * CELLS];
    for x in 0..CELLS {
        for y in 0..CELLS {
            let band = (((f.height(x, y) - lo) / span) * 5.0) as usize;
            px[y * CELLS + x] = GROUND[band.min(4)];
        }
    }
    // Marks at an edge are cut there, not wrapped round to the other.
    let mut cell = |x: i64, y: i64, c: [u8; 3]| {
        if let (Ok(x @ 0..CELLS), Ok(y @ 0..CELLS)) = (usize::try_from(x), usize::try_from(y)) {
            px[y * CELLS + x] = c;
        }
    };
    // A chip is 2 x 2 cells.
    for o in &f.objects {
        for cx in o.x..o.x + o.w {
            for cy in o.y..o.y + o.h {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    cell(i64::from(cx * 2 + dx), i64::from(cy * 2 + dy), SCENERY);
                }
            }
        }
    }
    let mut mark = |chip: [u32; 2], c: [u8; 3]| {
        let (x, y) = (i64::from(chip[0]) * 2, i64::from(chip[1]) * 2);
        for dx in -3..5 {
            for dy in -3..5 {
                let rim = dx == -3 || dx == 4 || dy == -3 || dy == 4;
                cell(x + dx, y + dy, if rim { EDGE } else { c });
            }
        }
    };
    if let Some(e) = f.entrance {
        mark(e, ENTRANCE);
    }
    mark(f.start, START);
    Ok(px)
}
