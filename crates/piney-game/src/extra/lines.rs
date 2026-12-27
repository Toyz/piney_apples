//! `--export-lines`: what is said in the game, a line a row, with the name a
//! recording of it goes by (docs/port/voices.md). Who says one of the talk
//! pages' records is what `TalkMenu` and its like would name over it
//! (`piney_fieldui::menus::talk`): the records themselves name nobody.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use piney_data::sound::voice::Choice;
use piney_data::tables::types::EvMsgData;
use piney_data::tables::{battle, fieldui, newgame, sjis, talk, voice};
use piney_data::volume::{Region, Volume};
use piney_data::words::{Place, Room, Step, Words, line_sum, on_the_disc};
use piney_event::ir::{Event, Message, Op};

use super::export::{Exported, put};
use super::texts::is_japans;
use crate::mode::heard::read;

/// The lines of `discs` into `dir`, a file a disc; one there already is left
/// alone.
pub fn export(discs: &[PathBuf], dir: &Path, english: bool) -> Result<Exported, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let mut done = Exported { what: "lines", written: 0, kept: 0 };
    for path in discs {
        let fault = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let mut disc = crate::open_disc(path).map_err(|e| fault(&e))?;
        let volume = disc.volume().map_err(|e| fault(&e))?;
        let file = dir.join(format!("{}.csv", volume.dir()));
        if let Ok(had) = std::fs::read_to_string(&file) {
            done.kept += had.lines().count().saturating_sub(1);
            continue;
        }
        let events = piney_event::official::read_events(&mut disc).map_err(|e| fault(&e))?;
        let lines = of(volume, &events, english).map_err(|e| fault(&e))?;
        done.written += lines.len();
        put(&file, || page(&lines).into_bytes())?;
    }
    Ok(done)
}

/// A line of the disc's.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Line {
    /// As the game's text has it: `#0` for the player's name.
    pub speaker: Option<String>,
    pub text: String,
    /// The game has a voice for it wherever it is said.
    pub voiced: bool,
    /// The first place that has it.
    pub place: String,
}

impl Line {
    pub fn sum(&self) -> u32 {
        line_sum(self.speaker.as_deref(), &self.text)
    }

    /// The speaker's name and the sum: what a recording is called, but for
    /// its ending.
    fn recording(&self) -> String {
        let name = self.speaker.as_deref().unwrap_or_default().replace("#0", "Kite");
        let name: String = plain(&name).chars().filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-')).collect();
        let name = Some(name.trim()).filter(|n| !n.is_empty()).unwrap_or("line");
        format!("{name}.{:08x}", self.sum())
    }
}

/// `text` without the game's colours (`#G`..`#W`), on one line.
fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '#' if chars.next_if(|c| matches!(c, 'R' | 'G' | 'B' | 'Y' | 'W')).is_some() => {}
            '\n' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// The lines as a table a spreadsheet opens: a mark says that it is UTF-8.
fn page(lines: &[Line]) -> String {
    let mut out = String::from("\u{feff}recording,whoever says it,speaker,line,the game's voice,where\n");
    for l in lines {
        let whoever = format!("line.{:08x}", line_sum(None, &l.text));
        let speaker = l.speaker.as_deref().map(plain).unwrap_or_default();
        let voice = if l.voiced { "yes" } else { "" };
        let row = [&l.recording(), &whoever, &speaker, &plain(&l.text), voice, &l.place].map(cell);
        out.push_str(&row.join(","));
        out.push('\n');
    }
    out
}

fn cell(s: &str) -> String {
    if s.contains([',', '"']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.into() }
}

