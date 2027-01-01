//! Mods read from folders, the example mods (`mods/`) beside the bundled
//! rules they copy, and what a script cannot do.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use piney_data::area::AreaTables;
use piney_data::save::{SaveData, bag, by_id, offset};
use piney_data::store::{Table, has_tables};
use piney_rules::bundled::{orb_on_arrival, portals_shown};
use piney_rules::harm::{Fighter, Side};
use piney_rules::healing::{Origin, Pool, Share};
use piney_rules::hook::{
    AreaKey, Arrived, BlowLanded, Button, Carried, Command, DesktopEntered, Draw, DungeonKey, DungeonLeft, FightBegan,
    FightEnded, Foe, FoeFelled, FoeMet, Healed, ItemSold, ItemUsed, LineSaid, MailRead, Map, MapDrawn, Mark, Member,
    MenuAnswered, Object, Page, PartyOrder, Place, ScreenDrawn, Seen, SkillPage, SkillUsed, Stage, Target, Thing,
};
use piney_rules::menu::{List, Menu};
use piney_rules::put::{Might, Powers};
use piney_rules::screen::{Figure, Piece};
use piney_rules::sign::{Hands, Used};
use piney_rules::sound::{Cry, Sound};
use piney_rules::{Action, Book, Config, Deed, Hook, HookKind, Note, Stat, Volume};
use serde_json::{Value, json};

use super::*;
use crate::actions::{FUNCTIONS, Noted};
use crate::questions::{Known, QUESTIONS};
use crate::script::Call;

mod again;
mod begun;
mod chance;
mod cheats;
mod disc;
mod files;
mod lia_fail;
mod models;
mod moves;
mod others;
mod tables;
mod world;

/// A mods folder of a test's own, gone with it.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Folder {
        static N: AtomicU32 = AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("piney-mods-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Folder(dir)
    }

    fn put(&self, file: &str, text: &str) -> &Folder {
        let file = self.0.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
        self
    }

    /// A mod `id` of one rule by that name, its script in language `ending`.
    /// The rule is off, so that no other test's [`book`] has it.
    fn rule(&self, id: &str, ending: &str, script: &str) -> &Folder {
        let manifest = format!(
            "api = 1\nname = \"{id}\"\n[[rule]]\nid = \"{id}\"\nname = \"{id}\"\nabout = \"a test's\"\non = false\nscript = \"s.{ending}\"\n"
        );
        self.put(&format!("{id}/mod.toml"), &manifest).put(&format!("{id}/s.{ending}"), script)
    }

    /// Its mods, read and registered; every one sound.
    fn sound(&self) -> Vec<Mod> {
        let mods = all_of(&self.0, false);
        for m in &mods {
            assert!(m.fault.is_none(), "{}: {}", m.folder, m.fault.as_ref().unwrap());
        }
        mods
    }

    /// The fault of its only mod.
    fn fault(&self) -> String {
        let mods = all_of(&self.0, false);
        assert!(mods.len() == 1 && mods[0].rules.is_empty());
        mods[0].fault.as_ref().expect("a fault").to_string()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The example mods, registered once for all the tests.
fn examples() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let mods = all_of(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods"), false);
        let folders: Vec<_> = mods.iter().map(|m| m.folder.as_str()).collect();
        assert_eq!(
            folders,
            [
                "appraiser",
                "backwards-gate",
                "buckler",
                "cheats",
                "cutscene-models",
                "desk-card",
                "dungeon-log",
                "foe-health",
                "good-manners",
                "guardian",
                "how-hard",
                "lantern-word",
                "last-portal",
                "lia-fail",
                "light-bags",
                "lookout",
                "map-portals",
                "orb-keeper",
                "other-schools",
                "peddler",
                "pocket-haven",
                "randomizer",
                "scarecrow",
                "scout",
                "second-wind",
                "sharp-edges",
                "signposts",
                "small-quest",
                "standing-orders",
                "straw-hats",
                "supplies",
                "tougher-foes",
                "town-names",
                "travel-notes",
                "weary-healing",
                "white-devil",
                "woodcutter",
                "wooden-swords"
            ]
        );
        for m in &mods {
            assert!(m.fault.is_none(), "{}: {}", m.folder, m.fault.as_ref().unwrap());
        }
    });
}

/// The rule set again as `lines` of the settings have it.
fn set(b: &mut Book, id: &str, lines: &[&str]) {
    let mut config = Config::none_on();
    for l in lines {
        config.apply_line(&format!("rule {id} {l}")).unwrap();
    }
    b.configure(&config);
}

/// A book with rule `id` on and its `lines` given. The examples are there
/// before it, as they are on.
fn book(id: &str, lines: &[String]) -> Book {
    examples();
    let (mut book, mut config) = (Book::default(), Config::none_on());
    config.apply_line(&format!("rule {id} on")).unwrap();
    for l in lines {
        config.apply_line(&format!("rule {id} {l}")).unwrap();
    }
    book.configure(&config);
    book
}

fn told(book: &mut Book, hook: &Hook) -> Vec<Action> {
    book.hook(Volume::Inf, hook, &mut SaveData::new())
}

fn entered() -> Hook {
    Hook::DesktopEntered(DesktopEntered { first: true, areas: 0, ended: false })
}

/// A rule's saved state as text.
fn saved(book: &Book, id: &str) -> Value {
    book.state(id).map(|s| s.saved()).unwrap_or_default()
}

const AREA: AreaKey = AreaKey { server: 1, words: [3, 5, 8], field: 0 };

fn marks() -> Vec<Mark> {
    let thing = |object, row| Mark::Thing(Thing { object, row, floor: 0, block: 3, at: [1_120_403_456, 0] });
    vec![Mark::StairsUp, thing(Object::Portal, 15), thing(Object::Gimmick, 1), thing(Object::Portal, 2)]
}

#[test]
fn map_portals_is_portals_shown() {
    examples();
    for map in [Map::Town, Map::Field, Map::Dungeon] {
        for dungeons in ["off", "on"] {
            for hidden in [marks(), Vec::new()] {
                let hook = Hook::MapDrawn(MapDrawn { map, hidden });
                let answer = |id| told(&mut book(id, &[format!("dungeons {dungeons}")]), &hook);
                assert_eq!(answer("map_portals"), answer(portals_shown::ID), "{map:?}, dungeons {dungeons}");
            }
        }
    }
    let hook = Hook::MapDrawn(MapDrawn { map: Map::Field, hidden: marks() });
    assert_eq!(told(&mut book("map_portals", &[]), &hook), [Action::Reveal(1), Action::Reveal(3)]);
}

#[test]
fn orb_keeper_is_the_orb_on_arrival() {
    examples();
    let floor = |area| Place::Floor { area, dungeon: 0, floor: 1 };
    let other = AreaKey { words: [1, 1, 1], ..AREA };
    let places = [Place::Town { server: 0, town: 0 }, Place::Field { area: AREA }, floor(AREA), floor(other)];
    let mut used = 0;
    for (at, from) in places.iter().flat_map(|a| places.iter().map(Some).chain([None]).map(move |f| (*a, f.copied()))) {
        for (hidden, count, place, keep) in [
            (marks(), 3, "both", 0),
            (marks(), 3, "fields", 2),
            (marks(), 3, "dungeons", 3),
            (Vec::new(), 3, "both", 0),
            (marks(), 0, "both", 0),
        ] {
            let bag = vec![Carried { cat: 13, id: 0, count: 9 }, Carried { cat: 13, id: 2, count }];
            let hook = Hook::Arrived(Arrived { at, from, hidden, bag });
            let answer = |id| told(&mut book(id, &[format!("where {place}"), format!("keep {keep}")]), &hook);
            let mine = answer("orb_keeper");
            assert_eq!(mine, answer(orb_on_arrival::ID), "{at:?} from {from:?}, {place}, keep {keep}");
            used += mine.len();
        }
    }
    assert!(used > 10, "{used}");
}

