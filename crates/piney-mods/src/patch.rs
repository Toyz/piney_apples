//! Patches in the BPS format: how one file differs from another. A mod hands
//! on one of these where the whole of its file would hand on the game's too.
//!
//! `BPS1`, the sizes of the two files and of a note, the note, the steps the
//! new file is put together by, and the CRC-32 of the old file, of the new and
//! of the patch up to there.

use std::fmt;

const MAGIC: &[u8] = b"BPS1";
/// The three sums at the end.
const SUMS: usize = 12;

/// What the two low bits of a step say it does; the rest is its length less one.
const AS_IT_IS: u64 = 0;
const NEW: u64 = 1;
const FROM_OLD: u64 = 2;
const FROM_NEW: u64 = 3;

/// Why a patch does not give a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unfit {
    /// It is no BPS patch, or one that was cut short or changed.
    Broken,
    /// It is for another file than the one it was put to.
    Another,
    /// What it gives is past the size asked for.
    Large,
}

impl fmt::Display for Unfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Unfit::Broken => "it is no BPS patch, or a damaged one",
            Unfit::Another => "it is made for another file than this disc's",
            Unfit::Large => "what it makes is too large",
        })
    }
}

impl std::error::Error for Unfit {}

/// The CRC-32 of `bytes`.
pub fn sum(bytes: &[u8]) -> u32 {
    let mut crc = flate2::Crc::new();
    crc.update(bytes);
    crc.sum()
}

/// What `patch` makes of `old`, at most `largest` bytes.
pub fn apply(patch: &[u8], old: &[u8], largest: usize) -> Result<Vec<u8>, Unfit> {
    let (body, sums) = patch.split_last_chunk::<SUMS>().ok_or(Unfit::Broken)?;
    let [old_sum, new_sum, own_sum] =
        [0, 4, 8].map(|at| u32::from_le_bytes([sums[at], sums[at + 1], sums[at + 2], sums[at + 3]]));
    if !body.starts_with(MAGIC) || sum(&patch[..patch.len() - 4]) != own_sum {
        return Err(Unfit::Broken);
    }
    let mut steps = Steps(&body[MAGIC.len()..]);
    let (old_size, new_size, note) = (steps.number()?, steps.number()?, steps.number()?);
    if old_size != old.len() as u64 || sum(old) != old_sum {
        return Err(Unfit::Another);
    }
    let new_size = usize::try_from(new_size).ok().filter(|&n| n <= largest).ok_or(Unfit::Large)?;
    steps.take(note)?;
    let mut new = Vec::with_capacity(new_size);
    let (mut in_old, mut in_new) = (0u64, 0u64);
    while !steps.0.is_empty() {
        let step = steps.number()?;
        let length = (step >> 2) + 1;
        if length > (new_size - new.len()) as u64 {
            return Err(Unfit::Broken);
        }
        match step & 3 {
            AS_IT_IS => new.extend_from_slice(part(old, new.len() as u64, length)?),
            NEW => new.extend_from_slice(steps.take(length)?),
            FROM_OLD => {
                in_old = steps.moved(in_old)?;
                new.extend_from_slice(part(old, in_old, length)?);
                in_old += length;
            }
            FROM_NEW.. => {
                in_new = steps.moved(in_new)?;
                // It may run on into what it writes itself.
                for at in in_new..in_new + length {
                    let byte = usize::try_from(at).ok().and_then(|at| new.get(at)).copied();
                    new.push(byte.ok_or(Unfit::Broken)?);
                }
                in_new += length;
            }
        }
    }
    if new.len() == new_size && sum(&new) == new_sum { Ok(new) } else { Err(Unfit::Broken) }
}

fn part(of: &[u8], from: u64, length: u64) -> Result<&[u8], Unfit> {
    let range = usize::try_from(from).ok().zip(usize::try_from(from.saturating_add(length)).ok());
    range.and_then(|(from, to)| of.get(from..to)).ok_or(Unfit::Broken)
}

/// What is left of a patch's steps.
struct Steps<'a>(&'a [u8]);

