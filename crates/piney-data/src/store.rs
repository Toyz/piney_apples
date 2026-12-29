//! The port's tables, from the build (`plans/build-data.md`): each generator
//! group's values for a volume are a file, `PINEY/TABLES/<group>.bin`, in the
//! disc registered for the volume ([`use_disc`]; an image's in
//! [`crate::home::image_data`]), or for the tools and the checks in
//! `work/data/<volume>/TABLES/`. Each group's type is a [`Table`], read
//! once a run and handed out as `&'static` references. A program opening a
//! disc reads every group first ([`preload`]) and says what is wrong with
//! it; `of(volume)` then cannot fail. The format is the types' own ([`Load`], and [`Store`] on the
//! generator's side, both derived so they keep one field order),
//! little-endian: numbers as they are, `f32` as bits, text and slices a u32
//! count first, `Option` a u8 tag, a struct field by field, an enum by its
//! tag or name. What a player reads can come out in a mod's words
//! ([`crate::words`]), and any value as a mod has it ([`crate::edits`]).

use std::any::Any;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use crate::edits::{self, Here, Node, Said};
use crate::le::Le;
use crate::tables::made::MADE;
use crate::tables::{GROUPS, NAMES, sjis};
use crate::volume::{PerVolume, Volume, fnv1a64};
use crate::words::{self, Place, Room, Shown, Step, Words};
use crate::{Error, Result, format_err};

/// Where a group's file lives on a disc, under `PINEY/`.
pub const TABLES_DIR: &str = "PINEY/TABLES";

/// A type read out of a group's file; `#[derive(Load)]` reads a struct's
/// fields in declaration order.
pub trait Load: Sized {
    fn load(r: &mut Reader) -> Result<Self>;
}

/// What [`Load`] reads, written: the generator's side of a group's file.
/// `#[derive(Store)]` writes the fields in the order `#[derive(Load)]`
/// reads them.
pub trait Store {
    fn store(&self, out: &mut Vec<u8>);
}

pub use piney_derive::{Load, Store};

/// A value's bytes as [`Store`] writes them.
pub fn to_bytes<T: Store + ?Sized>(value: &T) -> Vec<u8> {
    let mut out = Vec::new();
    value.store(&mut out);
    out
}

/// A volume's tables as one number, each group's file given by its name;
/// None when one is missing. The number of what `piney-gen` makes of each
/// disc is [`MADE`], and tables of another are another version's.
pub fn digest(mut file: impl FnMut(&str) -> Option<Vec<u8>>) -> Option<u64> {
    let mut all = Vec::with_capacity(8 * GROUPS);
    for name in NAMES {
        all.extend(fnv1a64(&file(name)?).to_le_bytes());
    }
    Some(fnv1a64(&all))
}

/// A group's bytes, kept for the run (the `&'static` text and slices the
/// values hold point into them or are made from them once).
#[derive(Clone)]
pub struct Reader {
    buf: &'static [u8],
    at: usize,
    what: String,
    /// The words the texts are said in, and where the next one is.
    words: Option<Arc<dyn Words>>,
    place: Place,
    /// What a mod says at the place being read and below it.
    here: Here,
    /// The list read next has the rows it has, whatever a mod says.
    fixed: bool,
    /// What was read, for [`seen`]: the places on the way down, the one being
    /// read last.
    seen: Option<Vec<Node>>,
}

impl Reader {
    pub fn new(buf: &'static [u8], what: impl Into<String>) -> Reader {
        Reader {
            buf,
            at: 0,
            what: what.into(),
            words: None,
            place: Place::default(),
            here: Here::default(),
            fixed: false,
            seen: None,
        }
    }

    /// The group `name`'s texts said in `words`.
    pub fn in_words(mut self, name: &'static str, words: Option<Arc<dyn Words>>) -> Reader {
        self.words = words;
        self.place = Place(vec![Step::Name(name)]);
        self
    }

    /// The group `name` with a mod's changes, `edit` by the groups' names.
    pub(crate) fn with_edits(mut self, name: &'static str, edit: Option<&'static edits::Edit>) -> Reader {
        self.here = Here::all(edit).below(Step::Name(name));
        self
    }

    /// What `read` reads, one step on: `#[derive(Load)]` names each field.
    pub fn under<T>(&mut self, step: Step, read: impl FnOnce(&mut Reader) -> T) -> T {
        if self.words.is_none() {
            return self.part(step, read);
        }
        self.place.0.push(step);
        let value = self.part(step, read);
        self.place.0.pop();
        value
    }

