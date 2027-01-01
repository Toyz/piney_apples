//! The port's book of the rules: the switches and settings as the session
//! last gave them, and each rule's state by id. It lives in the save state
//! (`piney_desktop::SaveState`), so save states, their files and the
//! rewind keep it with the game; its saved part goes in the slot's sidecar
//! ([`crate::sidecar`]).

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use piney_data::area::AreaTables;
use piney_data::edits;
use piney_data::save::{Class, GOLD_MAX, KEY_ITEMS, Rows, SaveData, Stat, bag, by_id, offset};
use piney_data::store::Table;
use piney_data::volume::Volume;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::action::{Action, Note, Way};
use crate::air::Air;
use crate::carry::{self, Limit, Room};
use crate::chance::Dice;
use crate::harm::{Pace, Share};
use crate::haven::Beside;
use crate::healing;
use crate::hook::{
    Button, Carried, Hook, HookKind, Idol, MenuAnswered, MenuOpened, PartyOrder, Place, SettingsChanged, SignalSent,
    SpotEntered, SpotLeft,
};
use crate::mail::{self, MailId, MailText, PORT_SLOTS, PortMail};
use crate::menu::{Added, Asked, List, Page, Row};
use crate::put::{Circle, Errand, Met, Point, Put, Stand};
use crate::ranch::{Herd, Ranch};
use crate::scenery::Landmark;
use crate::sign::{Hands, Shown};
use crate::sound::{Cry, Sound, Source, Tune};
use crate::town_map::TownMap;
use crate::walkers::Walkers;
use crate::{Config, Cx, Others, Rule, Value, sidecar};

/// [`Action::ListArea`]: story area `n` listed as the scripts' `gate_add`
/// does it, unless it is already.
fn list_area(volume: Volume, n: i32, save: &mut SaveData) {
    let tables = AreaTables::of(volume);
    let Some(area) = tables.addressed(n) else { return };
    let (Ok(server), Ok(code)) = (usize::try_from(area.server), i16::try_from(n)) else { return };
    if !save.listed_areas(server).any(|l| l == code) {
        save.set_gate_list(area.server, code);
        let words = tables.word_ids(area).into_iter().flatten().filter_map(|w| usize::try_from(w).ok());
        words.for_each(|w| save.set_word(w, true));
    }
}

/// [`Action::GiveItem`] and [`Action::TakeItem`], by the game's own hands.
/// An item the disc does not have is dropped as the bag is put in order; a key
/// item's number has no such check, and is held to the list's length here.
fn hand(volume: Volume, save: &mut SaveData, member: i32, item: Carried, give: bool) {
    let Carried { cat, id, count } = item;
    let there = usize::try_from(member).is_ok_and(|m| m < volume.characters());
    let listed = cat != bag::IMPORTANT || (0..KEY_ITEMS as i32).contains(&id);
    if !there || !listed || id < 0 || count < 1 {
        return;
    }
    if give {
        bag::add_item(save, &bag::category_order(volume), member, cat, id, count);
    } else if bag::get_item_num(save, member, cat, id) >= count {
        bag::del_item(save, member, cat, id, count);
    }
}

/// A value as JSON text: a rule's state, whatever its shape (a host
/// outside Rust hands JSON in and out). `null` is nothing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Json(String);

impl Default for Json {
    fn default() -> Self {
        Json("null".into())
    }
}

impl From<&serde_json::Value> for Json {
    fn from(v: &serde_json::Value) -> Json {
        Json(v.to_string())
    }
}

impl Json {
    pub fn is_null(&self) -> bool {
        self.0 == "null"
    }

    /// The value as `T`; T's default for nothing (or text that is not a
    /// `T`, said in the log).
    pub fn get<T: DeserializeOwned + Default>(&self) -> T {
        if self.is_null() {
            return T::default();
        }
        serde_json::from_str(&self.0).unwrap_or_else(|e| {
            tracing::warn!("a rule's state is not what it reads: {e}");
            T::default()
        })
    }

    pub fn set<T: Serialize>(&mut self, v: &T) {
        self.0 = serde_json::to_string(v).expect("plain data");
    }

    pub fn text(&self) -> &str {
        &self.0
    }

    pub(crate) fn value(&self) -> serde_json::Value {
        serde_json::from_str(&self.0).unwrap_or_default()
    }

    pub(crate) fn of_value(v: &serde_json::Value) -> Json {
        Json(v.to_string())
    }

    /// Whether it names an area by three `words` with one of those `moved`.
    pub(crate) fn has_any(&self, moved: &BTreeMap<i32, i32>) -> bool {
        let as_it_is = Json::of_value(&self.value());
        let mut other = as_it_is.clone();
        other.move_words(moved);
        other != as_it_is
    }

    /// Whatever area it names by its three `words`, by the numbers they have
    /// now.
    fn move_words(&mut self, moved: &BTreeMap<i32, i32>) {
        fn below(value: &mut serde_json::Value, moved: &BTreeMap<i32, i32>) {
            match value {
                serde_json::Value::Array(all) => all.iter_mut().for_each(|v| below(v, moved)),
                serde_json::Value::Object(all) => all.iter_mut().for_each(|(key, v)| match v.as_array_mut() {
                    Some(words) if key == "words" && words.len() == 3 => {
                        for word in words {
                            let now = word.as_i64().and_then(|n| moved.get(&i32::try_from(n).ok()?));
                            *word = now.map_or_else(|| word.take(), |&now| now.into());
                        }
                    }
                    _ => below(v, moved),
                }),
                _ => {}
            }
        }
        if !moved.is_empty() && !self.is_null() {
            let mut value = self.value();
            below(&mut value, moved);
            *self = Json::of_value(&value);
        }
    }
}

/// A rule's state: what it keeps with the save (the sidecar), what it
/// keeps only while the game runs (save states and the rewind take it, a
/// save does not, a load clears it), and the mails it has delivered.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    saved: Json,
    run: Json,
    mails: Vec<PortMail>,
    /// What lives on its ranches, by its names for them.
    herds: BTreeMap<String, Herd>,
    /// Kept as `run` is.
    pub dice: Dice,
}

impl State {
    pub fn saved<T: DeserializeOwned + Default>(&self) -> T {
        self.saved.get()
    }

    pub fn set_saved<T: Serialize>(&mut self, v: &T) {
        self.saved.set(v);
    }

    pub fn run<T: DeserializeOwned + Default>(&self) -> T {
        self.run.get()
    }

    /// What it has under way; a value that writes as `null` (None) is
    /// nothing, and the rule is no longer [`State::running`].
    pub fn set_run<T: Serialize>(&mut self, v: &T) {
        self.run.set(v);
    }

