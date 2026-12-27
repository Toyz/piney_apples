//! Not the game's: what the rules have a say in where foes are met
//! (docs/port/encounters.md): the rows an area's portals draw from, what a
//! portal brings out, and the foes, chests, portals and people of the rules'
//! own.

use piney_battle::enemy::ai::EntryParam;
use piney_battle::enemy::entry::{self, EventRegistry, Kind, MAGIC_CIRCLE};
use piney_battle::enemy::motion::WALL_MASK;
use piney_battle::geom::MINUS_ONE;
use piney_rules::hook::{FoesChosen, Holds, Place, PortalOpened};
use piney_rules::put::{Put, Spot, What};
use piney_rules::{Action, Hook, HookKind, Met, Point, Stand};

use super::{Scene, World, kind};
use crate::combat::{BattleData, Combat};
use crate::ee::{ONE, V4, from_int, to_int};

/// The foes that stand round one portal.
const ROUND: usize = 8;

/// The rows a rule has the portals of `scene` draw from, None the game's.
pub(super) fn foes_chosen(
    data: &BattleData,
    registry: &EventRegistry,
    (at, level): (Option<Place>, i32),
    state: &mut piney_desktop::SaveState,
) -> Option<Vec<i32>> {
    let at = at.filter(|_| state.rules.listening(HookKind::FoesChosen))?;
    let foes = registry.drawn_from(data.t.volume, &data.st, entry::Register::default().range);
    if foes.is_empty() {
        return None;
    }
    let mut chosen = None;
    let hook = Hook::FoesChosen(FoesChosen { at, level, foes });
    for a in state.rules.hook(data.t.volume, &hook, &mut state.save) {
        match a {
            Action::Foes(rows) => chosen = Some(there_are(data, rows)).filter(|rows| !rows.is_empty()),
            a => tracing::warn!("{a:?} is not taken at FoesChosen"),
        }
    }
    chosen
}

/// Those of `rows` the disc has.
fn there_are(data: &BattleData, rows: Vec<i32>) -> Vec<i32> {
    let has = |&row: &i32| usize::try_from(row).is_ok_and(|r| r < data.t.enemies.len());
    let (rows, none): (Vec<_>, Vec<_>) = rows.into_iter().partition(has);
    if !none.is_empty() {
        tracing::warn!("this disc has no foes {none:?}");
    }
    rows
}

/// What circle `who` has been set to give, by its entry's `param`.
fn holds(c: &Combat, who: usize) -> Option<Holds> {
    let mc = c.ctrl.circle(who)?;
    if let Some(rows) = &mc.ruled.brings {
        return Some(Holds::Foes { rows: rows.clone() });
    }
    let [_, kind, row, n] = mc.obj.ent.param;
    Some(match (kind, row) {
        (0, 0..) => Holds::Foes { rows: vec![row; n.clamp(1, ROUND as i32) as usize] },
        (1, 0..) => Holds::Thing { row },
        _ => Holds::Chance,
    })
}

pub(super) fn units(pos: V4) -> Point {
    Point { x: to_int(pos[0]), y: to_int(pos[1]) }
}

impl World {
    /// The rules' part in a frame of play: they are told where the party
    /// stands and of the portals that open, and what they have asked for is put.
    pub fn rules_encounters(&mut self) {
        let party = &self.combat.party;
        let stands = party
            .members
            .iter()
            .zip(party.ids)
            .filter_map(|(&who, member)| Some(Stand { member, at: units(self.combat.scene.chars[who?].pos) }));
        self.carry.state.rules.stands = stands.collect();
        let people = self.cast.npcs().into_iter().flat_map(|n| n.people());
        self.carry.state.rules.people =
            people.map(|p| Met { rule: p.rule.clone(), who: p.who.clone(), at: units(p.pc.core.ch.pos) }).collect();
        self.rules_portals();
        for (rule, put) in self.carry.state.rules.take_puts() {
            let done = match &put.what {
                What::Person(p) => {
                    let at = self.spot(put.at);
                    self.put_person(rule, p, at, Some(self.to_player(at)))
                }
                What::Spot(site) => {
                    let at = self.spot(put.at);
                    self.put_site(rule, site, at)
                }
                _ => self.put(&put).is_some(),
            };
            if !done {
                tracing::warn!("{put:?}: not to be put here");
            }
        }
        self.rules_people();
        let (player, at) = (units(self.player().pos()), self.rules_place());
        let piney_desktop::SaveState { rules, save, .. } = &mut self.carry.state;
        rules.tread(self.volume, player, at, save);
    }

    /// The heading at `from` that looks at the player.
    fn to_player(&self, from: V4) -> V4 {
        let to = self.player().pos();
        let [dx, dy] = [0, 1].map(|k| f32::from_bits(to[k]) - f32::from_bits(from[k]));
        [0, 0, dx.atan2(-dy).to_bits(), ONE]
    }