#[test]
fn dungeon_log_counts_and_writes() {
    examples();
    let mut b = book("dungeon_log", &["every 5".into()]);
    let mut save = SaveData::new();
    for i in 0..piney_data::save::MAIL_SLOTS {
        save.set_mail_order(i, -1);
    }
    let left = Hook::DungeonLeft(DungeonLeft { key: DungeonKey::default(), standing: Vec::new() });
    for n in 1..=5 {
        assert!(b.hook(Volume::Mut, &entered(), &mut save).is_empty() && b.mails().next().is_none(), "after {n}");
        assert!(b.hook(Volume::Mut, &left, &mut save).is_empty());
        assert_eq!(saved(&b, "dungeon_log"), json!({ "left": n, "told": 0 }));
    }
    for _ in 0..2 {
        b.hook(Volume::Mut, &entered(), &mut save);
        assert_eq!(b.mails().count(), 1, "one mail for five dungeons");
    }
    let (slot, mail) = b.mails().next().unwrap();
    assert_eq!((slot, mail.lines[1].as_str()), (511, "You have come out of #Y5 dungeons#W so"));
    assert_eq!((save.mail(511), saved(&b, "dungeon_log")), (1, json!({ "left": 5, "told": 5 })));
}

#[test]
fn second_wind_heals_who_is_up_and_raises_if_told() {
    examples();
    let member = |id, hp, max_hp, max_sp| Member {
        id,
        name: String::new(),
        leads: id == 0,
        can_lead: hp > 0,
        hp,
        max_hp,
        sp: 0,
        max_sp,
    };
    let party = vec![member(0, 12, 63, 13), member(1, 0, 150, 25)];
    let ended = Hook::FightEnded(FightEnded { party, at: None });
    let cures = |lines: &[String]| {
        let mut b = book("second_wind", lines);
        assert!(told(&mut b, &ended).is_empty());
        b.take_deeds()
    };
    assert_eq!(cures(&[]), [Deed::Heal { member: 0, hp: 13, sp: 3 }]);
    let both = [Deed::Heal { member: 0, hp: 32, sp: 7 }, Deed::Revive(1)];
    assert_eq!(cures(&["share 50".into(), "raise on".into()]), both);
}

/// Every foe, and a boss where the player wants them so too.
#[test]
fn how_hard_scales_each_foe_that_comes() {
    examples();
    let met = |boss, lines: &[String]| {
        let hook = Hook::FoeMet(FoeMet { foe: Foe { boss, row: 6, ..Foe::default() }, at: None });
        told(&mut book("how_hard", lines), &hook)
    };
    let power = |percent| Powers { attack: Some(percent), ..Powers::default() };
    let might = |hp, attack| {
        let (physical, magical) = (power(attack), power(attack));
        [Action::Scale(Might { hp: Some(hp), protect: Some(hp), physical, magical, ..Might::default() })]
    };
    assert_eq!(met(false, &[]), might(150, 125));
    assert_eq!(met(true, &["hp 50".into(), "attack 25".into()]), might(50, 25));
    assert_eq!(met(true, &["bosses off".into()]), []);
}

/// The card is on the bare desktop alone, in its corner, as wide as the disc's
/// letters need.
#[test]
fn desk_card_keeps_to_the_bare_desktop() {
    let screen = |stage, page, event| {
        Hook::ScreenDrawn(ScreenDrawn {
            stage,
            page,
            on: None,
            whose: None,
            at: None,
            margin: 0,
            scale: 100,
            menu: true,
            event,
            in_battle: false,
            party: Vec::new(),
            target: None,
            seen: Vec::new(),
        })
    };
    let mut book = book("desk_card", &["corner upper".into()]);
    for (stage, page, event) in [
        (Stage::Title, None, false),
        (Stage::Desktop, Some(Page::Mailer), false),
        (Stage::Desktop, None, true),
        (Stage::TopPage, None, false),
        (Stage::Area, None, false),
    ] {
        assert_eq!(told(&mut book, &screen(stage, page, event)), [], "{stage:?}, {page:?}");
    }
    let mut save = SaveData::new();
    for (volume, left) in [(Volume::Inf, 512 - 156 - 16), (Volume::InfJp, 512 - 200 - 16)] {
        let all = book.hook(volume, &screen(Stage::Desktop, None, false), &mut save);
        // The window, two lines of a name and a number, the bar and its share.
        assert_eq!(all.len(), 1 + 2 * 2 + 2, "{all:?}");
        let Action::Show(card) = &all[0] else { panic!("{:?}", all[0]) };
        assert_eq!(card.at, [left, 24]);
    }
}

/// Areas are kept with the last one first and each once, and the START button's
/// menu leads to them; a crossed out one is gone, and an empty list has no row.
#[test]
fn travel_notes_are_read_on_the_desktop() {
    examples();
    if !has_tables(Volume::Inf) {
        return;
    }
    let (mut b, mut save) = (book("travel_notes", &["keep 5".into()]), SaveData::new());
    let area = |n: i32| AreaKey { server: 1, words: [n, 24, 31], field: 0 };
    let come = |b: &mut Book, save: &mut SaveData, n, from| {
        let hook = Hook::Arrived(Arrived { at: Place::Field { area: area(n) }, from, hidden: vec![], bag: vec![] });
        assert_eq!(b.hook(Volume::Inf, &hook, save), []);
    };
    assert!(b.rows(Volume::Inf, List::System, None, &mut save).is_empty());
    for n in [10, 11, 12, 13, 14, 15, 11] {
        come(&mut b, &mut save, n, None);
    }
    come(&mut b, &mut save, 11, Some(Place::Floor { area: area(11), dungeon: 0, floor: 0 }));

    let answer = |b: &mut Book, save: &mut SaveData, menu: &str, value: Value| {
        let hook = MenuAnswered { menu: menu.into(), value, at: None };
        b.answer(Volume::Inf, "travel_notes", hook, save);
        b.take_list().map(|a| a.menu)
    };
    let row = b.rows(Volume::Inf, List::System, None, &mut save).remove(0).row;
    let first = answer(&mut b, &mut save, "System", row.value.get()).unwrap();
    let word = |n| AreaTables::of(Volume::Inf).words.iter().find(|w| w.id == n).unwrap().text;
    let rows: Vec<_> = first.rows.iter().map(|r| (r.text.split(' ').next().unwrap(), &r.right[..])).collect();
    let words = [11, 15, 14, 13, 12].map(|n| word(n).split(' ').next().unwrap());
    assert_eq!(rows, words.map(|w| (w, "Theta")));
    assert!(first.rows[0].help.contains("2 times") && first.rows[1].help.contains("once"));

    // The second one is asked about and crossed out: the cursor stays there.
    let sure = answer(&mut b, &mut save, "notes", first.rows[1].value.get()).unwrap();
    assert!(sure.text.starts_with(word(15)) && sure.rows.len() == 2, "{sure:?}");
    let kept = answer(&mut b, &mut save, "forget", sure.rows[0].value.get()).unwrap();
    assert_eq!((kept.rows.len(), kept.select.get()), (5, json!(2)));
    let mut list = answer(&mut b, &mut save, "forget", sure.rows[1].value.get()).unwrap();
    assert_eq!((list.rows.len(), list.select.get()), (4, json!(2)));
    assert_eq!(list.rows[1].text, first.rows[2].text);
    assert!(answer(&mut b, &mut save, "notes", Value::Null).is_none());
    while !list.rows.is_empty() {
        let sure = answer(&mut b, &mut save, "notes", json!(1)).unwrap();
        let Some(next) = answer(&mut b, &mut save, "forget", sure.rows[1].value.get()) else { break };
        assert_eq!(next.rows.len() + 1, list.rows.len());
        list = next;
    }
    assert!(b.rows(Volume::Inf, List::System, None, &mut save).is_empty());
}

