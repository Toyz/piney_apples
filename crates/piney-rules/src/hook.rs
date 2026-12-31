//! The hooks: the points where the port's game code asks the rules, each
//! with a plain data view of what happened (docs/port/rules.md). A view
//! holds values only (ids, rows, places as the game holds them), never a
//! reference into the game, so it serialises as it is for a host outside
//! Rust. New hooks are added as new variants; a rule names the ones it
//! listens to in its manifest.

use std::collections::BTreeMap;

use piney_data::area::plan::Plan;
pub use piney_events::Source;
use serde::de::{self, Deserializer, Visitor, value};
use serde::{Deserialize, Serialize};

use crate::healing::{Origin, Pool};
use crate::mail::MailId;
use crate::put::Point;

/// The hooks, each listed once: its kind, the variant that carries its view
/// (the structure of the same name) and the name a script's function has.
macro_rules! hooks {
    ($($hook:ident),+ $(,)?) => {
        /// Which hook, as a manifest lists them.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
        #[non_exhaustive]
        pub enum HookKind {
            $($hook,)+
        }

        impl HookKind {
            pub const ALL: &[HookKind] = &[$(HookKind::$hook,)+];

            /// Its name in small letters: `dungeon_entered`.
            pub fn name(self) -> String {
                small(match self {
                    $(HookKind::$hook => stringify!($hook),)+
                })
            }

            /// What its view has in it, by name.
            pub fn fields(self) -> &'static [&'static str] {
                match self {
                    $(HookKind::$hook => fields_of::<$hook>(),)+
                }
            }
        }

        /// A hook and its view.
        #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[non_exhaustive]
        pub enum Hook {
            $($hook($hook),)+
        }

        impl Hook {
            pub fn kind(&self) -> HookKind {
                match self {
                    $(Hook::$hook(_) => HookKind::$hook,)+
                }
            }
        }
    };
}

/// The names of the fields of `T`, which is what it asks for to be made of.
fn fields_of<'de, T: Deserialize<'de>>() -> &'static [&'static str] {
    struct Asked<'a>(&'a mut &'static [&'static str]);

    impl<'de> Deserializer<'de> for Asked<'_> {
        type Error = value::Error;

        fn deserialize_struct<V: Visitor<'de>>(
            self,
            _: &'static str,
            fields: &'static [&'static str],
            of: V,
        ) -> Result<V::Value, value::Error> {
            *self.0 = fields;
            self.deserialize_any(of)
        }

        fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, value::Error> {
            Err(de::Error::custom("asked, and given nothing"))
        }

        serde::forward_to_deserialize_any! {
            bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit
            unit_struct newtype_struct seq tuple tuple_struct map enum identifier ignored_any
        }
    }

    let mut fields: &'static [&'static str] = &[];
    let _ = T::deserialize(Asked(&mut fields));
    fields
}

hooks! {
    DungeonEntered,
    StatueOpened,
    RoomLeft,
    DungeonLeft,
    GameStarted,
    SettingsChanged,
    DesktopEntered,
    MailSent,
    MailRead,
    MailReplied,
    GruntyFed,
    Operate,
    Draw,
    ItemNamed,
    MapDrawn,
    PlaceMade,
    Arrived,
    InfectionMoved,
    ExperienceGained,
    ActionButton,
    WallMet,
    FightBegan,
    FightEnded,
    BlowLanded,
    SkillUsed,
    Healed,
    MemberFell,
    MemberRevived,
    FoeMet,
    FoeFelled,
    ProtectBroken,
    FoeDrained,
    ItemGot,
    ItemSold,
    ItemUsed,
    ItemGiven,
    SkillLearned,
    LevelGained,
    StoryEnded,
    FieldLeft,
    AreaNamed,
    ReplyNamed,
    SkillsListed,
    FluteBlown,
    SaddleButton,
    ItemShown,
    Chord,
    ButtonHeld,
    StorageListed,
    ShopListed,
    TownsListed,
    MusicChosen,
    ScreenDrawn,
    MenuOpened,
    MenuAnswered,
    FoesChosen,
    PortalOpened,
    SpotEntered,
    SpotLeft,
    AreaMade,
    LineSaid,
    SignalSent,
    AreaCleared,
}

/// `DungeonEntered` as `dungeon_entered`.
fn small(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 2);
    for c in name.chars() {
        if c.is_ascii_uppercase() && !out.is_empty() {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Which dungeon: `game.server`, the area's three words (`WORLD_MAN` A, B,
/// C), `game.dungeon`, and `dungeonSeed[dungeon]` its layout came from (so
/// a reseeded dungeon is another one).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DungeonKey {
    pub server: i32,
    pub words: [i32; 3],
    pub dungeon: i32,
    pub seed: u32,
}

/// The entry control's list an object is on: a magic portal, or a
/// gimmick (a box, a food, a statue, a breakable).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Object {
    Portal,
    Gimmick,
}

/// An object of a dungeon: its list, its row (a gimmick's `gimTbl` row,
/// a portal's circle row), its room and its place (x and y as the setter
/// put them, the floats' bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Thing {
    pub object: Object,
    pub row: i32,
    pub floor: i32,
    pub block: i32,
    pub at: [u32; 2],
}

impl Thing {
    /// The same object on another entry: list, row and room, and within a
    /// unit of the place (a portal's `w2p`/`p2w` round trip may move its
    /// last bit).
    pub fn matches(&self, other: &Thing) -> bool {
        let near = |a: u32, b: u32| (f32::from_bits(a) - f32::from_bits(b)).abs() < 1.0;
        (self.object, self.row, self.floor, self.block) == (other.object, other.row, other.floor, other.block)
            && near(self.at[0], other.at[0])
            && near(self.at[1], other.at[1])
    }
}