/// Who says a record, and what the game asks a voice for it by.
type By = (Option<&'static str>, Asked);
/// `ccVoiceRequest`'s group and message; none is asked for in group -1.
type Asked = (i32, i32);
const UNASKED: Asked = (-1, -1);

struct Lines {
    volume: Volume,
    choice: Choice,
    found: Vec<Line>,
    /// By speaker and text.
    at: HashMap<(Option<String>, String), usize>,
}

/// Every line of volume `v`, each once for who says it: the scripts', the
/// party's and the townspeople's in talk, then the balloons'.
pub(crate) fn of(v: Volume, events: &[Event], english: bool) -> piney_data::Result<Vec<Line>> {
    let english = english && v.region() == Region::America;
    let choice = Choice { english, parody: false, talk_num: Default::default() };
    let mut l = Lines { volume: v, choice, found: Vec::new(), at: HashMap::new() };
    l.events(events);
    l.party();
    l.talk();
    l.balloons()?;
    Ok(l.found)
}

impl Lines {
    /// `text`, as the disc has it, said by `speaker`.
    fn add(&mut self, speaker: Option<String>, text: String, asked: Asked, place: impl FnOnce() -> String) {
        let text = text.trim_end_matches('\n');
        // The American discs still hold some of Japan's, Parody Mode's above
        // all, which their font cannot draw.
        let left = self.volume.region() == Region::America && text.contains(is_japans);
        if left || !text.chars().any(char::is_alphabetic) {
            return;
        }
        let (group, msg) = asked;
        let pick = (group != -1).then(|| voice::of(self.volume).pick(group, msg, &self.choice)).flatten();
        let voiced = pick.is_some_and(|p| p.is_line());
        let speaker = speaker.filter(|s| !s.is_empty());
        let at = *self.at.entry((speaker.clone(), text.into())).or_insert(self.found.len());
        match self.found.get_mut(at) {
            Some(line) => line.voiced &= voiced,
            None => self.found.push(Line { speaker, text: text.into(), voiced, place: place() }),
        }
    }

    /// The same of a table's text, whose words may be a mod's.
    fn add_said(&mut self, speaker: Option<&str>, text: &str, asked: Asked, place: impl FnOnce() -> String) {
        let own = |s: &str| on_the_disc(self.volume, read(&sjis::encode(s.trim_end_matches('\n'))));
        let (speaker, text) = (speaker.map(own), own(text));
        self.add(speaker, text, asked, place);
    }

    /// A record's: a help text is not said, nor is what is empty.
    fn record(&mut self, r: &EvMsgData, by: &[By], place: impl Fn() -> String) {
        let Some(lines) = r.str else { return };
        let text = lines.join("\n");
        if by.is_empty() && (r.name.is_some() || r.emode & 0x100 == 0) {
            self.add_said(r.name, &text, UNASKED, &place);
        }
        for &(name, asked) in by {
            self.add_said(name, &text, asked, &place);
        }
    }

    /// What a script shows as information is not said.
    fn events(&mut self, events: &[Event]) {
        for e in events {
            let ops = e.script.blocks.iter().flat_map(|b| &b.ops);
            let info: HashSet<i16> = ops
                .filter_map(|op| match op {
                    Op::Info { msg } | Op::InfoNow { msg } => Some(*msg),
                    _ => None,
                })
                .collect();
            for (table, messages) in [("messages", &e.messages), ("parody", &e.parody)] {
                self.choice.parody = table == "parody";
                for (n, Message { mode, name, lines }) in messages.iter().enumerate() {
                    let help = mode & 0x100 != 0 && name.is_none();
                    if help || i16::try_from(n).is_ok_and(|n| info.contains(&n)) {
                        continue;
                    }
                    let text: Vec<String> = lines.iter().map(|l| read(l.as_bytes())).collect();
                    let name = name.as_ref().map(|n| read(n.as_bytes()));
                    let place = || format!("event.{}.{table}.{n}", e.number);
                    self.add(name, text.join("\n"), (e.number.into(), n as i32), place);
                }
            }
        }
        self.choice.parody = false;
    }

    /// What a member says asked to join or to leave (`party_menus::open_msg`).
    fn party(&mut self) {
        let f = fieldui::of(self.volume);
        let tables = [f.spc_msg0, f.spc_msg1, f.spc_msg2, f.spc_msg3, f.spc_msg4, f.spc_msg5];
        for (t, table) in tables.into_iter().enumerate() {
            for (id, r) in table.iter().enumerate().filter_map(|(id, r)| Some((id, r.as_ref()?))) {
                let asked = (-30, (3 * id + t / 2) as i32);
                self.record(r, &[(member(self.volume, id), asked)], || format!("fieldui.spc_msg{t}.{id}"));
            }
        }
    }

    /// The talk pages' records.
    fn talk(&mut self) {
        let by = speakers(self.volume);
        for (i, a) in talk::of(self.volume).records.iter().enumerate() {
            for ((j, r), va) in a.records.iter().enumerate().zip((a.va..).step_by(RECORD)) {
                let by = by.get(&va).map_or(&[][..], Vec::as_slice);
                self.record(r, by, || format!("talk.records.{i}.records.{j}"));
            }
        }
    }

    /// The party's in a balloon, by who has them, and the townspeople's and
    /// the Grunties', which anyone of them may say.
    fn balloons(&mut self) -> piney_data::Result<()> {
        let told = Arc::new(Told::default());
        let words: Arc<dyn Words> = told.clone();
        piney_data::store::tell(self.volume, &words)?;
        let told = std::mem::take(&mut *told.0.lock().unwrap_or_else(PoisonError::into_inner));
        // The rows of each of the party's tables: a member's one or three, by
        // `charTbl`'s row, or some that go by no member.
        let mut rows: HashMap<&str, (usize, usize)> = HashMap::new();
        for (place, _) in &told {
            if let [Step::Name("party_chat"), Step::Name(table), Step::Row(n)] = place.0[..] {
                let (first, last) = rows.entry(table).or_insert((n, n));
                (*first, *last) = (n.min(*first), n.max(*last));
            }
        }
        let members = newgame::of(self.volume).chars.len();
        for (place, text) in &told {
            let speaker = match place.0[..] {
                // An element's name, which goes into others.
                [Step::Name("party_chat"), Step::Name("attribute_str" | "attribute_str2"), ..] => continue,
                [Step::Name("party_chat"), Step::Name(table), Step::Row(n)] => match rows[table] {
                    (0, _) => None,
                    (_, last) if last <= members => member(self.volume, n),
                    _ => member(self.volume, n / 3),
                },
                [Step::Name("world"), Step::Name(t), ..] if t.starts_with("rtpc_chat") || t == "pg_chat" => None,
                _ => continue,
            };
            self.add_said(speaker, text, UNASKED, || place.to_string());
        }
        Ok(())
    }
}

/// The texts of the tables, each at its place.
#[derive(Default)]
struct Told(Mutex<Vec<(Place, String)>>);

impl Words for Told {
    fn say(&self, place: &Place, _: Room, text: &str) -> Option<String> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).push((place.clone(), text.into()));
        None
    }
}

