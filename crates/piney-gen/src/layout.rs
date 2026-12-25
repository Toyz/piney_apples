//! How a table lies in memory (a layout), what it reads as (a [`Value`]),
//! and how it is written as Rust: the pieces `plans/volumes.md` ("The
//! generator") lists.

use std::rc::Rc;

use piney_data::le::Le;

use crate::text;
use crate::volume::{Ctx, Region, Volume};

/// Shift-JIS's.
const FULL_WIDTH_SPACE: &[u8] = &[0x81, 0x40];

/// A read value: a number (a float by its bits), text or bytes, nothing
/// (a null pointer), or a list (an array, a struct's fields).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    None,
    Int(i128),
    Bytes(Vec<u8>),
    List(Vec<Value>),
}

impl Value {
    pub fn int(&self) -> i128 {
        match self {
            Value::Int(v) => *v,
            _ => panic!("not a number: {self:?}"),
        }
    }

    pub fn list(&self) -> &[Value] {
        match self {
            Value::List(v) => v,
            _ => panic!("not a list: {self:?}"),
        }
    }

    pub fn bytes(&self) -> &[u8] {
        match self {
            Value::Bytes(v) => v,
            _ => panic!("not text: {self:?}"),
        }
    }

    fn leaves<'a>(&'a self, out: &mut Vec<&'a Value>) {
        match self {
            Value::List(v) => v.iter().for_each(|x| x.leaves(out)),
            x => out.push(x),
        }
    }

    /// How much of two values agree, leaf by leaf (0 to 1).
    pub fn likeness(&self, other: &Value) -> f64 {
        let (mut a, mut b) = (Vec::new(), Vec::new());
        self.leaves(&mut a);
        other.leaves(&mut b);
        if a.is_empty() && b.is_empty() {
            return 1.0;
        }
        let same = a.iter().zip(&b).filter(|(x, y)| x == y).count();
        same as f64 / a.len().max(b.len()) as f64
    }
}

pub type Read = Result<Value, String>;
pub type CustomFn = Rc<dyn Fn(&Ctx) -> Read>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Num {
    U8,
    I8,
    U16,
    I16,
    U32,
    I32,
    U64,
}

impl Num {
    pub fn size(self) -> u32 {
        match self {
            Num::U8 | Num::I8 => 1,
            Num::U16 | Num::I16 => 2,
            Num::U32 | Num::I32 => 4,
            Num::U64 => 8,
        }
    }

    /// The Rust type's name.
    pub fn rust_name(self) -> &'static str {
        self.rust()
    }

    fn rust(self) -> &'static str {
        match self {
            Num::U8 => "u8",
            Num::I8 => "i8",
            Num::U16 => "u16",
            Num::I16 => "i16",
            Num::U32 => "u32",
            Num::I32 => "i32",
            Num::U64 => "u64",
        }
    }

    fn read(self, b: &[u8]) -> i128 {
        match self {
            Num::U8 => i128::from(b[0]),
            Num::I8 => i128::from(b[0] as i8),
            Num::U16 => i128::from(b.read_le::<u16>(0)),
            Num::I16 => i128::from(b.read_le::<i16>(0)),
            Num::U32 => i128::from(b.read_le::<u32>(0)),
            Num::I32 => i128::from(b.read_le::<i32>(0)),
            Num::U64 => i128::from(b.read_le::<u64>(0)),
        }
    }
}

/// A count the volume decides.
pub type CountFn = Rc<dyn Fn(&Ctx) -> Result<usize, String>>;

/// A count: a number, or one the volume decides.
#[derive(Clone)]
pub enum Count {
    N(usize),
    By(CountFn),
}

impl Count {
    pub(crate) fn get(&self, ctx: &Ctx) -> Result<usize, String> {
        match self {
            Count::N(n) => Ok(*n),
            Count::By(f) => f(ctx),
        }
    }

