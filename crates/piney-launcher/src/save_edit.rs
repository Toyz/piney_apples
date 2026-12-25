//! The save editor's model: one slot's save as the game lays it out
//! ([`SaveData`]), changed only through the game's own rules (a level by
//! `ccSetLevelParam`, a piece of equipment by `ccChangeEquipment` with its
//! skills, an item by `AddItem` and `DelItem`), each value held to the range
//! the game keeps it in, and what changed said before anything is written.
//! Names come from the part's own tables through the codex, as the
//! Database page shows them. docs/port/launcher.md has the fields.

use std::sync::Arc;

use piney_battle::chara::set_level_param;
use piney_battle::param::SpcParam;
use piney_battle::rules::item::{self, CategoryOrder};
use piney_codex::Codex;
use piney_codex::items::{Category, Kind};
use piney_data::save::{self, Held, KEY_ITEMS, SaveData, Stock, by_id};
use piney_data::tables::sjis;
use piney_data::volume::{Region, Volume};
use piney_data::world::Town;
use piney_desktop::card::savesys::PLAY_TIME_LIMIT;
use piney_desktop::event::name_entry::Letters;
use piney_fieldui::menus::equip::{EquipRaw, add_skill, change_equipment, del_skill, job_weapon};

/// The most of one item a list or the key items hold (`AddItem`).
pub const MAX_COUNT: i64 = 99;
/// A member's gold (the event op `gold_add`, the shops): 0 to 9,999,999.
pub const MAX_GOLD: i64 = 9_999_999;
/// `ccAddParamElement`'s bounds on a character's own stats, and
/// `CheckLevelUp`'s on maxHP and maxSP.
pub const MAX_STAT: i64 = 999;
pub const MAX_HP: i64 = 9999;
pub const MAX_SP: i64 = 999;
pub const MAX_LEVEL: i64 = 99;
/// A level's experience: 1000 makes the next.
pub const MAX_EXP: i64 = 999;
/// The drain count stops at 10000 (`DataDrainMenu` step 20).
pub const MAX_DRAINS: i64 = 10000;
/// Data Drain, the skill the bracelet gives (the event op `data_drain`).
const DATA_DRAIN: i16 = 2;
/// The equipment slots the menus change: head, body, arms, legs, weapon.
pub const EQUIP_SLOTS: usize = 5;

/// The stats of `ccCharParamElement`, in its order.
pub const STATS: [&str; 16] = [
    "Physical attack",
    "Physical defence",
    "Physical accuracy",
    "Physical evasion",
    "Magic attack",
    "Magic defence",
    "Magic accuracy",
    "Magic evasion",
    "Earth",
    "Water",
    "Fire",
    "Wood",
    "Thunder",
    "Darkness",
    "Spirit resistance",
    "Body resistance",
];

/// An equipment slot's name.
pub fn slot_name(slot: usize) -> &'static str {
    ["Head", "Body", "Arms", "Legs", "Weapon"].get(slot).copied().unwrap_or("Shield")
}

/// An item of the part's tables, named as the Database names it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub category: i8,
    pub id: i16,
    pub name: String,
}

/// What a part's tables say an editor may do: the names, the item lists'
/// order, the growth and equipment rows, the name entry's characters.
pub struct Rules {
    pub part: Volume,
    battle: piney_battle::Tables,
    equip: EquipRaw,
    order: CategoryOrder,
    /// Every item, by category and row.
    items: Vec<Entry>,
    pub members: Vec<String>,
    skills: Vec<String>,
    /// The keywords (`wordList` bit, the word).
    pub words: Vec<(usize, String)>,
    /// The towns the part's gate reaches but the first, by name.
    pub towns: Vec<(Town, String)>,
    /// The name entry's characters, the most of them, and the names
    /// refused.
    name_chars: Vec<char>,
    name_max: usize,
    forbidden: Vec<String>,
}

impl Rules {
    /// Part `codex.volume`'s, from its tables (registered by the codex).
    pub fn of(codex: &Codex) -> Rules {
        let part = codex.volume;
        let battle = piney_battle::Tables::of(part);
        let equip = EquipRaw::of(part, &battle);
        let items = codex
            .items
            .iter()
            .filter(|i| !i.name.is_empty())
            .map(|i| Entry { category: i.id.category.number() as i8, id: i.id.id as i16, name: i.name.plain() })
            .collect();
        let towns = codex
            .servers()
            .into_iter()
            .filter_map(|s| Town::from_index(s as i32))
            .filter(|&t| t != Town::MacAnu)
            .map(|t| (t, codex.town_name(t).trim().to_string()))
            .collect();
        let mut words: Vec<(usize, String)> = codex
            .keywords
            .words
            .iter()
            .filter_map(|w| Some((usize::try_from(w.id).ok().filter(|&i| i < save::WORD_BITS)?, w.text.plain())))
            .filter(|(_, n)| !n.trim().is_empty())
            .collect();
        words.sort();
        words.dedup_by_key(|w| w.0);
        let ne = piney_data::tables::nameentry::of(part);
        Rules {
            part,
            members: codex.members.iter().map(|m| m.name.plain()).collect(),
            skills: codex.skills.iter().map(|s| s.name.plain()).collect(),
            order: item::category_order(part),
            battle,
            equip,
            items,
            words,
            towns,
            name_chars: name_chars(part),
            name_max: usize::try_from(Letters::of(part).max[2]).unwrap_or(0),
            forbidden: ne.forbidden.iter().map(|s| s.split('\0').next().unwrap_or_default().to_string()).collect(),
        }
    }