    /// Something under way: it hears its hooks even while off.
    pub fn running(&self) -> bool {
        !self.run.is_null()
    }

    /// The slot its mail `key` has.
    pub fn mail_slot(&self, key: &str) -> Option<u16> {
        self.mails.iter().find(|m| m.key == key).map(|m| m.slot)
    }

    pub fn mails(&self) -> &[PortMail] {
        &self.mails
    }

    fn is_empty(&self) -> bool {
        self.saved.is_null() && self.mails.is_empty() && self.herds.is_empty()
    }

    /// What it keeps with the save and what only while the game runs.
    pub(crate) fn values(&self) -> (Json, Json, Dice) {
        (self.saved.clone(), self.run.clone(), self.dice)
    }

    pub(crate) fn kept(&self) -> (&Json, &[PortMail], &BTreeMap<String, Herd>) {
        (&self.saved, &self.mails, &self.herds)
    }

    /// What it keeps with the save, by the numbers the keywords `moved` have
    /// now.
    pub(crate) fn move_words(&mut self, moved: &BTreeMap<i32, i32>) {
        self.saved.move_words(moved);
    }

    pub(crate) fn of_kept(saved: Json, mails: Vec<PortMail>, herds: BTreeMap<String, Herd>) -> State {
        State { saved, mails, herds, ..State::default() }
    }
}

/// An older port's data a load found, offered to every rule's
/// [`Rule::migrate`]: 0.1.13's `dhdataNN.nocheese` (its dungeons, the
/// format it wrote) and the port's slots the save uses that no rule has.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Legacy {
    pub no_cheese: Option<serde_json::Value>,
    pub unclaimed: Vec<u16>,
}

/// The switches, the settings and every rule's state.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Book {
    config: Config,
    /// The settings each rule has been told it has
    /// ([`crate::hook::SettingsChanged`]).
    settings: BTreeMap<String, BTreeMap<String, Value>>,
    states: BTreeMap<String, State>,
    notes: Vec<Note>,
    lead: Lead,
    /// What is to be done to the party and to the foes, and not taken yet.
    deeds: Vec<Deed>,
    /// Those kept from harm, and the rule that asked for it.
    unharmed: BTreeMap<i32, String>,
    /// Those who move by a set of a mod's, by the rule that asked for it.
    moves: BTreeMap<i32, (String, String)>,
    /// Those who are to be of another class, and with which weapon
    /// ([`Action::SetClass`]).
    classes: BTreeMap<i32, (Class, Option<i32>)>,
    /// How much harm is done, and the rule that has it so.
    shares: Vec<(String, Share)>,
    /// How much healing, likewise.
    healing: Vec<(String, healing::Share)>,
    paces: Vec<(String, Pace)>,
    /// How much of an item anyone can carry, and the rule that says so.
    limits: Vec<(String, Limit)>,
    /// The air of the place, and the rule that asked for it.
    air: Option<(String, Air)>,
    /// The town's map, likewise.
    town_map: Option<(String, Box<TownMap>)>,
    /// Its music, likewise.
    tune: Option<(String, Tune)>,
    /// What of its [`Book::scenery`] is not there, and the rule that asked.
    cleared: BTreeMap<usize, String>,
    /// What is heard there again and again, and which rule wants it.
    lasting: Vec<(String, Sound)>,
    cries: Vec<Cry>,
    /// What the buttons are shown as, and the rule that asked for each.
    signs: BTreeMap<Button, (String, Shown)>,
    way: Option<Way>,
    /// Rule lines for the switches, not taken yet.
    lines: Vec<String>,
    /// What goes into characters' records with the next frame.
    gains: Vec<Gain>,
    /// The menus asked for that have not come up yet, the first first.
    menus: VecDeque<Asked>,
    /// The orders to the party that have not been given yet, likewise, and
    /// the rule each is of.
    orders: VecDeque<(String, PartyOrder)>,
    /// The rows given at the [`MenuOpened`] under way.
    rows: Vec<Added>,
    /// What is to be put in the world, and the rule that asked for it.
    puts: Vec<(String, Put)>,
    /// What the people of a rule's own are to do.
    sent: Vec<Sent>,
    /// Who is to walk about the town, likewise.
    walkers: Option<(String, Walkers)>,
    /// The ranch that is to be in the town, likewise.
    ranch: Option<(String, Ranch)>,
    /// The word the rules have sent, told on before the hook is over.
    #[serde(skip)]
    signals: VecDeque<SignalSent>,
    /// The frames since power-on, told each frame.
    pub frame: u32,
    /// Who is in the party, told each frame in The World.
    pub party: Vec<i32>,
    /// Where they stand, told each frame of play.
    pub stands: Vec<Stand>,
    /// Where the people of the rules' own do, told as often.
    pub people: Vec<Met>,
    /// Where the party is, told as often.
    pub place: Option<Place>,
    /// Where the field's dungeon is, likewise.
    pub entrance: Option<Point>,
    /// The dungeon's statue, as often, and before a room of it is told of.
    pub idol: Option<Idol>,
    /// What the game has standing in the field, told once it is played in.
    #[serde(skip)]
    pub scenery: Arc<[Landmark]>,
    /// The circles the player is told of.
    circles: Vec<Circle>,
    /// What Elf's Haven keeps past the save's own places.
    pub beside: Beside,
    /// What the save has of rows whose mod is not there.
    gone: Rows,
}

/// Who the rules have the pad drive ([`Action::Lead`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Lead {
    /// Asked for and not taken yet: the character's number.
    asked: Option<i32>,
    /// The rule that last asked for another than Kite.
    by: Option<String>,
}

/// The hook whose actions are carried out.
struct Doing<'a> {
    volume: Volume,
    kind: HookKind,
    save: &'a mut SaveData,
    /// What is left for the hook's point.
    out: Vec<Action>,
}

/// Something a rule has done to the party, by the character's number, or to
/// the foes ([`Action`] has the same names).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deed {
    Heal { member: i32, hp: i32, sp: i32 },
    Revive(i32),
    Join(i32),
    Part(i32),
    HarmFoes(i32),
    BreakProtects,
}

/// An errand ([`Action::Send`]) and the rule whose person it is for.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sent {
    pub by: String,
    pub who: String,
    pub errand: Errand,
}

/// A change of a character's record a rule asked for. A frame of The World
/// works on records of its own and writes them back at its end, so it waits
/// for the next one's beginning ([`Book::settle`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Gain {
    Gold(i32),
    Stat { member: usize, stat: Stat, by: i32 },
    Experience { member: usize, by: i32 },
    Infection(i32),
}