/// What stands of the harm is what the settings say, and is said again as a
/// fight begins.
#[test]
fn sharp_edges_shares_the_harm_of_both_sides() {
    examples();
    let arrived = Hook::Arrived(Arrived { at: Place::Field { area: AREA }, from: None, hidden: vec![], bag: vec![] });
    let began = Hook::FightBegan(FightBegan { party: Vec::new(), at: None });
    let shares = |b: &Book| b.shares().map(|s| (s.by, s.on, s.percent)).collect::<Vec<_>>();
    let (us, them, poison) = (Side::Party, Side::Foes, Side::Poison);
    // What is as in the game is not kept.
    let mut b = book("sharp_edges", &["poison off".into()]);
    assert_eq!(told(&mut b, &arrived), []);
    assert_eq!(shares(&b), [(us, them, 200), (them, us, 200), (poison, us, 0)]);
    set(&mut b, "sharp_edges", &["on", "foes 50", "party 100"]);
    assert_eq!(told(&mut b, &began), []);
    assert_eq!(shares(&b), [(them, us, 50)]);
    // Nor what a rule has said that is off.
    set(&mut b, "sharp_edges", &["off"]);
    assert_eq!(shares(&b), []);
}

/// The party is told what to do as a fight begins, and to heal once in it when
/// one of them is badly hurt; Kite alone tells nobody.
#[test]
fn standing_orders_tell_the_party() {
    examples();
    let mut b = book("standing_orders", &["begin magic".into(), "hurt 50".into()]);
    let mut save = SaveData::new();
    let mut said = |hook: &Hook| {
        assert_eq!(b.hook(Volume::Inf, hook, &mut save), []);
        std::iter::from_fn(|| b.take_order()).collect::<Vec<_>>()
    };
    let one =
        |id| Member { id, name: String::new(), leads: id == 0, can_lead: true, hp: 9, max_hp: 9, sp: 0, max_sp: 0 };
    let began =
        |party: &[i32]| Hook::FightBegan(FightBegan { party: party.iter().copied().map(one).collect(), at: None });
    let blow = |on, left| {
        let hp = left + 9;
        Hook::BlowLanded(BlowLanded { by: None, on, poison: false, amount: Some(9), hp, max_hp: 100, at: None })
    };
    let order = |order| vec![PartyOrder { to: None, order }];
    assert_eq!(said(&began(&[0])), []);
    assert_eq!(said(&blow(Target::Member(0), 10)), []);
    assert_eq!(said(&began(&[0, 1])), order(Command::Magic));
    assert_eq!(said(&blow(Target::Member(1), 51)), []);
    assert_eq!(said(&blow(Target::Member(1), 0)), []);
    assert_eq!(said(&blow(Target::Foe { boss: false, row: 6, rule: None, who: None }, 5)), []);
    assert_eq!(said(&blow(Target::Member(1), 50)), order(Command::FirstAid));
    assert_eq!(said(&blow(Target::Member(0), 10)), [], "once a fight");
    assert_eq!(said(&began(&[0, 1])), order(Command::Magic));
    assert_eq!(said(&blow(Target::Member(0), 10)), order(Command::FirstAid));
    // What waits goes with its rule.
    assert_eq!(b.hook(Volume::Inf, &began(&[0, 1]), &mut save), []);
    set(&mut b, "standing_orders", &["off"]);
    assert_eq!(b.take_order(), None);
}

/// A foe pays for its blow on one of the party; nobody for a miss, a poison, a
/// trap or a blow of the party's.
#[test]
fn thorns_hurt_the_foe_that_hits() {
    examples();
    let foe = || Target::Foe { boss: false, row: 6, rule: None, who: None };
    let blow = |by, on, amount| {
        let hook = BlowLanded { by, on, poison: false, amount, hp: 90, max_hp: 100, at: None };
        told(&mut book("thorns", &["share 50".into()]), &Hook::BlowLanded(hook))
    };
    assert_eq!(blow(Some(foe()), Target::Member(0), Some(31)), [Action::Harm { whom: Fighter::By, hp: 15 }]);
    assert_eq!(blow(Some(foe()), Target::Member(0), None), []);
    assert_eq!(blow(None, Target::Member(0), Some(31)), []);
    assert_eq!(blow(Some(Target::Member(0)), foe(), Some(31)), []);
}

/// Each healing spell of the party's leaves the next one weaker, and no other
/// skill does; what is left goes from the field to its dungeon, and all of it
/// is there again in another field.
#[test]
fn healing_grows_weary() {
    examples();
    let mut b = book("weary_healing", &["step 25".into(), "least 40".into()]);
    let mut save = SaveData::new();
    let mut left = |hook: &Hook| {
        assert_eq!(b.hook(Volume::Inf, hook, &mut save), []);
        let shares: Vec<_> = b.healing().copied().collect();
        assert!(shares.len() < 2, "{shares:?}");
        let notes = b.take_notes();
        (shares.first().map_or(100, |s| s.percent), notes.first().cloned())
    };
    let arrived = |at| Hook::Arrived(Arrived { at, from: None, hidden: vec![], bag: vec![] });
    let used = |by, heals| {
        let (skill, page) = (if heals { 150 } else { 178 }, SkillPage::Recovery);
        Hook::SkillUsed(SkillUsed { by, on: None, skill, page, heals, cost: 10, at: None })
    };
    let (kite, mia) = (Target::Member(0), Target::Member(1));
    let foe = Target::Foe { boss: false, row: 6, rule: None, who: None };
    let note = |n| Some(Note::Text(format!("Healing spells: {n} %")));
    assert_eq!(left(&arrived(Place::Field { area: AREA })), (100, None));
    assert_eq!(left(&used(kite.clone(), true)), (100, None), "the first is as in the game");
    assert_eq!(left(&used(foe, true)), (100, None));
    assert_eq!(left(&used(kite.clone(), false)), (100, None));
    assert_eq!(left(&used(mia, true)), (75, note(75)));
    assert_eq!(left(&arrived(Place::Floor { area: AREA, dungeon: 0, floor: 1 })), (50, None));
    assert_eq!(left(&used(kite.clone(), true)), (50, note(50)));
    assert_eq!(left(&used(kite.clone(), true)), (40, note(40)), "never under what is set");
    let other = AreaKey { words: [1, 2, 3], ..AREA };
    assert_eq!(left(&arrived(Place::Field { area: other })), (100, None));
    assert_eq!(left(&used(kite, true)), (100, None));
    let share = Share { by: Side::Party, on: Side::Any, from: Some(Origin::Spell), pool: None, percent: 40 };
    assert_ne!(b.healing().next(), Some(&share), "none is left of what was said before");
}

/// So much of each thing is carried, by everybody or by Kite alone, from the
/// moment the rule is on or set otherwise.
#[test]
fn bags_are_light() {
    examples();
    let mut save = SaveData::new();
    init(&mut save);
    let mut b = book("light_bags", &["potions 7".into()]);
    let mut most = |b: &mut Book, line: Option<&str>| {
        if let Some(line) = line {
            let mut config = b.config().clone();
            config.apply_line(line).unwrap();
            b.configure(&config);
        }
        b.tell_settings(Volume::Inf, &mut save);
        let of = [(0, 10, 0), (0, 10, 1), (1, 10, 23), (2, 11, 4), (1, 3, 8), (0, 12, 0)];
        of.map(|(member, cat, id)| b.room_for(&save, member, cat, id).most)
    };
    assert_eq!(most(&mut b, None), [20, 7, 5, 10, 20, 99]);
    assert_eq!(most(&mut b, Some("rule light_bags drinks 3")), [3, 7, 5, 10, 20, 99]);
    assert_eq!(most(&mut b, Some("rule light_bags party off")), [3, 7, 99, 99, 99, 99]);
    assert_eq!(most(&mut b, Some("rule light_bags off")), [99; 6]);
}

