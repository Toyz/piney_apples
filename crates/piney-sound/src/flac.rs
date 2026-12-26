//! A 16-bit FLAC writer for the sounds a player takes from their disc
//! (docs/port/sounds.md): the format's own fixed predictors and Rice codes,
//! which make music about half as large as a WAV and take comments, so a file
//! can say where it goes round.

/// The frames in a block.
const BLOCK: usize = 4096;
/// The highest fixed predictor.
const MOST_ORDER: usize = 4;
/// The largest Rice parameter four bits hold; fifteen means another thing.
const MOST_RICE: u32 = 14;

/// `pcm`, 48 kHz and interleaved when `channels` is 2, with `comments` as
/// (name, value).
pub fn encode(pcm: &[i16], channels: usize, comments: &[(&str, String)]) -> Vec<u8> {
    let mut out = b"fLaC".to_vec();
    let mut info = Bits::default();
    info.put(BLOCK as u64, 16);
    info.put(BLOCK as u64, 16);
    // The smallest and the largest frame: not said.
    info.put(0, 48);
    info.put(u64::from(crate::RATE), 20);
    info.put(channels as u64 - 1, 3);
    info.put(16 - 1, 5);
    info.put((pcm.len() / channels) as u64, 36);
    // Nor the MD5 of it all.
    info.put(0, 64);
    info.put(0, 64);
    metadata(&mut out, 0, &info.done());
    let mut said = Vec::new();
    let mut text = |s: &str| {
        said.extend((s.len() as u32).to_le_bytes());
        said.extend(s.as_bytes());
    };
    text("piney apples");
    let lines: Vec<String> = comments.iter().map(|(name, value)| format!("{name}={value}")).collect();
    let mut rest = (lines.len() as u32).to_le_bytes().to_vec();
    for l in &lines {
        rest.extend((l.len() as u32).to_le_bytes());
        rest.extend(l.as_bytes());
    }
    said.extend(rest);
    metadata(&mut out, 0x80 | 4, &said);
    for (n, block) in pcm.chunks(BLOCK * channels).enumerate() {
        frame(&mut out, n as u64, block, channels);
    }
    out
}

/// A metadata block, `kind`'s top bit set on the last.
fn metadata(out: &mut Vec<u8>, kind: u8, body: &[u8]) {
    out.push(kind);
    out.extend(&(body.len() as u32).to_be_bytes()[1..]);
    out.extend(body);
}

/// Block `n` of the sound.
fn frame(out: &mut Vec<u8>, n: u64, pcm: &[i16], channels: usize) {
    let frames = pcm.len() / channels;
    let side = |c: usize| pcm.iter().skip(c).step_by(channels).map(|&s| i32::from(s)).collect::<Vec<_>>();
    let mut parts = vec![Part::of(side(0), 16)];
    let mut assignment = channels as u64 - 1;
    if channels == 2 {
        parts.push(Part::of(side(1), 16));
        let (l, r) = (&parts[0].samples, &parts[1].samples);
        let middle = Part::of(l.iter().zip(r).map(|(l, r)| (l + r) >> 1).collect(), 16);
        let apart = Part::of(l.iter().zip(r).map(|(l, r)| l - r).collect(), 17);
        if middle.cost + apart.cost < parts[0].cost + parts[1].cost {
            (parts, assignment) = (vec![middle, apart], 0b1010);
        }
    }
    let mut head = Bits::default();
    head.put(0b1111_1111_1111_1000, 16);
    head.put(if frames == BLOCK { 0b1100 } else { 0b0111 }, 4);
    head.put(0b1010, 4);
    head.put(assignment, 4);
    head.put(0b1000, 4);
    number(&mut head, n);
    if frames != BLOCK {
        head.put(frames as u64 - 1, 16);
    }
    let mut head = head.done();
    head.push(sum(&head, 8, 0x07) as u8);
    let mut body = Bits { bytes: head, ..Bits::default() };
    for p in &parts {
        p.write(&mut body);
    }
    let mut whole = body.done();
    whole.extend((sum(&whole, 16, 0x8005) as u16).to_be_bytes());
    out.extend(whole);
}

/// A block's number, as UTF-8 writes a character of that number.
fn number(bits: &mut Bits, n: u64) {
    if n < 0x80 {
        bits.put(n, 8);
        return;
    }
    // Six bits in each byte after the first, whose ones count the bytes.
    let more = (1..7).find(|m| n >> (6 * m) < 1 << (6 - m)).unwrap_or(6);
    let ones = (0xff00u64 >> (more + 1)) & 0xff;
    bits.put(ones | n >> (6 * more), 8);
    for k in (0..more).rev() {
        bits.put(0x80 | n >> (6 * k) & 0x3f, 8);
    }
}

/// A CRC of `bits` bits, the first bit the highest.
fn sum(bytes: &[u8], bits: u32, polynomial: u32) -> u32 {
    let top = 1 << (bits - 1);
    let step = |crc: u32, _| if crc & top != 0 { crc << 1 ^ polynomial } else { crc << 1 };
    let mask = (1 << bits) - 1;
    bytes.iter().fold(0, |crc, &b| (0..8).fold(crc ^ u32::from(b) << (bits - 8), step) & mask)
}

/// One channel of a block and what is left of it after the predictor that
/// leaves least.
struct Part {
    samples: Vec<i32>,
    width: u32,
    order: usize,
    left: Vec<i32>,
    cost: u64,
}

