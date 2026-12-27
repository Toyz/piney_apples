//! `--export-music` and `--export-voices`: the discs' music and voice lines
//! as FLAC files, named as a mod names a recording of its own
//! (docs/port/sounds.md), for its author to begin from.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use piney_data::iso::Iso;
use piney_data::sound::{self, SndData, SqLoad, Tables, voice};
use piney_data::tables::voice::{Voice, VoiceData};
use piney_data::volume::{Region, Volume};
use piney_event::ir::{Event, Message};
use piney_event::official::read_events;
use piney_sound::own::track_sum;
use piney_sound::recording::Turn;
use piney_sound::{Piece, flac};

use super::export::{Exported, THREADS, put};
use crate::sound::Audio;

/// The music of `discs` into `dir`: each sequence once, and `BGM.BIN`'s
/// tracks; made the `modern` way or as the PS2 does.
pub fn music(discs: &[PathBuf], dir: &Path, modern: bool) -> Result<Exported, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let done = Done::default();
    let mut seen = HashSet::new();
    for path in discs {
        let fault = |e: piney_data::Error| format!("{}: {e}", path.display());
        let audio = Audio::headless(path).map_err(fault)?;
        let snd = audio.snddata();
        let titles = titles(snd);
        let new: Vec<_> = sequences(snd).into_iter().filter(|s| seen.insert(s.sum)).collect();
        spread(&new, |Sequence { row, n, place, .. }| {
            if let Some(piece) = audio.alone(row, *n, modern).map_err(fault)? {
                done.count(write(dir, place, titles.get(&(row.ofs, *n)).unwrap_or(place), &piece)?);
            }
            Ok(())
        })?;
        let mut iso = Iso::open(path).map_err(fault)?;
        for (k, t) in snd.tables().bgm.iter().enumerate() {
            let track = sound::BgmPcm::read(&mut iso, snd.volume(), k).map_err(fault)?;
            let turn = t.loops().then_some(Turn { from: 0, back: Some(track.0.len() / 2) });
            let piece = Piece { sum: track_sum(&track), pcm: track.0, turn };
            if seen.insert(piece.sum) {
                done.count(write(dir, &format!("track-{k}"), &format!("BGM.BIN {k}"), &piece)?);
            }
        }
    }
    Ok(done.of("pieces of music"))
}

/// `piece` into its file, saying where it goes round.
fn write(dir: &Path, place: &str, title: &str, piece: &Piece) -> Result<bool, String> {
    let mut comments = vec![("TITLE", title.to_string())];
    if let Some(Turn { from, back: Some(back) }) = piece.turn {
        comments.push(("LOOPSTART", from.to_string()));
        comments.push(("LOOPLENGTH", (back - from).to_string()));
    }
    let path = dir.join(format!("{place}.{:08x}.flac", piece.sum));
    put(&path, || flac::encode(&piece.pcm, 2, &comments))
}

/// A sequence of the disc's.
struct Sequence {
    row: SqLoad,
    /// Which of its bank's.
    n: usize,
    /// The first loading row that has it: `town-1a`.
    place: String,
    sum: u32,
}

/// Every sequence, in the order of their banks.
fn sequences(snd: &SndData) -> Vec<Sequence> {
    let mut found = Vec::new();
    for info in snd.banks() {
        let Ok(bank) = snd.load(info) else { continue };
        let place = info.refs[0].replace('[', "-").replace(']', "");
        found.extend(('a'..='c').enumerate().filter_map(|(n, letter)| {
            let sum = sound::sum(&bank.sequence(n)?.data);
            Some(Sequence { row: info.row(), n, place: format!("{place}{letter}"), sum })
        }));
    }
    found
}

/// The jukebox's titles, by the bank and which of its sequences.
fn titles(snd: &SndData) -> HashMap<(i32, usize), String> {
    let waves = piney_desktop::content::waves(snd.volume());
    let row = |w: &piney_desktop::content::WaveData| {
        let of_table = sound::WaveData { category: w.category, field_type: w.field_type, bg_num: w.bg_num, no: w.no };
        let (row, _) = snd.tables().wave(&of_table)?;
        Some(((row.ofs, Tables::wave_sequence(w.no)), plain(&w.title)))
    };
    waves.iter().filter_map(row).collect()
}

