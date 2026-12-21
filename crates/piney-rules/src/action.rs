//! What a rule does about a hook: plain values the port carries out at the
//! hook's point. An action a hook does not take is left undone with a
//! warning in the log (docs/port/rules.md lists which hook takes which).

use serde::{Deserialize, Serialize};

use crate::mail::MailText;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Action {
    /// [`crate::hook::DungeonEntered`] with `fresh`: the placed object of
    /// this handle deleted again (its draws were made all the same).
    Remove(u32),
    /// [`crate::hook::DungeonEntered`]: the room's breakables, dummy by
    /// dummy; the dummies past the list are the game's.
    Breakables(Vec<Breakable>),
    /// Any hook: the rule's mail `key` delivered, new (as `NewMail`, when
    /// its slot is empty) or already read (`ReadNewMail`), then put at
    /// `order` in the mail order list. Its slot is handed out the first
    /// time and kept in the rule's state; nothing happens when it is in
    /// the order list already.
    Deliver { key: String, mail: MailText, read: bool, order: Order },
    /// Any hook: the rule's mail `key` marked read, if it is unread.
    MarkRead { key: String },
    /// [`crate::Rule::migrate`] only: a mail an older port left in the
    /// port's slots made the rule's mail `key`, with its text.
    Claim { slot: u16, key: String, mail: MailText },
    /// [`crate::hook::Operate`]: item `cat:id` from the bag used on the
    /// target instead of the menu, as the Items menu uses it on a target
    /// (its sound, effect and window, one taken from the bag). Left undone,
    /// the menu opening as ever, when the bag holds none or the item is not
    /// for that target.
    UseItem { cat: i32, id: i32 },
    /// [`crate::hook::Draw`]: the frames drawn so, until the port asks
    /// again.
    Look(Look),
}

/// A change to how the port draws a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Look {
    /// A fogged additive primitive (a glow) fades into black far off,
    /// rather than adding the fog's colour (which shows its black border
    /// as a pale square: GH 107, Net Slum's lamps).
    GlowsFade,
}

/// A breakable dummy's object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Breakable {
    /// As the game makes it (its row drawn, or its family's).
    Game,
    /// Made with this row.
    Stands(i32),
    /// Not made.
    Broken,
}

/// Where a delivered mail goes in the order list (oldest first; the
/// mailer lists the newest first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    /// The first free place, as the game's `NewMail` puts it: the newest.
    Last,
    /// The oldest.
    First,
    /// Just before or after mail `n` (last when `n` is not in the list).
    Before(u16),
    After(u16),
}
