//! Little-endian reads from bytes: the one reader every crate uses.
//!
//! `read_le` panics past the end, as indexing does; `get_le` gives `None` and
//! `try_le` this crate's [`Error`]. `le_iter` reads every whole value in
//! order, and [`Reader`] walks a buffer front to back.

use crate::{Error, Result};

mod sealed {
    pub trait Sealed {}
}

/// A number that reads from its little-endian bytes.
pub trait Value: Copy + sealed::Sealed {
    /// Its width in bytes.
    const SIZE: usize;
    /// The value in the first `SIZE` bytes, or `None` if there are fewer.
    fn read(b: &[u8]) -> Option<Self>;
}

macro_rules! value {
    ($($t:ty),*) => {$(
        impl sealed::Sealed for $t {}
        impl Value for $t {
            const SIZE: usize = size_of::<$t>();
            #[inline]
            fn read(b: &[u8]) -> Option<Self> {
                b.first_chunk().map(|c| <$t>::from_le_bytes(*c))
            }
        }
    )*};
}
value!(u8, i8, u16, i16, u32, i32, u64, i64, u128, f32);

/// Room for `count` things a file says follow, of at least `each` bytes, when
/// `left` bytes do: a damaged count asks for no more than the file could hold,
/// and the read then ends where the bytes do.
pub(crate) fn room(count: usize, left: usize, each: usize) -> usize {
    count.min(left / each)
}

/// Little-endian reads at a byte offset.
pub trait Le {
    /// The value at `at`, or `None` if it runs past the end.
    fn get_le<T: Value>(&self, at: usize) -> Option<T>;

    /// The value at `at`; panics if it runs past the end.
    #[inline]
    #[track_caller]
    fn read_le<T: Value>(&self, at: usize) -> T {
        self.get_le(at).unwrap_or_else(|| panic!("read of {} bytes at 0x{at:x} runs past the end", T::SIZE))
    }

    /// The value at `at`, or a format error if it runs past the end.
    fn try_le<T: Value>(&self, at: usize) -> Result<T>;

    /// `len` bytes at `at`, or a format error if they run past the end.
    fn try_slice(&self, at: usize, len: usize) -> Result<&[u8]>;

    /// `N` bytes at `at` as an array, or a format error if they run past
    /// the end.
    fn try_array<const N: usize>(&self, at: usize) -> Result<[u8; N]>;

    /// Every whole value from the start, in order; a short tail is dropped.
    fn le_iter<T: Value>(&self) -> impl Iterator<Item = T>;
}

impl Le for [u8] {
    #[inline]
    fn get_le<T: Value>(&self, at: usize) -> Option<T> {
        T::read(self.get(at..)?)
    }

    fn try_le<T: Value>(&self, at: usize) -> Result<T> {
        self.get_le(at).ok_or_else(|| short(at, T::SIZE, self.len()))
    }

    fn try_slice(&self, at: usize, len: usize) -> Result<&[u8]> {
        at.checked_add(len).and_then(|end| self.get(at..end)).ok_or_else(|| short(at, len, self.len()))
    }

    fn try_array<const N: usize>(&self, at: usize) -> Result<[u8; N]> {
        self.get(at..).and_then(<[u8]>::first_chunk).copied().ok_or_else(|| short(at, N, self.len()))
    }

    fn le_iter<T: Value>(&self) -> impl Iterator<Item = T> {
        self.chunks_exact(T::SIZE).filter_map(T::read)
    }
}

fn short(at: usize, len: usize, have: usize) -> Error {
    Error::Format(format!("read of {len} bytes at 0x{at:x} runs past the end (0x{have:x})"))
}

/// A cursor reading values front to back.
#[derive(Clone, Debug)]
pub struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Reader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Reader { data, pos: 0 }
    }

    /// Where the next read starts.
    pub fn pos(&self) -> usize {
        self.pos
    }

    /// The bytes not read yet.
    pub fn rest(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    /// The next value, or a format error at the end.
    pub fn take<T: Value>(&mut self) -> Result<T> {
        let v = self.data.try_le(self.pos)?;
        self.pos += T::SIZE;
        Ok(v)
    }

    /// The next `N` bytes as an array, or a format error at the end.
    pub fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        let a = self.data.try_array(self.pos)?;
        self.pos += N;
        Ok(a)
    }

    /// The next `len` bytes, or a format error at the end.
    pub fn bytes(&mut self, len: usize) -> Result<&'a [u8]> {
        let b = self.data.try_slice(self.pos, len)?;
        self.pos += len;
        Ok(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_ends() {
        let b = [0x34u8, 0x12, 0xff, 0xff, 0x00, 0x00, 0x80, 0x3f];
        assert_eq!(b.read_le::<u16>(0), 0x1234);
        assert_eq!(b.read_le::<i16>(2), -1);
        assert_eq!(b.read_le::<f32>(4), 1.0);
        assert_eq!(b.get_le::<u32>(5), None);
        assert!(b.try_le::<u32>(usize::MAX).is_err());
        assert_eq!(b.le_iter::<u32>().collect::<Vec<_>>(), [0xffff_1234, 0x3f80_0000]);
        assert_eq!(b[..7].le_iter::<u16>().count(), 3);
        let mut r = Reader::new(&b);
        assert_eq!(r.take::<u16>().unwrap(), 0x1234);
        assert_eq!(r.bytes(2).unwrap(), [0xff, 0xff]);
        assert_eq!(r.take::<u32>().unwrap(), 0x3f80_0000);
        assert!(r.take::<u8>().is_err());
    }

    #[test]
    #[should_panic(expected = "runs past the end")]
    fn read_le_panics_past_the_end() {
        [0u8; 3].read_le::<u32>(0);
    }
}