/// The voice lines of `discs` into `dir`, a folder for each of the disc's
/// files: in English, or in Japanese.
pub fn voices(discs: &[PathBuf], dir: &Path, english: bool) -> Result<Exported, String> {
    let done = Done::default();
    let seen = Mutex::new(HashSet::new());
    for path in discs {
        let fault = |e: piney_data::Error| format!("{}: {e}", path.display());
        let mut disc = Iso::open(path).map_err(fault)?;
        let volume = disc.volume().map_err(fault)?;
        let events = read_events(&mut disc).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut files: BTreeMap<&str, Vec<Line>> = BTreeMap::new();
        for line in lines(volume, &events, english) {
            files.entry(line.file).or_default().push(line);
        }
        let files: Vec<_> = files.into_iter().collect();
        spread(&files, |(file, lines)| {
            let mut disc = Iso::open(path).map_err(fault)?;
            // Infection's tables name files its disc does not have.
            if disc.find(file).is_err() {
                return Ok(());
            }
            let folder = dir.join(stem(file));
            std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
            for Line { row, name, said, .. } in lines {
                let bytes = voice::read_voice(&mut disc, file, row.ofs as u64, row.siz as usize).map_err(fault)?;
                let sum = sound::sum(&bytes);
                // Each once in its folder, whichever thread comes first.
                if seen.lock().unwrap_or_else(PoisonError::into_inner).insert((stem(file), sum)) {
                    let path = folder.join(format!("{name}.{sum:08x}.flac"));
                    done.count(put(&path, || flac::encode(&voice::voice_pcm(&bytes), 1, said))?);
                }
            }
            Ok(())
        })?;
    }
    Ok(done.of("voice lines"))
}

/// `VOICE_E/EVVOL1_E.BIN` as `EVVOL1_E`.
fn stem(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.split('.').next().unwrap_or(name)
}

/// A voice line of the disc's: its file, its row and what it is there: an
/// event's message or a group's (`12-3`), or its table's row (`7`).
struct Line {
    file: &'static str,
    row: VoiceData,
    name: String,
    /// An event's: the speaker and the words, as the disc's text has them.
    said: Vec<(&'static str, String)>,
}

/// Who says `message` and what, as a file's tags.
fn said(message: &Message) -> Vec<(&'static str, String)> {
    let words: Vec<_> = message.lines.iter().map(|l| plain(&l.0)).collect();
    let speaker = message.name.iter().map(|n| ("ARTIST", plain(&n.0)));
    speaker.chain([("TITLE", words.join(" "))]).collect()
}

/// The disc's text as anyone can read it.
fn plain(text: &[u8]) -> String {
    piney_event::text::quote(text).trim_matches('"').to_string()
}

/// The volume's lines in one language, each once. An event's are those of its
/// messages: a table may run on into other data (docs/formats/voice.md).
fn lines(volume: Volume, events: &[Event], english: bool) -> Vec<Line> {
    let v: &Voice = piney_data::tables::voice::of(volume);
    let english = english && volume.region() != Region::Japan;
    let files = if english { v.files_e } else { v.files };
    let mut found: Vec<Line> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |file: &'static str, row: &VoiceData, name: String, message: Option<&Message>| {
        if row.ofs >= 0 && row.siz > 0 && seen.insert((file, row.ofs, row.siz)) {
            found.push(Line { file, row: *row, name, said: message.map(said).unwrap_or_default() });
        }
    };
    for (hundred, section) in v.events.iter().enumerate() {
        let branches = [(0, &section.main, false), (50, &section.side, false), (0, &section.parody, true)];
        for (first, branch, parody) in branches.into_iter().filter_map(|(n, b, p)| Some((n, b.as_ref()?, p))) {
            let Some(&file) = usize::try_from(branch.file).ok().and_then(|f| files.get(f)) else { continue };
            let tables = branch.en.filter(|_| english).unwrap_or(branch.jp);
            for (number, rows) in (100 * hundred + first..).zip(tables) {
                let event = events.iter().find(|e| usize::from(e.number) == number);
                let messages = event.map_or(&[][..], |e| if parody { &e.parody } else { &e.messages });
                for (k, (row, message)) in rows.iter().flat_map(|rows| rows.iter()).zip(messages).enumerate() {
                    add(file, row, format!("{number}-{k}"), Some(message));
                }
            }
        }
    }
    // Several groups of the field's have one file.
    let tables = v.field.iter().map(|f| (format!("{}-", -f.group), &f.table)).chain([(String::new(), &v.food)]);
    let tables = tables.map(|(of, t)| (of, t.file, if english { t.en } else { t.jp }));
    let other = v.field.iter().filter_map(|f| f.alt.as_ref()).filter(|_| english);
    for (of, file, rows) in tables.chain(other.map(|a| (String::new(), a.file, a.rows))) {
        let Some(&file) = usize::try_from(file).ok().and_then(|f| files.get(f)) else { continue };
        for (k, row) in rows.iter().enumerate() {
            add(file, row, format!("{of}{k}"), None);
        }
    }
    for character in v.skill {
        let words = if english { &character.en } else { &character.jp };
        let first = usize::try_from(words.row0).ok();
        // Past the arrays a character's file is one of no name.
        let file = words.file.filter(|f| !f.is_empty());
        let (Some(file), Some(rows)) = (file, first.and_then(|f| v.skill_memory.get(f..))) else { continue };
        // The table's last row is of nothing.
        for (k, row) in rows.iter().take_while(|r| r.siz != 0).enumerate() {
            add(file, row, k.to_string(), None);
        }
    }
    found
}