/// The name of `charTbl`'s row `id`.
fn member(v: Volume, id: usize) -> Option<&'static str> {
    newgame::of(v).chars.get(id)?.base.name
}

/// The bytes of a `ccEvMsgData`.
const RECORD: usize = EvMsgData::SIZE;

/// Who says the talk pages' records, by address, as the pages come to them.
fn speakers(v: Volume) -> HashMap<u32, Vec<By>> {
    const WALKING_PC: u32 = 8;
    // The merchants, the breeders and from Mutation on the event's people.
    const BY_SERVER: u32 = 0x1800_1f00;
    let mut by: HashMap<u32, Vec<By>> = HashMap::new();
    let mut say = |list: Vec<u32>, name: Option<&'static str>, asked: &dyn Fn(i32) -> Asked| {
        for (k, va) in (0..).zip(list) {
            let all = by.entry(va).or_default();
            if !all.iter().any(|(n, _)| *n == name) {
                all.push((name, asked(k)));
            }
        }
    };
    let f = fieldui::of(v);
    for (id, name) in (0..).zip(newgame::of(v).chars).map(|(id, c)| (id, c.base.name)).skip(1) {
        // A greeting, then what it has to talk about.
        for list in f.spc_msg_tbl.get(id as usize).into_iter().flat_map(|&at| lists(v, at)) {
            say(list, name, &|k| (-31, 2 * id + k.min(1)));
        }
        for thanks in [f.spc_msg_present10_va, f.spc_msg_present11_va] {
            say(list(v, word(v, thanks + 4 * id as u32)), name, &|k| (-32, 5 * id + k));
        }
    }
    for base in battle::of(v).npcs.iter().map(|n| &n.param.base) {
        let kind = base.kind as u32;
        // The sign's PCs have an administrator's words, which they do not say.
        if kind & WALKING_PC != 0 && !list(v, base.msg).is_empty() {
            continue;
        }
        let group = match usize::try_from(i32::from(base.id) - 141) {
            Ok(k) if kind & (WALKING_PC | BY_SERVER) == 0 => f.voice_groups.get(k).copied().unwrap_or(-1),
            _ => -1,
        };
        for list in lists(v, base.msg) {
            say(list, base.name, &|k| (group, k));
        }
    }
    by
}

/// The records from `at` to the end of the array that has it.
fn list(v: Volume, at: u32) -> Vec<u32> {
    let arrays = talk::of(v).records;
    let before = arrays.partition_point(|a| a.va <= at).checked_sub(1);
    before.map_or(Vec::new(), |i| {
        let all = (arrays[i].va..).step_by(RECORD).take(arrays[i].records.len());
        let from: Vec<u32> = all.skip_while(|&va| va < at).collect();
        if from.first() == Some(&at) { from } else { Vec::new() }
    })
}