/// The lines kept for the side of the screen while nothing draws them.
const NOTES: usize = 5;
/// The menus that wait.
const MENUS: usize = 8;
/// The orders to the party that wait to be given.
const ORDERS: usize = 8;
/// The things put in one frame.
const PUTS: usize = 32;
/// The words the rules may send each other over one hook.
const SIGNALS: usize = 32;

impl Book {
    /// The switches and settings the session holds, taken each frame.
    pub fn configure(&mut self, config: &Config) {
        if self.config != *config {
            self.config = config.clone();
            self.drop_those_off();
        }
    }

    /// Other rules may be in the registry, and those that are on are told of
    /// their settings anew.
    pub fn rules_replaced(&mut self) {
        self.settings.clear();
        self.drop_those_off();
    }

    /// What holds for a rule that is not on any more goes.
    fn drop_those_off(&mut self) {
        let on = |id: &String| crate::find(id).is_some_and(|r| self.config.is_on(r.manifest()));
        if self.lead.by.take_if(|id| !on(id)).is_some() {
            self.lead.asked = Some(0);
        }
        self.menus.retain(|m| on(&m.by));
        self.orders.retain(|(by, _)| on(by));
        self.unharmed.retain(|_, by| on(by));
        self.moves.retain(|_, (by, _)| on(by));
        self.shares.retain(|(by, _)| on(by));
        self.healing.retain(|(by, _)| on(by));
        self.paces.retain(|(by, _)| on(by));
        self.limits.retain(|(by, _)| on(by));
        self.settings.retain(|id, _| on(id));
        self.air.take_if(|(by, _)| !on(by));
        self.town_map.take_if(|(by, _)| !on(by));
        self.tune.take_if(|(by, _)| !on(by));
        self.cleared.retain(|_, by| on(by));
        self.lasting.retain(|(by, _)| on(by));
        self.signs.retain(|_, (by, _)| on(by));
    }

    /// The gold and the lasting numbers the rules have given since the last
    /// call, put into the save: before each frame, wherever the game is.
    pub fn settle(&mut self, save: &mut SaveData) {
        for gain in self.gains.drain(..) {
            match gain {
                Gain::Gold(n) => {
                    let at = by_id::spc_param(0) + offset::SPC_GOLD;
                    save.set_i32(at, save.i32(at).saturating_add(n).clamp(0, GOLD_MAX));
                }
                Gain::Stat { member, stat, by } => save.raise(member, stat, by),
                Gain::Experience { member, by } => {
                    let at = by_id::spc_param(member) + offset::SPC_EXPERIENCE;
                    let now = i32::from(save.i16(at)).saturating_add(by);
                    save.set_i16(at, now.clamp(0, i32::from(i16::MAX)) as i16);
                }
                Gain::Infection(n) => save.set_i16(offset::EROSION, n.clamp(0, 100) as i16),
            }
        }
    }

    /// The rules told of their settings where those are not the ones they were
    /// told of before: each frame, after [`Book::configure`].
    pub fn tell_settings(&mut self, volume: Volume, save: &mut SaveData) {
        let on: Vec<_> =
            self.reached(HookKind::SettingsChanged).map(|r| r.manifest()).filter(|m| self.config.is_on(m)).collect();
        for m in on {
            let now: BTreeMap<_, _> =
                m.settings.iter().map(|s| (s.name.to_string(), self.config.value(m, s))).collect();
            if self.settings.get(m.id) != Some(&now) {
                let first = self.settings.insert(m.id.to_string(), now).is_none();
                self.tell_one(volume, m.id, &Hook::SettingsChanged(SettingsChanged { first }), save);
            }
        }
    }

    /// Whom the rules want under the pad since the last call, by the
    /// character's number.
    pub fn take_lead(&mut self) -> Option<i32> {
        self.lead.asked.take()
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    pub fn state(&self, id: &str) -> Option<&State> {
        self.states.get(id)
    }

    /// Rule `id`'s state, begun empty.
    pub fn state_mut(&mut self, id: &str) -> &mut State {
        self.states.entry(id.to_string()).or_default()
    }

    /// The rules a hook of `kind` reaches: on, or with something under way.
    fn reached(&self, kind: HookKind) -> impl Iterator<Item = &'static dyn Rule> + '_ {
        crate::all().into_iter().filter(move |r| {
            let m = r.manifest();
            m.hooks.contains(&kind) && (self.config.is_on(m) || self.states.get(m.id).is_some_and(State::running))
        })
    }

    /// The rules a hook of `kind` reaches, by their names, with what each keeps.
    pub fn hearing(&self, kind: HookKind) -> impl Iterator<Item = (&'static str, Option<&State>)> {
        self.reached(kind).map(|r| r.manifest().id).map(|id| (id, self.states.get(id)))
    }

    /// Whether a hook of `kind` reaches any rule: when none, the hook's
    /// point need not build its view.
    pub fn listening(&self, kind: HookKind) -> bool {
        self.reached(kind).next().is_some()
    }

    /// What the rules have asked to be done since the last call, in order.
    pub fn take_deeds(&mut self) -> Vec<Deed> {
        std::mem::take(&mut self.deeds)
    }

    /// Whether character `member` is kept from harm ([`Action::Unharmed`]).
    pub fn is_unharmed(&self, member: i32) -> bool {
        self.unharmed.contains_key(&member)
    }

    /// The set of movements character `member` goes by ([`Action::MoveAs`]).
    pub fn moves_as(&self, member: i32) -> Option<&str> {
        self.moves.get(&member).map(|(_, set)| set.as_str())
    }

    /// Those the rules have of another class since the last call, each with the
    /// weapon asked for.
    pub fn take_classes(&mut self) -> BTreeMap<i32, (Class, Option<i32>)> {
        std::mem::take(&mut self.classes)
    }

    /// How much harm the rules have done ([`Action::ScaleHarm`]).
    pub fn shares(&self) -> impl Iterator<Item = &Share> {
        self.shares.iter().map(|(_, share)| share)
    }

    /// How much healing ([`Action::ScaleHealing`]).
    pub fn healing(&self) -> impl Iterator<Item = &healing::Share> {
        self.healing.iter().map(|(_, share)| share)
    }

    /// How fast attacks are swung ([`Action::ScalePace`]).
    pub fn paces(&self) -> impl Iterator<Item = &Pace> {
        self.paces.iter().map(|(_, pace)| pace)
    }

    /// The room `member` has for item `id` of `cat`: the game's own, or less
    /// where the rules say so ([`Action::CarryLimit`]).
    pub fn room_for(&self, save: &SaveData, member: i32, cat: i32, id: i32) -> Room {
        carry::room(&self.limits, save, (member, cat, id))
    }

    /// The place's air as a rule has it ([`Action::Air`]); the default is the
    /// game's own.
    pub fn air(&self) -> Air {
        self.air.as_ref().map_or_else(Air::default, |(_, air)| *air)
    }

    /// The town's map as a rule has it ([`Action::TownMap`]), if one does.
    pub fn town_map(&self) -> Option<&TownMap> {
        self.town_map.as_ref().map(|(_, map)| &**map)
    }

    /// The numbers of the scenery the rules have cleared away
    /// ([`Action::ClearScenery`]), in order.
    pub fn cleared(&self) -> impl Iterator<Item = usize> + '_ {
        self.cleared.keys().copied()
    }