    /// The same for a part without a name of its own, which a text's place
    /// passes over.
    pub fn part<T>(&mut self, step: Step, read: impl FnOnce(&mut Reader) -> T) -> T {
        if self.here.is_empty() && self.seen.is_none() {
            return read(self);
        }
        let below = self.here.below(step);
        let here = std::mem::replace(&mut self.here, below);
        if let Some(seen) = &mut self.seen {
            seen.push(Node::Nothing);
        }
        let value = read(self);
        if let Some(seen) = &mut self.seen
            && let Some(node) = seen.pop()
            && let Some(up) = seen.last_mut()
        {
            up.put(step, node);
        }
        self.here = here;
        value
    }

    /// `own`, just read, or what a mod has there; `take` as
    /// [`Here::change`] wants it.
    fn value<T: Copy>(
        &mut self,
        own: T,
        node: impl FnOnce(T) -> Node,
        take: impl FnOnce(&T, &Said) -> std::result::Result<T, String>,
    ) -> T {
        let v = if self.here.is_empty() { own } else { self.here.change(own, take) };
        self.see(|| node(v));
        v
    }

    fn see(&mut self, node: impl FnOnce() -> Node) {
        if let Some(at) = self.seen.as_mut().and_then(|s| s.last_mut()) {
            *at = node();
        }
    }

    /// An enum's variant by its tag in `names`, or the one a mod names: for
    /// the derive, of an enum whose variants hold nothing.
    pub fn variant(&mut self, tag: u64, names: &[(&'static str, u64)]) -> u64 {
        let name = |tag: u64| names.iter().find(|n| n.1 == tag).map_or(Node::Nothing, |n| Node::Name(n.0));
        self.value(tag, name, |_, said| {
            let named = names.iter().find(|n| matches!(said, Said::Text(t) if t == n.0));
            named.map(|n| n.1).ok_or_else(|| {
                let all: Vec<&str> = names.iter().map(|n| n.0).collect();
                format!("wants one of {}", all.join(", "))
            })
        })
    }

    /// The variant of an enum whose variants hold something, which stays the
    /// one it is.
    pub fn kind(&mut self, name: &'static str) {
        self.see(|| Node::Under(vec![(Step::Name("kind"), Node::Name(name))]));
        if !self.here.is_empty() {
            self.here.below(Step::Name("kind")).change((), |_, said| match said {
                Said::Text(t) if t == name => Ok(()),
                _ => Err(format!("stays {name}")),
            });
        }
    }

    /// The list about to be read is one the port takes as so many rows: for
    /// the derive, of a field marked `fixed`.
    pub fn fixed(&mut self) {
        self.fixed = true;
    }

    /// A number as the file has it, whatever a mod says: a count, a tag.
    pub fn plain<T: Load>(&mut self) -> Result<T> {
        let here = std::mem::take(&mut self.here);
        let seen = self.seen.take();
        let own = T::load(self);
        (self.here, self.seen) = (here, seen);
        own
    }

    /// A marked field's value in the words in use.
    pub fn say<T: Shown>(&mut self, value: T, room: Room) -> T {
        if self.words.is_some() { value.said(self, room) } else { value }
    }

    /// The answer of the words in use to `text`; none to an empty one.
    pub(crate) fn ask(&self, room: Room, text: &str) -> Option<String> {
        let words = self.words.as_ref()?;
        if text.trim().is_empty() { None } else { words.say(&self.place, room, text) }
    }

    fn take(&mut self, n: usize) -> Result<&'static [u8]> {
        let Some(b) = self.buf.get(self.at..).and_then(|b| b.get(..n)) else {
            return format_err(format!("{}: {} bytes, at {} wanting {n} more", self.what, self.buf.len(), self.at));
        };
        self.at += n;
        Ok(b)
    }

    fn count(&mut self) -> Result<usize> {
        Ok(self.plain::<u32>()? as usize)
    }

    /// A list of `n` rows a mod says something of: each read from the row it
    /// is like, which may be another's, and as many as there are to be.
    fn changed_rows<T: Load>(&mut self, n: usize, fixed: bool) -> Result<Vec<T>> {
        let here = std::mem::take(&mut self.here);
        let mut starts = Vec::new();
        for _ in 0..n {
            starts.push(self.at);
            self.plain::<T>()?;
        }
        self.here = here;
        let end = self.at;
        if n == 0 {
            self.here.tell_empty();
            return Ok(Vec::new());
        }
        let now = if fixed { self.here.tell_fixed(n) } else { self.here.rows(n) };
        let likes: Vec<usize> = (0..now).map(|i| self.here.like(i, n)).collect();
        self.here.made(&likes, n);
        let rows = likes.into_iter().enumerate().map(|(i, like)| {
            self.at = starts[like];
            self.under(Step::Row(i), T::load)
        });
        let rows = rows.collect();
        self.at = end;
        rows
    }

    /// The whole file read.
    pub fn done(&self) -> bool {
        self.at == self.buf.len()
    }

    /// A tag no variant of `ty` has: the file is not the one its type reads.
    pub fn bad(&self, ty: &str, tag: impl std::fmt::Display) -> Error {
        Error::Format(format!("{}: no {ty} tagged {tag} (at {})", self.what, self.at))
    }

    /// `k` as an index into a list of `n` that the file names it from.
    pub(crate) fn index(&self, list: &str, k: u32, n: usize) -> Result<()> {
        if (k as usize) < n { Ok(()) } else { format_err(format!("{}: {list} has no {k}, only {n}", self.what)) }
    }
}

macro_rules! load_num {
    ($($t:ty),*) => {$(
        impl Load for $t {
            fn load(r: &mut Reader) -> Result<Self> {
                let own: $t = r.take(size_of::<$t>())?.read_le(0);
                Ok(r.value(own, |n| Node::Whole(n as i64), |own, said| {
                    let wants = || format!("wants a whole number, {} to {}", <$t>::MIN, <$t>::MAX);
                    match said {
                        Said::Whole(n) => <$t>::try_from(*n).map_err(|_| wants()),
                        // Some fractions are kept as their bits.
                        Said::Fraction(n) if size_of::<$t>() == 4 => Ok((*n as f32).to_bits() as $t),
                        // As far as the type goes, as `as` does it.
                        Said::Text(t) => edits::relative(*own as f64, t).map(|n| n.round() as $t).ok_or_else(wants),
                        _ => Err(wants()),
                    }
                }))
            }
        }
    )*};
}
load_num!(u8, i8, u16, i16, u32, i32, u64, i64);

macro_rules! store_num {
    ($($t:ty),*) => {$(
        impl Store for $t {
            fn store(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_le_bytes());
            }
        }
    )*};
}
store_num!(u8, i8, u16, i16, u32, i32, u64, i64);

