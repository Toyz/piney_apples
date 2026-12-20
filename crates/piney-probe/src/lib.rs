//! The probes' line protocol. A harness under `tools/` writes one request a
//! line to a probe (an example of the crate it tests) and reads one line
//! back. Each probe declares its requests as an enum with
//! `#[derive(Command)]`: a variant a request, its fields the arguments in
//! order. The line is parsed once into that enum, so a misspelt request, a
//! missing argument or a stray one fails at parse with a [`Error`] instead
//! of falling through a string match.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

// The derive names this crate by path, as the tests use it.
#[cfg(test)]
extern crate self as piney_probe;

use std::fmt;

pub use piney_derive::{Arg, Command};

/// How a number is written: `Dec` decimal (a `0x` or `-0x` prefix reads
/// hex), `Hex` hex with or without `0x`. A probe sets its default on the
/// enum (`#[command(hex)]`) and a field may differ.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Radix {
    Dec,
    Hex,
}

/// Why a line is not a request.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// A blank line.
    Empty,
    /// No request has this name.
    Unknown(String),
    /// The line ended before the request's arguments did.
    Missing { what: &'static str },
    /// A word that does not read as its argument.
    Bad { what: &'static str, word: String },
    /// Words past the request's last argument.
    Extra(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Empty => write!(f, "an empty request"),
            Error::Unknown(name) => write!(f, "unknown command {name}"),
            Error::Missing { what } => write!(f, "missing {what}"),
            Error::Bad { what, word } => write!(f, "{word:?} is not {what}"),
            Error::Extra(rest) => write!(f, "more than the request takes: {rest}"),
        }
    }
}

impl std::error::Error for Error {}

/// A request line's words, read front to back.
pub struct Words<'a> {
    /// The line past the words read, as written.
    rest: &'a str,
}

impl<'a> Words<'a> {
    pub fn new(line: &'a str) -> Words<'a> {
        Words { rest: line }
    }

    /// The next word; `what` names it if the line has ended.
    pub fn word(&mut self, what: &'static str) -> Result<&'a str, Error> {
        let s = self.rest.trim_start();
        if s.is_empty() {
            return Err(Error::Missing { what });
        }
        let end = s.find(char::is_whitespace).unwrap_or(s.len());
        let (word, rest) = s.split_at(end);
        self.rest = rest;
        Ok(word)
    }

    /// The next word, left to be read.
    pub fn peek(&self) -> Option<&'a str> {
        self.rest.split_whitespace().next()
    }

    /// Whether the line has no words left.
    pub fn is_empty(&self) -> bool {
        self.rest.trim_start().is_empty()
    }

    /// The rest of the line as written, past the one space that ends the
    /// word before it (a name's text may end in a space).
    pub fn rest(&mut self) -> &'a str {
        let mut c = self.rest.chars();
        let s = if c.next().is_some_and(char::is_whitespace) { c.as_str() } else { self.rest };
        self.rest = "";
        s
    }

    /// The next argument.
    pub fn arg<T: Arg>(&mut self, radix: Radix) -> Result<T, Error> {
        T::take(self, radix)
    }

    /// The line read to its end; an error if words are left.
    pub fn finish(self) -> Result<(), Error> {
        if self.is_empty() { Ok(()) } else { Err(Error::Extra(self.rest.trim().into())) }
    }
}

/// One argument read from the words. Numbers read in the field's radix,
/// a composite passes it to its parts; a probe's own compound arguments
/// implement this to read themselves.
pub trait Arg: Sized {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error>;
}

/// A whole number of the line, wide enough for any field: `Hex` unsigned,
/// `Dec` signed. A field narrower than the value keeps its low bits, as
/// the harnesses' `hex(w) as i16` did.
fn wide(word: &str, radix: Radix) -> Option<i128> {
    match radix {
        Radix::Hex => u128::from_str_radix(word.strip_prefix("0x").unwrap_or(word), 16).ok().map(|v| v as i128),
        Radix::Dec => {
            if let Some(h) = word.strip_prefix("0x") {
                i128::from_str_radix(h, 16).ok()
            } else if let Some(h) = word.strip_prefix("-0x") {
                i128::from_str_radix(h, 16).ok().map(|v| -v)
            } else {
                word.parse().ok()
            }
        }
    }
}

macro_rules! whole {
    ($($t:ty),*) => {$(
        impl Arg for $t {
            fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
                let word = w.word(stringify!($t))?;
                wide(word, radix).map(|v| v as $t).ok_or_else(|| Error::Bad { what: stringify!($t), word: word.into() })
            }
        }
    )*};
}

