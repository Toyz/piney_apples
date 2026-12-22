//! What keeps a gamepad or the pointer from being used.

use std::fmt;

use crate::pads::hid::descriptor::Malformed;

#[derive(Debug)]
pub enum ControlError {
    /// HID cannot be read on this machine.
    Hid(hidapi::HidError),
    /// A reader's thread that would not start.
    Thread {
        reader: &'static str,
        error: std::io::Error,
    },
    /// A pad left alone, and why.
    Pad(&'static str),
    /// A pad that would not open.
    Open(hidapi::HidError),
    /// A pad that gives no report descriptor.
    NoDescriptor(hidapi::HidError),
    Descriptor(Malformed),
    /// The pointer neither held nor let go.
    Pointer(winit::error::ExternalError),
}

impl fmt::Display for ControlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ControlError::Hid(e) => write!(f, "HID: {e}"),
            ControlError::Thread { reader, error } => write!(f, "{reader}: {error}"),
            ControlError::Pad(why) => write!(f, "{why}"),
            ControlError::Open(e) => write!(f, "it would not open: {e}"),
            ControlError::NoDescriptor(e) => write!(f, "no report descriptor: {e}"),
            ControlError::Descriptor(e) => write!(f, "{e}"),
            ControlError::Pointer(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ControlError {}