impl Store for f32 {
    fn store(&self, out: &mut Vec<u8>) {
        self.to_bits().store(out);
    }
}

impl Store for bool {
    fn store(&self, out: &mut Vec<u8>) {
        u8::from(*self).store(out);
    }
}

/// A count before a text's bytes or a slice's items.
fn store_count(n: usize, out: &mut Vec<u8>) {
    u32::try_from(n).expect("a count past u32").store(out);
}

impl Store for str {
    fn store(&self, out: &mut Vec<u8>) {
        store_count(self.len(), out);
        out.extend_from_slice(self.as_bytes());
    }
}

impl Store for String {
    fn store(&self, out: &mut Vec<u8>) {
        self.as_str().store(out);
    }
}

impl<T: Store> Store for [T] {
    fn store(&self, out: &mut Vec<u8>) {
        store_count(self.len(), out);
        self.iter().for_each(|x| x.store(out));
    }
}

impl<T: Store> Store for Vec<T> {
    fn store(&self, out: &mut Vec<u8>) {
        self.as_slice().store(out);
    }
}

impl<T: Store, const N: usize> Store for [T; N] {
    fn store(&self, out: &mut Vec<u8>) {
        self.iter().for_each(|x| x.store(out));
    }
}

impl<T: Store> Store for Option<T> {
    fn store(&self, out: &mut Vec<u8>) {
        match self {
            None => 0u8.store(out),
            Some(x) => {
                1u8.store(out);
                x.store(out);
            }
        }
    }
}

impl<T: Store + ?Sized> Store for &T {
    fn store(&self, out: &mut Vec<u8>) {
        (**self).store(out);
    }
}

