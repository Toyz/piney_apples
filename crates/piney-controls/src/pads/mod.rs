//! The gamepads, as one source for the launcher and the game: gilrs's pads
//! (XInput and Windows.Gaming.Input, evdev, IOKit) and our own HID reading
//! of Sony's pads ([`hid`]), merged so a pad seen both ways is one
//! ([`merge`]), each through the runaway-input guard ([`guard`]). Every pad
//! is described when it connects ([`Pads::take_notes`]) and on asking
//! ([`Pads::describe`]), for a player's log.

pub mod guard;
pub mod hid;
pub mod mapping;
pub mod merge;
pub mod raw;
pub mod reading;
pub mod sony;

use std::time::Instant;

use gilrs::{Axis as GAxis, Button, EventType, GamepadId, Gilrs, GilrsBuilder, MappingSource};
use piney_input::Buttons;

pub use guard::Input;
pub use merge::{Chosen, PadKey};
use merge::{Merge, Seen};
use reading::{Axis, Reading};

/// gilrs's buttons as the PS2's: where a DualShock 2 has them.
const PAD: [(Button, Buttons); 16] = [
    (Button::DPadUp, Buttons::UP),
    (Button::DPadDown, Buttons::DOWN),
    (Button::DPadLeft, Buttons::LEFT),
    (Button::DPadRight, Buttons::RIGHT),
    (Button::South, Buttons::CROSS),
    (Button::East, Buttons::CIRCLE),
    (Button::West, Buttons::SQUARE),
    (Button::North, Buttons::TRIANGLE),
    (Button::LeftTrigger, Buttons::L1),
    (Button::RightTrigger, Buttons::R1),
    (Button::LeftTrigger2, Buttons::L2),
    (Button::RightTrigger2, Buttons::R2),
    (Button::Start, Buttons::START),
    (Button::Select, Buttons::SELECT),
    (Button::LeftThumb, Buttons::L3),
    (Button::RightThumb, Buttons::R3),
];

/// gilrs's axes in [`Axis`] order.
const AXES: [GAxis; 6] =
    [GAxis::LeftStickX, GAxis::LeftStickY, GAxis::RightStickX, GAxis::RightStickY, GAxis::DPadX, GAxis::DPadY];

/// A gilrs pad while connected: which axes it has reported (before that,
/// gilrs's 0 is no reading), and the buttons pressed since the last poll.
#[derive(Debug)]
struct GilrsPad {
    id: GamepadId,
    reported: [bool; 6],
    tapped: Buttons,
}

/// The pads, read as one.
pub struct Pads {
    gilrs: Option<Gilrs>,
    hid: Option<hid::reader::Reader>,
    connected: Vec<GilrsPad>,
    merge: Merge,
    notes: Vec<String>,
    /// The last poll's events drained from gilrs, and the pad read.
    events: usize,
    chosen: Option<Chosen>,
}

impl std::fmt::Debug for Pads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pads").field("gilrs", &self.gilrs.is_some()).field("hid", &self.hid.is_some()).finish()
    }
}

impl Pads {
    /// gilrs (no filters: its dead zone rescales a stick and can zero one
    /// axis alone; the game has its own) and the HID reader, each where it
    /// can start; why not goes to the notes.
    pub fn new() -> Pads {
        let mut notes = Vec::new();
        let gilrs = GilrsBuilder::new()
            .with_default_filters(false)
            .build()
            .map_err(|e| notes.push(format!("gamepads through gilrs: none ({e})")))
            .ok();
        let hid =
            hid::reader::Reader::start().map_err(|e| notes.push(format!("Sony pads through HID: none ({e})"))).ok();
        Pads { gilrs, hid, connected: Vec::new(), merge: Merge::default(), notes, events: 0, chosen: None }
    }

    /// gilrs, for the rumble.
    pub fn gilrs_mut(&mut self) -> Option<&mut Gilrs> {
        self.gilrs.as_mut()
    }

    /// The pad read now and its input, after the guard; None with no pad.
    pub fn poll(&mut self, now: Instant) -> Option<Input> {
        let mut seen = self.gilrs_seen();
        if let Some(hid) = &self.hid {
            self.notes.extend(hid.notes());
            // A HID pad joins with its first report, which is what it held
            // at connect: the guard learns its rests from that.
            seen.extend(hid.pads().into_iter().filter_map(|p| {
                Some(Seen {
                    key: PadKey::Hid(p.id),
                    ids: Some((p.vendor, p.product)),
                    known: true,
                    reading: p.reading?,
                })
            }));
        }
        let mut notes = Vec::new();
        self.chosen = self.merge.step(&seen, now, &mut notes);
        self.notes.extend(notes.iter().map(ToString::to_string));
        self.chosen.map(|c| c.input)
    }

