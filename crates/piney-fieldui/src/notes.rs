//! Not the game's: the lines a rule writes at the side of the screen
//! (piney-rules' `Action::Note`, docs/port/rules.md). They stand on the right
//! below the map, the newest last, each in a chat balloon's window without the
//! tail and gone after four seconds.

use piney_data::tables::kanji;
use piney_data::volume::Volume;
use piney_desktop::draw::kanji::written::own_words;
use piney_desktop::draw::kanji::{Kt, dec2sjis, str_width};
use piney_rules::Note;

use crate::chat_msg::window;
use crate::ctrl::{Ctx, Draw, MenuCtrl};
use crate::menus::shop::icon_up;
use crate::names::Names;
use crate::spr::{Grid, Obj, Spr};

/// How long a line stands, and how long it takes to come and to go.
const FRAMES: i16 = 120;
const COMES: i16 = 5;
const GOES: i16 = 10;
/// The lines up at once.
const MOST: usize = 5;
/// The first line's top, below the map and the bracelet's gauge, a line's
/// height and the way to the next.
const TOP: i32 = 272;
const HEIGHT: i32 = 22;
const STEP: i32 = 26;
/// Where the windows end on the right.
const RIGHT: i32 = 500;
/// A window's rounded ends, and what the icon takes with its gap.
const END: i32 = 8;
const ICON: i32 = 18;
/// The widest a text may be: longer ones lose their end.
const WIDEST: i32 = 320;
/// `ccSpriteColorTable` rows: the party's balloons, and their text.
const COL_WINDOW: usize = 1;
const COL_TEXT: usize = 7;

/// A line that is up.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Line {
    pub icon: Option<i32>,
    pub text: Vec<u8>,
    width: i32,
    rgb: [u8; 3],
    left: i16,
}

/// The rules' new notes taken, and the lines drawn below the rest of the
/// menu's layer. Under a menu, and while the world stands still, they wait.
pub fn disp(m: &mut MenuCtrl, x: &mut Ctx) {
    for note in x.save.rules.take_notes() {
        let line = written(m.menu, x, &note);
        if m.notes.len() == MOST {
            m.notes.remove(0);
        }
        m.notes.push(line);
    }
    if m.still != 0 || m.bg_alpha != 0 {
        return;
    }
    for line in &mut m.notes {
        line.left -= 1;
    }
    m.notes.retain(|line| line.left > 0);
    let right = RIGHT + i32::from(m.margin);
    for (y, line) in (TOP..).step_by(STEP as usize).zip(&m.notes) {
        draw(&mut m.draws, x.texts.volume, line, (right, y));
    }
}

fn written(menu: i16, x: &mut Ctx, note: &Note) -> Line {
    let v = x.texts.volume;
    let names = x.save.names();
    let fonts = x.fonts;
    let wide = |text: &[u8]| str_width(fonts, text, Kt::SmallProportional, &names);
    let (icon, text, rgb) = match note {
        Note::Item(it) => {
            let mut text = x.texts.items.item_name(it.cat, it.id);
            if it.count > 1 {
                text.extend(own_words(v, v.region().pick(" x", "×")));
                text.extend(dec2sjis(v, it.count, 2, 0));
            }
            let rgb = Names::listed(x, menu).colour(x, (it.cat, it.id), COL_TEXT);
            (Some(x.texts.items.item_icon(it.cat)), text, rgb)
        }
        Note::Text(s) => {
            let [r, g, b, _] = kanji::shared().sprite_color_table[COL_TEXT];
            let mut s = s.replace(char::is_control, " ");
            // Half of a code in the game's texts.
            let coded = |s: &str| own_words(v, &s.replace('%', v.region().pick("%%", "\u{ff05}")));
            while wide(&coded(&s)) > WIDEST {
                s.pop();
            }
            (None, coded(&s), [r, g, b])
        }
    };
    Line { icon, width: wide(&text), text, rgb, left: FRAMES }
}

/// The text, its icon and the window behind them, sent in that order: the
/// first sent is on top.
fn draw(draws: &mut Vec<Draw>, volume: Volume, line: &Line, (right, y): (i32, i32)) {
    let stood = FRAMES - line.left;
    let share = |of: i32| {
        of * i32::from(stood.min(COMES)) / i32::from(COMES) * i32::from(line.left.min(GOES)) / i32::from(GOES)
    };
    let [r, g, b] = line.rgb;
    let text = right - END - line.width;
    let y_in = y + (HEIGHT - 16) / 2;
    draws.push(Draw::Text {
        obj: Obj::ChatKanji(0),
        text: line.text.clone(),
        dx: text as f32,
        dy: y_in as f32,
        rgba: [r, g, b, share(128) as u8],
        count: -1,
        kt: Kt::SmallProportional,
    });
    let mut left = text;
    if let Some(icon) = line.icon {
        left -= ICON;
        let mut s = Spr::new(volume, Obj::ItemIcon, 1);
        s.set_grid(Grid::ITEM_ICONS);
        s.rgb = line.rgb;
        s.set_alpha(share(128));
        s.dx = left as f32;
        s.dy = (y_in - icon_up(volume)) as f32;
        s.make_packet(icon);
        draws.push(Draw::Send(s.take()));
    }
    let mut w = window(volume);
    w.set_colour(COL_WINDOW);
    w.set_alpha(share(72));
    w.sy = (HEIGHT / 2) as f32;
    for (row, dy) in [(0, y), (8, y + HEIGHT / 2)] {
        w.dy = dy as f32;
        w.dx = (left - END) as f32;
        for (code, sx) in [(row, END), (row + 1, right - END - left), (row + 2, END)] {
            w.sx = sx as f32;
            w.make_packet(code);
        }
    }
    draws.push(Draw::Send(w.take()));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line comes, stands and goes within its frames, never brighter than
    /// a balloon.
    #[test]
    fn a_line_comes_and_goes() {
        let volume = piney_data::volume::Volume::Inf;
        if !piney_data::store::has_tables(volume) {
            eprintln!("skipped: no tables");
            return;
        }
        let alpha = |left: i16| {
            let line = Line { icon: None, text: b"Hi!".to_vec(), width: 24, rgb: [128; 3], left };
            let mut draws = Vec::new();
            draw(&mut draws, volume, &line, (RIGHT, TOP));
            let Some(Draw::Send(window)) = draws.pop() else { panic!("no window") };
            assert_eq!(window.len(), 6);
            window[0].rgba[3]
        };
        assert!(alpha(FRAMES - 1) < alpha(FRAMES - 3) && alpha(1) < alpha(5));
        assert_eq!((alpha(FRAMES - COMES), alpha(GOES)), (72, 72));
    }
}
