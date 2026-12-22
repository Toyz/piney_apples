//! Why a volume's reference cannot be read from a disc.

use std::fmt;
use std::path::PathBuf;

use piney_data::volume::Volume;

#[derive(Debug)]
pub enum CodexError {
    /// The disc, or that it holds no port data.
    Disc { path: PathBuf, error: piney_data::Error },
    /// Its event scripts.
    Events { path: PathBuf, error: piney_event::Error },
    /// One of the volume's tables.
    Tables { volume: Volume, error: piney_data::Error },
}

impl fmt::Display for CodexError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CodexError::Disc { path, error } => write!(f, "{}: {error}", path.display()),
            CodexError::Events { path, error } => write!(f, "{}: {error}", path.display()),
            CodexError::Tables { volume, error } => write!(f, "{}'s tables: {error}", volume.title()),
        }
    }
}

impl std::error::Error for CodexError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CodexError::Disc { error, .. } | CodexError::Tables { error, .. } => Some(error),
            CodexError::Events { error, .. } => Some(error),
        }
    }
}
