//! Not the game's: how a save state on disk writes what the running game
//! shares with the disc. Disc data (scene files, banks, tables) is written
//! as the key it was built from, never its bytes, and built again from the
//! build's own data on a load ([`Keyed`], [`Disc`]); the game's own shared
//! values ([`Shared`]) are written once however many hold them; a
//! `&'static` def or table is written as its place among its kind's
//! ([`Static`]). Sharing is kept: two holders of one value hold one again.

use std::any::{Any, TypeId};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fmt;
use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use serde::de::{DeserializeOwned, Error as _};
use serde::ser::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::archive::{Archive, Origin};
use crate::volume::Volume;
use crate::{Error, Result};

/// What a rebuild reads: the disc's archive, its volume, and the disc
/// itself (an image or a build's `.disc`) where a kind reads other files.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    pub archive: &'a Archive,
    pub volume: Volume,
    pub disc: Option<&'a Path>,
}

impl<'a> Source<'a> {
    pub fn new(archive: &'a Archive, volume: Volume) -> Source<'a> {
        Source { archive, volume, disc: None }
    }

    pub fn with_disc(self, disc: &'a Path) -> Source<'a> {
        Source { disc: Some(disc), ..self }
    }

    /// `f` of the archive `origin` names: the disc's own, or one read
    /// again while a state is read ([`archive_for`]).
    pub fn with_archive<R>(&self, origin: &Origin, f: impl FnOnce(&Archive) -> Result<R>) -> Result<R> {
        match origin {
            Origin::Data => f(self.archive),
            other => f(&*archive_for(other).map_err(Error::NotFound)?),
        }
    }

    /// The disc opened again, for a kind built from its other files.
    pub fn open_disc(&self) -> Result<crate::iso::Iso> {
        let disc = self.disc.ok_or_else(|| Error::NotFound("the disc, for a rebuild".into()))?;
        Ok(crate::iso::Iso::open(disc)?.without_executable())
    }
}

/// Disc data: a value that is a function of the disc and its key alone.
/// [`Keyed::build`] is the only way to make one, so the value a load
/// builds again from the key is the value play made.
pub trait Disc: Sized + 'static {
    type Key: Serialize + DeserializeOwned + Clone + fmt::Debug + PartialEq;

    fn build(key: &Self::Key, from: &Source<'_>) -> Result<Self>;
}

/// A value with the key it was built from.
pub struct Built<T: Disc> {
    key: T::Key,
    value: T,
}

/// How a shared value is written: in full (or as its key) where the state
/// first reaches it, as that first one's number after.
#[derive(Serialize, Deserialize)]
enum Wire<T> {
    First(T),
    Again(u32),
    /// Disc data in a [`Pool`]'s states only: the pool's slot holding it.
    /// A state file never has one.
    Pool(u32),
}

/// While a state is written: each shared value's number, by its address,
/// the first reason a value could not be written, and the pool written
/// into with the state's place in its ring.
#[derive(Default)]
struct Seen {
    numbers: HashMap<usize, u32>,
    wrong: Option<String>,
    pool: Option<(Pool, u64)>,
}

/// The disc data a ring of states kept in memory names (the rewind's): each
/// [`Keyed`] value a write meets is kept here and written as its slot, and
/// a read of those states takes the very value again instead of building it
/// from the disc. A value met again under a key the pool holds takes that
/// key's slot, so a floor entered five times is kept once; two values with
/// one key in one state stay two, as a state file's read keeps them. A slot
/// no state of the ring names any more is let go ([`Pool::keep_from`]).
#[derive(Default)]
pub struct Pool {
    slots: Vec<Option<Slot>>,
    by_addr: HashMap<usize, u32>,
    by_key: HashMap<PoolKey, u32>,
}

/// A value's kind and its key's bytes: what it is built from.
type PoolKey = (TypeId, Vec<u8>);

struct Slot {
    value: Box<dyn Any>,
    addr: usize,
    key: Option<PoolKey>,
    /// The newest state that names it, by its place in the ring.
    last: u64,
}

impl Pool {
    /// The values the states from `first` on name kept, the rest let go.
    pub fn keep_from(&mut self, first: u64) {
        for (n, slot) in self.slots.iter_mut().enumerate() {
            let Some(s) = slot.take_if(|s| s.last < first) else { continue };
            self.by_addr.remove(&s.addr);
            if let Some(key) = s.key
                && self.by_key.get(&key).is_some_and(|&at| at as usize == n)
            {
                self.by_key.remove(&key);
            }
        }
    }

    /// How many values it holds.
    pub fn len(&self) -> usize {
        self.by_addr.len()
    }

    pub fn is_empty(&self) -> bool {
        self.by_addr.is_empty()
    }

    /// The slot of the value at `addr` if it holds it, now named by `seq`.
    fn named(&mut self, addr: usize, seq: u64) -> Option<u32> {
        let n = *self.by_addr.get(&addr)?;
        if let Some(s) = self.slots[n as usize].as_mut() {
            s.last = s.last.max(seq);
        }
        Some(n)
    }

    /// A slot for a value it does not hold yet, named by state `seq`: its
    /// key's, given this value instead when no value of `seq` is in it (the
    /// states before read it back: it is built from the same key), else a
    /// free one.
    fn put(&mut self, addr: usize, key: Option<PoolKey>, seq: u64, value: Box<dyn Any>) -> u32 {
        let same = key.as_ref().and_then(|k| self.by_key.get(k)).copied();
        if let Some(n) = same
            && let Some(s) = self.slots[n as usize].as_mut().filter(|s| s.last < seq)
        {
            self.by_addr.remove(&s.addr);
            *s = Slot { value, addr, key, last: seq };
            self.by_addr.insert(addr, n);
            return n;
        }
        let slot = Some(Slot { value, addr, key: key.clone(), last: seq });
        let n = match self.slots.iter().position(Option::is_none) {
            Some(free) => {
                self.slots[free] = slot;
                free
            }
            None => {
                self.slots.push(slot);
                self.slots.len() - 1
            }
        };
        let n = u32::try_from(n).unwrap_or(u32::MAX);
        self.by_addr.insert(addr, n);
        if let Some(k) = key {
            self.by_key.entry(k).or_insert(n);
        }
        n
    }

    /// Slot `n`'s value, as `P`.
    fn get<P: Clone + 'static>(&self, n: u32) -> std::result::Result<P, String> {
        let slot =
            self.slots.get(n as usize).and_then(Option::as_ref).ok_or_else(|| format!("pool slot {n} is empty"))?;
        slot.value.downcast_ref::<P>().cloned().ok_or_else(|| format!("pool slot {n} holds another kind"))
    }
}

/// While a state is read: what it builds again from, and each shared value
/// made so far, by number (None while its own contents are read).
struct Reading {
    archive: Arc<Archive>,
    volume: Volume,
    disc: Option<PathBuf>,
    card: Option<PathBuf>,
    /// The archives read again, other than the disc's own.
    archives: Vec<(Origin, Arc<Archive>)>,
    made: Vec<Option<Box<dyn Any>>>,
    /// The first thing found wrong, in words (postcard keeps none).
    wrong: Option<String>,
    /// The pool the state was written into, if it was.
    pool: Option<Pool>,
}

thread_local! {
    static WRITING: RefCell<Option<Seen>> = const { RefCell::new(None) };
    static READING: RefCell<Option<Reading>> = const { RefCell::new(None) };
}

/// `value` as a state file's body holds it: postcard, sharing kept, the
/// disc data as keys, the defs as places among `volume`'s.
pub fn write<T: Serialize>(value: &T, volume: Volume) -> std::result::Result<Vec<u8>, String> {
    writing(value, volume, Seen::default(), Vec::new()).1
}

/// [`write`] into `out` (emptied first, its room kept), the disc data kept
/// in `pool` and written as its slots, for a ring's state `seq` (counted
/// on, oldest first): read back only by [`read_pooled`] with that pool.
pub fn write_pooled<T: Serialize>(
    value: &T,
    volume: Volume,
    pool: &mut Pool,
    seq: u64,
    out: &mut Vec<u8>,
) -> std::result::Result<(), String> {
    let seen = Seen { pool: Some((std::mem::take(pool), seq)), ..Seen::default() };
    let mut room = std::mem::take(out);
    room.clear();
    let (done, written) = writing(value, volume, seen, room);
    if let Some((p, _)) = done.and_then(|d| d.pool) {
        *pool = p;
    }
    *out = written?;
    Ok(())
}

fn writing<T: Serialize>(
    value: &T,
    volume: Volume,
    seen: Seen,
    room: Vec<u8>,
) -> (Option<Seen>, std::result::Result<Vec<u8>, String>) {
    let was = WRITING.with(|w| w.borrow_mut().replace(seen));
    let vol = VOLUME.with(|c| c.replace(Some(volume)));
    let out = postcard::to_extend(value, room);
    VOLUME.with(|c| c.set(vol));
    let mut done = WRITING.with(|w| std::mem::replace(&mut *w.borrow_mut(), was));
    let wrong = done.as_mut().and_then(|d| d.wrong.take());
    (done, out.map_err(|e| wrong.unwrap_or_else(|| e.to_string())))
}

/// What a state is read against: the running game's archive, volume and
/// disc, and the memory card folder it plays with.
pub struct Against {
    pub archive: Arc<Archive>,
    pub volume: Volume,
    pub disc: Option<PathBuf>,
    pub card: Option<PathBuf>,
}

/// A state file's body read back against the build's data: its disc data
/// built again from the archive (and the disc), shared values shared again.
/// Anything wrong is an error saying what, never a panic.
pub fn read<T: DeserializeOwned>(bytes: &[u8], against: Against) -> std::result::Result<T, String> {
    reading(bytes, against, None).1
}

/// A state [`write_pooled`] wrote into `pool`, read back: its disc data
/// the pool's very values, nothing built again but what a value builds of
/// its own key ([`OwnKey`]).
pub fn read_pooled<T: DeserializeOwned>(
    bytes: &[u8],
    against: Against,
    pool: &mut Pool,
) -> std::result::Result<T, String> {
    let (done, out) = reading(bytes, against, Some(std::mem::take(pool)));
    if let Some(p) = done.and_then(|d| d.pool) {
        *pool = p;
    }
    out
}

fn reading<T: DeserializeOwned>(
    bytes: &[u8],
    against: Against,
    pool: Option<Pool>,
) -> (Option<Reading>, std::result::Result<T, String>) {
    let Against { archive, volume, disc, card } = against;
    let state = Reading { archive, volume, disc, card, archives: Vec::new(), made: Vec::new(), wrong: None, pool };
    let was = READING.with(|r| r.borrow_mut().replace(state));
    let out = postcard::from_bytes(bytes);
    let mut done = READING.with(|r| std::mem::replace(&mut *r.borrow_mut(), was));
    let wrong = done.as_mut().and_then(|d| d.wrong.take());
    (done, out.map_err(|e| wrong.unwrap_or_else(|| e.to_string())))
}

/// The slot of the value at `addr` in the pool being written into, if one
/// is ([`write_pooled`]); `key` its kind's key, written on its own.
fn pooled<K: Serialize>(addr: usize, kind: TypeId, key: &K, value: impl FnOnce() -> Box<dyn Any>) -> Option<u32> {
    let held = WRITING.with(|w| {
        let mut w = w.borrow_mut();
        let (pool, seq) = w.as_mut()?.pool.as_mut()?;
        Some(pool.named(addr, *seq))
    })?;
    if let Some(n) = held {
        return Some(n);
    }
    // Written outside this state's write, so nothing in it is numbered.
    let was = WRITING.with(|w| w.borrow_mut().take());
    let bytes = postcard::to_allocvec(key).ok();
    WRITING.with(|w| *w.borrow_mut() = was);
    WRITING.with(|w| {
        let mut w = w.borrow_mut();
        let (pool, seq) = w.as_mut()?.pool.as_mut()?;
        Some(pool.put(addr, bytes.map(|b| (kind, b)), *seq, value()))
    })
}

/// Slot `n` of the pool being read from, as `P`.
fn from_pool<P: Clone + 'static>(n: u32) -> std::result::Result<P, String> {
    READING.with(|r| {
        let r = r.borrow();
        let pool = r.as_ref().and_then(|r| r.pool.as_ref()).ok_or("a pooled value read without its pool")?;
        pool.get(n)
    })
}

