//! A hand-made pad for the tests: items encoded per USB HID 1.11 section
//! 6.2.2, usages from the HID Usage Tables.

/// A short item: its tag, its type (0 main, 1 global, 2 local) and data.
pub fn item(tag: u8, kind: u8, data: &[u8]) -> Vec<u8> {
    let size = match data.len() {
        0 => 0,
        1 => 1,
        2 => 2,
        4 => 3,
        n => panic!("no item has {n} bytes"),
    };
    let mut v = vec![(tag << 4) | (kind << 2) | size];
    v.extend_from_slice(data);
    v
}

pub fn main_item(tag: u8, data: &[u8]) -> Vec<u8> {
    item(tag, 0, data)
}
pub fn global(tag: u8, data: &[u8]) -> Vec<u8> {
    item(tag, 1, data)
}
pub fn local(tag: u8, data: &[u8]) -> Vec<u8> {
    item(tag, 2, data)
}

pub const INPUT: u8 = 0x8;
pub const COLLECTION: u8 = 0xa;
pub const END: u8 = 0xc;
pub const PAGE: u8 = 0x0;
pub const LMIN: u8 = 0x1;
pub const LMAX: u8 = 0x2;
pub const PMIN: u8 = 0x3;
pub const PMAX: u8 = 0x4;
pub const UNIT: u8 = 0x6;
pub const SIZE: u8 = 0x7;
pub const ID: u8 = 0x8;
pub const COUNT: u8 = 0x9;
pub const PUSH: u8 = 0xa;
pub const POP: u8 = 0xb;
pub const USAGE: u8 = 0x0;
pub const UMIN: u8 = 0x1;
pub const UMAX: u8 = 0x2;
/// Input's flags: Data,Var,Abs; the same with Null state; Constant.
pub const VAR: u8 = 0x02;
pub const VAR_NULL: u8 = 0x42;
pub const CONST: u8 = 0x01;
pub const ARRAY: u8 = 0x00;

/// A game pad's report 1, as a pad might lay it out: four stick axes (X,
/// Y, Z, Rz) of a byte each, an eight-way hat in four bits, fourteen
/// buttons and six bits of padding, then the triggers (Rx, Ry) and four
/// vendor bytes the reader leaves alone.
pub fn pad_descriptor() -> Vec<u8> {
    [
        global(PAGE, &[0x01]),
        local(USAGE, &[0x05]),
        main_item(COLLECTION, &[0x01]),
        global(ID, &[0x01]),
        local(USAGE, &[0x30]),
        local(USAGE, &[0x31]),
        local(USAGE, &[0x32]),
        local(USAGE, &[0x35]),
        global(LMIN, &[0x00]),
        global(LMAX, &[0xff, 0x00]),
        global(SIZE, &[8]),
        global(COUNT, &[4]),
        main_item(INPUT, &[VAR]),
        local(USAGE, &[0x39]),
        global(LMAX, &[7]),
        global(PMIN, &[0]),
        global(PMAX, &[0x3b, 0x01]),
        global(UNIT, &[0x14]),
        global(SIZE, &[4]),
        global(COUNT, &[1]),
        main_item(INPUT, &[VAR_NULL]),
        global(UNIT, &[0]),
        global(PAGE, &[0x09]),
        local(UMIN, &[1]),
        local(UMAX, &[14]),
        global(LMAX, &[1]),
        global(SIZE, &[1]),
        global(COUNT, &[14]),
        main_item(INPUT, &[VAR]),
        global(SIZE, &[6]),
        global(COUNT, &[1]),
        main_item(INPUT, &[CONST]),
        global(PAGE, &[0x01]),
        local(USAGE, &[0x33]),
        local(USAGE, &[0x34]),
        global(LMAX, &[0xff, 0x00]),
        global(SIZE, &[8]),
        global(COUNT, &[2]),
        main_item(INPUT, &[VAR]),
        global(PAGE, &[0x00, 0xff]),
        local(USAGE, &[0x20]),
        global(COUNT, &[4]),
        main_item(INPUT, &[VAR]),
        main_item(END, &[]),
    ]
    .concat()
}

/// Report 1 for that pad: sticks, hat, buttons (bit 0 is button 1), the
/// triggers.
pub fn pad_report(sticks: [u8; 4], hat: u8, buttons: u16, triggers: [u8; 2]) -> Vec<u8> {
    let packed = u32::from(hat & 0xf) | (u32::from(buttons & 0x3fff) << 4);
    let mut r = vec![1];
    r.extend_from_slice(&sticks);
    r.extend_from_slice(&packed.to_le_bytes()[..3]);
    r.extend_from_slice(&triggers);
    r.extend_from_slice(&[0xaa; 4]);
    r
}