/// What a healing gives over the most one can have goes to the others.
#[test]
fn nothing_of_a_healing_is_spilt() {
    examples();
    let given = |party: &[i32], from, pool, had| {
        let mut b = book("nothing_spilt", &[]);
        b.party = party.to_vec();
        let (by, on, at) = (Some(Target::Member(0)), Target::Member(1), None);
        let healed = Healed { by, on, from, skill: None, pool, amount: 150, had, most: 200, at };
        assert_eq!(told(&mut b, &Hook::Healed(healed)), []);
        b.take_deeds()
    };
    let heal = |member, hp, sp| Deed::Heal { member, hp, sp };
    assert_eq!(given(&[0, 1, 4], Origin::Spell, Pool::Hp, 130), [heal(0, 40, 0), heal(4, 40, 0)]);
    assert_eq!(given(&[0, 1], Origin::Item, Pool::Sp, 130), [heal(0, 0, 80)]);
    assert_eq!(given(&[0, 1], Origin::Item, Pool::Hp, 50), []);
    assert_eq!(given(&[0, 1], Origin::Regeneration, Pool::Hp, 190), []);
    assert_eq!(given(&[1], Origin::Spell, Pool::Hp, 130), []);
}

/// A bar for each foe in sight, the nearest last and so on top, and none in a
/// menu; only the target's where the rule is set so.
#[test]
fn foe_health_draws_a_bar_over_each_foe() {
    examples();
    let foe = |hp, over| Seen {
        who: Target::Foe { boss: false, row: 3, rule: None, who: None },
        name: "Goblin".into(),
        hp,
        max_hp: 200,
        over,
        distance: 300,
        protect: None,
    };
    let mia = Seen { who: Target::Member(1), name: "Mia".into(), over: Some([50, 60]), ..foe(90, None) };
    let near = foe(100, Some([200, 150]));
    let screen = |menu| {
        let seen = vec![mia.clone(), near.clone(), foe(40, None), foe(200, Some([300, 90])), foe(0, Some([1, 1]))];
        let (at, target) = (None, Some(near.clone()));
        let party = Vec::new();
        Hook::ScreenDrawn(ScreenDrawn {
            stage: Stage::Area,
            page: None,
            on: None,
            whose: None,
            at,
            margin: 0,
            scale: 100,
            menu,
            event: false,
            in_battle: true,
            party,
            target,
            seen,
        })
    };
    let drawn = |lines: &[String], menu| {
        let mut all = told(&mut book("foe_health", lines), &screen(menu));
        if !all.is_empty() {
            assert_eq!(all.remove(0), Action::HidePiece(Piece::FoeBars));
        }
        let what = |a| match a {
            Action::Show(d) => match d.what {
                Figure::Text { text, .. } => text,
                Figure::Picture(p) => format!("{} {} at {}", p.name, p.size[0], d.at[0]),
                other => panic!("{other:?}"),
            },
            other => panic!("{other:?}"),
        };
        all.into_iter().map(what).collect::<Vec<_>>()
    };
    let far = ["foe_health_bar 60 at 275", "foe_health_bar 60 at 275", "200/200"];
    let close = ["foe_health_bar 60 at 175", "foe_health_bar 30 at 175", "100/200"];
    assert_eq!(drawn(&[], false), [far, close].concat());
    assert_eq!(drawn(&["far off".into(), "numbers off".into()], false), close[..2]);
    assert!(drawn(&[], true).is_empty());
}

/// The example shop: a row in PERSONAL outside the towns, a list where what
/// is too dear is grey, and a drink bought with the list up again.
#[test]
fn supplies_sells_from_afar() {
    examples();
    if !has_tables(Volume::Inf) {
        eprintln!("skipped: no tables");
        return;
    }
    let (mut b, mut save) = (book("supplies", &[]), SaveData::new());
    init(&mut save);
    let gold = by_id::spc_param(0) + offset::SPC_GOLD;
    save.set_i32(gold, 500);
    let at = |place| b.rows(Volume::Inf, List::Personal, Some(place), &mut save).len();
    let places = [Place::Town { server: 0, town: 0 }, Place::Field { area: AREA }];
    assert_eq!(places.map(at), [0, 1]);
    let mut answer = |menu: &str, value| {
        let a = MenuAnswered { menu: menu.into(), value, at: None };
        b.answer(Volume::Inf, "supplies", a, &mut save);
        b.settle(&mut save);
        (b.take_menu().map(|m| m.menu), b.take_notes(), save.i32(gold))
    };

    let (shelf, _, _) = answer("Personal", json!("Supplies"));
    let shelf = shelf.expect("the list");
    assert_eq!((shelf.title.as_str(), shelf.rows.len()), ("SUPPLIES", 7));
    let row = |m: &Menu, k: usize| (m.rows[k].right.clone(), m.rows[k].grey);
    assert_eq!([row(&shelf, 0), row(&shelf, 1)], [("150 GP".into(), false), ("750 GP".into(), true)]);

    let drink = Note::Item(Carried { cat: 10, id: 0, count: 1 });
    let (again, notes, left) = answer("shelf", json!(1));
    assert_eq!((again.expect("the list again").select.text(), notes, left), ("1", vec![drink], 350));
    assert_eq!(answer("shelf", json!(null)), (None, Vec::new(), 350));
    assert_eq!(bag::get_item_num(&save, 0, 10, 0), 1);
}

/// The whole of the small quest: asked, too poor, solved in the starting
/// blades, thanked.
#[test]
fn small_quest_is_played_to_its_end() {
    let v = Volume::Inf;
    if !has_tables(v) {
        eprintln!("skipped: no tables");
        return;
    }
    examples();
    let (mut b, mut save) = (book("small_quest", &[]), SaveData::new());
    init(&mut save);
    let gold = by_id::spc_param(0) + offset::SPC_GOLD;
    save.raise(0, Stat::MaxHp, 62);
    save.set_i16(by_id::spc_param(0) + 0xd0, 0);
    let hear = |b: &mut Book, save: &mut SaveData, hook: Hook| {
        assert_eq!(b.hook(v, &hook, save), []);
        b.settle(save);
    };
    hear(&mut b, &mut save, Hook::DesktopEntered(DesktopEntered { first: true, areas: 2, ended: false }));
    assert_eq!(b.mails().count(), 0);
    hear(&mut b, &mut save, Hook::DesktopEntered(DesktopEntered { first: false, areas: 3, ended: false }));
    assert!([5, 23, 37].into_iter().all(|w| save.word(w)));
    let mail = b.mails().next().unwrap().1;
    assert_eq!(mail.lines[1..3], ["There is a field called", "#YQuiet Silent Fertile Land#W."]);
    let sender = format!("../../mods/small-quest/textures/{}.png", mail.picture.as_ref().unwrap());
    assert!(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(sender).is_file());

    let drink = |words, id| {
        let at = Some(Place::Field { area: AreaKey { server: 0, words, field: 0 } });
        Hook::ItemUsed(ItemUsed { member: 0, item: Carried { cat: 10, id, count: 1 }, on: Some(Target::Member(0)), at })
    };
    let books = |save: &SaveData| bag::get_item_num(save, 0, 12, 0);
    for elsewhere in [drink([5, 23, 36], 0), drink([5, 23, 37], 1)] {
        hear(&mut b, &mut save, elsewhere);
        assert_eq!((books(&save), b.take_notes().len()), (0, 0));
    }
    save.set_i32(gold, 299);
    hear(&mut b, &mut save, drink([5, 23, 37], 0));
    assert_eq!((books(&save), b.take_notes().len(), save.i32(gold)), (0, 1, 299));
    save.set_i32(gold, 1000);
    hear(&mut b, &mut save, drink([5, 23, 37], 0));
    assert_eq!((books(&save), b.take_notes().len(), save.i32(gold)), (1, 2, 700));
    assert_eq!(save.stat(0, Stat::MaxHp), 82, "in the blades he set out with");
    hear(&mut b, &mut save, drink([5, 23, 37], 0));
    assert_eq!((books(&save), save.i32(gold)), (1, 700), "once");
    hear(&mut b, &mut save, Hook::MailRead(MailRead { mail: 4, port: None }));
    assert_eq!(b.mails().count(), 2);
}