    fn n(&self) -> usize {
        match self {
            Count::N(n) => *n,
            Count::By(_) => 0,
        }
    }
}

pub type Until = Rc<dyn Fn(&Value) -> bool>;

/// A struct: named fields at offsets.
pub struct StructDef {
    pub name: String,
    pub size: u32,
    pub fields: Vec<(String, u32, Layout)>,
    pub doc: String,
    /// The game's own struct (from the DWARF): laid into memory (`write`).
    pub memory: bool,
}

#[derive(Clone)]
pub enum Layout {
    Num(Num),
    /// A bitfield: `width` bits from `shift` of a `num` storage unit.
    Bits {
        num: Num,
        shift: u32,
        width: u32,
    },
    /// A function pointer, as which of a closed set of functions it names:
    /// a variant of the enum, from the function's name (none for a null).
    Func(&'static str),
    Float,
    Fixed {
        inner: Box<Layout>,
        n: usize,
        empty: Option<Value>,
    },
    CStr,
    FixedText(u32),
    TextRows {
        max: usize,
        stride: u32,
    },
    Bytes {
        n: Count,
        blank: Vec<(usize, usize)>,
    },
    CountedI16s(i16),
    Omit,
    LinesCounted(i32),
    CountedPtr {
        inner: Box<Layout>,
        delta: i32,
    },
    /// Words in one string, each padded to a slot of `letters` bytes on an
    /// American disc and of `glyphs` full-width characters on a Japanese one.
    Slots {
        letters: usize,
        glyphs: usize,
    },
    Addr,
    Lines(usize),
    Ptr(Box<Layout>),
    /// A pointer that is null where the disc has nothing to point at, which
    /// reads as the empty value.
    PtrOrEmpty(Box<Layout>),
    Opt(Box<Layout>),
    Array {
        inner: Box<Layout>,
        n: Count,
        until: Option<Until>,
        /// The end row `until` finds is kept.
        through: bool,
        limit: usize,
        stride: Option<u32>,
    },
    Struct(Rc<StructDef>),
    Keyed {
        enum_: &'static str,
        variants: Vec<&'static str>,
        inner: Box<Layout>,
    },
    Custom {
        f: CustomFn,
        layout: Box<Layout>,
    },
    /// `saveSysMsg`'s messages: each None or its lines.
    MessageLines,
    /// Each mail's two replies: rows of `ReMail`, -1 none.
    ReplyLinks,
}

pub fn text_at(ctx: &Ctx, va: u32, limit: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    while out.len() < limit {
        let b = ctx.p.read(va.wrapping_add(out.len() as u32), 1)?[0];
        if b == 0 {
            return Ok(out);
        }
        out.push(b);
    }
    Err(format!("no NUL within 0x{limit:x} of 0x{va:08x}"))
}

fn not_text(va: u32, t: &[u8]) -> String {
    format!("0x{va:08x} is not text: {:?}", String::from_utf8_lossy(&t[..t.len().min(24)]))
}

impl Layout {
    pub fn size(&self) -> Option<u32> {
        Some(match self {
            Layout::Num(n) | Layout::Bits { num: n, .. } => n.size(),
            Layout::Float | Layout::Omit | Layout::LinesCounted(_) | Layout::CountedPtr { .. } | Layout::Func(_) => 4,
            Layout::Addr | Layout::Ptr(_) | Layout::PtrOrEmpty(_) | Layout::Opt(_) => 4,
            Layout::Fixed { inner, n, .. } => inner.size()? * *n as u32,
            Layout::FixedText(n) => *n,
            Layout::Bytes { n: Count::N(n), .. } => *n as u32,
            Layout::Array { inner, n, .. } => inner.size()? * n.n() as u32,
            Layout::Struct(s) => s.size,
            _ => return None,
        })
    }

