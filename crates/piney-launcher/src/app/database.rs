//! The Database page: a volume's reference as `piney_codex` reads it from
//! the build, a tab per kind (items, keywords, skills, enemies, characters,
//! trades). The volumes and the tabs, each in a row of
//! its own; on Keywords the server and the address being built (word A, B
//! and C, as at a Chaos Gate); a search over a list of rows; and the
//! detail, in sections that fold, every item, skill, enemy and area it
//! names a link, with the console line that gives it and Copy. A volume's
//! reference is read once, on a thread. The drawing is in [`view`].

mod recent;
mod view;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use gpui::{Context, ScrollHandle, UniformListScrollHandle};
use piney_codex::describe::Section;
use piney_codex::items::{Category, Item, ItemId};
use piney_codex::keywords::{Area, Slot};
use piney_codex::{Codex, Link};
use piney_data::volume::Volume;
use piney_data::world::{Server, Town};

use super::{Block, Focus, Launcher, Target, Tone, banner};

/// The kinds the page has a tab for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Tab {
    Items,
    Keywords,
    Skills,
    Enemies,
    Members,
    Trades,
    /// What happened in play, from the game's journal.
    Recent,
}

impl Tab {
    pub const ALL: [Tab; 7] =
        [Tab::Items, Tab::Keywords, Tab::Skills, Tab::Enemies, Tab::Members, Tab::Trades, Tab::Recent];

    pub fn title(self) -> &'static str {
        match self {
            Tab::Items => "Items",
            Tab::Keywords => "Keywords",
            Tab::Skills => "Skills",
            Tab::Enemies => "Enemies",
            Tab::Members => "Characters",
            Tab::Trades => "Trades",
            Tab::Recent => "Recent",
        }
    }
}

/// What the keyword list holds: one position's words (the one being
/// picked), or the server's story areas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browse {
    Words(Slot),
    Stories,
}

/// A row of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Item(ItemId),
    Word(i32),
    Story(i32),
    Skill(u16),
    Enemy(u16),
    Member(u16),
    /// A town PC that trades, by its `npcTbl` id.
    Trader(u16),
    /// The piece of equipment a town may add to a walking PC's list.
    RandomOffers,
    /// A PC the story's events stand somewhere, by its `npcTbl` id.
    Pc(u16),
}

/// The area the keywords' address makes, and its field's map.
pub struct Made {
    pub key: (Volume, Server, [i32; 3]),
    pub area: Option<Area>,
    pub map: Option<Arc<gpui::Image>>,
}

/// The map section's title: drawn by the page, not the codex.
pub const MAP: &str = "Map";

/// The page's state.
pub struct Database {
    pub volume: Option<Volume>,
    loaded: HashMap<Volume, Result<Codex, String>>,
    loading: Option<(Volume, Receiver<Result<Codex, String>>)>,
    pub tab: Tab,
    pub category: Option<Category>,
    pub browse: Browse,
    /// The keyword list is open under the address (a position or the
    /// story areas being picked).
    pub picking: bool,
    /// The keywords' server and address (word ids A, B, C).
    pub server: Server,
    pub address: Option<[i32; 3]>,
    pub made: Option<Made>,
    pub query: String,
    /// The rows the filter and search leave, in the codex's order.
    rows: Vec<Row>,
    pub selected: usize,
    /// The row chosen before a volume still being read, chosen again once
    /// it is (the same `CAT ID` on another part, for one comparing them).
    kept: Option<Row>,
    /// The detail's sections folded, by title.
    pub folded: HashSet<&'static str>,
    pub list: UniformListScrollHandle,
    pub detail_scroll: ScrollHandle,
    seed: u64,
    /// The Recent tab's journal and rows, and the place in an area it
    /// opened on Keywords (its column lit in the area's tables).
    pub recent: recent::Recent,
    pub here: Option<recent::At>,
}

impl Default for Database {
    fn default() -> Database {
        Database {
            volume: None,
            loaded: HashMap::new(),
            loading: None,
            tab: Tab::Items,
            category: None,
            browse: Browse::Words(Slot::A),
            picking: false,
            server: Server::Delta,
            address: None,
            made: None,
            query: String::new(),
            rows: Vec::new(),
            selected: 0,
            kept: None,
            folded: HashSet::new(),
            list: UniformListScrollHandle::new(),
            detail_scroll: ScrollHandle::new(),
            seed: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64),
            recent: recent::Recent::default(),
            here: None,
        }
    }
}

impl Database {
    /// The volume's reference, once read.
    pub fn codex(&self) -> Option<&Codex> {
        self.volume.and_then(|v| self.loaded.get(&v)).and_then(|r| r.as_ref().ok())
    }

    /// Why the volume's reference could not be read.
    fn failed(&self) -> Option<&str> {
        self.volume.and_then(|v| self.loaded.get(&v)).and_then(|r| r.as_ref().err()).map(String::as_str)
    }

