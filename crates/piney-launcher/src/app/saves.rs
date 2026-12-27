//! The Saves page: a built part and one of its twelve slots picked, the
//! slot's save opened in the editor ([`crate::save_edit`]), its fields by
//! section (the player, the party, a member's bag, the storage, the key
//! items, the flags), the changes shown before anything is written, then
//! the slot written with its index record rebuilt and a backup kept, which
//! Revert puts back. The pad and the keys work it as the import chooser.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use gpui::{AnyElement, ClickEvent, Context, FontWeight, SharedString, div, prelude::*, px, relative};
use piney_data::save::{Held, Stock};
use piney_data::volume::Volume;
use piney_desktop::card;
use piney_desktop::card::savesys::{INFO_COUNT, SaveDataInfo};

use super::{
    Banner, Block, Focus, Launcher, Look, Page, Target, Tone, banner_line, button, panel, shown_path, styled_button,
    time_text, widgets,
};
use crate::nav::Action;
use crate::save_edit::{EQUIP_SLOTS, Edit, Entry, Field, Rules, STATS, Toggle, slot_name};
use crate::theme;

/// Rows a page turn moves in a long list.
const PAGE_ROWS: isize = 8;

/// The editor's sections, as its tabs name them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Player,
    Party,
    Bag,
    Storage,
    KeyItems,
    Flags,
}

impl Tab {
    pub const ALL: [Tab; 6] = [Tab::Player, Tab::Party, Tab::Bag, Tab::Storage, Tab::KeyItems, Tab::Flags];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Player => "Player",
            Tab::Party => "Party",
            Tab::Bag => "Bag",
            Tab::Storage => "Storage",
            Tab::KeyItems => "Key items",
            Tab::Flags => "Flags",
        }
    }
}

/// A line of a section.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// Which member the section shows.
    Member,
    Name,
    Number(Field),
    Toggle(Toggle),
    /// A member's piece in a slot (0-4).
    Wear(usize, usize),
    /// One more item for a list.
    Add(Stock),
}

/// What is open over a row: the name being typed or stepped, a number
/// being entered digit by digit, or a list to pick from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    Name { text: Vec<char>, cursor: usize, why: Option<String> },
    Number { field: Field, value: i64, digit: u32 },
    Pick { what: Pickable, query: String, at: usize },
}

/// What a list picks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pickable {
    Wear(usize, usize),
    Add(Stock),
}

/// Where the focus is while editing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    Tabs,
    Row(usize),
    /// Review the changes and save.
    Save,
}

/// A slot's save being edited, and the editor's place in it.
pub struct Editing {
    pub edit: Edit,
    pub tab: Tab,
    /// The member shown, by its place in [`Edit::members`].
    member: usize,
    pub at: Spot,
    pub open: Option<Open>,
    /// How many kinds of item the game keeps in the storage past the save's
    /// own places, which the editor leaves alone.
    beside: usize,
}

/// After a save: the line said, the backup kept, whether it was put
/// back, and whether the focus is on Revert (else on Close).
pub struct Written {
    pub part: Volume,
    pub slot: usize,
    pub backup: PathBuf,
    pub line: Banner,
    pub reverted: bool,
    pub on_revert: bool,
}

pub enum Stage {
    /// The parts and the chosen part's slots.
    Choose,
    /// A slot's save waiting for its part's tables.
    Loading {
        slot: usize,
        bytes: Vec<u8>,
        beside: usize,
    },
    Editing(Editing),
    /// The changes listed, waiting for the player's word.
    Review(Editing),
    /// Leaving with changes not saved: asked first.
    Leaving(Editing),
    Done(Written),
}

/// The Saves page's state.
pub struct SavePage {
    pub parts: Vec<Volume>,
    pub part: Option<Volume>,
    /// The chosen part's slots: a used one's record.
    pub slots: [Option<SaveDataInfo>; INFO_COUNT],
    /// The slot list's focus, None on the parts' row.
    pub chosen: Option<usize>,
    pub stage: Stage,
    rules: HashMap<Volume, Result<Arc<Rules>, String>>,
    loading: Option<(Volume, Receiver<Result<Rules, String>>)>,
    /// A line under the slots (a slot that cannot be opened).
    pub note: Option<Banner>,
}

/// What the page asks of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The focus back to the column of pages.
    Leave,
    /// The part's tables read, for the slot waiting.
    Load(Volume),
}

impl Default for SavePage {
    fn default() -> SavePage {
        SavePage {
            parts: Vec::new(),
            part: None,
            slots: [None; INFO_COUNT],
            chosen: None,
            stage: Stage::Choose,
            rules: HashMap::new(),
            loading: None,
            note: None,
        }
    }
}

impl Editing {
    fn new(edit: Edit, beside: usize) -> Editing {
        Editing { edit, tab: Tab::Player, member: 0, at: Spot::Tabs, open: None, beside }
    }

    /// The member the section shows.
    pub fn member_id(&self) -> usize {
        let m = self.edit.members();
        m.get(self.member).or(m.first()).copied().unwrap_or(0)
    }

    /// The section's rows.
    pub fn rows(&self) -> Vec<Row> {
        let e = &self.edit;
        let m = self.member_id();
        let numbers = |fields: Vec<Field>| fields.into_iter().map(Row::Number);
        let held =
            |stock: Stock| e.stock(stock).into_iter().map(move |h| Row::Number(Field::Count(stock, h.category, h.id)));
        match self.tab {
            Tab::Player => vec![
                Row::Name,
                Row::Number(Field::PlayTime),
                Row::Number(Field::Gold(0)),
                Row::Toggle(Toggle::Bracelet),
                Row::Number(Field::DrainCount),
                Row::Toggle(Toggle::Cleared),
            ],
            Tab::Party => {
                let mut f = vec![Field::Level(m), Field::Exp(m), Field::Gold(m), Field::MaxHp(m), Field::MaxSp(m)];
                if m != 0 {
                    f.push(Field::Friendship(m));
                }
                f.extend((0..STATS.len()).map(|s| Field::Stat(m, s)));
                std::iter::once(Row::Member)
                    .chain(numbers(f))
                    .chain((0..EQUIP_SLOTS).map(|s| Row::Wear(m, s)))
                    .collect()
            }
            Tab::Bag => {
                std::iter::once(Row::Member).chain(held(Stock::Bag(m))).chain([Row::Add(Stock::Bag(m))]).collect()
            }
            Tab::Storage => held(Stock::Storage).chain([Row::Add(Stock::Storage)]).collect(),
            Tab::KeyItems => e.rules.key_items().map(|k| Row::Number(Field::KeyItem(k.id))).collect(),
            Tab::Flags => std::iter::once(Toggle::Bracelet)
                .chain(e.addresses().map(Toggle::Member))
                .chain(e.rules.towns.iter().map(|&(t, _)| Toggle::Town(t)))
                .chain(e.rules.words.iter().map(|&(w, _)| Toggle::Word(w)))
                .map(Row::Toggle)
                .collect(),
        }
    }

    /// The row the focus is on.
    pub fn row(&self) -> Option<Row> {
        match self.at {
            Spot::Row(i) => self.rows().get(i).copied(),
            _ => None,
        }
    }

    fn set_tab(&mut self, tab: Tab) {
        self.tab = tab;
        self.open = None;
    }

    fn step_tab(&mut self, by: isize) {
        let at = Tab::ALL.iter().position(|&t| t == self.tab).unwrap_or(0);
        self.set_tab(Tab::ALL[at.saturating_add_signed(by).min(Tab::ALL.len() - 1)]);
    }

    fn step_member(&mut self, by: isize) {
        let n = self.edit.members().len();
        self.member = self.member.saturating_add_signed(by).min(n.saturating_sub(1));
    }

