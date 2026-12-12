//! Not the game's: the dungeon's hook points for the rules
//! (docs/port/rules.md): the plain views of the entry control's lists the
//! hooks hand over (what the setters made, what still stands, the room's
//! breakables, a statue opened) and what the carry keeps of the room it is
//! in for the hooks as it is left.

use piney_battle::entry::{EntryCtrl, EntryObj, Kind, Obj};
use piney_rules::hook::{DungeonKey, Object, Statue, Thing};

use crate::ee::V4;

/// The room of a dungeon the party is in, as its entries were made: which
/// dungeon, and its breakables' dummies (by the time it is left the next
/// room's are built).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Room {
    pub key: DungeonKey,
    pub dummies: Vec<V4>,
}

fn thing_of(o: &EntryObj, object: Object) -> Thing {
    let e = &o.ent;
    Thing { object, row: e.id, floor: e.floor, block: e.block, at: [e.pos[0], e.pos[1]] }
}

/// A circle or gimmick of the lists, as a rule sees it.
fn seen(ctrl: &EntryCtrl, who: usize) -> Option<(Kind, &EntryObj, Object)> {
    match ctrl.objs.get(who) {
        Some(Obj::Circle(c)) => Some((Kind::Circle, &c.obj, Object::Portal)),
        Some(Obj::Gimmick(o)) => Some((Kind::Gimmick, &**o, Object::Gimmick)),
        _ => None,
    }
}

/// The circles and gimmicks on the lists, in the lists' order (circles
/// first): their scene indices.
pub fn listed(ctrl: &EntryCtrl) -> Vec<usize> {
    [Kind::Circle, Kind::Gimmick].into_iter().flat_map(|k| ctrl.list(k)).collect()
}

/// The objects of `made` (scene indices the setters just made) with their
/// lists and views, in that order: a hook's handle is the place here.
pub fn placed(ctrl: &EntryCtrl, made: &[usize]) -> Vec<(Kind, usize, Thing)> {
    made.iter()
        .filter_map(|&who| seen(ctrl, who).map(|(kind, o, object)| (kind, who, thing_of(o, object))))
        .collect()
}

/// The setters' objects as they stand: on the lists, not owned (`entRoot`
/// -1 or 0), at rest (a box shut, a food untaken, a portal whose group is
/// not out, act 0 to 2; nothing fading).
pub fn standing(ctrl: &EntryCtrl) -> Vec<Thing> {
    listed(ctrl)
        .into_iter()
        .filter_map(|who| seen(ctrl, who))
        .filter(|(kind, o, _)| {
            let at_rest = if *kind == Kind::Circle { o.act_num < 3 } else { o.act_num == 0 };
            matches!(o.ent.ent_root, -1 | 0) && at_rest && o.fade_flag != 2
        })
        .map(|(_, o, object)| thing_of(o, object))
        .collect()
}

/// The statues on the lists opened (`ItemIdolMenu`'s `EntryAffect(.., 11)`
/// takes one to act 1, then 2): each one's kind and row.
pub fn opened_statues(ctrl: &EntryCtrl) -> Vec<(Statue, i32)> {
    ctrl.list(Kind::Gimmick)
        .into_iter()
        .filter_map(|who| match ctrl.objs.get(who) {
            Some(Obj::Gimmick(o)) if o.act_num != 0 => Statue::of_row(o.ent.id).map(|s| (s, o.ent.id)),
            _ => None,
        })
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