/// An object the dungeon's setters just made, with the handle an
/// [`crate::Action::Remove`] names it by (good for this hook only).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    pub handle: u32,
    pub thing: Thing,
}

/// A dungeon's statue, as `SetIDOL` makes it: a Gott statue (rows 38-43,
/// by the field's attribute), the Zeit statue (44, `timeSym`) or a lake's
/// spring (20).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Statue {
    Gott,
    Zeit,
    Spring,
}

impl Statue {
    pub fn of_row(row: i32) -> Option<Statue> {
        match row {
            38..=43 => Some(Statue::Gott),
            44 => Some(Statue::Zeit),
            20 => Some(Statue::Spring),
            _ => None,
        }
    }
}

/// The statue of the dungeon the party is in, in whichever room of it; where
/// there are two, the one in the party's room if one is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Idol {
    pub kind: Statue,
    pub floor: i32,
    pub block: i32,
    pub at: Point,
    /// The way it looks, in degrees, as [`crate::put::Thing`] has it.
    pub turn: i32,
    /// Whether somebody has opened it since the dungeon was entered.
    pub opened: bool,
}

/// A dungeon entered from outside: `WORLD_MAN::EntryGimmick`'s setters ran
/// (`SetItemBox`, `SetMagicCircle`, `SetIDOL`, every draw made). What kind
/// of dungeon (a story one, a lake's, the statue its idol slot makes, if
/// it has one) and what they made, in the lists' order.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fresh {
    pub story: bool,
    pub lake: bool,
    pub statue: Option<Statue>,
    pub placed: Vec<Placed>,
}

/// A room of a dungeon set up, after the setters and before the room's
/// breakables (`EntryBreakObject`). Actions: [`crate::Action::Remove`]
/// (with `fresh` only) and [`crate::Action::Breakables`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonEntered {
    pub key: DungeonKey,
    /// `game.field` (14 the tutorial's).
    pub field: i32,
    pub floor: i32,
    pub block: i32,
    pub fresh: Option<Fresh>,
    /// The room's breakables' dummies, each drawn a row (`fieldrand(4)`)
    /// whatever a rule does.
    pub breakables: usize,
}

/// A room or the dungeon is left with a statue on the lists opened
/// (`ItemIdolMenu` takes it to act 1, then 2): before [`RoomLeft`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatueOpened {
    pub key: DungeonKey,
    pub statue: Statue,
    pub row: i32,
}

/// A room of the dungeon left (to another room or out): each breakable
/// dummy's row while its object stands at rest, None once broken (empty
/// when the room has none).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomLeft {
    pub key: DungeonKey,
    pub floor: i32,
    pub block: i32,
    pub breakables: Vec<Option<i32>>,
}

/// The dungeon left (after its last room's [`RoomLeft`]): what the setters
/// placed that still stands (on the lists, not a portal's own, at rest).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DungeonLeft {
    pub key: DungeonKey,
    pub standing: Vec<Thing>,
}

/// A game begins: a new game (`NewGame(0)` done), or a save carried in
/// from the volume before (CONVERT's `ConvGame` done). Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameStarted {
    pub carried: bool,
}

/// The rule is on and its settings are others than it was last told of:
/// `first` where it was not on before, or the game has only now been begun or
/// loaded. In the first frame of a stage that has a save, and what holds until
/// it is taken back, a [`crate::Action::CarryLimit`], is best said here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsChanged {
    pub first: bool,
}

/// The desktop set up (`ccSetupDesktop`); `first` when it comes from the
/// title (a new game, a load, CONVERT). Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopEntered {
    pub first: bool,
    /// How many times the player has gone to an area by a Chaos Gate.
    pub areas: i32,
    /// This volume's story is over.
    pub ended: bool,
}

/// The game's scripts sent mail `mail` (`mail`, `mail_vol`), right after
/// the game's own delivery; `play` false when a later volume's boot brings
/// an earlier event forward (delivered already read). Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailSent {
    pub mail: i16,
    pub play: bool,
}

/// A mail read to its end in the mailer; `port` names a rule's mail.
/// Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailRead {
    pub mail: u16,
    pub port: Option<MailId>,
}

/// A mail replied to with the mailer's first (0) or second (1) answer.
/// Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailReplied {
    pub mail: u16,
    pub port: Option<MailId>,
    pub answer: u8,
}

/// A trap (a gimmick's `skillID`, as `TrapBoxMenu` and `TrapObjMenu` name
/// it).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Trap {
    /// Skill 1.
    Explosion,
    /// Skill 156.
    PoisonGas,
    /// Skill 162.
    CursedGas,
    /// Any other skill: the menu shows no trap line.
    Other(i16),
}

impl Trap {
    pub fn of_skill(skill: i16) -> Trap {
        match skill {
            1 => Trap::Explosion,
            156 => Trap::PoisonGas,
            162 => Trap::CursedGas,
            n => Trap::Other(n),
        }
    }
}

/// A field object by its base type, the menu the action button opens on
/// it (`ccThGameCtrl`'s table; docs/engine/field-ui.md, the field objects).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ObjectKind {
    /// 0x4000, `ItemBoxMenu`.
    Box,
    /// 0x8000, `TrapBoxMenu`: row 1, from a story row, a portal or a
    /// fallen enemy.
    TrappedBox,
    /// 0x10000, `ItemObjMenu`: a wooden box, barrel, jar ...
    Breakable,
    /// 0x20000, `TrapObjMenu`.
    TrappedBreakable,
    /// 0x40000, `SymbolMenu`.
    Symbol,
    /// 0x80000, `VirusMenu`.
    VirusCrystal,
    /// 0x100000, `ItemIdolMenu`: a Gott statue.
    Statue,
    /// 0x200000, `TimeIdolMenu`: the Zeit statue.
    TimeStatue,
    /// 0x400000: a lake's Spring of Myst.
    Spring,
    /// 0x800000, `FoodMenu`: a Grunty food.
    Food,
}