    /// Volume `v` shown, its reference read on a thread from `disc` if it
    /// has not been.
    pub fn show(&mut self, v: Volume, disc: PathBuf) {
        if self.volume != Some(v) {
            self.address = None;
            self.recent.shown = recent::PAGE;
        }
        self.volume = Some(v);
        if !self.loaded.contains_key(&v) && self.loading.as_ref().is_none_or(|(l, _)| *l != v) {
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(Codex::open(v, &disc).map_err(|e| e.to_string()));
            });
            self.loading = Some((v, rx));
        }
        self.refilter();
    }

    /// A reference read in the meantime taken, and the journal read on;
    /// whether anything changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        if let Some((v, rx)) = &self.loading
            && let Ok(got) = rx.try_recv()
        {
            self.loaded.insert(*v, got);
            self.loading = None;
            self.refilter();
            changed = true;
        }
        let codex = self.volume.and_then(|v| self.loaded.get(&v)).and_then(|r| r.as_ref().ok());
        self.recent.poll(codex) || changed
    }

    pub fn is_loading(&self) -> bool {
        self.loading.as_ref().is_some_and(|(v, _)| Some(*v) == self.volume)
    }

    /// The rows found again after the volume, tab, filter or search
    /// changed; the chosen row kept when it is still there.
    pub fn refilter(&mut self) {
        // A server the volume's gate never reaches is not offered.
        if let Some(open) = self.codex().map(Codex::servers)
            && !open.contains(&self.server)
        {
            self.server = open.first().copied().unwrap_or(Server::Delta);
            self.address = None;
        }
        let keep = self.rows.get(self.selected).copied().or(self.kept);
        self.rows = match self.codex() {
            Some(c) => rows(c, self.tab, self.category, self.browse, self.server, &self.query),
            None => Vec::new(),
        };
        // No rows while the volume is read: the choice waits for them.
        self.kept = if self.codex().is_none() { keep } else { None };
        self.selected = keep.and_then(|k| self.rows.iter().position(|&r| r == k)).unwrap_or(0);
        self.list.scroll_to_item(self.selected, gpui::ScrollStrategy::Center);
        self.remake();
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    /// Nothing the search names: the detail is cleared.
    pub fn nothing_found(&self) -> bool {
        self.rows.is_empty() && !self.query.trim().is_empty()
    }

    pub fn chosen_row(&self) -> Option<Row> {
        self.rows.get(self.selected).copied()
    }

    pub fn chosen(&self) -> Option<&Item> {
        match self.chosen_row()? {
            Row::Item(id) => self.codex()?.item(id),
            _ => None,
        }
    }

    /// The address being built: the one chosen, else each position's
    /// first word.
    pub fn current_address(&self) -> Option<[i32; 3]> {
        let c = self.codex()?;
        Some(self.address.unwrap_or_else(|| first_address(c)))
    }

    /// The selection moved by `by` rows, kept in the list; a word or a
    /// story area chosen takes its place in the address at once.
    pub fn move_by(&mut self, by: isize) {
        if self.rows.is_empty() {
            return;
        }
        self.choose(self.selected.saturating_add_signed(by).min(self.rows.len() - 1));
        self.list.scroll_to_item(self.selected, gpui::ScrollStrategy::Top);
    }

    /// Row `k` chosen.
    pub fn choose(&mut self, k: usize) {
        self.selected = k;
        self.detail_scroll.scroll_to_item(0);
        let Some(c) = self.codex() else { return };
        let address = match self.rows.get(k) {
            Some(&Row::Word(id)) => c.keywords.word(id).map(|w| {
                let mut a = self.address.unwrap_or_else(|| first_address(c));
                a[w.slot as usize] = id;
                (self.server, a)
            }),
            Some(&Row::Story(code)) => {
                c.keywords.stories.iter().find(|s| s.code == code).and_then(|s| Some((s.server?, s.words?)))
            }
            _ => None,
        };
        if let Some((server, a)) = address {
            self.server = server;
            self.address = Some(a);
            self.remake();
        }
    }

    /// The items' category before or after (None: all of them first).
    pub fn step_category(&mut self, forward: bool) {
        let all: Vec<Option<Category>> = std::iter::once(None).chain(Category::ALL.map(Some)).collect();
        self.category = step(&all, self.category, forward);
        self.refilter();
    }

    /// The keyword list: one position's words, the current word chosen,
    /// or the story areas.
    pub fn set_browse(&mut self, b: Browse) {
        self.browse = b;
        self.picking = true;
        self.query.clear();
        self.refilter();
        if let (Browse::Words(s), Some(a)) = (b, self.current_address())
            && let Some(k) = self.rows.iter().position(|&r| r == Row::Word(a[s as usize]))
        {
            self.selected = k;
            self.list.scroll_to_item(k, gpui::ScrollStrategy::Center);
        }
    }

    pub fn set_server(&mut self, s: Server) {
        self.server = s;
        self.refilter();
    }

    /// A random address: a word of each position, drawn.
    pub fn random_address(&mut self) {
        let Some(c) = self.codex() else { return };
        let mut pick = [0; 3];
        let mut seed = self.seed;
        for (slot, p) in Slot::ALL.into_iter().zip(&mut pick) {
            let words: Vec<i32> = c.keywords.words.iter().filter(|w| w.slot == slot).map(|w| w.id).collect();
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            *p = words.get((seed >> 33) as usize % words.len().max(1)).copied().unwrap_or(0);
        }
        self.seed = seed;
        self.address = Some(pick);
        self.remake();
    }

    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.query.clear();
            self.selected = 0;
            self.refilter();
        }
    }

    /// The keywords' area made again, and its map, when what makes it
    /// changed.
    fn remake(&mut self) {
        let (Some(v), Some(address)) = (self.volume, self.current_address()) else { return };
        let key = (v, self.server, address);
        if self.made.as_ref().is_some_and(|m| m.key == key) {
            return;
        }
        let Some(c) = self.codex() else { return };
        let area = c.keywords.area(self.server, address);
        let map = area.as_ref().and_then(|a| a.field).and_then(|p| piney_codex::keywords::field_map(v, &p).ok());
        let map = map.map(|px| Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Bmp, bmp(&px, MAP_SCALE))));
        self.made = Some(Made { key, area, map });
    }

    /// A link followed: an item's row chosen on the Items tab (its search
    /// and category cleared when they hide it), a skill or enemy chosen on its tab, an
    /// area's address taken on the Keywords tab.
    pub fn follow(&mut self, link: Link) {
        self.detail_scroll.scroll_to_item(0);
        match link {
            Link::Item(id) => self.select(Tab::Items, Row::Item(id)),
            Link::Skill(s) => self.select(Tab::Skills, Row::Skill(s)),
            Link::Enemy(e) => self.select(Tab::Enemies, Row::Enemy(e)),
            Link::Trader(t) => self.select(Tab::Trades, Row::Trader(t)),
            Link::Member(m) => self.select(Tab::Members, Row::Member(m)),
            Link::Pc(p) => self.select(Tab::Members, Row::Pc(p)),
            Link::Area(server, words) => {
                self.here = None;
                self.set_tab(Tab::Keywords);
                self.server = server;
                self.address = Some(words);
                self.refilter();
            }
        }
    }

    /// Row `row` of tab `tab` chosen, its search and category cleared
    /// when they hide it.
    fn select(&mut self, tab: Tab, row: Row) {
        self.set_tab(tab);
        if !self.rows.contains(&row) {
            self.query.clear();
            self.category = None;
            self.refilter();
        }
        if let Some(k) = self.rows.iter().position(|&r| r == row) {
            self.selected = k;
            self.list.scroll_to_item(k, gpui::ScrollStrategy::Center);
        }
    }

    /// The keywords' area, as made.
    pub fn area(&self) -> Option<&Area> {
        self.made.as_ref().and_then(|m| m.area.as_ref())
    }

    /// The detail's sections, the map's among the area's.
    pub fn sections(&self) -> Vec<Section> {
        let Some(c) = self.codex() else { return Vec::new() };
        if self.nothing_found() {
            return Vec::new();
        }
        match (self.tab, self.chosen_row()) {
            (Tab::Items, _) => self.chosen().map(|i| c.item_sections(i)).unwrap_or_default(),
            (Tab::Skills, Some(Row::Skill(s))) => c.skill_sections(s),
            (Tab::Enemies, Some(Row::Enemy(e))) => c.enemy_sections(e),
            (Tab::Members, Some(Row::Member(m))) => c.member_sections(m),
            (Tab::Members, Some(Row::Pc(p))) => c.pc_sections(p),
            (Tab::Trades, Some(Row::Trader(t))) => c.trader_sections(t),
            (Tab::Trades, Some(Row::RandomOffers)) => c.random_offer_sections(),
            (Tab::Skills | Tab::Enemies | Tab::Members | Tab::Trades | Tab::Recent, _) => Vec::new(),
            (Tab::Keywords, _) => {
                let Some(a) = self.area() else { return Vec::new() };
                let mut s = c.area_sections(a);
                if self.made.as_ref().is_some_and(|m| m.map.is_some()) {
                    s.insert(1, Section { title: MAP, parts: Vec::new() });
                }
                s
            }
        }
    }

    /// The links of the open sections, in order: what `DbLink(k)` is.
    pub fn links(&self) -> Vec<Link> {
        self.sections().iter().filter(|s| !self.folded.contains(s.title)).flat_map(Section::links).collect()
    }

    /// The links section `i` holds while it is open, as `DbLink`
    /// numbers.
    pub fn section_links(&self, i: usize) -> std::ops::Range<usize> {
        let mut k = 0usize;
        for (j, s) in self.sections().iter().enumerate() {
            let n = if self.folded.contains(s.title) { 0 } else { s.links().len() };
            if j == i {
                return k..k + n;
            }
            k += n;
        }
        k..k
    }

    /// Section `i` folded or opened.
    pub fn toggle(&mut self, i: usize) {
        if let Some(s) = self.sections().get(i) {
            let t = s.title;
            if !self.folded.remove(t) {
                self.folded.insert(t);
            }
        }
    }

    /// The console line the detail offers, with what to say of it.
    pub fn console(&self) -> Option<(String, String)> {
        if self.nothing_found() {
            return None;
        }
        match self.tab {
            Tab::Items => self
                .chosen()
                .map(|i| (i.id.console(), "Type it in the game's console (F1); a number after it gives more".into())),
            Tab::Keywords => {
                let (c, a) = (self.codex()?, self.area()?);
                let town = Town::from_index(a.server as i32).map_or_else(String::new, |t| c.town_name(t));
                let note =
                    format!("Type it in the game's console in {town}, the {} server's town", c.server_symbol(a.server));
                Some((a.console(&c.keywords.words), note))
            }
            Tab::Skills | Tab::Enemies | Tab::Members | Tab::Trades | Tab::Recent => None,
        }
    }

    /// The Recent tab's rows for the volume shown, as made.
    pub fn recent_lines(&self) -> &[recent::Line] {
        &self.recent.lines
    }

    /// A place in an area opened on Keywords, its column lit there.
    pub fn open_spot(&mut self, (area, spot): recent::At) {
        self.follow(Link::Area(area.0, area.1));
        self.here = Some((area, spot));
    }

    /// The lit place's column, while the keywords make its area.
    pub fn lit_column(&self) -> Option<String> {
        let (area, spot) = self.here?;
        let made = self.made.as_ref()?;
        (Some(made.key.0) == self.volume && (made.key.1, made.key.2) == area).then(|| spot.column())
    }
}

