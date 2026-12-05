//! Descriptors written by hand from USB HID 1.11's item encoding and the
//! HID Usage Tables, and reports packed to match.

use super::super::descriptor::{Content, Descriptor, Malformed, Usage, bits};
use super::super::testpad::*;
use super::*;

#[test]
fn the_items_of_a_pad() {
    let d = Descriptor::parse(&pad_descriptor()).expect("parses");
    assert!(d.numbered);
    assert_eq!(d.inputs.len(), 1);
    let r = &d.inputs[0];
    assert_eq!((r.id, r.bits), (1, (4 + 3 + 2 + 4) * 8));
    // Four axes, the hat, fourteen buttons, two triggers, four vendor bytes.
    assert_eq!(r.fields.len(), 4 + 1 + 14 + 2 + 4);
    let hat = &r.fields[4];
    assert_eq!((hat.bit, hat.size, hat.logical_min, hat.logical_max), (32, 4, 0, 7));
    assert_eq!(hat.content, Content::Value(Usage { page: 1, id: 0x39 }));
    let b14 = &r.fields[18];
    assert_eq!((b14.bit, b14.size), (36 + 13, 1));
    assert_eq!(b14.content, Content::Value(Usage { page: 9, id: 14 }));
    // The padding moved the triggers on to byte 7.
    assert_eq!(r.fields[19].bit, 56);
    assert_eq!(r.fields[19].application, Some(Usage { page: 1, id: 5 }));
}

#[test]
fn the_layout_of_a_pad() {
    let l = Layout::of(&Descriptor::parse(&pad_descriptor()).unwrap()).expect("a pad");
    assert_eq!(l.id, 1);
    assert_eq!(l.len, 13);
    // Usage order, not report order: Rz comes after Rx and Ry.
    let usages: Vec<u16> = l.axes.iter().map(|a| a.usage).collect();
    assert_eq!(usages, [0x30, 0x31, 0x32, 0x33, 0x34, 0x35]);
    assert_eq!((l.hats.len(), l.button_count), (1, 14));
}

#[test]
fn a_report_decoded() {
    let l = Layout::of(&Descriptor::parse(&pad_descriptor()).unwrap()).unwrap();
    let s = l.decode(&pad_report([0, 255, 128, 64], 8, 0b10_0000_0000_0010, [0, 200])).expect("decodes");
    // X, Y, Z, Rx, Ry, Rz.
    assert_eq!(s.axes, [0, 255, 128, 0, 200, 64]);
    assert_eq!(s.hats, [0], "8 is outside 0..=7: centred");
    let on: Vec<usize> = s.buttons.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i).collect();
    assert_eq!(on, [1, 13]);
    // Another report, or one cut short, is not this one's.
    let mut other = pad_report([0; 4], 0, 0, [0; 2]);
    other[0] = 0x31;
    assert_eq!(l.decode(&other), None);
    assert_eq!(l.decode(&pad_report([0; 4], 0, 0, [0; 2])[..10]), None);
}

#[test]
fn the_hat_goes_round_clockwise_from_north() {
    let l = Layout::of(&Descriptor::parse(&pad_descriptor()).unwrap()).unwrap();
    let dirs: Vec<u8> = (0..=8).map(|h| l.decode(&pad_report([128; 4], h, 0, [0; 2])).unwrap().hats[0]).collect();
    // N, NE, E, SE, S, SW, W, NW, null.
    assert_eq!(dirs, [1, 3, 2, 6, 4, 12, 8, 9, 0]);
}

#[test]
fn a_four_way_hat() {
    let f = Field {
        bit: 0,
        size: 2,
        logical_min: 0,
        logical_max: 3,
        content: Content::Value(Usage { page: 1, id: 0x39 }),
        application: None,
    };
    assert_eq!([0, 1, 2, 3].map(|v| hat(&f, v)), [1, 2, 4, 8]);
}

#[test]
fn bits_little_endian_across_bytes() {
    let d = [0b1010_1100, 0b0000_0111, 0xff];
    assert_eq!(bits(&d, 0, 4), Some(0b1100));
    assert_eq!(bits(&d, 4, 4), Some(0b1010));
    assert_eq!(bits(&d, 6, 5), Some(0b11110), "two bits of byte 0, three of byte 1");
    assert_eq!(bits(&d, 0, 24), Some(0xff07ac));
    assert_eq!(bits(&d, 20, 8), None, "past the end");
}

