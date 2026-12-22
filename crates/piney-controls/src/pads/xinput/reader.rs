//! The XInput side: a thread asks every connected slot for its state every
//! [`EVERY`], and the empty ones only every [`LOOK`] (asking an empty slot
//! is slow). It keeps only the newest reading and the buttons pressed
//! since the last look, as the HID reader does: nothing queues, and a
//! press between two frames is not lost. A state is taken when its packet
//! number or its contents change, so a driver that forgets to count reads
//! too. XInput gives no vendor or product id: its pads carry none.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use piney_input::Buttons;

use super::{Battery, Capabilities, Decoder, Gamepad, NOT_CONNECTED, SLOTS, State};
use crate::ControlError;
use crate::pads::reading::Reading;

/// How often a connected slot is asked.
pub const EVERY: Duration = Duration::from_millis(3);
/// How often the empty slots are asked.
pub const LOOK: Duration = Duration::from_secs(1);

/// What the reader asks of XInput, a slot (0..4) at a time: xinput1_4 on
/// Windows, a test's pads elsewhere. Its calls may come from any thread.
pub trait Api: Send + Sync {
    /// The slot's state, or the error code (NOT_CONNECTED: no pad).
    fn state(&self, slot: u8) -> Result<State, u32>;
    fn capabilities(&self, slot: u8) -> Option<Capabilities>;
    fn battery(&self, slot: u8) -> Option<Battery>;
    /// The two motors' speeds, left (large) and right (small).
    fn vibrate(&self, slot: u8, speeds: [u16; 2]) -> Result<(), u32>;
}

/// An XInput pad as the merge and the log see it.
#[derive(Clone, Debug)]
pub struct Pad {
    pub id: u32,
    pub slot: u8,
    /// The connection and the details for the log.
    pub line: String,
    pub reading: Reading,
}

#[derive(Debug)]
struct Shown {
    pad: Pad,
    /// Pressed since the last [`Reader::pads`].
    tapped: Buttons,
}

#[derive(Debug, Default)]
struct Shared {
    pads: Mutex<Vec<Shown>>,
    notes: Mutex<Vec<String>>,
    stop: AtomicBool,
}

impl Shared {
    fn note(&self, line: String) {
        self.notes.lock().unwrap_or_else(PoisonError::into_inner).push(line);
    }

    fn pads(&self) -> std::sync::MutexGuard<'_, Vec<Shown>> {
        self.pads.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The ids the XInput pads are given, in the order found.
static NEXT_ID: AtomicU32 = AtomicU32::new(0);

/// A slot's pad while connected: its id, its last state, its decoder.
#[derive(Debug)]
struct Live {
    id: u32,
    last: State,
    decoder: Decoder,
}

/// The slots, asked on the reader's schedule.
struct Poller {
    api: Arc<dyn Api>,
    slots: [Option<Live>; SLOTS as usize],
    /// When the empty slots are next asked.
    look: Instant,
}

impl Poller {
    fn new(api: Arc<dyn Api>, now: Instant) -> Poller {
        Poller { api, slots: Default::default(), look: now }
    }

