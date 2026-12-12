//! The hooks: the points where the port's game code asks the rules, each
//! with a plain data view of what happened (docs/port/rules.md). A view
//! holds values only (ids, rows, places as the game holds them), never a
//! reference into the game, so it serialises as it is for a host outside
//! Rust. New hooks are added as new variants; a rule names the ones it
//! listens to in its manifest.

use serde::{Deserialize, Serialize};

use crate::mail::MailId;

/// Which hook, as a manifest lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[non_exhaustive]
pub enum HookKind {
    DungeonEntered,
    StatueOpened,
    RoomLeft,
    DungeonLeft,
    GameStarted,
    DesktopEntered,
    MailSent,
    MailRead,
    MailReplied,
}

/// A hook and its view.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Hook {
    DungeonEntered(DungeonEntered),
    StatueOpened(StatueOpened),
    RoomLeft(RoomLeft),
    DungeonLeft(DungeonLeft),
    GameStarted(GameStarted),
    DesktopEntered(DesktopEntered),
    MailSent(MailSent),
    MailRead(MailRead),
    MailReplied(MailReplied),
}

impl Hook {
    pub fn kind(&self) -> HookKind {
        match self {
            Hook::DungeonEntered(_) => HookKind::DungeonEntered,
            Hook::StatueOpened(_) => HookKind::StatueOpened,
            Hook::RoomLeft(_) => HookKind::RoomLeft,
            Hook::DungeonLeft(_) => HookKind::DungeonLeft,
            Hook::GameStarted(_) => HookKind::GameStarted,
            Hook::DesktopEntered(_) => HookKind::DesktopEntered,
            Hook::MailSent(_) => HookKind::MailSent,
            Hook::MailRead(_) => HookKind::MailRead,
            Hook::MailReplied(_) => HookKind::MailReplied,
        }
    }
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

/// The desktop set up (`ccSetupDesktop`); `first` when it comes from the
/// title (a new game, a load, CONVERT). Mail actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DesktopEntered {
    pub first: bool,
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
