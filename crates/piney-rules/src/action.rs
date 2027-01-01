//! What a rule does about a hook: plain values the port carries out at the
//! hook's point. An action a hook does not take is left undone with a
//! warning in the log (docs/port/rules.md lists which hook takes which).

use piney_data::area::plan::Wish;
use piney_data::save::{Class, Stat};
use serde::{Deserialize, Serialize};

use crate::air::Air;
use crate::book::Json;
use crate::carry::Limit;
use crate::chance::Dice;
use crate::harm::{Fighter, Pace, Share};
use crate::healing;
use crate::hook::{Button, Carried, Music, PartyOrder, Sought, Ware};
use crate::mail::MailText;
use crate::menu::{Icon, Menu, Row};
use crate::put::{Errand, Might, Monster, Put, Traits, What};
use crate::ranch::Ranch;
use crate::screen::{Drawing, Piece};
use crate::setting::Value;
use crate::sign::Shown;
use crate::sound::{Sound, Tune};
use crate::town_map::TownMap;
use crate::walkers::Walkers;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Action {
    /// [`crate::hook::DungeonEntered`] with `fresh`: the placed object of
    /// this handle deleted again (its draws were made all the same).
    Remove(u32),
    /// [`crate::hook::DungeonEntered`]: the room's breakables, dummy by
    /// dummy; the dummies past the list are the game's.
    Breakables(Vec<Breakable>),
    /// Any hook: the rule's mail `key` delivered, new (as `NewMail`, when
    /// its slot is empty) or already read (`ReadNewMail`), then put at
    /// `order` in the mail order list. Its slot is handed out the first
    /// time and kept in the rule's state; nothing happens when it is in
    /// the order list already.
    Deliver {
        key: String,
        mail: MailText,
        read: bool,
        order: Order,
    },
    /// Any hook: the rule's mail `key` marked read, if it is unread.
    MarkRead {
        key: String,
    },
    /// Any hook: word `name`, with `value`, to every rule that listens for
    /// word ([`crate::hook::SignalSent`]) but the one that sends it, once the
    /// hook is over.
    Signal {
        name: String,
        value: serde_json::Value,
    },
    /// Any hook: what another rule did as this one called it
    /// ([`crate::Others::call`]): its state then, and actions of its own.
    As {
        rule: String,
        saved: Json,
        run: Json,
        dice: Dice,
        does: Vec<Action>,
    },
    /// [`crate::Rule::migrate`] only: a mail an older port left in the
    /// port's slots made the rule's mail `key`, with its text.
    Claim {
        slot: u16,
        key: String,
        mail: MailText,
    },
    /// Item `cat:id` from the bag used as the Items menu uses it: its sound,
    /// effect and window, one taken from the bag. At
    /// [`crate::hook::Operate`] on the target, instead of the menu; at
    /// [`crate::hook::Arrived`] at once on Kite, as a book or a tool is.
    /// Left undone when the bag holds none or Items would not use it so. At
    /// [`crate::hook::Chord`] in play as [`Action::UseSkill`] uses a skill.
    UseItem {
        cat: i32,
        id: i32,
    },
    /// [`crate::hook::Draw`]: the frames drawn so, until the port asks
    /// again.
    Look(Look),
    /// [`crate::hook::ItemNamed`]: the name, its icon and its count drawn in
    /// this colour (r, g, b, 128 full as on the PS2), as dark as the grey it
    /// takes the place of where the page greys the item. At
    /// [`crate::hook::AreaNamed`]: the area's words. At
    /// [`crate::hook::ReplyNamed`]: the reply. Of two rules' the later rule's
    /// holds.
    Colour([u8; 3]),
    /// [`crate::hook::ItemNamed`]: this picture beside the name, as dark as
    /// the name where the page greys it. A page that has none beside its
    /// names shows none.
    Icon(Icon),
    /// [`crate::hook::MapDrawn`]: the mark at this place of its `hidden`
    /// drawn on this frame's map all the same.
    Reveal(u32),
    /// [`crate::hook::InfectionMoved`]: Kite's infection is this instead, 0
    /// to 100. At any other hook it is this from the next frame on.
    Infection(i32),
    /// [`crate::hook::ExperienceGained`]: they are given this much instead,
    /// 0 or more.
    Experience(i32),
    /// [`crate::hook::ActionButton`]: the button counts as pushed on this
    /// frame, or as not, whatever the player does.
    Push(bool),
    /// [`crate::hook::WallMet`]: he walks on as though the wall were not
    /// there. Foes, people and boxes stop him all the same.
    Pass,
    /// Any hook: this story area on its server's Word List, as the scripts'
    /// `gate_add` puts it there, and its three words held. Left alone when it
    /// is on it already, or has no address on this disc.
    ListArea(i32),
    /// [`crate::hook::SkillsListed`]: the page lists these instead, from the
    /// top. Nothing is learned by it, and the save stays as it is.
    Skills(Vec<i32>),
    /// [`crate::hook::FluteBlown`]: the player is asked which Grunty comes, as
    /// from Mutation on.
    AskGrunty,
    /// [`crate::hook::FluteBlown`]: the Grunty of this kind comes, unasked, if
    /// it is one that can.
    Grunty(i32),
    /// [`crate::hook::SaddleButton`]: the Grunty looks for the nearest of
    /// these, whatever its kind, and takes Kite there if there is one.
    Search(Sought),
    /// Any hook: a line at the side of the screen, in The World, below those
    /// there already.
    Note(Note),
    /// [`crate::hook::ItemShown`]: the item goes in without the window, and
    /// play goes on. Left undone where there is no room for it.
    NoWindow,
    /// [`crate::hook::Chord`]: the two buttons are the rule's, and the game
    /// hears nothing of them until they are let go. [`crate::hook::Operate`]:
    /// the menu it would open stays shut, and one the rule asks for comes.
    Taken,
    /// [`crate::hook::Chord`] in play: this skill of Kite's (a row of
    /// `skillTbl`) used as Skills uses it once it is chosen there, without
    /// the page. The game's reasons not to are told at the side.
    UseSkill(i32),
    /// Any hook: an order given to those with Kite, and his line with it, as
    /// from CHAT without the menu: as soon as he could open that. At
    /// [`crate::hook::Chord`] in play at once, and the game asks for the
    /// target of one that has a target. Its reasons not to are told at the
    /// side.
    OrderParty(PartyOrder),
    /// Beside a use at [`crate::hook::Chord`]: no question for the target. It
    /// goes to the one the action button is on, if it may, or to the first
    /// the question would offer.
    Unasked,
    /// [`crate::hook::ButtonHeld`]: a line that says what `press` does, up
    /// while the button is held: an item with how many the bag holds, grey
    /// where that is none.
    Offer {
        press: Button,
        what: Note,
    },
    /// [`crate::hook::StorageListed`]: Elf's Haven has room for so many kinds
    /// of item, in place of the save's 99. What is past those the port keeps
    /// beside the save ([`crate::haven`]). With less room than is taken,
    /// nothing goes in and all can be taken out.
    Room(i32),
    /// [`crate::hook::ShopListed`]: the shop sells these instead, from the top
    /// and at these prices. What it gives for an item stays half the game's
    /// price.
    Sells(Vec<Ware>),
    /// [`crate::hook::TownsListed`]: the gate goes to these instead, from the
    /// top. One the disc does not have is left out, and so is the one it
    /// stands in.
    Towns(Vec<i32>),
    /// [`crate::hook::MusicChosen`]: this plays there instead.
    Music(Music),
    /// Any hook: the pad drives this one of the party, by the character's
    /// number, and Kite fights on his own; 0 is Kite again. Left undone where
    /// they cannot ([`crate::hook::Member::can_lead`]). Kite is back by
    /// himself when an event begins, they fall or leave, he mounts a Grunty,
    /// or the rule that asked is turned off.
    Lead(i32),
    /// Any hook: this one of the party, by the character's number, gets so
    /// much HP and SP back, shown as a healing's, up to what they have at
    /// most. Not in a town, nor for one who is down.
    Heal {
        member: i32,
        hp: i32,
        sp: i32,
    },
    /// Any hook: this one of the party, who is down, is brought back as by a
    /// Resurrect. Not in a town.
    Revive(i32),
    /// Any hook: `count` of an item into a character's bag, 0 Kite's, as all
    /// that is got goes into it: 99 of a kind at most, and nothing where the
    /// bag has no place. No [`crate::hook::ItemGot`] tells of it.
    GiveItem {
        member: i32,
        item: Carried,
    },
    /// Any hook: `count` of an item out of a character's bag, or none at all
    /// where it holds fewer.
    TakeItem {
        member: i32,
        item: Carried,
    },
    /// Any hook: Kite's gold raised by so much, or lowered, 0 to 9999999.
    Gold(i32),
    /// Any hook: one of a character's lasting numbers raised by so much, or
    /// lowered, as the books raise them.
    Raise {
        member: i32,
        stat: Stat,
        by: i32,
    },
    /// Any hook: Kite has this keyword, by its number in
    /// [`crate::hook::AreaKey::words`]. Left undone for one the disc has not.
    GiveWord(i32),
    /// [`crate::hook::ScreenDrawn`]: this on the screen for the frame, over
    /// what was drawn before it.
    Show(Drawing),
    /// [`crate::hook::ScreenDrawn`]: this part of the game's display left out
    /// for the frame. It goes on all the same, and is back where it would be.
    HidePiece(Piece),
    /// [`crate::hook::ScreenDrawn`]: this part of the game's display so much
    /// further right and down for the frame.
    MovePiece {
        piece: Piece,
        by: [i32; 2],
    },
    /// [`crate::hook::ScreenDrawn`]: this one of [`Piece::SIZED`] so many per
    /// cent as large for the frame, in the corner it stands in.
    SizePiece {
        piece: Piece,
        percent: i32,
    },
    /// Any hook: this menu, once the player could open PERSONAL, and the
    /// answer to [`crate::hook::MenuAnswered`]. Asked for there, it comes in
    /// the place of the one just answered. Of one name a rule has one waiting,
    /// the last; more than eight in all do not wait.
    Menu(Menu),
    /// [`crate::hook::MenuOpened`]: this row below those of the menu, the
    /// answer to [`crate::hook::MenuAnswered`].
    AddRow(Row),
    /// Any hook: this in the field or the dungeon's room the player is in, on
    /// the next frame of play; a person in a town too. Gone when they leave it.
    Put(Put),
    /// Any hook: someone the rule has put here goes there, or away.
    Send {
        who: String,
        errand: Errand,
    },
    /// Any hook: these walk about the town the player is in, and nobody else
    /// of the game's player characters, until they leave it.
    Walkers(Walkers),
    /// Any hook: this ranch in the town the player is in, which has none of
    /// the game's, until they leave it; what lives there is kept.
    Ranch(Box<Ranch>),
    /// Any hook: the Root Town the player is in has this map, one that has none
    /// and one of the game's in the place of its own, until it is left, the rule
    /// is off or a rule says otherwise; None is the game's own.
    TownMap(Option<Box<TownMap>>),
    /// Any hook: so much more experience for this character, 0 Kite. Each
    /// thousand is a level, on their next frame in a field or a dungeon.
    GiveExperience {
        member: i32,
        by: i32,
    },
    /// Any hook: Kite has this character's member address.
    GiveAddress(i32),
    /// Any hook: this character joins the party, in a town at once and
    /// elsewhere with the next place. Left undone where it is full.
    Join(i32),
    /// Any hook: this one leaves it.
    Part(i32),
    /// Any hook: this one of the party is kept at all their HP and SP, until
    /// it is taken back or the rule is off.
    Unharmed {
        member: i32,
        on: bool,
    },
    /// Any hook: this character moves as the set `set` of a mod's movements has
    /// it (docs/port/moves.md), until a rule says otherwise or this one is off;
    /// with none, as the game has it.
    MoveAs {
        member: i32,
        set: Option<String>,
    },
    /// Any hook: this character is of this class from now on, in the save, once
    /// the player could open PERSONAL. In their hands is `weapon`, a row of its
    /// list, or with none the best they have in the bag, else its first; armour
    /// too heavy for it is changed likewise. What they had on goes into the bag,
    /// and where that has no room for it nothing is changed.
    SetClass {
        member: i32,
        class: Class,
        weapon: Option<i32>,
    },
    /// The fog, the sky and the light of the place are these, until it is
    /// left or a rule says otherwise; the default is the game's own.
    Air(Air),
    /// Any hook: these of the game's things standing in the field, by their
    /// [`Landmark::id`](crate::scenery::Landmark::id), are gone, neither seen
    /// nor in the way, or are there again; until the field is left or the rule
    /// is off.
    ClearScenery {
        which: Vec<usize>,
        gone: bool,
    },
    /// Any hook: these play in place of the place's own music and of its
    /// battles', until it is left or a rule says otherwise; the default is the
    /// game's own.
    PlayMusic(Tune),
    PlaySound(Sound),
    /// Any hook: the mod's recording of this name is not to be heard any more.
    StopSound(String),
    /// Any hook: wherever the game shows this button it is shown as that, until
    /// a rule says otherwise or the rule is off; the default is the game's own.
    ShowButton(Button, Shown),
    /// Any hook: every foe here loses so much HP, as by a blow of Kite's.
    HarmFoes(i32),
    /// [`crate::hook::BlowLanded`]: one of the two loses so much HP, as by a
    /// blow of the other's.
    Harm {
        whom: Fighter,
        hp: i32,
    },
    /// Any hook: harm is so much of what the game says it is, until the rule
    /// says otherwise of the same two or is off. Of several that fit all count.
    ScaleHarm(Share),
    /// Any hook: the blows of plain attacks are swung faster or slower, likewise.
    ScalePace(Pace),
    /// Any hook: healing is, likewise.
    ScaleHealing(healing::Share),
    /// Any hook: nobody is given more of an item than this, until the rule
    /// says otherwise of the same items or is off. The tightest limit counts.
    CarryLimit(Limit),
    /// Any hook: every foe's Protect is broken for a minute.
    BreakProtects,
    /// Any hook: the party goes there, as soon as the player could open
    /// PERSONAL.
    Go(Way),
    /// Any hook: a rule's switch, or one of its settings, as the player would
    /// have it on the launcher's page, and kept as that is.
    SetRule {
        id: String,
        setting: Option<String>,
        to: Value,
    },
    /// [`crate::hook::PortalOpened`]: these foes, in the place of what it would
    /// have brought; none for none.
    Bring(Vec<Monster>),
    /// [`crate::hook::FoeMet`]: the foe that has come is this. Not a boss.
    Make(Traits),
    /// [`crate::hook::FoeMet`]: the foe that has come is this strong; a boss
    /// with its parts, and whatever row it takes until it is met in another
    /// form or gone.
    Scale(Might),
    /// [`crate::hook::FoesChosen`]: these rows are the area's.
    Foes(Vec<i32>),
    /// [`crate::hook::AreaMade`]: the area is made with this, the rest as its
    /// words have it. Of one of the story's areas only the sky.
    MakeArea(Wish),
    /// [`crate::hook::ItemShown`]: this item (category, number) in its place.
    Instead([i32; 2]),
}