whole!(u8, u16, u32, u64, usize, i8, i16, i32, i64, isize);

/// Nothing: a record's part that one use of it does not have.
impl Arg for () {
    fn take(_: &mut Words<'_>, _: Radix) -> Result<(), Error> {
        Ok(())
    }
}

/// Nonzero is true.
impl Arg for bool {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
        u64::take(w, radix).map(|v| v != 0)
    }
}

/// `Dec` a decimal float, `Hex` its bits.
impl Arg for f32 {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
        match radix {
            Radix::Hex => u32::take(w, radix).map(f32::from_bits),
            Radix::Dec => {
                let word = w.word("f32")?;
                word.parse().map_err(|_| Error::Bad { what: "f32", word: word.into() })
            }
        }
    }
}

/// One word as written.
impl Arg for String {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Self, Error> {
        w.word("a word").map(str::to_string)
    }
}

impl<T: Arg, const N: usize> Arg for [T; N] {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
        let v: Vec<T> = (0..N).map(|_| T::take(w, radix)).collect::<Result<_, _>>()?;
        Ok(v.try_into().unwrap_or_else(|_| unreachable!("N parts read")))
    }
}

/// The rest of the line, every word one `T`.
impl<T: Arg> Arg for Vec<T> {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
        let mut v = Vec::new();
        while !w.is_empty() {
            v.push(T::take(w, radix)?);
        }
        Ok(v)
    }
}

/// A boxed argument, to keep a large one out of its request's size.
impl<T: Arg> Arg for Box<T> {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
        T::take(w, radix).map(Box::new)
    }
}

/// A trailing argument the line may leave out.
impl<T: Arg> Arg for Option<T> {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
        if w.is_empty() { Ok(None) } else { T::take(w, radix).map(Some) }
    }
}

/// Tuples: each part in turn.
macro_rules! tuple {
    ($($t:ident),+) => {
        impl<$($t: Arg),+> Arg for ($($t,)+) {
            fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
                Ok(($($t::take(w, radix)?,)+))
            }
        }
    };
}

tuple!(A, B);
tuple!(A, B, C);
tuple!(A, B, C, D);
tuple!(A, B, C, D, E);

/// A count, then that many `T`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counted<T>(pub Vec<T>);

impl<T: Arg> Arg for Counted<T> {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Self, Error> {
        let n = usize::take(w, radix)?;
        (0..n).map(|_| T::take(w, radix)).collect::<Result<_, _>>().map(Counted)
    }
}

/// One word of hex digits, two a byte (a block of memory).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HexBytes(pub Vec<u8>);

impl Arg for HexBytes {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Self, Error> {
        let word = w.word("hex bytes")?;
        let bad = || Error::Bad { what: "hex bytes", word: word.into() };
        if word.len() % 2 != 0 {
            return Err(bad());
        }
        (0..word.len() / 2)
            .map(|i| word.get(2 * i..2 * i + 2).and_then(|b| u8::from_str_radix(b, 16).ok()).ok_or_else(bad))
            .collect::<Result<_, _>>()
            .map(HexBytes)
    }
}

/// The rest of the line as written ([`Words::rest`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Rest(pub String);

impl Arg for Rest {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Self, Error> {
        Ok(Rest(w.rest().into()))
    }
}

/// A probe's requests, one variant each, as `#[derive(Command)]` writes it.
pub trait Command: Sized {
    /// The request called `name`, its arguments read from `w`; None when
    /// none of these requests has that name (a flattened enum's caller
    /// tries the next).
    fn parse_named(name: &str, w: &mut Words<'_>) -> Option<Result<Self, Error>>;

    /// A whole line: the request's name, its arguments, nothing after.
    fn parse(line: &str) -> Result<Self, Error> {
        let mut w = Words::new(line);
        let name = w.word("").map_err(|_| Error::Empty)?;
        let cmd = Self::parse_named(name, &mut w).unwrap_or_else(|| Err(Error::Unknown(name.into())))?;
        w.finish()?;
        Ok(cmd)
    }
}

/// A whole line that is one record, no request name before it: `T` read
/// in `radix`, nothing after.
pub fn record<T: Arg>(line: &str, radix: Radix) -> Result<T, Error> {
    let mut w = Words::new(line);
    if w.is_empty() {
        return Err(Error::Empty);
    }
    let v = w.arg(radix)?;
    w.finish()?;
    Ok(v)
}

/// The lines after a request up to its `end` line, each read as `S` (a
/// request that takes a script of frames).
pub fn until_end<S: Command>(lines: &mut impl Iterator<Item = std::io::Result<String>>) -> std::io::Result<Vec<S>> {
    let mut steps = Vec::new();
    for line in lines.by_ref() {
        let line = line?;
        if line.trim() == "end" {
            break;
        }
        steps.push(S::parse(&line).map_err(std::io::Error::other)?);
    }
    Ok(steps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Command, Debug, PartialEq)]
    #[command(hex)]
    enum Sub {
        Rows(HexBytes),
    }