    /// The characters of the part (`charTbl`'s rows: 18, 21 from Mutation).
    pub fn characters(&self) -> usize {
        self.battle.chars.len().min(self.members.len())
    }

    pub fn item_name(&self, category: i8, id: i16) -> String {
        self.items
            .iter()
            .find(|e| e.category == category && e.id == id)
            .map_or_else(|| format!("item {category} {id}"), |e| e.name.clone())
    }

    pub fn key_item_name(&self, id: i16) -> String {
        self.item_name(Category::Item(Kind::Key).number() as i8, id)
    }

    fn skill_name(&self, id: i16) -> String {
        usize::try_from(id).ok().and_then(|i| self.skills.get(i)).cloned().unwrap_or_else(|| format!("skill {id}"))
    }

    pub fn member_name(&self, id: usize) -> String {
        self.members.get(id).cloned().unwrap_or_else(|| format!("member {id}"))
    }

    /// Whether `AddItem`'s order keeps an item of `category` and `id`: an
    /// item it does not list is dropped as the list is sorted.
    fn kept(&self, category: i8, id: i16) -> bool {
        self.order.iter().any(|&(c, rows)| c == i16::from(category) && (0..rows).contains(&id))
    }

    /// The items a list may be given (key items are counted apart).
    pub fn stockable(&self) -> impl Iterator<Item = &Entry> {
        self.items
            .iter()
            .filter(|e| e.category != Category::Item(Kind::Key).number() as i8 && self.kept(e.category, e.id))
    }

    /// The key items (category 15) whose count the save keeps.
    pub fn key_items(&self) -> impl Iterator<Item = &Entry> {
        let key = Category::Item(Kind::Key).number() as i8;
        self.items.iter().filter(move |e| e.category == key && usize::try_from(e.id).is_ok_and(|i| i < KEY_ITEMS))
    }

    /// What a character of `job` wears in `slot` (0-3 armour, 4 the
    /// weapon): the slot's category, its pieces up to the job's level, as
    /// the Equipment menu offers them (`EquipmentMenu`).
    pub fn wearable(&self, job: i16, slot: usize) -> Vec<&Entry> {
        let (weapons, max) = job_weapon(i32::from(job));
        let cat = if slot == 4 { weapons } else { 6 + slot as i32 };
        self.items
            .iter()
            .filter(|e| i32::from(e.category) == cat && self.equip.level(cat, i32::from(e.id)) <= max)
            .collect()
    }

    /// Why a name cannot be the character's, if it cannot: the name entry
    /// takes up to 14 characters of its grid, not only spaces, and refuses
    /// its forbidden names (`CheckName`).
    pub fn name_refused(&self, name: &str) -> Option<String> {
        if name.chars().count() > self.name_max {
            return Some(format!("At most {} characters.", self.name_max));
        }
        if let Some(c) = name.chars().find(|c| !self.name_chars.contains(c)) {
            return Some(format!("'{c}' is not on the name entry's grid."));
        }
        let plain: String =
            name.chars().filter(|&c| c != ' ' && c != WIDE_SPACE).map(|c| c.to_ascii_lowercase()).collect();
        if plain.is_empty() {
            return Some("The name cannot be empty.".into());
        }
        self.forbidden.contains(&plain).then(|| "The game refuses that name.".into())
    }

    /// The characters a name may hold, in order.
    pub fn name_chars(&self) -> &[char] {
        &self.name_chars
    }

    /// The most characters a name may have.
    pub fn name_max(&self) -> usize {
        self.name_max
    }

    /// The letter a key enters: its wide form where the grid has only that
    /// (Japan's), else itself.
    pub fn typed(&self, c: char) -> char {
        let wide = match c {
            ' ' => Some(WIDE_SPACE),
            '!'..='~' => char::from_u32(c as u32 + 0xfee0),
            _ => None,
        };
        wide.filter(|w| !self.name_chars.contains(&c) && self.name_chars.contains(w)).unwrap_or(c)
    }
}

/// The wide space, which Japan's names are padded and parted with.
const WIDE_SPACE: char = '\u{3000}';

/// The characters of the part's name entry: America's one grid of letters
/// in code order (a cell is a letter and a blank); Japan's in the order of
/// its grids (kana, letters, symbols, then the kanji by reading).
fn name_chars(part: Volume) -> Vec<char> {
    let t = piney_data::tables::nameentry::of(part);
    let kanji = t.kanji_code_block.iter().copied().take_while(|r| *r != "NULL").filter(|r| !r.starts_with('@'));
    let grids = part.region().pick(vec![t.eigo_block], vec![t.hira_block, t.kana_block, t.eigo_block, t.kigou_block]);
    let rows = grids.into_iter().flatten().copied().chain(kanji.filter(|_| part.region() == Region::Japan));
    let holds = |c: &char| part.region().pick((' '..='~').contains(c), !c.is_ascii());
    let mut out: Vec<char> = Vec::new();
    for c in rows.flat_map(str::chars).filter(holds) {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    if part.region() == Region::America {
        out.sort_unstable();
    }
    out
}

/// A number the editor changes, each with the range the game keeps it in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    /// The play time, in seconds.
    PlayTime,
    Gold(usize),
    Level(usize),
    Exp(usize),
    MaxHp(usize),
    MaxSp(usize),
    /// A character's own stat, by [`STATS`].
    Stat(usize, usize),
    Friendship(usize),
    /// How many of an item a list holds.
    Count(Stock, i8, i16),
    KeyItem(i16),
    DrainCount,
}