impl ObjectKind {
    /// The kind a target of these base type flags is, if an object.
    pub fn of_flags(flags: u32) -> Option<ObjectKind> {
        const TABLE: [(u32, ObjectKind); 10] = [
            (0x4000, ObjectKind::Box),
            (0x8000, ObjectKind::TrappedBox),
            (0x1_0000, ObjectKind::Breakable),
            (0x2_0000, ObjectKind::TrappedBreakable),
            (0x4_0000, ObjectKind::Symbol),
            (0x8_0000, ObjectKind::VirusCrystal),
            (0x10_0000, ObjectKind::Statue),
            (0x20_0000, ObjectKind::TimeStatue),
            (0x40_0000, ObjectKind::Spring),
            (0x80_0000, ObjectKind::Food),
        ];
        TABLE.iter().find(|(m, _)| flags & m != 0).map(|&(_, k)| k)
    }
}

/// What the action button is on, whose blow it was, whom somebody aims at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Target {
    /// A field object: its kind, its gimmick row, and its trap when it is
    /// a trapped one.
    Object { kind: ObjectKind, row: i32, trap: Option<Trap> },
    /// A party member (by `spcTbl` code).
    Member(i32),
    /// A town's or a field's NPC (by `npcTbl` code).
    Npc(i32),
    /// Someone a rule has put there ([`crate::put::Person`]): the rule, and
    /// what it calls them.
    Person { rule: String, who: String },
    /// A spot a rule has put there ([`crate::put::Site`]), likewise.
    Spot { rule: String, who: String },
    /// A foe, by its row of `enemyTbl`, or of `bossTbl` for a boss, and what
    /// a rule calls it ([`Foe`]).
    Foe { boss: bool, row: i32, rule: Option<String>, who: Option<String> },
    /// Anything else, by its base type flags.
    Other(u32),
}

/// The action button on a target (`ccEvent::CheckOperate(9)` passed, no
/// event takes it), before the menu it opens: `menu` that menu
/// (`openReqNum`), 0 where the game has none for it. Actions:
/// [`crate::Action::UseItem`] and [`crate::Action::Taken`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Operate {
    pub target: Target,
    pub menu: u16,
}

/// What the session runs, whose frames are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Stage {
    Title,
    Desktop,
    TopPage,
    /// The World: a town, a field or a dungeon.
    Area,
}

/// The port asks how the frames are drawn: at each new stage and in each new
/// place, and when the rules change or what one that hears this keeps. Action:
/// [`crate::Action::Look`]; with none, the GS's own drawing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Draw {
    pub stage: Stage,
    /// Where in The World; None elsewhere.
    pub at: Option<Place>,
}

/// An item, with what the game's tables have of it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    /// 0 to 5 the weapons of Twin Blade, Blademaster, Heavy Blade, Heavy
    /// Axe, Long Arm and Wavemaster, 6 to 9 head, body, hands and legs; past
    /// those no equipment.
    pub cat: i32,
    pub id: i32,
    /// Equipment's level, which its description names ("Lv. 7"); else 0.
    pub level: i32,
    /// Armor's weight (`ccEquipParam.level`), 1 to 3; else 0.
    pub weight: i32,
    pub price: i32,
    /// What equipment adds to its wearer; else nothing.
    pub adds: Adds,
}

/// What a piece adds to its wearer's parameters (`ccCharParamElement`), as
/// the menus list them; below 0 it takes away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Adds {
    pub physical: Power,
    pub magical: Power,
    /// Earth, water, fire, wood, thunder and darkness.
    pub elements: [i32; 6],
    pub mind: i32,
    pub body: i32,
}

/// The physical or the magical four of [`Adds`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Power {
    pub attack: i32,
    pub defence: i32,
    pub accuracy: i32,
    pub evasion: i32,
}

/// Someone an item can be for: what their job may wear, and what they do.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wearer {
    /// By `spcTbl` code (0 Kite).
    pub member: i32,
    /// The job's weapon category and the heaviest armor it bears.
    pub weapon: i32,
    pub weight: i32,
    pub worn: Vec<Item>,
}

impl Wearer {
    pub fn may_wear(&self, item: &Item) -> bool {
        (item.cat == self.weapon || (6..=9).contains(&item.cat)) && item.weight <= self.weight
    }

    /// What is worn where an item of category `cat` goes.
    pub fn worn_in(&self, cat: i32) -> Option<&Item> {
        self.worn.iter().find(|w| w.cat == cat)
    }
}

/// A list of the field's menus is about to draw an item's name, as it does
/// every frame. Actions: [`crate::Action::Colour`], [`crate::Action::Icon`];
/// with none, the game's.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemNamed {
    /// The menu, by the game's number (docs/engine/field-ui.md, "Every menu
    /// number"): 5 Items, 8 Status, 52 Buy, 63 Equipment ...
    pub menu: i32,
    pub item: Item,
    /// Drawn grey: of no use there.
    pub greyed: bool,
    /// The member the page is of, on a page of one member's equipment.
    pub member: Option<i32>,
    /// The piece is one that member wears.
    pub worn: bool,
    /// That member, or the party.
    pub wearers: Vec<Wearer>,
    /// What Kite carries.
    pub bag: Vec<Item>,
}

