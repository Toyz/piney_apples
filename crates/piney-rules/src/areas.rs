//! [`crate::hook::AreaMade`] told, wherever the port makes an address into an
//! area: as the Chaos Gate shows it, as the party goes there, and as the
//! story names one of its own.

use piney_data::area::{AreaCode, AreaFlags, AreaTables};
use piney_data::save::SaveData;
use piney_data::store::Table;
use piney_data::volume::Volume;

use crate::hook::{AreaKey, AreaMade};
use crate::{Action, Book, Hook, HookKind};

impl Book {
    /// What `SimGenerateCode` made on `server`, as the rules have it.
    pub fn area_made(&mut self, volume: Volume, mut code: AreaCode, server: i32, save: &mut SaveData) -> AreaCode {
        if !self.listening(HookKind::AreaMade) {
            return code;
        }
        let tables = AreaTables::of(volume);
        let Some(plan) = code.plan(tables, AreaFlags::of(tables, save)) else { return code };
        let area = AreaKey { server, words: [code.a, code.b, code.c], field: code.event };
        for a in self.hook(volume, &Hook::AreaMade(AreaMade { area, plan }), save) {
            match a {
                Action::MakeArea(wish) => code.wish(&wish),
                a => tracing::warn!("{a:?} is not taken at AreaMade"),
            }
        }
        code
    }
}