    /// The place's music as a rule has it ([`Action::PlayMusic`]).
    pub fn tune(&self) -> Tune {
        self.tune.as_ref().map_or_else(Tune::default, |(_, tune)| tune.clone())
    }

    /// What a rule has `button` shown as with the player's controls as they
    /// are ([`Action::ShowButton`]); None for the game's own sign.
    pub fn sign(&self, button: Button, hands: &Hands) -> Option<&Shown> {
        let (_, shown) = self.signs.get(&button)?;
        shown.with.is_none_or(|with| with == hands.used).then_some(shown)
    }

    /// The sounds that go on and on, each with its rule.
    pub fn lasting(&self) -> &[(String, Sound)] {
        &self.lasting
    }

    /// The others the rules have asked for since the last call.
    pub fn take_cries(&mut self) -> Vec<Cry> {
        std::mem::take(&mut self.cries)
    }

    /// `sound` of rule `by`'s in the place of the one of its name.
    fn sound(&mut self, by: &str, sound: Sound) {
        if !sound.loops {
            self.cries.push(Cry::Play(by.to_string(), sound));
            return;
        }
        self.lasting.retain(|(_, s)| s.what != sound.what);
        self.lasting.push((by.to_string(), sound));
    }

    fn hush(&mut self, name: String) {
        self.lasting.retain(|(_, s)| !matches!(&s.what, Source::Own(n) if *n == name));
        self.cries.push(Cry::Stop(name));
    }

    /// Where the rules want the party since the last call.
    pub fn take_way(&mut self) -> Option<Way> {
        self.way.take()
    }

    /// The rule lines the rules have asked for since the last call
    /// ([`Config::apply_line`]).
    pub fn take_lines(&mut self) -> Vec<String> {
        std::mem::take(&mut self.lines)
    }

    /// Another room of the floor: nobody stands anywhere until it is played
    /// in, what was still to be put there is not, and what is heard from
    /// somewhere stays behind.
    pub fn next_room(&mut self) {
        self.puts.clear();
        self.sent.clear();
        self.walkers = None;
        self.ranch = None;
        self.stands.clear();
        self.people.clear();
        self.place = None;
        self.entrance = None;
        self.idol = None;
        self.scenery = Arc::default();
        self.circles.clear();
        self.lasting.retain(|(_, sound)| sound.from.is_none());
        self.cries.clear();
        self.way = None;
    }

    /// The place is left, and with its last room all that the rules have made
    /// of it.
    pub fn nowhere(&mut self) {
        self.next_room();
        self.air = None;
        self.town_map = None;
        self.tune = None;
        self.cleared.clear();
        self.lasting.clear();
    }

    /// What the rules have asked to be put in the world since the last call,
    /// each with the rule that asked.
    pub fn take_puts(&mut self) -> Vec<(String, Put)> {
        std::mem::take(&mut self.puts)
    }

    /// Where the rules have sent people of their own since the last call.
    pub fn take_sent(&mut self) -> Vec<Sent> {
        std::mem::take(&mut self.sent)
    }

    /// Who the rules have walk about the town since the last call, with the
    /// rule that asked last.
    pub fn take_walkers(&mut self) -> Option<(String, Walkers)> {
        self.walkers.take()
    }

    /// The ranch the rules have asked for since the last call, with the rule
    /// that asked last.
    pub fn take_ranch(&mut self) -> Option<(String, Ranch)> {
        self.ranch.take()
    }

    /// What lives on the ranch rule `id` calls `who`.
    pub fn herd(&self, id: &str, who: &str) -> Option<&Herd> {
        self.state(id)?.herds.get(who)
    }

    pub fn keep_herd(&mut self, id: &str, who: &str, herd: Herd) {
        self.state_mut(id).herds.insert(who.to_string(), herd);
    }

    /// The grown Grunties of the rules' ranches the Flute calls on `server`, by
    /// their kinds.
    pub fn grown_on(&self, server: i32) -> impl Iterator<Item = i32> {
        let on = self.states.iter().filter(|(id, _)| self.is_on(id));
        on.flat_map(|(_, s)| s.herds.values()).filter(move |h| h.server == server).flat_map(|h| h.kinds())
    }

    /// The circle rule `by` calls `who`.
    pub fn circle(&self, by: &str, who: &str) -> Option<&Circle> {
        self.circles.iter().find(|c| (&c.by[..], &c.who[..]) == (by, who))
    }

    /// A circle of a rule's, in the place of the one of that name.
    pub fn draw_circle(&mut self, circle: Circle) {
        self.drop_circle(&circle.by, &circle.who);
        self.circles.push(circle);
    }

    /// The circle `by` calls `who` gone.
    pub fn drop_circle(&mut self, by: &str, who: &str) {
        self.circles.retain(|c| (&c.by[..], &c.who[..]) != (by, who));
    }

    /// The player is somewhere, `way` from there to a point: told to the
    /// rules whose circles they have come into or left. One round a person
    /// goes with them.
    pub fn tread(&mut self, volume: Volume, way: impl Fn(Point) -> Point, at: Option<Place>, save: &mut SaveData) {
        let config = &self.config;
        self.circles.retain(|c| crate::find(&c.by).is_some_and(|r| config.is_on(r.manifest())));
        let mut crossed = Vec::new();
        for c in &mut self.circles {
            let person = self.people.iter().find(|p| (&p.rule, &p.who) == (&c.by, &c.who));
            c.at = person.map_or(c.at, |p| p.at);
            if c.inside != c.reaches(way(c.at)) {
                c.inside = !c.inside;
                crossed.push(c.clone());
            }
        }
        for Circle { by, who, inside, .. } in crossed {
            let hook =
                if inside { Hook::SpotEntered(SpotEntered { who, at }) } else { Hook::SpotLeft(SpotLeft { who, at }) };
            self.tell_one(volume, &by, &hook, save);
        }
    }

    /// Whether a menu waits.
    pub fn asks(&self) -> bool {
        !self.menus.is_empty()
    }

