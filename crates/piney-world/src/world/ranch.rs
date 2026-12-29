//! Not the game's: the ranch a rule has in a town (docs/port/ranches.md). The
//! Grunties are made as the towns' own are ([`crate::grunty`]).

use piney_data::keyed::Keyed;
use piney_data::{Error, Result};
use piney_rules::hook::{GruntyFed, RanchId};
use piney_rules::put::Spot;
use piney_rules::ranch::{Herd, Ranch};
use piney_rules::{Hook, HookKind};

use super::people::heading;
use super::{World, kind};
use crate::ee::V4;
use crate::grunty::ranch::{Feeding, Own};
use crate::grunty::{self, AffectFn, Ground, Meal, Pen, Tables};
use crate::systems::npcs::Npc;

/// The food `foodTbl` begins with, among the key items.
const FOODS: i32 = 26;
/// How far one runs that is not told where.
const RUNS: f32 = 2500.0;

impl World {
    /// The ranch a rule has asked for since the last frame, and none any more
    /// where that rule is off. Neither while a menu could be a Grunty's.
    pub(super) fn rules_ranch(&mut self) {
        let has = self.own_ranch().map(|own| own.rule.clone());
        if has.is_none() || self.may_open_menu() {
            let asked = self.carry.state.rules.take_ranch();
            let over = has.is_some_and(|rule| asked.is_some() || !self.carry.state.rules.is_on(&rule));
            if let Some(npcs) = self.cast.npcs_mut().filter(|_| over) {
                npcs.drop_ranch(&mut self.area.core_mut().hits);
            }
            if let Some((rule, ranch)) = asked {
                self.open_ranch(&rule, &ranch).unwrap_or_else(|e| tracing::warn!("rule {rule}: its ranch: {e}"));
            }
        }
        self.keep_herd();
        self.rules_fed();
    }

    fn own_ranch(&self) -> Option<&Own> {
        self.cast.npcs()?.grunties().find_map(|g| g.own.as_deref())
    }

    /// What the young one has become, for the rule whose ranch it is on: only
    /// that one writes to the record.
    fn keep_herd(&mut self) {
        let Some(npcs) = self.cast.npcs() else { return };
        let young = npcs.grunties().filter(|g| g.affect_fn != AffectFn::Grown);
        let rules = &mut self.carry.state.rules;
        for (own, like) in young.filter_map(|g| Some((g.own.as_deref()?, g.town))) {
            let herd = Herd { like, server: self.carry.scene.server, growth: own.kept };
            if rules.herd(&own.rule, &own.who) != Some(&herd) {
                rules.keep_herd(&own.rule, &own.who, herd);
            }
        }
    }

    /// The meals of the frame told to the rules.
    fn rules_fed(&mut self) {
        let Some(npcs) = self.cast.npcs_mut() else { return };
        for (id, Meal { food, num, grow, level, grown }) in npcs.take_meals() {
            if !self.carry.state.rules.listening(HookKind::GruntyFed) {
                continue;
            }
            let own = self.cast.npcs().and_then(|n| n.grunty(id)?.own.as_deref());
            let ranch = own.map(|own| RanchId { rule: own.rule.clone(), who: own.who.clone() });
            let [size, smell, crooked, cruel, iq, pure] = grow.shown().map(i32::from);
            let fed = GruntyFed {
                ranch,
                food: FOODS + i32::from(food),
                count: num.into(),
                level: level.unwrap_or(grow.level).into(),
                grew: level.is_some(),
                size,
                smell,
                crooked,
                cruel,
                iq,
                pure,
                kind: grown.map(|(kind, _)| kind),
                runs: grown.is_some_and(|(_, again)| again),
                at: self.rules_place(),
            };
            let state = &mut self.carry.state;
            state.rules.tell(self.volume, &Hook::GruntyFed(fed), &mut state.save);
        }
    }

    fn open_ranch(&mut self, rule: &str, ranch: &Ranch) -> Result<()> {
        let not = |why: &str| Err(Error::NotFound(why.into()));
        if self.carry.scene.area != kind::TOWN {
            return not("a town for it");
        }
        if self.cast.npcs().is_none_or(|n| n.grunties().next().is_some()) {
            return not("room for it: this town has one of the game's");
        }
        let like = ranch.like.clamp(1, 4);
        let tables = Keyed::made_by(self.volume, |&v| Tables::of(v))?;
        let was = self.carry.state.rules.herd(rule, &ranch.who).map_or_else(Default::default, |h| h.growth);
        let (rows, now) = grunty::placed(was, like);
        let own = self.lay_out(rule, ranch, &tables);
        let core = self.area.core_mut();
        let mut pen = Pen {
            archive: &self.archive,
            tables: &tables,
            bodies: &mut grunty::Bodies::load(&self.archive)?,
            ground: Ground::Own(&own),
            grow: was,
            town: like,
        };
        let made = grunty::set_dogs(&mut pen, &mut core.hits, &rows, [was, now])?;
        if let Some(npcs) = self.cast.npcs_mut() {
            made.into_iter().for_each(|g| npcs.push(Npc::Grunty(Box::new(g))));
            npcs.set_grunty_tables(tables);
        }
        Ok(())
    }

    /// The ranch's places on the ground there.
    fn lay_out(&mut self, rule: &str, ranch: &Ranch, tables: &Tables) -> Own {
        let mut on = |at| self.spot(Spot::At(at));
        let route: Vec<V4> = ranch.route.iter().map(|&p| on(p)).collect();
        let stalls = ranch.stalls.map(|s| (on(s.at), heading(s.turn)));
        let fed = Feeding::like_dun_loireag(tables, on(ranch.feeding.at), heading(ranch.feeding.turn)[2]);
        let [x, y, z, _] = ranch.runs.map_or_else(|| fed.behind(RUNS.to_bits()), on);
        let (rule, who) = (rule.to_string(), ranch.who.clone());
        Own { rule, who, route, stalls, feeding: fed, runs: [x, y, z], kept: Default::default() }
    }
}
