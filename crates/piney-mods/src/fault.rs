//! Why a mod is not loaded, in words for the one who made it.

use std::fmt;

use piney_rules::RuleError;

use crate::{API, MANIFEST};

#[derive(Debug)]
pub enum Fault {
    /// A file of it that cannot be read.
    File { file: String, why: std::io::Error },
    /// A file past [`crate::manifest::LARGEST`].
    Large { file: String },
    /// Its manifest is not one.
    Manifest(String),
    /// Made for a later API than this program's.
    Newer(u32),
    /// A setting that is not one of a switch, a number and a choice.
    Setting { rule: String, setting: String },
    /// A script named by a way out of the mod's folder.
    Outside(String),
    /// A script in no language there is.
    Language(String),
    /// A script that is not sound, in its language's words: where, and what.
    Script(String),
    /// A script with a function for no hook.
    NoHook { file: String },
    /// A rule the registry refuses.
    Rule(RuleError),
}

impl From<RuleError> for Fault {
    fn from(e: RuleError) -> Fault {
        Fault::Rule(e)
    }
}

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Fault::File { file, why } if why.kind() == std::io::ErrorKind::NotFound => write!(f, "it has no {file}"),
            Fault::File { file, why } => write!(f, "{file} cannot be read: {why}"),
            Fault::Large { file } => write!(f, "{file} is too large"),
            Fault::Manifest(why) => write!(f, "{MANIFEST}: {why}"),
            Fault::Newer(api) => {
                write!(f, "it is made for a later piney apples (its api is {api}, this program's {API})")
            }
            Fault::Setting { rule, setting } => {
                write!(f, "{MANIFEST}: {rule}'s setting {setting} wants one of switch, number and choice")
            }
            Fault::Outside(file) => write!(f, "{MANIFEST}: the script {file} is not in the mod's folder"),
            Fault::Language(file) => write!(f, "{MANIFEST}: the script {file} is neither .lua nor .rhai"),
            Fault::Script(why) => f.write_str(why),
            Fault::NoHook { file } => {
                let hooks: Vec<_> = piney_rules::HookKind::ALL.iter().map(|k| k.name()).collect();
                write!(f, "{file} has a function for none of the hooks ({})", hooks.join(", "))
            }
            Fault::Rule(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Fault {}
