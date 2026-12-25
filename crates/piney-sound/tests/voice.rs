//! The voice lines against the game: `voice_ee_fixture.txt` (`python3
//! tools/sound_ee.py voice-fixture ELF`: what `ccEvVoiceRequest`,
//! `ccEvVoiceStop` and `evVoicePlay` send to SEWORDS.IRX for every row of the
//! volume 1 tables, the field groups and the slot cases), `voice_fixture.txt`
//! (`python3 tools/iopemu.py voice-fixture ELF ISO`: SEWORDS.IRX itself
//! streaming lines, the samples heard; skipped without the image, PINEY_ISO).
//! `voice_hold_fixture.txt` (`python3 tools/sound_ee.py hold-fixture ELF...`,
//! the executables): the voice stops under the Flag Race's hold. The first
//! two of Japan's Vol. 1 are `voice_ee_fixture_inf_jp.txt` and
//! `voice_fixture_inf_jp.txt`.

use std::path::PathBuf;

use piney_data::iso::Iso;
use piney_data::sound::{self, voice};
use piney_data::volume::Volume;
use piney_sound::driver::{Command, Driver};
use piney_sound::seword::{self, Word};

/// The IOP's name for a file as a path on the disc, as piney-gen writes
/// the tables: `cdrom0:\VOICE_E\EVVOL1_E.BIN` is `VOICE_E/EVVOL1_E.BIN`.
fn disc_path(name: &str) -> String {
    let p = name.split_once(':').map_or(name, |(_, p)| p);
    p.trim_start_matches('\\').replace('\\', "/")
}

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    p.exists().then_some(p)
}

/// Japan's Vol. 1's image, where it is.
fn japan_iso() -> Option<PathBuf> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection-jp/infection-jp.iso");
    p.exists().then_some(p)
}

fn fnv(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

fn words(cmds: &[Command]) -> Vec<String> {
    cmds.iter()
        .map(|c| match c {
            Command::Voice(v) => format!("seword 80e0 {} {} 0 {:x} {}", v.ofs, v.size, v.vol, v.file),
            Command::VoiceStop => "seword 120".to_string(),
            other => format!("{other:?}"),
        })
        .collect()
}

/// `ccEvVoiceStop`, `ccPgBgmInit` and `ccAllSoundOff` with `ccSnd +0x13a`
/// set and clear, then `evVoicePlay`, on each disc: from Mutation on the
/// race's hold keeps channel 0 (its result music) from the stops; the town
/// path of `ccPgBgmInit` (the race's start) sets it. Infection's ignore it,
/// here and in Japan.
#[test]
fn the_race_holds_channel_0_as_the_game_does() {
    let mut held = Vec::new();
    for line in include_str!("voice_hold_fixture.txt").lines().filter(|l| !l.starts_with('#')) {
        let (head, want) = line.split_once(" |").unwrap();
        let want: Vec<&str> = want.trim().split("; ").filter(|s| !s.is_empty()).collect();
        let (vol, steps) = head.split_once(' ').unwrap();
        let volume = match vol {
            "inf" => Volume::Inf,
            "mut" => Volume::Mut,
            "out" => Volume::Out,
            "qua" => Volume::Qua,
            "inf-jp" => Volume::InfJp,
            "mut-jp" => Volume::MutJp,
            "out-jp" => Volume::OutJp,
            "qua-jp" => Volume::QuaJp,
            _ => panic!("{vol}"),
        };
        if !piney_data::store::has_tables(volume) {
            continue;
        }
        let mut d = Driver::new();
        d.volume = volume;
        let mut area = 0;
        let mut out = Vec::new();
        for step in steps.split('+') {
            let w: Vec<&str> = step.split_whitespace().collect();
            match w[..] {
                ["hold", h] => d.race_music = h == "1",
                ["area", a] => area = a.parse().unwrap(),
                ["stop"] => d.voice_stop(),
                ["off"] => d.all_sound_off(),
                // The race's start in a town, on the discs with one; the
                // Grunty Flute's in a field.
                ["pginit"] if area == 0 && volume.after_inf() => d.pg_bgm_init_town(),
                ["pginit"] => d.pg_bgm_init(),
                ["play"] => d.frame(piney_data::sound::tables_of(volume), &mut out),
                _ => panic!("step {step}"),
            }
        }
        // What reaches SEWORDS (the frame's other commands go to SNDBASE).
        out.retain(|c| matches!(c, Command::Voice(_) | Command::VoiceStop));
        assert_eq!(words(&out), want, "{head}");
        held.push(volume);
    }
    for volume in Volume::ALL.into_iter().filter(|&v| piney_data::store::has_tables(v)) {
        let n = held.iter().filter(|&&v| v == volume).count();
        assert_eq!(n, if volume.number() == 1 { 10 } else { 13 }, "{volume:?}");
    }
}

/// The scenarios of a `voice_ee_fixture`, counted by kind.
#[derive(Debug, Default, PartialEq)]
struct Asked {
    /// One row of an event's table, asked for alone.
    rows: usize,
    /// Events of the other volumes.
    elsewhere: usize,
    /// The slots, the stops and `ccPgBgmInit`.
    other: usize,
    /// `ccVoiceRequest`'s groups.
    field: usize,
    /// `ccWordsPlay` and `skillVoicePlay`.
    spoken: usize,
}

#[test]
fn the_driver_asks_what_the_game_asks() {
    if !piney_data::volume::Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
        eprintln!("skipped: no tables");
        return;
    }
    // The tables' 1,292 rows (1,152 lines, 140 of -1) with Parody Mode off
    // and on, 10 events without a table in each language and event 1 once
    // more; 19 events outside 0-99 in each language; 15 slot cases and 3 of
    // `ccPgBgmInit`'s; ccVoiceRequest's groups: the 20 tables' 554 rows in
    // both languages, with and without Parody Mode (2,216), 7 groups with no
    // case, and 3 frames mixing a group with an event or a stop; and
    // ccWordsPlay and skillVoicePlay: each character's 304 ids in English
    // and every seventh in Japanese (a row outside its character's table
    // sends what lies beside it), and 10 gate and queue cases.
    let want =
        Asked { rows: 2 * 1292 + 20 + 1, elsewhere: 38, other: 18, field: 2216 + 7 + 3, spoken: 18 * (304 + 44) + 10 };
    assert_eq!(asked(Volume::Inf, include_str!("voice_ee_fixture.txt"), iso_path()), want);
}

