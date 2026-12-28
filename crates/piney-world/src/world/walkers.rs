//! Not the game's: the player characters who walk about a town, over the ways a
//! rule has laid (docs/port/walkers.md). They are the town's own (`ccRtownPC`,
//! [`crate::town::pc`]): only where they go is the rule's
//! ([`crate::town::ways`]).

use piney_battle::Rng;
use piney_battle::rules::restock::{can_be_traded, put_town_pick};
use piney_data::tables::types::ItemList;
use piney_data::{Error, Result};
use piney_rules::hook::Carried;
use piney_rules::put::Spot;
use piney_rules::walkers::Walkers;

use super::cast::Cast;
use super::{World, kind};
use crate::chara::npc::NpcRow;
use crate::ee::V4;
use crate::systems::npcs::Npc;
use crate::town::pc::{self, Pool, RtownPc, TownPcs};
use crate::town::ways::laid;

impl World {
    /// Whom a rule has walk about since the last frame; and nobody any more
    /// where that rule is off.
    pub(super) fn rules_walkers(&mut self) {
        let rules = &mut self.carry.state.rules;
        let asked = rules.take_walkers();
        if let Some(npcs) = self.cast.npcs_mut()
            && let Some(ways) = npcs.pcs().and_then(|t| t.ways.as_ref())
            && !rules.is_on(&ways.rule)
        {
            npcs.drop_walkers(&mut self.area.core_mut().hits);
            npcs.pcs_mut().into_iter().for_each(|t| t.ways = None);
        }
        let Some((rule, asked)) = asked else { return };
        if self.carry.scene.area != kind::TOWN {
            tracing::warn!("rule {rule}: its walkers are for a town");
            return;
        }
        let at: Vec<V4> = asked.places.iter().map(|p| self.spot(Spot::At(p.at))).collect();
        let done = self.with_cast(|c, w| walk(c, w, rule, &asked, &at));
        done.unwrap_or_else(|e| tracing::warn!("the walkers: {e}"));
    }
}

/// As a trade list of the save has it, at most the 99 one can carry.
fn entry(c: &Carried) -> ItemList {
    ItemList { id: c.id as i16, category: c.cat as i8, num: c.count.clamp(1, 99) as i8 }
}

/// `rule`'s in the place of those who walk there, on the cast's list. `at` are
/// the places' points.
fn walk(c: &mut dyn Cast, w: &mut World, rule: String, asked: &Walkers, at: &[V4]) -> Result<()> {
    let (volume, scene, player) = (w.volume, w.carry.scene, w.player().pos());
    let npcs = c.npcs_mut().ok_or_else(|| Error::NotFound("a place for people".into()))?;
    npcs.pcs_or(|| TownPcs::new(volume, scene.town, &w.area.core().file))?;
    let (hits, cc) = (&mut w.area.core_mut().hits, &mut w.carry.state.main.gens.cc);
    npcs.drop_walkers(hits);
    // Whoever is still there has their row's number, and no second may.
    let here: Vec<i32> = npcs.iter().map(Npc::id).collect();
    let town = npcs.pcs_mut().ok_or_else(|| Error::NotFound("the walking PCs' state".into()))?;
    let ways = laid(volume, rule, asked, at, cc);
    let slots = ways.slots.len();
    let mut rows: Vec<i32> = if asked.who.is_empty() {
        // As many as are asked for: that fewer walk there late in the story is
        // the game's own towns'.
        let pool = Pool::of(&town.tables, scene.server, &w.carry.state.save);
        let mut free: Vec<i32> = pool.rows().filter(|r| !here.contains(r)).collect();
        let mut draw = || Some(free.swap_remove((cc.rand() as u32 as usize).checked_rem(free.len())?));
        (0..slots).map_while(|_| draw()).collect()
    } else {
        asked.who.clone()
    };
    let mut seen = here;
    rows.retain(|&r| r >= 0 && !seen.contains(&r) && (seen.push(r), true).1);
    town.ways = Some(ways);
    let known = |c: &&Carried| can_be_traded(volume, c.cat, c.id);
    let offers: Vec<ItemList> = asked.offers.iter().filter(known).map(entry).collect();
    let mut files = pc::Files::new();
    let mut made = Vec::new();
    for (slot, r) in rows.into_iter().take(slots).enumerate() {
        let row = NpcRow::of(volume, r as usize)?;
        let model = pc::load_model(&w.archive, &mut files, &town.tables, &row)?;
        made.push(RtownPc::place(town, &row, &model, slot as i32, player, hits, cc)?);
        if !offers.is_empty() {
            let drawn = offers[cc.rand() as u32 as usize % offers.len()];
            put_town_pick(&mut w.carry.state.save, volume, i32::from(row.id), drawn);
        }
    }
    made.into_iter().for_each(|pc| npcs.push(Npc::Pc(Box::new(pc))));
    Ok(())
}