/// The first word of each position: the address shown before one is chosen.
fn first_address(c: &Codex) -> [i32; 3] {
    Slot::ALL.map(|s| c.keywords.words.iter().find(|w| w.slot == s).map_or(0, |w| w.id))
}

/// The value before or after `at` in `all`, round.
fn step<T: Copy + PartialEq>(all: &[T], at: T, forward: bool) -> T {
    let k = all.iter().position(|&x| x == at).unwrap_or(0);
    let n = all.len();
    all[if forward { (k + 1) % n } else { (k + n - 1) % n }]
}

/// The rows of a tab the filter and search leave. A row matches on what
/// it shows: every term of the search in its words, or a number term its
/// number.
fn rows(c: &Codex, tab: Tab, category: Option<Category>, browse: Browse, server: Server, query: &str) -> Vec<Row> {
    let terms = piney_codex::text::terms(query);
    let all = |shown: &str, number: Option<i32>| {
        let shown = shown.to_lowercase();
        terms
            .iter()
            .all(|t| shown.contains(t.as_str()) || t.parse::<i32>().ok().zip(number).is_some_and(|(a, b)| a == b))
    };
    match (tab, browse) {
        (Tab::Items, _) => c.search(query, category).map(|i| Row::Item(i.id)).collect(),
        (Tab::Skills, _) => c.search_skills(query).map(|s| Row::Skill(s.id)).collect(),
        (Tab::Enemies, _) => c.search_enemies(query).map(|e| Row::Enemy(e.index)).collect(),
        (Tab::Members, _) => {
            let members = c.members.iter().filter(|m| all(&m.name.plain(), None)).map(|m| Row::Member(m.id));
            let pcs = c.story_pcs().into_iter().filter(|&p| all(&format!("{} story PC", c.pc_name(p)), None));
            members.chain(pcs.map(Row::Pc)).collect()
        }
        (Tab::Trades, _) => {
            let pcs = c.traders.iter().filter(|t| all(&format!("{} {}", t.name.plain(), t.kind.name()), None));
            let random = all("Random offers", None).then_some(Row::RandomOffers);
            pcs.map(|t| Row::Trader(t.id)).chain(random).collect()
        }
        (Tab::Recent, _) => Vec::new(),
        (Tab::Keywords, Browse::Words(slot)) => c
            .keywords
            .words
            .iter()
            .filter(|w| w.slot == slot && all(&w.text.plain(), None))
            .map(|w| Row::Word(w.id))
            .collect(),
        (Tab::Keywords, Browse::Stories) => c
            .keywords
            .stories
            .iter()
            .filter(|s| s.server == Some(server))
            .filter(|s| all(&s.words.map(|w| c.address(w)).unwrap_or_default(), Some(s.code)))
            .map(|s| Row::Story(s.code))
            .collect(),
    }
}

