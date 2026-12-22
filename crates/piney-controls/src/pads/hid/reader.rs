//! The HID side: a thread looks for Sony pads every second (so a pad
//! plugged in later is found), opens each new one, reads its descriptor
//! and starts a thread on it. That thread keeps only the newest reading
//! and the buttons pressed since the last look: nothing queues up however
//! seldom the reader is asked, so a slow frame never replays old input.

use std::ffi::CString;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use hidapi::{BusType, DeviceInfo, HidApi, HidDevice};
use piney_input::Buttons;

use super::descriptor::Descriptor;
use super::layout::Layout;
use crate::ControlError;
use crate::pads::mapping::Mapping;
use crate::pads::reading::{Decoder, Reading};
use crate::pads::sony;

/// How often the devices are listed again.
const LOOK: Duration = Duration::from_secs(1);
/// A device that would not open is tried again after this.
const RETRY: Duration = Duration::from_secs(10);
/// A read's wait, so a thread sees the stop in time.
const WAIT_MS: i32 = 100;
/// Reports of another id before the pad is said to send none of its own.
const STRAYS: u32 = 200;

/// A HID pad as the merge and the log see it.
#[derive(Clone, Debug)]
pub struct Pad {
    pub id: u32,
    pub vendor: u16,
    pub product: u16,
    /// The connection and the details for the log.
    pub line: String,
    /// The newest report's reading; None before the first.
    pub reading: Option<Reading>,
}

#[derive(Debug)]
struct Slot {
    pad: Pad,
    path: CString,
    connected: bool,
    /// Pressed since the last [`Reader::pads`].
    tapped: Buttons,
}

#[derive(Debug, Default)]
struct Shared {
    slots: Mutex<Vec<Slot>>,
    notes: Mutex<Vec<String>>,
    stop: AtomicBool,
}

impl Shared {
    fn note(&self, line: String) {
        self.notes.lock().unwrap_or_else(PoisonError::into_inner).push(line);
    }
}