/// A yes or no the editor changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Toggle {
    /// Kite's bracelet: `plcol` and the Data Drain skill.
    Bracelet,
    /// This part cleared: `clearFlag` at its number, else one below.
    Cleared,
    /// A member's address had (`partyMemberFlag`, `partyMemberExp`).
    Member(usize),
    Town(Town),
    Word(usize),
}

/// The friendship a member reaches on each part (`AddFriendship`'s caps).
fn friendship_cap(part: Volume) -> i64 {
    i64::from(piney_event::state::FRIENDSHIP_CAP.get(part.number() as usize).copied().unwrap_or(1000))
}

/// One slot's save being edited.
#[derive(Clone)]
pub struct Edit {
    pub part: Volume,
    pub slot: usize,
    /// The file's length: an Infection slot may be 0x8d84 bytes long.
    len: usize,
    original: SaveData,
    save: SaveData,
    pub rules: Arc<Rules>,
}

impl Edit {
    /// Slot `slot`'s file `bytes`, to be edited under `rules`.
    pub fn new(rules: Arc<Rules>, slot: usize, bytes: &[u8]) -> Result<Edit, String> {
        let save = SaveData::from_bytes(bytes).map_err(|e| e.to_string())?;
        let len = bytes.len().min(save::FULL);
        Ok(Edit { part: rules.part, slot, len, original: save.clone(), save, rules })
    }

    /// The slot file's bytes as the editor has them.
    pub fn bytes(&self) -> Vec<u8> {
        self.save.record()[..self.len].to_vec()
    }

    /// The slot file's bytes as they were opened.
    pub fn original_bytes(&self) -> Vec<u8> {
        self.original.record()[..self.len].to_vec()
    }

    pub fn changed(&self) -> bool {
        self.save != self.original
    }

    pub fn name(&self) -> String {
        sjis::decode(self.save.name())
    }

    /// The player's name, when the name entry would take it.
    pub fn set_name(&mut self, name: &str) -> Result<(), String> {
        if let Some(why) = self.rules.name_refused(name) {
            return Err(why);
        }
        self.save.set_name(&sjis::encode(name));
        Ok(())
    }

    /// Character `id`'s record.
    pub fn member(&self, id: usize) -> SpcParam {
        SpcParam::from_save(&self.save, id)
    }

    /// The characters shown: Kite, and each whose member address is had.
    pub fn members(&self) -> Vec<usize> {
        let had = self.save.party_member_flag();
        (0..self.rules.characters()).filter(|&i| i == 0 || had & (1 << i) != 0).collect()
    }

    /// The members whose address the player may have, Kite not among them.
    pub fn addresses(&self) -> std::ops::Range<usize> {
        1..self.rules.characters()
    }

    pub fn skills(&self, id: usize) -> [i16; 20] {
        let at = by_id::skill_list(id);
        std::array::from_fn(|k| self.save.i16(at + 2 * k))
    }

    fn set_skills(&mut self, id: usize, list: &[i16; 20]) {
        let at = by_id::skill_list(id);
        for (k, &v) in list.iter().enumerate() {
            self.save.set_i16(at + 2 * k, v);
        }
    }

    /// The range the game keeps a number in.
    pub fn range(&self, f: Field) -> (i64, i64) {
        match f {
            Field::PlayTime => (0, i64::from(PLAY_TIME_LIMIT - 1) / 60),
            Field::Gold(_) => (0, MAX_GOLD),
            Field::Level(_) => (1, MAX_LEVEL),
            Field::Exp(id) if i64::from(self.member(id).base.level) >= MAX_LEVEL => (0, 0),
            Field::Exp(_) => (0, MAX_EXP),
            Field::MaxHp(_) => (1, MAX_HP),
            Field::MaxSp(_) => (1, MAX_SP),
            Field::Stat(..) => (0, MAX_STAT),
            Field::Friendship(_) => (0, friendship_cap(self.part)),
            Field::Count(..) | Field::KeyItem(_) => (0, MAX_COUNT),
            Field::DrainCount => (0, MAX_DRAINS),
        }
    }

    /// What Left or Right changes a number by: the play time a minute.
    pub fn step_size(&self, f: Field) -> i64 {
        if f == Field::PlayTime { 60 } else { 1 }
    }

    pub fn value(&self, f: Field) -> i64 {
        let p = |id: usize| self.member(id);
        match f {
            Field::PlayTime => i64::from(self.save.play_time()) / 60,
            Field::Gold(id) => i64::from(p(id).base.gold),
            Field::Level(id) => i64::from(p(id).base.level),
            Field::Exp(id) => i64::from(p(id).base.exp),
            Field::MaxHp(id) => i64::from(p(id).max_hp),
            Field::MaxSp(id) => i64::from(p(id).max_sp),
            Field::Stat(id, s) => i64::from(p(id).elm[s]),
            Field::Friendship(id) => i64::from(p(id).friendship),
            Field::Count(stock, cat, id) => i64::from(count(&self.save, stock, cat, id)),
            Field::KeyItem(id) => usize::try_from(id).map_or(0, |i| i64::from(self.save.key_item(i))),
            Field::DrainCount => i64::from(self.save.drain_count()),
        }
    }