/// Japan's Vol. 1: one language, the tables' 646 rows and the 15 groups'
/// 447 with Parody Mode off and on, no groups -9 to -12 nor -40.
#[test]
fn the_driver_asks_what_japans_vol_1_asks() {
    if !piney_data::store::has_tables(Volume::InfJp) {
        eprintln!("skipped: no tables");
        return;
    }
    let want = Asked { rows: 2 * 646 + 10, elsewhere: 19, other: 16, field: 2 * 447 + 7 + 3, spoken: 18 * 304 + 10 };
    assert_eq!(asked(Volume::InfJp, include_str!("voice_ee_fixture_inf_jp.txt"), japan_iso()), want);
}

/// Japan's Vol. 2: Vol. 1's side events beside its own two tables, 602 rows
/// with Parody Mode off and on, 7 of its events without a table, 17 of other
/// volumes, and all 20 groups' 554 rows.
#[test]
fn the_driver_asks_what_japans_vol_2_asks() {
    if !piney_data::store::has_tables(Volume::MutJp) {
        eprintln!("skipped: no tables");
        return;
    }
    let want = Asked { rows: 2 * 602 + 7, elsewhere: 17, other: 16, field: 2 * 554 + 7 + 3, spoken: 18 * 304 + 10 };
    assert_eq!(asked(Volume::MutJp, include_str!("voice_ee_fixture_mut_jp.txt"), None), want);
}

/// Japan's Vol. 3: Vols. 1 and 2's side events beside its own two tables,
/// 866 rows; `ccPgBgmInit` stops the voice in a field alone.
#[test]
fn the_driver_asks_what_japans_vol_3_asks() {
    if !piney_data::store::has_tables(Volume::OutJp) {
        eprintln!("skipped: no tables");
        return;
    }
    let want = Asked { rows: 2 * 866 + 7, elsewhere: 17, other: 16, field: 2 * 554 + 7 + 3, spoken: 18 * 304 + 10 };
    assert_eq!(asked(Volume::OutJp, include_str!("voice_ee_fixture_out_jp.txt"), None), want);
}

/// Japan's Vol. 4: the three before's side events beside its own two tables,
/// 988 rows.
#[test]
fn the_driver_asks_what_japans_vol_4_asks() {
    if !piney_data::store::has_tables(Volume::QuaJp) {
        eprintln!("skipped: no tables");
        return;
    }
    let want = Asked { rows: 2 * 988 + 7, elsewhere: 17, other: 16, field: 2 * 554 + 7 + 3, spoken: 18 * 304 + 10 };
    assert_eq!(asked(Volume::QuaJp, include_str!("voice_ee_fixture_qua_jp.txt"), None), want);
}

