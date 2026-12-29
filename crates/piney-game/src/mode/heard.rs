//! Not the game's: what people say, told to the rules and to the recordings
//! mods have for lines (docs/port/voices.md), and the rules' sounds where
//! there is no place for one to come from.

use piney_data::sound::voice::Choice;
use piney_data::tables::{sjis, voice};
use piney_data::volume::Volume;
use piney_data::words::{line_sum, on_the_disc};
use piney_desktop::SaveState;
use piney_desktop::event::message::Said;
use piney_event::text;
use piney_rules::hook::LineSaid;
use piney_rules::sound::{Cry, Sound, Source};
use piney_rules::{Book, Hook, HookKind};
use piney_sound::brought::{Order, Sides, Voice};

use crate::mode::Event;

/// What of the save picks a voice line: the Voiceover option
/// ([`crate::mode::voice_english`]), Parody Mode, and `talkNum` by `charTbl`
/// row (0-17 in `ccSaveData`, 18-20 in the extension).
pub fn voice_choice(state: &SaveState) -> Choice {
    let save = &state.save;
    Choice {
        english: crate::mode::voice_english(save, state.voice),
        parody: save.u8(piney_data::save::offset::PARODY_FLAG) != 0,
        talk_num: std::array::from_fn(|id| save.u8(piney_data::save::by_id::talk_num(id)) as i8),
    }
}

/// Whether the game has a voice for one of the lines `events` ask for.
pub fn voiced(volume: Volume, state: &SaveState, events: &[Event]) -> bool {
    let is_line = |event, msg| voice::of(volume).pick(event, msg, &voice_choice(state)).is_some_and(|p| p.is_line());
    events.iter().any(|e| matches!(*e, Event::Voice { event, msg } if is_line(event, msg)))
}

/// A line as it is said: the game has a voice for it, or not, and it is in a
/// balloon, or in the window.
#[derive(Clone, Copy)]
pub struct How {
    pub voiced: bool,
    pub balloon: bool,
}

/// The game's bytes as they are read.
pub(crate) fn read(bytes: &[u8]) -> String {
    text::read(bytes).unwrap_or_else(|| sjis::decode(bytes))
}

/// `said` told to the rules; what a recording of it goes by, its speaker's
/// before one for whoever says it. The log names both, so that a mod's author
/// can learn what they hear.
pub fn told(state: &mut SaveState, volume: Volume, said: &Said, How { voiced, balloon }: How) -> [u32; 2] {
    let text = read(&said.text);
    let speaker = said.name.as_deref().map(read);
    // Independently of mod subscriptions, observe the same resolved text.
    crate::deck::journal::said(speaker.as_deref(), &text, balloon);
    let row = said.row.as_deref().map_or_else(|| text.clone(), read);
    let (own, name) = (on_the_disc(volume, row), speaker.clone().map(|s| on_the_disc(volume, s)));
    let sums = [line_sum(name.as_deref(), &own), line_sum(None, &own)];
    let by = name.as_deref().unwrap_or("nobody");
    let has = if voiced { " (the game has a voice for it)" } else { "" };
    tracing::debug!("line {:08x}, whoever says it {:08x}: {by}: {own:?}{has}", sums[0], sums[1]);
    if state.rules.listening(HookKind::LineSaid) {
        let line = format!("{:08x}", sums[0]);
        let hook = Hook::LineSaid(LineSaid { speaker, text, line, voiced, balloon });
        state.rules.tell(volume, &hook, &mut state.save);
    }
    sums
}

/// The recording of a line, if a mod has one, in the window's place.
pub fn in_the_window(sums: [u32; 2]) -> Event {
    Event::Brought(Order::Voice { what: Voice::Line(sums), sides: [256; 2], window: true })
}

/// How the recording `name` of a rule's is played once, so loud on each side.
pub fn once(name: &str, sound: &Sound, sides: Sides) -> Event {
    Event::Brought(match sound.voice {
        true => Order::Voice { what: Voice::Named(name.into()), sides, window: sound.from.is_none() },
        false => Order::Once(name.into(), sides),
    })
}

/// As loud as `sound` is from nowhere, on both sides.
pub fn everywhere(sound: &Sound) -> Sides {
    [(sound.volume as f32 * 2.56).round() as u16; 2]
}

/// What rules want heard once where there is no place: all that comes from
/// nowhere.
pub fn cries(rules: &mut Book, events: &mut Vec<Event>) {
    for cry in rules.take_cries() {
        match cry {
            Cry::Play(_, sound) if sound.from.is_none() => events.extend(match &sound.what {
                Source::Own(name) => Some(once(name, &sound, everywhere(&sound))),
                &Source::Game(n) => usize::try_from(n).is_ok().then_some(Event::Se(n)),
            }),
            Cry::Play(..) => {}
            Cry::Stop(name) => events.push(Event::Brought(Order::Stop(name))),
        }
    }
}