    /// One round: the connected slots, and the empty ones when it is time.
    fn poll(&mut self, now: Instant, shared: &Shared) {
        let look = now >= self.look;
        if look {
            self.look = now + LOOK;
        }
        for (slot, live) in (0..SLOTS).zip(self.slots.iter_mut()) {
            if live.is_none() && !look {
                continue;
            }
            match (self.api.state(slot), live.take()) {
                (Ok(state), None) => *live = Some(connect(self.api.as_ref(), slot, state, shared)),
                (Ok(state), Some(mut l)) => {
                    if state != l.last {
                        l.last = state;
                        let reading = l.decoder.read(&state.pad);
                        if let Some(s) = shared.pads().iter_mut().find(|s| s.pad.id == l.id) {
                            s.tapped |= reading.buttons;
                            s.pad.reading = reading;
                        }
                    }
                    *live = Some(l);
                }
                (Err(code), Some(l)) => {
                    let why = if code == NOT_CONNECTED { String::new() } else { format!(" (error {code})") };
                    shared.note(format!("pad xinput {} disconnected: slot {slot}{why}", l.id));
                    shared.pads().retain(|s| s.pad.id != l.id);
                }
                (Err(_), None) => {}
            }
        }
    }
}

/// A pad found in `slot`: its line noted, its first reading shown.
fn connect(api: &dyn Api, slot: u8, state: State, shared: &Shared) -> Live {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    let mut decoder = Decoder::default();
    let reading = decoder.read(&state.pad);
    let line = line(slot, api.capabilities(slot), api.battery(slot));
    shared.note(format!("pad xinput {id} connected: {line}; first state: {}", first_state(&state)));
    shared.pads().push(Shown { pad: Pad { id, slot, line, reading }, tapped: reading.buttons });
    Live { id, last: state, decoder }
}

/// A pad for the log: its slot and what XInput tells of it.
fn line(slot: u8, caps: Option<Capabilities>, battery: Option<Battery>) -> String {
    let caps = caps.map_or_else(|| "capabilities not given".into(), |c| c.to_string());
    let battery = battery.map_or_else(|| "battery not given".into(), |b| b.to_string());
    format!("slot {slot}, {caps}, {battery}, no vendor or product id (XInput gives none)")
}

/// A state as it came: the raw sticks, triggers, buttons and packet.
fn first_state(s: &State) -> String {
    let Gamepad { buttons, triggers, thumbs } = s.pad;
    format!(
        "sticks {} {} {} {}, triggers {} {}, buttons {buttons:04x}, packet {}",
        thumbs[0], thumbs[1], thumbs[2], thumbs[3], triggers[0], triggers[1], s.packet
    )
}

/// The reader: its thread stops when it is dropped.
pub struct Reader {
    shared: Arc<Shared>,
    api: Arc<dyn Api>,
}

impl std::fmt::Debug for Reader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader").field("pads", &self.shared.pads().len()).finish()
    }
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Reader {
    /// The reader on Windows's xinput1_4.
    #[cfg(windows)]
    pub fn start() -> Result<Reader, ControlError> {
        Reader::spawn(Arc::new(super::win32::XInput))
    }

    /// The reader on `api`: every slot asked once before it returns (so
    /// the first poll knows the pads there), then its thread started.
    pub fn spawn(api: Arc<dyn Api>) -> Result<Reader, ControlError> {
        let shared = Arc::new(Shared::default());
        let mut poller = Poller::new(api.clone(), Instant::now());
        poller.poll(Instant::now(), &shared);
        let s = shared.clone();
        std::thread::Builder::new()
            .name("pads-xinput".into())
            .spawn(move || {
                while !s.stop.load(Ordering::Relaxed) {
                    std::thread::sleep(EVERY);
                    poller.poll(Instant::now(), &s);
                }
            })
            .map_err(|error| ControlError::Thread { reader: "XInput", error })?;
        Ok(Reader { shared, api })
    }

    /// Each pad connected, its buttons pressed since the last call ORed
    /// into its reading's `tapped`.
    pub fn pads(&self) -> Vec<Pad> {
        self.shared
            .pads()
            .iter_mut()
            .map(|s| {
                let mut pad = s.pad.clone();
                pad.reading.tapped = std::mem::take(&mut s.tapped) | pad.reading.buttons;
                pad
            })
            .collect()
    }

    /// Each pad connected, as it is, its taps left for [`Reader::pads`].
    pub fn listed(&self) -> Vec<Pad> {
        self.shared.pads().iter().map(|s| s.pad.clone()).collect()
    }

    /// What the thread has to say since the last call.
    pub fn notes(&self) -> Vec<String> {
        std::mem::take(&mut *self.shared.notes.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The calls, for the rumble.
    pub fn api(&self) -> Arc<dyn Api> {
        self.api.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Four slots a test fills, counting the calls on each.
    #[derive(Default)]
    struct Fake {
        states: Mutex<[Option<State>; 4]>,
        asked: Mutex<[u32; 4]>,
    }

    impl Fake {
        fn set(&self, slot: usize, s: Option<State>) {
            self.states.lock().unwrap()[slot] = s;
        }
    }

    impl Api for Fake {
        fn state(&self, slot: u8) -> Result<State, u32> {
            self.asked.lock().unwrap()[usize::from(slot)] += 1;
            self.states.lock().unwrap()[usize::from(slot)].ok_or(NOT_CONNECTED)
        }
        fn capabilities(&self, _: u8) -> Option<Capabilities> {
            Some(Capabilities { kind: 1, subtype: 1, flags: 0x01 })
        }
        fn battery(&self, _: u8) -> Option<Battery> {
            Some(Battery { kind: 1, level: 3 })
        }
        fn vibrate(&self, _: u8, _: [u16; 2]) -> Result<(), u32> {
            Ok(())
        }
    }

    fn pressing(packet: u32, buttons: u16) -> Option<State> {
        Some(State { packet, pad: Gamepad { buttons, ..Gamepad::default() } })
    }

    fn reader_on(fake: &Arc<Fake>) -> (Poller, Reader, Instant) {
        let t0 = Instant::now();
        let api: Arc<dyn Api> = fake.clone();
        let shared = Arc::new(Shared::default());
        shared.stop.store(true, Ordering::Relaxed);
        (Poller::new(api.clone(), t0), Reader { shared, api }, t0)
    }

    /// Over just past a second of rounds a connected slot is asked every
    /// round, the three empty ones twice (at the start and a second on).
    #[test]
    fn empty_slots_asked_seldom() {
        let fake = Arc::new(Fake::default());
        fake.set(1, pressing(1, 0));
        let (mut p, r, t0) = reader_on(&fake);
        let rounds = 335;
        for i in 0..rounds {
            p.poll(t0 + EVERY * i, &r.shared);
        }
        assert_eq!(*fake.asked.lock().unwrap(), [2, rounds, 2, 2]);
    }

    /// A press and its release between two looks is in the second look's
    /// `tapped`, and in no later one.
    #[test]
    fn a_press_between_looks_is_kept() {
        let fake = Arc::new(Fake::default());
        fake.set(0, pressing(1, 0));
        let (mut p, r, t0) = reader_on(&fake);
        p.poll(t0, &r.shared);
        assert_eq!(r.pads()[0].reading.tapped, Buttons::NONE);
        fake.set(0, pressing(2, super::super::bits::A));
        p.poll(t0 + EVERY, &r.shared);
        fake.set(0, pressing(3, 0));
        p.poll(t0 + EVERY * 2, &r.shared);
        let pad = &r.listed()[0];
        assert_eq!((pad.reading.buttons, pad.reading.tapped), (Buttons::NONE, Buttons::NONE), "listed leaves the tap");
        let pad = &r.pads()[0];
        assert_eq!((pad.reading.buttons, pad.reading.tapped), (Buttons::NONE, Buttons::CROSS));
        assert_eq!(r.pads()[0].reading.tapped, Buttons::NONE);
    }

    /// A new state under an unchanged packet number is read all the same.
    #[test]
    fn a_change_without_a_new_packet() {
        let fake = Arc::new(Fake::default());
        fake.set(2, pressing(7, 0));
        let (mut p, r, t0) = reader_on(&fake);
        p.poll(t0, &r.shared);
        fake.set(2, pressing(7, super::super::bits::DPAD_DOWN));
        p.poll(t0 + EVERY, &r.shared);
        assert_eq!(r.pads()[0].reading.buttons, Buttons::DOWN);
    }

    /// Unplugged, the pad is gone and noted; plugged in again (found at the
    /// next look of the empty slots) it is a new pad with a new id.
    #[test]
    fn unplugged_and_plugged_in_again() {
        let fake = Arc::new(Fake::default());
        fake.set(3, pressing(1, 0));
        let (mut p, r, t0) = reader_on(&fake);
        p.poll(t0, &r.shared);
        let first = r.pads()[0].id;
        let notes = r.notes();
        assert_eq!(notes.len(), 1);
        assert_eq!(
            notes[0],
            format!(
                "pad xinput {first} connected: slot 3, type 1 (gamepad), subtype 1 (gamepad), flags 0001 (force feedback), \
                 wired, no vendor or product id (XInput gives none); first state: sticks 0 0 0 0, triggers 0 0, buttons 0000, packet 1"
            )
        );
        fake.set(3, None);
        p.poll(t0 + EVERY, &r.shared);
        assert!(r.pads().is_empty());
        assert_eq!(r.notes(), [format!("pad xinput {first} disconnected: slot 3")]);
        fake.set(3, pressing(1, 0));
        p.poll(t0 + EVERY * 2, &r.shared);
        assert!(r.pads().is_empty(), "an empty slot waits for the next look");
        p.poll(t0 + LOOK, &r.shared);
        let pads = r.pads();
        assert_eq!(pads.len(), 1);
        assert_ne!(pads[0].id, first);
        assert_eq!(pads[0].slot, 3);
    }
}
