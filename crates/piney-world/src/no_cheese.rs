//! Not the game's: the no-cheese dungeon mode over the entry control
//! (docs/port/no-cheese.md). A visit begins where `WORLD_MAN::EntryGimmick`
//! runs its setters (`entryFlag` clear) in a random dungeon with a Gott
//! statue; each room left records its breakables, the dungeon left records
//! what still stands, and the statue opened forgets the dungeon.

use piney_battle::entry::{DungeonGims, EntryCtrl, EntryObj, Kind, Obj};
use piney_data::no_cheese::{Key, Standing};

use crate::ee::V4;

/// The Gott statues' rows (`SetIDOL` by the field's attribute; 44 is the
/// Zeit statue, 20 a lake's spring).
pub const GOTT: std::ops::RangeInclusive<i32> = 38..=43;

/// The mode's switch and the visit it holds.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NoCheese {
    /// The setting, as the session last gave it.
    pub on: bool,
    /// The dungeon remembered while the party is in it: decided as it
    /// enters from outside, held to its leaving whatever the setting does.
    pub visit: Option<Key>,
    /// The room's breakables' dummies as it was entered (the next room's
    /// are built by the time it is left).
    pub dummies: Vec<V4>,
}

/// A dungeon the mode remembers: a random one (no story rows), not a
/// lake's, out of the tutorial's (`game.field` 14), whose idol slot makes
/// a Gott statue (`timeSym` clear).
pub fn remembers(g: &DungeonGims, field: i32) -> bool {
    !g.story && !g.lake && g.time_sym != 1 && field != 14 && g.slots.iter().any(|s| s.kind == 2)
}

fn standing_of(o: &EntryObj, circle: bool) -> Standing {
    let e = &o.ent;
    Standing { circle, id: e.id, floor: e.floor, block: e.block, at: [e.pos[0], e.pos[1]] }
}

/// The setters' objects as they stand: on the lists, not owned (`entRoot`
/// -1 or 0), at rest (a box shut, a food untaken, a portal whose group is
/// not out, act 0 to 2; nothing fading).
pub fn standing(ctrl: &EntryCtrl) -> Vec<Standing> {
    let mut out = Vec::new();
    for kind in [Kind::Circle, Kind::Gimmick] {
        for who in ctrl.list(kind) {
            let (o, circle) = match ctrl.objs.get(who) {
                Some(Obj::Circle(c)) => (&c.obj, true),
                Some(Obj::Gimmick(o)) => (&**o, false),
                _ => continue,
            };
            let at_rest = if circle { o.act_num < 3 } else { o.act_num == 0 };
            if matches!(o.ent.ent_root, -1 | 0) && at_rest && o.fade_flag != 2 {
                out.push(standing_of(o, circle));
            }
        }
    }
    out
}

/// A Gott statue on the lists opened (`ItemIdolMenu`'s `EntryAffect(.., 11)`
/// takes it to act 1, then 2).
pub fn statue_opened(ctrl: &EntryCtrl) -> bool {
    ctrl.list(Kind::Gimmick)
        .into_iter()
        .any(|who| matches!(ctrl.objs.get(who), Some(Obj::Gimmick(o)) if GOTT.contains(&o.ent.id) && o.act_num != 0))
}

/// The objects of `made` (scene indices the setters just made) that the
/// memory has gone: not among `standing`.
pub fn gone(ctrl: &EntryCtrl, made: &[usize], standing: &[Standing]) -> Vec<(Kind, usize)> {
    made.iter()
        .filter_map(|&who| match ctrl.objs.get(who) {
            Some(Obj::Circle(c)) => Some((Kind::Circle, who, standing_of(&c.obj, true))),
            Some(Obj::Gimmick(o)) => Some((Kind::Gimmick, who, standing_of(o, false))),
            _ => None,
        })
        .filter(|(_, _, s)| !standing.iter().any(|k| k.matches(s)))
        .map(|(kind, who, _)| (kind, who))
        .collect()
}

/// The room's breakables as it is left: each dummy's row while one of the
/// room's breakables (`entRoot` 2, placed at the dummy) stands at rest,
/// None once broken.
pub fn breakables(ctrl: &EntryCtrl, dummies: &[V4]) -> Vec<Option<i32>> {
    let here: Vec<&EntryObj> = ctrl
        .list(Kind::Gimmick)
        .into_iter()
        .filter_map(|who| match ctrl.objs.get(who) {
            Some(Obj::Gimmick(o)) if o.ent.ent_root == 2 => Some(&**o),
            _ => None,
        })
        .collect();
    dummies
        .iter()
        .map(|pos| {
            here.iter()
                .find(|o| o.ent.pos[..2] == pos[..2])
                .filter(|o| o.act_num == 0 && o.fade_flag != 2)
                .map(|o| o.ent.id)
        })
        .collect()
}