/// Every scenario of `fixture` against a driver with the volume's tables.
fn asked(volume: Volume, fixture: &str, iso: Option<PathBuf>) -> Asked {
    let mut iso = iso.map(|p| Iso::open(p).unwrap());
    let mut asked = Asked::default();
    // The events whose lines the disc carries.
    let own = |e: &i32| match volume {
        Volume::MutJp => (50..200).contains(e),
        Volume::OutJp => (50..100).contains(e) || (150..300).contains(e),
        Volume::QuaJp => (50..100).contains(e) || (150..200).contains(e) || (250..400).contains(e),
        _ => (0..100).contains(e),
    };
    for line in fixture.lines().filter(|l| !l.starts_with('#')) {
        let (head, want) = line.split_once(" | ").unwrap_or((line.trim_end_matches(" |"), ""));
        // The fixture names files as the IOP opens them.
        let want: Vec<String> = want
            .split("; ")
            .filter(|s| !s.is_empty())
            .map(|w| match w.rsplit_once(' ') {
                Some((head, name)) if w.starts_with("seword 80e0") => format!("{head} {}", disc_path(name)),
                _ => w.to_string(),
            })
            .collect();
        let mut f = head.splitn(3, ' ');
        let (lang, parody, steps) = (f.next().unwrap(), f.next().unwrap(), f.next().unwrap());
        let mut d = Driver::new();
        d.volume = volume;
        d.set_voice(piney_data::tables::voice::of(volume));
        d.voice_english = lang == "1";
        d.parody = parody == "1";
        let mut out = Vec::new();
        let mut events = Vec::new();
        for step in steps.split('+') {
            let w: Vec<&str> = step.split_whitespace().collect();
            match w[0] {
                "voice" => {
                    let (e, m) = (w[1].parse().unwrap(), w[2].parse().unwrap());
                    events.push(e);
                    d.voice_request(e, m);
                }
                "stop" => d.voice_stop(),
                "pginit" => d.pg_bgm_init(),
                // Where the call is made, which the port's caller knows.
                "area" => {}
                "play" => d.frame(sound::tables_of(volume), &mut out),
                "lang" => d.voice_english = w[1] == "1",
                "parody" => d.parody = w[1] == "1",
                "words" => {
                    let n = |i: usize| w[i].parse::<i32>().unwrap();
                    let (c, ty, sid, ev, bit) = (n(1), n(2), n(3), n(4), n(5));
                    d.words_play(ev != 0, ty as u32, c as i16, sid, bit == 1);
                }
                "skill" => d.skill_voice_play(&mut out),
                s => panic!("step {s}"),
            }
        }
        let got = words(&out);
        if steps.contains("words") || steps == "skill" {
            assert_eq!(got, want, "{head}");
            asked.spoken += 1;
            continue;
        }
        if events.iter().any(|&e| e < -1) {
            // ccVoiceRequest's groups (gcmn.prg's tables).
            assert_eq!(got, want, "{head}");
            asked.field += 1;
            continue;
        }
        if events.len() == 1 && !own(&events[0]) {
            // Another volume's: a request for a file this disc does not have,
            // which SEWORDS cannot open. The port sends what the game sends,
            // or nothing where the game reads past a placeholder table (the
            // port stops at a table's end).
            assert!(got == want || got.is_empty(), "{head}: {got:?} / {want:?}");
            for w in &want {
                let name = w.rsplit(' ').next().unwrap();
                if let Some(iso) = &mut iso {
                    assert!(iso.find(name).is_err(), "{head}: {name} is on the disc");
                }
            }
            asked.elsewhere += 1;
            continue;
        }
        assert_eq!(got, want, "{head}");
        if events.len() == 1 && steps.split('+').count() == 2 {
            asked.rows += 1;
        } else {
            asked.other += 1;
        }
    }
    asked
}

/// A word whose row falls outside its character's table (Orca naming one
/// of BlackRose's arts, id 6: row -27, in Mia's table) is sent as the game
/// sends it (`voice_ee_fixture.txt`), and the queue empties, so Kite's word
/// after it (Repth, 150) plays. The port used to keep Orca's word queued.
#[test]
fn a_word_outside_its_table_does_not_stick() {
    if !piney_data::volume::Volume::AMERICAN.into_iter().all(piney_data::store::has_tables) {
        eprintln!("skipped: no tables");
        return;
    }
    let mut d = Driver::new();
    d.voice_english = true;
    let mut out = Vec::new();
    d.words_play(false, 6, 2, 6, true);
    d.skill_voice_play(&mut out);
    d.words_play(false, 7, 0, 150, false);
    d.skill_voice_play(&mut out);
    let got: Vec<(i32, i32)> = out
        .iter()
        .filter_map(|c| match c {
            Command::Voice(v) => Some((v.ofs, v.size)),
            _ => None,
        })
        .collect();
    assert_eq!(got, [(12_943_360, 137_634), (2_689_024, 51_838)]);
}