    /// The focus moved `by` rows: from the tabs onto the rows, past the
    /// last onto Save.
    fn move_by(&mut self, by: isize) {
        let n = self.rows().len();
        self.at = match (self.at, by < 0) {
            (Spot::Tabs, true) => Spot::Tabs,
            (Spot::Tabs, false) if n == 0 => Spot::Save,
            (Spot::Tabs, false) => Spot::Row((by as usize - 1).min(n - 1)),
            (Spot::Row(i), true) => i.checked_add_signed(by).map_or(Spot::Tabs, Spot::Row),
            (Spot::Row(i), false) if i + (by as usize) < n => Spot::Row(i + by as usize),
            (Spot::Row(_), false) => Spot::Save,
            (Spot::Save, true) if n == 0 => Spot::Tabs,
            (Spot::Save, true) => Spot::Row(n.saturating_sub(by.unsigned_abs())),
            (Spot::Save, false) => Spot::Save,
        };
    }

    /// Left or Right on the focused place: a tab, a member, a number's
    /// step, a yes or no.
    fn step(&mut self, by: isize) {
        match (self.at, self.row()) {
            (Spot::Tabs, _) => self.step_tab(by),
            (_, Some(Row::Member)) => self.step_member(by),
            (_, Some(Row::Number(f))) => {
                let v = self.edit.value(f);
                self.edit.set(f, v + by as i64 * self.edit.step_size(f));
            }
            (_, Some(Row::Toggle(t))) => self.edit.set_toggle(t, by > 0),
            _ => {}
        }
        self.keep_in_rows();
    }

    /// A row gone (an item counted down to none): the focus on the
    /// nearest still there.
    fn keep_in_rows(&mut self) {
        let n = self.rows().len();
        if let Spot::Row(i) = self.at
            && i >= n
        {
            self.at = if n == 0 { Spot::Tabs } else { Spot::Row(n - 1) };
        }
    }

    /// A on the focused row: an entry or a list opened, a yes or no
    /// turned over.
    fn choose(&mut self) {
        let Some(row) = self.row() else { return };
        self.open = match row {
            Row::Name => {
                let text: Vec<char> = self.edit.name().chars().collect();
                Some(Open::Name { cursor: text.len(), text, why: None })
            }
            Row::Number(field) => Some(Open::Number { field, value: self.edit.value(field), digit: 0 }),
            Row::Toggle(t) => {
                let on = self.edit.toggle_on(t);
                self.edit.set_toggle(t, !on);
                None
            }
            Row::Wear(m, s) => Some(Open::Pick { what: Pickable::Wear(m, s), query: String::new(), at: 0 }),
            Row::Add(stock) if self.edit.has_room(stock) => {
                Some(Open::Pick { what: Pickable::Add(stock), query: String::new(), at: 0 })
            }
            Row::Add(_) | Row::Member => None,
        };
        if let Some(Open::Pick { what: Pickable::Wear(m, s), .. }) = self.open {
            let worn = self.edit.worn(m, s);
            let k = self.choices(Pickable::Wear(m, s), "").iter().position(|e| e.id == worn).unwrap_or(0);
            if let Some(Open::Pick { at, .. }) = &mut self.open {
                *at = k;
            }
        }
    }

    /// The items a list offers, `query` narrowing them by name.
    pub fn choices(&self, what: Pickable, query: &str) -> Vec<Entry> {
        let q = query.trim().to_lowercase();
        let named = |e: &&Entry| q.is_empty() || e.name.to_lowercase().contains(&q);
        let rules = &self.edit.rules;
        match what {
            Pickable::Wear(m, s) => {
                rules.wearable(self.edit.member(m).job, s).into_iter().filter(named).cloned().collect()
            }
            Pickable::Add(stock) => {
                let had: Vec<(i8, i16)> = self.edit.stock(stock).iter().map(|h: &Held| (h.category, h.id)).collect();
                rules.stockable().filter(|e| !had.contains(&(e.category, e.id))).filter(named).cloned().collect()
            }
        }
    }

    /// A press while an entry or a list is open; false when none is.
    fn act_open(&mut self, a: Action) -> bool {
        let Some(open) = self.open.take() else { return false };
        self.open = match (open, a) {
            (_, Action::Back) => None,
            (Open::Name { text, cursor, .. }, Action::Choose) => {
                let name = String::from_iter(&text);
                match self.edit.set_name(&name) {
                    Ok(()) => None,
                    Err(why) => Some(Open::Name { text, cursor, why: Some(why) }),
                }
            }
            (Open::Name { text, cursor, .. }, Action::Left) => {
                Some(Open::Name { text, cursor: cursor.saturating_sub(1), why: None })
            }
            (Open::Name { text, cursor, .. }, Action::Right) => {
                Some(Open::Name { cursor: (cursor + 1).min(text.len()), text, why: None })
            }
            (Open::Name { mut text, cursor, .. }, Action::Up | Action::Down) => {
                let chars = self.edit.rules.name_chars();
                if !chars.is_empty() && cursor < self.edit.rules.name_max() {
                    let by = if a == Action::Up { 1 } else { chars.len() - 1 };
                    let now = text.get(cursor).and_then(|c| chars.iter().position(|x| x == c));
                    let next =
                        now.map_or(if a == Action::Up { 0 } else { chars.len() - 1 }, |k| (k + by) % chars.len());
                    if cursor < text.len() {
                        text[cursor] = chars[next];
                    } else {
                        text.push(chars[next]);
                    }
                }
                Some(Open::Name { text, cursor, why: None })
            }
            (Open::Number { field, value, .. }, Action::Choose) => {
                self.edit.set(field, value);
                self.keep_in_rows();
                None
            }
            (Open::Number { field, value, digit }, Action::Left | Action::Right) => {
                let (_, hi) = self.edit.range(field);
                let top = hi.max(1).ilog10();
                let digit = if a == Action::Left { (digit + 1).min(top) } else { digit.saturating_sub(1) };
                Some(Open::Number { field, value, digit })
            }
            (Open::Number { field, value, digit }, Action::Up | Action::Down) => {
                let (lo, hi) = self.edit.range(field);
                let by = 10i64.pow(digit) * if a == Action::Up { 1 } else { -1 };
                Some(Open::Number { field, value: (value + by).clamp(lo, hi), digit })
            }
            (Open::Pick { what, query, at }, Action::Choose) => {
                let list = self.choices(what, &query);
                match (list.get(at), what) {
                    (Some(e), Pickable::Wear(m, s)) => self.edit.wear(m, s, e.id),
                    (Some(e), Pickable::Add(stock)) => {
                        self.edit.add(stock, e.category, e.id);
                        // The focus on the item added, where the list sorted it.
                        let row = Row::Number(Field::Count(stock, e.category, e.id));
                        if let Some(i) = self.rows().iter().position(|&r| r == row) {
                            self.at = Spot::Row(i);
                        }
                    }
                    (None, _) => {}
                }
                None
            }
            (Open::Pick { what, query, at }, Action::Up | Action::Down | Action::PrevPage | Action::NextPage) => {
                let n = self.choices(what, &query).len();
                let by = match a {
                    Action::Up => -1,
                    Action::Down => 1,
                    Action::PrevPage => -PAGE_ROWS,
                    _ => PAGE_ROWS,
                };
                Some(Open::Pick { what, query, at: at.saturating_add_signed(by).min(n.saturating_sub(1)) })
            }
            (open, _) => Some(open),
        };
        true
    }

    /// Row `i` clicked: as A on it.
    pub fn tap_row(&mut self, i: usize) {
        self.open = None;
        self.at = Spot::Row(i);
        self.choose();
    }

    /// A row's arrow clicked: as Left or Right on it.
    pub fn tap_step(&mut self, i: usize, by: isize) {
        self.open = None;
        self.at = Spot::Row(i);
        self.step(by);
    }

    pub fn tap_tab(&mut self, tab: Tab) {
        self.set_tab(tab);
        self.at = Spot::Tabs;
    }

    /// A line of the open list clicked: it is taken.
    pub fn tap_pick(&mut self, k: usize) {
        if let Some(Open::Pick { at, .. }) = &mut self.open {
            *at = k;
            self.act_open(Action::Choose);
        }
    }