/// The files written, and those there already.
#[derive(Default)]
struct Done([AtomicUsize; 2]);

impl Done {
    fn count(&self, new: bool) {
        self.0[usize::from(!new)].fetch_add(1, Ordering::Relaxed);
    }

    fn of(self, what: &'static str) -> Exported {
        let [written, kept] = self.0.map(AtomicUsize::into_inner);
        Exported { what, written, kept }
    }
}

/// `what` is done with each of `all`, on [`THREADS`] threads.
fn spread<T: Sync>(all: &[T], what: impl Fn(&T) -> Result<(), String> + Sync) -> Result<(), String> {
    let next = AtomicUsize::new(0);
    let work = || {
        while let Some(one) = all.get(next.fetch_add(1, Ordering::Relaxed)) {
            what(one)?;
        }
        Ok(())
    };
    std::thread::scope(|s| {
        let threads: Vec<_> = (0..THREADS).map(|_| s.spawn(work)).collect();
        threads.into_iter().try_for_each(|t| t.join().unwrap_or_else(|_| Err("a sound could not be read".into())))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::check_disc;

    /// Every line there is a name for is all on its disc, but for the files
    /// a disc does not have; no two of a file have one name.
    #[test]
    fn the_lines_are_on_the_discs() {
        for volume in Volume::PLAYED {
            let Some(path) = check_disc(volume) else { continue };
            let mut disc = Iso::open(&path).unwrap();
            let events = read_events(&mut disc).unwrap();
            for english in [true, false] {
                let lines = lines(volume, &events, english);
                let (mut names, mut missing) = (HashSet::new(), HashSet::new());
                for Line { file, row, name, .. } in &lines {
                    assert!(names.insert((file, name)), "{volume:?}: {file} {name} twice");
                    match disc.find(file) {
                        Ok(f) => {
                            let end = u64::from(row.ofs as u32) + u64::from(row.siz as u32);
                            assert!(end <= u64::from(f.size), "{volume:?}: {file} {name} ends at {end}");
                        }
                        Err(_) => drop(missing.insert(*file)),
                    }
                }
                println!("{volume:?}, english {english}: {} lines, not there: {missing:?}", lines.len());
                assert!(lines.len() > 3000 && lines.iter().filter(|l| !l.said.is_empty()).count() > 400);
            }
        }
    }

    /// Every sequence of a disc has its own place, and is found again by its
    /// file's name.
    #[test]
    fn a_sequence_is_named_after_its_sum() {
        let mut all = HashSet::new();
        for volume in Volume::PLAYED {
            let Some(path) = check_disc(volume) else { continue };
            let snd = SndData::read(&mut Iso::open(&path).unwrap()).unwrap();
            let sequences = sequences(&snd);
            let places: HashSet<&str> = sequences.iter().map(|s| s.place.as_str()).collect();
            let sums: HashSet<u32> = sequences.iter().map(|s| s.sum).collect();
            let titles = titles(&snd);
            println!("{volume:?}: {} sequences, {} different, {} titles", places.len(), sums.len(), titles.len());
            assert!(places.len() == sequences.len() && sums.len() > 110 && titles.len() > 40);
            assert!(titles.keys().all(|(ofs, n)| sequences.iter().any(|s| (s.row.ofs, s.n) == (*ofs, *n))));
            all.extend(sums);
        }
        // One recording serves every disc.
        assert!(all.len() <= 120, "{}", all.len());
        let dir = std::env::temp_dir().join(format!("piney-sounds-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let piece = Piece { sum: 0x0123_abcd, pcm: vec![5; 2000], turn: Some(Turn { from: 100, back: Some(900) }) };
        assert_eq!(write(&dir, "town-1a", "A title", &piece), Ok(true));
        assert_eq!(write(&dir, "town-1a", "A title", &piece), Ok(false));
        assert!(dir.join("town-1a.0123abcd.flac").exists());
        assert_eq!(piney_sound::own::Recordings::of([&dir]).len(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