    /// The rules' next menu, out of those that wait.
    pub fn take_menu(&mut self) -> Option<Asked> {
        self.menus.pop_front()
    }

    /// The rules' next order to the party.
    pub fn take_order(&mut self) -> Option<PartyOrder> {
        self.orders.pop_front().map(|(_, order)| order)
    }

    /// Whether one of them needs no more than a window: the pages for goods are
    /// The World's.
    pub fn has_list(&self) -> bool {
        self.menus.iter().any(|m| m.menu.page == Page::Rows)
    }

    /// The next of those.
    pub fn take_list(&mut self) -> Option<Asked> {
        let at = self.menus.iter().position(|m| m.menu.page == Page::Rows)?;
        self.menus.remove(at)
    }

    /// A menu that waits to come up, in the place of its rule's other of its
    /// name.
    pub fn ask(&mut self, asked: Asked) {
        let named = !asked.menu.name.is_empty();
        let same = |m: &&mut Asked| named && (&m.by, &m.menu.name) == (&asked.by, &asked.menu.name);
        if let Some(waiting) = self.menus.iter_mut().find(same) {
            *waiting = asked;
        } else if self.menus.len() < MENUS {
            self.menus.push_back(asked);
        } else {
            tracing::warn!("rule {}: {MENUS} menus wait already, and {} is not asked", asked.by, asked.menu.name);
        }
    }

    /// `list` comes up: the rows the rules put in it.
    pub fn rows(&mut self, volume: Volume, list: List, at: Option<Place>, save: &mut SaveData) -> Vec<Added> {
        self.tell(volume, &Hook::MenuOpened(MenuOpened { menu: list.name().into(), at }), save);
        std::mem::take(&mut self.rows)
    }

    /// The menu `asked` comes up: the rows its rule has for it only now.
    pub fn rows_of(&mut self, volume: Volume, asked: &Asked, at: Option<Place>, save: &mut SaveData) -> Vec<Row> {
        let hook = Hook::MenuOpened(MenuOpened { menu: asked.menu.name.clone(), at });
        self.tell_one(volume, &asked.by, &hook, save);
        std::mem::take(&mut self.rows).into_iter().map(|a| a.row).collect()
    }

    /// The player's answer to `menu`, told to the rule `by` whose it is, or
    /// whose row was chosen: null for back. A menu with no name is not told of.
    pub fn answer(&mut self, volume: Volume, by: &str, answer: MenuAnswered, save: &mut SaveData) {
        if !answer.menu.is_empty() {
            self.tell_one(volume, by, &Hook::MenuAnswered(answer), save);
        }
    }

    /// Whether rule `id` is there and on.
    pub fn is_on(&self, id: &str) -> bool {
        crate::find(id).is_some_and(|r| self.config.is_on(r.manifest()))
    }

    /// A hook for the rule `by` alone, whose point takes no action itself.
    fn tell_one(&mut self, volume: Volume, by: &str, hook: &Hook, save: &mut SaveData) {
        let whose = self.reached(hook.kind()).filter(|r| r.manifest().id == by).collect();
        for a in self.told(whose, volume, hook, save) {
            tracing::warn!("{a:?} is not taken at {:?}", hook.kind());
        }
    }

    /// Whether a line of theirs waits to be shown.
    pub fn has_notes(&self) -> bool {
        !self.notes.is_empty()
    }

    /// The lines the rules have written since the last call, oldest first.
    pub fn take_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    /// A line for the side of the screen. The oldest goes when none has been
    /// taken for a while.
    pub fn write(&mut self, note: Note) {
        if self.notes.len() == NOTES {
            self.notes.remove(0);
        }
        self.notes.push(note);
    }

    /// The hook told to each rule it reaches, in the registry's order. The
    /// mail actions are carried out on `save` here and the notes kept; the
    /// rest are handed back for the hook's point. No rule reached, nothing
    /// changes.
    pub fn hook(&mut self, volume: Volume, hook: &Hook, save: &mut SaveData) -> Vec<Action> {
        let rules = self.reached(hook.kind()).collect();
        self.told(rules, volume, hook, save)
    }

    /// Told to `rules`, and the word they send told on. What is left for the
    /// hook's point is handed back.
    fn told(&mut self, rules: Vec<&'static dyn Rule>, volume: Volume, hook: &Hook, save: &mut SaveData) -> Vec<Action> {
        let out = self.told_to(rules, volume, hook, save);
        let mut sent = 0;
        while let Some(signal) = self.signals.pop_front() {
            sent += 1;
            if sent > SIGNALS {
                tracing::warn!(
                    "rule {}: {} is not sent, after {SIGNALS} signals at one hook",
                    signal.from,
                    signal.name
                );
                self.signals.clear();
                break;
            }
            let listening = self.reached(HookKind::SignalSent).filter(|r| r.manifest().id != signal.from).collect();
            for a in self.told_to(listening, volume, &Hook::SignalSent(signal), save) {
                tracing::warn!("{a:?} is not taken at {:?}", HookKind::SignalSent);
            }
        }
        out
    }

    fn told_to(
        &mut self,
        rules: Vec<&'static dyn Rule>,
        volume: Volume,
        hook: &Hook,
        save: &mut SaveData,
    ) -> Vec<Action> {
        if rules.is_empty() {
            return Vec::new();
        }
        let offering: Vec<_> =
            crate::all().into_iter().filter(|r| !r.offers().is_empty()).map(|r| r.manifest().id).collect();
        let mut doing = Doing { volume, kind: hook.kind(), save, out: Vec::new() };
        for rule in rules {
            let m = rule.manifest();
            let states = offering.iter().filter_map(|&id| Some((id.to_string(), self.states.get(id)?.clone())));
            let others = Arc::new(Others::of(m.id, states.collect()));
            let mut state = self.states.remove(m.id).unwrap_or_default();
            let cx = Cx {
                volume,
                on: self.config.is_on(m),
                save: doing.save,
                frame: self.frame,
                party: &self.party,
                stands: &self.stands,
                people: &self.people,
                place: self.place,
                entrance: self.entrance,
                idol: self.idol,
                scenery: &self.scenery,
                limits: &self.limits,
                others: &others,
                manifest: m,
                config: &self.config,
            };
            let actions = rule.hook(&cx, hook, &mut state);
            self.states.insert(m.id.to_string(), state);
            actions.into_iter().for_each(|a| self.act(m.id, a, &mut doing));
        }
        doing.out
    }