/// The reader: its threads stop when it is dropped.
#[derive(Debug)]
pub struct Reader {
    shared: Arc<Shared>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Reader {
    /// The reader's threads started; None (and why) where HID cannot be read.
    pub fn start() -> Result<Reader, ControlError> {
        let shared = Arc::new(Shared::default());
        let api = HidApi::new().map_err(ControlError::Hid)?;
        let s = shared.clone();
        std::thread::Builder::new()
            .name("pads-hid".into())
            .spawn(move || look(api, &s))
            .map_err(|error| ControlError::Thread { reader: "HID", error })?;
        Ok(Reader { shared })
    }

    /// Each pad connected, its buttons pressed since the last call ORed
    /// into its reading's `tapped`; the gone ones dropped.
    pub fn pads(&self) -> Vec<Pad> {
        let mut slots = self.shared.slots.lock().unwrap_or_else(PoisonError::into_inner);
        slots.retain(|s| s.connected);
        slots
            .iter_mut()
            .map(|s| {
                let mut pad = s.pad.clone();
                if let Some(r) = &mut pad.reading {
                    r.tapped = std::mem::take(&mut s.tapped) | r.buttons;
                }
                pad
            })
            .collect()
    }

    /// Each pad connected as it is now, its presses left for [`Reader::pads`]
    /// (the `pads` listing must not take a press from the game).
    pub fn listed(&self) -> Vec<Pad> {
        let slots = self.shared.slots.lock().unwrap_or_else(PoisonError::into_inner);
        slots.iter().filter(|s| s.connected).map(|s| s.pad.clone()).collect()
    }

    /// What the threads have to say since the last call.
    pub fn notes(&self) -> Vec<String> {
        std::mem::take(&mut *self.shared.notes.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// The ids the HID pads are given, in the order found.
static NEXT_ID: AtomicU32 = AtomicU32::new(0);

/// Lists the devices every [`LOOK`] and opens the new Sony pads.
fn look(mut api: HidApi, shared: &Arc<Shared>) {
    let mut failed: Vec<(CString, Instant)> = Vec::new();
    while !shared.stop.load(Ordering::Relaxed) {
        if let Err(e) = api.refresh_devices() {
            shared.note(format!("HID: listing the devices failed: {e}"));
        }
        failed.retain(|(_, at)| at.elapsed() < RETRY);
        let open: Vec<CString> = shared
            .slots
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .iter()
            .filter(|s| s.connected)
            .map(|s| s.path.clone())
            .collect();
        for info in api.device_list().filter(|d| is_a_pad(d)) {
            let path = info.path().to_owned();
            if open.contains(&path) || failed.iter().any(|(p, _)| *p == path) {
                continue;
            }
            match open_pad(&api, info) {
                Ok((dev, decoder, line)) => {
                    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
                    shared.note(format!("pad hid {id} connected: {line}"));
                    let pad = Pad { id, vendor: info.vendor_id(), product: info.product_id(), line, reading: None };
                    shared.slots.lock().unwrap_or_else(PoisonError::into_inner).push(Slot {
                        pad,
                        path,
                        connected: true,
                        tapped: Buttons::NONE,
                    });
                    let s = shared.clone();
                    let spawned = std::thread::Builder::new()
                        .name(format!("pad-hid-{id}"))
                        .spawn(move || read(&dev, decoder, id, &s));
                    if let Err(e) = spawned {
                        shared.note(format!("pad hid {id}: no thread to read it: {e}"));
                    }
                }
                Err(why) => {
                    shared.note(format!(
                        "HID {:04x}:{:04x} {}: not read: {why}",
                        info.vendor_id(),
                        info.product_id(),
                        info.path().to_string_lossy()
                    ));
                    failed.push((path, Instant::now()));
                }
            }
        }
        let until = Instant::now() + LOOK;
        while Instant::now() < until && !shared.stop.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// A Sony pad we know, and (where hidapi can tell) its joystick or game
/// pad collection rather than another of the device's.
fn is_a_pad(d: &DeviceInfo) -> bool {
    sony::model(d.vendor_id(), d.product_id()).is_some()
        && (d.usage_page() == 0 || (d.usage_page() == 0x01 && matches!(d.usage(), 0x04 | 0x05)))
}

fn bus(b: BusType) -> &'static str {
    match b {
        BusType::Usb => "USB",
        BusType::Bluetooth => "Bluetooth",
        BusType::I2c => "I2C",
        BusType::Spi => "SPI",
        BusType::Unknown => "an unknown bus",
    }
}

/// The device opened, its descriptor read and laid out; the log's line.
fn open_pad(api: &HidApi, info: &DeviceInfo) -> Result<(HidDevice, Decoder, String), ControlError> {
    let model = sony::model(info.vendor_id(), info.product_id()).ok_or(ControlError::Pad("not a pad we know"))?;
    let mapping = Mapping::parse(model.line).ok_or(ControlError::Pad("its mapping line does not read"))?;
    let dev = info.open_device(api).map_err(ControlError::Open)?;
    let mut buf = vec![0u8; 4096];
    let n = dev.get_report_descriptor(&mut buf).map_err(ControlError::NoDescriptor)?;
    let desc = Descriptor::parse(&buf[..n]).map_err(ControlError::Descriptor)?;
    let layout =
        Layout::of(&desc).ok_or(ControlError::Pad("its descriptor has no joystick or game pad report with X and Y"))?;
    let line = format!(
        "{:?} by {:?}, {:04x}:{:04x} over {}, path {}, descriptor {n} bytes, report {} of {} bytes: {} axes ({}), {} hat, {} buttons; mapping {:?} (gamecontrollerdb)",
        info.product_string().unwrap_or("?"),
        info.manufacturer_string().unwrap_or("?"),
        info.vendor_id(),
        info.product_id(),
        bus(info.bus_type()),
        info.path().to_string_lossy(),
        layout.id,
        layout.len + usize::from(layout.numbered),
        layout.axes.len(),
        layout.axes.iter().map(|a| axis_name(a.usage)).collect::<Vec<_>>().join(" "),
        layout.hats.len(),
        layout.button_count,
        mapping.name,
    );
    Ok((dev, Decoder::new(layout, mapping), line))
}

/// A Generic Desktop axis's name (HID Usage Tables).
fn axis_name(usage: u16) -> &'static str {
    ["X", "Y", "Z", "Rx", "Ry", "Rz", "Slider", "Dial", "Wheel"]
        .get(usize::from(usage.wrapping_sub(0x30)))
        .copied()
        .unwrap_or("?")
}

/// One pad's reports, until it is gone or the reader stops.
fn read(dev: &HidDevice, mut decoder: Decoder, id: u32, shared: &Arc<Shared>) {
    let mut buf = [0u8; 512];
    let mut first = true;
    let mut strays = 0u32;
    let mut said_strays = false;
    let gone = loop {
        if shared.stop.load(Ordering::Relaxed) {
            break None;
        }
        let n = match dev.read_timeout(&mut buf, WAIT_MS) {
            Ok(0) => continue,
            Ok(n) => n,
            Err(e) => break Some(e.to_string()),
        };
        let Some(reading) = decoder.read(&buf[..n]) else {
            strays += 1;
            if strays >= STRAYS && !said_strays {
                said_strays = true;
                shared.note(format!(
                    "pad hid {id}: its reports are not the one its descriptor names for a pad (first byte {:#04x}, {n} bytes); \
                     another program may have switched it into another mode",
                    buf[0]
                ));
            }
            continue;
        };
        strays = 0;
        if first {
            first = false;
            let rest: Vec<String> = reading.axes.iter().flatten().map(|v| format!("{v:+.3}")).collect();
            shared.note(format!(
                "pad hid {id}: first report: sticks at rest {}, triggers {:.3} {:.3}, buttons {:04x}",
                rest.join(" "),
                reading.triggers[0],
                reading.triggers[1],
                reading.buttons.bits()
            ));
        }
        let mut slots = shared.slots.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(s) = slots.iter_mut().find(|s| s.pad.id == id) {
            s.tapped |= reading.buttons;
            s.pad.reading = Some(reading);
        }
    };
    if let Some(why) = gone {
        shared.note(format!("pad hid {id} disconnected: {why}"));
    }
    let mut slots = shared.slots.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(s) = slots.iter_mut().find(|s| s.pad.id == id) {
        s.connected = false;
    }
}
