//! Not the game's: the pictures beside the items' names and the rules' rows
//! where a rule gives one (piney-rules' [`Icon`], docs/port/menus.md, "A
//! picture beside a row"), as large as the game's own.

use piney_data::volume::Volume;
use piney_desktop::eef::from_int;
use piney_rules::menu::Icon;
use piney_rules::screen::Picture;

use crate::ctrl::Draw;
use crate::items::ItemTables;
use crate::menus::shop::icon_up;
use crate::spr::{Grid, Obj, Spr};

/// How large the game's are.
const SIZE: [i32; 2] = [14, 16];

/// `icon` beside a text whose row is at `[x, y]`, in the text's colour.
pub(crate) fn beside(
    (volume, items): (Volume, &ItemTables),
    icon: &Icon,
    [x, y]: [i32; 2],
    rgb: [u8; 3],
    alpha: i32,
) -> Draw {
    let at = [x, y - icon_up(volume)].map(from_int);
    match icon {
        Icon::Item(category) => {
            let mut s = Spr::new(volume, Obj::ItemIcon, 1);
            s.set_grid(Grid::ITEM_ICONS);
            s.rgb = rgb;
            s.set_alpha(alpha);
            (s.dx, s.dy) = at.into();
            s.make_packet(items.item_icon(*category));
            Draw::Send(s.take())
        }
        Icon::Picture(name) => own(name, at, rgb, alpha),
    }
}

/// A mod's picture where the game has its own. It keeps its colours whatever
/// the text's, and is as bright as that: dark where a list greys it.
pub(crate) fn own(name: &str, at: [f32; 2], rgb: [u8; 3], alpha: i32) -> Draw {
    let light = rgb.into_iter().max().unwrap_or(0);
    let picture = Picture { name: name.to_owned(), size: SIZE, part: None, turn: 0 };
    let rgba = [light, light, light, alpha.clamp(0, 128) as u8];
    Draw::Picture { at, size: SIZE.map(from_int), rgba, picture }
}