#[test]
fn the_stream_is_what_seword_plays() {
    let Some(path) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    assert_eq!(streamed(&path, include_str!("voice_fixture.txt"), "6fff 6fff 0 0"), 115);
}

/// Japan's Vol. 1 has an older SEWORDS.IRX, which sets each volume twice
/// and plays the same samples.
#[test]
fn the_stream_is_what_japans_seword_plays() {
    let Some(path) = japan_iso() else {
        eprintln!("skipped: no infection-jp disc image");
        return;
    };
    let n = streamed(&path, include_str!("voice_fixture_inf_jp.txt"), "6fff 6fff 6fff 6fff 0 0");
    assert_eq!(n, 65);
}

/// Every line of `fixture` streamed from the disc, each with the volume
/// writes `volumes`; the number of lines.
fn streamed(path: &std::path::Path, fixture: &str, volumes: &str) -> usize {
    let mut iso = Iso::open(path).unwrap();
    let mut n = 0;
    for line in fixture.lines().filter(|l| !l.starts_with('#')) {
        let (head, want) = line.split_once(" | ").unwrap();
        let f: Vec<&str> = head.split_whitespace().collect();
        let (file, ofs, size) = (f[1], f[2].parse::<u64>().unwrap(), f[3].parse::<i32>().unwrap());
        let key = voice::LineKey { path: file.to_string(), ofs, len: seword::read_len(size) };
        let read = |k: &voice::LineKey| voice::read_voice(&mut iso, &k.path, k.ofs, k.len).map(voice::Line);
        let data = piney_data::keyed::KeyedSync::made_by(key, read).unwrap();
        let mut w = Word::open(data, size).expect(head);
        let mut heard = Vec::new();
        while let Some((l, r)) = w.next_sample() {
            assert_eq!(l, r, "{head}");
            heard.extend(l.to_le_bytes());
        }
        let got = format!("{} {:016x} {volumes}", heard.len() / 2, fnv(&heard));
        assert_eq!(got, want, "{head}");
        n += 1;
    }
    n
}

#[test]
fn every_event_line_is_in_its_file() {
    let Some(path) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    assert_eq!(event_lines(&path, Volume::Inf), 1152);
}

/// Mutation's own event lines (its second hundred's main and side events,
/// Japanese and English), each inside its file on Mutation's disc.
#[test]
fn every_mutation_event_line_is_in_its_file() {
    let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/mutation/mutation.iso");
    if !path.exists() {
        eprintln!("skipped: no disc image");
        return;
    }
    let n = event_lines(&path, Volume::Mut);
    assert!(n > 1000, "{n} lines");
}

/// Every line of the disc's event voice tables checked against its file:
/// sector aligned, long enough, inside the file. The number of lines.
fn event_lines(path: &std::path::Path, volume: piney_data::volume::Volume) -> usize {
    let mut iso = Iso::open(path).unwrap();
    let voice = piney_data::tables::voice::of(volume);
    let mut n = 0;
    for b in voice.events.iter().flat_map(|s| [s.main, s.side, s.parody]).flatten() {
        let tables = [Some(b.jp), b.en];
        for (lang, table) in tables.iter().enumerate() {
            let Some(table) = table else { continue };
            let name = if lang == 0 {
                piney_data::tables::voice::shared().files[b.file as usize]
            } else {
                voice.files_e[b.file as usize]
            };
            // A hundred the disc does not voice has no file (Infection's
            // executable has Mutation's side events' rows, whose file is on
            // Mutation's disc).
            let Ok(entry) = iso.find(name) else { continue };
            let size = entry.size as i64;
            for rows in table.iter().flatten() {
                for r in rows.iter().filter(|r| r.ofs != -1) {
                    assert!(r.ofs as i64 % 2048 == 0 && r.siz > 0, "{name} {r:?}");
                    // SEWORDS reads the last packet to the sector's end.
                    assert!(r.ofs as i64 + (r.siz as i64 + 2047) / 2048 * 2048 <= size, "{name} {r:?}");
                    assert!(r.siz > 32_768, "{name} {r:?}: a line this short would replay its start");
                    n += 1;
                }
            }
        }
    }
    n
}