/// The word at `at` in a table of pointers and those behind it.
fn words(v: Volume, at: u32) -> &'static [u32] {
    let tables = talk::of(v).pointers;
    let before = tables.partition_point(|t| t.va <= at).checked_sub(1);
    before.and_then(|i| tables[i].words.get((at - tables[i].va) as usize / 4..)).unwrap_or_default()
}

fn word(v: Volume, at: u32) -> u32 {
    words(v, at).first().copied().unwrap_or(0)
}

/// What a character's `msg` leads to: a list of records, or a table of them.
fn lists(v: Volume, at: u32) -> Vec<Vec<u32>> {
    match list(v, at) {
        own if own.is_empty() => words(v, at).iter().map(|&at| list(v, at)).collect(),
        own => vec![own],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(speaker: Option<&str>, text: &str) -> Line {
        let place = "event.1.messages.2".into();
        Line { speaker: speaker.map(Into::into), text: text.into(), voiced: false, place }
    }

    /// A row reads as anyone can read it, and names a recording that any
    /// system can keep.
    #[test]
    fn a_line_is_a_row() {
        let lines = [
            line(Some("#0"), "Press the #Y%5#W, \"now\"\nor never"),
            line(Some("Elf's: Haven"), "Yes"),
            Line { voiced: true, ..line(None, "Yes") },
        ];
        let page = page(&lines);
        let rows: Vec<&str> = page.lines().skip(1).collect();
        let sum = |speaker, text: &str| line_sum(speaker, text);
        let (whole, yes) = ("Press the #Y%5#W, \"now\"\nor never", sum(None, "Yes"));
        assert_eq!(
            rows,
            [
                format!(
                    "Kite.{:08x},line.{:08x},#0,\"Press the %5, \"\"now\"\" or never\",,event.1.messages.2",
                    sum(Some("#0"), whole),
                    sum(None, whole)
                ),
                format!(
                    "Elfs Haven.{:08x},line.{yes:08x},Elf's: Haven,Yes,,event.1.messages.2",
                    sum(Some("Elf's: Haven"), "Yes")
                ),
                format!("line.{yes:08x},line.{yes:08x},,Yes,yes,event.1.messages.2"),
            ]
        );
    }

    /// Every disc's list has the shopkeepers' and the walking PCs' lines
    /// without a voice, most of the story's with one, and no two names alike
    /// for lines that are not.
    #[test]
    fn the_discs_have_lines_with_no_voice() {
        for v in Volume::PLAYED {
            let Some(path) = crate::testing::check_disc(v) else { continue };
            let events = piney_event::official::read_events(&mut crate::open_disc(&path).unwrap()).unwrap();
            let lines = of(v, &events, true).unwrap();
            let sums: HashSet<u32> = lines.iter().map(Line::sum).collect();
            assert_eq!(sums.len(), lines.len(), "{v}: two lines of one name");
            let count = |own: &dyn Fn(&Line) -> bool| {
                let own = lines.iter().filter(|l| own(l));
                own.fold((0, 0), |(y, n), l| if l.voiced { (y + 1, n) } else { (y, n + 1) })
            };
            let voiced = |from: &str| count(&|l| l.place.starts_with(from));
            // The side events' texts (150 on) are on Vol. 1 already, with no
            // voices yet, so they are counted apart.
            let side = |l: &Line| {
                let number = l.place.strip_prefix("event.").and_then(|p| p.split('.').next()?.parse().ok());
                number.map(|n: u32| n % 100 >= 50 && n >= 150)
            };
            let named = |name: &str| lines.iter().filter(|l| l.speaker.as_deref() == Some(name) && !l.voiced).count();
            let shop = v.region().pick("Weapon Shop", "\u{6b66}\u{5668}\u{5c4b}");
            let (story, sides) = (count(&|l| side(l) == Some(false)), count(&|l| side(l) == Some(true)));
            let (talk, party) = (voiced("talk."), voiced("party_chat."));
            let nobodys = lines.iter().filter(|l| l.speaker.is_none()).count();
            eprintln!(
                "{v}: story {story:?} side {sides:?} talk {talk:?} party {party:?} {shop} {} nobody's {nobodys}",
                named(shop)
            );
            assert!(story.0 > 4 * story.1, "{v}: {story:?}");
            assert!(talk.1 > 200 && party.0 == 0 && party.1 > 900, "{v}: {talk:?} {party:?}");
            assert!(named(shop) >= 3, "{v}: {}", named(shop));
        }
    }
}