    /// What stands for a table a volume has not: no rows, no text, zeros.
    pub fn empty(&self) -> Value {
        match self {
            Layout::Num(_) | Layout::Bits { .. } | Layout::Float | Layout::Addr => Value::Int(0),
            Layout::Func(_) | Layout::Opt(_) | Layout::CountedPtr { .. } => Value::None,
            Layout::CStr | Layout::FixedText(_) | Layout::Bytes { .. } => Value::Bytes(Vec::new()),
            Layout::Fixed { inner, n, empty: None } => Value::List(vec![inner.empty(); *n]),
            Layout::Keyed { inner, variants, .. } => Value::List(vec![inner.empty(); variants.len()]),
            Layout::Struct(s) => {
                let kept = s.fields.iter().filter(|f| !matches!(f.2, Layout::Omit));
                Value::List(kept.map(|(_, _, l)| l.empty()).collect())
            }
            Layout::Ptr(inner) | Layout::PtrOrEmpty(inner) => inner.empty(),
            Layout::Custom { layout, .. } => layout.empty(),
            Layout::Omit => panic!("an omitted member is not read"),
            Layout::Fixed { .. }
            | Layout::Array { .. }
            | Layout::TextRows { .. }
            | Layout::CountedI16s(_)
            | Layout::LinesCounted(_)
            | Layout::Lines(_)
            | Layout::Slots { .. }
            | Layout::MessageLines
            | Layout::ReplyLinks => Value::List(Vec::new()),
        }
    }

    pub fn rust(&self) -> String {
        match self {
            Layout::Num(n) | Layout::Bits { num: n, .. } => n.rust().to_string(),
            Layout::Float => "f32".into(),
            Layout::Func(e) => format!("Option<crate::tables::types::{e}>"),
            Layout::Fixed { inner, n, empty } => {
                if empty.is_some() {
                    format!("&'static [{}]", inner.rust())
                } else {
                    format!("[{}; {n}]", inner.rust())
                }
            }
            Layout::CStr | Layout::FixedText(_) => "&'static str".into(),
            Layout::TextRows { .. } | Layout::LinesCounted(_) | Layout::Slots { .. } | Layout::Lines(_) => {
                "&'static [&'static str]".into()
            }
            Layout::Bytes { .. } => "&'static [u8]".into(),
            Layout::CountedI16s(_) => "&'static [i16]".into(),
            Layout::Omit => panic!("an omitted member has no type"),
            Layout::CountedPtr { inner, .. } => format!("Option<&'static [{}]>", inner.rust()),
            Layout::Addr => "u32".into(),
            Layout::Ptr(inner) | Layout::PtrOrEmpty(inner) => inner.rust(),
            Layout::Opt(inner) => format!("Option<{}>", inner.rust()),
            Layout::Array { inner, .. } => format!("&'static [{}]", inner.rust()),
            Layout::Struct(s) => s.name.clone(),
            Layout::Keyed { inner, .. } => inner.rust(),
            Layout::Custom { layout, .. } => layout.rust(),
            Layout::MessageLines => "&'static [Option<&'static [&'static str]>]".into(),
            Layout::ReplyLinks => "&'static [[Option<u16>; 2]]".into(),
        }
    }

