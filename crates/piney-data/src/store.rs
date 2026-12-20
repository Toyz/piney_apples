//! The port's tables, from the build (`plans/build-data.md`): each generator
//! group's values for a volume are a file, `PINEY/TABLES/<group>.bin`, in the
//! disc registered for the volume ([`use_disc`]; an image's in
//! [`crate::home::image_data`]), or for the tools and the checks in
//! `work/data/<volume>/TABLES/`. Each group's type is a [`Table`], whose
//! `of(volume)` reads it once a run and hands out `&'static` references into
//! it. The format is the types' own ([`Load`], and [`Store`] on the
//! generator's side, both derived so they keep one field order),
//! little-endian: numbers as they are, `f32` as bits, text and slices a u32
//! count first, `Option` a u8 tag, a struct field by field, an enum by its
//! tag or name.

use std::any::Any;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use crate::le::Le;
use crate::tables::{GROUPS, NAMES};
use crate::volume::{PerVolume, Volume};

/// Where a group's file lives on a disc, under `PINEY/`.
pub const TABLES_DIR: &str = "PINEY/TABLES";

/// A type read out of a group's file; `#[derive(Load)]` reads a struct's
/// fields in declaration order.
pub trait Load: Sized {
    fn load(r: &mut Reader) -> Self;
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

/// A group's bytes, kept for the run (the `&'static` text and slices the
/// values hold point into them or are made from them once).
#[derive(Clone)]
pub struct Reader {
    buf: &'static [u8],
    at: usize,
    what: String,
}

impl Reader {
    pub fn new(buf: &'static [u8], what: impl Into<String>) -> Reader {
        Reader { buf, at: 0, what: what.into() }
    }

    fn take(&mut self, n: usize) -> &'static [u8] {
        let Some(b) = self.buf.get(self.at..self.at + n) else {
            panic!("{}: ends at {} of {} wanting {n} more", self.what, self.at, self.buf.len())
        };
        self.at += n;
        b
    }

    fn count(&mut self) -> usize {
        u32::load(self) as usize
    }

    /// The whole file read.
    pub fn done(&self) -> bool {
        self.at == self.buf.len()
    }

    /// A tag no variant of `ty` has: the file is not the one its type reads.
    pub fn bad(&self, ty: &str, tag: impl std::fmt::Display) -> ! {
        panic!("{}: no {ty} tagged {tag} (at {})", self.what, self.at)
    }
}

macro_rules! load_num {
    ($($t:ty),*) => {$(
        impl Load for $t {
            fn load(r: &mut Reader) -> Self {
                r.take(size_of::<$t>()).read_le(0)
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
            fn load(r: &mut Reader) -> Self {
                ($($t::load(r),)*)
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
    fn load(r: &mut Reader) -> Self {
        f32::from_bits(u32::load(r))
    }
}

impl Load for bool {
    fn load(r: &mut Reader) -> Self {
        u8::load(r) != 0
    }
}

impl Load for &'static str {
    fn load(r: &mut Reader) -> Self {
        let n = r.count();
        let what = r.what.clone();
        std::str::from_utf8(r.take(n)).unwrap_or_else(|e| panic!("{what}: text not UTF-8: {e}"))
    }
}

impl<T: Load + 'static> Load for &'static [T] {
    fn load(r: &mut Reader) -> Self {
        let n = r.count();
        let v: Vec<T> = (0..n).map(|_| T::load(r)).collect();
        Box::leak(v.into_boxed_slice())
    }
}

impl<T: Load, const N: usize> Load for [T; N] {
    fn load(r: &mut Reader) -> Self {
        std::array::from_fn(|_| T::load(r))
    }
}

impl<T: Load> Load for Option<T> {
    fn load(r: &mut Reader) -> Self {
        match u8::load(r) {
            0 => None,
            _ => Some(T::load(r)),
        }
    }
}

/// Where each volume's port data comes from, once the game says.
static DISCS: Mutex<PerVolume<Option<PathBuf>>> = Mutex::new(PerVolume::new([None, None, None, None]));

/// A group's values, read once by whichever thread asks first.
type Slot = OnceLock<&'static (dyn Any + Send + Sync)>;

/// A group's slots: one per volume and one for [`Table::shared`]'s values.
struct Slots {
    each: PerVolume<Slot>,
    shared: Slot,
}

/// Each group's slots by [`Table::ID`]. Each slot reads its group once
/// however many threads ask, and a read once made is one atomic load.
static SLOTS: [Slots; GROUPS] =
    [const { Slots { each: PerVolume::new([const { OnceLock::new() }; 4]), shared: OnceLock::new() } }; GROUPS];

/// A group of tables: one file per volume under [`TABLES_DIR`], read once a
/// run. The generated groups and the hand-written ones (`field`, `dungeon`,
/// `sound`, `area`, `statics`, the audio's `setbl`) alike.
pub trait Table: Load + Send + Sync + 'static {
    /// The group's place in [`tables::id`](crate::tables::id), which names
    /// its file (`tables::NAMES`).
    const ID: usize;

    /// Volume `v`'s values.
    fn of(v: Volume) -> &'static Self {
        let values = SLOTS[Self::ID].each[v].get_or_init(|| read::<Self>(v));
        values.downcast_ref::<Self>().expect("a group read as another type")
    }

    /// The values every volume has alike, from whichever volume's tables
    /// can be had first (fixed at the first call).
    fn shared() -> &'static Self {
        let values = SLOTS[Self::ID].shared.get_or_init(|| Self::of(shared_volume::<Self>()));
        values.downcast_ref::<Self>().expect("a group read as another type")
    }
}

/// The disc (an image or a build's `.disc`) whose port data is volume
/// `v`'s tables from here on.
pub fn use_disc(v: Volume, disc: PathBuf) {
    DISCS.lock().unwrap()[v] = Some(disc);
}

/// The disc registered for volume `v` ([`use_disc`]), if any.
pub fn disc(v: Volume) -> Option<PathBuf> {
    DISCS.lock().unwrap()[v].clone()
}

/// Whether volume `v`'s tables can be had: its disc registered, or the
/// tools' copy there.
pub fn has_tables(v: Volume) -> bool {
    DISCS.lock().unwrap()[v].is_some() || work_tables(v).is_dir()
}

/// The repository's `work/` (this crate is `crates/piney-data`).
fn work() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work")
}

