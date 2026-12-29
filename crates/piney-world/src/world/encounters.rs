//! Not the game's: what the rules have a say in where foes are met
//! (docs/port/encounters.md): the rows an area's portals draw from, what a
//! portal brings out, and the foes, chests, portals and people of the rules'
//! own.

use piney_battle::boss;
use piney_battle::chara::Char;
use piney_battle::enemy::ai::EntryParam;
use piney_battle::enemy::entry::{self, Comes, EventRegistry, Kind, MAGIC_CIRCLE};
use piney_battle::enemy::motion::WALL_MASK;
use piney_battle::enemy::own::{self, Habits, MOST_HP, Numbers, Own};
use piney_battle::geom::MINUS_ONE;
use piney_battle::might::Might;
use piney_battle::party::kite::{MapBounds, w2p_pos};
use piney_battle::rules::skill::bits::MAGIC;
use piney_battle::tables::Tables;
use piney_events::Raised;
use piney_rules::hook::{AreaCleared, Foe, FoesChosen, Holds, Place, PortalOpened};
use piney_rules::put::{self, Monster, Powers, Put, Spot, Traits, What};
use piney_rules::{Action, Hook, HookKind, Met, Point, Stand, happened};

use super::people::Person;
use super::{Scene, World, kind};
use crate::combat::{BattleData, Combat};
use crate::ee::{ONE, V4, add, from_int, to_int};
use crate::field::area::FieldArea;

/// The foes that stand round one portal.
const ROUND: usize = 8;

/// How small and how large a foe can be made, in percent.
const SIZES: [i32; 2] = [20, 500];
/// The same of how fast.
const PACES: [i32; 2] = [10, 500];
/// And of how strong.
const STRENGTHS: [i32; 2] = [1, 1000];
/// As far as from one side of a field to the other and back, and the frames a
/// foe waits at most.
const FAR: i32 = 48_000;
const LONG: i32 = 9_000;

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
            Action::Foes(mut rows) => {
                rows.retain(|&row| there_is(data, row));
                chosen = Some(rows).filter(|rows| !rows.is_empty());
            }
            a => tracing::warn!("{a:?} is not taken at FoesChosen"),
        }
    }
    chosen
}

/// Whether the disc has a foe of this row; said in the log where not.
fn there_is(data: &BattleData, row: i32) -> bool {
    let has = usize::try_from(row).is_ok_and(|r| r < data.t.enemies.len());
    if !has {
        tracing::warn!("this disc has no foe {row}");
    }
    has
}

/// What a rule has said of how a foe is to go about things.
fn habits(tables: &Tables, h: &put::Habits) -> Habits {
    let float = |n: Option<i32>, high: i32| n.map(|n| (n.clamp(0, high) as f32).to_bits());
    let strong = |n: Option<i32>| n.map(|n| n.clamp(0, 999) as i16);
    let spell = |&n: &i32| {
        let is = tables.skill(n).is_some_and(|s| s.ty & MAGIC != 0);
        if !is {
            tracing::warn!("{n} is not a spell");
        }
        is
    };
    let spells = |all: &Vec<i32>| {
        let mut all = all.iter().copied().filter(spell);
        std::array::from_fn(|_| all.next().unwrap_or(0))
    };
    Habits {
        speed: h.speed.map(|percent| (percent.clamp(PACES[0], PACES[1]) as f32 / 100.0).to_bits()),
        view_range: float(h.sees, FAR),
        area: float(h.roams, FAR),
        atk_range: float(h.stands, FAR),
        attack_delay: h.pause.map(|n| n.clamp(0, LONG)),
        target_type: h.prefers.map(|p| p as i32),
        mag: h.spells.as_ref().map(spells),
        atk: strong(h.power),
        hit: strong(h.accuracy),
        element: h.element.map(|e| (e as u8).checked_sub(1)),
    }
}