macro_rules! tuple {
    ($($t:ident $i:tt),*) => {
        impl<$($t: Load),*> Load for ($($t,)*) {
            fn load(r: &mut Reader) -> Result<Self> {
                Ok(($(r.part(Step::Row($i), $t::load)?,)*))
            }
        }
        impl<$($t: Store),*> Store for ($($t,)*) {
            fn store(&self, out: &mut Vec<u8>) {
                $(self.$i.store(out);)*
            }
        }
    };
}
tuple!(A 0, B 1);
tuple!(A 0, B 1, C 2);

impl Load for f32 {
    fn load(r: &mut Reader) -> Result<Self> {
        let own = f32::from_bits(r.plain::<u32>()?);
        Ok(r.value(own, Node::Fraction, |own, said| match said {
            Said::Whole(n) => Ok(*n as f32),
            Said::Fraction(n) => Ok(*n as f32),
            Said::Text(t) if let Some(n) = edits::relative(f64::from(*own), t) => Ok(n as f32),
            _ => Err("wants a number".into()),
        }))
    }
}

impl Load for bool {
    fn load(r: &mut Reader) -> Result<Self> {
        let own = r.plain::<u8>()? != 0;
        Ok(r.value(own, Node::Switch, |_, said| match said {
            Said::Switch(on) => Ok(*on),
            _ => Err("wants true or false".into()),
        }))
    }
}

impl Load for &'static str {
    fn load(r: &mut Reader) -> Result<Self> {
        let n = r.count()?;
        let text = r.take(n)?;
        let own = std::str::from_utf8(text).map_err(|e| Error::Format(format!("{}: text not UTF-8: {e}", r.what)))?;
        Ok(r.value(own, Node::Text, |_, said| match said {
            Said::Text(t) if sjis::has(t) => Ok(&*t.clone().leak()),
            Said::Text(_) => Err("has a letter the game cannot write".into()),
            _ => Err("wants a text".into()),
        }))
    }
}

impl<T: Load + 'static> Load for &'static [T] {
    fn load(r: &mut Reader) -> Result<Self> {
        let fixed = std::mem::take(&mut r.fixed);
        let n = r.count()?;
        r.see(|| Node::Under(Vec::new()));
        let v = if r.here.is_empty() {
            (0..n).map(|i| r.under(Step::Row(i), T::load)).collect::<Result<Vec<T>>>()?
        } else {
            r.changed_rows(n, fixed)?
        };
        Ok(Box::leak(v.into_boxed_slice()))
    }
}

impl<T: Load, const N: usize> Load for [T; N] {
    fn load(r: &mut Reader) -> Result<Self> {
        let v = (0..N).map(|i| r.under(Step::Row(i), T::load)).collect::<Result<Vec<T>>>()?;
        v.try_into().map_err(|v: Vec<T>| r.bad("array", v.len()))
    }
}

impl<T: Load> Load for Option<T> {
    fn load(r: &mut Reader) -> Result<Self> {
        Ok(match r.plain::<u8>()? {
            0 => None,
            _ => Some(T::load(r)?),
        })
    }
}

/// Where each volume's port data comes from, once the game says.
static DISCS: Mutex<PerVolume<Option<PathBuf>>> = Mutex::new(PerVolume::new([const { None }; 8]));

/// A group's values once read.
type Values = OnceLock<&'static (dyn Any + Send + Sync)>;

/// A group of one volume: its values, and the turn of the thread reading
/// them (a failed read leaves them unread, to be tried again).
struct Slot {
    values: Values,
    reading: Mutex<()>,
}

/// A group's slots: one per volume and one for [`Table::shared`]'s values.
struct Slots {
    each: PerVolume<Slot>,
    shared: Values,
}

/// Each group's slots by [`Table::ID`]. Each slot reads its group once
/// however many threads ask, and a read once made is one atomic load.
static SLOTS: [Slots; GROUPS] = [const {
    Slots {
        each: PerVolume::new([const { Slot { values: OnceLock::new(), reading: Mutex::new(()) } }; 8]),
        shared: OnceLock::new(),
    }
}; GROUPS];

