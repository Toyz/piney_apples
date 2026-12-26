//! A rule's own settings: the kinds there are, what each takes, and how a
//! value is written in a settings line, at the console and in a pad log.

use serde::{Deserialize, Serialize};

/// A setting's value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Value {
    Bool(bool),
    Int(i64),
    /// A choice's name.
    Word(String),
}

impl Value {
    /// `on`, `off`, `true`, `false`, a whole number or a choice's name, as
    /// a settings line or the console writes it.
    pub fn parse(s: &str) -> Value {
        match s {
            "on" | "true" => Value::Bool(true),
            "off" | "false" => Value::Bool(false),
            s => s.parse().map_or_else(|_| Value::Word(s.to_string()), Value::Int),
        }
    }
}

impl std::fmt::Display for Value {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Value::Bool(true) => f.write_str("on"),
            Value::Bool(false) => f.write_str("off"),
            Value::Int(n) => write!(f, "{n}"),
            Value::Word(w) => f.write_str(w),
        }
    }
}

/// One of a rule's own settings: its name in a settings line, its label and
/// line of help on the Rules page, and what it takes.
#[derive(Debug)]
pub struct Setting {
    pub name: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    pub kind: Kind,
}

/// What a setting takes, and its default.
#[derive(Debug)]
pub enum Kind {
    /// On or off, and which it is by default.
    Switch(bool),
    /// A whole number, `from..=to`; the page goes by `step`.
    Number { default: i64, from: i64, to: i64, step: i64 },
    /// One of a few, the first by default.
    Choice(&'static [Choice]),
}

/// One of a [`Kind::Choice`]: its name in a settings line and its label.
#[derive(Debug)]
pub struct Choice {
    pub name: &'static str,
    pub label: &'static str,
}

/// Whether a settings line can name it.
pub(crate) fn is_word(s: &str) -> bool {
    !s.is_empty() && !s.contains(|c: char| c.is_whitespace() || "=.#\"".contains(c))
}

impl Setting {
    /// Whether a line can set it: its name is one word, and every value it
    /// offers is read back as itself.
    pub(crate) fn is_sound(&self) -> bool {
        let kind = match self.kind {
            Kind::Switch(_) => true,
            Kind::Number { from, to, step, .. } => from < to && step > 0,
            Kind::Choice(all) => {
                let own = |i: usize| all[..i].iter().all(|c| c.name != all[i].name);
                let read = |c: &Choice| is_word(c.name) && matches!(Value::parse(c.name), Value::Word(_));
                all.len() > 1 && all.iter().all(read) && (0..all.len()).all(own)
            }
        };
        is_word(self.name) && kind && self.kind.takes(&self.kind.default_value())
    }
}

impl Kind {
    pub fn default_value(&self) -> Value {
        match self {
            Kind::Switch(on) => Value::Bool(*on),
            Kind::Number { default, .. } => Value::Int(*default),
            Kind::Choice(all) => Value::Word(all.first().map_or("", |c| c.name).to_string()),
        }
    }

    pub fn takes(&self, v: &Value) -> bool {
        match (self, v) {
            (Kind::Switch(_), Value::Bool(_)) => true,
            (Kind::Number { from, to, .. }, Value::Int(n)) => (from..=to).contains(&n),
            (Kind::Choice(all), Value::Word(w)) => all.iter().any(|c| c.name == w),
            _ => false,
        }
    }

    /// The value a step up or down from `v` (a page's left and right), held
    /// at the ends.
    pub fn step(&self, v: &Value, up: bool) -> Value {
        match (self, v) {
            (Kind::Switch(_), _) => Value::Bool(up),
            (Kind::Number { from, to, step, .. }, Value::Int(n)) => {
                Value::Int(n.saturating_add(if up { *step } else { -step }).clamp(*from, *to))
            }
            (Kind::Choice(all), Value::Word(w)) => {
                let at = all.iter().position(|c| c.name == w).unwrap_or(0);
                let to = if up { (at + 1).min(all.len().saturating_sub(1)) } else { at.saturating_sub(1) };
                all.get(to).map_or_else(|| v.clone(), |c| Value::Word(c.name.to_string()))
            }
            _ => self.default_value(),
        }
    }

