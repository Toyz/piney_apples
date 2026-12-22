//! What goes wrong reading, parsing and writing events.

use std::fmt;

#[derive(Debug)]
pub enum Error {
    /// The disc or a file on it.
    Data(piney_data::Error),
    /// What was read is not what it should be, or cannot be written.
    Format(String),
    /// The text form ([`crate::text`]) at a line, counted from 1.
    Line { line: usize, msg: String },
    /// The game's form ([`crate::official::decode`]) at a short of the array.
    Short { at: usize, msg: String },
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn format(msg: impl Into<String>) -> Error {
        Error::Format(msg.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Data(e) => write!(f, "{e}"),
            Error::Format(s) => write!(f, "{s}"),
            Error::Line { line, msg } => write!(f, "line {line}: {msg}"),
            Error::Short { at, msg } => write!(f, "at short {at} (+0x{:x}): {msg}", 2 * at),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Data(e) => Some(e),
            _ => None,
        }
    }
}

impl From<piney_data::Error> for Error {
    fn from(e: piney_data::Error) -> Self {
        Error::Data(e)
    }
}
