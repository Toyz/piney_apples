//! Not the game's: the lines a rule writes at the side of the screen
//! (piney-rules' `Action::Note`, docs/port/rules.md). They stand on the right
//! below the map, the newest last, each in a chat balloon's window without the
//! tail and gone after four seconds. While a rule says what the buttons do
//! beside one held (`Action::Offer`), those lines stand there instead, over a
//! menu in the map's place.

use piney_data::tables::kanji;
use piney_data::volume::Volume;
use piney_desktop::draw::kanji::written::{own_line, own_words};
use piney_desktop::draw::kanji::{Kt, dec2sjis, str_width};
use piney_desktop::draw::own;
use piney_rules::Note;
use piney_rules::hook::Button;
use piney_rules::menu::Icon;

use crate::chat_msg::window;
use crate::ctrl::{Ctx, Draw, MenuCtrl};
use crate::icon;
use crate::items::ItemTables;
use crate::names::Names;
use crate::spr::{Obj, Spr};
use crate::window::{BUTTONS, disp_button};

/// How long a line stands, and how long it takes to come and to go.
const FRAMES: i16 = 120;
const COMES: i16 = 5;
const GOES: i16 = 10;
/// The lines up at once.
const MOST: usize = 5;
/// The first line's top, below the map and the bracelet's gauge, a line's
/// height and the way to the next.
const TOP: i32 = 272;
/// The first offer's over a menu.
const MENU_TOP: i32 = 98;
/// Where the offers in play end: the third panel is below.
const PANELS: i32 = 350;
const HEIGHT: i32 = 22;
const STEP: i32 = 26;
/// Where the windows end on the right.
const RIGHT: i32 = 500;
/// A window's rounded ends, and what the icon takes with its gap.
const END: i32 = 8;
const ICON: i32 = 18;
/// What a button's picture takes with its gap.
const BUTTON: i32 = 16 + GAP;
const GAP: i32 = 4;
/// The widest a text may be: a longer one goes on in the next line.
const WIDEST: i32 = 320;
/// `ccSpriteColorTable` rows: the party's balloons, and their text.
const COL_WINDOW: usize = 1;
const COL_TEXT: usize = 7;
/// The row the pages grey what cannot be used with.
const COL_GREY: usize = 0;

/// A line that is up.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Line {
    /// An offer's, and what its picture takes with the gap.
    button: Option<(Button, i32)>,
    pub icon: Option<Icon>,
    pub text: Vec<u8>,
    width: i32,
    rgb: [u8; 3],
    left: i16,
}

/// The rules' new notes taken, and the lines drawn below the rest of the
/// menu's layer. Under a menu, and while the world stands still, they wait.
pub fn disp(m: &mut MenuCtrl, x: &mut Ctx) {
    for note in x.save.rules.take_notes() {
        let lines = match note {
            Note::Text(s) => broken(&s, |s| text_width(x, s) <= WIDEST).map(Note::Text).collect(),
            Note::Pictured { icon, text } => {
                let mut icon = Some(icon);
                broken(&text, |s| text_width(x, s) <= WIDEST).map(|text| pictured(icon.take(), text)).collect()
            }
            other => vec![other],
        };
        for note in lines {
            let line = written(m.menu, x, &note);
            put(m, line);
        }
    }
    if m.still != 0 || m.bg_alpha != 0 || !m.offers.is_empty() {
        return;
    }
    for line in &mut m.notes {
        line.left -= 1;
    }
    m.notes.retain(|line| line.left > 0);
    let right = RIGHT + i32::from(m.margin);
    for (y, line) in (TOP..).step_by(STEP as usize).zip(&m.notes) {
        draw(&mut m.draws, (x.texts.volume, &x.texts.items), line, (right, y));
    }
}