/// The archive `origin` names while a state is read: the disc's own, or
/// one read off the disc again (once a read).
pub fn archive_for(origin: &Origin) -> std::result::Result<Arc<Archive>, String> {
    let (found, disc) = READING.with(|r| {
        let r = r.borrow();
        let r = r.as_ref().ok_or("an archive read outside a state")?;
        let found = match origin {
            Origin::Data => Some(r.archive.clone()),
            other => r.archives.iter().find(|(o, _)| o == other).map(|(_, a)| a.clone()),
        };
        Ok::<_, String>((found, r.disc.clone()))
    })?;
    if let Some(a) = found {
        return Ok(a);
    }
    let disc = disc.ok_or("no disc to read a stream's archive from")?;
    let made = crate::iso::Iso::open(&disc).and_then(|mut iso| Archive::read(&mut iso, origin));
    let a = Arc::new(made.map_err(|e| format!("a stream's archive: {e}"))?);
    READING.with(|r| {
        if let Some(r) = r.borrow_mut().as_mut() {
            r.archives.push((origin.clone(), a.clone()));
        }
    });
    Ok(a)
}

/// `e`, kept as the reason a read or a write failed.
fn wrong(e: String) -> String {
    READING.with(|r| {
        if let Some(r) = r.borrow_mut().as_mut() {
            r.wrong.get_or_insert_with(|| e.clone());
        }
    });
    WRITING.with(|w| {
        if let Some(w) = w.borrow_mut().as_mut() {
            w.wrong.get_or_insert_with(|| e.clone());
        }
    });
    e
}