    /// A digit of the open number clicked: the one Up and Down change.
    pub fn tap_digit(&mut self, d: u32) {
        if let Some(Open::Number { digit, .. }) = &mut self.open {
            *digit = d;
        }
    }

    /// A press on the open entry by its buttons (OK, Cancel, minus, plus).
    pub fn press_open(&mut self, a: Action) {
        self.act_open(a);
        self.keep_in_rows();
    }

    /// A key typed while an entry or a list is open: a character into the
    /// name, a digit into the number, a letter into the list's search;
    /// Backspace takes one back. False when nothing took it.
    pub fn type_key(&mut self, key: &str, ch: Option<&str>) -> bool {
        let Some(open) = &mut self.open else { return false };
        let letter = ch.filter(|c| c.chars().count() == 1).and_then(|c| c.chars().next());
        let c = letter.and_then(|c| u8::try_from(c).ok());
        match open {
            Open::Name { text, cursor, why } => {
                *why = None;
                match (key, letter) {
                    ("backspace", _) if *cursor > 0 => {
                        text.remove(*cursor - 1);
                        *cursor -= 1;
                    }
                    ("backspace", _) => {}
                    (_, Some(c)) if !c.is_control() => {
                        if text.len() < self.edit.rules.name_max() {
                            text.insert(*cursor, self.edit.rules.typed(c));
                            *cursor += 1;
                        }
                    }
                    _ => return false,
                }
            }
            Open::Number { field, value, .. } => {
                let (_, hi) = self.edit.range(*field);
                match (key, c) {
                    ("backspace", _) => *value /= 10,
                    (_, Some(d)) if d.is_ascii_digit() => *value = (*value * 10 + i64::from(d - b'0')).min(hi),
                    _ => return false,
                }
            }
            Open::Pick { query, at, .. } => {
                match (key, ch) {
                    ("backspace", _) => {
                        query.pop();
                    }
                    (_, Some(s)) if s.chars().all(|c| !c.is_control()) => query.push_str(s),
                    _ => return false,
                }
                *at = 0;
            }
        }
        true
    }
}

impl SavePage {
    /// The parts built, the chosen kept when it still is, and its slots
    /// read again from the save folder `card`.
    pub fn refresh(&mut self, built: Vec<Volume>, card: &Path) {
        self.parts = built;
        self.part = self.part.filter(|p| self.parts.contains(p)).or(self.parts.first().copied());
        self.slots = self.part.map_or([None; INFO_COUNT], |v| card::slots(card, v));
    }

    /// A part's tables given (read on a thread, or by a test).
    pub fn give_rules(&mut self, v: Volume, rules: Result<Rules, String>) {
        self.rules.insert(v, rules.map(Arc::new));
        if let Stage::Loading { .. } = self.stage {
            self.open_loaded();
        }
    }