/// What the buttons do beside the one held, sent before the menu's own
/// layer and so above it.
pub fn offers(m: &mut MenuCtrl, x: &mut Ctx) {
    let right = RIGHT + i32::from(m.margin);
    let high = STEP * m.offers.len() as i32;
    let top = if m.row().is_some() { MENU_TOP } else { TOP.min(PANELS - high) };
    for (y, (press, what)) in (top..).step_by(STEP as usize).zip(m.offers.clone()) {
        let line = offered(m.menu, x, press, &what);
        draw(&mut m.draws, (x.texts.volume, &x.texts.items), &line, (right, y));
    }
}

/// A line after those there, the oldest gone when they are too many.
fn put(m: &mut MenuCtrl, line: Line) {
    if m.notes.len() == MOST {
        m.notes.remove(0);
    }
    m.notes.push(line);
}

/// A line in the disc's own letters at the side.
pub(crate) fn tell(m: &mut MenuCtrl, x: &Ctx, text: Vec<u8>) {
    let width = str_width(x.fonts, &text, Kt::SmallProportional, &x.save.names());
    put(m, Line { button: None, icon: None, text, width, rgb: row(COL_TEXT), left: FRAMES });
}

/// How wide the port's own `text` is here.
fn text_width(x: &Ctx, text: &str) -> i32 {
    str_width(x.fonts, &own_line(x.texts.volume, text), Kt::SmallProportional, &x.save.names())
}

/// `text` in at most `MOST` lines that fit, each ended at a space where it
/// has one.
fn broken(text: &str, fits: impl Fn(&str) -> bool) -> impl Iterator<Item = String> {
    let mut rest = text.trim();
    std::iter::from_fn(move || {
        let first = rest.chars().next()?.len_utf8();
        let ends = rest.char_indices().map(|(i, c)| i + c.len_utf8());
        let most = ends.take_while(|&i| fits(&rest[..i])).last().unwrap_or(first);
        let whole = most == rest.len() || rest[most..].starts_with(' ');
        let end = if whole { most } else { rest[..most].rfind(' ').unwrap_or(most) };
        let (line, after) = rest.split_at(end);
        rest = after.trim_start();
        Some(line.trim_end().to_owned())
    })
    .take(MOST)
}

/// Row `n` of `ccSpriteColorTable`.
fn row(n: usize) -> [u8; 3] {
    let [r, g, b, _] = kanji::shared().sprite_color_table[n];
    [r, g, b]
}

/// What a button does: an item with how many the bag holds, all of it grey
/// where it could not be used.
fn offered(menu: i16, x: &mut Ctx, press: Button, what: &Note) -> Line {
    let at_hand = crate::menus::quick::at_hand(x, what);
    let mut line = written(menu, x, what);
    if let Note::Item(it) = what {
        let v = x.texts.volume;
        let held = piney_data::save::bag::get_item_num(&x.save.save, 0, it.cat, it.id);
        line.text = x.texts.items.item_name(it.cat, it.id);
        line.text.extend(own_words(v, v.region().pick(" x", "×")));
        line.text.extend(dec2sjis(v, held, 2, 0));
        line.width = str_width(x.fonts, &line.text, Kt::SmallProportional, &x.save.names());
    }
    if !at_hand {
        line.rgb = row(COL_GREY);
    }
    let names = x.save.names();
    let sign = names.signs.get(press).map(|own| own::wide(x.fonts, &names, own).ceil() as i32 + GAP);
    // Neither coming nor going.
    Line { button: Some((press, sign.unwrap_or(BUTTON))), left: FRAMES - COMES, ..line }
}

/// `text` under the picture `icon` where it has one.
fn pictured(icon: Option<Icon>, text: String) -> Note {
    match icon {
        Some(icon) => Note::Pictured { icon, text },
        None => Note::Text(text),
    }
}

/// `text`, as much of it as a line has room for.
fn cut<'a>(x: &Ctx, text: &'a str) -> &'a str {
    let ends = text.char_indices().map(|(i, c)| i + c.len_utf8());
    let fits = ends.rev().find(|&i| text_width(x, &text[..i]) <= WIDEST);
    &text[..fits.unwrap_or(0)]
}

