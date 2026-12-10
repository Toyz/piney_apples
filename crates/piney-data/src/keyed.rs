//! Not the game's: how a save state on disk writes what the running game
//! shares with the disc. Disc data (scene files, banks, tables) is written
//! as the key it was built from, never its bytes, and built again from the
//! build's own data on a load ([`Keyed`], [`Disc`]); the game's own shared
//! values ([`Shared`]) are written once however many hold them; a
//! `&'static` def or table is written as its place among its kind's
//! ([`Static`]). Sharing is kept: two holders of one value hold one again.

use std::any::Any;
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

use crate::archive::Archive;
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
}

/// While a state is written: each shared value's number, by its address.
type Seen = HashMap<usize, u32>;

/// While a state is read: what it builds again from, and each shared value
/// made so far, by number (None while its own contents are read).
struct Reading {
    archive: Arc<Archive>,
    volume: Volume,
    disc: Option<PathBuf>,
    made: Vec<Option<Box<dyn Any>>>,
    /// The first thing found wrong, in words (postcard keeps none).
    wrong: Option<String>,
}

thread_local! {
    static WRITING: RefCell<Option<Seen>> = const { RefCell::new(None) };
    static READING: RefCell<Option<Reading>> = const { RefCell::new(None) };
}


/// `value` as a state file's body holds it: postcard, sharing kept, the
/// disc data as keys, the defs as places among `volume`'s.
pub fn write<T: Serialize>(value: &T, volume: Volume) -> std::result::Result<Vec<u8>, String> {
    let was = WRITING.with(|w| w.borrow_mut().replace(Seen::new()));
    let vol = VOLUME.with(|c| c.replace(Some(volume)));
    let out = postcard::to_allocvec(value);
    VOLUME.with(|c| c.set(vol));
    WRITING.with(|w| *w.borrow_mut() = was);
    out.map_err(|e| e.to_string())
}

/// A state file's body read back against the build's data: its disc data
/// built again from `archive` (and `disc`), shared values shared again.
/// Anything wrong is an error saying what, never a panic.
pub fn read<T: DeserializeOwned>(
    bytes: &[u8],
    archive: Arc<Archive>,
    volume: Volume,
    disc: Option<PathBuf>,
) -> std::result::Result<T, String> {
    let state = Reading { archive, volume, disc, made: Vec::new(), wrong: None };
    let was = READING.with(|r| r.borrow_mut().replace(state));
    let out = postcard::from_bytes(bytes);
    let done = READING.with(|r| std::mem::replace(&mut *r.borrow_mut(), was));
    let wrong = done.and_then(|d| d.wrong);
    out.map_err(|e| wrong.unwrap_or_else(|| e.to_string()))
}

/// `e`, kept as the reason a read failed.
fn wrong(e: String) -> String {
    READING.with(|r| {
        if let Some(r) = r.borrow_mut().as_mut() {
            r.wrong.get_or_insert_with(|| e.clone());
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
            let next = u32::try_from(seen.len()).unwrap_or(u32::MAX);
            match seen.get(&addr) {
                Some(&n) => Ok(n),
                None => {
                    seen.insert(addr, next);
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

        impl<T: Disc> fmt::Debug for $name<T> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({:?})", stringify!($name), self.0.key)
            }
        }

        impl<T: Disc> Serialize for $name<T> {
            fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
                match seen($ptr::as_ptr(&self.0).addr()) {
                    Ok(n) => Wire::<&T::Key>::Again(n).serialize(s),
                    Err(_) => Wire::First(&self.0.key).serialize(s),
                }
            }
        }

        impl<'de, T: Disc> Deserialize<'de> for $name<T> {
            fn deserialize<D: Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
                match Wire::<T::Key>::deserialize(d)? {
                    Wire::Again(n) => again::<$name<T>>(n).map_err(|e| D::Error::custom(wrong(e))),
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
        place(*v).map_err(S::Error::custom)?.serialize(s)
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
        v.map(place).transpose().map_err(S::Error::custom)?.serialize(s)
    }

    pub fn deserialize<'de, T: Static, D: Deserializer<'de>>(d: D) -> std::result::Result<Option<&'static T>, D::Error> {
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

#[cfg(test)]
mod tests;