    #[derive(Command, Debug, PartialEq)]
    #[command(hex)]
    enum Req {
        Reset,
        Ctrl {
            flag: i32,
            anm: i16,
        },
        #[command(name = "se")]
        Sound {
            #[command(dec)]
            id: usize,
            pos: [u32; 3],
            note: Option<i8>,
        },
        Many(Counted<u8>, Vec<u16>),
        Text(Rest),
        /// A request inside a request.
        Set(u8, Sub),
        #[command(flatten)]
        Sub(Sub),
        /// A record: its fields in the request's radix but where it says.
        Place(Place),
        /// A variant's own radix, under its fields'.
        #[command(dec)]
        Turn(u16, #[command(hex)] u16),
    }

    #[derive(Arg, Debug, PartialEq)]
    struct Place {
        at: [u32; 2],
        #[command(dec)]
        turn: u16,
    }

    #[test]
    fn requests_read_their_arguments() {
        assert_eq!(Req::parse("reset"), Ok(Req::Reset));
        assert_eq!(Req::parse("ctrl ffffffff 0x10"), Ok(Req::Ctrl { flag: -1, anm: 16 }));
        assert_eq!(Req::parse("se 12 1 2 3"), Ok(Req::Sound { id: 12, pos: [1, 2, 3], note: None }));
        assert_eq!(Req::parse("se 12 1 2 3 7f"), Ok(Req::Sound { id: 12, pos: [1, 2, 3], note: Some(127) }));
        assert_eq!(Req::parse("many 2 a b c d"), Ok(Req::Many(Counted(vec![10, 11]), vec![12, 13])));
        assert_eq!(Req::parse("rows 00ff"), Ok(Req::Sub(Sub::Rows(HexBytes(vec![0, 255])))));
        assert_eq!(Req::parse("text  two  words "), Ok(Req::Text(Rest(" two  words ".into()))));
        assert_eq!(Req::parse("place 10 20 30"), Ok(Req::Place(Place { at: [16, 32], turn: 30 })));
        assert_eq!(Req::parse("set 1 rows ff"), Ok(Req::Set(1, Sub::Rows(HexBytes(vec![255])))));
        assert_eq!(Req::parse("turn 10 10"), Ok(Req::Turn(10, 16)));
    }

    #[test]
    fn a_wrong_line_fails_at_parse() {
        assert_eq!(Req::parse("  "), Err(Error::Empty));
        assert_eq!(Req::parse("rest"), Err(Error::Unknown("rest".into())));
        assert_eq!(Req::parse("ctrl 1"), Err(Error::Missing { what: "i16" }));
        assert_eq!(Req::parse("ctrl 1 zz"), Err(Error::Bad { what: "i16", word: "zz".into() }));
        assert_eq!(Req::parse("reset 1"), Err(Error::Extra("1".into())));
    }

    #[test]
    fn a_script_runs_to_its_end() {
        let mut lines = ["ctrl 1 2", " end ", "reset"].into_iter().map(|l| Ok(l.to_string()));
        assert_eq!(until_end::<Req>(&mut lines).unwrap(), [Req::Ctrl { flag: 1, anm: 2 }]);
        assert_eq!(lines.next().unwrap().unwrap(), "reset");
    }

    #[test]
    fn a_record_is_the_whole_line() {
        assert_eq!(record::<Place>("1 2 3", Radix::Hex), Ok(Place { at: [1, 2], turn: 3 }));
        assert_eq!(record::<Place>(" ", Radix::Hex), Err(Error::Empty));
        assert_eq!(record::<Place>("1 2 3 4", Radix::Hex), Err(Error::Extra("4".into())));
    }

    #[test]
    fn decimal_reads_signs_and_hex_prefixes() {
        let mut w = Words::new("-5 0x10 -0x10 7");
        assert_eq!(w.arg::<i32>(Radix::Dec), Ok(-5));
        assert_eq!(w.arg::<i32>(Radix::Dec), Ok(16));
        assert_eq!(w.arg::<i32>(Radix::Dec), Ok(-16));
        assert_eq!(w.arg::<f32>(Radix::Dec), Ok(7.0));
    }
}