thread_local! {
    static VOLUME: std::cell::Cell<Option<Volume>> = const { std::cell::Cell::new(None) };
}

/// The volume being written or read: the one whose tables a [`Static`]'s
/// kind is listed from.
pub fn volume() -> Option<Volume> {
    READING.with(|r| r.borrow().as_ref().map(|r| r.volume)).or_else(|| VOLUME.with(std::cell::Cell::get))
}

/// The number of the value at `addr` if it was written already; else it is
/// given the next. Outside [`writing`], every value is a first.
fn seen(addr: usize) -> std::result::Result<u32, u32> {
    WRITING.with(|w| match w.borrow_mut().as_mut() {
        Some(seen) => {
            let next = u32::try_from(seen.numbers.len()).unwrap_or(u32::MAX);
            match seen.numbers.get(&addr) {
                Some(&n) => Ok(n),
                None => {
                    seen.numbers.insert(addr, next);
                    Err(next)
                }
            }
        }
        None => Err(0),
    })
}

/// A shared value read before, as `P` (an `Rc` or an `Arc` of its kind).
fn again<P: Clone + 'static>(n: u32) -> std::result::Result<P, String> {
    READING.with(|r| {
        let r = r.borrow();
        let made = &r.as_ref().ok_or("a shared value read outside a state")?.made;
        let slot = made.get(n as usize).ok_or_else(|| format!("shared value {n} not read yet"))?;
        let any = slot.as_ref().ok_or_else(|| format!("shared value {n} holds itself"))?;
        any.downcast_ref::<P>().cloned().ok_or_else(|| format!("shared value {n} is of another kind"))
    })
}

/// A number kept for the next shared value, before its contents are read.
fn reserve() -> Option<usize> {
    READING.with(|r| {
        r.borrow_mut().as_mut().map(|r| {
            r.made.push(None);
            r.made.len() - 1
        })
    })
}