    /// The part's tables read on a thread from its built disc `disc`.
    pub fn load(&mut self, v: Volume, disc: PathBuf) {
        if self.rules.contains_key(&v) || self.loading.as_ref().is_some_and(|(l, _)| *l == v) {
            return;
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let got = std::panic::catch_unwind(|| {
                piney_codex::Codex::open(v, &disc).map(|c| Rules::of(&c)).map_err(|e| e.to_string())
            })
            .unwrap_or_else(|_| Err(format!("{}'s tables could not be read", v.name())));
            let _ = tx.send(got);
        });
        self.loading = Some((v, rx));
    }

    /// The tables read in the meantime taken; whether anything changed.
    pub fn poll(&mut self) -> bool {
        let Some((v, rx)) = &self.loading else { return false };
        let v = *v;
        match rx.try_recv() {
            Ok(got) => {
                self.loading = None;
                self.give_rules(v, got);
                true
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.loading = None;
                self.give_rules(v, Err("the tables could not be read".into()));
                true
            }
        }
    }

    /// The slot waiting opened, its part's tables now read.
    fn open_loaded(&mut self) {
        let (Stage::Loading { slot, bytes, beside }, Some(v)) = (&self.stage, self.part) else { return };
        let (slot, bytes, beside) = (*slot, bytes.clone(), *beside);
        self.stage = match self.rules.get(&v) {
            Some(Ok(rules)) => match Edit::new(rules.clone(), slot, &bytes) {
                Ok(edit) => Stage::Editing(Editing::new(edit, beside)),
                Err(e) => self.refused(&e),
            },
            Some(Err(e)) => {
                let e = e.clone();
                self.refused(&e)
            }
            None => return,
        };
    }

    fn refused(&mut self, why: &str) -> Stage {
        self.note = Some(Banner { tone: Tone::Bad, text: format!("The save could not be opened: {why}") });
        Stage::Choose
    }

    fn step_part(&mut self, by: isize, card: &Path) {
        let at = self.part.and_then(|p| self.parts.iter().position(|&x| x == p)).unwrap_or(0);
        if let Some(&p) = self.parts.get(at.saturating_add_signed(by).min(self.parts.len().saturating_sub(1))) {
            self.choose_part(p, card);
        }
    }

    pub fn choose_part(&mut self, v: Volume, card: &Path) {
        self.part = Some(v);
        self.slots = card::slots(card, v);
        self.note = None;
    }

    /// Slot `slot` opened: its file read, the editor opened once the part's
    /// tables are read.
    pub fn open_slot(&mut self, slot: usize, card: &Path) -> Option<Ask> {
        self.chosen = Some(slot);
        let v = self.part?;
        self.slots[slot]?;
        match card::read_save(card, v, slot) {
            Ok(bytes) => {
                self.note = None;
                let beside = card::kept_beside(card, v, slot, &bytes);
                self.stage = Stage::Loading { slot, bytes, beside };
                if self.rules.contains_key(&v) {
                    self.open_loaded();
                    None
                } else {
                    Some(Ask::Load(v))
                }
            }
            Err(e) => {
                self.note = Some(Banner { tone: Tone::Bad, text: e.to_string() });
                None
            }
        }
    }

    /// One press of the pad or a key; `card` the save folder, `free`
    /// whether a save can be written now.
    pub fn act(&mut self, a: Action, card: &Path, free: bool) -> Option<Ask> {
        match std::mem::replace(&mut self.stage, Stage::Choose) {
            Stage::Choose => return self.act_choose(a, card, free),
            Stage::Loading { slot, bytes, beside } => {
                if a != Action::Back {
                    self.stage = Stage::Loading { slot, bytes, beside };
                }
            }
            Stage::Editing(mut ed) => {
                if ed.act_open(a) {
                    self.stage = Stage::Editing(ed);
                    return None;
                }
                self.stage = match a {
                    Action::Up => {
                        ed.move_by(-1);
                        Stage::Editing(ed)
                    }
                    Action::Down => {
                        ed.move_by(1);
                        Stage::Editing(ed)
                    }
                    Action::PrevPage | Action::NextPage => {
                        ed.move_by(if a == Action::PrevPage { -PAGE_ROWS } else { PAGE_ROWS });
                        Stage::Editing(ed)
                    }
                    Action::Left | Action::Right => {
                        ed.step(if a == Action::Left { -1 } else { 1 });
                        Stage::Editing(ed)
                    }
                    Action::Choose if ed.at == Spot::Save => Stage::Review(ed),
                    Action::Choose if ed.at == Spot::Tabs => {
                        ed.move_by(1);
                        Stage::Editing(ed)
                    }
                    Action::Choose => {
                        ed.choose();
                        Stage::Editing(ed)
                    }
                    Action::Back if ed.edit.changed() => Stage::Leaving(ed),
                    Action::Back => self.close(card),
                };
            }
            Stage::Review(ed) => {
                self.stage = match a {
                    Action::Choose if free && ed.edit.changed() => self.write(ed, card),
                    Action::Back => Stage::Editing(ed),
                    _ => Stage::Review(ed),
                };
            }
            Stage::Leaving(ed) => {
                self.stage = match a {
                    Action::Choose => self.close(card),
                    Action::Back => Stage::Editing(ed),
                    _ => Stage::Leaving(ed),
                };
            }
            Stage::Done(mut w) => {
                self.stage = match a {
                    Action::Left | Action::Right if !w.reverted => {
                        w.on_revert = a == Action::Right;
                        Stage::Done(w)
                    }
                    Action::Choose if w.on_revert && !w.reverted && free => {
                        self.revert(&mut w, card);
                        Stage::Done(w)
                    }
                    Action::Choose | Action::Back => self.close(card),
                    _ => Stage::Done(w),
                };
            }
        }
        None
    }

    /// Whether the page takes a press: the page turns go to the window
    /// while the slots are shown.
    pub fn takes(&self, a: Action) -> bool {
        !(matches!(self.stage, Stage::Choose) && matches!(a, Action::PrevPage | Action::NextPage))
    }

    /// A key typed into the open entry, if one is open.
    pub fn type_key(&mut self, key: &str, ch: Option<&str>) -> bool {
        match &mut self.stage {
            Stage::Editing(e) => e.type_key(key, ch),
            _ => false,
        }
    }

    /// Slot `slot` clicked: opened as A opens it.
    pub fn tap_slot(&mut self, slot: usize, card: &Path, free: bool) -> Option<Ask> {
        if !matches!(self.stage, Stage::Choose) {
            return None;
        }
        self.chosen = Some(slot);
        self.act_choose(Action::Choose, card, free)
    }

    /// A part's tab clicked.
    pub fn tap_part(&mut self, v: Volume, card: &Path) {
        if matches!(self.stage, Stage::Choose) {
            self.chosen = None;
            self.choose_part(v, card);
        }
    }

    /// The Save button clicked: the changes listed.
    pub fn tap_save(&mut self, card: &Path, free: bool) {
        if let Stage::Editing(e) = &mut self.stage {
            e.open = None;
            e.at = Spot::Save;
            self.act(Action::Choose, card, free);
        }
    }

    /// After a save, Close or Revert clicked.
    pub fn tap_done(&mut self, revert: bool, card: &Path, free: bool) {
        if let Stage::Done(w) = &mut self.stage {
            w.on_revert = revert;
            self.act(Action::Choose, card, free);
        }
    }

    fn act_choose(&mut self, a: Action, card: &Path, free: bool) -> Option<Ask> {
        match (self.chosen, a) {
            (None, Action::Left | Action::Right) => self.step_part(if a == Action::Left { -1 } else { 1 }, card),
            (None, Action::Down | Action::Choose) => self.chosen = Some(0),
            (None, Action::Back | Action::Up) => return Some(Ask::Leave),
            (Some(0), Action::Up) => self.chosen = None,
            (Some(s), Action::Up) => self.chosen = Some(s - 1),
            (Some(s), Action::Down) => self.chosen = Some((s + 1).min(INFO_COUNT - 1)),
            (Some(s), Action::PrevPage) => self.chosen = Some(s.saturating_sub(PAGE_ROWS as usize)),
            (Some(s), Action::NextPage) => self.chosen = Some((s + PAGE_ROWS as usize).min(INFO_COUNT - 1)),
            (Some(_), Action::Choose) if !free => {
                self.note = Some(Banner {
                    tone: Tone::Bad,
                    text: "A save is opened once the game and the build are done.".into(),
                });
            }
            (Some(s), Action::Choose) => return self.open_slot(s, card),
            (Some(_), Action::Back) => self.chosen = None,
            (Some(_), Action::Left) => return Some(Ask::Leave),
            _ => {}
        }
        None
    }

    /// Back to the slots, read again.
    fn close(&mut self, card: &Path) -> Stage {
        if let Some(v) = self.part {
            self.slots = card::slots(card, v);
        }
        Stage::Choose
    }

    /// The edited save written: refused when the slot changed since it was
    /// opened (the game saved over it), else backed up and written.
    fn write(&mut self, ed: Editing, card: &Path) -> Stage {
        let (v, slot) = (ed.edit.part, ed.edit.slot);
        let now = card::read_save(card, v, slot);
        if now.as_deref().ok() != Some(ed.edit.original_bytes().as_slice()) {
            self.note = Some(Banner {
                tone: Tone::Bad,
                text: format!("{} slot {} changed since it was opened; nothing was written.", v.name(), slot + 1),
            });
            return Stage::Review(ed);
        }
        match card::rewrite_slot(card, v, slot, &ed.edit.bytes()) {
            Ok(done) => {
                self.note = None;
                let kept = done.backup.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let text = format!(
                    "Saved {} in {} slot {}. The save as it was is kept in {kept} beside your save folder.",
                    card::named(&done.record),
                    v.name(),
                    slot + 1
                );
                self.slots = card::slots(card, v);
                Stage::Done(Written {
                    part: v,
                    slot,
                    backup: done.backup,
                    line: Banner { tone: Tone::Good, text },
                    reverted: false,
                    on_revert: false,
                })
            }
            Err(e) => {
                self.note = Some(Banner { tone: Tone::Bad, text: format!("Nothing was written: {e}") });
                Stage::Review(ed)
            }
        }
    }

    /// The written slot put back from its backup.
    fn revert(&mut self, w: &mut Written, card: &Path) {
        w.line = match card::restore_slot(card, w.part, w.slot, &w.backup) {
            Ok(rec) => {
                w.reverted = true;
                w.on_revert = false;
                let text = format!("{} slot {} is back as it was: {}.", w.part.name(), w.slot + 1, card::named(&rec));
                Banner { tone: Tone::Note, text }
            }
            Err(e) => Banner { tone: Tone::Bad, text: format!("It could not be put back: {e}") },
        };
        self.slots = card::slots(card, w.part);
    }

    /// The editing state, in any stage that has one.
    pub fn editing(&self) -> Option<&Editing> {
        match &self.stage {
            Stage::Editing(e) | Stage::Review(e) | Stage::Leaving(e) => Some(e),
            _ => None,
        }
    }

    pub fn editing_mut(&mut self) -> Option<&mut Editing> {
        match &mut self.stage {
            Stage::Editing(e) | Stage::Review(e) | Stage::Leaving(e) => Some(e),
            _ => None,
        }
    }
}

