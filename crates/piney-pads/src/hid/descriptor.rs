//! A HID report descriptor read as the USB HID 1.11 specification lays it
//! out (section 6.2.2): short items of a tag, a type and 0, 1, 2 or 4 data
//! bytes; long items skipped. Global items (usage page, logical range,
//! report size, id and count, push and pop) carry over; local items
//! (usages, usage ranges) last until the next main item. Each Input main
//! item becomes fields of its report; Output and Feature only move on the
//! offsets of their own reports, which an input report never shares.

use std::collections::BTreeMap;

/// A usage: its page, and its id on the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Usage {
    pub page: u16,
    pub id: u16,
}

/// The pages and usages a gamepad's report is read by (HID Usage Tables).
pub mod usage {
    pub const GENERIC_DESKTOP: u16 = 0x01;
    pub const BUTTON: u16 = 0x09;
    pub const JOYSTICK: u16 = 0x04;
    pub const GAME_PAD: u16 = 0x05;
    /// X, Y, Z, Rx, Ry, Rz, Slider, Dial, Wheel: the axes, in this order.
    pub const X: u16 = 0x30;
    pub const WHEEL: u16 = 0x38;
    pub const HAT_SWITCH: u16 = 0x39;
}

/// What a field holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content {
    /// One value, of this usage (a Variable item).
    Value(Usage),
    /// The index, from the logical minimum, of the usage now on in
    /// `usages`; out of range for none (an Array item).
    Array(Vec<Usage>),
}

/// One value's place in a report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// From the start of the report's data, after its id byte if numbered.
    pub bit: u32,
    pub size: u32,
    pub logical_min: i32,
    pub logical_max: i32,
    pub content: Content,
    /// The top-level application collection it is in.
    pub application: Option<Usage>,
}

/// An input report: its id (0 when the reports are not numbered) and fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Report {
    pub id: u8,
    pub fields: Vec<Field>,
    /// Its data's length in bits, constant padding included.
    pub bits: u32,
}

/// The input reports a descriptor declares, in the order they appear.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Descriptor {
    pub inputs: Vec<Report>,
    /// Report ID items are present: every report starts with its id byte.
    pub numbered: bool,
}

/// Why a descriptor could not be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Malformed {
    pub at: usize,
    pub why: &'static str,
}

impl std::fmt::Display for Malformed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "report descriptor byte {}: {}", self.at, self.why)
    }
}

/// The global items' state (section 6.2.2.7).
#[derive(Clone, Copy, Debug, Default)]
struct Globals {
    page: u16,
    logical_min: i32,
    logical_max: i32,
    size: u32,
    count: u32,
    id: u8,
}

/// The local items' state (section 6.2.2.8), cleared by each main item.
/// A usage with no page of its own (`None`) takes the page in force when
/// the main item comes.
#[derive(Debug, Default)]
struct Locals {
    usages: Vec<(Option<u16>, u16)>,
    min: Option<(Option<u16>, u16)>,
    max: Option<(Option<u16>, u16)>,
}

impl Locals {
    /// The usages in declared order, ranges expanded.
    fn resolve(&self, page: u16) -> Vec<Usage> {
        let full = |(p, id): (Option<u16>, u16)| Usage { page: p.unwrap_or(page), id };
        let mut out: Vec<Usage> = self.usages.iter().copied().map(full).collect();
        if let (Some(lo), Some(hi)) = (self.min, self.max) {
            let (lo, hi) = (full(lo), full(hi));
            out.extend((lo.id..=hi.id.max(lo.id)).map(|id| Usage { page: lo.page, id }));
        }
        out
    }
}

/// An item's data, little-endian, as unsigned and as signed.
fn data(bytes: &[u8]) -> (u32, i32) {
    let u = bytes.iter().rev().fold(0u32, |v, &b| (v << 8) | u32::from(b));
    let s = match bytes.len() {
        1 => i32::from(bytes[0] as i8),
        2 => i32::from(u16::from_le_bytes([bytes[0], bytes[1]]) as i16),
        4 => u as i32,
        _ => 0,
    };
    (u, s)
}

/// A local usage item's value: four bytes carry their own page (an
/// extended usage), fewer take the page in force.
fn local_usage(bytes: &[u8], u: u32) -> (Option<u16>, u16) {
    if bytes.len() == 4 { (Some((u >> 16) as u16), u as u16) } else { (None, u as u16) }
}

