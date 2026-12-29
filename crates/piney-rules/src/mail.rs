//! A rule's mails: their text, and the port's slots in the save's mail
//! lists they are delivered into (docs/port/rules.md, "The port's mail"). The save's
//! `mailList` and `mailOrderList` have 512 slots; each volume's table uses
//! the first ones (326 on Infection, 375 from Mutation on). The port hands
//! out [`PORT_SLOTS`] from the top down, the same numbers on every volume,
//! so a save carried from one volume to the next keeps its mails. The real
//! game reads the order list as indexes into its own table: a card holding
//! a port mail is for the port.

use std::ops::Range;

use piney_data::save::{MAIL_SLOTS, SaveData};
use serde::{Deserialize, Serialize};

use crate::action::Order;

/// The slots no volume's table reaches.
pub const PORT_SLOTS: Range<u16> = 375..MAIL_SLOTS as u16;

/// A mail's state byte (`mailList`): 0 none, 1 new, 2 seen, 4 read, 5 and
/// 6 replied.
const NEW: u8 = 1;
const SEEN: u8 = 2;
const READ: u8 = 4;

/// A mail as a rule writes it, laid out as the game's are: a blank first
/// line, lines of at most 34 characters, `#Y` .. `#W` for yellow. `photo`
/// is the sender's `PhotName` row, shown where no mod has the `picture` that
/// goes in its place; `replies`, none or two, make it a mail that waits for
/// an answer.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailText {
    pub title: String,
    pub from: String,
    pub photo: i32,
    #[serde(default)]
    pub picture: Option<String>,
    pub lines: Vec<String>,
    pub replies: Vec<Reply>,
}

/// An answer's mail.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reply {
    pub title: String,
    pub from: String,
    pub lines: Vec<String>,
}

/// Whose mail: the rule's id and the rule's own key for it.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MailId {
    pub rule: String,
    pub key: String,
}

/// A rule's mail delivered: its key, the slot it has, its text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PortMail {
    pub key: String,
    pub slot: u16,
    pub mail: MailText,
}

/// Whether mail `n` has a place in the order list.
pub fn ordered(save: &SaveData, n: u16) -> bool {
    (0..MAIL_SLOTS).any(|i| save.mail_order(i) == n as i16)
}

/// Whether the save holds anything in slot `n` (a state or an order place).
pub fn used(save: &SaveData, n: u16) -> bool {
    save.mail(usize::from(n)) != 0 || ordered(save, n)
}

/// Slot `n` delivered as `NewMail` (when empty) or `ReadNewMail` would,
/// then moved to `order`. False when it was in the list already.
pub fn deliver(save: &mut SaveData, n: u16, read: bool, order: Order) -> bool {
    if ordered(save, n) {
        return false;
    }
    let slot = usize::from(n);
    if read {
        save.read_new_mail(slot);
    } else if save.mail(slot) == 0 {
        save.new_mail(slot);
    }
    place(save, n, order);
    true
}

/// Mail `n`, last in the order list, moved to `order`.
fn place(save: &mut SaveData, n: u16, order: Order) {
    let list: Vec<i16> = (0..MAIL_SLOTS).map(|i| save.mail_order(i)).take_while(|&m| m >= 0).collect();
    let Some((&last, rest)) = list.split_last().filter(|(l, _)| **l == n as i16) else { return };
    let to = match order {
        Order::Last => return,
        Order::First => 0,
        Order::Before(m) => rest.iter().position(|&x| x == m as i16).unwrap_or(rest.len()),
        Order::After(m) => rest.iter().position(|&x| x == m as i16).map_or(rest.len(), |i| i + 1),
    };
    let mut moved = rest.to_vec();
    moved.insert(to, last);
    for (i, m) in moved.into_iter().enumerate() {
        save.set_mail_order(i, m);
    }
}

/// Slot `n` read, if it is new or seen.
pub fn mark_read(save: &mut SaveData, n: u16) {
    if matches!(save.mail(usize::from(n)), NEW | SEEN) {
        save.set_mail(usize::from(n), READ);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> SaveData {
        let mut s = SaveData::new();
        for i in 0..MAIL_SLOTS {
            s.set_mail_order(i, -1);
        }
        s
    }

    fn order(s: &SaveData) -> Vec<i16> {
        (0..MAIL_SLOTS).map(|i| s.mail_order(i)).take_while(|&m| m >= 0).collect()
    }

    #[test]
    fn delivered_where_asked_and_once() {
        let mut s = save();
        s.new_mail(4);
        s.new_mail(5);
        assert!(deliver(&mut s, 511, false, Order::Last));
        assert_eq!((order(&s), s.mail(511)), (vec![4, 5, 511], NEW));
        assert!(!deliver(&mut s, 511, true, Order::First), "once");
        assert!(deliver(&mut s, 510, true, Order::First));
        assert!(deliver(&mut s, 509, false, Order::After(4)));
        assert!(deliver(&mut s, 508, false, Order::Before(5)));
        assert!(deliver(&mut s, 507, false, Order::Before(1)));
        assert_eq!(order(&s), [510, 4, 509, 508, 5, 511, 507]);
        assert_eq!(s.mail(510), READ);
        mark_read(&mut s, 511);
        assert_eq!(s.mail(511), READ);
        s.set_mail(507, 5);
        mark_read(&mut s, 507);
        assert_eq!(s.mail(507), 5, "a replied mail stays replied");
        assert!(used(&s, 511) && !used(&s, 400));
    }
}