/// What a row reads: its label, a quieter line under it, and the value.
fn row_text(e: &Editing, row: Row) -> (String, Option<String>, String) {
    let ed = &e.edit;
    let r = &ed.rules;
    let thousands = |v: i64| {
        let s = v.to_string();
        let mut out = String::new();
        for (i, c) in s.chars().enumerate() {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
        }
        out
    };
    match row {
        Row::Member => {
            let m = e.member_id();
            let p = ed.member(m);
            (r.member_name(m), Some(format!("Level {}", p.base.level)), String::new())
        }
        Row::Name => (ed.name(), Some(format!("The player's name, up to {} characters", r.name_max())), String::new()),
        Row::Number(f) => {
            let v = ed.value(f);
            let (label, under) = match f {
                Field::PlayTime => ("Play time".to_string(), None),
                Field::Gold(_) => ("Gold".into(), None),
                Field::Level(_) => ("Level".into(), Some("HP, SP and stats follow from the growth table".into())),
                Field::Exp(_) => ("Experience".into(), Some("1000 makes the next level".into())),
                Field::MaxHp(_) => ("Max HP".into(), None),
                Field::MaxSp(_) => ("Max SP".into(), None),
                Field::Stat(_, s) => (STATS[s].to_string(), None),
                Field::Friendship(_) => ("Friendship".into(), None),
                Field::Count(_, cat, id) => (r.item_name(cat, id), None),
                Field::KeyItem(id) => (r.key_item_name(id), None),
                Field::DrainCount => ("Data Drains done".into(), Some("The bracelet's evolution follows it".into())),
            };
            let shown = if f == Field::PlayTime { time_text((v * 60) as i32) } else { thousands(v) };
            (label, under, shown)
        }
        Row::Toggle(t) => {
            let (label, under) = match t {
                Toggle::Bracelet => ("Kite's bracelet".to_string(), Some("Data Drain and Gate Hacking".to_string())),
                Toggle::Cleared => (format!("{} cleared", ed.part.name()), Some("The game's end reached".into())),
                Toggle::Member(i) => (r.member_name(i), Some("Member address".into())),
                Toggle::Town(t) => {
                    let name = r.towns.iter().find(|x| x.0 == t).map(|x| x.1.clone()).unwrap_or_default();
                    (name, Some("Other Servers".into()))
                }
                Toggle::Word(w) => {
                    let name = r.words.iter().find(|x| x.0 == w).map(|x| x.1.clone()).unwrap_or_default();
                    (name, Some("Keyword".into()))
                }
            };
            (label, under, if ed.toggle_on(t) { "On" } else { "Off" }.into())
        }
        Row::Wear(m, s) => {
            let p = ed.member(m);
            let cat =
                if s == 4 { piney_fieldui::menus::equip::job_weapon(i32::from(p.job)).0 as i8 } else { 6 + s as i8 };
            (slot_name(s).to_string(), None, r.item_name(cat, ed.worn(m, s)))
        }
        Row::Add(stock) => {
            let (used, of) = match stock {
                Stock::Bag(_) => (ed.stock(stock).len(), piney_data::save::BAG_SLOTS),
                Stock::Storage => (ed.stock(stock).len(), piney_data::save::STORAGE_SLOTS),
            };
            let mut under = if ed.has_room(stock) { format!("{used} of {of} places used") } else { "Full".into() };
            if stock == Stock::Storage && e.beside > 0 {
                under += &format!("; {} more kept beside the save, for the game to take out", e.beside);
            }
            ("Add an item".into(), Some(under), String::new())
        }
    }
}

/// A switch: a track with a knob, filled when on.
fn knob(on: bool) -> AnyElement {
    div()
        .w(px(44.))
        .h(px(24.))
        .flex_none()
        .flex()
        .items_center()
        .px(px(3.))
        .rounded_full()
        .border_1()
        .when(on, |d| d.justify_end().bg(theme::accent()).border_color(theme::accent()))
        .when(!on, |d| d.justify_start().bg(theme::faint()).border_color(theme::line_strong()))
        .child(div().size(px(16.)).rounded_full().bg(if on { theme::ink_light() } else { theme::muted_light() }))
        .into_any_element()
}

/// A page block: a line on its own, as the page's notes read.
fn quiet(text: impl Into<SharedString>) -> AnyElement {
    div().text_size(px(14.)).text_color(theme::muted_light()).child(text.into()).into_any_element()
}