    /// `rule`'s action carried out, or left for the hook's point.
    fn act(&mut self, rule: &str, a: Action, doing: &mut Doing<'_>) {
        let volume = doing.volume;
        let known = |member: i32| usize::try_from(member).ok().filter(|&m| m < volume.characters());
        match self.own_action((volume, rule), a.signed(rule), doing.save) {
            Some(Action::As { rule: called, saved, run, dice, does }) => {
                let state = self.state_mut(&called);
                (state.saved, state.run, state.dice) = (saved, run, dice);
                does.into_iter().for_each(|a| self.act(&called, a, doing));
            }
            Some(Action::Signal { name, value }) => {
                self.signals.push_back(SignalSent { from: rule.to_string(), name, value });
            }
            Some(Action::Note(n)) => self.write(n),
            Some(Action::Heal { member, hp, sp }) => self.deeds.push(Deed::Heal { member, hp, sp }),
            Some(Action::Revive(member)) => self.deeds.push(Deed::Revive(member)),
            Some(Action::Join(id)) if id > 0 => self.deeds.extend(known(id).map(|_| Deed::Join(id))),
            Some(Action::Part(id)) if id > 0 => self.deeds.push(Deed::Part(id)),
            Some(Action::HarmFoes(hp)) => self.deeds.push(Deed::HarmFoes(hp)),
            Some(Action::BreakProtects) => self.deeds.push(Deed::BreakProtects),
            Some(Action::Unharmed { member, on: true }) => {
                self.unharmed.insert(member, rule.to_string());
            }
            Some(Action::Unharmed { member, on: false }) => {
                self.unharmed.remove(&member);
            }
            Some(Action::MoveAs { member, set: Some(set) }) => {
                self.moves.extend(known(member).map(|_| (member, (rule.to_string(), set))));
            }
            Some(Action::MoveAs { member, set: None }) => {
                self.moves.remove(&member);
            }
            Some(Action::SetClass { member, class, weapon }) => {
                self.classes.extend(known(member).map(|_| (member, (class, weapon))));
            }
            Some(Action::ScaleHarm(s)) => {
                self.shares.retain(|(by, had)| by != rule || (had.by, had.on) != (s.by, s.on));
                self.shares.extend((s.percent != 100).then(|| (rule.to_string(), s)));
            }
            Some(Action::ScaleHealing(s)) => {
                self.healing.retain(|(by, had)| by != rule || !had.is_of(&s));
                self.healing.extend((s.percent != 100).then(|| (rule.to_string(), s)));
            }
            Some(Action::ScalePace(p)) => {
                self.paces.retain(|(by, had)| by != rule || had.who != p.who);
                self.paces.extend((p.percent != 100).then(|| (rule.to_string(), p)));
            }
            Some(Action::CarryLimit(l)) => {
                self.limits.retain(|(by, had)| by != rule || !had.is_of(&l));
                self.limits.extend(l.most.is_some().then(|| (rule.to_string(), l)));
            }
            Some(Action::Air(air)) => {
                self.air = (air != Air::default()).then(|| (rule.to_string(), air));
            }
            Some(Action::TownMap(map)) => self.town_map = map.map(|map| (rule.to_string(), map)),
            Some(Action::ClearScenery { which, gone: true }) => {
                self.cleared.extend(which.into_iter().map(|id| (id, rule.to_string())));
            }
            Some(Action::ClearScenery { which, gone: false }) => {
                self.cleared.retain(|id, _| !which.contains(id));
            }
            Some(Action::PlayMusic(tune)) => {
                self.tune = (tune != Tune::default()).then(|| (rule.to_string(), tune));
            }
            Some(Action::ShowButton(button, shown)) => {
                if shown == Shown::default() {
                    self.signs.remove(&button);
                } else {
                    self.signs.insert(button, (rule.to_string(), shown));
                }
            }
            Some(Action::PlaySound(sound)) if self.cries.len() + self.lasting.len() < PUTS => {
                self.sound(rule, sound);
            }
            Some(Action::PlaySound(_)) => tracing::warn!("rule {rule}: {PUTS} sounds play already"),
            Some(Action::StopSound(name)) => self.hush(name),
            Some(Action::Go(way)) => self.way = Some(way),
            Some(Action::SetRule { id, setting, to }) => {
                let setting = setting.map_or_else(String::new, |s| format!(" {s}"));
                self.lines.push(format!("rule {id}{setting} {to}"));
            }
            Some(Action::GiveExperience { member, by }) => {
                self.gains.extend(known(member).map(|member| Gain::Experience { member, by }));
            }
            Some(Action::Infection(n)) if doing.kind != HookKind::InfectionMoved => {
                self.gains.push(Gain::Infection(n));
            }
            Some(Action::Gold(n)) => self.gains.push(Gain::Gold(n)),
            Some(Action::Raise { member, stat, by }) => {
                self.gains.extend(known(member).map(|member| Gain::Stat { member, stat, by }));
            }
            Some(Action::Lead(id)) => {
                self.lead = Lead { asked: Some(id), by: (id != 0).then(|| rule.to_string()) };
            }
            Some(Action::Put(put)) if self.puts.len() < PUTS => self.puts.push((rule.to_string(), put)),
            Some(Action::Put(_)) => tracing::warn!("rule {rule}: {PUTS} things wait to be put already"),
            Some(Action::Send { who, errand }) if self.sent.len() < PUTS => {
                self.sent.push(Sent { by: rule.to_string(), who, errand });
            }
            Some(Action::Walkers(all)) => self.walkers = Some((rule.to_string(), all)),
            Some(Action::Ranch(ranch)) => self.ranch = Some((rule.to_string(), *ranch)),
            Some(Action::Send { who, .. }) => tracing::warn!("rule {rule}: {who} is sent too often"),
            Some(Action::Menu(menu)) => self.ask(Asked { by: rule.to_string(), menu }),
            // At a chord it is a use, for the port to ask about.
            Some(Action::OrderParty(o)) if doing.kind != HookKind::Chord => {
                if self.orders.len() < ORDERS {
                    self.orders.push_back((rule.to_string(), o));
                } else {
                    tracing::warn!("rule {rule}: {ORDERS} orders wait already, and {o:?} is not given");
                }
            }
            Some(Action::AddRow(row)) if doing.kind == HookKind::MenuOpened => {
                self.rows.push(Added { by: rule.to_string(), row });
            }
            Some(a) => doing.out.push(a),
            None => {}
        }
    }

    /// A hook whose point takes the mail actions only: any other is left
    /// undone, said in the log.
    pub fn tell(&mut self, volume: Volume, hook: &Hook, save: &mut SaveData) {
        for a in self.hook(volume, hook, save) {
            tracing::warn!("{a:?} is not taken at {:?}", hook.kind());
        }
    }