/// The map's cells drawn this many pixels square.
const MAP_SCALE: usize = 3;

/// A square RGB picture as a 24-bit BMP, each pixel `scale` pixels square
/// (nearest, so the cells stay sharp).
fn bmp(px: &[[u8; 3]], scale: usize) -> Vec<u8> {
    let side = (px.len() as f64).sqrt() as usize;
    let w = side * scale;
    let row = (w * 3).div_ceil(4) * 4;
    let size = 54 + row * w;
    let mut b = Vec::with_capacity(size);
    b.extend_from_slice(b"BM");
    b.extend_from_slice(&(size as u32).to_le_bytes());
    b.extend_from_slice(&[0; 4]);
    b.extend_from_slice(&54u32.to_le_bytes());
    b.extend_from_slice(&40u32.to_le_bytes());
    b.extend_from_slice(&(w as i32).to_le_bytes());
    // Negative: the rows top down.
    b.extend_from_slice(&(-(w as i32)).to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&24u16.to_le_bytes());
    b.extend_from_slice(&[0; 24]);
    for y in 0..w {
        let start = b.len();
        for x in 0..w {
            let [r, g, bl] = px[(y / scale) * side + x / scale];
            b.extend_from_slice(&[bl, g, r]);
        }
        b.resize(start + row, 0);
    }
    b
}

impl Launcher {
    /// The page's blocks, top to bottom: the tabs, the volume (and the
    /// server), the address on Keywords, the search and the list (on
    /// Keywords while a position is picked), the chosen row's heading and
    /// a block per section of its detail, so the page scrolls to each.
    pub(super) fn database_blocks(&self) -> Vec<Block> {
        if !self.library.any_built() {
            return vec![Block::DbNote];
        }
        let mut b = vec![Block::DbTabs, Block::DbHeader];
        if self.db.tab == Tab::Recent {
            b.push(Block::DbHere);
            if self.db.codex().is_some() {
                let n = self.db.recent_lines().len();
                let shown = n.min(self.db.recent.shown).min(usize::from(u16::MAX));
                b.extend((0..shown).map(|k| Block::DbEntry(k as u16)));
                b.extend((n > shown).then_some(Block::DbMore));
            }
            return b;
        }
        let keywords = self.db.tab == Tab::Keywords;
        if keywords {
            b.push(Block::DbAddress);
        }
        if !keywords || self.db.picking {
            b.extend([Block::DbFilter, Block::DbList]);
        }
        if self.db.codex().is_some() {
            b.push(Block::DbHead);
            let n = self.db.sections().len().min(usize::from(u8::MAX));
            b.extend((0..n).map(|i| Block::DbSection(i as u8)));
        }
        b
    }

