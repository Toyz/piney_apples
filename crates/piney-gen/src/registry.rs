//! The Event NPC's Item List (menu 91 from America's Mutation on, 89 on
//! Japan's Vol. 4), its tables found through its code: the handler
//! `ccThMenu`'s jump table gives for it, and
//! its data addresses in the order the code first builds them (the
//! completion's record, then the groups' page counts and categories).
//! None on Infection.

use crate::race::{body, code, data, menu_handler, tables};
use crate::volume::Ctx;

/// Item List's tables (MUT gcmn addresses in the docs).
#[derive(Clone, Copy, Debug, Default)]
pub struct RegistryAddrs {
    /// The record the Event NPC says when the list is complete (MUT
    /// 0x00669d90).
    pub done: u32,
    /// Each group's page count (0x006822e0) and its pages' categories
    /// (0x006822f0).
    pub pages: u32,
    pub cats: u32,
}

/// Item List's table addresses on the volume (Japan's Vol. 4 on).
pub fn addrs(c: &Ctx) -> Result<RegistryAddrs, String> {
    if !c.volume.later() {
        return Err(format!("{} has no Item List", c.volume));
    }
    let (lo, code) = code(c)?;
    let f = body(lo, &code, menu_handler(c, lo, &code, c.volume.region().pick(91, 89))?);
    let t: Vec<u32> = tables(c, lo, f).into_iter().filter(|&a| data(c, a)).collect();
    match t[..] {
        [done, pages, cats, ..] => Ok(RegistryAddrs { done, pages, cats }),
        _ => Err(format!("Item List builds {} tables ({t:x?}), want three", t.len())),
    }
}
