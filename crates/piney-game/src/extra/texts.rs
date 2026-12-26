//! The mods' texts, and `--export-text`: what a player reads in the game,
//! said in a mod's own words (docs/port/text.md). A mod's `text` folder holds
//! translation files ([`super::po`]), whose texts are found by what the game
//! says; the game's tables and scripts ask for them as they are read
//! (`piney_data::words`).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use piney_data::iso::Iso;
use piney_data::letters::{self, BY_CODE};
use piney_data::tables::sjis;
use piney_data::volume::{Region, Volume};
use piney_data::words::{Place, Room, Step, Words};
use piney_desktop::draw::kanji::{self, extended_code, japan};
use piney_event::text;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use super::export::{Exported, put};
use super::po;

/// The texts of the mods' translation files.
#[derive(Default)]
pub struct Texts {
    /// By the game's text, those for one place before the one for all.
    by: HashMap<String, Vec<Said>>,
}

/// What a mod says in a text's place.
struct Said {
    /// The one place it is for, or the beginning of several.
    place: Option<String>,
    text: String,
    /// Its file and line, for the log.
    at: String,
    /// The log has said what is wrong with it.
    told: AtomicBool,
}

impl Texts {
    /// The files under `dirs`, a later folder's texts before an earlier's.
    /// One that cannot be read is named in the log.
    pub fn of(dirs: impl IntoIterator<Item = impl AsRef<Path>>) -> Texts {
        let mut texts = Texts::default();
        for file in dirs.into_iter().flat_map(|dir| files_in(dir.as_ref())) {
            let read = std::fs::read(&file).map_err(|e| e.to_string());
            let read = read.and_then(|b| String::from_utf8(b).map_err(|_| "it is not UTF-8".to_string()));
            match read.and_then(|t| po::read(&t).map_err(|e| e.to_string())) {
                Ok(entries) => texts.add(&file, entries),
                Err(why) => tracing::warn!("{}: {why}", file.display()),
            }
        }
        texts
    }

    fn add(&mut self, file: &Path, entries: Vec<po::Entry>) {
        for e in entries.into_iter().filter(|e| !e.text.is_empty() && !e.fuzzy) {
            let at = format!("{}, line {}", file.display(), e.line);
            let said = Said { place: e.context, text: e.text, at, told: AtomicBool::new(false) };
            let all = self.by.entry(e.id).or_default();
            all.retain(|s| s.place != said.place);
            all.push(said);
        }
    }

    pub fn len(&self) -> usize {
        self.by.values().map(Vec::len).sum()
    }

    /// The one for `text` at `place`: the closest of those for a place, or
    /// the one for them all.
    fn find(&self, place: &Place, text: &str) -> Option<&Said> {
        let all = self.by.get(text)?;
        let place = if all.iter().any(|s| s.place.is_some()) { place.to_string() } else { String::new() };
        let within = |p: &str| place.strip_prefix(p).is_some_and(|rest| rest.is_empty() || rest.starts_with('.'));
        let named = all.iter().filter_map(|s| s.place.as_deref().filter(|p| within(p)).map(|p| (p.len(), s)));
        named.max_by_key(|(len, _)| *len).map(|(_, s)| s).or_else(|| all.iter().find(|s| s.place.is_none()))
    }
}

/// The translation files of `dir`, those of its folders too, by name.
fn files_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
    paths.sort();
    let is_po = |p: &Path| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("po"));
    paths
        .into_iter()
        .flat_map(|p| if p.is_dir() { files_in(&p) } else { Vec::from_iter(is_po(&p).then_some(p)) })
        .collect()
}

/// The texts for a volume, whose font they are written in.
pub struct Translated {
    pub texts: Arc<Texts>,
    pub volume: Volume,
}

impl Words for Translated {
    fn say(&self, place: &Place, room: Room, text: &str) -> Option<String> {
        let said = self.texts.find(place, text)?;
        let most = match room {
            Room::Line => text.split('\n').count(),
            Room::Lines(n) => n,
            Room::Page => usize::MAX,
        };
        let lines = said.text.split('\n').count();
        let letters = if in_cells(place) { Letters::Cells } else { Letters::Lines };
        let (own, lost) = written(&said.text, text, self.volume, letters);
        if (lines > most || !lost.is_empty()) && !said.told.swap(true, Ordering::Relaxed) {
            if lines > most {
                tracing::warn!("{}: {lines} lines where the game has room for {most}", said.at);
            }
            if !lost.is_empty() {
                tracing::warn!("{}: the game's font has no {}", said.at, String::from_iter(lost));
            }
        }
        Some(own)
    }
}