/// A group of tables: one file per volume under [`TABLES_DIR`], read once a
/// run. The generated groups and the hand-written ones (`field`, `dungeon`,
/// `sound`, `area`, `statics`, the audio's `setbl`) alike.
pub trait Table: Load + Send + Sync + 'static {
    /// The group's place in [`tables::id`](crate::tables::id), which names
    /// its file (`tables::NAMES`).
    const ID: usize;

    /// Volume `v`'s values. After [`preload`] this cannot fail; without it,
    /// it panics where [`Table::try_of`] is an error.
    fn of(v: Volume) -> &'static Self {
        Self::try_of(v).unwrap_or_else(|e| panic!("{e}"))
    }

    /// Volume `v`'s values, or why they cannot be had.
    fn try_of(v: Volume) -> Result<&'static Self> {
        let slot = &SLOTS[Self::ID].each[v];
        let values = match slot.values.get() {
            Some(values) => values,
            None => {
                let _turn = slot.reading.lock().unwrap_or_else(PoisonError::into_inner);
                match slot.values.get() {
                    Some(values) => values,
                    None => {
                        let values = read_with_edits::<Self>(v)?;
                        slot.values.get_or_init(|| values)
                    }
                }
            }
        };
        Ok(values.downcast_ref::<Self>().expect("a group read as another type"))
    }

    /// The values every volume has alike, from whichever volume's tables
    /// can be had first (fixed at the first call).
    fn shared() -> &'static Self {
        let values = SLOTS[Self::ID].shared.get_or_init(|| Self::of(shared_volume::<Self>()));
        values.downcast_ref::<Self>().expect("a group read as another type")
    }
}

/// The disc (an image or a build's `.disc`) whose port data is volume
/// `v`'s tables from here on. An error once any of them has been read from
/// somewhere else: the run would mix two discs' values.
pub fn use_disc(v: Volume, disc: PathBuf) -> Result<()> {
    let mut discs = DISCS.lock().unwrap();
    if discs[v].as_ref() != Some(&disc) && SLOTS.iter().any(|s| s.each[v].values.get().is_some()) {
        return format_err(format!(
            "{v}'s tables were already read from {}, not {}",
            discs[v].as_ref().map_or_else(|| work_tables(v), PathBuf::clone).display(),
            disc.display()
        ));
    }
    discs[v] = Some(disc);
    Ok(())
}

/// How a group is read for a volume.
struct Group {
    id: usize,
    /// Its values left in their slot.
    keep: fn(Volume) -> Result<()>,
    /// Its texts told to the words given, nothing kept.
    tell: fn(Volume, Arc<dyn Words>) -> Result<()>,
    /// What there is at each of its places, with a mod's changes or without.
    see: fn(Volume, bool) -> Result<Node>,
}

const fn group<T: Table>() -> Group {
    Group {
        id: T::ID,
        keep: |v| T::try_of(v).map(|_| ()),
        tell: |v, words| read::<T>(v, Some(words), None).map(|_| ()),
        see: see::<T>,
    }
}

/// Every group.
static EVERY: [Group; GROUPS] = {
    use crate::tables::*;
    [
        group::<title::Title>(),
        group::<fonts::Fonts>(),
        group::<loaddisp::LoadDisp>(),
        group::<newgame::NewGame>(),
        group::<dtmenu::DtMenu>(),
        group::<desktop::Desktop>(),
        group::<mail::Mail>(),
        group::<kanji::Kanji>(),
        group::<staffroll::StaffRoll>(),
        group::<stfroll::StfRoll>(),
        group::<nameentry::NameEntry>(),
        group::<toppage::TopPage>(),
        group::<game::Game>(),
        group::<fieldui::FieldUi>(),
        group::<battle::Battle>(),
        group::<combat::Combat>(),
        group::<stream::Stream>(),
        group::<effect::Effect>(),
        group::<world::World>(),
        group::<party_chat::PartyChat>(),
        group::<talk::Talk>(),
        group::<voice::Voice>(),
        group::<book::Book>(),
        group::<race::Race>(),
        group::<registry::Registry>(),
        group::<crate::area::AreaTables>(),
        group::<crate::dungeon::Tables>(),
        group::<crate::field::Tables>(),
        group::<crate::sound::Setbl>(),
        group::<crate::sound::Tables>(),
        group::<crate::statics::Statics>(),
    ]
};

/// Every group of volume `v` read now, or what is wrong with the first that
/// cannot be: what opens a disc calls this, so that no [`Table::of`] fails
/// in the middle of the game.
pub fn preload(v: Volume) -> Result<()> {
    EVERY.iter().try_for_each(|g| (g.keep)(v))
}