impl<'a> Steps<'a> {
    fn take(&mut self, length: u64) -> Result<&'a [u8], Unfit> {
        let split = usize::try_from(length).ok().and_then(|n| self.0.split_at_checked(n));
        let (taken, left) = split.ok_or(Unfit::Broken)?;
        self.0 = left;
        Ok(taken)
    }

    /// A number: seven bits a byte, the low ones first, the last byte marked.
    /// Each byte but the last also stands for one more, so none has two forms.
    fn number(&mut self) -> Result<u64, Unfit> {
        let (mut n, mut unit) = (0u64, 1u64);
        loop {
            let byte = self.take(1)?[0];
            let part = u64::from(byte & 0x7f).checked_mul(unit);
            n = part.and_then(|part| n.checked_add(part)).ok_or(Unfit::Broken)?;
            if byte & 0x80 != 0 {
                return Ok(n);
            }
            unit = unit.checked_mul(0x80).ok_or(Unfit::Broken)?;
            n = n.checked_add(unit).ok_or(Unfit::Broken)?;
        }
    }

    /// `from`, moved as the next number says: its low bit is the sign.
    fn moved(&mut self, from: u64) -> Result<u64, Unfit> {
        let by = self.number()?;
        let to = if by & 1 == 0 { from.checked_add(by >> 1) } else { from.checked_sub(by >> 1) };
        to.ok_or(Unfit::Broken)
    }
}

/// How many bytes in a row are looked for in the old file, and the fewest that
/// are taken from another place in it.
const ALIKE: usize = 16;
/// How many places are tried for the longest.
const TRIES: usize = 48;

/// The patch that makes `new` of `old`.
pub fn make(old: &[u8], new: &[u8]) -> Vec<u8> {
    let places = Places::of(old);
    let mut out = MAGIC.to_vec();
    for n in [old.len(), new.len(), 0] {
        number(&mut out, n as u64);
    }
    // Those not yet written, that the old file does not have.
    let mut own = 0;
    let (mut at, mut in_old) = (0, 0);
    while at < new.len() {
        let here = alike(old.get(at..).unwrap_or(&[]), &new[at..]);
        let there = places.longest(&new[at..]);
        let (length, from) = match there {
            Some((length, from)) if length > here => (length, Some(from)),
            _ => (here, None),
        };
        // A step for less costs more than the bytes.
        if length < if from.is_some() { ALIKE } else { 4 } {
            at += 1;
            continue;
        }
        write_own(&mut out, &new[own..at]);
        let kind = if from.is_some() { FROM_OLD } else { AS_IT_IS };
        number(&mut out, (length as u64 - 1) << 2 | kind);
        if let Some(from) = from {
            number(&mut out, (from.abs_diff(in_old) as u64) << 1 | u64::from(from < in_old));
            in_old = from + length;
        }
        at += length;
        own = at;
    }
    write_own(&mut out, &new[own..]);
    out.extend(sum(old).to_le_bytes());
    out.extend(sum(new).to_le_bytes());
    out.extend(sum(&out).to_le_bytes());
    out
}

fn write_own(out: &mut Vec<u8>, bytes: &[u8]) {
    if !bytes.is_empty() {
        number(out, (bytes.len() as u64 - 1) << 2 | NEW);
        out.extend_from_slice(bytes);
    }
}

fn number(out: &mut Vec<u8>, mut n: u64) {
    loop {
        let low = (n & 0x7f) as u8;
        n >>= 7;
        if n == 0 {
            out.push(low | 0x80);
            return;
        }
        out.push(low);
        n -= 1;
    }
}

/// How many bytes the two begin with alike.
fn alike(a: &[u8], b: &[u8]) -> usize {
    a.iter().zip(b).take_while(|(a, b)| a == b).count()
}

/// Where each [`ALIKE`] bytes of a file are: for each sum of such the last
/// place, and for each place the one before it with that sum.
struct Places<'a> {
    of: &'a [u8],
    last: Vec<u32>,
    before: Vec<u32>,
}