/// What a rule has said of a foe, kept to what the game's numbers can be.
fn own(tables: &Tables, t: &Traits) -> Own {
    let within = |n: Option<i32>, low: i16, high: i16| n.map(|n| n.clamp(low.into(), high.into()) as i16);
    let four = |p: Powers| [p.attack, p.defence, p.accuracy, p.evasion];
    let elements = t.elements.map_or([None; 6], |e| e.map(Some));
    let elm = [&four(t.physical)[..], &four(t.magical), &elements, &[t.mind, t.body]].concat();
    let code = |&[cat, id]: &[i32; 2]| cat << 16 | id;
    // The rarest again where there are fewer than three.
    let item = t.gives.last().map(|last| std::array::from_fn(|k| code(t.gives.get(k).unwrap_or(last))));
    Own {
        rule: t.rule.clone(),
        who: t.who.clone(),
        name: t.name.clone(),
        size: t.size.map(|percent| (percent.clamp(SIZES[0], SIZES[1]) as f32 / 100.0).to_bits()),
        model: t.model.clone(),
        tint: t.tint.map(|t| own::Tint {
            rate: (t.depth.clamp(0, 100) as f32).to_bits(),
            colour: u32::from_le_bytes([t.colour[0], t.colour[1], t.colour[2], 0]),
        }),
        numbers: Numbers {
            level: within(t.level, 1, 99),
            hp: within(t.hp, 1, MOST_HP),
            sp: within(t.sp, 0, 9999),
            protect: within(t.protect, 1, MOST_HP),
            elm: std::array::from_fn(|k| within(elm[k], 0, 999)),
            item,
        },
        habits: habits(tables, &t.habits),
    }
}

/// What a rule has said of how strong a foe is, in percent.
fn might(m: &put::Might) -> Might {
    let part = |n: Option<i32>| n.map_or(100, |n| n.clamp(STRENGTHS[0], STRENGTHS[1]));
    let four = |p: Powers| [p.attack, p.defence, p.accuracy, p.evasion];
    let elm = [&four(m.physical)[..], &four(m.magical), &[None; 6], &[m.mind, m.body]].concat();
    Might {
        level: part(m.level),
        hp: part(m.hp),
        sp: part(m.sp),
        protect: part(m.protect),
        elm: std::array::from_fn(|k| part(elm[k])),
    }
}

/// What circle `who` has been set to give, by its entry's `param`.
fn holds(c: &Combat, who: usize) -> Option<Holds> {
    let mc = c.ctrl.circle(who)?;
    if let Some(foes) = &mc.ruled.brings {
        return Some(Holds::Foes { rows: foes.iter().map(|f| f.row).collect() });
    }
    let [_, kind, row, n] = mc.obj.ent.param;
    Some(match (kind, row) {
        (0, 0..) => Holds::Foes { rows: vec![row; n.clamp(1, ROUND as i32) as usize] },
        (1, 0..) => Holds::Thing { row },
        _ => Holds::Chance,
    })
}

pub(crate) fn units(pos: V4) -> Point {
    Point { x: to_int(pos[0]), y: to_int(pos[1]), z: Some(to_int(pos[2])) }
}

/// `p`, as high as `by` where it does not say.
fn high(p: Point, by: V4) -> V4 {
    [from_int(p.x), from_int(p.y), p.z.map_or(by[2], from_int), ONE]
}

impl Combat {
    /// The foe of scene index `i` with what is a rule's own.
    fn make_foe(&mut self, i: usize, own: Own) {
        let foe = self.foes.get_mut(i).and_then(Option::as_mut);
        own::make(&self.data.t, (&mut self.scene.chars[i], foe), own);
    }

