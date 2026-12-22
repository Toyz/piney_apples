//! Why a rule's line or a rule itself is refused.

use std::fmt;

use crate::Value;

#[derive(Clone, Debug, PartialEq)]
pub enum RuleError {
    /// Not a `rule` line.
    Usage,
    NoRule(String),
    NoSetting {
        rule: &'static str,
        setting: String,
    },
    /// A value of another kind than the setting's default, `like`.
    BadValue {
        rule: &'static str,
        setting: &'static str,
        like: Value,
    },
    /// A rule registered under an id that has one.
    Taken(&'static str),
}

impl fmt::Display for RuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RuleError::Usage => write!(f, "rule ID on|off, or rule ID SETTING VALUE"),
            RuleError::NoRule(id) => write!(f, "no rule {id} (rules: {})", crate::ids().join(", ")),
            RuleError::NoSetting { rule, setting } => write!(f, "{rule} has no {setting}"),
            RuleError::BadValue { rule, setting, like } => write!(f, "{rule} {setting} takes a value like {like}"),
            RuleError::Taken(id) => write!(f, "a rule {id} is registered already"),
        }
    }
}

impl std::error::Error for RuleError {}