/// Each function and question is there in both languages, with as many values
/// as it takes: a call with nothing for each value is refused by the function
/// itself, or is no fault.
#[test]
fn both_languages_have_every_function() {
    let takes = FUNCTIONS.iter().map(|f| (f.name, f.takes)).chain(QUESTIONS.iter().map(|q| (q.name, q.takes)));
    // Names Lua has already: one of ours would hide it from a script.
    let taken = ["table", "string", "math", "bit32", "utf8", "buffer", "require", "read", "print", "next", "select"];
    for (name, takes) in takes {
        assert!(!taken.contains(&name), "{name}");
        let given = |nothing: &str| vec![nothing; takes].join(", ");
        let lua = format!("function arrived(e) {name}({}) end", given("nil"));
        let rhai = format!("fn arrived(e) {{ {name}({}); }}", given("()"));
        for said in [
            crate::lua::compile("t", &Default::default(), "s.lua", &lua, &Value::Null),
            crate::rhai::compile("t", &Default::default(), "s.rhai", &rhai, &Value::Null),
        ] {
            let this = json!({ "saved": null, "run": null });
            match said.unwrap().call(call("arrived", Value::Null, this)) {
                Ok(_) => assert_eq!(takes, 0, "{name} takes nothing for a value"),
                Err(why) => assert!(why.contains(&format!("{name}: ")), "{name}: {why}"),
            }
        }
    }
}

/// What a script is given is the save's, and what it gives goes into it.
#[test]
fn a_script_asks_and_gives() {
    let v = Volume::Qua;
    if !has_tables(v) {
        eprintln!("skipped: no tables");
        return;
    }
    let f = Folder::new();
    f.rule(
        "asks_and_gives",
        "rhai",
        "fn desktop_entered(e) {
            let orca = character(2);
            this.saved = #{
                bag: bag(0), many: item_count(0, 13, 2), core: item_count(0, 15, 3), gold: gold(),
                orca: [orca.address, orca.stats.max_hp, orca.worn], nobody: character(99) == (),
                word: word(\"Quiet\"), text: word_text(23), none: word(\"Loud\") == (), held: has_word(5),
                over: event_over(31), time: play_time(),
            };
            give_item(2, 10, 0, 5); give_item(0, 15, 3, 1); take_item(0, 13, 2, 3); take_item(0, 13, 0, 9);
            give_item(0, 15, 9999, 1); give_item(99, 10, 0, 1); give_item(0, 10, 0, -1);
            give_gold(-90000); raise(2, \"fire\", 20); raise(2, \"max_hp\", 99999); raise(99, \"mind\", 1);
            give_word(23); give_word(9999);
        }",
    )
    .sound();
    let mut save = SaveData::new();
    init(&mut save);
    let order = bag::category_order(v);
    bag::add_item(&mut save, &order, 0, 13, 2, 4);
    bag::add_item(&mut save, &order, 0, 15, 3, 2);
    save.set_i32(by_id::spc_param(0) + offset::SPC_GOLD, 500);
    save.set_word(5, true);
    save.set_play_time(90 * 60 + 15);
    save.set_event_flag(31, piney_data::save::EVENT_DONE);
    save.raise(2, Stat::MaxHp, 100);
    save.set_party_member_flag(1 << 2);
    let mut b = book("asks_and_gives", &[]);
    assert_eq!(b.hook(v, &entered(), &mut save), []);
    let said = saved(&b, "asks_and_gives");
    let told = json!({
        "bag": [{ "cat": 13, "id": 2, "count": 4 }], "many": 4, "core": 2, "gold": 500,
        "orca": [true, 100, [{ "cat": 1, "id": 0 }]], "nobody": true, "word": 5, "text": "Silent", "none": true,
        "held": true, "over": true, "time": 90.25,
    });
    assert_eq!(said, told);
    let has = |save: &SaveData, who, cat, id| bag::get_item_num(save, who, cat, id);
    assert_eq!((has(&save, 2, 10, 0), has(&save, 0, 15, 3), has(&save, 0, 13, 2)), (5, 3, 1));
    assert_eq!((has(&save, 0, 10, 0), save.word(23)), (0, true));
    assert_eq!(save.stat(2, Stat::Fire), 0, "with the next frame");
    b.settle(&mut save);
    assert_eq!((save.stat(2, Stat::Fire), save.stat(2, Stat::MaxHp)), (20, 9999));
    assert_eq!(save.i32(by_id::spc_param(0) + offset::SPC_GOLD), 0);
}

/// Nothing to ask about.
fn known() -> Known {
    Known {
        rule: piney_rules::all()[0].manifest(),
        on: true,
        volume: Volume::Inf,
        save: SaveData::new(),
        frame: 0,
        party: vec![0, 1],
        stands: Vec::new(),
        people: Vec::new(),
        place: None,
        entrance: None,
        idol: None,
        scenery: Arc::default(),
        limits: Vec::new(),
        config: Config::none_on(),
        others: Arc::default(),
        done: Default::default(),
        dice: Default::default(),
    }
}

/// A hook's function `name` called with nothing to ask about.
fn call(name: &str, given: Value, this: Value) -> Call {
    Call { name: name.into(), given, this, known: known().into(), answers: false }
}

/// What a script is told of `place` in Infection's tables.
fn game_table(place: &str) -> Value {
    let noted = Noted::default();
    noted.begin(known().into());
    let table = QUESTIONS.iter().find(|q| q.name == "game_table").unwrap();
    table.ask(&noted, vec![json!(place)]).unwrap()
}

/// Nobody has anything on and no list holds a thing, as in a new game.
fn init(save: &mut SaveData) {
    for who in 0..3 {
        for slot in 0..6 {
            save.set_i16(by_id::spc_param(who) + 0xc8 + 2 * slot, -1);
        }
        for k in 0..40 {
            save.set_i16(by_id::item_list(who) + 4 * k, -1);
            save.set_u8(by_id::item_list(who) + 4 * k + 2, 0xff);
        }
    }
    let orca = by_id::spc_param(2);
    save.set_i16(orca + 0xc8 + 8, 0);
    save.set_i16(orca + 0xd8, 1);
}

/// The page modders read names every hook and every function.
#[test]
fn the_page_has_every_hook_and_function() {
    let page = include_str!("../../../docs/port/mods.md");
    let hooks = HookKind::ALL.iter().map(|k| k.name());
    let functions = FUNCTIONS.iter().map(|f| f.name).chain(QUESTIONS.iter().map(|q| q.name));
    for name in hooks.chain(functions.map(str::to_string)) {
        assert!(page.contains(&format!("| `{name}")), "docs/port/mods.md has no row for {name}");
    }
}