    /// The volumes the page offers: those built.
    fn db_volumes(&self) -> Vec<Volume> {
        Volume::ALL.into_iter().filter(|&v| self.library.is_built(v)).collect()
    }

    pub(super) fn database_targets(&self, b: Block) -> Vec<Target> {
        match b {
            Block::DbTabs => Tab::ALL.map(Target::DbTab).to_vec(),
            Block::DbHeader => {
                let open = self.db.codex().map(Codex::servers).unwrap_or_default();
                let servers = (self.db.tab == Tab::Keywords).then_some(open.into_iter().map(Target::DbServer));
                self.db_volumes().into_iter().map(Target::DbVolume).chain(servers.into_iter().flatten()).collect()
            }
            Block::DbAddress => {
                Slot::ALL.map(Target::DbPick).into_iter().chain([Target::DbRandom, Target::DbStories]).collect()
            }
            Block::DbFilter if self.db.tab == Tab::Items => vec![Target::DbCategory, Target::DbSearch],
            Block::DbFilter => vec![Target::DbSearch],
            Block::DbList => vec![Target::DbList],
            Block::DbHere => {
                self.db.recent.here.as_ref().and_then(|h| h.spot).map(|_| Target::DbHere).into_iter().collect()
            }
            Block::DbEntry(k) => {
                let line = self.db.recent_lines().get(usize::from(k));
                line.and_then(|l| l.link).map(|_| Target::DbEntry(k)).into_iter().collect()
            }
            Block::DbMore => vec![Target::DbMore],
            Block::DbHead => self.db.console().map(|_| Target::DbCopy).into_iter().collect(),
            Block::DbSection(i) => {
                let links = self.db.section_links(usize::from(i));
                std::iter::once(Target::DbSection(i)).chain(links.map(view::link_target)).collect()
            }
            _ => vec![],
        }
    }

    /// The page opened: the volume shown before, else the first built.
    pub(super) fn open_database(&mut self) {
        if self.db.recent.tail.is_none() {
            self.db.recent.tail = Some(piney_events::journal::Tail::new(self.places.recent()));
        }
        let built = self.db_volumes();
        let v = self.db.volume.filter(|v| built.contains(v)).or_else(|| built.first().copied());
        if let Some(v) = v {
            self.db_show(v);
        }
    }

    pub(super) fn db_show(&mut self, v: Volume) {
        let disc = self.places.build().join(piney_data::pack::disc_name(v));
        self.db.show(v, disc);
    }

