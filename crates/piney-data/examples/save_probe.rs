//! Answers `tools/test_save_init_rs.py`: `ccSaveData::Init` and the boot's
//! save as `piney_data::save` ports them, Init's text read from the disc named
//! on the command line. One request a line, one line back: `init FLAG MAIN BGM
//! SE OUTPUT HEX` (the save after `init(FLAG)` in hex, 0x8530 bytes and a later
//! volume's extension), `boot` (`SaveData::boot`) and `repair HEX` (1 or 0 for
//! changed, then the save after `repair_port_save`).

use std::io::{BufRead, Write};

use piney_data::iso::Iso;
use piney_data::save::{InitText, SaveData, SoundLevels};
use piney_probe::{Command, HexBytes};

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The test's requests, numbers in decimal, saves in hex.
#[derive(Command)]
enum Req {
    Init { flag: i32, levels: [i32; 4], save: HexBytes },
    Boot,
    Repair(HexBytes),
}

fn main() {
    let iso = std::env::args().nth(1).expect("usage: save_probe ISO");
    let text = InitText::from_disc(&mut Iso::open(&iso).expect("the disc")).expect("Init's text");
    let mut out = std::io::stdout().lock();
    for line in std::io::stdin().lock().lines() {
        let answer = match Req::parse(&line.unwrap()).expect("a request") {
            Req::Init { flag, levels: [main, bgm, se, output], save } => {
                let mut s = SaveData::from_bytes(&save.0).unwrap();
                s.init(flag, &SoundLevels { main, bgm, se, output }, &text);
                hex(s.slot_bytes(text.volume))
            }
            Req::Boot => hex(SaveData::boot(&text).slot_bytes(text.volume)),
            Req::Repair(save) => {
                let mut s = SaveData::from_bytes(&save.0).unwrap();
                let changed = s.repair_port_save();
                format!("{} {}", u8::from(changed), hex(s.bytes()))
            }
        };
        writeln!(out, "{answer}").unwrap();
    }
}