fn keep<P: Clone + 'static>(at: Option<usize>, p: &P) {
    if let Some(at) = at {
        READING.with(|r| {
            if let Some(r) = r.borrow_mut().as_mut() {
                r.made[at] = Some(Box::new(p.clone()));
            }
        });
    }
}

/// `T` built again from `key` against the state's build.
fn rebuild<T: Disc>(key: &T::Key) -> std::result::Result<T, String> {
    let (archive, volume, disc) = READING.with(|r| {
        let r = r.borrow();
        let r = r.as_ref().ok_or("disc data read outside a state")?;
        Ok::<_, String>((r.archive.clone(), r.volume, r.disc.clone()))
    })?;
    let from = Source { archive: &archive, volume, disc: disc.as_deref() };
    T::build(key, &from).map_err(|e| format!("{} {key:?}: {e}", std::any::type_name::<T>()))
}

macro_rules! keyed {
    ($(#[$m:meta])* $name:ident, $ptr:ident) => {
        $(#[$m])*
        pub struct $name<T: Disc>($ptr<Built<T>>);

        impl<T: Disc> $name<T> {
            /// The value `T::build` makes of `key`.
            pub fn build(key: T::Key, from: &Source<'_>) -> Result<Self> {
                let value = T::build(&key, from)?;
                Ok($name($ptr::new(Built { key, value })))
            }

            /// The value `make` builds from `key`, where the caller has
            /// the inputs `T::build` would read already open (the sound's
            /// `SNDDATA.BIN`): `make` must be the function `T::build`
            /// calls, so a load builds the same value.
            pub fn made_by(key: T::Key, make: impl FnOnce(&T::Key) -> Result<T>) -> Result<Self> {
                let value = make(&key)?;
                Ok($name($ptr::new(Built { key, value })))
            }

            /// [`Self::made_by`] for a kind whose make cannot fail: `value`
            /// must be what `T::build` makes of `key`.
            pub fn with(key: T::Key, value: T) -> Self {
                $name($ptr::new(Built { key, value }))
            }

            pub fn key(&self) -> &T::Key {
                &self.0.key
            }

            /// The same value, not only an equal one.
            pub fn ptr_eq(a: &Self, b: &Self) -> bool {
                $ptr::ptr_eq(&a.0, &b.0)
            }
        }

        impl<T: Disc> Clone for $name<T> {
            fn clone(&self) -> Self {
                $name(self.0.clone())
            }
        }

        impl<T: Disc> Deref for $name<T> {
            type Target = T;

            fn deref(&self) -> &T {
                &self.0.value
            }
        }

        impl<T: Disc + PartialEq> PartialEq for $name<T> {
            fn eq(&self, other: &Self) -> bool {
                self.0.value == other.0.value
            }
        }

        impl<T: Disc + Eq> Eq for $name<T> {}

        impl<T: Disc + std::hash::Hash> std::hash::Hash for $name<T> {
            fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
                self.0.value.hash(h);
            }
        }

        impl<T: Disc> fmt::Debug for $name<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({:?})", stringify!($name), self.0.key)
            }
        }

        impl<T: Disc> Serialize for $name<T> {
            fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
                let addr = $ptr::as_ptr(&self.0).addr();
                match seen(addr) {
                    Ok(n) => Wire::<&T::Key>::Again(n).serialize(s),
                    Err(_) => match pooled(addr, TypeId::of::<Self>(), &self.0.key, || Box::new(self.clone())) {
                        Some(slot) => Wire::<&T::Key>::Pool(slot).serialize(s),
                        None => Wire::First(&self.0.key).serialize(s),
                    },
                }
            }
        }

        impl<'de, T: Disc> Deserialize<'de> for $name<T> {
            fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
                match Wire::<T::Key>::deserialize(d)? {
                    Wire::Again(n) => again::<$name<T>>(n).map_err(|e| D::Error::custom(wrong(e))),
                    Wire::Pool(n) => {
                        let at = reserve();
                        let made = from_pool::<$name<T>>(n).map_err(|e| D::Error::custom(wrong(e)))?;
                        keep(at, &made);
                        Ok(made)
                    }
                    Wire::First(key) => {
                        let at = reserve();
                        let value = rebuild::<T>(&key).map_err(|e| D::Error::custom(wrong(e)))?;
                        let made = $name($ptr::new(Built { key, value }));
                        keep(at, &made);
                        Ok(made)
                    }
                }
            }
        }
    };
}

keyed!(
    /// Disc data the game shares: written as its key, built again on a load.
    Keyed,
    Rc
);
keyed!(
    /// [`Keyed`] for data the sound's thread reads too.
    KeyedSync,
    Arc
);