/// The first script on the pages about music and about the air does what they
/// say it does, on a dungeon's floor and nowhere else; the one about buttons
/// while the keyboard is played with; the one about voices for the weapon shop.
#[test]
fn the_pages_scripts_work() {
    let f = Folder::new();
    let first = |page: &'static str| page.split("```lua\n").nth(1).unwrap().split("```").next().unwrap();
    f.rule("page_music", "lua", first(include_str!("../../../docs/port/music.md")))
        .rule("page_air", "lua", first(include_str!("../../../docs/port/air.md")))
        .rule("page_buttons", "lua", first(include_str!("../../../docs/port/buttons.md")))
        .rule("page_voices", "lua", first(include_str!("../../../docs/port/voices.md")))
        .sound();
    for (at, does) in [(Place::Floor { area: AREA, dungeon: 0, floor: 1 }, true), (Place::Field { area: AREA }, false)]
    {
        let hook = Hook::Arrived(Arrived { at, from: None, hidden: Vec::new(), bag: Vec::new() });
        let [music, air] = ["page_music", "page_air"].map(|id| {
            let mut book = book(id, &[]);
            told(&mut book, &hook);
            book
        });
        assert_eq!((music.tune().battle.is_some(), air.air().has_fog()), (does, does), "{at:?}");
    }
    let mut buttons = book("page_buttons", &[]);
    told(&mut buttons, &Hook::Draw(Draw { stage: Stage::Title, at: None }));
    for used in [Used::Keyboard, Used::Pad] {
        let hands = Hands { used, ..Hands::default() };
        let keys = Button::ALL.map(|b| buttons.sign(b, &hands).is_some_and(|shown| shown.key));
        assert_eq!(keys, [used == Used::Keyboard; 8]);
    }
    let mut voices = book("page_voices", &[]);
    for (name, voiced) in [("Weapon Shop", false), ("Weapon Shop", true), ("Item Shop", false)] {
        let speaker = Some(name.to_string());
        let line = LineSaid { speaker, text: "Hi".into(), line: "0000002a".into(), voiced, balloon: false };
        told(&mut voices, &Hook::LineSaid(line));
        let heard = voices.take_cries().iter().any(|c| matches!(c, Cry::Play(_, Sound { voice: true, .. })));
        assert_eq!(heard, name == "Weapon Shop" && !voiced, "{name}, {voiced}");
    }
}

/// The same rule in both languages: the same actions, the same state.
#[test]
fn both_languages_say_the_same() {
    let f = Folder::new();
    f.rule(
        "two_lua",
        "lua",
        "function desktop_entered(e)
            local n = (this.saved and this.saved.n or 0) + 1
            this.saved = { n = n, half = n / 2, first = e.first, of = { this.game, this.region, this.on }, none = {} }
            this.run = if n < 3 then n else nil
            use_item(n, 7) colour({ 1, 2, n }) reveal(n)
            fade('Added', { 0, 0, 0 }) breakables({ 'game', 41, 'broken' }) infection(-n) remove(9)
        end",
    )
    .rule(
        "two_rhai",
        "rhai",
        "fn desktop_entered(e) {
            let n = if this.saved == () { 1 } else { this.saved.n + 1 };
            this.saved = #{ n: n, half: n / 2.0, first: e.first, of: [this.game, this.region, this.on], none: [] };
            this.run = if n < 3 { n };
            use_item(n, 7); colour([1, 2, n]); reveal(n - 1);
            fade(\"Added\", [0, 0, 0]); breakables([\"game\", 41, \"broken\"]); infection(-n); remove(9);
        }",
    )
    .sound();
    let mut books = [book("two_lua", &[]), book("two_rhai", &[])];
    for n in 1..=3 {
        let did = books.each_mut().map(|b| told(b, &entered()));
        assert_eq!(did[0], did[1]);
        // All but the infection, which the book sees to itself here.
        assert_eq!((did[0].len(), &did[0][0]), (6, &Action::UseItem { cat: n, id: 7 }));
        let state = |i: usize| {
            let state = books[i].state(["two_lua", "two_rhai"][i]).unwrap();
            (state.saved::<Value>()["n"].clone(), state.saved::<Value>()["of"].clone(), state.running())
        };
        assert_eq!(state(0), (json!(n), json!([1, "America", true]), n < 3));
        assert_eq!(state(0), state(1));
    }
    assert_eq!(saved(&books[0], "two_lua")["half"], json!(1.5));
    assert_eq!(saved(&books[1], "two_rhai")["half"], json!(1.5));
}

/// Nothing a script sets is there at its next call but its state: a rewind
/// would not take it back.
#[test]
fn only_the_state_outlasts_a_call() {
    let f = Folder::new();
    f.rule(
        "forgets",
        "lua",
        "local mine = 0
        function desktop_entered(e)
            mine += 1
            count = (count or 0) + 1
            e.first, this.on = 5, 6
            local tried = {
                pcall(function() string.mine = 1 end), pcall(function() math.pi = 3 end),
                pcall(function() getmetatable('').mine = 1 end),
            }
            this.saved = { mine = mine, count = count, tried = tried, pi = math.pi > 3.1 }
        end",
    )
    .sound();
    let mut b = book("forgets", &[]);
    for _ in 0..3 {
        told(&mut b, &entered());
        let kept = saved(&b, "forgets");
        assert_eq!((&kept["mine"], &kept["count"], &kept["pi"]), (&json!(1), &json!(1), &json!(true)));
        assert!(kept["tried"].as_array().unwrap().iter().all(|t| t != &json!(true)), "{kept}");
    }
}

/// What is in a script's reach: no file, no other code, no clock, no chance
/// but the port's.
#[test]
fn nothing_else_is_in_reach() {
    let f = Folder::new();
    f.rule(
        "looks_round",
        "lua",
        "function desktop_entered(e)
            this.saved = { io, os, debug, package, load, loadstring, dofile, loadfile, getfenv, setfenv, _G,
                collectgarbage, gcinfo, newproxy, coroutine, math.random, math.randomseed }
        end",
    )
    .sound();
    let mut b = book("looks_round", &[]);
    told(&mut b, &entered());
    assert_eq!(saved(&b, "looks_round"), json!([]), "all nil");
    for (i, line) in ["import \"x\" as x;", "eval(\"1\");", "timestamp();", "rand();", "sleep(3600);", "sleep(3600.5);"]
        .iter()
        .enumerate()
    {
        let (f, id) = (Folder::new(), format!("reaches_{i}"));
        f.rule(&id, "rhai", &format!("fn desktop_entered(e) {{ this.saved = 1; {line} this.saved = 2; }}"));
        // Refused as it is read, or as it runs.
        if all_of(&f.0, false)[0].fault.is_none() {
            let mut b = book(&id, &[]);
            assert!(told(&mut b, &entered()).is_empty());
            assert_eq!(saved(&b, &id), Value::Null, "{line}");
        }
    }
}

