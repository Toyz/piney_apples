//! What a rule puts on the screen, and what it does with the parts of the
//! game's own display (docs/port/rules.md, "The screen"). All of it is for one
//! frame, in the display's own units: 512 across and 448 down from its top
//! left corner. A wider picture goes on past both sides, to
//! `-margin` and `512 + margin` ([`crate::hook::ScreenDrawn::margin`]).

use serde::{Deserialize, Serialize};

/// Something drawn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawing {
    /// Its top left corner, across and down; a text's by [`Align`].
    pub at: [i32; 2],
    /// r, g, b: a text's or a box's own, 255 full, with 128 the brightest the
    /// game's texts have; what a picture's are multiplied by, 128 as they are.
    pub colour: [u8; 3],
    /// 0 not to be seen, 128 hiding what is behind it.
    pub alpha: u8,
    /// Under the game's display, and not over it.
    pub behind: bool,
    pub what: Figure,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Figure {
    /// Lines in the game's letters, 16 down each or, `large`, 20. A `#Y`
    /// changes the colour as it does in the game's own texts.
    Text { text: String, align: Align, large: bool },
    /// A box of one colour, so large.
    Box([i32; 2]),
    /// The frame of the game's menu windows, so large.
    Window([i32; 2]),
    /// The picture the menus have beside an item of this category.
    Icon(i32),
    /// A picture of a mod's own, by its name (docs/port/textures.md).
    Picture(Picture),
}

/// Where a text stands to the place it is given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Align {
    /// It begins there.
    #[default]
    Left,
    /// Its middle is there.
    #[serde(alias = "Center")]
    Centre,
    /// It ends there.
    Right,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub name: String,
    /// How large it is drawn, whatever size it has.
    pub size: [i32; 2],
    /// Only this part of it: x, y, width and height, for a picture counted as
    /// so many across and down. So one of twice the size does as well.
    pub part: Option<Part>,
    /// Turned about its middle by so many degrees, clockwise.
    pub turn: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Part {
    pub of: [i32; 2],
    pub at: [i32; 2],
    pub size: [i32; 2],
}

/// A part of the display the game draws in The World.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Piece {
    /// The party's panels: faces, HP and SP, and the marks of what ails them.
    Party,
    /// The window of the one the action button is on.
    Target,
    /// The cursor over them, and the arrow to one out of sight.
    Cursor,
    /// The names over people and things.
    Names,
    /// The foes' life bars.
    FoeBars,
    /// The marks of a Protect Break.
    Protect,
    /// The band a fight begins with.
    Battle,
    /// The word of new mail.
    NewMail,
    /// The bracelet's gauge.
    Gauge,
    Map,
    /// The numbers that fly up from a blow or a cure.
    Numbers,
    /// The balloons of what the party says.
    Chat,
    /// The port's own lines at the side.
    Notes,
    /// The menu that is up, its list or its page.
    Page,
    /// The window at the foot of the screen: a page's help, a question, and
    /// what someone says.
    Message,
}

impl Piece {
    /// Those that stand in a corner or at an edge of the screen, and keep to it
    /// as they are drawn smaller or larger. The others are over what they are of,
    /// or a window that the text in it is written for.
    pub const SIZED: [Piece; 6] =
        [Piece::Party, Piece::Target, Piece::Battle, Piece::NewMail, Piece::Gauge, Piece::Map];
    /// The smallest and the largest of all the rules' together, in per cent.
    pub const SIZES: [i32; 2] = [25, 300];
}

/// What the rules want of a frame's screen, put together from their actions.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Screen {
    /// Those over the display and those under it, the last on top.
    pub over: Vec<Drawing>,
    pub under: Vec<Drawing>,
    pieces: Vec<(Piece, Option<[i32; 2]>)>,
    sizes: Vec<(Piece, i32)>,
}

impl Screen {
    /// The most that is drawn in a frame, more than fills the screen.
    const MOST: usize = 1024;

    /// One more thing on it; false when there are too many.
    pub fn draw(&mut self, d: Drawing) -> bool {
        if self.over.len() + self.under.len() == Self::MOST {
            return false;
        }
        if d.behind { &mut self.under } else { &mut self.over }.push(d);
        true
    }

    pub fn hide(&mut self, piece: Piece) {
        self.pieces.push((piece, None));
    }

    /// `piece` moved by so much, on top of what others move it by.
    pub fn shift(&mut self, piece: Piece, by: [i32; 2]) {
        self.pieces.push((piece, Some(by)));
    }

    /// `piece` so many per cent as large, on top of what others have it.
    pub fn resize(&mut self, piece: Piece, percent: i32) {
        self.sizes.push((piece, percent));
    }

    /// How large `piece` is, 1 as it would be without the rules.
    pub fn size(&self, piece: Piece) -> f32 {
        let [least, most] = Piece::SIZES;
        let of = self.sizes.iter().filter(|p| p.0 == piece && Piece::SIZED.contains(&piece));
        of.fold(100, |n, &(_, percent)| (n * percent.clamp(least, most) / 100).clamp(least, most)) as f32 / 100.0
    }

    /// How far `piece` is moved, across and down, or None where it is hidden.
    pub fn piece(&self, piece: Piece) -> Option<[f32; 2]> {
        let mut of = self.pieces.iter().filter(|p| p.0 == piece);
        of.try_fold([0.0; 2], |[x, y], &(_, by)| by.map(|[dx, dy]| [x + dx as f32, y + dy as f32]))
    }

    /// None of the game's own is touched.
    pub fn as_the_game(&self) -> bool {
        self.pieces.is_empty() && self.sizes.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_add_up_and_hidden_is_hidden() {
        let mut s = Screen::default();
        assert_eq!((s.piece(Piece::Map), s.as_the_game()), (Some([0.0; 2]), true));
        s.shift(Piece::Map, [0, 40]);
        s.shift(Piece::Map, [-8, 2]);
        s.hide(Piece::Party);
        s.shift(Piece::Party, [1, 1]);
        assert_eq!(s.piece(Piece::Map), Some([-8.0, 42.0]));
        assert_eq!(s.piece(Piece::Party), None);
        assert_eq!(s.piece(Piece::Gauge), Some([0.0; 2]));
    }

    #[test]
    fn sizes_go_one_on_the_other() {
        let mut s = Screen::default();
        s.resize(Piece::Map, 200);
        s.resize(Piece::Map, 75);
        s.resize(Piece::Gauge, 1000);
        s.resize(Piece::Names, 50);
        assert_eq!([Piece::Map, Piece::Gauge, Piece::Names, Piece::Party].map(|p| s.size(p)), [1.5, 3.0, 1.0, 1.0]);
        assert!(!s.as_the_game());
    }
}
