//! A player's own values in the game's place. A group of tables read for a
//! volume with [`Edit`]s in use ([`use_edits`]) is gone through beside them,
//! step by step ([`crate::store::Reader::under`]): where one says something,
//! that stands instead of what the file has. A place is the group's name,
//! then the fields and rows down to a value (`battle.item_r.3.price`), and
//! `all` is every row of a list. A change that does not fit its place, or has
//! none, is told in the log and the game's value stays.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::volume::{PerVolume, Volume};
use crate::words::Step;

/// Every row, where a row's number stands.
const EVERY: &str = "all";
/// The row a row takes what it does not say from.
const LIKE: &str = "like";

/// What stands somewhere instead.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    Whole(i64),
    Fraction(f64),
    Switch(bool),
    /// A text; for a number `150%` of the game's, or `+20` or `-20` on it.
    Text(String),
}

/// The changes to a table and what is under it.
#[derive(Debug, Default)]
pub struct Edit {
    change: Option<Change>,
    below: BTreeMap<String, Edit>,
    /// How many rows there are of a list said whole.
    rows: Option<usize>,
    /// Which of the game's rows each row of the list is made like, once it is
    /// read.
    likes: OnceLock<Vec<usize>>,
}

#[derive(Debug)]
struct Change {
    said: Said,
    place: String,
    /// The file it is from.
    from: String,
    used: AtomicBool,
    told: AtomicBool,
}

impl Edit {
    /// What is under it by a field's name, a row's number or `all`.
    pub fn at(&mut self, key: &str) -> &mut Edit {
        self.below.entry(key.into()).or_default()
    }

    /// `said` stands here, at `place`, by the file `from`, over anything an
    /// earlier one said.
    pub fn set(&mut self, said: Said, place: String, from: String) {
        self.change = Some(Change { said, place, from, used: AtomicBool::new(false), told: AtomicBool::new(false) });
    }

    /// A list of `n` rows and no others stands here.
    pub fn whole(&mut self, n: usize) {
        self.below.clear();
        self.rows = Some(n);
    }

    pub fn is_empty(&self) -> bool {
        self.change.is_none() && self.below.is_empty() && self.rows.is_none()
    }

    /// What nothing was found for in `whose`, told.
    fn tell_unused(&self, whose: &str) {
        if let Some(c) = self.change.as_ref().filter(|c| !c.used.load(Ordering::Relaxed)) {
            c.tell(&format!("{whose} has nothing at this place"));
        }
        self.below.values().for_each(|e| e.tell_unused(whose));
    }
}

impl Change {
    fn tell(&self, why: &str) {
        self.used.store(true, Ordering::Relaxed);
        if !self.told.swap(true, Ordering::Relaxed) {
            tracing::warn!("{}: {}: {why}", self.from, self.place);
        }
    }
}

/// The changes in use, by volume.
static EDITS: Mutex<PerVolume<Option<&'static Edit>>> = Mutex::new(PerVolume::new([const { None }; 8]));

/// `edit`, by the groups' names, for what is read of volume `v` from here on:
/// a table already read keeps what it has.
pub fn use_edits(v: Volume, edit: Edit) {
    EDITS.lock().unwrap()[v] = (!edit.is_empty()).then(|| &*Box::leak(Box::new(edit)));
}

/// The changes in use for volume `v`.
pub(crate) fn of(v: Volume) -> Option<&'static Edit> {
    EDITS.lock().unwrap()[v]
}

/// Which of the game's rows each row of `list` in `group` is made like, for a
/// list of volume `v` with changes in use that has been read; empty for any
/// other, whose rows are the game's own.
pub fn made_like(v: Volume, group: &str, list: &str) -> &'static [usize] {
    let at = |e: &'static Edit| e.below.get(group)?.below.get(list)?.likes.get();
    of(v).and_then(at).map_or(&[], Vec::as_slice)
}