/// Every text a player reads of volume `v`'s tables told to `words`, as the
/// disc has them, whatever words are in use and whatever is read already.
pub fn tell(v: Volume, words: &Arc<dyn Words>) -> Result<()> {
    EVERY.iter().try_for_each(|g| (g.tell)(v, words.clone()))
}

/// The group `name` of volume `v` by its places: as the disc has it, or as it
/// is in play, with the `changed` values of the mods. None for a name there is
/// no group by.
pub fn seen(v: Volume, name: &str, changed: bool) -> Option<Result<Node>> {
    let id = NAMES.iter().position(|n| *n == name)?;
    EVERY.iter().find(|g| g.id == id).map(|g| (g.see)(v, changed))
}

/// The disc registered for volume `v` ([`use_disc`]), if any.
pub fn disc(v: Volume) -> Option<PathBuf> {
    DISCS.lock().unwrap()[v].clone()
}

/// Where volume `v`'s tables are to be read: its registered disc, or the
/// tools' copy while no disc is registered at all. A player has no such
/// copy, so once a disc plays, a volume that is not beside it has no
/// tables here either (worklog 766).
fn source(v: Volume) -> Option<Source> {
    let discs = DISCS.lock().unwrap();
    match &discs[v] {
        Some(disc) => Some(Source::Disc(disc.clone())),
        None if discs.values().all(Option::is_none) => Some(Source::Work(work_tables(v))),
        None => None,
    }
}

/// See [`source`].
enum Source {
    Disc(PathBuf),
    Work(PathBuf),
}

/// Whether volume `v`'s tables can be had ([`source`]).
pub fn has_tables(v: Volume) -> bool {
    match source(v) {
        Some(Source::Disc(_)) => true,
        Some(Source::Work(dir)) => dir.is_dir(),
        None => false,
    }
}

/// The repository's `work/` (this crate is `crates/piney-data`).
fn work() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work")
}

/// Where the tools' and checks' copy of a volume's tables is.
pub fn work_tables(v: Volume) -> PathBuf {
    work().join("data").join(crate::pack::disc_name(v).trim_end_matches(".disc")).join("TABLES")
}

/// The version of the tools' copy in `dir` ([`work_tables`]): beside the
/// tables, as on a disc.
pub fn work_version(dir: &Path) -> PathBuf {
    dir.with_file_name("VERSION")
}

/// That the tools' copy in `dir` is what this version makes of volume `v`'s
/// disc: tables of another would be read as nonsense, or as wrong values.
pub fn work_is_current(dir: &Path, v: Volume) -> Result<()> {
    let text = std::fs::read_to_string(work_version(dir)).ok();
    if !dir.is_dir() || text.is_some_and(|t| t.trim() == crate::pack::version_text(MADE[v])) {
        return Ok(());
    }
    format_err(format!(
        "{}: {v}'s tables here were made by another version of the port: make them again with `cargo run --release -p piney-gen -- gen`",
        dir.display()
    ))
}

/// The tools' and checks' image of a volume's disc (`work/NAME/NAME.iso`),
/// there or not: its executable holds what the tables leave out (the
/// event scripts).
pub fn work_image(v: Volume) -> PathBuf {
    let name = crate::pack::disc_name(v).trim_end_matches(".disc");
    work().join(name).join(format!("{name}.iso"))
}

/// A group's file for a volume.
fn bytes(v: Volume, name: &str) -> Result<Vec<u8>> {
    match source(v) {
        Some(Source::Disc(d)) => {
            let path = format!("{TABLES_DIR}/{name}.bin");
            let read = crate::iso::Iso::open(&d).and_then(|mut iso| iso.read_path(&path));
            read.map_err(|e| Error::NotFound(format!("{} {path}: {e}", d.display())))
        }
        Some(Source::Work(dir)) => {
            work_is_current(&dir, v)?;
            let file = dir.join(format!("{name}.bin"));
            std::fs::read(&file).map_err(|e| {
                Error::NotFound(format!(
                    "{}: {e}: {v}'s tables are made by `cargo run --release -p piney-gen -- gen` (the tools' and checks' copy) or by piney-build",
                    file.display()
                ))
            })
        }
        None => Err(Error::NotFound(format!("{name}: {v}'s disc is not among those in use"))),
    }
}