    /// An action any hook takes, of rule `id`, carried out on `save`; any
    /// other handed back.
    fn own_action(&mut self, (volume, id): (Volume, &str), a: Action, save: &mut SaveData) -> Option<Action> {
        match a {
            Action::Deliver { key, mail, read, order } => {
                let slot = match self.state_mut(id).mails.iter_mut().find(|m| m.key == key) {
                    Some(m) => {
                        m.mail = mail;
                        m.slot
                    }
                    None => {
                        let free = |&n: &u16| !mail::used(save, n) && !self.slot_mapped(n);
                        let Some(slot) = PORT_SLOTS.rev().find(free) else {
                            tracing::warn!("rule {id}: no port mail slot left for {key}");
                            return None;
                        };
                        self.state_mut(id).mails.push(PortMail { key, slot, mail });
                        slot
                    }
                };
                mail::deliver(save, slot, read, order);
                None
            }
            Action::MarkRead { key } => {
                match self.state(id).and_then(|s| s.mail_slot(&key)) {
                    Some(slot) => mail::mark_read(save, slot),
                    None => tracing::warn!("rule {id}: no mail {key} to mark read"),
                }
                None
            }
            Action::ListArea(n) => {
                list_area(volume, n, save);
                None
            }
            Action::GiveAddress(n) => {
                if let Some(id) = usize::try_from(n).ok().filter(|id| (1..volume.characters()).contains(id)) {
                    save.add_party_member(id);
                }
                None
            }
            Action::GiveItem { member, item } => {
                hand(volume, save, member, item, true);
                None
            }
            Action::TakeItem { member, item } => {
                hand(volume, save, member, item, false);
                None
            }
            Action::GiveWord(n) => {
                if AreaTables::of(volume).words.iter().any(|w| w.id == n) {
                    save.set_word(n as usize, true);
                }
                None
            }
            Action::Claim { .. } => {
                tracing::warn!("rule {id}: a claim is a migration's only");
                None
            }
            a => Some(a),
        }
    }

    /// A new game: every rule's state begun again (the switches stay).
    pub fn new_game(&mut self) {
        self.states.clear();
        self.notes.clear();
        self.lead = Lead::default();
        self.beside = Beside::default();
        self.drop_asked();
    }

    /// What was asked for in another play, dropped.
    fn drop_asked(&mut self) {
        self.deeds.clear();
        self.unharmed.clear();
        self.moves.clear();
        self.classes.clear();
        self.shares.clear();
        self.healing.clear();
        self.paces.clear();
        self.limits.clear();
        self.settings.clear();
        self.gains.clear();
        self.menus.clear();
        self.orders.clear();
        self.puts.clear();
        self.sent.clear();
        self.walkers = None;
        self.ranch = None;
        self.way = None;
    }

    /// A save carried in from the volume before (CONVERT): what the rules
    /// that carry keep with it stays, and what Elf's Haven has beside it; the
    /// rest begins again.
    pub fn carried(&mut self) {
        let carries = |id: &str| crate::find(id).is_some_and(|r| r.manifest().carries);
        self.states.retain(|id, _| carries(id));
        for s in self.states.values_mut() {
            (s.run, s.dice) = Default::default();
        }
    }

    /// A save loaded: the rules' states as the slot's sidecar holds them
    /// (empty when it had none), nothing under way, and an older port's data
    /// offered to the rules ([`Legacy`]; the unclaimed port slots worked out
    /// here from `save`). It is played as volume `v`, whose mods' rows may have
    /// other numbers than as it was written ([`Rows`]).
    pub fn loaded(&mut self, v: Volume, read: sidecar::Read, save: &mut SaveData) {
        let sidecar::Read { states, beside, no_cheese, rows } = read.put_right(save, edits::names(v));
        (self.states, self.beside, self.gone) = (states, beside, rows);
        self.drop_asked();
        let mapped = |n: u16| self.states.values().any(|s| s.mails.iter().any(|m| m.slot == n));
        let unclaimed: Vec<u16> = PORT_SLOTS.filter(|&n| mail::used(save, n) && !mapped(n)).collect();
        if no_cheese.is_none() && unclaimed.is_empty() {
            return;
        }
        let legacy = Legacy { no_cheese, unclaimed };
        for rule in crate::all() {
            let m = rule.manifest();
            let mut state = self.states.remove(m.id).unwrap_or_default();
            for a in rule.migrate(&legacy, &mut state) {
                match a {
                    Action::Claim { slot, key, mail }
                        if legacy.unclaimed.contains(&slot) && !self.slot_mapped(slot) =>
                    {
                        state.mails.retain(|m| m.key != key);
                        state.mails.push(PortMail { key, slot, mail });
                    }
                    a => tracing::warn!("rule {}: {a:?} is not a migration's", m.id),
                }
            }
            if !state.is_empty() || state.running() {
                self.states.insert(m.id.to_string(), state);
            }
        }
    }

    fn slot_mapped(&self, n: u16) -> bool {
        self.states.values().any(|s| s.mails.iter().any(|m| m.slot == n))
    }

    /// The sidecar for volume `v`'s slot file `slot`; None when nothing is
    /// kept with the save.
    pub fn sidecar(&self, v: Volume, slot: &[u8]) -> Option<Vec<u8>> {
        sidecar::write(&self.kept(), &self.beside, &self.gone, edits::names(v), slot)
    }

    /// The rules' states that go with a save, by id; empty when no rule
    /// keeps anything.
    pub fn kept(&self) -> BTreeMap<&str, &State> {
        self.states.iter().filter(|(_, s)| !s.is_empty()).map(|(id, s)| (id.as_str(), s)).collect()
    }

    /// The text of the rules' mail in slot `n`, and whose it is.
    pub fn mail(&self, n: u16) -> Option<(MailId, &MailText)> {
        self.states.iter().find_map(|(id, s)| {
            s.mails.iter().find(|m| m.slot == n).map(|m| (MailId { rule: id.clone(), key: m.key.clone() }, &m.mail))
        })
    }