    /// A number set, held to its range; what it became.
    pub fn set(&mut self, f: Field, v: i64) -> i64 {
        let (lo, hi) = self.range(f);
        let v = v.clamp(lo, hi);
        let mut with = |id: usize, change: &dyn Fn(&mut SpcParam)| {
            let mut p = self.member(id);
            change(&mut p);
            p.store(&mut self.save, id);
        };
        match f {
            Field::PlayTime => self.save.set_play_time(v as i32 * 60),
            Field::Gold(id) => with(id, &|p| p.base.gold = v as i32),
            Field::Level(id) => {
                let battle = &self.rules.battle;
                let mut p = self.member(id);
                set_level_param(battle, &mut p, v as i32);
                // Level 99 keeps no experience (`CheckLevelUp`).
                if v >= MAX_LEVEL {
                    p.base.exp = 0;
                }
                p.store(&mut self.save, id);
            }
            Field::Exp(id) => with(id, &|p| p.base.exp = v as i16),
            Field::MaxHp(id) => with(id, &|p| p.max_hp = v as i16),
            Field::MaxSp(id) => with(id, &|p| p.max_sp = v as i16),
            Field::Stat(id, s) => with(id, &|p| p.elm[s] = v as i16),
            Field::Friendship(id) => with(id, &|p| p.friendship = v as i16),
            Field::Count(stock, cat, id) => self.set_count(stock, cat, id, v as i32),
            Field::KeyItem(id) => {
                if let Ok(i) = usize::try_from(id) {
                    self.save.set_key_item(i, v as u8);
                }
            }
            Field::DrainCount => self.save.set_drain_count(v as i16),
        }
        self.value(f)
    }

    /// `n` of an item in a list, through `DelItem` and `AddItem` (which
    /// keep the list in the game's order); a full list gains nothing new.
    fn set_count(&mut self, stock: Stock, cat: i8, id: i16, n: i32) {
        let (c, i) = (i32::from(cat), i32::from(id));
        let have = count(&self.save, stock, cat, id);
        let order = self.rules.order;
        match stock {
            Stock::Bag(ch) if n < have => item::del_item(&mut self.save, ch as i32, c, i, have - n),
            Stock::Bag(ch) if n > have => item::add_item(&mut self.save, &order, ch as i32, c, i, n - have),
            Stock::Storage if n < have => item::del_pl_item(&mut self.save, c, i, have - n),
            Stock::Storage if n > have => item::add_pl_item(&mut self.save, &order, c, i, n - have),
            _ => {}
        }
    }

    /// The items a list holds, in its order.
    pub fn stock(&self, stock: Stock) -> Vec<Held> {
        self.save.stock(stock).collect()
    }

    /// Whether a list has room for one more item (`GetItemSlot`).
    pub fn has_room(&self, stock: Stock) -> bool {
        match stock {
            Stock::Bag(ch) => item::get_item_slot(&self.save, ch as i32) >= 0,
            Stock::Storage => item::get_pl_item_slot(&self.save) >= 0,
        }
    }

    /// One of an item put in a list (the item picked from the part's).
    pub fn add(&mut self, stock: Stock, cat: i8, id: i16) {
        if self.rules.kept(cat, id) && count(&self.save, stock, cat, id) == 0 && self.has_room(stock) {
            self.set_count(stock, cat, id, 1);
        }
    }

    /// The piece character `id` wears in `slot` (0-4).
    pub fn worn(&self, id: usize, slot: usize) -> i16 {
        self.member(id).equipment[slot]
    }

    /// A piece put on, as the Equipment menu puts it on
    /// (`ccChangeEquipment`): the old piece's skills dropped, the new one's
    /// and a full set's added. Only a piece the job wears is taken.
    pub fn wear(&mut self, id: usize, slot: usize, piece: i16) {
        let mut p = self.member(id);
        if !self.rules.wearable(p.job, slot).iter().any(|e| e.id == piece) {
            return;
        }
        let cat = if slot == 4 { job_weapon(i32::from(p.job)).0 } else { 6 + slot as i32 };
        let mut skills = self.skills(id);
        change_equipment(&self.rules.equip, &mut p.equipment, &mut skills, cat, i32::from(piece), p.job);
        p.store(&mut self.save, id);
        self.set_skills(id, &skills);
    }

    pub fn toggle_on(&self, t: Toggle) -> bool {
        match t {
            Toggle::Bracelet => self.save.plcol(),
            Toggle::Cleared => i32::from(self.save.clear_flag()) >= self.part.number(),
            Toggle::Member(i) => self.save.party_member_flag() & (1 << i) != 0,
            Toggle::Town(town) => self.save.town_move_flag() & (1 << town as u16) != 0,
            Toggle::Word(w) => self.save.word(w),
        }
    }

    /// A yes or no set as the game's own steps set it.
    pub fn set_toggle(&mut self, t: Toggle, on: bool) {
        match t {
            Toggle::Bracelet => {
                // The event op `data_drain`: plcol 1 and the skill to Kite.
                self.save.set_plcol(on);
                let mut skills = self.skills(0);
                if on {
                    add_skill(&mut skills, DATA_DRAIN);
                } else {
                    del_skill(&mut skills, DATA_DRAIN);
                }
                self.set_skills(0, &skills);
            }
            Toggle::Cleared => {
                let n = self.part.number() - i32::from(!on);
                self.save.set_clear_flag(n as i8);
            }
            Toggle::Member(i) => {
                let (bit, flag, exp) = (1u32 << i, self.save.party_member_flag(), self.save.party_member_exp());
                self.save.set_party_member_flag(if on { flag | bit } else { flag & !bit });
                self.save.set_party_member_exp(if on { exp | bit } else { exp & !bit });
            }
            Toggle::Town(town) => {
                let (bit, f) = (1u16 << town as u16, self.save.town_move_flag());
                self.save.set_town_move_flag(if on { f | bit } else { f & !bit });
            }
            Toggle::Word(w) => self.save.set_word(w, on),
        }
    }