    pub fn read(&self, ctx: &Ctx, va: u32) -> Read {
        Ok(match self {
            Layout::Num(n) => Value::Int(n.read(&ctx.p.read(va, n.size() as usize)?)),
            Layout::Bits { num, shift, width } => {
                let raw = ctx.p.read(va, num.size() as usize)?;
                let unsigned = raw.iter().rev().fold(0u64, |a, &b| a << 8 | u64::from(b));
                Value::Int(i128::from((unsigned >> shift) & ((1u64 << width) - 1)))
            }
            Layout::Float => Value::Int(i128::from(ctx.p.u32(va)?)),
            Layout::Func(_) => match ctx.p.u32(va)? {
                0 => Value::None,
                w => match ctx.p.symbol_at(w, 0) {
                    Some((s, 0)) => Value::Bytes(s.name.as_bytes().to_vec()),
                    _ => match later_func(ctx.volume, w) {
                        Some(name) => Value::Bytes(name.as_bytes().to_vec()),
                        None => return Err(format!("0x{va:08x}: 0x{w:08x} starts no named function")),
                    },
                },
            },
            Layout::Fixed { inner, n, empty } => {
                let step = inner.size().ok_or("a fixed array of unsized rows")?;
                let mut out = Vec::with_capacity(*n);
                for i in 0..*n {
                    out.push(inner.read(ctx, va + step * i as u32)?);
                }
                if let Some(e) = empty {
                    while out.last() == Some(e) {
                        out.pop();
                    }
                }
                Value::List(out)
            }
            Layout::CStr => {
                let t = text_at(ctx, va, 0x10000)?;
                if !text::plausible(&t) {
                    return Err(not_text(va, &t));
                }
                Value::Bytes(t)
            }
            Layout::FixedText(n) => {
                let b = ctx.p.read(va, *n as usize)?;
                let t = b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())].to_vec();
                if !text::plausible(&t) {
                    return Err(not_text(va, &t));
                }
                Value::Bytes(t)
            }
            Layout::TextRows { max, stride } => {
                let mut out = Vec::new();
                for k in 0..*max {
                    let Ok(t) = text_at(ctx, va + stride * k as u32, *stride as usize) else { break };
                    if !text::plausible(&t) {
                        break;
                    }
                    out.push(Value::Bytes(t));
                }
                Value::List(out)
            }
            Layout::Bytes { n, blank } => {
                let mut out = ctx.p.read(va, n.get(ctx)?)?;
                for &(lo, hi) in blank {
                    out[lo..hi].fill(0);
                }
                Value::Bytes(out)
            }
            Layout::CountedI16s(max) => {
                let b = ctx.p.read(va, 2)?;
                let n = b.read_le::<i16>(0).clamp(0, *max) as usize;
                let b = ctx.p.read(va + 2, 2 * n)?;
                Value::List((0..n).map(|k| Value::Int(i128::from(b.read_le::<i16>(2 * k)))).collect())
            }
            Layout::Omit => panic!("an omitted member is not read"),
            Layout::LinesCounted(delta) => {
                let n = ctx.p.read(va.wrapping_add(*delta as u32), 4)?.read_le::<i32>(0);
                let w = ctx.p.u32(va)?;
                if w != 0 && n > 0 { Layout::Lines(n as usize).read(ctx, w)? } else { Value::List(Vec::new()) }
            }
            Layout::CountedPtr { inner, delta } => {
                let n = ctx.p.read(va.wrapping_add(*delta as u32), 4)?.read_le::<i32>(0);
                let w = ctx.p.u32(va)?;
                if w == 0 {
                    Value::None
                } else {
                    Layout::Array {
                        inner: inner.clone(),
                        n: Count::N(n.max(0) as usize),
                        until: None,
                        through: false,
                        limit: 4096,
                        stride: None,
                    }
                    .read(ctx, w)?
                }
            }
            Layout::Slots { letters, glyphs } => {
                let raw = Layout::CStr.read(ctx, va)?;
                let (width, pad): (usize, &[u8]) = match ctx.volume.region() {
                    Region::America => (*letters, b" "),
                    Region::Japan => (2 * glyphs, FULL_WIDTH_SPACE),
                };
                let word = |slot: &[u8]| {
                    let end = slot.chunks(pad.len()).rposition(|c| c != pad).map_or(0, |i| (i + 1) * pad.len());
                    Value::Bytes(slot[..end.min(slot.len())].to_vec())
                };
                Value::List(raw.bytes().chunks(width).map(word).collect())
            }
            Layout::Addr => Value::Int(i128::from(va)),
            Layout::Lines(n) => {
                let mut out = Vec::with_capacity(*n);
                let mut at = va;
                for _ in 0..*n {
                    let t = text_at(ctx, at, 0x10000)?;
                    if !text::plausible(&t) {
                        return Err(not_text(at, &t));
                    }
                    at += t.len() as u32 + 1;
                    out.push(Value::Bytes(t));
                }
                Value::List(out)
            }
            Layout::PtrOrEmpty(inner) if ctx.p.u32(va)? == 0 => inner.empty(),
            Layout::Ptr(inner) | Layout::PtrOrEmpty(inner) => {
                let w = ctx.p.u32(va)?;
                if w == 0 {
                    return Err(format!("0x{va:08x}: a NULL pointer where there must be one"));
                }
                inner.read(ctx, w)?
            }
            Layout::Opt(inner) => {
                let w = ctx.p.u32(va)?;
                if w == 0 { Value::None } else { inner.read(ctx, w)? }
            }
            Layout::Array { inner, n, until, through, limit, stride } => {
                let step = stride.or_else(|| inner.size()).ok_or("an array of unsized rows")?;
                let mut out = Vec::new();
                match until {
                    Some(u) => {
                        for i in 0..*limit {
                            let row = inner.read(ctx, va + step * i as u32)?;
                            if u(&row) {
                                if *through {
                                    out.push(row);
                                }
                                return Ok(Value::List(out));
                            }
                            out.push(row);
                        }
                        return Err(format!("0x{va:08x}: no terminator row within {limit}"));
                    }
                    None => {
                        for i in 0..n.get(ctx)? {
                            out.push(inner.read(ctx, va + step * i as u32)?);
                        }
                    }
                }
                Value::List(out)
            }
            Layout::Struct(s) => {
                let mut out = Vec::new();
                for (_, off, l) in &s.fields {
                    if !matches!(l, Layout::Omit) {
                        out.push(l.read(ctx, va + off)?);
                    }
                }
                Value::List(out)
            }
            Layout::Keyed { variants, inner, .. } => {
                let step = inner.size().ok_or("keyed rows of no size")?;
                let mut out = Vec::new();
                for i in 0..variants.len() {
                    out.push(inner.read(ctx, va + step * i as u32)?);
                }
                Value::List(out)
            }
            Layout::Custom { f, .. } => f(ctx)?,
            Layout::MessageLines | Layout::ReplyLinks => panic!("read through a Custom"),
        })
    }
}