impl Action {
    /// With rule `id`'s name on each foe in it.
    pub(crate) fn signed(mut self, id: &str) -> Action {
        let sign = |own: &mut Traits| own.rule = id.to_string();
        match &mut self {
            Action::Make(own) => sign(own),
            Action::Put(Put { what: What::Foe(foe), .. }) => sign(&mut foe.own),
            Action::Bring(foes) | Action::Put(Put { what: What::Portal(Some(foes)), .. }) => {
                foes.iter_mut().for_each(|foe| sign(&mut foe.own));
            }
            _ => {}
        }
        self
    }
}

/// Where a rule has the party go.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Way {
    /// A Root Town, by its number.
    Town(i32),
    /// The area these three keywords make on the server the party is on, by
    /// their numbers.
    Area([i32; 3]),
}

/// What a line at the side of the screen says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Note {
    /// An item: its icon, its name and, more than one, how many.
    Item(Carried),
    /// A skill: its name and what it costs.
    Skill(i32),
    /// An order: whom it is for and the game's words for it.
    Order(PartyOrder),
    Text(String),
    /// A text with a picture before it.
    Pictured {
        icon: Icon,
        text: String,
    },
}

/// A change to how the port draws a frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    /// What is `drawn` so fades far off into `colour` (r, g, b, 255 full),
    /// not into the fog's own.
    Fog { drawn: Drawn, colour: [u8; 3] },
    /// The picture called `name`, as a mod's own are called
    /// (docs/port/textures.md), drawn otherwise wherever it is drawn. Of two
    /// rules' for one picture the later rule's holds.
    Picture { name: String, paint: Paint },
    /// What the game draws as its model `name` is drawn as the shape `instead`
    /// of a mod's (docs/port/models.md), or with none not at all: a whole file's
    /// by the file's name, or one of its models by both
    /// (`cw1hsw00+MDL_cw1hsw00`). Of two rules' for one the later rule's holds.
    Model { name: String, instead: Option<String> },
    /// The shape `shape` of a mod's is drawn beside what the game draws as its
    /// model `name`, on the same bones: a hat, a pair of wings. All that the
    /// rules ask for are.
    Beside { name: String, shape: String },
}