    /// Every rule's mail by slot.
    pub fn mails(&self) -> impl Iterator<Item = (u16, &MailText)> {
        self.states.values().flat_map(|s| s.mails.iter().map(|m| (m.slot, &m.mail)))
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::action::{Breakable, Order};
    use crate::carry::Goods;
    use crate::hook::{DesktopEntered, GameStarted};
    use crate::menu::Menu;
    use crate::{Kind, Manifest, Setting};

    /// A rule of the tests' own: at each desktop entry it counts (saved)
    /// and asks for the room's first breakable broken, and at a new game
    /// it delivers a mail, read when its setting `read` is on.
    pub(crate) struct Toy;

    pub(crate) static TOY: Manifest = Manifest {
        id: "toy_book",
        name: "Toy",
        about: "the book's tests' rule",
        on_by_default: false,
        cheat: false,
        carries: false,
        hooks: &[HookKind::DesktopEntered, HookKind::GameStarted, HookKind::SettingsChanged],
        settings: &[Setting {
            name: "read",
            label: "Mail comes read",
            help: "its mail comes read",
            kind: Kind::Switch(false),
        }],
    };

    impl Rule for Toy {
        fn manifest(&self) -> &'static Manifest {
            &TOY
        }

        fn hook(&self, cx: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
            match hook {
                Hook::DesktopEntered(_) => {
                    let n: u32 = state.saved();
                    state.set_saved(&(n + 1));
                    vec![Action::Breakables(vec![Breakable::Broken])]
                }
                Hook::GameStarted(_) => {
                    let read = cx.switch("read");
                    let mail = MailText { title: "Toy".into(), ..MailText::default() };
                    vec![Action::Deliver { key: "hello".into(), mail, read, order: Order::Last }]
                }
                Hook::SettingsChanged(told) => {
                    let mut told_so_far: Vec<(bool, bool)> = state.run();
                    told_so_far.push((told.first, cx.switch("read")));
                    state.set_run(&told_so_far);
                    let most = cx.switch("read").then_some(20);
                    vec![Action::CarryLimit(Limit { member: None, of: Goods::Item { cat: 10, id: 0 }, most })]
                }
                _ => Vec::new(),
            }
        }
    }

    fn registered() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| crate::register(&Toy).unwrap());
    }

    fn save() -> SaveData {
        let mut s = SaveData::new();
        for i in 0..piney_data::save::MAIL_SLOTS {
            s.set_mail_order(i, -1);
        }
        s
    }

    #[test]
    fn off_the_hook_changes_nothing() {
        registered();
        let mut book = Book::default();
        book.configure(&Config { on: [("old_worlds".to_string(), false)].into(), ..Config::default() });
        let (mut s, before) = (save(), book.clone());
        let fresh = s.clone();
        assert!(!book.listening(HookKind::DesktopEntered));
        assert!(book.hook(Volume::Mut, &Hook::GameStarted(GameStarted { carried: false }), &mut s).is_empty());
        assert_eq!((s, book), (fresh, before));
    }

    #[test]
    fn a_rule_on_acts_and_keeps_its_state() {
        registered();
        let mut book = Book::default();
        let mut config = Config::default();
        config.apply_line("rule toy_book on").unwrap();
        config.apply_line("rule old_worlds off").unwrap();
        book.configure(&config);
        let mut s = save();
        let entered = Hook::DesktopEntered(DesktopEntered { first: true, areas: 0, ended: false });
        assert_eq!(book.hook(Volume::Inf, &entered, &mut s), [Action::Breakables(vec![Breakable::Broken])]);
        book.hook(Volume::Inf, &entered, &mut s);
        assert_eq!(book.state("toy_book").unwrap().saved::<u32>(), 2);
        assert!(book.hook(Volume::Inf, &Hook::GameStarted(GameStarted { carried: false }), &mut s).is_empty());
        let slot = book.state("toy_book").unwrap().mail_slot("hello").unwrap();
        assert_eq!((slot, s.mail(511), s.mail_order(0)), (511, 1, 511));
        assert_eq!(book.mail(511).unwrap().0, MailId { rule: "toy_book".into(), key: "hello".into() });
        // Another rule's mail goes below it.
        config.apply_line("rule toy_book read on").unwrap();
        book.configure(&config);
        book.state_mut("toy_book").mails.clear();
        book.hook(Volume::Inf, &Hook::GameStarted(GameStarted { carried: false }), &mut s);
        assert_eq!((s.mail(510), s.mail_order(1)), (4, 510), "511 is used in the save, so 510; read");
        // A new game forgets it all; the switches stay.
        book.new_game();
        assert!(book.kept().is_empty() && book.config().is_on(&TOY));
    }

    /// A rule is told of its settings as it comes on and when one of them
    /// changes, once each; what it has said holds until it says otherwise or is
    /// off.
    #[test]
    fn a_rule_is_told_of_its_settings() {
        registered();
        let (mut book, mut config, mut s) = (Book::default(), Config::default(), save());
        let mut line = |book: &mut Book, line: &str| {
            config.apply_line(line).unwrap();
            for _ in 0..3 {
                book.configure(&config);
                book.tell_settings(Volume::Inf, &mut s);
            }
            (book.state("toy_book").map(State::run::<Vec<(bool, bool)>>), book.room_for(&s, 0, 10, 0).most)
        };
        assert_eq!(line(&mut book, "rule toy_book on"), (Some(vec![(true, false)]), 99));
        assert_eq!(line(&mut book, "rule toy_book read on"), (Some(vec![(true, false), (false, true)]), 20));
        assert_eq!(line(&mut book, "rule toy_book off").1, 99);
        let again = vec![(true, false), (false, true), (true, true)];
        assert_eq!(line(&mut book, "rule toy_book on"), (Some(again), 20));
        book.new_game();
        assert_eq!(line(&mut book, "rule toy_book on"), (Some(vec![(true, true)]), 20));
    }

    /// Outside The World a page of goods waits, and what is behind it does not.
    #[test]
    fn goods_wait_for_the_world() {
        let mut book = Book::default();
        for (name, page) in [("shop", Page::Shop(Vec::new())), ("list", Page::Rows), ("more", Page::Rows)] {
            let menu = Menu { name: name.into(), page, ..Menu::default() };
            book.ask(Asked { by: "toy_book".into(), menu });
        }
        let lists: Vec<_> = std::iter::from_fn(|| book.take_list()).map(|a| a.menu.name).collect();
        assert_eq!((&lists[..], book.has_list()), (&["list".into(), "more".into()][..], false));
        assert_eq!(book.take_menu().map(|a| a.menu.name).as_deref(), Some("shop"));
    }

    #[test]
    fn a_load_offers_an_unclaimed_slot() {
        registered();
        let mut s = save();
        s.new_mail(511);
        let mut book = Book::default();
        book.loaded(Volume::Inf, sidecar::Read::default(), &mut s);
        let (id, text) = book.mail(511).expect("claimed");
        assert_eq!((id.rule.as_str(), id.key.as_str(), text.title.as_str()), ("old_worlds", "helba", "Old Worlds"));
        // Claimed already: the next load leaves it.
        let side = sidecar::Side::Rules(book.sidecar(Volume::Inf, s.bytes()).unwrap());
        let mut again = Book::default();
        let read = sidecar::read(&side, s.bytes()).unwrap();
        again.loaded(Volume::Inf, read, &mut s);
        assert_eq!(again.kept(), book.kept());
    }
}
