//! Why a rule's line or a rule itself is refused.

use std::fmt;

use crate::Kind;

#[derive(Clone, Debug)]
pub enum RuleError {
    /// Not a `rule` line.
    Usage,
    NoRule(String),
    NoSetting {
        rule: &'static str,
        setting: String,
    },
    /// A value the setting does not hold, and what it `takes`.
    BadValue {
        rule: &'static str,
        setting: &'static str,
        takes: &'static Kind,
    },
    /// A rule registered under an id that has one.
    Taken(&'static str),
    /// A rule registered under an id no line could name.
    BadId(&'static str),
    /// A rule registered with a setting of a name not one word or used
    /// twice, or of a kind that cannot be set or does not take its default.
    BadSetting {
        rule: &'static str,
        setting: &'static str,
    },
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleError::Usage => write!(f, "rule ID on|off, or rule ID SETTING VALUE"),
            RuleError::NoRule(id) => write!(f, "no rule {id} (rules: {})", crate::ids().join(", ")),
            RuleError::NoSetting { rule, setting } => write!(f, "{rule} has no {setting}"),
            RuleError::BadValue { rule, setting, takes } => write!(f, "{rule} {setting} takes {takes}"),
            RuleError::Taken(id) => write!(f, "a rule {id} is registered already"),
            RuleError::BadId(id) => write!(f, "{id} is no id for a rule: it is one word"),
            RuleError::BadSetting { rule, setting } => write!(f, "{rule}'s setting {setting} could not be set"),
        }
    }
}

impl std::error::Error for RuleError {}