/// Every line of the field's voices (`ccVoiceRequest`'s groups and their
/// alternatives), the food's and the skill words', in both languages,
/// checked against its file: sector aligned, inside the file. The number
/// of lines.
fn field_lines(path: &std::path::Path, volume: piney_data::volume::Volume) -> usize {
    use piney_data::tables::voice::{VoiceData, shared};
    let mut iso = Iso::open(path).unwrap();
    let voice = piney_data::tables::voice::of(volume);
    let mut tables: Vec<(&str, &[VoiceData])> = Vec::new();
    for g in voice.field.iter().map(|g| (&g.table, g.alt)).chain([(&shared().food, None)]) {
        let (t, alt) = g;
        tables.push((shared().files[t.file as usize], t.jp));
        tables.push((voice.files_e[t.file as usize], t.en));
        if let Some(a) = alt {
            tables.push((voice.files_e[a.file as usize], a.rows));
        }
    }
    // A character's own skill table: from its row 0 to its (0, 0) row.
    let own = |w: &piney_data::tables::voice::SkillWords| {
        let rows = &voice.skill_memory[w.row0 as usize..];
        &rows[..rows.iter().position(|r| (r.ofs, r.siz) == (0, 0)).unwrap_or(rows.len())]
    };
    // Mutation's Sora (20) names no file: the game sends an empty name.
    for w in voice.skill.iter().flat_map(|s| [&s.jp, &s.en]) {
        if let Some(file) = w.file.filter(|f| !f.is_empty()) {
            tables.push((file, own(w)));
        }
    }
    let mut n = 0;
    for (name, rows) in tables {
        // Fidchell's file (group -40) is on neither Infection's disc nor
        // Mutation's.
        let Ok(entry) = iso.find(name) else {
            assert!(name.ends_with("/BOSSTALK.BIN"), "{name} is not on the disc");
            continue;
        };
        let size = entry.size as i64;
        // The skill words' tables end in a (0, 0) row.
        for r in rows.iter().filter(|r| r.ofs != -1 && r.siz != 0) {
            assert!(r.ofs as i64 % 2048 == 0 && r.siz > 0, "{name} {r:?}");
            assert!(r.ofs as i64 + (r.siz as i64 + 2047) / 2048 * 2048 <= size, "{name} {r:?}");
            n += 1;
        }
    }
    n
}

#[test]
fn every_field_line_is_in_its_file() {
    let Some(path) = iso_path() else {
        eprintln!("skipped: no disc image");
        return;
    };
    let n = field_lines(&path, Volume::Inf);
    assert!(n > 7000, "{n} lines");
}

#[test]
fn every_mutation_field_line_is_in_its_file() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/mutation/mutation.iso");
    if !path.exists() {
        eprintln!("skipped: no disc image");
        return;
    }
    let n = field_lines(&path, Volume::Mut);
    assert!(n > 7000, "{n} lines");
}

/// Mutation's English party lines for Mia: while `talkNum[1]` is set,
/// messages 3-5 of the party group (-30) come from `MIAE.BIN`, row
/// `msg - 3`; otherwise, and in Japanese, from the party file.
#[test]
fn mutation_mia_speaks_from_miae_once_talked_to() {
    use piney_data::volume::Volume;
    if !piney_data::store::has_tables(Volume::Mut) {
        eprintln!("skipped: no tables");
        return;
    }
    let voice = piney_data::tables::voice::of(Volume::Mut);
    let tables = piney_data::sound::tables_of(Volume::Mut);
    let heard = |english: bool, talk: i8, group: i32, msg: i32| {
        let mut d = Driver::new();
        d.set_voice(voice);
        d.voice_english = english;
        d.talk_num[1] = talk;
        assert!(d.voice_request(group, msg), "group {group} message {msg}");
        let mut out = Vec::new();
        d.frame(tables, &mut out);
        match out.as_slice() {
            [Command::Voice(v)] => (v.file, v.ofs),
            other => panic!("{other:?}"),
        }
    };
    let alt = voice.field.iter().find(|g| g.group == -30).unwrap().alt.unwrap();
    assert_eq!(heard(true, 1, -30, 3), ("VOICE_E/MIAE.BIN", alt.rows[0].ofs));
    assert_eq!(heard(true, 0, -30, 3).0, "VOICE_E/PARTY_E.BIN");
    assert_eq!(heard(false, 1, -30, 3).0, "VOICE/PARTY.BIN");
    // Outside the range, the party file.
    assert_eq!(heard(true, 1, -30, 6).0, "VOICE_E/PARTY_E.BIN");
    // Talk (-31) and presents (-32) read the same table further on.
    assert_eq!(heard(true, 1, -31, 2), ("VOICE_E/MIAE.BIN", alt.rows[3].ofs));
    assert_eq!(heard(true, 1, -32, 9), ("VOICE_E/MIAE.BIN", alt.rows[9].ofs));
}
