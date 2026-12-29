//! Why a mod is not loaded, in words for the one who made it.

use std::fmt;

use piney_rules::RuleError;

use crate::{API, DISC, MANIFEST, MODELS, MOVES, SOUNDS, TABLES, TEXT, TEXTURES};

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
    /// Nothing in it that this program knows.
    Empty,
    /// More files for its scripts than it may have.
    Many(usize),
    /// Another mod has its id.
    Twice(String),
    /// A mod it needs that is not there, is switched off or has a fault.
    Needs(String),
    /// One it needs that is of an earlier version than it wants.
    Older { id: String, least: String, has: String },
    /// It and others each want to come after the other.
    Round,
    /// A file of its changes to the game's tables that is not one: where, and
    /// what.
    Table(String),
    /// A file of its models that is not one: where, and what.
    Model(String),
    /// A file of its movements that is not one: where, and what.
    Moves(String),
    /// Something in its folder for the disc's files that does not belong there.
    Disc(String),
    /// A packed mod that cannot be unpacked.
    Packed(String),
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
            Fault::Script(why) | Fault::Table(why) | Fault::Model(why) | Fault::Moves(why) | Fault::Disc(why) => {
                f.write_str(why)
            }
            Fault::NoHook { file } => {
                let hooks: Vec<_> = piney_rules::HookKind::ALL.iter().map(|k| k.name()).collect();
                write!(f, "{file} has a function for none of the hooks ({})", hooks.join(", "))
            }
            Fault::Rule(e) => write!(f, "{e}"),
            Fault::Empty => write!(
                f,
                "it has nothing in it: no [[rule]] in {MANIFEST}, no folder {TEXTURES}, {SOUNDS}, {TEXT}, {TABLES}, \
                 {MODELS}, {MOVES} or {DISC}, and no script for other mods"
            ),
            Fault::Many(most) => write!(f, "it has more than {most} files for its scripts"),
            Fault::Twice(id) => write!(f, "another mod is called {id} already"),
            Fault::Needs(id) => write!(f, "it needs the mod {id}, which is not there or not loaded"),
            Fault::Older { id, least, has } => {
                write!(f, "it needs the mod {id} from version {least} on, and there is ")?;
                f.write_str(if has.is_empty() { "one that says no version" } else { has })
            }
            Fault::Round => write!(f, "it and another mod each want to come after the other"),
            Fault::Packed(why) => write!(f, "it cannot be unpacked: {why}"),
        }
    }
}

impl std::error::Error for Fault {}
