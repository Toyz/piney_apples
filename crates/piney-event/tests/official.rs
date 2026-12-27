//! The adapter against the discs: every script decodes to the IR and
//! encodes back to identical shorts, and the IR prints to text and parses
//! back to the same IR, and the scripts generated into piney-data are the
//! executable's. Needs the extracted disc images under `work/` (or
//! `PINEY_ISO` for Infection's); a volume whose image is missing is
//! skipped. Nothing read from the disc is written anywhere.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;

use piney_data::area::{AreaTables, EventAreaInfo};
use piney_data::iso::Iso;
use piney_data::store::Table;
use piney_data::volume::{Game, Volume};
use piney_data::words::{Place, Room, Words};
use piney_event::ir::{Event, GameText, Message, Op};
use piney_event::official::{self, Dialect};
use piney_event::text;
use piney_rules::bundled::unlisted_areas::AREAS;

fn image(volume: &str) -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work");
    let p = match (volume, std::env::var_os("PINEY_ISO")) {
        ("infection", Some(p)) => PathBuf::from(p),
        _ => root.join(volume).join(format!("{volume}.iso")),
    };
    p.exists().then_some(p)
}

const VOLUMES: [(&str, Dialect, usize); 8] = [
    ("infection-jp", Dialect::InfectionJp, 176),
    ("mutation-jp", Dialect::MutationJp, 187),
    ("infection", Dialect::Infection, 192),
    ("mutation", Dialect::Mutation, 196),
    ("outbreak-jp", Dialect::OutbreakJp, 196),
    ("quarantine-jp", Dialect::Quarantine, 206),
    ("outbreak", Dialect::Outbreak, 199),
    ("quarantine", Dialect::Quarantine, 206),
];

#[test]
fn every_script_round_trips() {
    for (vol, dialect, scripts) in VOLUMES {
        let Some(path) = image(vol) else {
            eprintln!("{vol}: no image, skipped");
            continue;
        };
        let mut iso = Iso::open(&path).unwrap();
        let exe = official::boot_executable(&mut iso).unwrap();
        let layout = official::locate(&exe).unwrap();
        assert_eq!(layout.dialect, dialect, "{vol}");
        let raws = official::raw_scripts(&exe, &layout);
        assert_eq!(raws.len(), scripts, "{vol}");
        let mut blocks = 0;
        for raw in &raws {
            let (script, used) =
                official::decode(dialect, &raw.shorts).unwrap_or_else(|e| panic!("{vol} event {}: {e}", raw.event));
            // The -1 is the array's last short: nothing left over.
            assert_eq!(used, raw.shorts.len(), "{vol} event {}", raw.event);
            let back = official::encode(dialect, &script).unwrap();
            assert_eq!(back, raw.shorts, "{vol} event {}", raw.event);
            let printed = text::print_script(&script);
            let parsed = text::parse_script(&printed).unwrap_or_else(|e| panic!("{vol} event {}: {e}", raw.event));
            assert_eq!(parsed, script, "{vol} event {}", raw.event);
            blocks += script.blocks.len();
        }
        eprintln!("{vol}: {} scripts, {blocks} blocks round-trip", raws.len());
    }
}

#[test]
fn events_with_messages_round_trip_as_text() {
    let Some(path) = image("infection") else { return };
    let mut iso = Iso::open(&path).unwrap();
    let off = official::load_iso(&mut iso).unwrap();
    assert_eq!(off.events.len(), 192);
    let mut records = 0;
    for e in &off.events {
        let printed = text::print_event(e);
        let parsed = text::parse_event(&printed).unwrap_or_else(|err| panic!("event {}: {err}", e.number));
        assert_eq!(&parsed, e, "event {}", e.number);
        records += e.messages.len() + e.parody.len();
    }
    assert!(records > 0);
    eprintln!("infection: {} events, {records} message records round-trip as text", off.events.len());
}

/// The text form the build writes into a disc's port data
/// (`official::events_text`) reads back as the executable's scripts and
/// messages, event for event, on every volume.
#[test]
fn the_builds_scripts_are_the_executables() {
    for v in Volume::PLAYED {
        let vol = v.dir();
        let Some(path) = image(vol) else { continue };
        let mut iso = Iso::open(&path).unwrap();
        let off = official::load_iso(&mut iso).unwrap();
        let text = official::events_text(v, &off.events);
        let read = piney_event::text::parse_events(&text).unwrap();
        assert_eq!(read.len(), off.events.len(), "{vol}");
        for (r, e) in read.iter().zip(&off.events) {
            assert_eq!(r, e, "{vol} event {}", e.number);
        }
        if !v.played() {
            continue;
        }
        assert_eq!(*official::events(&mut iso).unwrap(), *off.events, "{vol}");
        assert_eq!(*official::events_of(v).unwrap(), *off.events, "{vol}");
    }
}