    /// A target of the page acted on.
    pub(super) fn db_activate(&mut self, t: Target, cx: &mut Context<Self>) {
        match t {
            Target::DbVolume(v) => self.db_show(v),
            Target::DbTab(tab) => {
                self.db.set_tab(tab);
                // Recent opens on the part played last.
                let newest = self.db.recent.newest_volume().filter(|v| self.library.is_built(*v));
                if let Some(v) = newest.filter(|_| tab == Tab::Recent) {
                    self.db_show(v);
                }
            }
            Target::DbHere => {
                if let Some(spot) = self.db.recent.here.as_ref().and_then(|h| h.spot) {
                    self.db_open_spot(spot);
                }
            }
            Target::DbEntry(k) => {
                let line = self.db.recent_lines().get(usize::from(k));
                match line.map(|l| (l.link, l.spot)) {
                    Some((_, Some(spot))) => self.db_open_spot(spot),
                    Some((Some(link), None)) => {
                        self.db.follow(link);
                        self.db_landed();
                    }
                    _ => {}
                }
            }
            Target::DbMore => self.db.recent.shown += recent::PAGE,
            Target::DbCategory => self.db.step_category(true),
            Target::DbServer(s) => self.db.set_server(s),
            Target::DbPick(slot) => self.db_pick(Browse::Words(slot)),
            Target::DbStories => self.db_pick(Browse::Stories),
            Target::DbRandom => self.db.random_address(),
            Target::DbList => {
                self.db.choose(self.db.selected);
                if self.db.tab == Tab::Keywords {
                    self.db_close_picker();
                }
            }
            Target::DbSearch => {}
            Target::DbSection(i) => self.db.toggle(usize::from(i)),
            Target::DbCopy => {
                if let Some((line, _)) = self.db.console() {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(line.clone()));
                    self.banner = banner(Tone::Good, format!("{line} is on the clipboard."));
                }
            }
            Target::DbLink(k) => {
                if let Some(&l) = self.db.links().get(usize::from(k)) {
                    self.db.follow(l);
                    self.db_close_picker();
                    self.db_landed();
                }
            }
            _ => {}
        }
    }

    /// The part being played, as far as the window knows: its own game's,
    /// else (the selector's, or a game found running) the journal's newest.
    pub(super) fn playing_volume(&self) -> Option<Volume> {
        match &self.game {
            Some(super::Game::Ours(p)) => p.volume.or_else(|| self.db.recent.newest_volume()),
            Some(super::Game::Elsewhere) => self.db.recent.newest_volume(),
            None => None,
        }
    }

    /// A place in an area opened on Keywords from the Recent tab.
    fn db_open_spot(&mut self, spot: recent::At) {
        self.db.open_spot(spot);
        self.db_landed();
    }

    /// A link followed: the focus on the new row's first place, the page
    /// at its top.
    pub(super) fn db_landed(&mut self) {
        let first = self.db.console().map_or(Target::DbSection(0), |_| Target::DbCopy);
        self.focus = Focus::On(first);
        self.scroll.scroll_to_item(0);
    }

    /// A position (or the story areas) picked: its list opens under the
    /// address, the focus in it; picked again, it closes.
    fn db_pick(&mut self, b: Browse) {
        if self.db.picking && self.db.browse == b {
            self.db_close_picker();
            return;
        }
        self.db.set_browse(b);
        self.focus = Focus::On(Target::DbList);
    }

    fn db_close_picker(&mut self) {
        if !self.db.picking {
            return;
        }
        self.db.picking = false;
        self.db.query.clear();
        let back = match self.db.browse {
            Browse::Words(s) => Target::DbPick(s),
            Browse::Stories => Target::DbStories,
        };
        if matches!(self.focus, Focus::On(Target::DbList | Target::DbSearch)) {
            self.focus = Focus::On(back);
        }
    }

    /// A press the page takes itself: the list's selection, the
    /// category's steps, B out of a picked list or a skill's detail;
    /// true when it was taken.
    pub(super) fn db_act(&mut self, t: Target, a: super::Action) -> bool {
        use super::Action as A;
        match (t, a) {
            (Target::DbSearch | Target::DbCategory, A::Down) => self.focus = Focus::On(Target::DbList),
            (Target::DbList, A::Up) if self.db.selected > 0 => self.db.move_by(-1),
            (Target::DbList, A::Down) if self.db.selected + 1 < self.db.rows().len() => self.db.move_by(1),
            (Target::DbList, A::Up) => self.focus = Focus::On(Target::DbSearch),
            (Target::DbCategory, A::Left | A::Right) => self.db.step_category(a == A::Right),
            (Target::DbList | Target::DbSearch, A::Back) if self.db.picking => self.db_close_picker(),
            _ => return false,
        }
        true
    }

    /// A key typed on the page: into the search box (Backspace takes the
    /// last letter back), the focus moved there; true when it was taken.
    pub(super) fn db_type(&mut self, key: &str, typed: Option<&str>) -> bool {
        let on_box = self.focus == Focus::On(Target::DbSearch);
        if key == "backspace" && on_box {
            self.db.query.pop();
            self.db.refilter();
            return true;
        }
        let Some(s) = typed.filter(|s| !s.is_empty() && s.chars().all(|c| !c.is_control())) else { return false };
        // Space chooses on a button; in the box it is a letter.
        if key == "space" && !on_box {
            return false;
        }
        self.db.query.push_str(s);
        self.db.refilter();
        self.focus = Focus::On(Target::DbSearch);
        true
    }

    /// Ctrl+V on the page: the clipboard's first line into the search box.
    pub(super) fn db_paste(&mut self, text: &str) {
        let line = text.lines().next().unwrap_or_default().trim();
        self.db.query.push_str(line);
        self.db.refilter();
        self.focus = Focus::On(Target::DbSearch);
    }
}

#[cfg(test)]
mod tests {
    use piney_codex::describe::Part;

    use super::*;

    fn loaded(v: Volume) -> Option<Database> {
        if !piney_data::store::work_tables(v).join("battle.bin").is_file() {
            return None;
        }
        let mut db = Database { volume: Some(v), ..Database::default() };
        db.loaded.insert(v, Ok(Codex::of(v)));
        db.refilter();
        Some(db)
    }

    /// The category and the search narrow the rows; the chosen row stays
    /// chosen while it is there; a search that finds nothing clears the
    /// detail.
    #[test]
    fn filtering_keeps_the_choice() {
        let Some(mut db) = loaded(Volume::Inf) else { return };
        let all = db.rows().len();
        assert!(all > 1000, "{all}");
        db.step_category(true);
        assert_eq!(db.category, Some(Category::ALL[0]));
        assert!(db.rows().iter().all(|r| matches!(r, Row::Item(i) if i.category == Category::ALL[0])));
        db.step_category(false);
        db.step_category(false);
        assert_eq!(db.category, Some(Category::ALL[15]));
        db.category = None;
        db.refilter();
        db.move_by(500);
        let chosen = db.chosen().map(|i| i.id).unwrap();
        db.query = chosen.to_string();
        db.refilter();
        assert_eq!(db.chosen().map(|i| i.id), Some(chosen));
        db.move_by(-10_000);
        assert_eq!(db.selected, 0);
        db.query = "no item is called this".into();
        db.refilter();
        assert!(db.nothing_found() && db.sections().is_empty() && db.console().is_none());
    }

    /// A link to another item chooses its row, clearing a search that
    /// hides it; a skill's link shows the skill with its own links; a
    /// folded section's links are no focus places.
    /// Another part keeps the chosen `CAT ID`, also when its reference is
    /// still being read (no rows for a moment).
    #[test]
    fn another_part_keeps_the_row() {
        let Some(mut db) = loaded(Volume::Inf) else { return };
        if !piney_data::store::work_tables(Volume::Mut).join("battle.bin").is_file() {
            return;
        }
        db.choose(23);
        let row = db.chosen_row();
        assert!(matches!(row, Some(Row::Item(_))));
        db.volume = Some(Volume::Mut);
        db.refilter();
        assert!(db.rows().is_empty());
        db.loaded.insert(Volume::Mut, Ok(Codex::of(Volume::Mut)));
        db.refilter();
        assert_eq!(db.chosen_row(), row);
        assert_eq!(db.selected, 23);
    }

