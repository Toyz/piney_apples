//! Not the game's: an order to those with Kite (piney-rules'
//! `Action::OrderParty`, docs/port/rules.md) as CHAT (3) and a member's own
//! orders (71-73) give it: which one a row of CHAT's is, its words, why it
//! cannot be given now, and the giving, with those menus or without.

use piney_desktop::draw::kanji::written::own_words;
use piney_rules::hook::{Command, PartyOrder};

use super::chat::{TACTICS, ocarina};
use super::chat_member::{candidates, own, piece, spoken};
use crate::Request;
use crate::ctrl::{Ctx, MenuCtrl};
use crate::skills;
use crate::tables::Texts;
use crate::world::CharInfo;

/// CHAT's orders outside a town by their rows of `chatMenuStr`: Skill Usage's
/// and then the strategies.
const PAGES: [Command; 12] = [
    Command::Skills,
    Command::FirstAid,
    Command::Weaken,
    Command::Strengthen,
    Command::NoSkills,
    Command::Attack,
    Command::Magic,
    Command::Ocarina,
    Command::WonderBattle,
    Command::UnionBattle,
    Command::FollowMe,
    Command::Recover,
];
const STRATEGIES: usize = 8;
/// In a town, and where their rows begin.
const TOWN: [Command; 2] = [Command::FollowMe, Command::Scatter];
const TOWN_ROWS: usize = 16;
/// A member's in 72, without Kite's Data Drain.
const PAGES_OF_SKILLS: i32 = 5;
/// The menu that asks whom on.
const WHOM_ON: i16 = 73;

/// Why an order is not given: the lines that say so.
pub(crate) type Refusal = Vec<Vec<u8>>;

/// The order on a row of CHAT's; none on its members' page.
pub(super) fn listed(town: bool, page: i16, row: i16) -> Option<Command> {
    let rows = match (town, page) {
        (true, 0) => &TOWN[..],
        (false, 0) => &PAGES[..STRATEGIES],
        (false, 1) => &PAGES[STRATEGIES..],
        _ => return None,
    };
    rows.get(usize::try_from(row).ok()?).copied()
}

/// Its number for `ccSpcChar::RequestChatCmd` and its row of `chatMenuStr`.
fn known(t: &Texts, order: Command, town: bool) -> (i32, usize) {
    let place = |of: &[Command]| of.iter().position(|&c| c == order);
    let number = |of: &[i32], n: usize| of.get(n).copied().unwrap_or(0);
    if let Some(n) = place(&TOWN).filter(|_| town) {
        return (number(&t.town_chat_act, n), TOWN_ROWS + n);
    }
    match (place(&PAGES), own(order)) {
        (Some(n), _) => (number(&t.bt_chat_act, n), n),
        (None, Some(o)) => (o.action.into(), o.label),
        // The town's own, elsewhere.
        (None, None) => (number(&t.town_chat_act, 1), TOWN_ROWS + 1),
    }
}

/// Those with Kite, in the order of their panels.
pub(super) fn members(x: &Ctx) -> Vec<CharInfo> {
    x.world.party[1..].iter().flatten().cloned().collect()
}

/// Kite's line with an order; without a target the words for it.
pub(crate) fn line(x: &Ctx, PartyOrder { to, order }: PartyOrder, target: Option<&CharInfo>) -> Vec<u8> {
    let t = x.texts;
    let act = |k| piece(&t.chat_action, k);
    let town = x.world.game.area == 0 && TOWN.contains(&order);
    let label = piece(&t.chat_str, known(t, order, town).1);
    let member = to.and_then(|id| members(x).into_iter().find(|c| i32::from(c.id) == id));
    let whom = match (to, &member) {
        // The town's two say themselves whom they are for.
        (None, _) if town => return label,
        (None, _) => act(5),
        (Some(_), Some(c)) => [&c.name[..], &act(0)].concat(),
        (Some(id), None) => [named(x, id), act(0)].concat(),
    };
    let aid = act(9);
    let what = match order {
        Command::Skill(n) => spoken(x, (5, n as i16), member.as_ref(), target).unwrap_or(label),
        Command::Target if target.is_some() => spoken(x, (11, -1), member.as_ref(), target).unwrap_or(label),
        Command::Assemble => act(7),
        Command::FollowMe if town => act(7),
        Command::Standby => act(8),
        // Japan's first two have no line of a member's for it.
        Command::FirstAid if to.is_some() && !aid.is_empty() => aid,
        Command::WonderBattle | Command::UnionBattle | Command::FollowMe | Command::Recover => [label, act(6)].concat(),
        _ => label,
    };
    [whom, what].concat()
}

/// The name of a character who need not be here.
fn named(x: &Ctx, id: i32) -> Vec<u8> {
    let rows = &x.texts.pers.battle.chars;
    usize::try_from(id).ok().and_then(|id| rows.get(id)).map(|c| c.name.clone()).unwrap_or_default()
}