impl Launcher {
    /// Why a save cannot be opened or written now, if it cannot.
    pub(super) fn save_blocked(&self) -> Option<&'static str> {
        super::import::blocked(true, self.game.is_some(), self.job.is_some())
    }

    /// The page entered: the parts built and the chosen part's slots read.
    pub(super) fn open_saves(&mut self) {
        let built = Volume::PLAYED.into_iter().filter(|&v| self.library.is_built(v)).collect();
        let card = self.card();
        self.save_page.refresh(built, &card);
    }

    pub(super) fn save_blocks(&self) -> Vec<Block> {
        let p = &self.save_page;
        let mut b = vec![Block::SaveTop];
        if p.parts.is_empty() {
            return b;
        }
        match p.editing() {
            Some(e) => {
                b.extend((0..e.rows().len()).map(|i| Block::SaveRow(i as u16)));
                b.push(Block::SaveFoot);
            }
            None => b.extend((0..INFO_COUNT).map(|i| Block::SaveRow(i as u16))),
        }
        b
    }

    /// The pad's focus is on the page and drawn.
    fn save_lit(&self) -> bool {
        self.show_focus
            && self.focus == Focus::On(Target::SaveEditor)
            && self.finder.is_none()
            && self.importer.is_none()
    }

    /// A press of the pad or a key on the page.
    pub(super) fn act_in_saves(&mut self, a: Action) {
        let (card, free) = (self.card(), self.save_blocked().is_none());
        let ask = self.save_page.act(a, &card, free);
        self.save_ask(ask);
    }

    fn save_ask(&mut self, ask: Option<Ask>) {
        match ask {
            Some(Ask::Leave) => self.focus = Focus::Pages,
            Some(Ask::Load(v)) => {
                let disc = self.places.build(v.region()).join(piney_data::pack::disc_name(v));
                self.note(&format!("save editor: reading {}'s tables", v.name()));
                self.save_page.load(v, disc);
            }
            None => {}
        }
        self.save_scroll();
    }

    /// The block holding the focus scrolled into sight, and the open
    /// list's line.
    fn save_scroll(&mut self) {
        let p = &self.save_page;
        let want = match p.editing() {
            Some(e) => match e.at {
                Spot::Tabs => None,
                Spot::Row(i) => Some(Block::SaveRow(i as u16)),
                Spot::Save => Some(Block::SaveFoot),
            },
            // The first slots are in sight with the page's top.
            None => p.chosen.filter(|&s| s >= 6).map(|s| Block::SaveRow(s as u16)),
        };
        let item = want.and_then(|b| self.blocks().iter().position(|&x| x == b)).map_or(0, |i| i + 1);
        self.scroll.scroll_to_item(item);
        if let Some(Open::Pick { at, .. }) = p.editing().and_then(|e| e.open.as_ref()) {
            self.list_scroll.scroll_to_item(*at);
        }
    }

    /// Something of the page's model done by a click, then drawn.
    fn save_tap(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut SavePage, &Path, bool) -> Option<Ask>) {
        self.show_focus = false;
        self.pad_input = false;
        self.focus = Focus::On(Target::SaveEditor);
        let (card, free) = (self.card(), self.save_blocked().is_none());
        let ask = f(&mut self.save_page, &card, free);
        self.save_ask(ask);
        cx.notify();
    }

    pub(super) fn save_block_view(&self, b: Block, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.save_page;
        match (b, p.editing()) {
            (Block::SaveTop, Some(e)) => self.edit_top(e, cx),
            (Block::SaveTop, None) => self.slots_top(cx),
            (Block::SaveRow(i), Some(e)) => self.edit_row(e, i as usize, cx),
            (Block::SaveRow(i), None) => self.slot_row(i as usize, cx),
            (Block::SaveFoot, Some(e)) => self.edit_foot(e, cx),
            _ => div().into_any_element(),
        }
    }

    /// The parts as tabs, what the page does, and why it cannot now.
    fn slots_top(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.save_page;
        if p.parts.is_empty() {
            return quiet("Build the game from your discs first: the editor opens the saves of a built part.");
        }
        let lit = self.save_lit() && p.chosen.is_none() && matches!(p.stage, Stage::Choose);
        let tabs = p
            .parts
            .iter()
            .map(|&v| widgets::Segment {
                id: SharedString::from(format!("saves-part-{}", v.id())),
                label: v.name().into(),
                chosen: p.part == Some(v),
                lit: lit && p.part == Some(v),
                on: Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.save_tap(cx, |page, card, _| {
                        page.tap_part(v, card);
                        None
                    });
                }))),
            })
            .collect();
        let loading = matches!(p.stage, Stage::Loading { .. })
            .then(|| quiet(format!("Reading {}'s tables...", p.part.map(Volume::name).unwrap_or_default())));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(widgets::tabs(tabs))
            .child(quiet("Pick a slot to open its save. Nothing is written until you save and confirm."))
            .children(loading)
            .children(self.save_blocked().map(|b| div().text_size(px(14.)).text_color(theme::warn()).child(b)))
            .children(p.note.as_ref().map(banner_line))
            .into_any_element()
    }

    /// A slot of the chosen part: its save's name, level and play time.
    fn slot_row(&self, slot: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = &self.save_page;
        let lit = self.save_lit() && p.chosen == Some(slot) && matches!(p.stage, Stage::Choose);
        let line: AnyElement = match p.slots[slot] {
            Some(info) => super::import::save_text(&info),
            None => {
                div().text_size(px(14.)).text_color(theme::muted_light()).opacity(0.6).child("Empty").into_any_element()
            }
        };
        let used = p.slots[slot].is_some();
        let on: Option<widgets::OnClick> = used.then(|| {
            Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.save_tap(cx, |page, card, free| page.tap_slot(slot, card, free));
            })) as widgets::OnClick
        });
        widgets::row(format!("saves-slot-{slot}"), line, None, format!("Slot {}", slot + 1), lit, on)
            .when(!used, |d| d.opacity(0.7))
            .into_any_element()
    }

    /// The save's part, slot and name over the sections' tabs.
    fn edit_top(&self, e: &Editing, cx: &mut Context<Self>) -> AnyElement {
        let v = e.edit.part;
        let lit = self.save_lit() && e.at == Spot::Tabs && e.open.is_none();
        let tabs = Tab::ALL
            .iter()
            .map(|&t| widgets::Segment {
                id: SharedString::from(format!("saves-tab-{t:?}")),
                label: t.title().into(),
                chosen: e.tab == t,
                lit: lit && e.tab == t,
                on: Some(Box::new(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.save_tap(cx, |page, _, _| {
                        if let Some(e) = page.editing_mut() {
                            e.tap_tab(t);
                        }
                        None
                    });
                }))),
            })
            .collect();
        let heading = div()
            .flex()
            .items_baseline()
            .gap_3()
            .child(
                div()
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme::volume(v))
                    .child(format!("VOL. {}", v.number())),
            )
            .child(div().text_size(px(20.)).font_weight(FontWeight::SEMIBOLD).child(v.name()))
            .child(div().text_size(px(14.)).text_color(theme::muted_light()).child(format!("Slot {}", e.edit.slot + 1)))
            .child(div().text_size(px(14.)).child(e.edit.name()));
        div().flex().flex_col().gap_3().child(heading).child(widgets::tabs(tabs)).into_any_element()
    }

    /// A row of the section: its label, the value, arrows where Left and
    /// Right step it, a switch for a yes or no.
    fn edit_row(&self, e: &Editing, i: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(&row) = e.rows().get(i) else { return div().into_any_element() };
        let lit = self.save_lit() && e.at == Spot::Row(i) && e.open.is_none();
        let (label, under, value) = row_text(e, row);
        let arrow = |glyph: &'static str, by: isize| {
            div()
                .id(SharedString::from(format!("saves-step-{i}-{by}")))
                .px_2()
                .rounded_sm()
                .cursor_pointer()
                .text_color(theme::muted_light())
                .hover(|s| s.bg(theme::faint()).text_color(theme::ink_light()))
                .child(glyph)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    this.save_tap(cx, |page, _, _| {
                        if let Some(e) = page.editing_mut() {
                            e.tap_step(i, by);
                        }
                        None
                    });
                }))
        };
        let stepper = |shown: String| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_size(px(15.))
                .child(arrow("‹", -1))
                .child(div().min_w(px(96.)).text_center().child(shown))
                .child(arrow("›", 1))
                .into_any_element()
        };
        let control: AnyElement = match row {
            Row::Member => stepper(label.clone()),
            Row::Number(_) => stepper(value),
            Row::Toggle(t) => div()
                .flex()
                .items_center()
                .gap_3()
                .child(div().w(px(28.)).text_size(px(14.)).text_color(theme::muted_light()).child(value))
                .child(knob(e.edit.toggle_on(t)))
                .into_any_element(),
            Row::Wear(..) => div().text_size(px(15.)).child(value).into_any_element(),
            Row::Name | Row::Add(_) => div().into_any_element(),
        };
        let line = match row {
            Row::Member => "Member".to_string(),
            _ => label,
        };
        super::panel()
            .id(SharedString::from(format!("saves-row-{i}")))
            .flex()
            .items_center()
            .justify_between()
            .gap_6()
            .px_4()
            .py_2()
            .border_2()
            .border_color(if lit { theme::focus() } else { theme::clear() })
            .cursor_pointer()
            .hover(|h| h.bg(theme::hover()))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(div().text_size(px(15.)).child(line))
                    .children(under.map(|u| div().text_size(px(13.)).text_color(theme::muted_light()).child(u))),
            )
            .child(div().flex_none().child(control))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.save_tap(cx, |page, _, _| {
                    if let Some(e) = page.editing_mut() {
                        e.tap_row(i);
                    }
                    None
                });
            }))
            .into_any_element()
    }

    /// Under the rows: what changed so far, Back and Save.
    fn edit_foot(&self, e: &Editing, cx: &mut Context<Self>) -> AnyElement {
        let n = e.edit.changes().len();
        let said = match n {
            0 => "Nothing changed yet.".to_string(),
            1 => "1 change, not written yet.".to_string(),
            n => format!("{n} changes, not written yet."),
        };
        let lit = self.save_lit() && e.at == Spot::Save && e.open.is_none();
        let back = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.save_tap(cx, |page, card, free| page.act(Action::Back, card, free));
        });
        let save = cx.listener(|this, _: &ClickEvent, _, cx| {
            this.save_tap(cx, |page, card, free| {
                page.tap_save(card, free);
                None
            });
        });
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_3()
            .pt_2()
            .child(quiet(said))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(styled_button("saves-back", "Back", Look::Secondary, true, false, back))
                    .child(button("saves-save", "Save...", true, lit, save)),
            )
            .into_any_element()
    }

    /// The open entry, the changes asked about, the question on leaving,
    /// or the save's result, over the window.
    pub(super) fn save_overlay(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.page != Page::Saves {
            return None;
        }
        let p = &self.save_page;
        let press = |a: Action| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.save_tap(cx, |page, card, free| page.act(a, card, free));
            })
        };
        let (title, body, hints, buttons): (String, AnyElement, &str, Vec<AnyElement>) = match &p.stage {
            Stage::Editing(e) => {
                let open = e.open.as_ref()?;
                return Some(self.entry_overlay(e, open, cx));
            }
            Stage::Review(e) => {
                let changes = e.edit.changes();
                let blocked = self.save_blocked();
                let list = div()
                    .id("saves-changes")
                    .flex()
                    .flex_col()
                    .gap_1()
                    .max_h(px(360.))
                    .overflow_y_scroll()
                    .text_size(px(14.))
                    .children(changes.iter().map(|c| div().child(c.clone())));
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(list)
                    .child(quiet(format!(
                        "The slot file and the save folder's index are copied to a backup folder beside {} first; Revert puts them back.",
                        shown_path(&self.card())
                    )))
                    .children(blocked.map(|b| div().text_size(px(14.)).text_color(theme::warn()).child(b)))
                    .children(p.note.as_ref().map(banner_line));
                let ok = blocked.is_none() && !changes.is_empty();
                let buttons = vec![
                    styled_button("saves-review-back", "Back", Look::Secondary, true, false, press(Action::Back))
                        .into_any_element(),
                    button("saves-review-go", "Save", ok, self.show_focus, press(Action::Choose)).into_any_element(),
                ];
                let title = match changes.len() {
                    0 => "Nothing changed".to_string(),
                    1 => "Save 1 change?".to_string(),
                    n => format!("Save {n} changes?"),
                };
                (title, body.into_any_element(), "A  save     B  back", buttons)
            }
            Stage::Leaving(e) => {
                let n = e.edit.changes().len();
                let buttons = vec![
                    styled_button(
                        "saves-leave-back",
                        "Keep editing",
                        Look::Secondary,
                        true,
                        false,
                        press(Action::Back),
                    )
                    .into_any_element(),
                    button("saves-leave-go", "Leave", true, self.show_focus, press(Action::Choose)).into_any_element(),
                ];
                let text =
                    if n == 1 { "1 change is not saved.".to_string() } else { format!("{n} changes are not saved.") };
                ("Leave without saving?".into(), quiet(text), "A  leave     B  keep editing", buttons)
            }
            Stage::Done(w) => {
                let free = self.save_blocked().is_none();
                let tap = |revert: bool| {
                    cx.listener(move |this, _: &ClickEvent, _, cx| {
                        this.save_tap(cx, |page, card, free| {
                            page.tap_done(revert, card, free);
                            None
                        });
                    })
                };
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(banner_line(&w.line))
                    .child(quiet(format!("Backup: {}", shown_path(&w.backup))))
                    .into_any_element();
                let mut buttons = vec![];
                if !w.reverted {
                    buttons.push(
                        styled_button(
                            "saves-revert",
                            "Revert",
                            Look::Secondary,
                            free,
                            self.show_focus && w.on_revert,
                            tap(true),
                        )
                        .into_any_element(),
                    );
                }
                buttons.push(
                    button("saves-close", "Close", true, self.show_focus && !w.on_revert, tap(false))
                        .into_any_element(),
                );
                let hints = if w.reverted { "A  close" } else { "Left / Right  choose     A  press     B  close" };
                let title = if w.reverted { "Put back" } else { "Saved" };
                (title.into(), body, hints, buttons)
            }
            _ => return None,
        };
        Some(sheet(title, body, hints, buttons))
    }

    /// The name, a number, or a list being picked from, over the window.
    fn entry_overlay(&self, e: &Editing, open: &Open, cx: &mut Context<Self>) -> AnyElement {
        let press = |a: Action| {
            cx.listener(move |this, _: &ClickEvent, _, cx| {
                this.save_tap(cx, |page, _, _| {
                    if let Some(e) = page.editing_mut() {
                        e.press_open(a);
                    }
                    None
                });
            })
        };
        let cancel = styled_button("saves-cancel", "Cancel", Look::Secondary, true, false, press(Action::Back))
            .into_any_element();
        let ok = |label: &str| {
            button("saves-ok", label.to_string(), true, self.show_focus, press(Action::Choose)).into_any_element()
        };
        match open {
            Open::Name { text, cursor, why } => {
                let (before, after) = text.split_at((*cursor).min(text.len()));
                let at = after.first().map_or_else(|| " ".into(), char::to_string);
                let field = div()
                    .flex()
                    .items_center()
                    .px_3()
                    .py_2()
                    .rounded_md()
                    .border_1()
                    .border_color(theme::line_strong())
                    .bg(theme::faint())
                    .text_size(px(20.))
                    .child(String::from_iter(before))
                    .child(div().bg(theme::accent()).child(at))
                    .child(String::from_iter(after.iter().skip(1)));
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(field)
                    .child(quiet("Type it, or Up and Down change the letter at the cursor and Left and Right move it."))
                    .children(why.as_ref().map(|w| div().text_size(px(14.)).text_color(theme::warn()).child(w.clone())))
                    .into_any_element();
                sheet("Name".into(), body, "A  done     B  cancel", vec![cancel, ok("Done")])
            }
            Open::Number { field, value, digit } => {
                let (lo, hi) = e.edit.range(*field);
                let width = hi.max(1).ilog10() + 1;
                let text = format!("{value:0w$}", w = width as usize);
                let digits = text.chars().enumerate().map(|(k, c)| {
                    let d = width - 1 - k as u32;
                    let on = d == *digit;
                    div()
                        .id(SharedString::from(format!("saves-digit-{d}")))
                        .px_1()
                        .rounded_sm()
                        .cursor_pointer()
                        .border_b_2()
                        .border_color(if on { theme::accent() } else { theme::clear() })
                        .when(!on, |x| x.text_color(theme::muted_light()))
                        .child(c.to_string())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.save_tap(cx, |page, _, _| {
                                if let Some(e) = page.editing_mut() {
                                    e.tap_digit(d);
                                }
                                None
                            });
                        }))
                });
                let (label, ..) = row_text(e, Row::Number(*field));
                let time = (*field == Field::PlayTime)
                    .then(|| quiet(format!("{} as hours, minutes, seconds", time_text((*value * 60) as i32))));
                let unit = if *field == Field::PlayTime { " seconds" } else { "" };
                let body = div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(styled_button("saves-minus", "-", Look::Secondary, true, false, press(Action::Down)))
                            .child(div().flex().text_size(px(26.)).font_family("monospace").children(digits))
                            .child(styled_button("saves-plus", "+", Look::Secondary, true, false, press(Action::Up))),
                    )
                    .children(time)
                    .child(quiet(format!("From {lo} to {hi}{unit}, as the game keeps it. Type the digits, or Up and Down change the one marked.")))
                    .into_any_element();
                sheet(
                    label,
                    body,
                    "Left / Right  digit     Up / Down  change     A  set     B  cancel",
                    vec![cancel, ok("Set")],
                )
            }
            Open::Pick { what, query, at } => {
                let list = e.choices(*what, query);
                let lines = list.iter().enumerate().map(|(k, entry)| {
                    let on = k == *at;
                    div()
                        .id(SharedString::from(format!("saves-pick-{k}")))
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .border_2()
                        .border_color(if on { theme::focus() } else { theme::clear() })
                        .when(on, |d| d.bg(theme::hover()))
                        .hover(|s| s.bg(theme::hover()))
                        .text_size(px(15.))
                        .child(entry.name.clone())
                        .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                            this.save_tap(cx, |page, _, _| {
                                if let Some(e) = page.editing_mut() {
                                    e.tap_pick(k);
                                }
                                None
                            });
                        }))
                });
                let title = match what {
                    Pickable::Wear(m, s) => {
                        format!("{}'s {}", e.edit.rules.member_name(*m), slot_name(*s).to_lowercase())
                    }
                    Pickable::Add(Stock::Bag(m)) => format!("Into {}'s bag", e.edit.rules.member_name(*m)),
                    Pickable::Add(Stock::Storage) => "Into the storage".into(),
                };
                let search = if query.is_empty() { "Type to search".to_string() } else { format!("Search: {query}") };
                let body = div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap_2()
                    .child(quiet(search))
                    .child(
                        div()
                            .id("saves-pick-list")
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .overflow_y_scroll()
                            .track_scroll(&self.list_scroll)
                            .children(lines),
                    )
                    .children(list.is_empty().then(|| quiet("Nothing to pick.")))
                    .into_any_element();
                sheet(title, body, "Up / Down  move     A  take     B  cancel", vec![cancel, ok("Take")])
            }
        }
    }
}