    /// The foe of scene index `i`, just met, as strong as `by` has it.
    fn scale_foe(&mut self, i: usize, by: Might) {
        if self.scene.chars[i].is_boss() {
            boss::strengthen(&mut self.scene, i, by);
        } else {
            by.lay_on(&mut self.scene.chars[i]);
        }
    }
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
        self.rules_met();
        self.carry.state.rules.place = self.rules_place();
        self.carry.state.rules.entrance = self.area.dungeon_pos().map(units);
        self.carry.state.rules.idol = crate::rules::idol(&self.combat.ctrl);
        if let Some(field) = self.area.get::<FieldArea>()
            && self.carry.state.rules.scenery.is_empty()
        {
            self.carry.state.rules.scenery = field.scenery().into();
        }
        self.rules_place_made();
        self.rules_harm();
        self.rules_moves();
        self.rules_healing();
        self.rules_portals();
        self.rules_cleared();
        for (rule, put) in self.carry.state.rules.take_puts() {
            let done = match &put.what {
                What::Person(p) => {
                    let at = self.spot(put.at);
                    self.put_person(rule, p, at)
                }
                What::Spot(site) => {
                    let at = self.spot(put.at);
                    let held = matches!(put.at, Spot::At(Point { z: Some(_), .. }));
                    self.put_site(rule, site, at, held)
                }
                _ => self.put(&put).is_some(),
            };
            if !done {
                tracing::warn!("{put:?}: not to be put here");
            }
        }
        self.rules_people();
        self.rules_walkers();
        self.rules_ranch();
        // Who comes near them is told of in this frame.
        self.rules_met();
        let (bounds, player, at) = (self.bounds(), self.player().pos(), self.rules_place());
        let way = |p| units(w2p_pos(&bounds, player, high(p, player)).0);
        let piney_desktop::SaveState { rules, save, .. } = &mut self.carry.state;
        rules.tread(self.volume, way, at, save);
    }

    /// Where the people and the things of the rules' own are, on the map.
    fn rules_met(&mut self) {
        let hits = &self.area.core().hits;
        let met =
            |p: &Person| Met { rule: p.rule.clone(), who: p.who.clone(), at: units(hits.w2m(p.pc.core.ch.pos).0) };
        self.carry.state.rules.people = self.people().map(met).collect();
    }

    pub(super) fn bounds(&self) -> MapBounds {
        Combat::bounds(self.carry.scene.area, &self.area.core().hits)
    }

    /// The way from the one under the pad to `pos`, whose height is kept. A
    /// field goes round: what is past its one edge is near its other.
    pub fn way_to(&self, pos: V4) -> V4 {
        w2p_pos(&self.bounds(), self.player().pos(), pos).0
    }

    /// `pos` as it is counted on `by`'s side of a field's edge.
    pub(super) fn beside(&self, pos: V4, by: V4) -> V4 {
        let way = w2p_pos(&self.bounds(), by, pos).0;
        [add(by[0], way[0]), add(by[1], way[1]), pos[2], ONE]
    }

    /// The heading at `from` that looks at the player.
    pub(super) fn to_player(&self, from: V4) -> V4 {
        let [dx, dy, ..] = self.way_to(from).map(|v| -f32::from_bits(v));
        [0, 0, dx.atan2(-dy).to_bits(), ONE]
    }

    /// The rules told of every portal of the room being open, the frame after
    /// the combat saw the last one open.
    fn rules_cleared(&mut self) {
        if !std::mem::take(&mut self.combat.area_cleared) || !self.carry.state.rules.listening(HookKind::AreaCleared) {
            return;
        }
        let hook = Hook::AreaCleared(AreaCleared { at: self.rules_place() });
        let state = &mut self.carry.state;
        for a in state.rules.hook(self.volume, &hook, &mut state.save) {
            tracing::warn!("{a:?} is not taken at AreaCleared");
        }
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
                    Action::Bring(foes) => {
                        let foes = self.foes(&foes);
                        if let Some(mc) = self.combat.ctrl.circle_mut(who) {
                            mc.ruled.brings = Some(foes);
                        }
                    }
                    a => tracing::warn!("{a:?} is not taken at PortalOpened"),
                }
            }
        }
    }

    /// What was `raised` in a frame of play told to the rules, in the order it
    /// was. A foe that has come is what one of them makes of it.
    pub fn rules_happened(&mut self, raised: &[Raised]) {
        self.rules_skills();
        self.rules_blows();
        self.rules_healed();
        if raised.is_empty() {
            return;
        }
        let (at, party) = (self.rules_place(), self.party_members());
        for r in raised {
            let known = r.foe.and_then(|i| self.known(i));
            let Some(hook) = happened::hook(&r.event, at, &party, known.as_ref()) else { continue };
            let state = &mut self.carry.state;
            for a in state.rules.hook(self.volume, &hook, &mut state.save) {
                match (a, &hook, r.foe) {
                    (Action::Make(t), Hook::FoeMet(m), Some(i)) if !m.foe.boss => {
                        let own = own(&self.combat.data.t, &t);
                        self.combat.make_foe(i, own);
                    }
                    (Action::Scale(m), Hook::FoeMet(_), Some(i)) => self.combat.scale_foe(i, might(&m)),
                    (a, ..) => tracing::warn!("{a:?} is not taken at {:?}", hook.kind()),
                }
            }
        }
    }

    /// The foe of scene index `i` as a rule is told of it; its row is the
    /// event's to say.
    fn known(&self, i: usize) -> Option<Foe> {
        let ch = self.combat.scene.chars.get(i)?;
        let (rule, who) = crate::rules::known(ch);
        Some(Foe { boss: ch.is_boss(), row: ch.id().into(), rule, who, pos: Some(units(ch.pos)) })
    }

    /// `foes` as they can stand round a portal, their looks loaded; without
    /// those whose model the disc does not have.
    fn foes(&mut self, foes: &[Monster]) -> Vec<Comes> {
        let data = &self.combat.data;
        let here = foes.iter().filter(|f| there_is(data, f.row)).take(ROUND);
        let mut here: Vec<Comes> = here.map(|f| Comes { row: f.row, own: own(&data.t, &f.own) }).collect();
        let mut files = crate::chara::foe::Files::new(self.archive.clone());
        let looks = &mut self.combat.cast.looks;
        looks.add_enemies(&mut files, data, &here.iter().map(|f| f.row).collect::<Vec<_>>());
        here.retain(|f| looks.enemy(f.row).is_some());
        here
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
        let mut alone = None;
        match &put.what {
            What::Foe(foe) => {
                let foe = self.foes(std::slice::from_ref(foe)).pop()?;
                (ep.ty, ep.id) = (0, foe.row);
                alone = Some(foe.own);
            }
            What::Chest { item, trapped } => {
                (ep.ty, ep.id) = (1, (*trapped).into());
                ep.param[1] = item.map_or(-1, |[cat, id]| cat << 16 | id);
            }
            What::Portal(foes) => {
                (ep.ty, ep.id) = (1, MAGIC_CIRCLE);
                brings = foes.as_ref().map(|foes| self.foes(foes));
            }
            What::Person(_) | What::Spot(_) => return None,
        }
        let made = self.with_tasks(|c, x| c.entry_object_n(x, &mut ep, 1));
        // A portal is on its own list, and none is handed back.
        let portal = matches!(put.what, What::Portal(_));
        let made = if portal { self.combat.ctrl.list(Kind::Circle).pop()? } else { made? };
        if let Some(own) = alone {
            self.combat.make_foe(made, own);
        }
        if let Some(mc) = self.combat.ctrl.circle_mut(made) {
            (mc.ruled.put, mc.ruled.brings) = (true, brings);
        }
        Some(made)
    }

    /// `p` on the ground, at the player's height.
    pub fn ground(&self, p: Point) -> V4 {
        self.area.core().hits.w2m(high(p, self.player().pos())).0
    }

    /// Where the person, the spot or the foe is that rule `by` calls `who`.
    pub fn whereabouts(&self, by: &str, who: &str) -> Option<V4> {
        let foe = |ch: &Char| {
            let (rule, known) = crate::rules::known(ch);
            !ch.dead() && rule.as_deref() == Some(by) && known.as_deref() == Some(who)
        };
        let person = self.people().find(|p| p.rule == by && p.who == who);
        let foe = || self.combat.scene.chars.iter().find(|ch| foe(ch)).map(|ch| ch.pos);
        let spot = || self.carry.state.rules.circle(by, who).map(|c| self.ground(c.at));
        person.map(|p| p.pc.core.ch.pos).or_else(foe).or_else(spot)
    }

    /// The point `at`, at the player's height.
    pub(super) fn spot(&mut self, at: Spot) -> V4 {
        let player = self.player();
        let (pos, (sin, cos)) = (player.pos(), f32::from_bits(player.dirc()[2]).sin_cos());
        let [ahead, aside] = match at {
            Spot::At(p) => return self.ground(p),
            Spot::Ahead { by, aside } => [by as f32, aside as f32],
        };
        // At heading 0 one looks along -y, with -x to the right.
        let way = [sin * ahead - cos * aside, -cos * ahead - sin * aside];
        let share = |k: u8| {
            let on = |i: usize| (f32::from_bits(pos[i]) + way[i] * f32::from(k) / 8.0).to_bits();
            [on(0), on(1), pos[2], ONE]
        };
        let raised = |p: V4| [p[0], p[1], (f32::from_bits(p[2]) + 60.0).to_bits(), p[3]];
        let to = self.with_tasks(|c, x| {
            c.with_entry_cx(x, |_, cx| {
                let free = |to: &V4| cx.world.line(raised(pos), raised(*to), WALL_MASK, 1) == MINUS_ONE;
                (1..=8).rev().map(share).find(free).unwrap_or(pos)
            })
        });
        self.area.core().hits.w2m(to).0
    }
}