macro_rules! shared {
    ($(#[$m:meta])* $name:ident, $ptr:ident) => {
        $(#[$m])*
        #[derive(Debug, Default)]
        pub struct $name<T>(pub $ptr<T>);

        impl<T> $name<T> {
            pub fn new(value: T) -> Self {
                $name($ptr::new(value))
            }

            /// The same value, not only an equal one.
            pub fn ptr_eq(a: &Self, b: &Self) -> bool {
                $ptr::ptr_eq(&a.0, &b.0)
            }
        }

        impl<T> Clone for $name<T> {
            fn clone(&self) -> Self {
                $name(self.0.clone())
            }
        }

        impl<T> Deref for $name<T> {
            type Target = T;

            fn deref(&self) -> &T {
                &self.0
            }
        }

        impl<T: PartialEq> PartialEq for $name<T> {
            fn eq(&self, other: &Self) -> bool {
                self.0 == other.0
            }
        }

        impl<T> From<T> for $name<T> {
            fn from(value: T) -> Self {
                $name::new(value)
            }
        }

        impl<T: Serialize> Serialize for $name<T> {
            fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
                match seen($ptr::as_ptr(&self.0).addr()) {
                    Ok(n) => Wire::<&T>::Again(n).serialize(s),
                    Err(_) => Wire::First(&*self.0).serialize(s),
                }
            }
        }

        impl<'de, T: DeserializeOwned + 'static> Deserialize<'de> for $name<T> {
            fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
                // The number is taken before the contents are read, as the
                // writer gave it before writing them.
                struct V<T>(std::marker::PhantomData<T>);
                impl<'de, T: DeserializeOwned + 'static> serde::de::Visitor<'de> for V<T> {
                    type Value = $name<T>;

                    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                        f.write_str("a shared value")
                    }

                    fn visit_enum<A: serde::de::EnumAccess<'de>>(self, a: A) -> std::result::Result<Self::Value, A::Error> {
                        use serde::de::VariantAccess;
                        let (variant, body) = a.variant::<u32>()?;
                        match variant {
                            0 => {
                                let at = reserve();
                                let made = $name::new(body.newtype_variant::<T>()?);
                                keep(at, &made);
                                Ok(made)
                            }
                            1 => {
                                let n = body.newtype_variant::<u32>()?;
                                again::<$name<T>>(n).map_err(|e| A::Error::custom(wrong(e)))
                            }
                            v => Err(A::Error::custom(format!("shared value tag {v}"))),
                        }
                    }
                }
                d.deserialize_enum("Wire", &["First", "Again"], V(std::marker::PhantomData))
            }
        }
    };
}

shared!(
    /// A value of the game's own that several parts hold: written once.
    Shared,
    Rc
);
shared!(
    /// [`Shared`] for a value the sound's or the draw's thread reads too.
    SharedSync,
    Arc
);

/// A `&'static` def or table: written as its place among every value of
/// its kind ([`Static::all`]), read back as the same value.
pub trait Static: 'static {
    /// Every value of the kind a state can hold, each once.
    fn all() -> Vec<&'static Self>;
}

/// A volume's table group is written as its place among the state's own
/// volume's and the values every volume has alike: no other volume's are
/// read for it.
impl<T: crate::store::Table> Static for T {
    fn all() -> Vec<&'static T> {
        volume().map(T::of).into_iter().chain([T::shared()]).collect()
    }
}

fn place<T: Static>(v: &'static T) -> std::result::Result<u32, String> {
    let all = T::all();
    let at = all.iter().position(|x| std::ptr::eq(*x, v));
    at.and_then(|n| u32::try_from(n).ok()).ok_or_else(|| format!("a {} not among its kind", std::any::type_name::<T>()))
}

fn at<T: Static>(n: u32) -> std::result::Result<&'static T, String> {
    T::all().get(n as usize).copied().ok_or_else(|| format!("{} {n}: no such one", std::any::type_name::<T>()))
}

/// `#[serde(with = "piney_data::keyed::fixed")]` on a `&'static T`.
pub mod fixed {
    use super::*;

    pub fn serialize<T: Static, S: Serializer>(v: &&'static T, s: S) -> std::result::Result<S::Ok, S::Error> {
        place(*v).map_err(|e| S::Error::custom(wrong(e)))?.serialize(s)
    }

    pub fn deserialize<'de, T: Static, D: Deserializer<'de>>(d: D) -> std::result::Result<&'static T, D::Error> {
        at(u32::deserialize(d)?).map_err(|e| D::Error::custom(wrong(e)))
    }
}

/// `#[serde(with = "piney_data::keyed::fixed_opt")]` on an
/// `Option<&'static T>`.
pub mod fixed_opt {
    use super::*;

    pub fn serialize<T: Static, S: Serializer>(v: &Option<&'static T>, s: S) -> std::result::Result<S::Ok, S::Error> {
        v.map(place).transpose().map_err(|e| S::Error::custom(wrong(e)))?.serialize(s)
    }

    pub fn deserialize<'de, T: Static, D: Deserializer<'de>>(
        d: D,
    ) -> std::result::Result<Option<&'static T>, D::Error> {
        Option::<u32>::deserialize(d)?.map(at).transpose().map_err(|e| D::Error::custom(wrong(e)))
    }
}

/// `#[serde(with = "piney_data::keyed::array")]` on an array longer than
/// serde's own (32): written as a tuple of its elements.
pub mod array {
    use super::*;
    use serde::ser::SerializeTuple;

    pub fn serialize<T: Serialize, S: Serializer, const N: usize>(
        v: &[T; N],
        s: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        let mut t = s.serialize_tuple(N)?;
        for x in v {
            t.serialize_element(x)?;
        }
        t.end()
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>, const N: usize>(
        d: D,
    ) -> std::result::Result<[T; N], D::Error> {
        struct V<T, const N: usize>(std::marker::PhantomData<T>);
        impl<'de, T: Deserialize<'de>, const N: usize> serde::de::Visitor<'de> for V<T, N> {
            type Value = [T; N];

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{N} elements")
            }

            fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut a: A) -> std::result::Result<[T; N], A::Error> {
                let mut v = Vec::with_capacity(N);
                while v.len() < N {
                    v.push(a.next_element()?.ok_or_else(|| A::Error::invalid_length(v.len(), &self))?);
                }
                v.try_into().map_err(|_| A::Error::custom("an array's length"))
            }
        }
        d.deserialize_tuple(N, V::<T, N>(std::marker::PhantomData))
    }
}

