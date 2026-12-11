//! The settings' command-line flags, read from the table: each gives its
//! setting a value for one run, over the file's, and is never written back
//! (`--render-scale 2`, `--fullscreen`, `--dvd [SPEED]`, ...).

use std::iter::Peekable;

use super::Settings;
use super::table::{Flag, Key, Kind, Other, Setting, TABLE, VOLUME_MAX, Value};

/// `arg`, when it is a setting's flag: the setting and the value it gives
/// (a value after it taken from `rest`), or what is wrong with that value.
pub fn flag<I: Iterator<Item = String>>(arg: &str, rest: &mut Peekable<I>) -> Option<Result<(Key, Value), String>> {
    let (s, f) = TABLE.iter().find_map(|s| s.flags.iter().find(|f| f.name() == arg).map(|f| (s, f)))?;
    let wrong = |v: &str| format!("{arg} wants {}, not {v}", range(s));
    let v = match *f {
        Flag::Set(_, v) => Ok(v),
        Flag::Takes(..) => match rest.next() {
            Some(t) => s.parse(&t).ok_or_else(|| wrong(&t)),
            None => Err(wrong("nothing")),
        },
        Flag::Optional(_, hint, v) => match rest.peek() {
            Some(t) if !t.starts_with("--") => {
                let t = rest.next().unwrap_or_default();
                let above = format!("{arg} wants a {} above 0, not {t}", hint.to_ascii_lowercase());
                s.parse(&t).filter(|v| v.as_float() > 0.0).ok_or(above)
            }
            _ => Ok(v),
        },
        Flag::Words(_, words) => {
            let t = rest.next().map(|t| t.to_ascii_lowercase());
            match words.iter().find(|(w, _)| Some(*w) == t.as_deref()) {
                Some(&(_, v)) => Ok(v),
                None => Err(wrong(t.as_deref().unwrap_or("nothing"))),
            }
        }
    };
    Some(v.map(|v| (s.key, s.fit(v))))
}

/// Every setting's flags read from `args`, the others handed back in order.
pub fn take(args: impl IntoIterator<Item = String>) -> Result<(Settings, Vec<String>), String> {
    let mut over = Settings::default();
    let mut left = Vec::new();
    let mut args = args.into_iter().peekable();
    while let Some(a) = args.next() {
        match flag(&a, &mut args) {
            Some(Ok((k, v))) => over.set(k, v),
            Some(Err(e)) => return Err(e),
            None => left.push(a),
        }
    }
    Ok((over, left))
}

/// What a setting's value can be, in a word or two (`N`, `on|off`).
pub fn hint(s: &Setting) -> String {
    match s.kind {
        Kind::Switch => "on|off".into(),
        Kind::Key => "KEY".into(),
        Kind::Button => "BUTTON".into(),
        _ => s
            .flags
            .iter()
            .find_map(|f| match *f {
                Flag::Takes(_, hint) => Some(hint.to_string()),
                _ => None,
            })
            .unwrap_or_else(|| "N".into()),
    }
}

/// The values a setting takes, said.
pub fn range(s: &Setting) -> String {
    match s.kind {
        Kind::Switch => "on or off".into(),
        Kind::Int { min, max, .. } => format!("N, N from {min} to {max}"),
        Kind::Float { min, max, .. } => format!("N, N from {min} to {max}"),
        Kind::Volume => format!("N, N from 0 to {VOLUME_MAX}"),
        Kind::Key => "a letter, a digit, a mark's word (minus, slash...), enter, space, up, shift..., or none".into(),
        Kind::Button => {
            let names: Vec<&str> = piney_controls::PadButton::ALL.iter().map(|b| b.name()).collect();
            format!("{}, or none", names.join(", "))
        }
        Kind::Choice { picks, other: Other::Number(_) } => {
            let first = picks.first().map(|p| (s.write(p.value), p.label.to_ascii_lowercase()));
            match first {
                Some((v, label)) => format!("N ({v} for {label})"),
                None => "N".into(),
            }
        }
        Kind::Choice { picks, other: Other::AsFirst } => {
            let words: Vec<String> = s
                .flags
                .iter()
                .find_map(|f| match *f {
                    Flag::Words(_, w) => Some(w.iter().map(|(w, _)| w.to_string()).collect()),
                    _ => None,
                })
                .unwrap_or_else(|| picks.iter().map(|p| s.write(p.value)).collect());
            words.join(", ")
        }
    }
}

/// A flag as `--help` has it; of a flag's words, the first for each value.
fn usage_of(f: &Flag) -> String {
    match *f {
        Flag::Set(n, _) => n.to_string(),
        Flag::Takes(n, hint) => format!("{n} {hint}"),
        Flag::Optional(n, hint, _) => format!("{n} [{hint}]"),
        Flag::Words(n, w) => {
            let firsts: Vec<&str> = w
                .iter()
                .enumerate()
                .filter(|&(i, (_, v))| !w[..i].iter().any(|(_, x)| x == v))
                .map(|(_, (word, _))| *word)
                .collect();
            format!("{n} {}", firsts.join("|"))
        }
    }
}

/// The settings' flags for `--help`'s usage line: `[--fullscreen |
/// --windowed] [--render-scale N] ...`.
pub fn usage() -> String {
    TABLE
        .iter()
        .filter(|s| !s.flags.is_empty())
        .map(|s| format!("[{}]", s.flags.iter().map(usage_of).collect::<Vec<_>>().join(" | ")))
        .collect::<Vec<_>>()
        .join(" ")
}

/// A line a setting's flags have in `--help`.
pub fn help() -> String {
    TABLE
        .iter()
        .filter(|s| !s.flags.is_empty())
        .map(|s| {
            let flags: Vec<String> = s.flags.iter().map(usage_of).collect();
            format!("{}: {} ({}; {} in settings.toml)", flags.join(", "), s.help, s.label, s.name)
        })
        .collect::<Vec<_>>()
        .join("\n")
}