/// A sheet over the window, as the import chooser is: its title, its
/// body, the pad's hints and its buttons.
fn sheet(title: String, body: AnyElement, hints: &str, buttons: Vec<AnyElement>) -> AnyElement {
    div()
        .absolute()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(theme::scrim())
        .child(
            panel()
                .w(relative(0.7))
                .max_w(px(760.))
                .max_h(relative(0.8))
                .flex()
                .flex_col()
                .gap_3()
                .p_5()
                .child(div().text_size(px(22.)).font_weight(FontWeight::SEMIBOLD).child(title))
                .child(body)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(div().text_size(px(12.)).text_color(theme::muted_light()).child(hints.to_string()))
                        .child(div().flex().gap_2().children(buttons)),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use piney_desktop::card::savesys::{INDEX_SIZE, check_right_info};
    use piney_desktop::card::{own_dir_name, slot_record};

    use super::*;
    use crate::save_edit::testing::{fresh, put, rules, scratch};

    /// The page over a save folder holding a fresh save in Infection's
    /// slot 2, the part's tables given; None without them (CI).
    fn page(name: &str) -> Option<(SavePage, PathBuf, Vec<u8>)> {
        let r = rules(Volume::Inf)?;
        let card = scratch(name);
        let start = fresh(&r);
        put(&card, Volume::Inf, 1, &start);
        let mut p = SavePage::default();
        p.give_rules(Volume::Inf, Ok(Arc::try_unwrap(r).ok()?));
        p.refresh(vec![Volume::Inf], &card);
        Some((p, card, start))
    }

    fn press(p: &mut SavePage, card: &Path, presses: &[Action]) {
        for &a in presses {
            assert_eq!(p.act(a, card, true), None, "{a:?}");
        }
    }

    fn slot_file(card: &Path) -> Vec<u8> {
        std::fs::read(card.join(own_dir_name(Volume::Inf)).join("dhdata02")).unwrap()
    }

    /// The whole of an edit by the pad: slot 2 opened, the name given one
    /// more letter of the grid, the play time stepped a minute, the gold
    /// raised by its digit entry, a member's level by Right on the Party
    /// tab; the changes said before writing, then written with the index
    /// record the game's own, put back by Revert, and closed.
    #[test]
    fn a_save_edited_by_the_pad() {
        let Some((mut p, card, start)) = page("saves-pad") else { return };
        use Action::*;
        assert_eq!(p.act(Back, &card, true), Some(Ask::Leave), "B on the parts leaves the page");
        press(&mut p, &card, &[Down, Down, Choose]);
        let e = p.editing().expect("slot 2 opened");
        assert_eq!((e.edit.slot, e.tab, e.at), (1, Tab::Player, Spot::Tabs));
        let first = e.edit.rules.name_chars()[0];
        // The name: A opens it, Up gives the next place the grid's first letter.
        press(&mut p, &card, &[Down, Choose, Up, Choose]);
        assert_eq!(p.editing().unwrap().edit.name(), format!("Kite{first}"));
        press(&mut p, &card, &[Down, Right]);
        assert_eq!(p.editing().unwrap().edit.value(Field::PlayTime), 60);
        // The gold: A opens the digits, Left twice to the hundreds, Up twice.
        press(&mut p, &card, &[Down, Choose, Left, Left, Up, Up, Choose]);
        assert_eq!(p.editing().unwrap().edit.value(Field::Gold(0)), 200);
        // The Party tab: Kite's level up three.
        press(&mut p, &card, &[Up, Up, Up, Up, Right, Down, Down, Right, Right, Right]);
        let e = p.editing().unwrap();
        assert_eq!((e.tab, e.row()), (Tab::Party, Some(Row::Number(Field::Level(0)))));
        assert_eq!(e.edit.value(Field::Level(0)), 4);
        assert!(e.edit.changes().len() >= 4, "{:?}", e.edit.changes());
        // Down to Save, A shows the changes, nothing written yet.
        press(&mut p, &card, &[NextPage, NextPage, NextPage, NextPage, NextPage, Choose]);
        assert!(matches!(p.stage, Stage::Review(_)));
        assert_eq!(slot_file(&card), start);
        // A while a game runs writes nothing.
        p.act(Choose, &card, false);
        assert!(matches!(p.stage, Stage::Review(_)));
        press(&mut p, &card, &[Choose]);
        let Stage::Done(w) = &p.stage else { panic!("written") };
        assert!(!w.on_revert && !w.reverted);
        let written = slot_file(&card);
        assert_ne!(written, start);
        let dir = own_dir_name(Volume::Inf);
        let index: [u8; INDEX_SIZE] = std::fs::read(card.join(dir).join(dir)).unwrap().try_into().unwrap();
        assert_eq!(index[28..56], slot_record(&written).unwrap());
        assert!(check_right_info(&index));
        assert_eq!(p.slots[1].unwrap().level, 4);
        // Right to Revert, A puts it back; A then closes.
        press(&mut p, &card, &[Right, Choose]);
        let Stage::Done(w) = &p.stage else { panic!("still done") };
        assert!(w.reverted);
        assert_eq!(slot_file(&card), start);
        assert_eq!(p.slots[1].unwrap().level, 1);
        press(&mut p, &card, &[Choose]);
        assert!(matches!(p.stage, Stage::Choose));
        let _ = std::fs::remove_dir_all(&card);
    }

    /// The lists and the flags by the pad: an item added to Kite's bag from
    /// the list, its count stepped, a keyword turned on; B with changes
    /// asks first, and leaving writes nothing. An empty slot does not open.
    #[test]
    fn lists_and_flags_by_the_pad_and_leaving_unsaved() {
        let Some((mut p, card, start)) = page("saves-lists") else { return };
        use Action::*;
        press(&mut p, &card, &[Down, Choose]);
        assert!(matches!(p.stage, Stage::Choose), "slot 1 is empty");
        press(&mut p, &card, &[Down, Choose]);
        assert!(p.editing().is_some());
        // Bag: the tab two along; Down past the member row to Add an item.
        press(&mut p, &card, &[Right, Right, Down, Down]);
        let e = p.editing().unwrap();
        assert_eq!(e.row(), Some(Row::Add(Stock::Bag(0))));
        let offered = e.choices(Pickable::Add(Stock::Bag(0)), "");
        press(&mut p, &card, &[Choose, Down, Choose]);
        let e = p.editing().unwrap();
        let got = offered[1].clone();
        let count = Field::Count(Stock::Bag(0), got.category, got.id);
        assert_eq!(e.edit.value(count), 1);
        assert_eq!(e.rows()[1], Row::Number(count), "the item is listed");
        assert_eq!(e.row(), Some(Row::Number(count)), "the focus on it");
        press(&mut p, &card, &[Right, Right]);
        assert_eq!(p.editing().unwrap().edit.value(count), 3);
        // Typed search narrows the list.
        press(&mut p, &card, &[Down, Choose]);
        assert!(p.type_key("x", Some(&got.name[..1])));
        let e = p.editing().unwrap();
        let Some(Open::Pick { query, .. }) = &e.open else { panic!("the list is open") };
        assert!(
            e.choices(Pickable::Add(Stock::Bag(0)), query)
                .iter()
                .all(|c| c.name.to_lowercase().contains(&query.to_lowercase()))
        );
        press(&mut p, &card, &[Back]);
        // Flags: the last tab; the first keyword on.
        press(&mut p, &card, &[Up, Up, Up, Right, Right, Right]);
        let e = p.editing().unwrap();
        assert_eq!(e.tab, Tab::Flags);
        let k = e.rows().iter().position(|r| matches!(r, Row::Toggle(Toggle::Word(_)))).unwrap();
        let Row::Toggle(word) = e.rows()[k] else { unreachable!() };
        let was = e.edit.toggle_on(word);
        let mut downs = vec![Down; k + 1];
        downs.push(Choose);
        press(&mut p, &card, &downs);
        assert_eq!(p.editing().unwrap().edit.toggle_on(word), !was);
        // B asks; B again keeps editing; B and A leave without writing.
        press(&mut p, &card, &[Back]);
        assert!(matches!(p.stage, Stage::Leaving(_)));
        press(&mut p, &card, &[Back]);
        assert!(matches!(p.stage, Stage::Editing(_)));
        press(&mut p, &card, &[Back, Choose]);
        assert!(matches!(p.stage, Stage::Choose));
        assert_eq!(slot_file(&card), start);
        let _ = std::fs::remove_dir_all(&card);
    }

    /// A save the game wrote over while it was open is not written over.
    #[test]
    fn a_slot_changed_meanwhile_is_not_written() {
        let Some((mut p, card, start)) = page("saves-stale") else { return };
        use Action::*;
        press(&mut p, &card, &[Down, Down, Choose, Down, Down, Right]);
        let mut other = start;
        other[0x10] ^= 1;
        put(&card, Volume::Inf, 1, &other);
        press(&mut p, &card, &[NextPage, Choose, Choose]);
        assert!(matches!(p.stage, Stage::Review(_)));
        assert!(p.note.as_ref().is_some_and(|n| n.text.contains("changed since")));
        assert_eq!(slot_file(&card), other);
        let _ = std::fs::remove_dir_all(&card);
    }
}