/// How the game draws a text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Letters {
    /// As lines, whose letters may be the port's own.
    Lines,
    /// A cell to a byte, for the letters of an English keyboard alone.
    Cells,
}

/// Whether the game puts the text at `place` into cells: the credits, the
/// pause, and what stands beside the numbers of the options and the save files.
fn in_cells(place: &Place) -> bool {
    match place.0[..] {
        [Step::Name("staffroll"), ..] | [Step::Name("game"), Step::Name("pause_texts"), ..] => true,
        [Step::Name("dtmenu"), Step::Name(field), ..] => matches!(field, "screen_x" | "screen_y" | "lv"),
        _ => false,
    }
}

/// `text`, said for the game's `original`, in the characters volume `v` can
/// draw, and those that had to go: a letter with an accent the port has none
/// of is written without it. Japan's font has ASCII in full width alone, but
/// for the few texts that are ASCII there too.
fn written(text: &str, original: &str, v: Volume, letters: Letters) -> (String, Vec<char>) {
    let wide = v.region() == Region::Japan && !has_letters(original);
    let own = |c: char| {
        let c = if wide && !original.contains(c) { full_width(c) } else { c };
        original.contains(c).then_some(c).or_else(|| drawn(c, v, letters))
    };
    let mut lost = Vec::new();
    let mut out = String::with_capacity(text.len());
    let mut chars = text.nfc().peekable();
    while let Some(c) = chars.next() {
        if matches!(c, '#' | '%') {
            // A code: a colour, a name, a sign.
            out.push(c);
            out.extend(chars.next_if(char::is_ascii));
        } else if let Some(c) = own(c) {
            out.push(c);
        } else if let Some(plain) = plain(c).chars().map(own).collect::<Option<String>>().filter(|p| !p.is_empty()) {
            out.push_str(&plain);
        } else if !is_combining_mark(c) {
            out.extend(own('?'));
            if !lost.contains(&c) {
                lost.push(c);
            }
        }
    }
    (out, lost)
}

/// A character without its accent, or as near as plain letters come.
fn plain(c: char) -> String {
    let near = match c {
        '\u{2018}' | '\u{2019}' | '\u{201a}' | '\u{2032}' => "'",
        '\u{201c}' | '\u{201d}' | '\u{201e}' | '\u{ab}' | '\u{bb}' => "\"",
        '\u{2010}'..='\u{2015}' | '\u{2212}' => "-",
        '\u{a1}' => "!",
        '\u{bf}' => "?",
        '\u{df}' => "ss",
        '\u{c6}' => "AE",
        '\u{e6}' => "ae",
        '\u{152}' => "OE",
        '\u{153}' => "oe",
        '\u{d8}' => "O",
        '\u{f8}' => "o",
        '\u{110}' | '\u{d0}' => "D",
        '\u{111}' | '\u{f0}' => "d",
        '\u{141}' => "L",
        '\u{142}' => "l",
        '\u{131}' => "i",
        _ => return c.nfkd().filter(|&c| !is_combining_mark(c)).collect(),
    };
    near.into()
}

/// Whether a text has a letter or a digit of ASCII that is not a code's.
fn has_letters(text: &str) -> bool {
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '#' | '%' => _ = chars.next(),
            c if c.is_ascii_alphanumeric() => return true,
            _ => {}
        }
    }
    false
}

/// A character of ASCII in full width; any other as it is. The straight
/// quotation marks have none in the game's font.
fn full_width(c: char) -> char {
    match c {
        ' ' => '\u{3000}',
        '\'' => '\u{2019}',
        '"' => '\u{201d}',
        '!'..='~' => char::from_u32(u32::from(c) + 0xfee0).unwrap_or(c),
        _ => c,
    }
}

/// `c` as the tables' texts have it (`tables::sjis`), if volume `v` has a
/// glyph for it, or the port one in America's font.
fn drawn(c: char, v: Volume, letters: Letters) -> Option<char> {
    if c.is_ascii() {
        return Some(c);
    }
    if v.region() == Region::America && letters == Letters::Lines && kanji::letters::has(c) {
        return char::from_u32(BY_CODE + u32::from(letters::code(c)?));
    }
    let [lead, trail] = text::write(c.encode_utf8(&mut [0; 4]))?[..] else { return None };
    let code = u16::from_be_bytes([lead, trail]);
    let has = match v.region() {
        Region::America => extended_code(code) != code,
        Region::Japan => japan::has(v, code),
    };
    if !has {
        return None;
    }
    // One no table has is written by its code.
    if sjis::encode(c.encode_utf8(&mut [0; 4])) == [lead, trail] {
        Some(c)
    } else {
        char::from_u32(BY_CODE + u32::from(code))
    }
}

