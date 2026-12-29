//! Not the game's: the world's hook points for the rules
//! (docs/port/rules.md): the plain views of the entry control's lists the
//! dungeon's hooks hand over (what the setters made, what still stands, the
//! room's breakables, a statue opened), what the carry keeps of the room it
//! is in for the hooks as it is left, and the action button.

use piney_battle::enemy::entry::{EntryCtrl, EntryObj, Kind, Obj};
use piney_battle::param::ty;
use piney_battle::party::ride::{self, Sought};
use piney_battle::rules::flow;
use piney_data::save::SaveData;
use piney_desktop::SaveState;
use piney_rules::hook::{
    self, ActionButton, Aim, DungeonKey, Idol, Object, ObjectKind, SaddleButton, Statue, Target, Thing, Trap,
};
use piney_rules::{Action, Book, Hook, HookKind};

use crate::combat::Combat;
use crate::combat::ride::Riding;
use crate::ee::V4;
use crate::systems::npcs::Npcs;
use crate::world::{CharId, units};

/// What `who` is to a rule, its base type `flags` given; `npcs` the area's
/// list of them.
pub fn target(c: &Combat, npcs: Option<&Npcs>, who: CharId, flags: u32) -> Target {
    let i = match who {
        CharId::Member(code) => return Target::Member(code),
        CharId::Npc(code) => {
            return match npcs.and_then(|n| n.person(code)) {
                Some(p) if p.spot => Target::Spot { rule: p.rule.clone(), who: p.who.clone() },
                Some(p) => Target::Person { rule: p.rule.clone(), who: p.who.clone() },
                None => Target::Npc(code),
            };
        }
        _ => c.scene_of(who),
    };
    i.map_or(Target::Other(flags), |i| of_scene(c, i, flags))
}

/// The one of scene index `i`, of these type flags, as a rule is told of it.
pub(crate) fn of_scene(c: &Combat, i: usize, flags: u32) -> Target {
    let ch = &c.scene.chars[i];
    match ObjectKind::of_flags(flags) {
        Some(kind) => {
            let row = c.ctrl.entry_obj(i).map_or(-1, |o| o.gim_id);
            let trapped = matches!(kind, ObjectKind::TrappedBox | ObjectKind::TrappedBreakable);
            let trap = trapped.then(|| Trap::of_skill(ch.skill_id));
            Target::Object { kind, row, trap }
        }
        None if ch.is_pc() => Target::Member(ch.id().into()),
        None if flags & crate::event::talk::flags::ENEMY != 0 => {
            let (rule, who) = known(ch);
            Target::Foe { boss: flags & ty::BOSS as u32 != 0, row: ch.id().into(), rule, who }
        }
        _ => Target::Other(flags),
    }
}

/// The rule that has made foe `ch` what it is, and what that calls it.
pub(crate) fn known(ch: &piney_battle::chara::Char) -> (Option<String>, Option<String>) {
    let own = ch.foe_state().and_then(|f| f.own.as_ref());
    let who = own.map(|o| o.who.clone()).filter(|w| !w.is_empty());
    (own.map(|o| o.rule.clone()), who)
}

/// The action button as the game tests it on a frame: [`ActionButton`]'s
/// values, Kite's target with its base type flags.
#[derive(Clone, Copy)]
pub(crate) struct Press {
    pub pushed: bool,
    pub held: bool,
    pub target: Option<(CharId, u32)>,
    pub in_battle: bool,
}