fn written(menu: i16, x: &mut Ctx, note: &Note) -> Line {
    let v = x.texts.volume;
    let names = x.save.names();
    let fonts = x.fonts;
    let wide = |text: &[u8]| str_width(fonts, text, Kt::SmallProportional, &names);
    let (icon, text, rgb) = match note {
        Note::Skill(n) => {
            let skill = x.texts.items.skill(*n);
            let mut text = skill.map(|p| p.name.clone()).unwrap_or_default();
            text.extend(own_words(v, &format!(" {} SP", skill.map_or(0, |p| p.cost))));
            (None, text, row(COL_TEXT))
        }
        Note::Item(it) => {
            let mut text = x.texts.items.item_name(it.cat, it.id);
            if it.count > 1 {
                text.extend(own_words(v, v.region().pick(" x", "×")));
                text.extend(dec2sjis(v, it.count, 2, 0));
            }
            let shown = Names::listed(x, menu).shown(x, (it.cat, it.id), COL_TEXT);
            (Some(shown.icon.unwrap_or(Icon::Item(it.cat))), text, shown.rgb)
        }
        Note::Order(o) => (None, crate::menus::order::line(x, *o, None), row(COL_TEXT)),
        Note::Text(s) => (None, own_line(v, cut(x, s)), row(COL_TEXT)),
        Note::Pictured { icon, text } => (Some(icon.clone()), own_line(v, cut(x, text)), row(COL_TEXT)),
    };
    Line { button: None, icon, width: wide(&text), text, rgb, left: FRAMES }
}

/// The text, its icon and the window behind them, sent in that order: the
/// first sent is on top.
fn draw(draws: &mut Vec<Draw>, disc: (Volume, &ItemTables), line: &Line, (right, y): (i32, i32)) {
    let (volume, _) = disc;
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
    if let Some(icon) = &line.icon {
        left -= ICON;
        draws.push(icon::beside(disc, icon, [left, y_in], line.rgb, share(128)));
    }
    if let Some((button, wide)) = line.button {
        left -= wide;
        // Its picture, at the size it has at rest: at the top of its pulse.
        const REST: u32 = 24;
        let mut s = Spr::new(volume, Obj::MenuWindow, 2);
        s.set_alpha(share(128));
        s.dx = (left + wide - GAP - 8) as f32;
        s.dy = (y + HEIGHT / 2) as f32;
        disp_button(&mut s, BUTTONS.iter().position(|&b| b == button).unwrap_or(0) as i32, REST, 1);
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
        let items = ItemTables::of(volume, &piney_battle::Tables::of(volume));
        let alpha = |left: i16| {
            let line = Line { button: None, icon: None, text: b"Hi!".to_vec(), width: 24, rgb: [128; 3], left };
            let mut draws = Vec::new();
            draw(&mut draws, (volume, &items), &line, (RIGHT, TOP));
            let Some(Draw::Send(window)) = draws.pop() else { panic!("no window") };
            assert_eq!(window.len(), 6);
            window[0].rgba[3]
        };
        assert!(alpha(FRAMES - 1) < alpha(FRAMES - 3) && alpha(1) < alpha(5));
        assert_eq!((alpha(FRAMES - COMES), alpha(GOES)), (72, 72));
    }

    #[test]
    fn a_long_text_goes_on_in_the_next_line() {
        let lines = |text: &str| broken(text, |s| s.chars().count() <= 10).collect::<Vec<_>>();
        assert_eq!(lines("Hi there."), ["Hi there."]);
        assert_eq!(lines("There is something in it."), ["There is", "something", "in it."]);
        assert_eq!(lines("ten and ab cd"), ["ten and ab", "cd"]);
        assert_eq!(lines("雪の中に何かがいるようだ"), ["雪の中に何かがいるよ", "うだ"]);
        assert_eq!(lines("Llanfairpwllgwyngyll"), ["Llanfairpw", "llgwyngyll"]);
        assert_eq!(lines("  "), [""; 0]);
        assert_eq!(lines(&"word ".repeat(40)).len(), MOST);
        assert_eq!(broken("ab", |_| false).collect::<Vec<_>>(), ["a", "b"]);
    }
}