/// Which map.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Map {
    Town,
    Field,
    /// The floor the party is on.
    Dungeon,
}

/// What a map marks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Mark {
    /// A magic portal, or a gimmick (a box, a food, a statue, a spring).
    Thing(Thing),
    StairsUp,
    StairsDown,
}

/// The corner's map is about to be drawn, as it is every frame out of
/// battle until the player turns it off. Action:
/// [`crate::Action::Reveal`]; with none, the game's own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapDrawn {
    pub map: Map,
    /// The marks it leaves out: a field's portals until a Fairy's Orb is
    /// spent there (`WORLD::ShowMap`), and what stands in a dungeon's rooms
    /// until they are entered or an orb is spent (`DUNGEON::ShowMap`).
    pub hidden: Vec<Mark>,
}

/// An area out of the Chaos Gate: `game.server`, its three words
/// (`WORLD_MAN` A, B, C) and `game.field` (0 for one made of keywords, a
/// story area's number else).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct AreaKey {
    pub server: i32,
    pub words: [i32; 3],
    pub field: i32,
}

/// A field left, for its dungeon, a town or a scene of the story: what its
/// setters placed that still stands (as [`DungeonLeft`]'s). They place it
/// all again as it is next entered. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldLeft {
    pub area: AreaKey,
    pub standing: Vec<Thing>,
}

/// A page of the Chaos Gate is about to write an area's three words, as it
/// does every frame: a row of the Word List or of the history, or the
/// address on the keyword screen once all three are there. Action:
/// [`crate::Action::Colour`]; with none, the game's white.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaNamed {
    /// The page, by the game's number (docs/engine/field-ui.md, "Every menu
    /// number"): 57 Random, 58 New Keyword, 59 Word List, 60 the history ...
    pub menu: i32,
    pub area: AreaKey,
}

/// The mailer asks for a reply and is about to write one of the two it has,
/// as it does every frame. Action: [`crate::Action::Colour`]; with none, the
/// game's white.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplyNamed {
    /// The mail to reply to; `port` names a rule's.
    pub mail: u16,
    pub port: Option<MailId>,
    /// This reply: the upper one (0) or the lower (1).
    pub answer: u8,
    /// What the story does for each of the two; nothing for a rule's mail.
    pub answers: [Answer; 2],
}

/// What the story's scripts do for a reply.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer {
    /// The mails that come of it, some once the character likes Kite enough.
    pub mails: Vec<u16>,
    /// How much more the character likes Kite.
    pub friendship: i32,
    /// This character's mails are over with it, or with the one it brings.
    pub ends: bool,
}

/// Each mail's two replies ([`ReplyNamed`]), those of which the scripts ask
/// which it was.
pub type Answers = BTreeMap<u16, [Answer; 2]>;

/// Somewhere in The World with a map of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Place {
    Town {
        server: i32,
        town: i32,
    },
    Field {
        area: AreaKey,
    },
    /// A floor of the area's dungeon (`game.dungeon`, `game.floor`), all its
    /// rooms.
    Floor {
        area: AreaKey,
        dungeon: i32,
        floor: i32,
    },
}

/// So many of an item.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Carried {
    pub cat: i32,
    pub id: i32,
    pub count: i32,
}

/// Another place of The World is there, and nothing of it has been seen yet:
/// what is put there now has been there all along. Its [`Arrived`] is to come,
/// if the player gets to act there. Once for each coming, not for each room of
/// a floor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceMade {
    pub at: Place,
}

/// The party has come to another place, and this is the first frame there on
/// which the player could open PERSONAL: no event holds the menus and none is
/// up. Once for each coming, not for each room of a floor. Action:
/// [`crate::Action::UseItem`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Arrived {
    pub at: Place,
    /// Where from; None on logging in.
    pub from: Option<Place>,
    /// The marks the place's map leaves out, as [`MapDrawn`] has them, the
    /// player's map on or off.
    pub hidden: Vec<Mark>,
    /// What Kite carries, key items aside.
    pub bag: Vec<Carried>,
}

/// What moves Kite's infection (`saveData.erosion`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum InfectedBy {
    /// A Data Drain, by its skill: 2 Data Drain, 3 Drain Arc, 4 2128 Drain,
    /// 5 Drain Heart.
    Drain { skill: i32 },
    /// The foes felled on this frame.
    Felled,
}

/// Kite's infection has moved, in per cent: up after a Data Drain, its drops
/// picked and its side effect still to be rolled (a drain that finds it full
/// moves it from 100 to 100), or down by the foes felled. Action:
/// [`crate::Action::Infection`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InfectionMoved {
    pub from: i32,
    pub to: i32,
    pub by: InfectedBy,
}

/// What a character is given experience for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum EarnedBy {
    /// A foe of this level felled.
    Felled { level: i32 },
}

/// A character is given experience: at a foe felled each of the party still
/// standing, and each member out of it who shares, one after the other. Not
/// at level 99. Action: [`crate::Action::Experience`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExperienceGained {
    /// Who, by `spcTbl` code: 0 is Kite.
    pub member: i32,
    pub in_party: bool,
    pub level: i32,
    /// What they have towards the next level, 1000 to each.
    pub experience: i32,
    /// What the game gives.
    pub gained: i32,
    /// What it gives one of their level who is in the party. Out of it they
    /// get 60 % of that.
    pub full: i32,
    pub by: EarnedBy,
}

/// What Kite's command target is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Aim {
    pub at: Target,
    /// A blow of his from where he stands lands on it.
    pub in_reach: bool,
}

