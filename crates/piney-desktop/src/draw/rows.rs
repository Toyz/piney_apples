//! Not the game's: how a rule's row stands in a menu's list
//! (docs/port/menus.md): its icon, its text, and at the window's edge what it
//! has there.

use piney_data::volume::Volume;
use piney_rules::menu::Row;

use super::kanji::written::own_line;
use super::kanji::{Fonts, Kt, Names, str_width};

/// A window's cell across, a row's height, and what an icon takes with its gap.
pub const CELL: i32 = 14;
pub const ROW: i32 = 20;
pub const ICON: i32 = 18;
/// The least between a row's text and what stands at its right.
pub const GAP: i32 = 14;
/// The rows a list has room for above the help.
pub const SHOWN: usize = 10;

/// The cells `rows` take across.
pub fn cells<'a>(v: Volume, fonts: &Fonts, names: &Names, rows: impl IntoIterator<Item = &'a Row>) -> i32 {
    let wide = |s: &str| str_width(fonts, &own_line(v, s), Kt::SmallProportional, names);
    let across = rows.into_iter().map(|r| {
        let right = if r.right.is_empty() { 0 } else { GAP + wide(&r.right) };
        wide(&r.text) + right + if r.icon.is_some() { ICON } else { 0 }
    });
    (across.max().unwrap_or(0) + CELL - 1) / CELL
}