    /// The next value round (A on a page): a switch flipped, a choice's
    /// next and from the last the first; a number's step up.
    pub fn cycle(&self, v: &Value) -> Value {
        match (self, v) {
            (Kind::Switch(_), Value::Bool(on)) => Value::Bool(!on),
            (Kind::Choice(_), _) if self.step(v, true) == *v => self.default_value(),
            _ => self.step(v, true),
        }
    }
}

/// What it takes, as a refused line says it.
impl std::fmt::Display for Kind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Kind::Switch(_) => f.write_str("on or off"),
            Kind::Number { from, to, .. } => write!(f, "a whole number from {from} to {to}"),
            Kind::Choice(all) => f.write_str(&all.iter().map(|c| c.name).collect::<Vec<_>>().join(" or ")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: Kind = Kind::Number { default: 4, from: 0, to: 10, step: 4 };
    const FRUIT: Kind = Kind::Choice(&[Choice { name: "pear", label: "Pear" }, Choice { name: "fig", label: "A fig" }]);

    fn word(w: &str) -> Value {
        Value::Word(w.into())
    }

    #[test]
    fn a_value_reads_as_it_is_written() {
        for v in [Value::Bool(true), Value::Bool(false), Value::Int(-3), word("fig")] {
            assert_eq!(Value::parse(&v.to_string()), v);
        }
        assert_eq!(Value::parse("true"), Value::Bool(true));
    }

    #[test]
    fn a_setting_takes_only_what_it_holds() {
        let takes = |k: &Kind, s: &str| k.takes(&Value::parse(s));
        assert!(takes(&Kind::Switch(true), "off") && !takes(&Kind::Switch(true), "1"));
        assert!(takes(&SIZE, "0") && takes(&SIZE, "10") && !takes(&SIZE, "11") && !takes(&SIZE, "on"));
        assert!(takes(&FRUIT, "fig") && !takes(&FRUIT, "Fig") && !takes(&FRUIT, "0"));
        assert_eq!([SIZE.to_string(), FRUIT.to_string()], ["a whole number from 0 to 10", "pear or fig"]);
    }

    #[test]
    fn a_setting_no_line_could_set_is_not_sound() {
        let sound = |name, kind| Setting { name, label: "", help: "", kind }.is_sound();
        assert!(sound("size", SIZE) && sound("fruit", FRUIT) && sound("open", Kind::Switch(false)));
        assert!(!sound("two words", Kind::Switch(false)) && !sound("", Kind::Switch(false)));
        assert!(!sound("size", Kind::Number { default: 11, from: 0, to: 10, step: 1 }));
        const OFF: Kind = Kind::Choice(&[Choice { name: "pear", label: "" }, Choice { name: "off", label: "" }]);
        const TWICE: Kind = Kind::Choice(&[Choice { name: "pear", label: "" }, Choice { name: "pear", label: "" }]);
        assert!(!sound("fruit", OFF) && !sound("fruit", TWICE) && !sound("fruit", Kind::Choice(&[])));
    }

    /// Left and right stop at the ends; A goes round but on a number.
    #[test]
    fn steps_and_rounds() {
        let up = |k: &Kind, v: Value| k.step(&v, true);
        let down = |k: &Kind, v: Value| k.step(&v, false);
        assert_eq!([up(&SIZE, Value::Int(4)), up(&SIZE, Value::Int(8))], [Value::Int(8), Value::Int(10)]);
        assert_eq!([down(&SIZE, Value::Int(4)), down(&SIZE, Value::Int(0))], [Value::Int(0), Value::Int(0)]);
        assert_eq!([up(&FRUIT, word("pear")), up(&FRUIT, word("fig"))], [word("fig"), word("fig")]);
        assert_eq!([down(&FRUIT, word("fig")), down(&FRUIT, word("pear"))], [word("pear"), word("pear")]);
        assert_eq!(
            [up(&Kind::Switch(false), Value::Bool(true)), FRUIT.cycle(&word("fig"))],
            [Value::Bool(true), word("pear")]
        );
        assert_eq!(
            [FRUIT.cycle(&word("pear")), Kind::Switch(false).cycle(&Value::Bool(true))],
            [word("fig"), Value::Bool(false)]
        );
        assert_eq!(SIZE.cycle(&Value::Int(10)), Value::Int(10));
    }
}