/// The game reads the action button: each frame, pushed or not, on which
/// Kite is his own master and free to act (no menu up, no skill running that
/// bars one, not down or held, operation 9 open), and each frame an event
/// waits for the player's blows. Action: [`crate::Action::Push`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionButton {
    /// Pushed on this frame, which is what the game goes by.
    pub pushed: bool,
    /// Down.
    pub held: bool,
    pub target: Option<Aim>,
    /// A blow of his still runs: the game starts no other until it is over.
    pub busy: bool,
    /// The party is in a fight.
    pub in_battle: bool,
}

/// A wall is in Kite's way: it stops his step of this frame or turns it
/// aside, or pushes him out where he stands in it. Each frame it does.
/// Places are in whole units of the world, x and y. Action:
/// [`crate::Action::Pass`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WallMet {
    pub on: Map,
    pub from: [i32; 2],
    /// Where the step ends without the wall, and with it.
    pub to: [i32; 2],
    pub instead: [i32; 2],
    /// The party is in a fight.
    pub in_battle: bool,
}

/// A foe, by its row of `enemyTbl`, or of `bossTbl` for a boss (each form
/// of one has its own).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Foe {
    pub boss: bool,
    pub row: i32,
    /// The rule that has put it there or made it what it is, and what that
    /// calls it ([`crate::put::Traits`]).
    pub rule: Option<String>,
    pub who: Option<String>,
    /// Where it is at the frame's end.
    pub pos: Option<Point>,
}

/// A foe has come into a fight: an enemy as it is put there, a boss as its
/// fight begins, and each later form of it. Mail actions, as at every hook
/// from here on: what each tells of has been done, and is in the save. And
/// [`crate::Action::Make`] and [`crate::Action::Scale`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoeMet {
    pub foe: Foe,
    pub at: Option<Place>,
}

/// A foe has fallen: an enemy at the end of its death, a boss as it leaves
/// with no HP (its last form only). Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoeFelled {
    pub foe: Foe,
    pub at: Option<Place>,
}

/// A foe's Protect has been broken: Data Drain works on it now. Mail
/// actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProtectBroken {
    pub foe: Foe,
    pub at: Option<Place>,
}

/// A foe has been Data Drained, and the items that gave. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoeDrained {
    pub foe: Foe,
    pub got: Vec<Carried>,
    pub at: Option<Place>,
}

/// An item has gone into Kite's bag, or among his key items, and where it
/// came from. Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemGot {
    pub item: Carried,
    pub from: Source,
    pub at: Option<Place>,
}

/// The player has come into the circle round a spot or a person of the
/// rule's own; no other rule is told. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpotEntered {
    /// What the rule calls it ([`crate::put::Site`], [`crate::put::Person`]).
    pub who: String,
    pub at: Option<Place>,
}

/// The player has left it again, but not the place it is in. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpotLeft {
    pub who: String,
    pub at: Option<Place>,
}

/// Someone has begun to say something: a window of speech has opened or gone
/// on, or there is a balloon over a head. A help text or a piece of
/// information is not said. Mail actions, with
/// [`crate::Action::PlaySound`] for a voice.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineSaid {
    /// By name, as it is shown; None where nobody is named.
    pub speaker: Option<String>,
    /// As it is shown, its lines parted by a line feed, with the game's codes.
    pub text: String,
    /// What a recording of it is named after, in whatever words it is shown.
    pub line: String,
    /// The game has a voice for it.
    pub voiced: bool,
    /// Over a head, not in the window.
    pub balloon: bool,
}

/// Another rule has sent word ([`crate::Action::Signal`]), at a hook that is
/// over now. Every rule that listens has it but the one it is from. Mail
/// actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignalSent {
    pub from: String,
    /// What it calls it, and what goes with it: the two are the sender's own.
    pub name: String,
    pub value: serde_json::Value,
}

/// The battle mode has come on: a foe is near. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightBegan {
    /// Kite and those with him, in the order of their panels.
    pub party: Vec<Member>,
    pub at: Option<Place>,
}

/// It is off again, the foes felled or left behind. Not told where the party
/// leaves the place in the middle of a fight. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FightEnded {
    pub party: Vec<Member>,
    pub at: Option<Place>,
}

/// A blow has landed on somebody or missed them, or a poison has taken some of
/// their HP; told at the end of the frame, in order, before the falls it leads
/// to. Not what a rule did itself. Actions: [`crate::Action::Harm`] and mail
/// actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlowLanded {
    /// Whose it was: a character's, a foe's or a trapped thing's; None for a
    /// poison's.
    pub by: Option<Target>,
    pub on: Target,
    pub poison: bool,
    /// The number the game shows; None for a miss.
    pub amount: Option<i32>,
    /// The HP it found, and the most they can have.
    pub hp: i32,
    pub max_hp: i32,
    pub at: Option<Place>,
}

/// Someone in a fight begins a skill of their own, an art or a spell: not a
/// plain blow, an item's nor a Data Drain. Told at the end of the frame,
/// before the blows of it. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillUsed {
    pub by: Target,
    /// Whom it is aimed at; None where it is at nobody.
    pub on: Option<Target>,
    pub skill: i32,
    /// The page of the Skills menu it is on.
    pub page: SkillPage,
    /// Whether it gives HP back.
    pub heals: bool,
    /// The SP it takes.
    pub cost: i32,
    pub at: Option<Place>,
}