    #[test]
    fn links_lead_to_rows_and_skills() {
        let Some(mut db) = loaded(Volume::Inf) else { return };
        let with_skill = db.codex().unwrap().items.iter().position(|i| match &i.detail {
            piney_codex::items::Detail::Equipment(e) => !e.skills.is_empty(),
            piney_codex::items::Detail::Item { skill, .. } => skill.is_some(),
        });
        db.selected = with_skill.unwrap();
        let item = db.chosen().unwrap().id;
        let skill = db.links().into_iter().find(|l| matches!(l, Link::Skill(_))).unwrap();
        db.follow(skill);
        assert_eq!(db.tab, Tab::Skills);
        assert_eq!(
            db.chosen_row().map(|r| Link::Skill(match r {
                Row::Skill(s) => s,
                _ => u16::MAX,
            })),
            Some(skill)
        );
        assert!(db.links().contains(&Link::Item(item)));
        db.follow(Link::Item(item));
        db.query = "no item is called this".into();
        db.refilter();
        assert!(db.rows().is_empty());
        db.follow(Link::Item(item));
        assert_eq!(db.chosen().map(|i| i.id), Some(item));
        assert!(db.query.is_empty());
        let before = db.links().len();
        let sections = db.sections();
        let i = sections.iter().position(|s| !s.links().is_empty()).unwrap();
        db.toggle(i);
        assert_eq!(db.links().len(), before - sections[i].links().len());
    }

    /// The address builder: picking a position lists its words, a word
    /// takes its place at once, a story area its address and server, the
    /// server filters the story areas, a random address is made, and the
    /// console line reads back as the address.
    #[test]
    fn keywords_make_areas() {
        let Some(mut db) = loaded(Volume::Inf) else { return };
        db.set_tab(Tab::Keywords);
        db.set_browse(Browse::Words(Slot::B));
        let c = db.codex().unwrap();
        assert!(db.rows().iter().all(|&r| matches!(r, Row::Word(id) if c.keywords.word(id).unwrap().slot == Slot::B)));
        db.choose(3);
        let Row::Word(id) = db.rows()[3] else { panic!() };
        assert_eq!(db.area().unwrap().words[1], id);
        db.set_browse(Browse::Stories);
        let on = |db: &Database, s: Server| {
            let c = db.codex().unwrap();
            db.rows().iter().all(|&r| {
                matches!(r, Row::Story(code) if c.keywords.stories.iter().any(|x| x.code == code && x.server == Some(s)))
            })
        };
        assert!(!db.rows().is_empty() && on(&db, Server::Delta));
        db.choose(0);
        let area = db.area().unwrap();
        let (story, words, mapped) = (area.story.unwrap(), area.words, area.field.is_some());
        assert_eq!(mapped, db.made.as_ref().unwrap().map.is_some());
        let (line, _) = db.console().unwrap();
        assert_eq!(db.codex().unwrap().keywords.parse_address(line.trim_start_matches("gate ")), Some(words));
        // The number and a word of the address, run together, find it.
        let word = db.codex().unwrap().keywords.word(words[2]).unwrap().text.plain();
        db.query = format!("{story}{}", word.split_whitespace().next().unwrap().to_lowercase());
        db.refilter();
        assert_eq!(db.rows().first(), Some(&Row::Story(story)), "{}", db.query);
        db.set_server(Server::Theta);
        db.set_browse(Browse::Stories);
        assert!(on(&db, Server::Theta));
        // Infection's gate never opens the Ω server: it is not offered.
        db.set_server(Server::Omega);
        assert_eq!(db.server, Server::Delta);
        assert_eq!(db.codex().unwrap().servers(), [Server::Delta, Server::Theta]);
        db.random_address();
        assert!(db.area().is_some());
        if let Some(l) = db.links().into_iter().find(|l| matches!(l, Link::Item(_))) {
            db.follow(l);
            assert_eq!(db.tab, Tab::Items);
        }
    }

    /// The Trades tab lists each trading PC and the random offers; a
    /// search by kind narrows it; an item's trader link opens the PC on
    /// the tab, and the PC's items lead back to Items.
    #[test]
    fn trades_list_the_town_pcs() {
        let Some(mut db) = loaded(Volume::Inf) else { return };
        db.set_tab(Tab::Trades);
        let n = db.codex().unwrap().traders.len();
        assert_eq!(db.rows().len(), n + 1);
        assert_eq!(db.rows().last(), Some(&Row::RandomOffers));
        db.query = "grunty".into();
        db.refilter();
        let c = db.codex().unwrap();
        assert!(!db.rows().is_empty());
        assert!(
            db.rows().iter().all(
                |&r| matches!(r, Row::Trader(id) if c.trader(id).unwrap().kind == piney_codex::trades::Kind::Grunty)
            )
        );
        db.query.clear();
        db.refilter();
        db.choose(db.rows().len() - 1);
        assert_eq!(db.sections().len(), 2);
        // An item offered by a PC links to the PC.
        let c = db.codex().unwrap();
        let t = c.traders.first().unwrap().id;
        let offered = c.items.iter().find(|i| {
            c.describe_sources(i.id)
                .iter()
                .flatten()
                .any(|p| matches!(p, piney_codex::Piece::Link(Link::Trader(x), _) if *x == t))
        });
        let item = offered.unwrap().id;
        db.follow(Link::Item(item));
        db.follow(Link::Trader(t));
        assert_eq!((db.tab, db.chosen_row()), (Tab::Trades, Some(Row::Trader(t))));
        assert!(db.links().contains(&Link::Item(item)));
    }