impl Part {
    fn of(samples: Vec<i32>, width: u32) -> Part {
        let most = MOST_ORDER.min(samples.len().saturating_sub(1));
        let mut left = samples.clone();
        let mut best: Option<(u64, usize, Vec<i32>)> = None;
        for order in 0..=most {
            if order > 0 {
                // Each predictor's rest is the differences of the last one's.
                left = left.windows(2).map(|w| w[1] - w[0]).collect();
            }
            let cost = left.iter().map(|&r| u64::from(r.unsigned_abs())).sum();
            if best.as_ref().is_none_or(|(least, ..)| cost < *least) {
                best = Some((cost, order, left.clone()));
            }
        }
        let (cost, order, left) = best.unwrap_or_default();
        Part { samples, width, order, left, cost }
    }

    fn write(&self, bits: &mut Bits) {
        // The fixed predictor of that order, nothing wasted.
        bits.put((0b001000 | self.order as u64) << 1, 8);
        for &s in &self.samples[..self.order] {
            bits.put(s as u64 & ((1 << self.width) - 1), self.width);
        }
        let frames = self.samples.len();
        let fits = |p: &u32| frames.is_multiple_of(1 << p) && frames >> p > MOST_ORDER;
        let partitions = (0..=5).rev().find(fits).unwrap_or(0);
        bits.put(u64::from(partitions), 6);
        let mut left = &self.left[..];
        for n in 0..1 << partitions {
            let here = (frames >> partitions) - if n == 0 { self.order } else { 0 };
            let (part, rest) = left.split_at(here);
            left = rest;
            rice(bits, part);
        }
    }
}

/// `values` as Rice codes with the parameter that makes them shortest.
fn rice(bits: &mut Bits, values: &[i32]) {
    let folded = |v: i32| (v << 1 ^ v >> 31) as u32;
    let length = |k: u32| values.iter().map(|&v| u64::from((folded(v) >> k) + 1 + k)).sum::<u64>();
    let k = (0..=MOST_RICE).min_by_key(|&k| length(k)).unwrap_or(0);
    bits.put(u64::from(k), 4);
    for &v in values {
        let v = folded(v);
        for _ in 0..(v >> k) / 32 {
            bits.put(0, 32);
        }
        bits.put(1, (v >> k) % 32 + 1);
        bits.put(u64::from(v & ((1 << k) - 1)), k);
    }
}

/// Bits put one after another, the highest first.
#[derive(Default)]
struct Bits {
    bytes: Vec<u8>,
    /// Those not yet a byte, at its low end.
    rest: u64,
    held: u32,
}

impl Bits {
    /// `value`'s low `count` bits, 56 at most, or 64 noughts.
    fn put(&mut self, value: u64, count: u32) {
        if count > 56 {
            self.put(0, count - 32);
            return self.put(value, 32);
        }
        self.rest = self.rest << count | value;
        self.held += count;
        while self.held >= 8 {
            self.held -= 8;
            self.bytes.push((self.rest >> self.held) as u8);
        }
        self.rest &= (1 << self.held) - 1;
    }

    /// The bytes, the last filled up with noughts.
    fn done(mut self) -> Vec<u8> {
        if self.held > 0 {
            self.put(0, 8 - self.held);
        }
        self.bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::{Recording, Turn};

    /// Written and read back, each sample is what it was, and the comments
    /// say where it goes round.
    #[test]
    fn read_back_it_is_the_same() {
        let dir = std::env::temp_dir().join(format!("piney-flac-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut seed = 1u32;
        let mut noise = move |most: i32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) as i32 % (2 * most + 1) - most
        };
        let mut sound = Vec::new();
        for n in 0..70_003 {
            let tone = (20_000.0 * (n as f64 * 0.03).sin()) as i32;
            // Silence, a tone, a tone with noise, noise alone and the widest
            // steps there are; both sides alike, near and unlike.
            let [l, r] = match n / 10_000 {
                0 => [0, 0],
                1 => [tone, tone],
                2 => [tone + noise(300), tone - noise(300)],
                3 => [tone, noise(32_767)],
                4 => [if n % 2 == 0 { 32_767 } else { -32_768 }, if n % 2 == 0 { -32_768 } else { 32_767 }],
                _ => [tone / 9 + noise(3), 5],
            };
            sound.push([l as i16, r as i16]);
        }
        let turn = Turn { from: 48_000, back: Some(68_000) };
        let comments = [("LOOPSTART", "48000".to_string()), ("LOOPLENGTH", "20000".to_string())];
        for frames in [70_003, 8192, 4097, 3] {
            let path = dir.join(format!("{frames}.flac"));
            let bytes = encode(sound[70_003 - frames..].as_flattened(), 2, &comments);
            assert!(frames < 8192 || bytes.len() < frames * 4);
            std::fs::write(&path, bytes).unwrap();
            let (read, said) = Recording::open(&path).whole();
            assert!(read == sound[70_003 - frames..], "{frames} frames read back as {}", read.len());
            assert_eq!(said, Some(turn));
        }
        let mono: Vec<i16> = sound.iter().map(|f| f[1]).collect();
        let path = dir.join("mono.flac");
        std::fs::write(&path, encode(&mono, 1, &[])).unwrap();
        let (read, said) = Recording::open(&path).whole();
        assert!(read.iter().zip(&mono).all(|(f, m)| *f == [*m; 2]) && read.len() == mono.len());
        assert_eq!(said, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
