//! Not the game's: the rules' `MusicChosen` hook (docs/port/rules.md), at the
//! load of a place's music.

use piney_data::sound::tables_of;
use piney_rules::hook::{Music, MusicChosen};
use piney_rules::{Action, Hook, HookKind};
use piney_sound::SqContext;

use super::AreaMode;

/// Whose music a bank is, for the banks of places.
fn music_of(bank: SqContext) -> Option<Music> {
    Some(match bank {
        SqContext::Town { town, crisis } => Music::Town { town: town.into(), crisis },
        SqContext::Field { field_type, bg, piros } => {
            Music::Field { kind: field_type.into(), weather: bg.into(), piros }
        }
        SqContext::Dungeon { dungeon_type, piros } => Music::Dungeon { kind: dungeon_type.into(), piros },
        SqContext::Event { field, .. } => Music::Story(field.into()),
        _ => return None,
    })
}

/// The bank `music` is in, None for a number no bank goes by.
fn bank_of(music: Music, area_prev: i32) -> Option<SqContext> {
    Some(match music {
        Music::Town { town, crisis } => SqContext::Town { town: town.try_into().ok()?, crisis },
        Music::Field { kind, weather, piros } => {
            SqContext::Field { field_type: kind.try_into().ok()?, bg: weather.try_into().ok()?, piros }
        }
        Music::Dungeon { kind, piros } => SqContext::Dungeon { dungeon_type: kind.try_into().ok()?, piros },
        Music::Story(area) => SqContext::Event { field: area.try_into().ok()?, area_prev },
    })
}

impl AreaMode {
    /// The bank to load where the game loads `bank`: a rule may have
    /// another place's.
    pub(super) fn rules_music(&mut self, bank: SqContext, area_prev: i32) -> SqContext {
        self.borrowed = None;
        let Some(music) = music_of(bank) else { return bank };
        if !self.world.state().rules.listening(HookKind::MusicChosen) {
            return bank;
        }
        let volume = self.world.volume();
        let row = bank.pick(tables_of(volume), volume).row;
        let silent = !row.is_some_and(|(r, _)| r.is_used());
        let mut chosen = bank;
        for a in self.told(&Hook::MusicChosen(MusicChosen { music, silent })) {
            match a {
                Action::Music(m) => match bank_of(m, area_prev) {
                    Some(b) => chosen = b,
                    None => tracing::warn!("{m:?}: there is no such music"),
                },
                a => tracing::warn!("{a:?} is not taken at MusicChosen"),
            }
        }
        if let (SqContext::Town { town, crisis }, true) = (chosen, chosen != bank) {
            self.borrowed = Some((town.into(), crisis));
        }
        chosen
    }
}