impl Places<'_> {
    const NONE: u32 = u32::MAX;
    const BITS: u32 = 18;

    fn of(of: &[u8]) -> Places<'_> {
        let mut last = vec![Self::NONE; 1 << Self::BITS];
        let count = (of.len() + 1).saturating_sub(ALIKE).min(Self::NONE as usize);
        let mut before = vec![Self::NONE; count];
        for (at, before) in before.iter_mut().enumerate() {
            let slot = &mut last[Self::slot(&of[at..])];
            *before = std::mem::replace(slot, at as u32);
        }
        Places { of, last, before }
    }

    /// The slot of the first [`ALIKE`] of `bytes`.
    fn slot(bytes: &[u8]) -> usize {
        let word = |at: usize| u64::from_le_bytes(std::array::from_fn(|i| bytes[at + i]));
        let mixed = (word(0) ^ word(8).rotate_left(29)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        (mixed >> (64 - Self::BITS)) as usize
    }

    /// The longest run in the file that `bytes` begin with, and where it is.
    fn longest(&self, bytes: &[u8]) -> Option<(usize, usize)> {
        if bytes.len() < ALIKE {
            return None;
        }
        let first = self.last[Self::slot(bytes)];
        let next = |&at: &u32| self.before.get(at as usize).copied().filter(|&at| at != Self::NONE);
        let all = std::iter::successors(Some(first).filter(|&at| at != Self::NONE), next).take(TRIES);
        all.map(|at| (alike(&self.of[at as usize..], bytes), at as usize)).max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bytes with no order in them, the same each time.
    fn noise(count: usize, mut seed: u32) -> Vec<u8> {
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            seed as u8
        };
        (0..count).map(|_| next()).collect()
    }

    /// A patch gives back the file it was made from, and holds what is new in
    /// it and little else.
    #[test]
    fn a_patch_gives_the_new_file() {
        let old = noise(100_000, 1);
        let mut moved = old.clone();
        moved.splice(5_000..5_000, noise(700, 2));
        moved[60_000] ^= 1;
        moved.drain(80_000..90_000);
        let news = [old.clone(), Vec::new(), noise(300, 3), moved, vec![0; 5_000], [&old[..], &old[..]].concat()];
        for (i, new) in news.iter().enumerate() {
            let patch = make(&old, new);
            assert_eq!(apply(&patch, &old, 1 << 20).as_deref(), Ok(&new[..]), "{i}");
            let own = [0, 0, 300, 701, 5_000, 0][i];
            assert!(patch.len() < own + 80, "{i}: {}", patch.len());
        }
        assert_eq!(apply(&make(&[], &old), &[], 1 << 20), Ok(old));
    }

    /// One put together by hand, with a run that reads what it writes.
    #[test]
    fn a_run_goes_on_into_itself() {
        let (old, new) = (b"abcdef", b"abXYXYXYXYcd");
        let mut patch = b"BPS1".to_vec();
        for n in [6, 12, 2] {
            number(&mut patch, n);
        }
        patch.extend(b"hi");
        number(&mut patch, 1 << 2 | AS_IT_IS);
        number(&mut patch, 1 << 2 | NEW);
        patch.extend(b"XY");
        number(&mut patch, 5 << 2 | FROM_NEW);
        number(&mut patch, 2 << 1);
        number(&mut patch, 1 << 2 | FROM_OLD);
        number(&mut patch, 2 << 1);
        for s in [sum(old), sum(new)] {
            patch.extend(s.to_le_bytes());
        }
        patch.extend(sum(&patch).to_le_bytes());
        assert_eq!(apply(&patch, old, 100).as_deref(), Ok(&new[..]));
    }

    /// Numbers past a byte's seven bits, there and back.
    #[test]
    fn numbers_are_read_as_written() {
        for n in [0, 1, 127, 128, 16_511, 16_512, 1 << 40] {
            let mut out = Vec::new();
            number(&mut out, n);
            assert_eq!(Steps(&out).number(), Ok(n));
        }
        assert_eq!(Steps(&[0x7f; 20]).number(), Err(Unfit::Broken));
    }

    /// One for another file, one that was damaged and one that makes too much
    /// are each told apart; no byte changed anywhere gives a file.
    #[test]
    fn a_wrong_patch_gives_nothing() {
        let (old, new) = (noise(500, 4), noise(400, 5));
        let patch = make(&old, &new);
        assert_eq!(apply(&patch, &new, 1 << 20), Err(Unfit::Another));
        assert_eq!(apply(&patch, &old, 399), Err(Unfit::Large));
        for at in 0..patch.len() {
            let mut bad = patch.clone();
            bad[at] ^= 0x10;
            assert_eq!(apply(&bad, &old, 1 << 20), Err(Unfit::Broken), "{at}");
            assert_eq!(apply(&patch[..at], &old, 1 << 20), Err(Unfit::Broken), "{at}");
            // The sums made right again: whatever the steps then say, it ends.
            let end = bad.len() - 4;
            let own = sum(&bad[..end]).to_le_bytes();
            bad[end..].copy_from_slice(&own);
            assert!(at >= end || apply(&bad, &old, 1 << 20) != Ok(new.clone()), "{at}");
        }
    }
}