/// Volume `v`'s values of group `T`, read from its file, its texts in
/// `words` and with the changes of `edit`.
fn read<T: Table>(v: Volume, words: Option<Arc<dyn Words>>, edit: Option<&'static edits::Edit>) -> Result<&'static T> {
    let (r, value) = read_by(reader::<T>(v)?.in_words(NAMES[T::ID], words).with_edits(NAMES[T::ID], edit))?;
    r.here.tell_unused(&r.what);
    Ok(Box::leak(Box::new(value)))
}

/// The same in the words and with the changes in use. Changes that make the
/// table one that cannot be, a row named that is not there, are left out.
fn read_with_edits<T: Table>(v: Volume) -> Result<&'static T> {
    let edit = edits::of(v);
    match read(v, words::of(v), edit) {
        Err(e) if edit.is_some() => {
            let own = read(v, words::of(v), None)?;
            tracing::warn!("the mods' changes to it are left out: {e}");
            Ok(own)
        }
        read => read,
    }
}

fn reader<T: Table>(v: Volume) -> Result<Reader> {
    let name = NAMES[T::ID];
    Ok(Reader::new(Box::leak(bytes(v, name)?.into_boxed_slice()), format!("{v}'s {name}")))
}

fn read_by<T: Table>(mut r: Reader) -> Result<(Reader, T)> {
    let value = T::load(&mut r)?;
    if !r.done() {
        return format_err(format!("{}: {} bytes left over", r.what, r.buf.len() - r.at));
    }
    Ok((r, value))
}

/// See [`seen`].
fn see<T: Table>(v: Volume, changed: bool) -> Result<Node> {
    // Not asked for unless wanted: they are numbered by what the disc has.
    let edit = if changed { edits::of(v) } else { None };
    let mut r = reader::<T>(v)?.with_edits(NAMES[T::ID], edit);
    r.seen = Some(vec![Node::Nothing]);
    let (r, _) = read_by::<T>(r)?;
    Ok(r.seen.and_then(|mut s| s.pop()).unwrap_or_default())
}