/// Whether the button counts as pushed, by the rules' `ActionButton` hook.
pub(crate) fn action_button(c: &Combat, npcs: Option<&Npcs>, state: &mut SaveState, p: Press) -> bool {
    let (Some(kite), true) = (c.kite, state.rules.listening(HookKind::ActionButton)) else { return p.pushed };
    let t = &c.data.t;
    let act = c.scene.chars[kite].spc_char.act_num;
    let aim = |(who, flags)| {
        let in_reach = c.scene_of(who).is_some_and(|i| flow::in_reach(t.volume, &c.scene, kite, i));
        Aim { at: target(c, npcs, who, flags), in_reach }
    };
    let hook = Hook::ActionButton(ActionButton {
        pushed: p.pushed,
        held: p.held,
        target: p.target.map(aim),
        busy: c.skills.borrow().check(t, &c.scene, kite, act) != 0,
        in_battle: p.in_battle,
    });
    let mut pushed = p.pushed;
    for a in state.rules.hook(t.volume, &hook, &mut state.save) {
        match a {
            Action::Push(on) => pushed = on,
            a => tracing::warn!("{a:?} is not taken at ActionButton"),
        }
    }
    pushed
}

/// What the Grunty ridden is to look for, by the rules' `SaddleButton` hook,
/// as Triangle is among the buttons `pushed` in a field.
pub(crate) fn saddle_button(
    book: &mut Book,
    save: &mut SaveData,
    riding: &Riding,
    pushed: u32,
    area: i32,
) -> Option<Sought> {
    let o = riding.obj.as_deref().filter(|_| riding.main_on && area == 1)?;
    let looking = o.ride.flags & ride::flag::SEEK != 0;
    if looking || pushed & ride::TRIANGLE == 0 || !book.listening(HookKind::SaddleButton) {
        return None;
    }
    let nose = match o.tables.looks_for(o.ride.kind)? {
        Sought::Food => hook::Sought::Food,
        Sought::Dungeon => hook::Sought::Dungeon,
        Sought::Portal => hook::Sought::Portal,
    };
    let button = SaddleButton { kind: o.ride.kind, nose, searches: o.tables.searches() };
    let mut search = None;
    for a in book.hook(o.tables.volume, &Hook::SaddleButton(button), save) {
        match a {
            Action::Search(hook::Sought::Food) => search = Some(Sought::Food),
            Action::Search(hook::Sought::Dungeon) => search = Some(Sought::Dungeon),
            Action::Search(hook::Sought::Portal) => search = Some(Sought::Portal),
            a => tracing::warn!("{a:?} is not taken at SaddleButton"),
        }
    }
    search
}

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
    made.iter().filter_map(|&who| seen(ctrl, who).map(|(kind, o, object)| (kind, who, thing_of(o, object)))).collect()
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

/// The statues on the lists.
fn statues(ctrl: &EntryCtrl) -> impl Iterator<Item = (Statue, &EntryObj)> {
    ctrl.list(Kind::Gimmick).into_iter().filter_map(|who| match ctrl.objs.get(who) {
        Some(Obj::Gimmick(o)) => Statue::of_row(o.ent.id).map(|kind| (kind, &**o)),
        _ => None,
    })
}

/// Whether statue `o` has been opened: `ItemIdolMenu`'s `EntryAffect(.., 11)`
/// takes one to act 1, then 2.
fn is_open(o: &EntryObj) -> bool {
    o.act_num != 0
}

/// The statues on the lists opened: each one's kind and row.
pub fn opened_statues(ctrl: &EntryCtrl) -> Vec<(Statue, i32)> {
    statues(ctrl).filter(|(_, o)| is_open(o)).map(|(kind, o)| (kind, o.ent.id)).collect()
}

/// The dungeon's statue; of two, which one dungeon on the discs has, the one in
/// this room, or the first.
pub fn idol(ctrl: &EntryCtrl) -> Option<Idol> {
    let here = |(_, o): &(_, &EntryObj)| (o.ent.floor, o.ent.block) == (ctrl.floor, ctrl.block);
    let (kind, o) = statues(ctrl).find(here).or_else(|| statues(ctrl).next())?;
    let turn = f32::from_bits(o.ent.dirc[2]).to_degrees().round() as i32;
    let (floor, block, at) = (o.ent.floor, o.ent.block, units(o.ent.pos));
    Some(Idol { kind, floor, block, at, turn: turn.rem_euclid(360), opened: is_open(o) })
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