/// `#[serde(with = "piney_data::keyed::array2")]` on an array of arrays
/// whose inner length is past serde's own.
pub mod array2 {
    use super::*;

    #[derive(Serialize, Deserialize)]
    #[serde(transparent, bound(serialize = "T: Serialize", deserialize = "T: Deserialize<'de>"))]
    struct Row<T, const M: usize>(#[serde(with = "array")] [T; M]);

    pub fn serialize<T: Serialize + Clone, S: Serializer, const M: usize, const N: usize>(
        v: &[[T; M]; N],
        s: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        let rows: [Row<T, M>; N] = std::array::from_fn(|i| Row(v[i].clone()));
        array::serialize(&rows, s)
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>, const M: usize, const N: usize>(
        d: D,
    ) -> std::result::Result<[[T; M]; N], D::Error> {
        let rows: [Row<T, M>; N] = array::deserialize(d)?;
        Ok(rows.map(|r| r.0))
    }
}

/// Disc data held by value, one per holder, that knows its own key: it is
/// written as that key and built again on a load. A kind's own `Serialize`
/// and `Deserialize` call [`by_key::serialize`] and [`by_key::deserialize`].
pub trait OwnKey: Disc {
    fn own_key(&self) -> &Self::Key;
}

pub mod by_key {
    use super::*;

    pub fn serialize<T: OwnKey, S: Serializer>(v: &T, s: S) -> std::result::Result<S::Ok, S::Error> {
        v.own_key().serialize(s)
    }

    pub fn deserialize<'de, T: OwnKey, D: Deserializer<'de>>(d: D) -> std::result::Result<T, D::Error> {
        let key = T::Key::deserialize(d)?;
        rebuild::<T>(&key).map_err(|e| D::Error::custom(wrong(e)))
    }
}

/// The names a state has read back, each kept once for the run.
static NAMES: std::sync::Mutex<Vec<&'static str>> = std::sync::Mutex::new(Vec::new());

/// The longest name a state holds (a file stem, a label, a def's name).
const NAME_MAX: usize = 255;

/// `name` as a `&'static str`: the one kept before, or kept now. A run
/// keeps each distinct name once, however many states it loads (or names
/// the game builds, as `DUNGEON::ChangeClut` builds a palette's).
pub fn intern(name: &str) -> std::result::Result<&'static str, String> {
    if name.len() > NAME_MAX {
        return Err(format!("a name of {} bytes", name.len()));
    }
    let mut names = NAMES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(&kept) = names.iter().find(|&&n| n == name) {
        return Ok(kept);
    }
    let kept: &'static str = Box::leak(name.into());
    names.push(kept);
    Ok(kept)
}

/// A `&'static str` the game's state holds (a file stem, a label), spelled
/// so serde's derive does not take it as borrowed from the state's bytes.
pub type Name = &'static str;

/// `#[serde(with = "piney_data::keyed::name")]` on a [`Name`]: written as
/// its text.
pub mod name {
    use super::*;

    pub fn serialize<S: Serializer>(v: &&'static str, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_str(v)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<&'static str, D::Error> {
        intern(&String::deserialize(d)?).map_err(|e| D::Error::custom(wrong(e)))
    }
}

/// [`name`] for an `Option<&'static str>`.
pub mod name_opt {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<&'static str>, s: S) -> std::result::Result<S::Ok, S::Error> {
        v.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<&'static str>, D::Error> {
        Option::<String>::deserialize(d)?.as_deref().map(intern).transpose().map_err(|e| D::Error::custom(wrong(e)))
    }
}

/// [`name`] for an array of names.
pub mod names {
    use super::*;

    pub fn serialize<S: Serializer, const N: usize>(v: &[Name; N], s: S) -> std::result::Result<S::Ok, S::Error> {
        v.as_slice().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, const N: usize>(d: D) -> std::result::Result<[Name; N], D::Error> {
        let read: Vec<String> = Vec::deserialize(d)?;
        let kept: std::result::Result<Vec<Name>, String> = read.iter().map(|n| intern(n)).collect();
        let kept = kept.map_err(|e| D::Error::custom(wrong(e)))?;
        kept.try_into().map_err(|v: Vec<Name>| D::Error::invalid_length(v.len(), &"the array's names"))
    }
}

/// [`name_opt`] for an array of names that may be absent.
pub mod names_opt {
    use super::*;

    pub fn serialize<S: Serializer, const N: usize>(
        v: &[Option<Name>; N],
        s: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        v.as_slice().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>, const N: usize>(
        d: D,
    ) -> std::result::Result<[Option<Name>; N], D::Error> {
        let read: Vec<Option<String>> = Vec::deserialize(d)?;
        let kept: std::result::Result<Vec<Option<Name>>, String> =
            read.iter().map(|n| n.as_deref().map(intern).transpose()).collect();
        let kept = kept.map_err(|e| D::Error::custom(wrong(e)))?;
        kept.try_into().map_err(|v: Vec<Option<Name>>| D::Error::invalid_length(v.len(), &"the array's names"))
    }
}

/// A `'static` value a state writes by what it holds and reads back as a
/// `'static` one again: a name, a list of names, a def's list of steps.
/// Each list read is kept once a run, as [`name`] keeps names.
pub trait Wired: Sized + 'static {
    type Wire: Serialize + DeserializeOwned;