    /// What changed, a line each, for the player to read before saving.
    pub fn changes(&self) -> Vec<String> {
        let (a, b) = (&self.original, &self.save);
        let r = &self.rules;
        let mut out = Vec::new();
        if a.name() != b.name() {
            let n = |s: &SaveData| sjis::decode(s.name());
            out.push(format!("Name: {} to {}", n(a), n(b)));
        }
        if a.play_time() / 60 != b.play_time() / 60 {
            let t = |s: &SaveData| crate::app::time_text(s.play_time());
            out.push(format!("Play time: {} to {}", t(a), t(b)));
        }
        for id in 0..r.characters() {
            let (p, q) = (SpcParam::from_save(a, id), SpcParam::from_save(b, id));
            let who = r.member_name(id);
            let mut num = |what: &str, x: i64, y: i64| {
                if x != y {
                    out.push(format!("{who}'s {what}: {x} to {y}"));
                }
            };
            num("level", p.base.level.into(), q.base.level.into());
            num("experience", p.base.exp.into(), q.base.exp.into());
            num("gold", p.base.gold.into(), q.base.gold.into());
            num("max HP", p.max_hp.into(), q.max_hp.into());
            num("max SP", p.max_sp.into(), q.max_sp.into());
            num("friendship", p.friendship.into(), q.friendship.into());
            for (s, name) in STATS.iter().enumerate() {
                num(&name.to_lowercase(), p.elm[s].into(), q.elm[s].into());
            }
            for slot in 0..EQUIP_SLOTS {
                let (x, y) = (p.equipment[slot], q.equipment[slot]);
                if x != y {
                    let cat = if slot == 4 { job_weapon(i32::from(q.job)).0 as i8 } else { 6 + slot as i8 };
                    let (x, y) = (r.item_name(cat, x), r.item_name(cat, y));
                    out.push(format!("{who}'s {}: {x} to {y}", slot_name(slot).to_lowercase()));
                }
            }
            let (sa, sb) = (skill_set(a, id), skill_set(b, id));
            let gained: Vec<String> = sb.iter().filter(|s| !sa.contains(s)).map(|&s| r.skill_name(s)).collect();
            let lost: Vec<String> = sa.iter().filter(|s| !sb.contains(s)).map(|&s| r.skill_name(s)).collect();
            if !gained.is_empty() {
                out.push(format!("{who} learns {}", gained.join(", ")));
            }
            if !lost.is_empty() {
                out.push(format!("{who} forgets {}", lost.join(", ")));
            }
            let stock = Stock::Bag(id);
            for (cat, item, x, y) in stock_changes(a, b, stock) {
                out.push(format!("{who}'s {}: {x} to {y}", r.item_name(cat, item)));
            }
        }
        for (cat, item, x, y) in stock_changes(a, b, Stock::Storage) {
            out.push(format!("Stored {}: {x} to {y}", r.item_name(cat, item)));
        }
        for e in r.key_items() {
            let i = e.id as usize;
            if a.key_item(i) != b.key_item(i) {
                out.push(format!("Key item {}: {} to {}", e.name, a.key_item(i), b.key_item(i)));
            }
        }
        let yes = |on: bool| if on { "yes" } else { "no" };
        let mut flag = |what: String, x: bool, y: bool| {
            if x != y {
                out.push(format!("{what}: {} to {}", yes(x), yes(y)));
            }
        };
        flag("Bracelet".into(), a.plcol(), b.plcol());
        let cleared = |s: &SaveData| i32::from(s.clear_flag()) >= self.part.number();
        flag(format!("{} cleared", self.part.name()), cleared(a), cleared(b));
        for i in self.addresses() {
            let bit = 1 << i;
            let had = |s: &SaveData| s.party_member_flag() & bit != 0;
            flag(format!("{}'s member address", r.member_name(i)), had(a), had(b));
        }
        for (town, name) in &r.towns {
            let bit = 1 << *town as u16;
            let on = |s: &SaveData| s.town_move_flag() & bit != 0;
            flag(format!("{name} on Other Servers"), on(a), on(b));
        }
        for (w, name) in &r.words {
            flag(format!("Keyword {name}"), a.word(*w), b.word(*w));
        }
        if a.drain_count() != b.drain_count() {
            out.push(format!("Data Drains done: {} to {}", a.drain_count(), b.drain_count()));
        }
        out
    }
}

/// How many of an item a list holds.
fn count(save: &SaveData, stock: Stock, cat: i8, id: i16) -> i32 {
    save.stock(stock).filter(|h| h.category == cat && h.id == id).map(|h| i32::from(h.count)).sum()
}

/// A character's skills, the empty places left out.
fn skill_set(save: &SaveData, id: usize) -> Vec<i16> {
    let at = by_id::skill_list(id);
    (0..20).map(|k| save.i16(at + 2 * k)).filter(|&s| s >= 0).collect()
}