/// Whom an order goes to now, by the refusals of CHAT, 71 and 72. Those
/// orders of a member's own are for the living, and a skill for who has it.
pub(crate) fn whom(x: &mut Ctx, o: PartyOrder) -> Result<Vec<CharInfo>, Refusal> {
    let v = x.texts.volume;
    let mut to = members(x);
    if to.is_empty() {
        return Err(x.texts.party_warn.get(1).map(|w| w.to_vec()).unwrap_or_default());
    }
    if let Some(id) = o.to {
        to.retain(|c| i32::from(c.id) == id);
        if to.is_empty() {
            let why = v.region().pick(" is not with you.", "は一緒にいない。");
            return Err(vec![[named(x, id), own_words(v, why)].concat()]);
        }
    }
    let town = x.world.game.area == 0;
    let open = match o.order {
        Command::FollowMe => true,
        Command::Scatter => town,
        _ if town => false,
        Command::Ocarina => ocarina(x),
        Command::Target | Command::Assemble | Command::Standby => x.world.game.in_battle != 0,
        _ => true,
    };
    if !open {
        let why = v.region().pick("That order cannot be given now.", "今その指示は出せない。");
        return Err(vec![own_words(v, why)]);
    }
    // "First Aid!" to all is said to all, as CHAT says it.
    let to_each = o.to.is_some() || o.order != Command::FirstAid;
    if to_each && own(o.order).is_some_and(|o| o.living) {
        to.retain(|c| c.condition[0] == 0);
        if to.is_empty() {
            return Err(vec![x.texts.dead_info.clone()]);
        }
    }
    if let Command::Skill(n) = o.order {
        to.retain(|c| {
            let pc = x.member(c.id.into());
            (0..PAGES_OF_SKILLS).any(|page| skills::listed(x, pc, page).iter().any(|&s| s >= 0 && i32::from(s) == n))
        });
        let skill = x.texts.items.skill(n);
        let (name, cost) = skill.map(|p| (p.name.clone(), p.cost)).unwrap_or_default();
        if to.is_empty() {
            let words = |text| own_words(v, text);
            let who = match o.to {
                None => words(v.region().pick("No one can use ", "誰も")),
                Some(id) => [named(x, id), words(v.region().pick(" cannot use ", "は"))].concat(),
            };
            return Err(vec![[who, name, words(v.region().pick(".", "を使えない。"))].concat()]);
        }
        to.retain(|c| i32::from(c.sp) >= cost);
        if to.is_empty() {
            return Err(x.texts.skill_help.get(1).map(|w| w.to_vec()).unwrap_or_default());
        }
    }
    Ok(to)
}

/// An order given to each of `to`, with Kite's line. A strategy for all is
/// the party's from now on.
pub(super) fn give(m: &mut MenuCtrl, x: &mut Ctx, o: PartyOrder, to: &[CharInfo], target: Option<&CharInfo>) {
    let town = x.world.game.area == 0;
    let (cmd, _) = known(x.texts, o.order, town);
    let target_of = target.map_or(0, |t| t.handle);
    for member in to.iter().map(|c| c.handle) {
        x.req.push(match o.order {
            Command::Skill(skill) => Request::ChatOrder { member, cmd, target: target_of, skill },
            Command::Target => Request::ChatOrder { member, cmd, target: target_of, skill: -1 },
            _ => Request::ChatCmd { member, cmd },
        });
    }
    let line = line(x, o, target);
    crate::chat_msg::open_player(m, x, line);
    if !town && o.to.is_none() && PAGES[STRATEGIES..].contains(&o.order) {
        x.save.save.set_u8(TACTICS, cmd as u8);
    }
}

/// An order without its menus: given at once and true, or false with the
/// question for its target up. Unasked that is `aimed`, or the first the
/// question would offer where that is none of them.
pub(super) fn quick(
    m: &mut MenuCtrl,
    x: &mut Ctx,
    (o, aimed): (PartyOrder, Option<CharInfo>),
    ask: bool,
) -> Result<bool, Refusal> {
    let to = whom(x, o)?;
    let (action, skill) = match o.order {
        Command::Skill(n) => (5, n as i16),
        Command::Target => (11, -1),
        _ => {
            give(m, x, o, &to, None);
            return Ok(true);
        }
    };
    let offered = candidates(x, skill);
    let at = aimed.and_then(|a| offered.iter().position(|c| c.handle == a.handle)).unwrap_or(0);
    let Some(target) = offered.get(at) else { return Err(vec![x.texts.target_warn.clone()]) };
    if !ask {
        give(m, x, o, &to, Some(target));
        return Ok(true);
    }
    x.req.push(Request::TargetFix(true));
    m.chat_mem[..3].copy_from_slice(&[0, action, skill]);
    m.change_menu_to(WHOM_ON);
    Ok(false)
}
