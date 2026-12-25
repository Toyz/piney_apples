//! One run of the generator: the discs it reads and everything it reads
//! from them once. A caller makes a [`Gen`], names its discs, and passes it
//! to every entry point; nothing outlives it, so two runs (a build's worker
//! thread, a test) never share what one of them read.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::hash::Hash;
use std::path::PathBuf;
use std::rc::Rc;

use piney_data::volume::PerVolume;

use crate::volume::Volume;

/// A value per key, made once a run. A maker may itself read the memo (a
/// later volume's extract reads Infection's first): nothing is borrowed
/// while it runs.
pub struct Memo<K, V>(RefCell<HashMap<K, V>>);

impl<K, V> Default for Memo<K, V> {
    fn default() -> Self {
        Memo(RefCell::new(HashMap::new()))
    }
}

impl<K: Eq + Hash, V: Clone> Memo<K, V> {
    /// The value for `k`, made by `make` the first time.
    pub fn get(&self, k: K, make: impl FnOnce() -> V) -> V {
        if let Some(v) = self.0.borrow().get(&k) {
            return v.clone();
        }
        let v = make();
        self.0.borrow_mut().insert(k, v.clone());
        v
    }

    /// [`Memo::get`] for a maker that can fail; a failure is not kept.
    pub fn try_get<E>(&self, k: K, make: impl FnOnce() -> Result<V, E>) -> Result<V, E> {
        if let Some(v) = self.0.borrow().get(&k) {
            return Ok(v.clone());
        }
        let v = make()?;
        self.0.borrow_mut().insert(k, v.clone());
        Ok(v)
    }

    /// Drop the values whose keys `drop` picks.
    pub fn forget(&self, mut drop: impl FnMut(&K) -> bool) {
        self.0.borrow_mut().retain(|k, _| !drop(k));
    }
}

/// A run of the generator. Its caches are each module's own types, kept
/// here so they live as long as the run and no longer.
#[derive(Default)]
pub struct Gen {
    /// The disc named for each volume; none reads `work/`'s extracted copy.
    pub(crate) discs: PerVolume<Option<PathBuf>>,
    pub(crate) programs: Memo<(Volume, Option<&'static str>), Rc<crate::program::Program>>,
    /// The later volumes' carried names made from a named disc.
    pub(crate) syms: Memo<Volume, String>,
    /// The volumes whose names are being made: their programs open bare.
    pub(crate) making: RefCell<Vec<Volume>>,
    pub(crate) sides: Memo<(Volume, Option<&'static str>), Rc<crate::xfer::Side>>,
    pub(crate) carries: Memo<Volume, Rc<crate::carry::Rows>>,
    pub(crate) relocs: Memo<(Volume, Option<&'static str>), crate::carry::WordRelocs>,
    pub(crate) carry_rows: Memo<Volume, crate::locate::Rows>,
    pub(crate) code: Memo<(Volume, Option<&'static str>), crate::locate::Code>,
    pub(crate) extracted: Memo<(String, Volume), crate::locate::Values>,
    pub(crate) dwarf: Memo<Volume, Rc<crate::dwarf::Dwarf>>,
    pub(crate) types: Memo<crate::dtype::TypeKey, Rc<crate::layout::StructDef>>,
    pub(crate) groups: Memo<(), Rc<Vec<crate::manifest::Group>>>,
    pub(crate) talk_declared: Memo<Volume, crate::talk::Objects>,
    pub(crate) talk_closure: Memo<Volume, crate::talk::Objects>,
    pub(crate) pc_addrs: Memo<Volume, Result<crate::rtownpc::PcAddrs, String>>,
    pub(crate) race_addrs: Memo<Volume, Result<crate::race::RaceAddrs, String>>,
    pub(crate) save_sys: Memo<Volume, Rc<Vec<u32>>>,
    pub(crate) mail: Memo<(Volume, bool), Rc<crate::sinit::MailLinks>>,
    /// The Japanese volumes' places ([`crate::japan`]).
    pub(crate) places: Memo<Volume, crate::japan::Places>,
    /// Every address of Infection's the entries asked for, and its overlay.
    pub(crate) sought: RefCell<BTreeSet<(Option<&'static str>, u32)>>,
    /// Every non-ASCII character the generated text uses, for `sjis.rs`.
    pub(crate) used: RefCell<BTreeSet<char>>,
    /// Every function a `Func` layout named, for `types.rs`.
    pub(crate) funcs: RefCell<crate::layout::Funcs>,
}

impl Gen {
    pub fn new() -> Gen {
        Gen::default()
    }

    /// Volume `v`'s files come from `disc` (an image, or a build's `.disc`).
    pub fn use_disc(&mut self, v: Volume, disc: PathBuf) {
        self.discs[v] = Some(disc);
    }

    /// The disc named for `v`, if any.
    pub fn disc(&self, v: Volume) -> Option<&PathBuf> {
        self.discs[v].as_ref()
    }
}
