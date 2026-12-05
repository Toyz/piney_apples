//! Our own HID reading of Sony's pads: the device's report descriptor
//! parsed ([`descriptor`]), its default input report laid out as a pad's
//! controls ([`layout`]), and a thread per pad reading it ([`reader`]).
//! hidapi is the transport only.

pub mod descriptor;
pub mod layout;
pub mod reader;

#[cfg(test)]
pub(crate) mod testpad;