/// Each item whose count in a list differs: (category, id, before, after).
fn stock_changes(a: &SaveData, b: &SaveData, stock: Stock) -> Vec<(i8, i16, i32, i32)> {
    let mut items: Vec<(i8, i16)> = a.stock(stock).chain(b.stock(stock)).map(|h| (h.category, h.id)).collect();
    items.sort_unstable();
    items.dedup();
    items
        .into_iter()
        .map(|(c, i)| (c, i, count(a, stock, c, i), count(b, stock, c, i)))
        .filter(|&(_, _, x, y)| x != y)
        .collect()
}

/// Saves, tables and save folders for the editor's tests.
#[cfg(test)]
pub(crate) mod testing {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    use piney_codex::Codex;
    use piney_data::save::{InitText, SaveData};
    use piney_data::volume::Volume;
    use piney_desktop::card::savesys::{INDEX_SIZE, INFO_SIZE};
    use piney_desktop::card::{FilesCard, MemoryCard, PortState, slot_record};

    use super::Rules;

    /// Part `v`'s rules, or None without its tables (CI).
    pub fn rules(v: Volume) -> Option<Arc<Rules>> {
        piney_data::store::has_tables(v).then(|| Arc::new(Rules::of(&Codex::of(v))))
    }

    /// A new game's save as the boot makes it, the player named Kite at
    /// level 1 (`ccSetLevelParam` from nothing), slot sized for `v`.
    pub fn fresh(rules: &Rules) -> Vec<u8> {
        let v = rules.part;
        let mut s = SaveData::boot(&InitText::of(v));
        s.bytes_mut()[..5].copy_from_slice(b"Kite\0");
        for id in 0..rules.characters() {
            let mut p = piney_battle::param::SpcParam::from_save(&s, id);
            p.base.id = id as i16;
            piney_battle::chara::set_level_param(&rules.battle, &mut p, 1);
            p.store(&mut s, id);
        }
        s.slot_bytes(v).to_vec()
    }