    /// The Recent tab reads the journal as the game writes it: the volume's
    /// rows, newest first, and where the party is; a floor's row opens its
    /// area on Keywords with that floor's column lit (another address puts
    /// it out), and a character's name opens Characters.
    #[test]
    fn recent_rows_open_their_rows() {
        use piney_events::{Event, Floor, Frame, Observer, Place, View};
        let Some(mut db) = loaded(Volume::Inf) else { return };
        let c = db.codex().unwrap();
        let (server, words) = c
            .keywords
            .stories
            .iter()
            .filter_map(|s| Some((s.server?, s.words?)))
            .find(|&(sv, w)| c.keywords.area(sv, w).is_some_and(|a| !a.lake() && a.floors >= 2))
            .unwrap();
        let path = std::env::temp_dir().join(format!("recent-{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut j = piney_events::journal::Journal::open(path.clone(), Volume::Inf);
        let view = View::new(Volume::Inf, None);
        let place = Place::Area { server, words, story: None };
        for (at, e) in [
            (1, Event::VolumeStarted { volume: Volume::Inf }),
            (2, Event::Entered { place, floor: Some(Floor { dungeon: 0, floor: 0 }) }),
            (3, Event::FloorChanged { floor: Floor { dungeon: 0, floor: 1 } }),
            (4, Event::Gave { member: 2, item: piney_events::Item { category: 10, id: 0 } }),
        ] {
            j.event(Frame(at), &e, &view);
            j.flush(Frame(at));
        }
        db.recent.tail = Some(piney_events::journal::Tail::new(path));
        db.set_tab(Tab::Recent);
        assert!(db.poll());
        let rows = db.recent_lines();
        assert_eq!(rows.len(), 4);
        assert!(rows[0].start);
        assert_eq!(rows[1].link, Some(Link::Item(ItemId { category: Category::ALL[10], id: 0 })));
        let spot = rows[2].spot.unwrap();
        assert_eq!(db.recent.here.as_ref().and_then(|h| h.spot), Some(spot));
        db.open_spot(spot);
        assert_eq!(db.tab, Tab::Keywords);
        assert_eq!(db.lit_column().as_deref(), Some("F2"));
        let enemies = db.sections().into_iter().find(|s| s.title == "Enemies").unwrap();
        assert!(matches!(&enemies.parts[0], Part::Table(t) if t.columns.iter().any(|c| c == "F2")));
        db.random_address();
        assert_eq!(db.lit_column(), None);
        db.follow(Link::Member(2));
        assert_eq!((db.tab, db.chosen_row()), (Tab::Members, Some(Row::Member(2))));
    }

    /// On every volume the Characters tab lists the story's PCs after the
    /// members, each telling where the events stand it; a link to one
    /// lands there; an item an event gives and a lake's area show the
    /// event and the Spring of Myst.
    #[test]
    fn story_pcs_events_and_the_spring() {
        for v in Volume::ALL {
            let Some(mut db) = loaded(v) else { continue };
            db.set_tab(Tab::Members);
            let pcs: Vec<u16> =
                db.rows().iter().filter_map(|r| if let Row::Pc(p) = *r { Some(p) } else { None }).collect();
            assert!(!pcs.is_empty(), "{v:?}");
            let first = db.rows().iter().position(|r| matches!(r, Row::Pc(_))).unwrap();
            assert!(db.rows()[..first].iter().all(|r| matches!(r, Row::Member(_))), "{v:?}");
            db.follow(Link::Pc(pcs[0]));
            assert_eq!((db.tab, db.chosen_row()), (Tab::Members, Some(Row::Pc(pcs[0]))));
            assert_eq!(db.sections().first().map(|s| s.title), Some("Where the story puts it"), "{v:?}");
            let c = db.codex().unwrap();
            let given = c.story.given[0].item;
            let spring = c.items.iter().map(|i| i.id).find(|&i| !c.spring_lines(i).is_empty()).unwrap();
            db.follow(Link::Item(given));
            let lines = |db: &Database, title: &str| {
                let s = db.sections().into_iter().find(|s| s.title == title);
                s.map(|s| {
                    s.parts
                        .iter()
                        .filter_map(|p| if let Part::Line(l) = p { Some(piney_codex::plain(l)) } else { None })
                        .collect::<Vec<_>>()
                })
            };
            let from = lines(&db, "Where it comes from").unwrap_or_default();
            assert!(from.iter().any(|l| l.contains("story event")), "{v:?}: {from:?}");
            db.follow(Link::Item(spring));
            assert!(lines(&db, "Spring of Myst").is_some_and(|l| !l.is_empty()), "{v:?}");
        }
    }

    #[test]
    fn a_bmp_of_a_square() {
        let b = bmp(&[[255, 0, 0]; 4], 2);
        assert_eq!(&b[..2], b"BM");
        // 4 x 4 pixels, rows of 12 bytes, top down.
        assert_eq!(b.len(), 54 + 4 * 12);
        assert_eq!(&b[54..57], &[0, 0, 255]);
    }
}