    fn wire(&self) -> Self::Wire;
    fn unwire(wire: Self::Wire) -> std::result::Result<Self, String>;
}

impl Wired for Name {
    type Wire = String;

    fn wire(&self) -> String {
        self.to_string()
    }

    fn unwire(wire: String) -> std::result::Result<Name, String> {
        intern(&wire)
    }
}

impl<T: Wired> Wired for Option<T> {
    type Wire = Option<T::Wire>;

    fn wire(&self) -> Self::Wire {
        self.as_ref().map(T::wire)
    }

    fn unwire(wire: Self::Wire) -> std::result::Result<Self, String> {
        wire.map(T::unwire).transpose()
    }
}

impl<T: Wired> Wired for Vec<T> {
    type Wire = Vec<T::Wire>;

    fn wire(&self) -> Self::Wire {
        self.iter().map(T::wire).collect()
    }

    fn unwire(wire: Self::Wire) -> std::result::Result<Self, String> {
        wire.into_iter().map(T::unwire).collect()
    }
}

impl<T: Wired + PartialEq + Send + Sync> Wired for &'static [T] {
    type Wire = Vec<T::Wire>;

    fn wire(&self) -> Self::Wire {
        self.iter().map(T::wire).collect()
    }

    fn unwire(wire: Self::Wire) -> std::result::Result<Self, String> {
        intern_slice(Vec::<T>::unwire(wire)?)
    }
}

impl<T: Wired, const N: usize> Wired for [T; N] {
    type Wire = Vec<T::Wire>;

    fn wire(&self) -> Self::Wire {
        self.iter().map(T::wire).collect()
    }

    fn unwire(wire: Self::Wire) -> std::result::Result<Self, String> {
        let v = Vec::<T>::unwire(wire)?;
        v.try_into().map_err(|v: Vec<T>| format!("{} items for {N}", v.len()))
    }
}

impl<A: Wired, B: Wired> Wired for (A, B) {
    type Wire = (A::Wire, B::Wire);

    fn wire(&self) -> Self::Wire {
        (self.0.wire(), self.1.wire())
    }

    fn unwire(wire: Self::Wire) -> std::result::Result<Self, String> {
        Ok((A::unwire(wire.0)?, B::unwire(wire.1)?))
    }
}

impl<A: Wired, B: Wired, C: Wired> Wired for (A, B, C) {
    type Wire = (A::Wire, B::Wire, C::Wire);

    fn wire(&self) -> Self::Wire {
        (self.0.wire(), self.1.wire(), self.2.wire())
    }

    fn unwire(wire: Self::Wire) -> std::result::Result<Self, String> {
        Ok((A::unwire(wire.0)?, B::unwire(wire.1)?, C::unwire(wire.2)?))
    }
}

impl<K: Wired + Eq + std::hash::Hash, V: Wired> Wired for std::collections::HashMap<K, V> {
    type Wire = Vec<(K::Wire, V::Wire)>;

    fn wire(&self) -> Self::Wire {
        self.iter().map(|(k, v)| (k.wire(), v.wire())).collect()
    }