/// The texts of `discs` into `dir`, a file a disc, each text once: a file
/// there already is left alone, and what one has is in no other.
pub fn export(discs: &[PathBuf], dir: &Path) -> Result<Exported, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut done = Exported { what: "texts", written: 0, kept: 0 };
    let mut had = HashSet::new();
    for file in files_in(dir) {
        let fault = |e: &dyn std::fmt::Display| format!("{}: {e}", file.display());
        let entries = po::read(&std::fs::read_to_string(&file).map_err(|e| fault(&e))?).map_err(|e| fault(&e))?;
        had.extend(entries.into_iter().map(|e| e.id));
    }
    done.kept = had.len();
    for path in discs {
        let fault = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let mut disc = crate::open_disc(path).map_err(|e| fault(&e))?;
        let volume = disc.volume().map_err(|e| fault(&e))?;
        let file = dir.join(format!("{}.po", volume.dir()));
        if file.exists() {
            continue;
        }
        let gathered = Arc::new(Gather { region: volume.region(), found: Mutex::default() });
        let words: Arc<dyn Words> = gathered.clone();
        tell(&mut disc, volume, &words).map_err(|e| fault(&e))?;
        let found = std::mem::take(&mut *gathered.found.lock().unwrap_or_else(PoisonError::into_inner));
        let mut out = po::header(volume.title());
        for f in found.texts.into_iter().filter(|f| had.insert(f.text.clone())) {
            po::entry(&mut out, &f.notes(), &f.places, &f.text);
            done.written += 1;
        }
        put(&file, || out.into_bytes())?;
    }
    Ok(done)
}

/// Every text a player reads on the disc told to `words`: the tables', then
/// the scripts'.
fn tell(disc: &mut Iso, volume: Volume, words: &Arc<dyn Words>) -> Result<(), String> {
    piney_data::store::tell(volume, words).map_err(|e| e.to_string())?;
    let mut events = piney_event::official::read_events(disc).map_err(|e| e.to_string())?;
    piney_event::official::said(&mut events, &**words);
    Ok(())
}

/// How many of a text's places its entry names.
const PLACES: usize = 4;

/// A text the game shows.
struct Found {
    text: String,
    room: Room,
    /// Who says or writes it, where the first place names them.
    by: Option<String>,
    places: Vec<String>,
    /// How many more there are.
    more: usize,
}

impl Found {
    fn notes(&self) -> Vec<String> {
        let room = match self.room {
            Room::Line => None,
            Room::Lines(n) => Some(format!("room for {n} lines")),
            Room::Page => Some("as many lines as it needs".into()),
        };
        let more = (self.more > 0).then(|| format!("and at {} more places", self.more));
        self.by.iter().map(|by| format!("from {by}")).chain(room).chain(more).collect()
    }
}

/// Every text asked about, each once.
struct Gather {
    region: Region,
    found: Mutex<Gathered>,
}

#[derive(Default)]
struct Gathered {
    texts: Vec<Found>,
    by_text: HashMap<String, usize>,
    /// The last name asked about, and the place of what it is part of.
    name: Option<(String, String)>,
}

impl Words for Gather {
    fn say(&self, place: &Place, room: Room, text: &str) -> Option<String> {
        // A text without a letter needs no other words, and the American
        // discs still hold some of Japan's, which their font cannot draw.
        let japans = |c| matches!(c, '\u{3041}'..='\u{9fff}');
        if !text.chars().any(char::is_alphabetic) || self.region == Region::America && text.contains(japans) {
            return None;
        }
        let place = place.to_string();
        let (whole, part) = place.rsplit_once('.').unwrap_or((&place, ""));
        let mut g = self.found.lock().unwrap_or_else(PoisonError::into_inner);
        let g = &mut *g;
        let by = g.name.as_ref().filter(|(at, _)| at == whole).map(|(_, name)| name.clone());
        if matches!(part, "name" | "from" | "transname") {
            g.name = Some((whole.into(), text.into()));
        }
        match g.by_text.get(text) {
            Some(&i) => {
                let f = &mut g.texts[i];
                if f.places.len() < PLACES {
                    f.places.push(place)
                } else {
                    f.more += 1
                }
                f.room = tighter(f.room, room);
            }
            None => {
                g.by_text.insert(text.into(), g.texts.len());
                g.texts.push(Found { text: text.into(), room, by, places: vec![place], more: 0 });
            }
        }
        None
    }
}

