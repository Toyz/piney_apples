//! Not the game's: which Grunty the flute brings, which the rules may decide
//! (piney-rules' `FluteBlown` hook, docs/port/rules.md).

use piney_desktop::draw::kanji::written::own_words;
use piney_rules::hook::FluteBlown;
use piney_rules::{Action, Hook, HookKind};

use crate::ctrl::Ctx;

/// A rule's answer to the flute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comes {
    /// The one the player picks from the list.
    Asked,
    Kind(i32),
}

/// What the rules say to the flute blown here; None: as the game has it.
pub fn blown(x: &mut Ctx) -> Option<Comes> {
    if !x.save.rules.listening(HookKind::FluteBlown) {
        return None;
    }
    let grunties: Vec<i32> = x.world.pg_adult.iter().flatten().copied().collect();
    if grunties.is_empty() {
        return None;
    }
    let asks = x.texts.pers.grunty_select.is_some();
    let hook = Hook::FluteBlown(FluteBlown { grunties: grunties.clone(), asks });
    let mut comes = None;
    for a in x.save.rules.hook(x.texts.volume, &hook, &mut x.save.save) {
        match a {
            Action::AskGrunty => comes = Some(Comes::Asked),
            Action::Grunty(kind) if grunties.contains(&kind) => comes = Some(Comes::Kind(kind)),
            Action::Grunty(kind) => tracing::info!("no Grunty of kind {kind} can come here"),
            a => tracing::warn!("{a:?} is not taken at FluteBlown"),
        }
    }
    comes
}

/// The help over the list of Grunties: the disc's, or the port's own words
/// where the disc never asks.
pub fn help(x: &Ctx) -> [Vec<u8>; 2] {
    let own = x.texts.volume.region().pick("Which Grunty will you call?", "どのプチグソを呼びますか？");
    x.texts.pers.grunty_select.clone().unwrap_or_else(|| [own_words(x.texts.volume, own), Vec::new()])
}