    fn unwire(wire: Self::Wire) -> std::result::Result<Self, String> {
        wire.into_iter().map(|(k, v)| Ok((K::unwire(k)?, V::unwire(v)?))).collect()
    }
}

/// A plain value as [`Wired`]: written as itself.
#[macro_export]
macro_rules! wired_plain {
    ($($t:ty),*) => {$(
        impl $crate::keyed::Wired for $t {
            type Wire = $t;

            fn wire(&self) -> $t {
                self.clone()
            }

            fn unwire(wire: $t) -> std::result::Result<$t, String> {
                Ok(wire)
            }
        }
    )*};
}

wired_plain!(bool, i16, i32, u8, u16, u32, f32, String, glam::Vec3, glam::Vec4);

/// The lists a state has read back, each kept once for the run.
static SLICES: std::sync::Mutex<Vec<&'static (dyn Any + Send + Sync)>> = std::sync::Mutex::new(Vec::new());

/// The longest list a state holds.
const SLICE_MAX: usize = 4096;

fn intern_slice<T: PartialEq + Send + Sync + 'static>(v: Vec<T>) -> std::result::Result<&'static [T], String> {
    if v.len() > SLICE_MAX {
        return Err(format!("a list of {} items", v.len()));
    }
    let mut kept = SLICES.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let found = kept.iter().find_map(|k| k.downcast_ref::<&'static [T]>().filter(|s| ***s == *v));
    if let Some(&s) = found {
        return Ok(s);
    }
    let s: &'static [T] = Box::leak(v.into_boxed_slice());
    kept.push(Box::leak(Box::new(s)));
    Ok(s)
}

/// `#[serde(with = "piney_data::keyed::wired")]` on a [`Wired`] value.
pub mod wired {
    use super::*;

    pub fn serialize<T: Wired, S: Serializer>(v: &T, s: S) -> std::result::Result<S::Ok, S::Error> {
        v.wire().serialize(s)
    }

    pub fn deserialize<'de, T: Wired, D: Deserializer<'de>>(d: D) -> std::result::Result<T, D::Error> {
        T::unwire(T::Wire::deserialize(d)?).map_err(|e| D::Error::custom(wrong(e)))
    }
}

/// Disc data a holder keeps by value that is its volume's alone (a table
/// set built by `of(volume)` and never changed): written as nothing and
/// built again for the state's volume.
pub trait OfVolume: Sized {
    fn of_volume(v: Volume) -> Self;
}

/// `#[serde(with = "piney_data::keyed::of_volume")]` on an [`OfVolume`].
pub mod of_volume {
    use super::*;

    pub fn serialize<T: OfVolume, S: Serializer>(_: &T, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_unit()
    }

    pub fn deserialize<'de, T: OfVolume, D: Deserializer<'de>>(d: D) -> std::result::Result<T, D::Error> {
        <()>::deserialize(d)?;
        let v = volume().ok_or_else(|| D::Error::custom(wrong("a volume's tables read outside a state".into())))?;
        Ok(T::of_volume(v))
    }
}

/// [`by_key`] for an `Arc` of the kind, as one holder keeps it.
pub mod by_key_arc {
    use super::*;

    pub fn serialize<T: OwnKey, S: Serializer>(v: &Arc<T>, s: S) -> std::result::Result<S::Ok, S::Error> {
        by_key::serialize(&**v, s)
    }

    pub fn deserialize<'de, T: OwnKey, D: Deserializer<'de>>(d: D) -> std::result::Result<Arc<T>, D::Error> {
        by_key::deserialize(d).map(Arc::new)
    }
}

/// `#[serde(with = "piney_data::keyed::archive")]` on an archive: written
/// as its [`Origin`], and a load holds the disc's own or one read again
/// ([`archive_for`]).
pub mod archive {
    use super::*;

    pub fn serialize<S: Serializer>(a: &Arc<Archive>, s: S) -> std::result::Result<S::Ok, S::Error> {
        a.origin().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Arc<Archive>, D::Error> {
        let origin = Origin::deserialize(d)?;
        archive_for(&origin).map_err(|e| D::Error::custom(wrong(e)))
    }
}

/// The running game's place, read where a state holds one: written as
/// nothing (a path is the player's machine's, not the game's), read as
/// the disc a state is read against.
pub mod disc {
    use super::*;

    pub fn serialize<S: Serializer>(_: &Path, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_unit()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<PathBuf, D::Error> {
        <()>::deserialize(d)?;
        let disc = READING.with(|r| r.borrow().as_ref().and_then(|r| r.disc.clone()));
        disc.ok_or_else(|| D::Error::custom(wrong("no disc to read the state against".into())))
    }
}

/// [`disc`] for an `Option<PathBuf>`: written as whether there was one.
pub mod disc_opt {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<PathBuf>, s: S) -> std::result::Result<S::Ok, S::Error> {
        v.is_some().serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<PathBuf>, D::Error> {
        if !bool::deserialize(d)? {
            return Ok(None);
        }
        let disc = READING.with(|r| r.borrow().as_ref().and_then(|r| r.disc.clone()));
        disc.map(Some).ok_or_else(|| D::Error::custom(wrong("no disc to read the state against".into())))
    }
}

/// A memory card's folder: written as nothing, read as the running game's
/// card (the port's, not the game's).
pub mod card {
    use super::*;

    pub fn serialize<S: Serializer>(_: &Option<PathBuf>, s: S) -> std::result::Result<S::Ok, S::Error> {
        s.serialize_unit()
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<PathBuf>, D::Error> {
        <()>::deserialize(d)?;
        Ok(READING.with(|r| r.borrow().as_ref().and_then(|r| r.card.clone())))
    }
}

/// [`archive`] for an `Option<Arc<Archive>>`.
pub mod archive_opt {
    use super::*;

    pub fn serialize<S: Serializer>(v: &Option<Arc<Archive>>, s: S) -> std::result::Result<S::Ok, S::Error> {
        v.as_ref().map(|a| a.origin()).serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<Arc<Archive>>, D::Error> {
        let origin = Option::<Origin>::deserialize(d)?;
        origin.map(|o| archive_for(&o).map_err(|e| D::Error::custom(wrong(e)))).transpose()
    }
}

/// What a part names when it cannot go into a state on disk: shown as the
/// reason the state was not written. Only a harness's stand-in (the field
/// UI's fixed numbers, a closure) is one; every part of the game is keyed.
pub trait Unwritten {
    const WHY: &'static str;
}

/// `#[serde(with = "piney_data::keyed::unwritten")]` on a part a state on
/// disk cannot hold yet: writing fails with its [`Unwritten::WHY`] (and
/// nothing is written), reading one fails.
pub mod unwritten {
    use super::*;

    pub fn serialize<T: Unwritten, S: Serializer>(_: &T, _: S) -> std::result::Result<S::Ok, S::Error> {
        Err(S::Error::custom(wrong(T::WHY.to_string())))
    }

    pub fn deserialize<'de, T: Unwritten, D: Deserializer<'de>>(_: D) -> std::result::Result<T, D::Error> {
        Err(D::Error::custom(wrong(T::WHY.to_string())))
    }
}

#[cfg(test)]
mod tests;
