//! What goes wrong bringing saves onto a card and editing them there. The
//! launcher shows these to the player as they are.

use std::fmt;
use std::path::{Path, PathBuf};

use piney_data::volume::Volume;

#[derive(Debug)]
pub enum CardError {
    /// A file or folder that could not be read or written.
    File { path: PathBuf, error: std::io::Error },
    /// A PCSX2 card image, or a file in one, that does not read.
    Image { path: PathBuf, error: piney_data::Error },
    /// Nothing at `src` of what was `wanted`.
    NoSave { src: PathBuf, wanted: String },
    /// Lone slot files of another part than the one asked for.
    OtherPart { src: PathBuf, has: Volume, wanted: Volume },
    /// A slot file of no `.hack` save's size.
    Size(usize),
    /// A slot file of the later parts' size, the part not given.
    WhichPart,
    /// A slot file whose bytes are no save.
    Save(piney_data::Error),
    /// An import of chosen saves with none chosen.
    NothingChosen,
    /// A chosen save the source does not have, by its slot from 0.
    NotOffered { part: Volume, slot: usize },
    /// A slot past the twelfth, from 0.
    NoSlot { part: Volume, slot: usize },
    /// Two chosen saves for one slot.
    Twice { part: Volume, slot: usize },
    /// A slot with no save in it.
    Empty { part: Volume, slot: usize },
    /// A slot whose file is too short for its part's save.
    Short { part: Volume, slot: usize, len: usize },
    /// A slot whose bytes do not sum to what its index record says.
    Sum { part: Volume, slot: usize },
    /// A backup whose index does not reach the slot.
    ShortBackup(PathBuf),
}

impl CardError {
    pub(crate) fn file(path: &Path, error: std::io::Error) -> CardError {
        CardError::File { path: path.to_path_buf(), error }
    }

    pub(crate) fn image(path: &Path, error: piney_data::Error) -> CardError {
        CardError::Image { path: path.to_path_buf(), error }
    }
}

impl fmt::Display for CardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use CardError::*;
        match self {
            File { path, error } => write!(f, "{}: {error}", path.display()),
            Image { path, error } => write!(f, "{}: {error}", path.display()),
            NoSave { src, wanted } => write!(f, "{}: no {wanted}", src.display()),
            OtherPart { src, has, wanted } => {
                write!(f, "{}: a save of {}, not of {}", src.display(), has.title(), wanted.title())
            }
            Size(n) => write!(f, "a slot of {n:#x} bytes is no .hack save"),
            WhichPart => write!(f, "a slot of 0x8d84 bytes is a later part's: say which part's it is"),
            Save(e) => write!(f, "{e}"),
            NothingChosen => write!(f, "no save chosen"),
            NotOffered { part, slot } => write!(f, "no {} save in slot {} to bring", part.name(), slot + 1),
            NoSlot { part, slot } => write!(f, "{} has no slot {}", part.name(), slot + 1),
            Twice { part, slot } => write!(f, "two saves chosen for {} slot {}", part.name(), slot + 1),
            Empty { part, slot } => write!(f, "{} slot {} is empty", part.name(), slot + 1),
            Short { part, slot, len } => {
                write!(f, "{0} slot {1}'s file is {len:#x} bytes, not a save of {0}", part.name(), slot + 1)
            }
            Sum { part, slot } => write!(
                f,
                "{} slot {} does not load in the game: its bytes do not match its index record's sum",
                part.name(),
                slot + 1
            ),
            ShortBackup(path) => write!(f, "{}: the backup's index is short", path.display()),
        }
    }
}

impl std::error::Error for CardError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CardError::File { error, .. } => Some(error),
            CardError::Image { error, .. } | CardError::Save(error) => Some(error),
            _ => None,
        }
    }
}