/// Someone has been given HP or SP, by a skill, an item or a blow of their
/// own; told at the end of the frame, in order, after its blows. Not what a
/// rule did itself, nor the SP that comes back by itself. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Healed {
    /// Whose doing it was: they themselves, for a regeneration.
    pub by: Option<Target>,
    pub on: Target,
    pub from: Origin,
    /// The skill it was by, an item's too.
    pub skill: Option<i32>,
    pub pool: Pool,
    /// The number the game shows.
    pub amount: i32,
    /// The HP or the SP it found, and the most they can have.
    pub had: i32,
    pub most: i32,
    pub at: Option<Place>,
}

/// One of the party is down. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberFell {
    /// The character's number, 0 Kite.
    pub member: i32,
    /// Whose blow it was; None for a poison's or an event's.
    pub by: Option<Foe>,
    pub party: Vec<Member>,
    pub at: Option<Place>,
}

/// One of the party who was down is brought back. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemberRevived {
    pub member: i32,
    pub party: Vec<Member>,
    pub at: Option<Place>,
}

/// Kite has sold a shop some of an item. Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemSold {
    pub item: Carried,
    /// What a shop asks for one, twice what it gives.
    pub price: i32,
    /// What he got for all of them.
    pub gold: i32,
    pub at: Option<Place>,
}

/// Someone of the party has used an item: Kite from his menus, by a quick slot
/// or by a rule, a member on their own or when asked. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemUsed {
    /// Who used it, by `spcTbl` code.
    pub member: i32,
    pub item: Carried,
    /// On whom: a member of the party, themselves too, or a foe; None on a
    /// thing.
    pub on: Option<Target>,
    pub at: Option<Place>,
}

/// Kite has given a party member an item. Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemGiven {
    /// By `spcTbl` code.
    pub member: i32,
    pub item: Carried,
    pub at: Option<Place>,
}

/// A character has learned a skill for good, not one a piece of equipment
/// lends. Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillLearned {
    /// By `spcTbl` code: 0 is Kite.
    pub member: i32,
    pub skill: i32,
    pub at: Option<Place>,
}

/// A character has gained a level, and is at `level` now. Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LevelGained {
    /// By `spcTbl` code: 0 is Kite.
    pub member: i32,
    pub level: i32,
    pub at: Option<Place>,
}

/// An event of the story is over, closed by its own script. Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryEnded {
    /// Its number, by `eventFlag`.
    pub event: i32,
    pub at: Option<Place>,
}

/// The pages of the Skills menu, in its order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SkillPage {
    Attack,
    Magic,
    Recovery,
    Strengthen,
    Weaken,
    Drain,
}

/// A page of a character's skills is listed, each frame it is up: Kite's own
/// menu, or the one that asks a member of the party for a skill. Skills are
/// rows of `skillTbl`. Action: [`crate::Action::Skills`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillsListed {
    /// By `spcTbl` code: 0 is Kite.
    pub member: i32,
    pub page: SkillPage,
    /// What the page lists, from the top.
    pub skills: Vec<i32>,
    /// All they have learned, whatever its page.
    pub learned: Vec<i32>,
    /// How many Data Drains Kite has done.
    pub drained: i32,
}

/// A young Grunty has eaten, on one of the game's ranches or a rule's own, and
/// this is what it is by it. Mail actions.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GruntyFed {
    /// Whose ranch, if it is a rule's.
    pub ranch: Option<RanchId>,
    /// The food's number among the key items, 26 to 41, and how many of it.
    pub food: i32,
    pub count: i32,
    /// 0 to 3 young, 4 grown up.
    pub level: i32,
    /// Whether it is more than before the meal.
    pub grew: bool,
    pub size: i32,
    pub smell: i32,
    pub crooked: i32,
    pub cruel: i32,
    pub iq: i32,
    pub pure: i32,
    /// Grown up: its kind, 0 to 8, in the order of the Grunties' names.
    pub kind: Option<i32>,
    /// Grown up into one the ranch has already: it runs away.
    pub runs: bool,
    pub at: Option<Place>,
}

/// A ranch of a rule's own ([`crate::ranch::Ranch`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RanchId {
    pub rule: String,
    pub who: String,
}

/// Kite blows the Grunty Flute in a field where a Grunty he has raised can
/// come. Kinds are 0 to 8, in the order of the Grunties' names. Actions:
/// [`crate::Action::AskGrunty`], [`crate::Action::Grunty`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FluteBlown {
    /// The kinds that can come, pen by pen: 1 to 3 of them.
    pub grunties: Vec<i32>,
    /// The game asks the player which: Mutation's flute on. Before that one
    /// of them comes at random.
    pub asks: bool,
}

/// What a Grunty can look for in a field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sought {
    /// The Grunty foods lying about.
    Food,
    Dungeon,
    /// Magic portals not opened yet.
    Portal,
}

/// Triangle is pushed on a Grunty's back in a field while it looks for
/// nothing. Action: [`crate::Action::Search`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaddleButton {
    /// Its kind, 0 to 8, in the order of the Grunties' names.
    pub kind: i32,
    /// What this kind has a nose for in the later volumes.
    pub nose: Sought,
    /// The game has it look by itself: Outbreak's on.
    pub searches: bool,
}

/// The game is about to stop and tell in a window of an item Kite gets, which
/// goes in as the window is shut. Actions: [`crate::Action::NoWindow`],
/// [`crate::Action::Instead`], [`crate::Action::Note`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemShown {
    pub item: Carried,
    pub from: Source,
    /// It goes in: the bag has a place for it, and he has fewer than 99.
    pub room: bool,
}

/// A button of the pad's that a chord is made of: a shoulder button, or one
/// of the four it is pressed with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Button {
    L1,
    R1,
    L2,
    R2,
    Triangle,
    Circle,
    Cross,
    Square,
}