/// An unnumbered joystick: signed 16-bit axes (-32767..=32767), a Push and
/// Pop round a vendor item, an extended usage (page in the item), and its
/// buttons as an array of two slots.
#[test]
fn signed_axes_extended_usages_push_pop_and_arrays() {
    let desc = [
        global(PAGE, &[0x01]),
        local(USAGE, &[0x04]),
        main_item(COLLECTION, &[0x01]),
        global(LMIN, &[0x01, 0x80]),
        global(LMAX, &[0xff, 0x7f]),
        global(SIZE, &[16]),
        global(COUNT, &[1]),
        local(USAGE, &[0x30]),
        main_item(INPUT, &[VAR]),
        global(PUSH, &[]),
        global(PAGE, &[0x00, 0xff]),
        global(SIZE, &[8]),
        local(USAGE, &[1]),
        main_item(INPUT, &[VAR]),
        global(POP, &[]),
        // Y named with its page in the item, the page in force a vendor's.
        global(PAGE, &[0x00, 0xff]),
        local(USAGE, &[0x31, 0x00, 0x01, 0x00]),
        main_item(INPUT, &[VAR]),
        global(PAGE, &[0x09]),
        local(UMIN, &[1]),
        local(UMAX, &[8]),
        global(LMIN, &[1]),
        global(LMAX, &[8]),
        global(SIZE, &[4]),
        global(COUNT, &[2]),
        main_item(INPUT, &[ARRAY]),
        main_item(END, &[]),
    ]
    .concat();
    let d = Descriptor::parse(&desc).expect("parses");
    assert!(!d.numbered);
    let l = Layout::of(&d).expect("a joystick");
    assert_eq!(l.axes.iter().map(|a| a.usage).collect::<Vec<_>>(), [0x30, 0x31]);
    // The Pop brought back 16-bit fields and the signed range.
    assert_eq!((l.axes[1].field.bit, l.axes[1].field.size, l.axes[1].field.logical_min), (24, 16, -32767));
    let x = (-32767i16).to_le_bytes();
    let y = 1000i16.to_le_bytes();
    // Buttons 3 and 8 down (array slots hold 3 and 8); then none (0).
    let report = [x[0], x[1], 0x55, y[0], y[1], 0x83];
    let s = l.decode(&report).unwrap();
    assert_eq!(s.axes, [-32767, 1000]);
    assert_eq!(s.buttons.iter().enumerate().filter(|(_, b)| **b).map(|(i, _)| i).collect::<Vec<_>>(), [2, 7]);
    let s = l.decode(&[0, 0, 0, 0, 0, 0]).unwrap();
    assert!(s.buttons.iter().all(|b| !b));
}

/// Logical Maximum 255 written in one byte (0xff, which is -1 signed) on
/// a range starting at 0: read as 255.
#[test]
fn a_short_unsigned_maximum() {
    let desc = [
        global(PAGE, &[0x01]),
        local(USAGE, &[0x05]),
        main_item(COLLECTION, &[0x01]),
        global(LMIN, &[0]),
        global(LMAX, &[0xff]),
        global(SIZE, &[8]),
        global(COUNT, &[2]),
        local(USAGE, &[0x30]),
        local(USAGE, &[0x31]),
        main_item(INPUT, &[VAR]),
        main_item(END, &[]),
    ]
    .concat();
    let l = Layout::of(&Descriptor::parse(&desc).unwrap()).unwrap();
    assert_eq!(l.axes[0].field.logical_max, 255);
    assert_eq!(l.decode(&[200, 7]).unwrap().axes, [200, 7]);
}

#[test]
fn malformed_descriptors() {
    let cut = [global(PAGE, &[0x01]), vec![0x26, 0xff]].concat();
    assert_eq!(Descriptor::parse(&cut), Err(Malformed { at: 2, why: "item cut short" }));
    let open = [global(PAGE, &[0x01]), main_item(COLLECTION, &[0x01])].concat();
    assert!(Descriptor::parse(&open).is_err());
    assert!(Descriptor::parse(&main_item(END, &[])).is_err());
    assert!(Descriptor::parse(&global(POP, &[])).is_err());
    assert!(Descriptor::parse(&global(ID, &[0])).is_err());
    // A long item is stepped over.
    let long = [vec![0xfe, 2, 0x10, 0xaa, 0xbb], pad_descriptor()].concat();
    assert_eq!(Descriptor::parse(&long).unwrap(), Descriptor::parse(&pad_descriptor()).unwrap());
}

/// A mouse or a keyboard is no pad: no layout.
#[test]
fn not_a_pad() {
    let mouse = [
        global(PAGE, &[0x01]),
        local(USAGE, &[0x02]),
        main_item(COLLECTION, &[0x01]),
        local(USAGE, &[0x30]),
        local(USAGE, &[0x31]),
        global(LMIN, &[0x81]),
        global(LMAX, &[0x7f]),
        global(SIZE, &[8]),
        global(COUNT, &[2]),
        main_item(INPUT, &[0x06]),
        main_item(END, &[]),
    ]
    .concat();
    assert_eq!(Layout::of(&Descriptor::parse(&mouse).unwrap()), None);
}

/// Every HID device's descriptor on this machine parses (read-only from
/// sysfs; Linux): `cargo test -p piney-controls -- --ignored --nocapture`.
#[test]
#[ignore]
fn every_descriptor_here_parses() {
    let Ok(dir) = std::fs::read_dir("/sys/bus/hid/devices") else { return };
    for e in dir.flatten() {
        let Ok(bytes) = std::fs::read(e.path().join("report_descriptor")) else { continue };
        if bytes.is_empty() {
            eprintln!("{}: no descriptor (no driver bound)", e.file_name().to_string_lossy());
            continue;
        }
        let d = Descriptor::parse(&bytes).unwrap_or_else(|m| panic!("{}: {m}", e.path().display()));
        let pad = Layout::of(&d).map(|l| {
            format!("pad: report {} {} axes {} hats {} buttons", l.id, l.axes.len(), l.hats.len(), l.button_count)
        });
        eprintln!(
            "{}: {} input reports; {}",
            e.file_name().to_string_lossy(),
            d.inputs.len(),
            pad.unwrap_or_else(|| "not a pad".into())
        );
    }
}