    /// The read pad's buttons pressed since the last poll, let go or not.
    pub fn tapped(&self) -> Buttons {
        self.chosen.map_or(Buttons::NONE, |c| c.input.tapped)
    }

    /// gilrs's events drained, its connections noted, its pads' readings.
    fn gilrs_seen(&mut self) -> Vec<Seen> {
        let Some(gilrs) = &mut self.gilrs else { return Vec::new() };
        // Drained first: they bring gilrs's connections up to date.
        let mut events = Vec::new();
        while let Some(ev) = gilrs.next_event() {
            events.push((ev.id, ev.event));
        }
        self.events = events.len();
        let now: Vec<GamepadId> = gilrs.gamepads().filter(|(_, g)| g.is_connected()).map(|(id, _)| id).collect();
        self.connected.retain(|p| {
            let here = now.contains(&p.id);
            if !here {
                self.notes.push(format!("pad gilrs {} disconnected", p.id));
            }
            here
        });
        for &id in &now {
            if !self.connected.iter().any(|p| p.id == id) {
                self.notes.push(format!("pad gilrs {id} connected: {}", gilrs_line(gilrs, id)));
                self.connected.push(GilrsPad { id, reported: [false; 6], tapped: Buttons::NONE });
            }
        }
        for (id, event) in events {
            let Some(p) = self.connected.iter_mut().find(|p| p.id == id) else { continue };
            match event {
                EventType::AxisChanged(a, ..) => {
                    if let Some(i) = AXES.iter().position(|&x| x == a) {
                        p.reported[i] = true;
                    }
                }
                EventType::ButtonPressed(b, _) => {
                    if let Some(&(_, bits)) = PAD.iter().find(|(x, _)| *x == b) {
                        p.tapped |= bits;
                    }
                }
                _ => {}
            }
        }
        self.connected
            .iter_mut()
            .filter_map(|p| {
                let g = gilrs.connected_gamepad(p.id)?;
                let buttons =
                    PAD.iter().filter(|(b, _)| g.is_pressed(*b)).fold(Buttons::NONE, |acc, &(_, bits)| acc | bits);
                let trigger = |b| g.button_data(b).map_or(0.0, |d| d.value());
                let reading = Reading {
                    buttons,
                    tapped: std::mem::take(&mut p.tapped) | buttons,
                    // A value gilrs holds without an event (its state at connect)
                    // counts as reported too.
                    axes: std::array::from_fn(|i| {
                        let v = g.value(AXES[i]);
                        (p.reported[i] || v != 0.0).then_some(v)
                    }),
                    triggers: [trigger(Button::LeftTrigger2), trigger(Button::RightTrigger2)],
                };
                let ids = g.vendor_id().zip(g.product_id());
                let known = g.mapping_source() != MappingSource::None;
                Some(Seen { key: PadKey::Gilrs(usize::from(p.id)), ids, known, reading })
            })
            .collect()
    }

    /// What happened since the last call: connections, what the guard
    /// learnt, which pad is read. For the log, at INFO.
    pub fn take_notes(&mut self) -> Vec<String> {
        std::mem::take(&mut self.notes)
    }

    /// Every pad, one per line, as the log has them at connect; the one
    /// read marked.
    pub fn describe(&self) -> String {
        let mut lines = Vec::new();
        let active = self.chosen.map(|c| c.key);
        let mark = |k: PadKey| if active == Some(k) { " [read]" } else { "" };
        match &self.gilrs {
            Some(gilrs) => lines.extend(gilrs.gamepads().map(|(id, g)| {
                let k = PadKey::Gilrs(usize::from(id));
                let state = if g.is_connected() { "" } else { " (not connected)" };
                format!("pad gilrs {id}{state}{}: {}", mark(k), gilrs_line(gilrs, id))
            })),
            None => lines.push("gilrs: not running".into()),
        }
        match &self.hid {
            Some(hid) => lines.extend(hid.pads().iter().map(|p| {
                let rest = p.reading.map_or_else(|| "no report yet".into(), |r| axes_now(&r.axes));
                format!("pad hid {}{}: {}; now {rest}", p.id, mark(PadKey::Hid(p.id)), p.line)
            })),
            None => lines.push("HID: not running".into()),
        }
        if lines.is_empty() {
            lines.push("no gamepads".into());
        }
        lines.join("\n")
    }

    /// The pad read and what it gave, for a pad log's frame line.
    pub fn frame_line(&self) -> String {
        let Some(c) = self.chosen else { return format!("no pad events {}", self.events) };
        let a = c.input.axes;
        format!(
            "pad {} events {} ls {:+.3} {:+.3} rs {:+.3} {:+.3} l2 {:.3} r2 {:.3} hat {:+.3} {:+.3}",
            c.key, self.events, a[0], a[1], a[2], a[3], c.input.triggers[0], c.input.triggers[1], a[4], a[5]
        )
    }
}