/// How a picture is drawn otherwise. The default is as it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Paint {
    /// As this other picture of its file, of its size.
    pub instead: Option<String>,
    /// Its colours' hue turned by so many degrees: red by 120 is green.
    pub hue: i32,
    /// Their saturation and lightness, in per cent of what they are.
    pub saturation: u32,
    pub light: u32,
    /// Only where it plainly differs from this other picture of its file: a
    /// coat, where that is the same person in another.
    pub unlike: Option<String>,
    /// Only colours whose hue lies from the first of these degrees up to the
    /// second, round the wheel: 330 to 30 are the reds.
    pub hues: Option<[i32; 2]>,
}

impl Default for Paint {
    fn default() -> Paint {
        Paint { instead: None, hue: 0, saturation: 100, light: 100, unlike: None, hues: None }
    }
}

/// How a primitive goes onto the picture (the GS's ALPHA).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Drawn {
    /// Over it, hiding it.
    Opaque,
    /// Mixed with it.
    Mixed,
    /// Added to it: a glow, a flame.
    Added,
    /// Taken from it: a shadow.
    Subtracted,
}

/// A breakable dummy's object.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Breakable {
    /// As the game makes it (its row drawn, or its family's).
    Game,
    /// Made with this row.
    Stands(i32),
    /// Not made.
    Broken,
}

/// Where a delivered mail goes in the order list (oldest first; the
/// mailer lists the newest first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Order {
    /// The first free place, as the game's `NewMail` puts it: the newest.
    Last,
    /// The oldest.
    First,
    /// Just before or after mail `n` (last when `n` is not in the list).
    Before(u16),
    After(u16),
}