/// The volume whose group `T` stands for every volume's: the first with a
/// disc registered, else the first whose tools' copy is there, else
/// Infection.
fn shared_volume<T: Table>() -> Volume {
    let registered: Vec<Volume> = {
        let d = DISCS.lock().unwrap();
        d.iter().filter(|(_, disc)| disc.is_some()).map(|(v, _)| v).collect()
    };
    registered
        .first()
        .copied()
        .or_else(|| {
            Volume::PLAYED.into_iter().find(|&v| work_tables(v).join(format!("{}.bin", NAMES[T::ID])).is_file())
        })
        .unwrap_or(Volume::Inf)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Threads that ask for one group at once all get the one read.
    #[test]
    fn a_group_is_read_once() {
        if !crate::store::has_tables(Volume::Mut) {
            eprintln!("skipped: no tables");
            return;
        }
        let barrier = std::sync::Barrier::new(8);
        let got: Vec<usize> = std::thread::scope(|s| {
            let asks: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        barrier.wait();
                        std::ptr::from_ref(crate::field::Tables::of(Volume::Mut)) as usize
                    })
                })
                .collect();
            asks.into_iter().map(|t| t.join().unwrap()).collect()
        });
        assert!(got.iter().all(|&p| p == got[0]), "{got:x?}");
    }

    /// Every group has its own place, and every place a group: the
    /// generated ones and the hand-written ones (setbl, read by piney-sound).
    #[test]
    fn each_group_has_its_own_id() {
        let mut ids: Vec<usize> = EVERY.iter().map(|g| g.id).collect();
        ids.sort_unstable();
        assert_eq!(ids, (0..GROUPS).collect::<Vec<_>>());
    }

    /// A file cut short, with a tag its type has not, or text that is no
    /// text is an error, wherever it is cut.
    #[test]
    fn a_damaged_file_is_an_error() {
        #[derive(Load, Store)]
        #[store(u8)]
        enum Kind {
            Plain,
            Named(&'static str),
        }
        type Row = (u16, &'static [Kind], [Option<u32>; 2]);
        let whole = to_bytes(&(7u16, vec![Kind::Plain, Kind::Named("key")], [None, Some(9u32)]));
        let read = |b: Vec<u8>| Row::load(&mut Reader::new(b.leak(), "a row"));
        assert!(read(whole.clone()).is_ok());
        for n in 0..whole.len() {
            assert!(matches!(read(whole[..n].to_vec()), Err(Error::Format(_))), "cut at {n}");
        }
        let with = |at: usize, b: u8| {
            let mut w = whole.clone();
            w[at] = b;
            read(w).err().map(|e| e.to_string()).unwrap_or_default()
        };
        assert!(with(6, 2).contains("no Kind tagged 2"), "{}", with(6, 2));
        assert!(with(12, 0xff).contains("not UTF-8"), "{}", with(12, 0xff));
        // A count past the file's end asks for no memory.
        assert!(with(5, 0xff).contains("wanting"), "{}", with(5, 0xff));
    }

    /// Every group of a volume is there, and once they are read another
    /// disc cannot take their place.
    #[test]
    fn preload_reads_every_group() {
        for v in Volume::PLAYED.into_iter().filter(|&v| has_tables(v)) {
            let t = std::time::Instant::now();
            preload(v).unwrap();
            eprintln!("{v}: {:.1} ms", t.elapsed().as_secs_f64() * 1e3);
            assert!(SLOTS.iter().all(|s| s.each[v].values.get().is_some()));
            let e = use_disc(v, PathBuf::from("/nonexistent/other.disc")).unwrap_err().to_string();
            assert!(e.contains("already read"), "{e}");
            assert_eq!(disc(v), None);
        }
    }

    /// Every group's file in `work/data`, read by its type and written
    /// again, is the same bytes: `Load` and `Store` keep one field order.
    /// So it is with its texts said again as they are.
    #[test]
    fn every_group_round_trips() {
        struct Same;
        impl Words for Same {
            fn say(&self, _: &Place, _: Room, text: &str) -> Option<String> {
                Some(text.into())
            }
        }

        let mut checked = 0;
        for v in Volume::PLAYED {
            work_is_current(&work_tables(v), v).unwrap();
            for (id, name) in NAMES.iter().enumerate() {
                let Ok(bytes) = std::fs::read(work_tables(v).join(format!("{name}.bin"))) else { continue };
                let buf: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                for words in [None, Some(Arc::new(Same) as Arc<dyn Words>)] {
                    let mut r = Reader::new(buf, format!("{v}'s {name}")).in_words(name, words);
                    let again = crate::tables::reload(id, &mut r);
                    assert!(r.done(), "{v}'s {name}: {} bytes left over", buf.len() - r.at);
                    assert!(again == buf, "{v}'s {name}: {} bytes written again, {} read", again.len(), buf.len());
                }
                checked += 1;
            }
        }
        if checked == 0 {
            eprintln!("skipped: no tables");
        }
    }

    /// Tables another version made are not read: what is wrong is said, not
    /// what their bytes would give (issue 113).
    #[test]
    fn tables_of_another_version_are_named() {
        let dir = std::env::current_exe().unwrap().with_file_name("piney-data-other-version").join("TABLES");
        std::fs::create_dir_all(&dir).unwrap();
        let said = |text: &str| {
            std::fs::write(work_version(&dir), text).unwrap();
            work_is_current(&dir, Volume::Mut).map_err(|e| e.to_string())
        };
        let own = crate::pack::version_text(MADE[Volume::Mut]);
        assert_eq!(said(&format!("{own}\n")), Ok(()));
        for other in ["37", "", &crate::pack::version_text(MADE[Volume::Mut] ^ 1)] {
            assert!(said(other).unwrap_err().contains("piney-gen -- gen"), "{other}");
        }
        let _ = std::fs::remove_dir_all(dir.parent().unwrap());
        assert!(work_is_current(&dir, Volume::Mut).is_ok(), "none there is no other version's");
    }

    /// Every table counts, and so does its place.
    #[test]
    fn a_digest_is_of_every_table() {
        let of = |changed: &str| digest(|name| Some(if name == changed { vec![1] } else { vec![] }));
        let mut seen: Vec<u64> = NAMES.iter().chain([&"none"]).map(|n| of(n).unwrap()).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), GROUPS + 1);
        assert_eq!(digest(|name| (name != "field").then(Vec::new)), None);
    }

    /// The shared values are a volume's own, read once.
    #[test]
    fn shared_is_a_volumes_values() {
        if !Volume::AMERICAN.into_iter().all(crate::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        let shared = crate::field::Tables::shared();
        assert!(Volume::PLAYED.into_iter().any(|v| std::ptr::eq(shared, crate::field::Tables::of(v))));
        assert!(std::ptr::eq(shared, crate::field::Tables::shared()));
    }
}
