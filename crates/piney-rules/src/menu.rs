//! Menus of the rules' own in the game's windows ([`crate::Action::Menu`],
//! docs/port/menus.md), their goods on the game's Buy and Trade pages
//! (docs/port/counters.md), and the rows they put in the game's lists.

use serde::{Deserialize, Serialize};

use crate::book::Json;
use crate::hook::{Carried, Ware};

/// A list for the player to choose from, all else standing still under it.
/// With no rows it is its text alone, until OK. [`crate::hook::MenuOpened`]
/// may give it more as it comes up.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Menu {
    /// What [`crate::hook::MenuAnswered`] calls it; one with none is not
    /// answered.
    pub name: String,
    /// On the window's frame: capital letters, digits and spaces.
    pub title: String,
    /// In the window at the foot of the screen, while the row under the
    /// cursor has nothing to say there.
    pub text: String,
    pub rows: Vec<Row>,
    /// The cursor begins on the row of this value, or else on the first.
    pub select: Json,
    /// What someone says before the list comes, or alone.
    pub speech: Speech,
    pub page: Page,
}

/// What a [`Menu`] shows the player.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Page {
    /// Its rows, or its text alone.
    #[default]
    Rows,
    /// The game's Buy page with these to sell, one with a price below 0 for
    /// what the game asks. Each time something is bought is an answer, a
    /// [`Sold`].
    Shop(Vec<Ware>),
    /// The game's Trade pages with these to be had. A trade is an answer, its
    /// [`Swap::value`], and the page's end.
    Trade(Vec<Swap>),
    /// One of the pages behind the game's own counters, as it is there.
    Counter(Counter),
}

/// What a merchant's, Elf's Haven's or the Recorder's list leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Counter {
    /// Kite sells: each time an answer, a [`Sold`].
    Sell,
    /// From his bag to Elf's Haven: each time a [`Carried`].
    Deposit,
    /// And back, likewise.
    Withdraw,
    /// The Recorder's.
    Save,
}

/// Something to be had for up to three others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Swap {
    pub gives: Carried,
    pub wants: Vec<Carried>,
    /// What the answer hands back.
    pub value: Json,
}

/// What was bought of a [`Page::Shop`] or sold at a [`Counter::Sell`], and for
/// how much in all.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sold {
    pub cat: i32,
    pub id: i32,
    pub count: i32,
    pub price: i32,
}

/// Someone speaking, in the game's window for it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Speech {
    /// The name over what they say.
    pub speaker: String,
    /// One after the other, each in as many windows as it takes.
    pub says: Vec<String>,
}

/// A picture beside a line of text, as large as the menus' own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Icon {
    /// The one the menus have for an item of this category.
    Item(i32),
    /// A mod's own, by its name (docs/port/textures.md).
    Picture(String),
}

/// A row of a list.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Row {
    pub text: String,
    /// At the window's right edge: a price, a count.
    pub right: String,
    /// In the window at the foot of the screen, while the cursor is on it.
    pub help: String,
    /// Before its text.
    pub icon: Option<Icon>,
    /// Drawn grey, and OK on it only buzzes.
    pub grey: bool,
    /// What the answer hands back.
    pub value: Json,
}

/// A menu asked for, and the rule that asked.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asked {
    pub by: String,
    pub menu: Menu,
}

/// A row put in one of the game's lists, and the rule whose it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Added {
    pub by: String,
    pub row: Row,
}

/// The game's lists a rule may put rows in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum List {
    /// PERSONAL, in a town, a field or a dungeon.
    Personal,
    /// OPTION.
    Options,
    /// The START button's, on the desktop and The World's title page.
    System,
}

impl List {
    /// What [`crate::hook::MenuAnswered`] calls it.
    pub fn name(self) -> &'static str {
        match self {
            List::Personal => "Personal",
            List::Options => "Options",
            List::System => "System",
        }
    }
}