/// Where the tools' and checks' copy of a volume's tables is.
pub fn work_tables(v: Volume) -> PathBuf {
    work().join("data").join(crate::pack::disc_name(v).trim_end_matches(".disc")).join("TABLES")
}

/// The tools' and checks' image of a volume's disc (`work/NAME/NAME.iso`),
/// there or not: its executable holds what the tables leave out (the
/// event scripts).
pub fn work_image(v: Volume) -> PathBuf {
    let name = crate::pack::disc_name(v).trim_end_matches(".disc");
    work().join(name).join(format!("{name}.iso"))
}

/// A group's file for a volume.
fn bytes(v: Volume, name: &str) -> Vec<u8> {
    let path = format!("{TABLES_DIR}/{name}.bin");
    let disc = DISCS.lock().unwrap()[v].clone();
    if let Some(d) = disc {
        let mut iso = crate::iso::Iso::open(&d).unwrap_or_else(|e| panic!("{}: {e}", d.display()));
        return iso.read_path(&path).unwrap_or_else(|e| panic!("{} {path}: {e}", d.display()));
    }
    let file = work_tables(v).join(format!("{name}.bin"));
    std::fs::read(&file).unwrap_or_else(|e| {
        panic!(
            "{}: {e}: {v}'s tables are made by `cargo run --release -p piney-gen -- gen` (the tools' and checks' copy) or by piney-build",
            file.display()
        )
    })
}

/// Volume `v`'s values of group `T`, read from its file.
fn read<T: Table>(v: Volume) -> &'static T {
    let name = NAMES[T::ID];
    let buf: &'static [u8] = Box::leak(bytes(v, name).into_boxed_slice());
    let mut r = Reader::new(buf, format!("{v}'s {name}"));
    let value = T::load(&mut r);
    assert!(r.done(), "{v}'s {name}: {} bytes left over", buf.len() - r.at);
    Box::leak(Box::new(value))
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
        .or_else(|| Volume::ALL.into_iter().find(|&v| work_tables(v).join(format!("{}.bin", NAMES[T::ID])).is_file()))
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
    /// generated ones and the hand-written ones (setbl, read by piney-audio).
    #[test]
    fn each_group_has_its_own_id() {
        use crate::tables::*;
        let mut ids = vec![
            title::Title::ID,
            fonts::Fonts::ID,
            loaddisp::LoadDisp::ID,
            newgame::NewGame::ID,
            dtmenu::DtMenu::ID,
            desktop::Desktop::ID,
            mail::Mail::ID,
            kanji::Kanji::ID,
            staffroll::StaffRoll::ID,
            nameentry::NameEntry::ID,
            toppage::TopPage::ID,
            game::Game::ID,
            fieldui::FieldUi::ID,
            battle::Battle::ID,
            combat::Combat::ID,
            stream::Stream::ID,
            effect::Effect::ID,
            world::World::ID,
            party_chat::PartyChat::ID,
            talk::Talk::ID,
            voice::Voice::ID,
            book::Book::ID,
            race::Race::ID,
            registry::Registry::ID,
            stfroll::StfRoll::ID,
            crate::area::AreaTables::ID,
            crate::dungeon::Tables::ID,
            crate::field::Tables::ID,
            crate::sound::Tables::ID,
            crate::statics::Statics::ID,
            crate::sound::Setbl::ID,
        ];
        ids.sort_unstable();
        assert_eq!(ids, (0..GROUPS).collect::<Vec<_>>());
    }

    /// Every group's file in `work/data`, read by its type and written
    /// again, is the same bytes: `Load` and `Store` keep one field order.
    #[test]
    fn every_group_round_trips() {
        let mut checked = 0;
        for v in Volume::ALL {
            for (id, name) in NAMES.iter().enumerate() {
                let Ok(bytes) = std::fs::read(work_tables(v).join(format!("{name}.bin"))) else { continue };
                let buf: &'static [u8] = Box::leak(bytes.into_boxed_slice());
                let mut r = Reader::new(buf, format!("{v}'s {name}"));
                let again = crate::tables::reload(id, &mut r);
                assert!(r.done(), "{v}'s {name}: {} bytes left over", buf.len() - r.at);
                assert!(again == buf, "{v}'s {name}: {} bytes written again, {} read", again.len(), buf.len());
                checked += 1;
            }
        }
        if checked == 0 {
            eprintln!("skipped: no tables");
        }
    }

    /// The shared values are a volume's own, read once.
    #[test]
    fn shared_is_a_volumes_values() {
        if !Volume::ALL.into_iter().all(crate::store::has_tables) {
            eprintln!("skipped: no tables");
            return;
        }
        let shared = crate::field::Tables::shared();
        assert!(Volume::ALL.into_iter().any(|v| std::ptr::eq(shared, crate::field::Tables::of(v))));
        assert!(std::ptr::eq(shared, crate::field::Tables::shared()));
    }
}