/// The changes at the place being read, the closest first: a row's own go
/// before those for every row.
#[derive(Clone, Debug, Default)]
pub(crate) struct Here(Vec<&'static Edit>);

impl Here {
    pub fn all(edit: Option<&'static Edit>) -> Here {
        Here(edit.into_iter().collect())
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Those one step on.
    pub fn below(&self, step: Step) -> Here {
        if self.0.is_empty() {
            return Here::default();
        }
        let own = match step {
            Step::Name(name) => self.0.iter().filter_map(|e| e.below.get(name)).collect(),
            Step::Row(i) => {
                let row = i.to_string();
                let keys = [row.as_str(), EVERY];
                self.0.iter().flat_map(|e| keys.into_iter().filter_map(|k| e.below.get(k))).collect()
            }
        };
        Here(own)
    }

    /// `own`, or what stands instead by `take`, which says what it wants
    /// where it cannot take it.
    pub fn change<T>(&self, own: T, take: impl FnOnce(&T, &Said) -> Result<T, String>) -> T {
        let Some(c) = self.0.iter().find_map(|e| e.change.as_ref()) else { return own };
        c.used.store(true, Ordering::Relaxed);
        match take(&own, &c.said) {
            Ok(v) => v,
            Err(wants) => {
                c.tell(&wants);
                own
            }
        }
    }

    /// How many rows a list of `n` has: as many as it is said to be made of,
    /// or its own and those said to follow on them.
    pub fn rows(&self, n: usize) -> usize {
        let said = |i: &usize| self.0.iter().any(|e| e.below.contains_key(&i.to_string()));
        self.0.iter().find_map(|e| e.rows).unwrap_or_else(|| n + (n..).take_while(said).count())
    }

    /// The rows of a list that has to have its `n`, and whoever says another
    /// number told.
    pub fn tell_fixed(&self, n: usize) -> usize {
        for e in self.0.iter().filter(|_| self.rows(n) != n) {
            if let Some(c) = e.first() {
                c.tell(&format!("the list keeps its {n} rows"));
            }
        }
        n
    }

    /// The row of a list of `n` that row `i` takes what is not said from: the
    /// one it names, its own, or for a new one the last.
    pub fn like(&self, i: usize, n: usize) -> usize {
        let named = self.below(Step::Row(i)).0.iter().find_map(|e| e.below.get(LIKE)?.change.as_ref());
        let last = n.saturating_sub(1);
        let Some(c) = named else { return i.min(last) };
        c.used.store(true, Ordering::Relaxed);
        match c.said {
            Said::Whole(k) if usize::try_from(k).is_ok_and(|k| k < n) => k as usize,
            _ => {
                c.tell(&format!("wants the number of a row, 0 to {last}"));
                i.min(last)
            }
        }
    }

    /// The list has these rows, each made like that one of its own.
    pub fn made(&self, likes: &[usize]) {
        for e in &self.0 {
            e.likes.get_or_init(|| likes.to_vec());
        }
    }

    /// A list with nothing in it to make rows like.
    pub fn tell_empty(&self) {
        for c in self.0.iter().flat_map(|e| e.below.values()).filter_map(Edit::first) {
            c.tell("the game's list is empty, and there is no row to make one like");
        }
    }

    /// What was said and is at no place, in `whose`.
    pub fn tell_unused(&self, whose: &str) {
        self.0.iter().for_each(|e| e.tell_unused(whose));
    }
}

impl Edit {
    fn first(&self) -> Option<&Change> {
        self.change.as_ref().or_else(|| self.below.values().find_map(Edit::first))
    }
}

/// `own` as `150%`, `+20` or `-20` make it.
pub(crate) fn relative(own: f64, text: &str) -> Option<f64> {
    let text = text.trim();
    if let Some(percent) = text.strip_suffix('%') {
        return percent.trim().parse::<f64>().ok().map(|p| own * p / 100.0);
    }
    text.starts_with(['+', '-']).then(|| text.parse::<f64>().ok())?.map(|n| own + n)
}

/// A table as it was read, by its places: for whoever writes it down, or asks
/// for a piece of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Node {
    /// Nothing, where there could be something.
    #[default]
    Nothing,
    Whole(i64),
    Fraction(f32),
    Switch(bool),
    Text(&'static str),
    /// One of several names.
    Name(&'static str),
    /// Fields by their names, or a list's rows.
    Under(Vec<(Step, Node)>),
}

impl Node {
    pub(crate) fn put(&mut self, step: Step, node: Node) {
        if let Node::Under(all) = self {
            all.push((step, node));
        } else {
            *self = Node::Under(vec![(step, node)]);
        }
    }

    /// What is under it by a field's name or a row's number.
    pub fn at(&self, key: &str) -> Option<&Node> {
        let Node::Under(all) = self else { return None };
        // A list's rows stand in order.
        if let Some((Step::Row(i), node)) = key.parse().ok().and_then(|i: usize| all.get(i))
            && i.to_string() == key
        {
            return Some(node);
        }
        all.iter().find(|(step, _)| step.is(key)).map(|(_, node)| node)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Load, Reader, Store, has_tables, seen, to_bytes};
    use crate::tables::NAMES;

    #[derive(Clone, Copy, Debug, PartialEq, Load, Store)]
    #[store(name)]
    enum Job {
        Blade,
        Wave,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Load, Store)]
    #[store(u8)]
    enum Way {
        North,
        South = 4,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Load, Store)]
    #[store(u8)]
    enum Put {
        Nowhere,
        At(&'static str, i16),
        By { row: u8 },
    }

    #[derive(Clone, Copy, Debug, PartialEq, Load, Store)]
    struct Exits(u8);

    #[derive(Clone, Debug, PartialEq, Load, Store)]
    struct Foe {
        name: &'static str,
        hp: i16,
        bits: u32,
        weight: f32,
        boss: bool,
        job: Job,
        way: Way,
        put: Put,
        exits: Exits,
        words: [i8; 3],
        drops: &'static [(i32, u8)],
        mate: Option<i32>,
    }

    #[derive(Clone, Debug, PartialEq, Load, Store)]
    struct Foes {
        #[store(fixed)]
        chances: &'static [u8],
        foes: &'static [Foe],
        none: &'static [i32],
        after: u16,
    }

    const FOE: Foe = Foe {
        name: "Goblin",
        hp: 100,
        bits: 0x3f80_0000,
        weight: 1.5,
        boss: false,
        job: Job::Blade,
        way: Way::North,
        put: Put::At("DMY", 3),
        exits: Exits(3),
        words: [1, 2, 3],
        drops: &[(10, 1), (20, 2)],
        mate: Some(1),
    };

    fn foes() -> Foes {
        let two = Foe { name: "Wolf", hp: 30_000, put: Put::By { row: 2 }, mate: None, ..FOE };
        Foes { chances: &[10, 20, 30], foes: vec![FOE, two].leak(), none: &[], after: 0xbeef }
    }

    /// Changes by their places, `group.a.b`, given as they would be read.
    fn with(all: &[(&str, Said)]) -> Foes {
        let mut root = Edit::default();
        for (place, said) in all {
            let at = place.split('.').fold(root.at("foes"), |e, key| e.at(key));
            at.set(said.clone(), format!("foes.{place}"), "t.toml".into());
        }
        read(root)
    }

    fn read(root: Edit) -> Foes {
        let bytes: &'static [u8] = to_bytes(&foes()).leak();
        let mut r = Reader::new(bytes, "a test").with_edits("foes", Some(Box::leak(Box::new(root))));
        let read = Foes::load(&mut r).unwrap();
        assert!(r.done());
        read
    }

    fn text(s: &str) -> Said {
        Said::Text(s.into())
    }

    #[test]
    fn each_kind_of_value_is_changed() {
        assert_eq!(with(&[]), foes());
        let f = with(&[
            ("foes.0.name", text("Ogre")),
            ("foes.0.hp", Said::Whole(250)),
            ("foes.0.bits", Said::Fraction(2.0)),
            ("foes.0.weight", Said::Whole(3)),
            ("foes.0.boss", Said::Switch(true)),
            ("foes.0.job", text("Wave")),
            ("foes.0.way", text("South")),
            ("foes.0.put.0", text("DMY_2")),
            ("foes.0.put.1", Said::Whole(-3)),
            ("foes.0.exits", Said::Whole(12)),
            ("foes.0.words.1", Said::Whole(-9)),
            ("foes.0.drops.1.0", Said::Whole(77)),
            ("foes.0.mate", Said::Whole(8)),
            ("foes.1.put.row", Said::Whole(200)),
            ("after", Said::Whole(5)),
        ]);
        let want = Foe {
            name: "Ogre",
            hp: 250,
            bits: 0x4000_0000,
            weight: 3.0,
            boss: true,
            job: Job::Wave,
            way: Way::South,
            put: Put::At("DMY_2", -3),
            exits: Exits(12),
            words: [1, -9, 3],
            drops: &[(10, 1), (77, 2)],
            mate: Some(8),
        };
        assert_eq!((&f.foes[0], f.after), (&want, 5));
        assert_eq!(f.foes[1], Foe { put: Put::By { row: 200 }, ..foes().foes[1].clone() });
    }

    /// A change that does not fit leaves the game's value, and the rest are
    /// made.
    #[test]
    fn what_does_not_fit_is_left() {
        let f = with(&[
            ("foes.0.name", Said::Whole(1)),
            ("foes.0.hp", Said::Whole(40_000)),
            ("foes.0.bits", Said::Whole(-1)),
            ("foes.0.weight", text("heavy")),
            ("foes.0.boss", Said::Whole(1)),
            ("foes.0.job", text("Dancer")),
            ("foes.0.way", Said::Whole(4)),
            ("foes.0.put.kind", text("Nowhere")),
            ("foes.0.words.3", Said::Whole(1)),
            ("foes.0.drops", Said::Whole(1)),
            ("foes.1.name", text("\u{1f43a}")),
            ("foes.1.mate", Said::Whole(1)),
            ("none.0", Said::Whole(1)),
            ("foes.7.hp", Said::Whole(1)),
            ("nothing", Said::Whole(1)),
            ("after", Said::Whole(6)),
        ]);
        assert_eq!(f, Foes { after: 6, ..foes() });
    }

    /// `all` is every row, a row's own change goes before it, and a number may
    /// be a share of the game's or so much more.
    #[test]
    fn every_row_and_by_how_much() {
        let f = with(&[
            ("foes.all.hp", text("150%")),
            ("foes.all.weight", text("-0.5")),
            ("foes.all.drops.all.1", text("+3")),
            ("foes.0.drops.all.1", text("200%")),
            ("foes.0.drops.1.1", Said::Whole(9)),
        ]);
        assert_eq!((f.foes[0].hp, f.foes[1].hp), (150, i16::MAX));
        assert_eq!((f.foes[0].weight, f.foes[1].weight), (1.0, 1.0));
        assert_eq!((f.foes[0].drops, f.foes[1].drops), (&[(10, 2), (20, 9)][..], &[(10, 4), (20, 5)][..]));
    }

    /// Rows past the last follow on them, each like the last or the row it
    /// names; a list said whole has the rows it is given and no more.
    #[test]
    fn a_list_grows_and_shrinks() {
        let f = with(&[
            ("foes.2.hp", Said::Whole(5)),
            ("foes.3.like", Said::Whole(0)),
            ("foes.0.name", text("Ogre")),
            ("foes.5.hp", Said::Whole(5)),
            ("after", Said::Whole(7)),
        ]);
        assert_eq!((f.foes.len(), f.after), (4, 7));
        assert_eq!(f.foes[2], Foe { hp: 5, ..foes().foes[1].clone() });
        // Like the game's row, not as the mod has made it.
        assert_eq!(f.foes[3], FOE);

        let mut root = Edit::default();
        let drops = root.at("foes").at("foes").at("0").at("drops");
        drops.at("1").at("0").set(Said::Whole(1), "x".into(), "t.toml".into());
        drops.whole(3);
        for (i, n) in [(0, 5), (2, 6)] {
            drops.at(&i.to_string()).at("0").set(Said::Whole(n), "x".into(), "t.toml".into());
        }
        root.at("foes").at("foes").at("1").at("drops").whole(0);
        let f = read(root);
        assert_eq!((f.foes[0].drops, f.foes[1].drops), (&[(5, 1), (20, 2), (6, 2)][..], &[][..]));
    }

    /// A list the port takes as so many rows has its rows changed and no more
    /// or fewer of them; the lists after it are as ever.
    #[test]
    fn a_fixed_list_keeps_its_length() {
        let mut root = Edit::default();
        let chances = root.at("foes").at("chances");
        chances.whole(5);
        for i in 0..5 {
            chances.at(&i.to_string()).set(Said::Whole(i), "x".into(), "t.toml".into());
        }
        root.at("foes").at("foes").whole(1);
        let f = read(root);
        assert_eq!((f.chances, f.foes.len()), (&[0, 1, 2][..], 1));
        let mut root = Edit::default();
        root.at("foes").at("chances").whole(1);
        root.at("foes").at("chances").at("0").set(Said::Whole(9), "x".into(), "t.toml".into());
        assert_eq!(read(root).chances, [9, 20, 30]);
        let mut root = Edit::default();
        root.at("foes").at("chances").whole(0);
        assert_eq!(read(root).chances, [10, 20, 30]);
    }

    /// Every group of every disc by its places: each value is one that said at
    /// its place again leaves the table as it is, and one of each kind is
    /// where the reference pages have it.
    #[test]
    fn the_discs_tables_by_their_places() {
        fn say(node: &Node, edit: &mut Edit) {
            let said = match node {
                Node::Nothing => return,
                Node::Under(all) => return all.iter().for_each(|(step, n)| say(n, edit.at(&step.to_string()))),
                Node::Whole(n) => Said::Whole(*n),
                Node::Fraction(n) => Said::Fraction((*n).into()),
                Node::Switch(on) => Said::Switch(*on),
                Node::Text(t) | Node::Name(t) => text(t),
            };
            edit.set(said, String::new(), String::new());
        }
        for v in [Volume::Inf, Volume::QuaJp].into_iter().filter(|&v| has_tables(v)) {
            let whole: Vec<Node> = NAMES.iter().map(|n| seen(v, n, false).unwrap().unwrap()).collect();
            let mut root = Edit::default();
            for (name, node) in NAMES.iter().zip(&whole) {
                assert!(matches!(node, Node::Under(all) if !all.is_empty()), "{v}: {name}");
                say(node, root.at(name));
            }
            use_edits(v, root);
            for (name, node) in NAMES.iter().zip(&whole) {
                assert!(seen(v, name, true).unwrap().unwrap() == *node, "{v}: {name}");
            }
            use_edits(v, Edit::default());
        }
        assert!(seen(Volume::Inf, "no_such", false).is_none());
    }
}