/// A script that fails, never ends or takes all the memory: no action, the
/// state as it was, and the next hook reaches it as ever.
#[test]
fn a_call_that_fails_does_nothing() {
    let f = Folder::new();
    let begin = "this.saved = (this.saved or 0) + 1 use_item(1, 1) if e.first then return end";
    let begin_rhai =
        "this.saved = if this.saved == () { 1 } else { this.saved + 1 }; use_item(1, 1); if e.first { return; }";
    let bad = [
        ("ends", "lua", "error('no')"),
        ("loops", "lua", "while true do end"),
        ("catches", "lua", "while true do pcall(function() while true do end end) end"),
        ("recurses", "lua", "local function f() return 1 + f() end f()"),
        ("fills", "lua", "local t = {} while true do t[#t + 1] = string.rep('x', 100000 + #t) end"),
        ("doubles", "lua", "local s = 'x' while true do s ..= s end"),
        ("circles", "lua", "local t = {} t.t = t this.saved = t"),
        ("unfolds", "lua", "local t = {} for _ = 1, 30 do t = { t, t } end this.saved = t"),
        ("repeats", "lua", "local s, t = string.rep('x', 1000000), {} for i = 1, 20000 do t[i] = s end this.saved = t"),
        ("mixes", "lua", "this.saved = { 1, a = 2 }"),
        ("keeps_code", "lua", "this.saved = print"),
        ("misuses", "lua", "use_item('orb')"),
        ("begins_at_0", "lua", "reveal(0)"),
        ("throws", "rhai", "throw \"no\";"),
        ("loops_too", "rhai", "loop {}"),
        ("catches_too", "rhai", "loop { try { loop {} } catch {} }"),
        ("fills_too", "rhai", "let a = [0]; loop { a += a; }"),
        ("doubles_too", "rhai", "let s = \"x\"; loop { s += s; }"),
        ("nests_too", "rhai", "let a = []; for i in 0..40 { a = [a]; } this.saved = a;"),
        ("misuses_too", "rhai", "use_item(\"orb\", 2);"),
        ("slips", "rhai", "e.frist;"),
        ("lets_this_go", "rhai", "this = 5;"),
    ];
    for (id, ending, then) in bad {
        let script = match ending {
            "lua" => format!("function desktop_entered(e) {begin} {then} end"),
            _ => format!("fn desktop_entered(e) {{ {begin_rhai} {then} }}"),
        };
        f.rule(id, ending, &script);
    }
    f.sound();
    for (id, _, then) in bad {
        let mut b = book(id, &[]);
        let one = [Action::UseItem { cat: 1, id: 1 }];
        assert_eq!(told(&mut b, &entered()), one, "{id}");
        let before = b.clone();
        for _ in 0..2 {
            assert_eq!(
                told(&mut b, &Hook::DesktopEntered(DesktopEntered { first: false, areas: 3, ended: false })),
                [],
                "{id}: {then}"
            );
            assert_eq!(b, before, "{id}: {then}");
        }
        assert_eq!((told(&mut b, &entered()), saved(&b, id)), (one.to_vec(), json!(2)), "{id}");
    }
}

/// A list in a list in a list, as deep as Rhai lets it be, is a fault and not
/// the end of the program's stack.
#[test]
fn a_deep_list_is_a_fault() {
    let f = Folder::new();
    // Five lists and five tables further down at a time.
    let deeper = format!("a = {}a{};", "[#{ a: ".repeat(5), "}]".repeat(5));
    let bad = [
        ("too_deep", format!("let a = []; loop {{ {deeper} }}")),
        ("thrown", format!("let a = []; for i in 0..1960 {{ {deeper} }} throw a;")),
        ("in_itself", "let a = []; let f = || a.len(); a.push(f); print(a); this.saved = a;".into()),
    ];
    for (id, script) in &bad {
        f.rule(id, "rhai", &format!("fn desktop_entered(e) {{ use_item(1, 1); {script} }}"));
    }
    f.sound();
    std::thread::scope(|s| {
        for (id, _) in &bad {
            s.spawn(move || assert_eq!(told(&mut book(id, &[]), &entered()), [], "{id}"));
        }
    });
}

/// What the log says of a script's slip names the file and the line.
#[test]
fn a_slip_is_placed() {
    let this = json!({ "on": true, "game": 1, "region": "America", "settings": {}, "saved": null, "run": null });
    let said = |ending: &str, text: &str| {
        let compile = if ending == "lua" { lua::compile } else { rhai::compile };
        let script = compile("a_slip", &Default::default(), &format!("s.{ending}"), text, &this)
            .map_err(|e| format!("compile: {e}"));
        script.and_then(|s| s.call(call("desktop_entered", json!({ "first": true }), this.clone()))).err().unwrap()
    };
    let e = said("lua", "function desktop_entered(e)\n  local x = e.last.part\nend");
    assert!(e.starts_with("s.lua:2: "), "{e}");
    let e = said("lua", "function desktop_entered(e)\n\n  use_item('orb', 2)\nend");
    assert!(e.starts_with("s.lua:3: use_item: invalid type"), "{e}");
    let e = said("lua", "function desktop_entered(e)\n  x = = 2\nend");
    assert!(e.starts_with("compile: s.lua:2: "), "{e}");
    let e = said("rhai", "fn desktop_entered(e) {\n  e.last;\n}");
    assert!(e.starts_with("s.rhai: ") && e.contains("line 2"), "{e}");
    let e = said("rhai", "fn desktop_entered(e) {\n  let x = ;\n}");
    assert!(e.starts_with("compile: s.rhai: ") && e.contains("line 2"), "{e}");
}