/// The row under the cursor of a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Row {
    /// An item, and whether the page would use it at all.
    Item {
        item: Carried,
        usable: bool,
    },
    /// A skill, a row of `skillTbl`.
    Skill(i32),
    Order(PartyOrder),
}

/// An order to those who are with Kite, as the CHAT menu gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PartyOrder {
    /// Whom it is for, by the character's number; None: all of them.
    pub to: Option<i32>,
    pub order: Command,
}

/// What they are told, in the order of the menu's pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Command {
    Skills,
    FirstAid,
    Weaken,
    Strengthen,
    NoSkills,
    Attack,
    Magic,
    Ocarina,
    /// The four strategies.
    WonderBattle,
    UnionBattle,
    /// In a town, to gather.
    FollowMe,
    Recover,
    /// In a town.
    Scatter,
    /// In a fight: to attack this foe, to come, to stay where they are.
    Target,
    Assemble,
    Standby,
    /// To use this skill, a row of `skillTbl`.
    Skill(i32),
}

/// One of the party.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Member {
    /// The character's number, 0 Kite.
    pub id: i32,
    pub name: String,
    /// The pad drives them ([`crate::Action::Lead`]): Kite, in the game.
    pub leads: bool,
    /// It could, now: they are up, in a field or a dungeon, with no event on.
    pub can_lead: bool,
    pub hp: i32,
    pub max_hp: i32,
    pub sp: i32,
    pub max_sp: i32,
}

/// A face button is pressed while a shoulder button is held: in play, where
/// PERSONAL could be opened, or over a [`Row`] of a page.
/// Actions: [`crate::Action::Taken`], and in play [`crate::Action::UseItem`],
/// [`crate::Action::UseSkill`], [`crate::Action::OrderParty`] and
/// [`crate::Action::Unasked`]. With none of
/// them both buttons do what they do in the game. While a rule listens, what a
/// shoulder does at its push it does as it is let go.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Chord {
    pub hold: Button,
    pub press: Button,
    /// None in play.
    pub on: Option<Row>,
    /// Kite and those with him, in the order of their panels.
    pub party: Vec<Member>,
}

/// A shoulder button is held by itself for longer than a tap, where a
/// [`Chord`] could be made with it: each frame. Action:
/// [`crate::Action::Offer`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonHeld {
    pub button: Button,
    /// None in play.
    pub on: Option<Row>,
    /// As at [`Chord`].
    pub party: Vec<Member>,
}

/// A page is up that tells what Elf's Haven keeps, or how many kinds of it:
/// Store Items and Withdraw Items, and Kite's Items and the shop's Sell, which
/// count it at their top (not on Japan's Vols. 1 and 2). Each frame. Action:
/// [`crate::Action::Room`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageListed {
    /// All it keeps, in the order it is listed in.
    pub kept: Vec<Carried>,
    /// How many kinds the game has room for.
    pub room: i32,
}

/// What a merchant deals in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Shop {
    Items,
    /// Weapons and armor.
    Arms,
    /// Scrolls.
    Magic,
    /// Not the game's: a rule's own ([`crate::menu::Page::Shop`]).
    Own,
}

/// Something a shop sells, and what it asks for one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Ware {
    pub cat: i32,
    pub id: i32,
    pub price: i32,
}

/// A shop's Buy page is up, each frame. Action: [`crate::Action::Sells`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShopListed {
    pub shop: Shop,
    /// `game.server`, whose town it stands in.
    pub server: i32,
    /// What it sells, from the top.
    pub sells: Vec<Ware>,
}

/// A page of a Chaos Gate that lists the other Root Towns, or asks whether
/// there are any, is up: each frame. Towns go by `game.town`: 0 Mac Anu, 1 Dun
/// Loireag, 2 Carmina Gadelica, 3 Fort Ouph, 4 Net Slum and, on Quarantine
/// alone, 5 Lia Fail. Action: [`crate::Action::Towns`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TownsListed {
    /// The one this gate stands in.
    pub here: i32,
    /// Those it goes to, from the top.
    pub towns: Vec<i32>,
    /// How many the disc has.
    pub on_disc: i32,
    /// This volume's story is over.
    pub ended: bool,
}

/// Whose music plays somewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Music {
    /// A Root Town's, as [`TownsListed`] numbers them, or what it has instead
    /// while the towns are in their crisis.
    Town { town: i32, crisis: bool },
    /// The fields' of a type and a weather, with Piros in the party or not.
    Field { kind: i32, weather: i32, piros: bool },
    /// The dungeons' of a type.
    Dungeon { kind: i32, piros: bool },
    /// A story area's own.
    Story(i32),
}

/// Kite comes to a place, and its music is loaded. Action:
/// [`crate::Action::Music`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MusicChosen {
    pub music: Music,
    /// The disc has none for it.
    pub silent: bool,
}

/// What is open on the desktop, on The World's title page or in The World, by
/// what one does there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    Mailer,
    News,
    Accessory,
    Audio,
    Data,
    /// The title page's message board.
    Board,
    /// The menu of the START button, and the pages it leads to.
    System,
    // The World's, from here on: PERSONAL and what it leads to.
    Personal,
    Skills,
    Items,
    KeyItems,
    /// The bag's page to throw things away.
    Discard,
    Equipment,
    /// A piece of equipment by itself, from any page that lists it.
    Details,
    Status,
    Party,
    /// Gate Out, Log Out, and the way out of a field.
    Leave,
    Options,
    /// CHAT, a member's own orders and their skills among them.
    Chat,
    /// Whom an item or a skill is for.
    Target,
    DataDrain,
    /// Someone's list: to talk, to trade.
    Talk,
    /// A merchant's, the Recorder's, Elf's Haven's.
    Merchant,
    Buy,
    Sell,
    Deposit,
    Withdraw,
    Trade,
    Gift,
    /// The Recorder's own.
    Save,
    /// The breeders', their food and their races.
    Ranch,
    /// A stray dog, or a Grunty in a town.
    Grunty,
    /// The Chaos Gate and its lists.
    Gate,
    /// A chest, a statue, and what comes out of them or of a Data Drain.
    Found,
    /// Anything else in a field or a dungeon that is opened, broken or read.
    Object,
    Spring,
    /// What the Event NPC keeps the list of.
    ItemList,
    /// A menu of a rule's own.
    Own,
}