/// {enum: {variant: symbol}}.
pub(crate) type Funcs = std::collections::BTreeMap<&'static str, std::collections::BTreeMap<String, String>>;

/// Functions Infection lacks that a later volume's tables point at, which
/// no carried symbol names: our name for each, and where it is on
/// Mutation, Outbreak and Quarantine.
const LATER_FUNCS: [(&str, [u32; 3]); 1] = [
    // `gimmickTbl` row 45 (`PG_FLAG`)'s entry: a 0x200-byte `ccGimmick`
    // with gimmick parameter 45.
    ("ccEntryGimPgFlag", [0x005F_CB40, 0x005F_A570, 0x004E_CFD0]),
];

fn later_func(v: Volume, va: u32) -> Option<&'static str> {
    let k = match v {
        Volume::Mut => 0,
        Volume::Out => 1,
        Volume::Qua => 2,
        Volume::Inf | Volume::InfJp | Volume::MutJp | Volume::OutJp | Volume::QuaJp => return None,
    };
    LATER_FUNCS.iter().find(|f| f.1[k] == va).map(|f| f.0)
}

/// A function's variant: its name without the arguments' mangling and the
/// `ccEntry` of the entry constructors, capitalised
/// (`ccEntryGimBox__FP13ccEntryParam` is `GimBox`).
pub fn func_variant(symbol: &str) -> String {
    let base = symbol.split("__").next().unwrap_or(symbol);
    let base = base.strip_prefix("ccEntry").unwrap_or(base);
    let mut c = base.chars();
    c.next().map_or_else(|| "Unnamed".to_string(), |f| f.to_uppercase().collect::<String>() + c.as_str())
}