    /// A scratch folder beside the test binary, made empty.
    pub fn scratch(name: &str) -> PathBuf {
        let dir = std::env::current_exe().unwrap().with_file_name(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// `bytes` written into slot `slot` of part `v`'s folder on the save
    /// folder `card`, its record as the game's save makes it.
    pub fn put(card: &Path, v: Volume, slot: usize, bytes: &[u8]) {
        let mut fc = FilesCard::slot1(v, card);
        if fc.check_port(0) != PortState::Ready {
            assert!(fc.make_dir(0).is_ok());
        }
        let mut index: [u8; INDEX_SIZE] =
            fc.read_index(0, v.number()).and_then(|i| i.try_into().ok()).unwrap_or([0; INDEX_SIZE]);
        index[slot * INFO_SIZE..(slot + 1) * INFO_SIZE].copy_from_slice(&slot_record(bytes).unwrap());
        assert!(fc.write_index(0, &index) && fc.write_slot(0, slot, bytes));
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use piney_data::save::{BAG_SLOTS, NAME_FIELD, STORAGE_SLOTS, offset};
    use piney_desktop::card::savesys::{self, INDEX_SIZE, OPERATE_TITLE, SaveSys, check_right_info};
    use piney_desktop::card::{self, FilesCard, slot_record};

    use super::testing::{fresh, put, rules, scratch};
    use super::*;

    const PARTS: [Volume; 6] = [Volume::Inf, Volume::Mut, Volume::InfJp, Volume::MutJp, Volume::OutJp, Volume::QuaJp];

    /// The bytes of a character's own record, and its skills.
    fn spc(id: usize) -> Range<usize> {
        let at = by_id::spc_param(id);
        at..at + piney_battle::param::SPC_PARAM_SIZE
    }

    fn skills(id: usize) -> Range<usize> {
        let at = by_id::skill_list(id);
        at..at + 40
    }

    fn span(at: usize, n: usize) -> Range<usize> {
        at..at + n
    }

    /// The offsets where two saves differ.
    fn touched(a: &[u8], b: &[u8]) -> Vec<usize> {
        a.iter().zip(b).enumerate().filter(|(_, (x, y))| x != y).map(|(i, _)| i).collect()
    }

    /// A member besides Kite the part has.
    fn other(e: &Edit) -> usize {
        e.addresses().next().unwrap()
    }

    /// Each kind of field changed on its own: the value is what was asked,
    /// and every byte that moved lies in that field's own place (the
    /// character's record, the list, the flag word); a set to the value
    /// already there moves nothing.
    #[test]
    fn each_field_moves_only_its_own_bytes() {
        for v in PARTS {
            let Some(r) = rules(v) else { return };
            let start = fresh(&r);
            let base = Edit::new(r.clone(), 0, &start).unwrap();
            let m = other(&base);
            let bag = r.stockable().find(|e| e.category < 6).unwrap().clone();
            let key = r.key_items().next().unwrap().clone();
            let word = r.words[0].0;
            let town = r.towns[0].0;
            let job = base.member(0).job;
            let piece = r.wearable(job, 4).into_iter().find(|e| e.id != base.worn(0, 4)).unwrap().id;
            let bag_at = Stock::Bag(0).place().0;
            type Change = Box<dyn Fn(&mut Edit)>;
            let cases: Vec<(&str, Change, Vec<Range<usize>>)> = vec![
                (
                    "name",
                    Box::new(move |e| e.set_name(v.region().pick("Kiteru", "カイトル")).unwrap()),
                    vec![span(offset::PL_NAME, NAME_FIELD)],
                ),
                ("play time", Box::new(|e| _ = e.set(Field::PlayTime, 3600)), vec![span(offset::PLAY_TIME, 4)]),
                ("gold", Box::new(|e| _ = e.set(Field::Gold(0), 12345)), vec![spc(0)]),
                ("level", Box::new(|e| _ = e.set(Field::Level(0), 30)), vec![spc(0)]),
                ("experience", Box::new(|e| _ = e.set(Field::Exp(0), 500)), vec![spc(0)]),
                ("max HP", Box::new(|e| _ = e.set(Field::MaxHp(0), 900)), vec![spc(0)]),
                ("max SP", Box::new(|e| _ = e.set(Field::MaxSp(0), 90)), vec![spc(0)]),
                ("stat", Box::new(|e| _ = e.set(Field::Stat(0, 3), 77)), vec![spc(0)]),
                ("friendship", Box::new(move |e| _ = e.set(Field::Friendship(m), 200)), vec![spc(m)]),
                (
                    "bag",
                    Box::new(move |e| _ = e.set(Field::Count(Stock::Bag(0), bag.category, bag.id), 7)),
                    vec![span(bag_at, 4 * BAG_SLOTS)],
                ),
                (
                    "storage",
                    Box::new({
                        let bag = r.stockable().last().unwrap().clone();
                        move |e| _ = e.set(Field::Count(Stock::Storage, bag.category, bag.id), 12)
                    }),
                    vec![span(offset::PL_ITEM_LIST, 4 * STORAGE_SLOTS)],
                ),
                (
                    "key item",
                    Box::new(move |e| _ = e.set(Field::KeyItem(key.id), 3)),
                    vec![span(offset::IMP_ITEM_LIST + key.id as usize, 1)],
                ),
                ("drains", Box::new(|e| _ = e.set(Field::DrainCount, 42)), vec![span(offset::DRAIN_COUNT, 2)]),
                (
                    "bracelet",
                    Box::new(|e| e.set_toggle(Toggle::Bracelet, true)),
                    vec![span(offset::PLCOL, 1), skills(0)],
                ),
                ("cleared", Box::new(|e| e.set_toggle(Toggle::Cleared, true)), vec![span(offset::CLEAR_FLAG, 1)]),
                (
                    "member",
                    Box::new(move |e| e.set_toggle(Toggle::Member(m), true)),
                    vec![span(offset::PARTY_MEMBER_FLAG, 4), span(offset::PARTY_MEMBER_EXP, 4)],
                ),
                (
                    "town",
                    Box::new(move |e| e.set_toggle(Toggle::Town(town), true)),
                    vec![span(offset::TOWN_MOVE_FLAG, 2)],
                ),
                (
                    "keyword",
                    Box::new(move |e| e.set_toggle(Toggle::Word(word), true)),
                    vec![span(offset::WORD_LIST + 4 * (word / 32), 4)],
                ),
                ("weapon", Box::new(move |e| e.wear(0, 4, piece)), vec![spc(0), skills(0)]),
            ];
            for (what, change, places) in &cases {
                let mut e = base.clone();
                change(&mut e);
                assert!(e.changed(), "{v} {what} changed");
                let moved = touched(&start, &e.bytes());
                assert!(!moved.is_empty());
                let stray: Vec<usize> =
                    moved.iter().copied().filter(|i| !places.iter().any(|p| p.contains(i))).collect();
                assert!(stray.is_empty(), "{v} {what} moved {stray:x?}");
                assert_eq!(e.bytes().len(), start.len());
                assert!(!e.changes().is_empty(), "{v} {what} is said");
            }
            let mut e = base;
            for f in [Field::PlayTime, Field::Gold(0), Field::Level(0), Field::Stat(0, 0), Field::DrainCount] {
                let now = e.value(f);
                e.set(f, now);
            }
            assert!(!e.changed() && e.changes().is_empty(), "{v}: the same values move nothing");
            assert_eq!(e.bytes(), start);
        }
    }

    /// Every number held to the game's own range at both ends, and the
    /// game's rules kept on the way: level 99 keeps no experience, a list
    /// holds at most 99 of an item, a name the entry refuses is refused.
    #[test]
    fn numbers_are_held_to_the_game_s_ranges() {
        for v in PARTS {
            let Some(r) = rules(v) else { return };
            let mut e = Edit::new(r.clone(), 0, &fresh(&r)).unwrap();
            let m = other(&e);
            let item = r.stockable().find(|x| x.category < 6).unwrap().clone();
            let key = r.key_items().next().unwrap().id;
            let fields = [
                Field::PlayTime,
                Field::Gold(0),
                Field::Level(0),
                Field::MaxHp(0),
                Field::MaxSp(0),
                Field::Stat(0, 0),
                Field::Stat(0, 15),
                Field::Friendship(m),
                Field::Count(Stock::Bag(0), item.category, item.id),
                Field::Count(Stock::Storage, item.category, item.id),
                Field::KeyItem(key),
                Field::DrainCount,
                Field::Exp(0),
            ];
            for f in fields {
                let (lo, hi) = e.range(f);
                assert_eq!(e.set(f, lo - 1), lo, "{v} {f:?} below");
                assert_eq!(e.set(f, hi + 1), hi, "{v} {f:?} above");
                assert_eq!(e.set(f, hi), hi, "{v} {f:?} at the top");
                assert_eq!(e.set(f, lo), lo, "{v} {f:?} at the bottom");
            }
            assert_eq!(e.range(Field::Gold(0)), (0, 9_999_999));
            assert_eq!(e.range(Field::Level(0)), (1, 99));
            assert_eq!(e.range(Field::MaxHp(0)), (1, 9999));
            assert_eq!(e.range(Field::DrainCount), (0, 10000));
            let cap = 250 * i64::from(v.number());
            assert_eq!(e.range(Field::Friendship(m)), (0, cap), "{v}'s friendship cap");
            assert_eq!(e.range(Field::PlayTime).1, i64::from(PLAY_TIME_LIMIT - 1) / 60);
            e.set(Field::Exp(0), 400);
            e.set(Field::Level(0), 99);
            assert_eq!((e.value(Field::Exp(0)), e.range(Field::Exp(0))), (0, (0, 0)), "level 99 keeps no experience");
            assert_eq!(e.set(Field::Exp(0), 5), 0);
            // The level's stats come from the growth table, both ways.
            let at_99 = e.member(0);
            e.set(Field::Level(0), 1);
            e.set(Field::Level(0), 99);
            assert_eq!(e.member(0), at_99);
            // Japan's grids are of wide letters, eight a name.
            let (long, blank, refused, taken) = v.region().pick(
                ("ABCDEFGHIJKLMNO", "    ", "Balmung", "Orca 2"),
                ("ＡＢＣＤＥＦＧＨＩ", "\u{3000}\u{3000}", "バルムンク", "勇者カイト２"),
            );
            assert!(e.set_name(long).is_err(), "one character too many");
            assert!(e.set_name(blank).is_err(), "only spaces");
            assert!(e.set_name("Ki\u{e9}te").is_err(), "off the grid");
            assert!(e.set_name(refused).is_err(), "a name the game refuses");
            assert_eq!(e.set_name(taken), Ok(()));
            assert_eq!(e.name(), taken);
            let typed: String = "Orca2".chars().map(|c| r.typed(c)).collect();
            assert_eq!(typed, v.region().pick("Orca2", "Ｏｒｃａ２"));
            assert_eq!(e.set_name(&typed), Ok(()));
        }
    }

    /// An edited save written as the Saves page writes it: the index
    /// record is the game's own for the new bytes and passes
    /// `CheckRightInfo`, and the game's load (the title's LOAD) takes the
    /// slot and sees the new values.
    #[test]
    fn the_game_loads_an_edited_save() {
        for v in PARTS {
            let Some(r) = rules(v) else { return };
            let card = scratch(&format!("save-edit-load-{}", v.dir()));
            let start = fresh(&r);
            put(&card, v, 3, &start);
            let read = card::read_save(&card, v, 3).unwrap();
            assert_eq!(read, start);
            let mut e = Edit::new(r.clone(), 3, &read).unwrap();
            let m = other(&e);
            let item = r.stockable().find(|x| x.category < 6).unwrap().clone();
            let name = v.region().pick("Kite2", "カイト２");
            e.set_name(name).unwrap();
            e.set(Field::Level(0), 40);
            e.set(Field::Gold(0), 777_777);
            e.set(Field::PlayTime, 7200);
            e.set(Field::Count(Stock::Bag(0), item.category, item.id), 9);
            e.set_toggle(Toggle::Bracelet, true);
            e.set_toggle(Toggle::Member(m), true);
            e.set(Field::DrainCount, 12);
            let done = card::rewrite_slot(&card, v, 3, &e.bytes()).unwrap();
            assert_eq!(done.record.to_bytes(), slot_record(&e.bytes()).unwrap());
            let dir = card::own_dir_name(v);
            let index: [u8; INDEX_SIZE] = std::fs::read(card.join(dir).join(dir)).unwrap().try_into().unwrap();
            assert!(check_right_info(&index));
            assert_eq!(std::fs::read(done.backup.join(dir).join("dhdata04")).unwrap(), start, "the old slot kept");

            let mut fc = FilesCard::slot1(v, &card);
            let mut sys = SaveSys::new(v);
            let mut got = piney_desktop::SaveState::new(SaveData::new());
            sys.start_req(OPERATE_TITLE);
            sys.load_info_req(0);
            sys.main_proccess_load(&mut fc, &mut got);
            assert_eq!(sys.record(3).name(), sjis::encode(name));
            assert_eq!(sys.record(3).level, 40);
            sys.load_data_req(3);
            for _ in 0..4 {
                if sys.result == savesys::load_done(v) {
                    break;
                }
                if sys.result & savesys::code::QUESTION != 0 {
                    sys.next_proccess(1);
                }
                sys.main_proccess_load(&mut fc, &mut got);
            }
            assert_eq!(sys.result, savesys::load_done(v), "{v} loads the edit");
            let got = got.save;
            assert_eq!(got.name(), sjis::encode(name));
            let kite = piney_battle::param::SpcParam::from_save(&got, 0);
            assert_eq!((kite.base.level, kite.base.gold), (40, 777_777));
            assert_eq!(got.play_time(), 7200 * 60);
            assert!(got.plcol() && got.party_member_flag() & (1 << m) != 0);
            assert_eq!(got.drain_count(), 12);
            assert!(got.stock(Stock::Bag(0)).any(|h| (h.category, h.id, h.count) == (item.category, item.id, 9)));
            let _ = std::fs::remove_dir_all(&card);
        }
    }
}