/// The less room of two.
fn tighter(a: Room, b: Room) -> Room {
    match (a, b) {
        (Room::Line, _) | (_, Room::Line) => Room::Line,
        (Room::Lines(a), Room::Lines(b)) => Room::Lines(a.min(b)),
        (Room::Page, other) | (other, Room::Page) => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A catalogue of one file.
    fn texts(file: &str) -> Texts {
        let mut t = Texts::default();
        t.add(Path::new("a.po"), po::read(file).unwrap());
        t
    }

    fn at(names: &[&'static str]) -> Place {
        Place(names.iter().map(|n| n.parse().map_or(Step::Name(n), Step::Row)).collect())
    }

    fn say(t: Texts, volume: Volume, place: &[&'static str], room: Room, text: &str) -> Option<String> {
        Translated { texts: Arc::new(t), volume }.say(&at(place), room, text)
    }

    /// The closest place wins, whatever order the file has; without one for
    /// it the text for all places; a part of a name is not a place.
    #[test]
    fn a_text_may_be_for_one_place() {
        const FILE: &str = "msgid \"No\"\nmsgstr \"all\"\n\
            msgctxt \"mail\"\nmsgid \"No\"\nmsgstr \"mail\"\n\
            msgctxt \"mail.mails.1\"\nmsgid \"No\"\nmsgstr \"one\"\n\
            msgctxt \"title\"\nmsgid \"Yes\"\nmsgstr \"title\"\n\
            msgid \"Later\"\nmsgstr \"\"\n#, fuzzy\nmsgid \"Now\"\nmsgstr \"unsure\"\n";
        let said = |place: &[&'static str], text| say(texts(FILE), Volume::Inf, place, Room::Line, text);
        for (place, text, want) in [
            (&["title", "no"][..], "No", Some("all")),
            (&["mail", "mails", "0", "title"], "No", Some("mail")),
            (&["mail", "mails", "1", "title"], "No", Some("one")),
            (&["mail", "mails", "12", "title"], "No", Some("mail")),
            (&["title", "yes"], "Yes", Some("title")),
            (&["mail", "yes"], "Yes", None),
            (&["mail", "yes"], "Later", None),
            (&["mail", "yes"], "Now", None),
        ] {
            assert_eq!(said(place, text).as_deref(), want, "{place:?} {text}");
        }
    }

    /// A later mod's words stand before an earlier's.
    #[test]
    fn the_later_mod_wins() {
        let mut t = texts("msgid \"a\"\nmsgstr \"first\"\nmsgid \"b\"\nmsgstr \"b first\"");
        t.add(Path::new("b.po"), po::read("msgid \"a\"\nmsgstr \"second\"").unwrap());
        assert_eq!(t.len(), 2);
        assert_eq!(say(t, Volume::Inf, &["x"], Room::Line, "a").as_deref(), Some("second"));
    }

    /// Each region's font has its own letters: what one lacks is written as
    /// near as it can be.
    #[test]
    fn a_text_is_written_in_the_discs_letters() {
        let american = |t: &str| written(t, "", Volume::Inf, Letters::Lines);
        // As the game reads it: the letters it has not by their codes.
        let own = |t: &str| -> String {
            let by_code = |c| letters::code(c).map_or(c, |n| char::from_u32(BY_CODE + u32::from(n)).unwrap());
            t.chars().map(by_code).collect()
        };
        for t in [
            "\u{c9}t\u{e9}: \u{201c}\u{153}uvre\u{201d}\u{2026} \u{bf}Stra\u{df}e?",
            "\u{41a}\u{438}\u{442} #Y\u{451}#W",
        ] {
            assert_eq!(american(t), (own(t), vec![]));
        }
        // The credits have a cell for a byte, so no such letters.
        let credit = Place(vec![Step::Name("staffroll"), Step::Name("pages"), Step::Row(1)]);
        assert!(in_cells(&credit) && !in_cells(&at(&["dtmenu", "help", "1"])));
        let (credit, lost) = written("\u{c9}t\u{e9} \u{153}\u{df} \u{2026}\u{416}", "", Volume::Inf, Letters::Cells);
        assert_eq!((&credit[..], lost), ("Ete oess ...?", vec!['\u{416}']));
        assert_eq!(american("\u{25b3} %E2 #Y\u{394}#W"), ("\u{25b3} %E2 #Y\u{394}#W".into(), vec![]));
        assert_eq!(
            american("\u{5d0}\u{5d1} \u{2605}\u{2605}"),
            ("?? ??".into(), vec!['\u{5d0}', '\u{5d1}', '\u{2605}'])
        );
        // An accent typed after its letter.
        assert_eq!(american("e\u{301}te\u{301}"), (own("\u{e9}t\u{e9}"), vec![]));
        // What the game's own line has stays.
        assert_eq!(written("Danke\u{2605}", "Thanks\u{2605}", Volume::Inf, Letters::Lines).0, "Danke\u{2605}");
        let japans = |t: &str, original: &str| {
            let (own, lost) = written(t, original, Volume::InfJp, Letters::Lines);
            assert_eq!(lost, []);
            sjis::encode(&own)
        };
        let code = |t: &str| text::write(t).unwrap();
        assert_eq!(japans("\u{30ab}\u{30a4}\u{30c8}\u{e9}", ""), code("\u{30ab}\u{30a4}\u{30c8}\u{ff45}"));
        assert_eq!(
            written("\u{416}!", "", Volume::InfJp, Letters::Lines),
            ("\u{ff1f}\u{ff01}".into(), vec!['\u{416}'])
        );
        // ASCII goes full width, its codes stay, and a text that is ASCII
        // on the disc does too.
        assert_eq!(
            japans("#YA b#W, #0!", "#Y\u{3042}#W"),
            code("#Y\u{ff21}\u{3000}\u{ff42}#W\u{ff0c}\u{3000}#0\u{ff01}")
        );
        assert_eq!(japans("Slot 1", "PORT 1"), b"Slot 1");
    }

    /// Every text of every disc said as it is comes out as it was: nothing
    /// is asked about that a translation could not answer.
    #[test]
    fn every_text_of_the_discs_can_be_said() {
        struct Same {
            volume: Volume,
            asked: Mutex<usize>,
        }
        impl Words for Same {
            fn say(&self, place: &Place, room: Room, text: &str) -> Option<String> {
                let mut file = po::header("a disc");
                po::entry(&mut file, &[], &[place.to_string()], text);
                let mut entries = po::read(&file).unwrap();
                assert_eq!((entries.len(), entries[0].id.as_str()), (1, text), "{place}");
                entries[0].text = text.into();
                let mut texts = Texts::default();
                texts.add(Path::new("a.po"), entries);
                let said = Translated { texts: Arc::new(texts), volume: self.volume }.say(place, room, text);
                assert_eq!(said.as_deref(), Some(text), "{place}");
                *self.asked.lock().unwrap() += 1;
                said
            }
        }
        for v in Volume::PLAYED {
            let Some(path) = crate::testing::check_disc(v) else { continue };
            let same = Arc::new(Same { volume: v, asked: Mutex::new(0) });
            let words: Arc<dyn Words> = same.clone();
            tell(&mut crate::open_disc(&path).unwrap(), v, &words).unwrap();
            let asked = *same.asked.lock().unwrap();
            eprintln!("{v}: {asked} texts");
            assert!(asked > 12_000, "{v}: {asked}");
        }
    }

    /// The export of a disc is read as a mod's file, has each text once, and
    /// a second leaves the first alone.
    #[test]
    fn an_export_is_a_mods_file() {
        let dir = std::env::temp_dir().join(format!("piney-export-text-{}", std::process::id()));
        for v in [Volume::Inf, Volume::InfJp] {
            let Some(path) = crate::testing::check_disc(v) else { continue };
            let done = export(std::slice::from_ref(&path), &dir).unwrap();
            assert!(done.written > 5_000, "{v}: {done}");
            let file = dir.join(format!("{}.po", v.dir()));
            let entries = po::read(&std::fs::read_to_string(&file).unwrap()).unwrap();
            assert_eq!(entries.len(), done.written);
            assert_eq!(entries.iter().map(|e| &e.id).collect::<HashSet<_>>().len(), entries.len());
            let again = export(&[path], &dir).unwrap();
            assert_eq!((again.written, again.kept), (0, done.written + done.kept));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