/// Every message said again as it is stays as it was, on every volume; one
/// said otherwise has no more lines than its window.
#[test]
fn the_messages_can_be_said_in_other_words() {
    struct Same;
    impl Words for Same {
        fn say(&self, _: &Place, _: Room, text: &str) -> Option<String> {
            Some(text.into())
        }
    }
    struct Long;
    impl Words for Long {
        fn say(&self, place: &Place, room: Room, _: &str) -> Option<String> {
            Some(if room == Room::Line { "Who".into() } else { format!("{place}\n\u{25b3}\nthree\nfour") })
        }
    }
    for v in Volume::PLAYED {
        let Some(path) = image(v.dir()) else { continue };
        let events = official::load_iso(&mut Iso::open(&path).unwrap()).unwrap().events;
        let mut said = events.clone();
        official::said(&mut said, &Same);
        // Two lines of Quarantine's have a line break in them.
        let texts = |events: &[Event]| -> Vec<(i32, Option<GameText>, Vec<u8>)> {
            let all = events.iter().flat_map(|e| e.messages.iter().chain(&e.parody));
            let lines = |m: &Message| m.lines.iter().map(GameText::as_bytes).collect::<Vec<_>>().join(&b'\n');
            all.map(|m| (m.mode, m.name.clone(), lines(m).trim_ascii_end().to_vec())).collect()
        };
        assert_eq!(texts(&said), texts(&events), "{v}");
        official::said(&mut said, &Long);
        let says = |t: &GameText| !t.as_bytes().trim_ascii().is_empty();
        for (was, e) in events.iter().zip(&said) {
            for (n, (was, m)) in was.messages.iter().zip(&e.messages).enumerate() {
                let lines: Vec<&[u8]> = m.lines.iter().map(|l| l.as_bytes()).collect();
                if was.lines.iter().any(says) {
                    let place = format!("event.{}.messages.{n}.lines", e.number);
                    assert_eq!(lines, [place.as_bytes(), &[0x81, 0xa2], b"three"], "{v}");
                }
                assert_eq!(
                    m.name.as_ref().is_some_and(|n| n.as_bytes() == b"Who"),
                    was.name.as_ref().is_some_and(says),
                    "{v} {n}"
                );
            }
        }
    }
}

/// The port's rule Unlisted areas (piney-rules): its areas are the ones with
/// an address that no script of the disc puts on the Word List, on all eight.
/// Area 67 is none: it has 66's address, whose last door leads to it. (Japan's
/// Vol. 1 has no address yet for Omega's two.)
#[test]
fn the_unlisted_areas_are_those_no_script_lists() {
    // By server, the volume that opens it.
    let opens = [Game::Infection, Game::Infection, Game::Mutation, Game::Outbreak, Game::Quarantine];
    for (vol, dialect, _) in VOLUMES {
        let Some(path) = image(vol) else {
            eprintln!("{vol}: no image, skipped");
            continue;
        };
        let exe = official::boot_executable(&mut Iso::open(&path).unwrap()).unwrap();
        let raws = official::raw_scripts(&exe, &official::locate(&exe).unwrap());
        let scripts = raws.iter().map(|raw| official::decode(dialect, &raw.shorts).unwrap().0);
        let ops = scripts.flat_map(|s| s.blocks).flat_map(|b| b.ops);
        let listed: HashSet<i32> = ops
            .filter_map(|op| match op {
                Op::GateAdd { area } | Op::GateAddMsg { area } => Some(area.into()),
                _ => None,
            })
            .collect();
        let volume = Volume::PLAYED.into_iter().find(|v| v.dir() == vol).unwrap();
        let tables = AreaTables::of(volume);
        let last = opens.iter().rposition(|&g| g == volume.game()).unwrap();
        let first = |e: &EventAreaInfo| tables.events.iter().find(|f| (f.server, f.words) == (e.server, e.words));
        let addressed = tables.events.iter().filter(|e| e.has_words() && first(e).is_some_and(|f| f.code == e.code));
        let never: BTreeMap<i32, Game> = addressed
            .filter(|e| !listed.contains(&e.code))
            .map(|e| {
                let server = e.server as usize;
                // America's Infection has no such word as area 94's Howling.
                let words = tables.word_ids(e).iter().all(Option::is_some);
                assert!(words || server > last, "{vol}: area {}'s words", e.code);
                (e.code, opens[server])
            })
            .collect();
        let mut rule: BTreeMap<i32, Game> =
            AREAS.iter().flat_map(|&(g, all)| all.iter().map(move |&n| (n, g))).collect();
        if dialect == Dialect::InfectionJp {
            rule.retain(|_, g| *g != Game::Quarantine);
        }
        assert_eq!(never, rule, "{vol}");
    }
}