/// A table with words for keys is gone through in one order, run after run.
#[test]
fn a_table_keeps_its_order() {
    let words = "alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu nu xi omicron pi rho sigma tau";
    let script = format!(
        "function desktop_entered(e)
            local t, order = {{}}, {{}}
            for w in string.gmatch('{words}', '%a+') do t[w] = #w end
            for w in pairs(t) do order[#order + 1] = w end
            this.saved = table.concat(order, ' ')
        end"
    );
    let f = Folder::new();
    f.rule("orders_a", "lua", &script).rule("orders_b", "lua", &script).sound();
    let order = |id| {
        let mut b = book(id, &[]);
        told(&mut b, &entered());
        saved(&b, id).as_str().unwrap().to_string()
    };
    assert_eq!(order("orders_a"), order("orders_b"));
    // Of a run of the program long ago: the hashes have no seed.
    assert_eq!(order("orders_a"), ORDER);
}

/// [`a_table_keeps_its_order`]'s words as Luau's hashes put them.
const ORDER: &str = "beta sigma eta zeta lambda nu iota theta pi tau kappa gamma rho epsilon omicron xi alpha mu delta";

#[test]
fn a_fault_is_said_and_nothing_registered() {
    let rule = |more: &str| {
        format!(
            "api = 1\nname = \"M\"\n[[rule]]\nid = \"faulty\"\nname = \"F\"\nabout = \"f\"\nscript = \"s.lua\"\n{more}"
        )
    };
    let sound = "function desktop_entered(e) end";
    let fault = |manifest: &str, script: &str| {
        let f = Folder::new();
        f.put("m/mod.toml", manifest).put("m/s.lua", script);
        f.fault()
    };
    let begins = |said: String, want: &str| assert!(said.starts_with(want), "{said}\nnot {want}");
    begins(
        fault("api = 2\nshape = \"new\"", ""),
        "it is made for a later piney apples (its api is 2, this program's 1)",
    );
    begins(fault("api = 1\nname = ", ""), "mod.toml: line 2: ");
    begins(
        fault("api = 1\nname = \"M\"\nid = \"a mod\"", ""),
        "mod.toml: its id, \"a mod\", is letters, digits, - and _ only",
    );
    begins(fault(&rule("colour = 1"), sound), "mod.toml: line 8: unknown field `colour`");
    let setting = "[[rule.setting]]\nname = \"n\"\nlabel = \"N\"\nhelp = \"n\"\n";
    begins(fault(&rule(setting), sound), "mod.toml: faulty's setting n wants one of switch, number and choice");
    let number = format!("{setting}number = {{ default = 9, from = 0, to = 5 }}");
    begins(fault(&rule(&number), sound), "faulty's setting n could not be set");
    let out = |path: &str| rule("").replace("s.lua", path);
    begins(fault(&out("../s.lua"), sound), "mod.toml: the script ../s.lua is not in the mod's folder");
    begins(fault(&out("/etc/s.lua"), sound), "mod.toml: the script /etc/s.lua is not in the mod's folder");
    begins(fault(&out("s.py"), sound), "mod.toml: the script s.py is neither .lua nor .rhai");
    begins(fault(&out("t.lua"), sound), "it has no t.lua");
    begins(
        fault(&rule(""), "function arrives(e) end"),
        "s.lua has a function for none of the hooks (dungeon_entered, ",
    );
    begins(fault(&rule(""), "\u{1b}Lua"), "s.lua:1: ");
    begins(fault(&rule("").replace("faulty", "two words"), sound), "two words is no id for a rule");
    begins(fault(&rule("").replace("faulty", portals_shown::ID), sound), "a rule portals_shown is registered already");
    let f = Folder::new();
    f.put("m/readme.txt", "").put(".hidden/readme.txt", "").put("loose.txt", "");
    begins(f.fault(), "it has no mod.toml");
    f.put("m/mod.toml", "api = 1\nname = \"M\"\nrule = []");
    begins(f.fault(), "it has nothing in it: ");
    assert!(piney_rules::find("faulty").is_none());
}

/// Two mods with one rule: the first by its folder's name has it, and of the
/// other nothing is taken.
#[test]
fn the_first_folder_has_an_id() {
    let f = Folder::new();
    let two = |a: &str, b: &str| {
        let rule = |id| format!("[[rule]]\nid = \"{id}\"\nname = \"R\"\nabout = \"r\"\nscript = \"s.lua\"\n");
        format!("api = 1\nname = \"M\"\n{}{}", rule(a), rule(b))
    };
    let script = "function room_left(e) end function map_drawn(e) end function helper(e) end";
    f.put("b/mod.toml", &two("only_b", "shared")).put("b/s.lua", script);
    f.put("a/mod.toml", &two("shared", "only_a")).put("a/s.lua", script);
    f.put("c/mod.toml", &two("twice", "twice")).put("c/s.lua", script);
    let mods = all_of(&f.0, false);
    let ids: Vec<_> = mods.iter().map(|m| m.rules.iter().map(|r| r.id).collect::<Vec<_>>()).collect();
    assert_eq!(ids, [vec!["shared", "only_a"], vec![], vec![]]);
    assert_eq!(mods[1].fault.as_ref().unwrap().to_string(), "a rule shared is registered already");
    assert_eq!(mods[2].fault.as_ref().unwrap().to_string(), "a rule twice is registered already");
    assert!(piney_rules::find("only_b").is_none() && piney_rules::find("twice").is_none());
    assert_eq!(piney_rules::find("shared").unwrap().manifest().hooks, [HookKind::RoomLeft, HookKind::MapDrawn]);
}

/// A mail's two replies, coloured by what comes of them.
#[test]
fn a_mod_colours_a_reply() {
    use piney_rules::hook::{Answer, ReplyNamed};
    let f = Folder::new();
    f.rule(
        "own_lua",
        "lua",
        "function reply_named(e)
            local this = e.answers[e.answer + 1]
            if this.mails[1] == 87 and not this.ends then colour({ 0, 128, this.friendship }) end
        end",
    );
    f.rule(
        "own_rhai",
        "rhai",
        "fn reply_named(e) {
            let this_one = e.answers[e.answer];
            if this_one.mails.len > 0 && this_one.mails[0] == 87 && !this_one.ends {
                colour([0, 128, this_one.friendship]);
            }
        }",
    );
    f.sound();
    let ends = Answer { ends: true, ..Answer::default() };
    let answers = [ends, Answer { mails: vec![87], friendship: 10, ends: false }];
    for id in ["own_lua", "own_rhai"] {
        let (mut b, mut save) = (book(id, &[]), SaveData::new());
        let said = [0, 1].map(|answer| {
            let named = ReplyNamed { mail: 86, port: None, answer, answers: answers.clone() };
            b.hook(Volume::Inf, &Hook::ReplyNamed(named), &mut save)
        });
        assert_eq!(said, [vec![], vec![Action::Colour([0, 128, 10])]], "{id}");
    }
}

/// What a script costs at the hooks told every frame, for docs/port/mods.md:
/// a name of a list with a full bag, and a map with 60 marks. Run by hand
/// (`--release -- --ignored --nocapture`).
#[test]
#[ignore = "a measurement"]
fn what_a_call_costs() {
    use piney_rules::hook::{Item, ItemNamed, Wearer};
    let f = Folder::new();
    let lua = "function item_named(e)
            local best = 0
            for _, i in e.bag do best = math.max(best, i.adds.physical.attack) end
            if e.item.adds.physical.attack >= best then colour({ 0, 128, 0 }) end
        end
        function map_drawn(e)
            for i, mark in e.hidden do if mark.what == 'Thing' then reveal(i) end end
        end";
    let rhai = "fn item_named(e) {
            let best = 0;
            for i in e.bag { if i.adds.physical.attack > best { best = i.adds.physical.attack; } }
            if e.item.adds.physical.attack >= best { colour([0, 128, 0]); }
        }
        fn map_drawn(e) { for (mark, i) in e.hidden { if type_of(mark) == \"map\" { reveal(i); } } }";
    f.rule("cost_lua", "lua", lua).rule("cost_rhai", "rhai", rhai);
    f.sound();
    let item = Item { cat: 1, id: 4, level: 7, ..Item::default() };
    let wearers = (0..3).map(|member| Wearer { member, weapon: 1, weight: 3, worn: vec![item; 5] }).collect();
    let named = ItemNamed { menu: 5, item, greyed: false, member: None, worn: false, wearers, bag: vec![item; 40] };
    let hidden = marks().into_iter().cycle().take(60).collect();
    let hooks =
        [("item_named", Hook::ItemNamed(named)), ("map_drawn", Hook::MapDrawn(MapDrawn { map: Map::Field, hidden }))];
    for id in ["cost_lua", "cost_rhai"] {
        for (name, hook) in &hooks {
            let (mut b, mut save) = (book(id, &[]), SaveData::new());
            let start = std::time::Instant::now();
            for _ in 0..2000 {
                assert!(!b.hook(Volume::Inf, hook, &mut save).is_empty());
            }
            println!("{id} {name}: {:.0} us", start.elapsed().as_secs_f64() * 1e6 / 2000.0);
        }
    }
}

/// A mod's own picture is the PNG beside its manifest; one that is none, or
/// too large, leaves the mod as it is without.
#[test]
fn a_mod_has_an_icon() {
    let f = Folder::new();
    let png = |w: u32, h: u32| piney_data::png::encode(w, h, &vec![255; (w * h * 4) as usize]);
    for (id, icon) in [("a", None), ("b", Some(png(64, 64))), ("c", Some(png(513, 8))), ("d", Some(b"GIF89a".to_vec()))]
    {
        f.rule(id, "lua", "function draw() end");
        if let Some(icon) = icon {
            std::fs::write(f.0.join(id).join(ICON), icon).unwrap();
        }
    }
    let mods = f.sound();
    let icons: Vec<_> = mods.iter().map(|m| m.icon.clone()).collect();
    assert_eq!(icons, [None, Some(f.0.join("b").join(ICON)), None, None]);
}

/// A mod made for pictures alone is sound, and what its player has written
/// in it stays.
#[test]
fn a_mod_is_made_for_pictures() {
    let f = Folder::new();
    let make = || for_textures(&f.0, ".Kite's \u{e9}dition", "About it.").unwrap();
    let dir = make();
    let mods = f.sound();
    let [m] = &mods[..] else { panic!("{} mods", mods.len()) };
    assert_eq!((m.folder.as_str(), m.about.as_str()), ("Kite's \u{e9}dition", "About it."));
    assert_eq!((m.name.as_str(), &m.textures), (".Kite's \u{e9}dition", &Some(dir.join(TEXTURES))));
    std::fs::write(dir.join(MANIFEST), "api = 1\nname = \"Mine\"\n").unwrap();
    assert_eq!(make(), dir);
    assert_eq!(f.sound()[0].name, "Mine");
}