impl Default for Pads {
    fn default() -> Pads {
        Pads::new()
    }
}

/// Sticks and hat as reported, or not yet.
fn axes_now(axes: &[Option<f32>; 6]) -> String {
    Axis::ALL
        .iter()
        .zip(axes)
        .filter(|(a, _)| !a.is_hat())
        .map(|(a, v)| match v {
            Some(v) => format!("{} {v:+.3}", a.name()),
            None => format!("{} not reported", a.name()),
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// A gilrs pad for the log: its names, ids, uuid and mapping. On Windows a
/// nil uuid is a pad Windows presents as an Xbox one (Windows.Gaming.Input's
/// Gamepad): XInput, or a virtual pad (Steam Input, DS4Windows).
fn gilrs_line(gilrs: &Gilrs, id: GamepadId) -> String {
    let g = gilrs.gamepad(id);
    let ids = match (g.vendor_id(), g.product_id()) {
        (Some(v), Some(p)) => format!("{v:04x}:{p:04x}"),
        _ => "ids unknown".into(),
    };
    let uuid: String = g.uuid().iter().map(|b| format!("{b:02x}")).collect();
    let mapping = match g.mapping_source() {
        MappingSource::SdlMappings => format!("{:?} (gamecontrollerdb)", g.map_name().unwrap_or("?")),
        MappingSource::Driver => "the driver's".into(),
        MappingSource::None => "none (gilrs's default guess)".into(),
    };
    let kind = if cfg!(windows) && g.uuid() == [0; 16] { ", an Xbox-type pad to Windows" } else { "" };
    let now = AXES.iter().map(|&a| format!("{:+.3}", g.value(a))).collect::<Vec<_>>().join(" ");
    format!(
        "{:?} (os name {:?}), {ids}, uuid {uuid}{kind}, mapping {mapping}, power {:?}, sticks and hat now {now}",
        g.name(),
        g.os_name(),
        g.power_info()
    )
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn unguarded(r: &Reading) -> Input {
        Input { buttons: r.buttons, tapped: r.tapped, axes: r.axes.map(|a| a.unwrap_or(0.0)), triggers: r.triggers }
    }

    /// By hand: the notes and the `pads` listing for this machine's pads,
    /// as the log would have them after two seconds (`cargo test -p
    /// piney-controls pads_here -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn pads_here() {
        let mut pads = Pads::new();
        let end = Instant::now() + Duration::from_secs(2);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
            pads.poll(Instant::now());
            for n in pads.take_notes() {
                eprintln!("{n}");
            }
        }
        eprintln!("{}", pads.describe());
    }

    /// By hand, with a Sony pad plugged in and its OS driver loaded (so
    /// gilrs sees it too): `cargo test -p piney-controls both_paths_agree --
    /// --ignored --nocapture`, then move the sticks, the triggers and the
    /// D-pad and press every button for 20 seconds. Where both paths hold
    /// still, their PS2 bytes must be the same.
    #[test]
    #[ignore]
    fn both_paths_agree() {
        let mut pads = Pads::new();
        let end = Instant::now() + Duration::from_secs(20);
        let (mut still, mut differ) = (0, 0);
        let mut last: Option<(piney_input::Raw, piney_input::Raw)> = None;
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(10));
            let gilrs = pads.gilrs_seen();
            let hid = pads.hid.as_ref().expect("HID is running").pads();
            for n in pads.take_notes() {
                eprintln!("{n}");
            }
            let Some(h) = hid.iter().find(|h| h.reading.is_some()) else { continue };
            let Some(g) = gilrs.iter().find(|s| s.ids == Some((h.vendor, h.product))) else { continue };
            // gilrs knows a stick's place only from its first event (none at
            // connect), so until every stick axis has moved it reads centre
            // where HID reads the true rest: no comparison until then.
            if g.reading.axes[..4].iter().any(Option::is_none) {
                continue;
            }
            let pair = (raw::raw(&unguarded(&g.reading)), raw::raw(&unguarded(&h.reading.expect("found"))));
            if last == Some(pair) {
                still += 1;
                if pair.0 != pair.1 {
                    differ += 1;
                    eprintln!("gilrs {:?}\nhid   {:?}", pair.0, pair.1);
                }
            }
            last = Some(pair);
        }
        eprintln!("{still} polls held still, {differ} differing");
        assert!(still > 0, "no Sony pad seen by both paths");
        assert_eq!(differ, 0);
    }
}