impl Descriptor {
    pub fn parse(desc: &[u8]) -> Result<Descriptor, Malformed> {
        let mut globals = Globals::default();
        let mut stack: Vec<Globals> = Vec::new();
        let mut locals = Locals::default();
        // Open collections' usages; the first is the application.
        let mut collections: Vec<Usage> = Vec::new();
        let mut inputs: BTreeMap<u8, Report> = BTreeMap::new();
        let mut order: Vec<u8> = Vec::new();
        let mut other_bits: BTreeMap<(u8, u8), u32> = BTreeMap::new();
        let mut numbered = false;
        let mut at = 0;
        while at < desc.len() {
            let prefix = desc[at];
            if prefix == 0xfe {
                // A long item: its size, its tag, its data; none is defined.
                let size = *desc.get(at + 1).ok_or(Malformed { at, why: "long item cut short" })?;
                at += 3 + usize::from(size);
                continue;
            }
            let len = match prefix & 3 {
                3 => 4,
                n => usize::from(n),
            };
            let bytes = desc.get(at + 1..at + 1 + len).ok_or(Malformed { at, why: "item cut short" })?;
            let (u, s) = data(bytes);
            let item_at = at;
            at += 1 + len;
            match ((prefix >> 2) & 3, prefix >> 4) {
                // Main items.
                (0, 0x8) => {
                    let report = inputs.entry(globals.id).or_insert_with(|| {
                        order.push(globals.id);
                        Report { id: globals.id, fields: Vec::new(), bits: 0 }
                    });
                    add_input(report, &globals, &locals, u, collections.first().copied());
                }
                (0, 0x9 | 0xb) => {
                    let bits = other_bits.entry((prefix >> 4, globals.id)).or_default();
                    *bits += globals.size * globals.count;
                }
                (0, 0xa) => {
                    let usage = locals.resolve(globals.page).first().copied().unwrap_or(Usage { page: 0, id: 0 });
                    collections.push(usage);
                }
                (0, 0xc) => {
                    collections.pop().ok_or(Malformed { at: item_at, why: "End Collection with none open" })?;
                }
                (0, _) => return Err(Malformed { at: item_at, why: "unknown main item" }),
                // Global items.
                (1, 0x0) => globals.page = u as u16,
                (1, 0x1) => globals.logical_min = s,
                (1, 0x2) => globals.logical_max = s,
                (1, 0x7) => globals.size = u,
                (1, 0x8) => {
                    if u == 0 || u > 0xff {
                        return Err(Malformed { at: item_at, why: "report id out of 1..=255" });
                    }
                    globals.id = u as u8;
                    numbered = true;
                }
                (1, 0x9) => globals.count = u,
                (1, 0xa) => stack.push(globals),
                (1, 0xb) => globals = stack.pop().ok_or(Malformed { at: item_at, why: "Pop with nothing pushed" })?,
                // Physical range, unit exponent, unit: not needed for a pad.
                (1, _) => {}
                // Local items.
                (2, 0x0) => locals.usages.push(local_usage(bytes, u)),
                (2, 0x1) => locals.min = Some(local_usage(bytes, u)),
                (2, 0x2) => locals.max = Some(local_usage(bytes, u)),
                // Designators, strings, delimiters.
                (2, _) => {}
                _ => return Err(Malformed { at: item_at, why: "reserved item type" }),
            }
            if prefix & 0x0c == 0 {
                locals = Locals::default();
            }
        }
        if !collections.is_empty() {
            return Err(Malformed { at: desc.len(), why: "a collection is never closed" });
        }
        let inputs = order.into_iter().filter_map(|id| inputs.remove(&id)).collect();
        Ok(Descriptor { inputs, numbered })
    }

    /// The input report with this id (0 for an unnumbered descriptor).
    pub fn input(&self, id: u8) -> Option<&Report> {
        self.inputs.iter().find(|r| r.id == id)
    }
}

/// An Input item's fields onto its report (section 6.2.2.5): constants pad,
/// a Variable item gives one field per usage (the last repeated when there
/// are fewer usages than fields), an Array item fields that each name one.
fn add_input(report: &mut Report, g: &Globals, l: &Locals, flags: u32, application: Option<Usage>) {
    let constant = flags & 1 != 0;
    let variable = flags & 2 != 0;
    let usages = l.resolve(g.page);
    // A maximum below a non-negative minimum was written unsigned in too
    // few bytes (0xff for 255): read it as such.
    let logical_max = if g.logical_max < g.logical_min && g.logical_min >= 0 {
        match g.size {
            1..=8 => g.logical_max & 0xff,
            9..=16 => g.logical_max & 0xffff,
            _ => g.logical_max,
        }
    } else {
        g.logical_max
    };
    if !constant && !usages.is_empty() {
        for i in 0..g.count {
            let content = if variable {
                let n = (i as usize).min(usages.len() - 1);
                Content::Value(usages[n])
            } else {
                Content::Array(usages.clone())
            };
            report.fields.push(Field {
                bit: report.bits + i * g.size,
                size: g.size,
                logical_min: g.logical_min,
                logical_max,
                content,
                application,
            });
        }
    }
    report.bits += g.size * g.count;
}

/// `size` bits from `bit` of `data`, little-endian (section 8.4); None when
/// the report is too short for them.
pub fn bits(data: &[u8], bit: u32, size: u32) -> Option<u32> {
    if size == 0 || size > 32 {
        return None;
    }
    let end = bit + size;
    if end.div_ceil(8) as usize > data.len() {
        return None;
    }
    let mut v: u64 = 0;
    for byte in (bit / 8..end.div_ceil(8)).rev() {
        v = (v << 8) | u64::from(data[byte as usize]);
    }
    let v = v >> (bit % 8);
    Some((v & ((1u64 << size) - 1)) as u32)
}

impl Field {
    /// The field's value in `data`, sign-extended when its logical range
    /// goes below zero.
    pub fn value(&self, data: &[u8]) -> Option<i32> {
        let raw = bits(data, self.bit, self.size)?;
        if self.logical_min < 0 && self.size < 32 && raw & (1 << (self.size - 1)) != 0 {
            Some((raw | !((1u32 << self.size) - 1)) as i32)
        } else {
            Some(raw as i32)
        }
    }
}