    fn rules_portals(&mut self) {
        if !self.carry.state.rules.listening(HookKind::PortalOpened) {
            return;
        }
        let circles = self.combat.ctrl.list(Kind::Circle);
        let left = circles.len();
        for who in circles {
            let at = self.rules_place();
            let Some(mc) = self.combat.ctrl.circle_mut(who) else { continue };
            if mc.ruled.told || !(1..=2).contains(&mc.obj.act_num) {
                continue;
            }
            mc.ruled.told = true;
            let pos = units(mc.obj.ent.pos);
            let Some(holds) = holds(&self.combat, who) else { continue };
            let hook = Hook::PortalOpened(PortalOpened { at, pos, holds, left });
            let state = &mut self.carry.state;
            for a in state.rules.hook(self.volume, &hook, &mut state.save) {
                match a {
                    Action::Bring(rows) => {
                        let rows = self.foes(rows);
                        if let Some(mc) = self.combat.ctrl.circle_mut(who) {
                            mc.ruled.brings = Some(rows);
                        }
                    }
                    a => tracing::warn!("{a:?} is not taken at PortalOpened"),
                }
            }
        }
    }

    /// `rows` as they can stand round a portal, their looks loaded; without
    /// those whose model the disc does not have.
    fn foes(&mut self, rows: Vec<i32>) -> Vec<i32> {
        let mut rows = there_are(&self.combat.data, rows);
        rows.truncate(ROUND);
        let mut files = crate::chara::foe::Files::new(self.archive.clone());
        let looks = &mut self.combat.cast.looks;
        looks.add_enemies(&mut files, &self.combat.data, &rows);
        rows.retain(|&r| looks.enemy(r).is_some());
        rows
    }

    /// `put` in the field or the dungeon's room the player is in, looking at
    /// them (`entRoot` 2, so that it goes with the room); its scene index.
    fn put(&mut self, put: &Put) -> Option<usize> {
        let s: Scene = self.carry.scene;
        if !self.combat.started || s.area == kind::TOWN {
            return None;
        }
        let mut ep = EntryParam {
            pos: self.spot(put.at),
            area: s.area,
            area_num: if s.area == kind::FIELD { s.field } else { s.dungeon },
            floor: s.floor,
            block: s.block,
            ent_root: 2,
            land: -1,
            ..entry::entry_param_clear()
        };
        ep.dirc = self.to_player(ep.pos);
        let mut brings = None;
        match &put.what {
            What::Foe(row) => {
                (ep.ty, ep.id) = (0, *self.foes(vec![*row]).first()?);
            }
            What::Chest { item, trapped } => {
                (ep.ty, ep.id) = (1, (*trapped).into());
                ep.param[1] = item.map_or(-1, |[cat, id]| cat << 16 | id);
            }
            What::Portal(foes) => {
                (ep.ty, ep.id) = (1, MAGIC_CIRCLE);
                brings = foes.clone().map(|rows| self.foes(rows));
            }
            What::Person(_) | What::Spot(_) => return None,
        }
        let made = self.with_tasks(|c, x| c.entry_object_n(x, &mut ep, 1));
        // A portal is on its own list, and none is handed back.
        let portal = matches!(put.what, What::Portal(_));
        let made = if portal { self.combat.ctrl.list(Kind::Circle).pop()? } else { made? };
        if let Some(mc) = self.combat.ctrl.circle_mut(made) {
            (mc.ruled.put, mc.ruled.brings) = (true, brings);
        }
        Some(made)
    }

    /// The point `at`, at the player's height.
    pub(super) fn spot(&mut self, at: Spot) -> V4 {
        let player = self.player();
        let (pos, (sin, cos)) = (player.pos(), f32::from_bits(player.dirc()[2]).sin_cos());
        let [ahead, aside] = match at {
            Spot::At(Point { x, y }) => return [from_int(x), from_int(y), pos[2], ONE],
            Spot::Ahead { by, aside } => [by as f32, aside as f32],
        };
        // At heading 0 one looks along -y, with -x to the right.
        let way = [sin * ahead - cos * aside, -cos * ahead - sin * aside];
        let share = |k: u8| {
            let on = |i: usize| (f32::from_bits(pos[i]) + way[i] * f32::from(k) / 8.0).to_bits();
            [on(0), on(1), pos[2], ONE]
        };
        let raised = |p: V4| [p[0], p[1], (f32::from_bits(p[2]) + 60.0).to_bits(), p[3]];
        self.with_tasks(|c, x| {
            c.with_entry_cx(x, |_, cx| {
                let free = |to: &V4| cx.world.line(raised(pos), raised(*to), WALL_MASK, 1) == MINUS_ONE;
                (1..=8).rev().map(share).find(free).unwrap_or(pos)
            })
        })
    }
}