/// The picture is about to be shown, each frame: in The World with the
/// game's display, on the title and the desktop as it is. Actions:
/// [`crate::Action::Show`] and, for the display of The World,
/// [`crate::Action::HidePiece`] and [`crate::Action::MovePiece`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenDrawn {
    pub stage: Stage,
    pub page: Option<Page>,
    /// What that page has its cursor on, where it is an item, a skill or an
    /// order, and whose page it is, where it is one character's. The World's.
    pub on: Option<Row>,
    pub whose: Option<i32>,
    pub at: Option<Place>,
    /// How far the picture goes on past each side of the display's 512
    /// ([`crate::screen`]): 0 on a screen of the game's own shape.
    pub margin: i32,
    /// How large the player has the game's display, in per cent.
    pub scale: i32,
    /// A menu, a window or a question of the game's is up. Outside The World
    /// the whole screen is one.
    pub menu: bool,
    /// An event has the screen, or a movie.
    pub event: bool,
    pub in_battle: bool,
    pub party: Vec<Member>,
    /// The one the action button is on.
    pub target: Option<Seen>,
    /// Everyone and everything near that has a place on the screen or beside
    /// it: the party first, then the rest from the nearest.
    pub seen: Vec<Seen>,
}

/// One of the game's lists comes up, from play or back from one of its pages;
/// or a menu of the rule's own ([`crate::Action::Menu`]), which is told to that
/// rule alone. What it had asked for before is done by then, so rows given here
/// show it. Action: [`crate::Action::AddRow`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuOpened {
    /// The menu's name, a list's by [`crate::menu::List::name`].
    pub menu: String,
    pub at: Option<Place>,
}

/// The player's answer to a menu of the rule's own ([`crate::Action::Menu`])
/// or OK on a row it put in one of the game's lists. Told to that rule alone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuAnswered {
    /// The menu's name, a list's by [`crate::menu::List::name`].
    pub menu: String,
    /// The value of the row chosen; null when the player went back.
    pub value: serde_json::Value,
    pub at: Option<Place>,
}

/// Three keywords are made into an area, before anything of it is there: as
/// the Chaos Gate shows it, again as the party goes there, and as the story
/// names one of its own by its words. So a rule may hear of one that is never
/// gone to, and of one twice. Action: [`crate::Action::MakeArea`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaMade {
    pub area: AreaKey,
    pub plan: Plan,
}

/// The last portal of a field, or of a dungeon with all its floors, has opened
/// and is gone: the frame after the game puts up "all portals open". What came
/// out of it is still to be fought. Nothing is taken from it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AreaCleared {
    pub at: Option<Place>,
}

/// A field or a floor of a dungeon is being set up, and the rows of `enemyTbl`
/// its portals draw from are chosen: three by the level and the element of the
/// place, or by the story's area. The story's own foes there are not among
/// them. Action: [`crate::Action::Foes`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FoesChosen {
    pub at: Place,
    /// The area's level.
    pub level: i32,
    pub foes: Vec<i32>,
}

/// A portal begins to open: the player has come near. What it holds comes out
/// some two seconds later. Action: [`crate::Action::Bring`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortalOpened {
    pub at: Option<Place>,
    pub pos: Point,
    pub holds: Holds,
    /// The portals of the field, or of the dungeon with all its floors, with
    /// this one.
    pub left: usize,
}

/// What a portal holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Holds {
    /// Drawn as it opens: foes of the area's, or one time in eight a chest.
    Chance,
    /// The story's or a rule's.
    Foes {
        rows: Vec<i32>,
    },
    Thing {
        row: i32,
    },
}

/// One of those on the screen.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    pub who: Target,
    /// Empty for what has none.
    pub name: String,
    pub hp: i32,
    pub max_hp: i32,
    /// The point over its head where a foe's life bar stands, or None out of
    /// sight.
    pub over: Option<[i32; 2]>,
    /// How far it is from Kite.
    pub distance: i32,
    /// A foe's, or None where there is none to break: people, things, what a
    /// Data Drain has left, and anybody until Kite has the bracelet.
    pub protect: Option<Protect>,
}

/// A foe's Protect. Blows and spells wear it down beside its HP, each kind at
/// a rate of its own; at nothing it breaks, and Data Drain works until it is
/// back.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Protect {
    /// What is left of it, 0 while it is broken.
    pub left: i32,
    pub most: i32,
    /// The frames until it is back, 0 while it holds: 300 as it breaks.
    pub broken: i32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hook_goes_by_its_name_in_small_letters() {
        let names: Vec<String> = HookKind::ALL.iter().map(|k| k.name()).collect();
        assert_eq!([HookKind::DungeonEntered, HookKind::Draw].map(HookKind::name), ["dungeon_entered", "draw"]);
        assert!(names.iter().enumerate().all(|(i, n)| !names[..i].contains(n)));
    }
}
