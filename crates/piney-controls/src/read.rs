//! The keyboard and the pads as one PS2 pad report, and buttons by name.

use std::time::Instant;

use piney_input::{Buttons, Raw};

use crate::keyboard::Keyboard;
use crate::pads::Pads;

/// This frame's report: the keyboard and the pad read ([`Pads`]) together,
/// a stick's keys over the pad's stick. With `log`, what was read is
/// described there for the pad log ([`Pads::frame_line`]).
pub fn read(keyboard: &Keyboard, pads: Option<&mut Pads>, log: Option<&mut String>) -> Raw {
    let mut raw = Raw { buttons: keyboard.buttons(), ..Raw::default() };
    if let Some(pads) = pads {
        if let Some(input) = pads.poll(Instant::now()) {
            let pad = crate::pads::raw::raw(&input);
            raw = Raw { buttons: raw.buttons | pad.buttons, ..pad };
        }
        if let Some(log) = log {
            *log = pads.frame_line();
        }
    }
    if let Some((x, y)) = keyboard.left_stick() {
        (raw.lx, raw.ly) = (x, y);
    }
    if let Some((x, y)) = keyboard.right_stick() {
        (raw.rx, raw.ry) = (x, y);
    }
    raw
}

/// Buttons by name, for scripted presses: `cross`, `circle`, `square`,
/// `triangle`, `up`, `down`, `left`, `right`, `start`, `select`, `l1`,
/// `r1`, `l2`, `r2`, `l3`, `r3`.
pub fn button(name: &str) -> Option<Buttons> {
    Some(match name {
        "cross" | "x" => Buttons::CROSS,
        "circle" | "o" => Buttons::CIRCLE,
        "square" => Buttons::SQUARE,
        "triangle" => Buttons::TRIANGLE,
        "up" => Buttons::UP,
        "down" => Buttons::DOWN,
        "left" => Buttons::LEFT,
        "right" => Buttons::RIGHT,
        "start" => Buttons::START,
        "select" => Buttons::SELECT,
        "l1" => Buttons::L1,
        "r1" => Buttons::R1,
        "l2" => Buttons::L2,
        "r2" => Buttons::R2,
        "l3" => Buttons::L3,
        "r3" => Buttons::R3,
        _ => return None,
    })
}
