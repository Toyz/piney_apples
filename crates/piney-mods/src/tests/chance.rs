//! Chance for the scripts: `random`, a rule's own dice, and `random_for`, the
//! number that goes with a text; and the example mod made of both.

use piney_rules::chance::{Dice, of_text};
use piney_rules::hook::{FoesChosen, ItemShown, Source, StoryEnded};
use piney_rules::sidecar;

use super::*;

/// A rule that keeps five throws at each desktop, and fails after them where
/// its setting is on.
fn thrower(f: &Folder, id: &str, ending: &str) {
    let script = match ending {
        "lua" => {
            "function desktop_entered(e)
                local now = {}
                for i = 1, 5 do now[i] = random(1, 1000) end
                this.saved = { now = now, of = { random_for('one', 1, 1000), random_for(7, -5, 5), random_for('7', -5, 5) } }
                if e.ended then error('no') end
            end"
        }
        _ => {
            "fn desktop_entered(e) {
                let now = [];
                for i in 0..5 { now.push(random(1, 1000)); }
                this.saved = #{ now: now, of: [random_for(`one`, 1, 1000), random_for(7, -5, 5), random_for(`7`, -5, 5)] };
                if e.ended { throw `no`; }
            }"
        }
    };
    f.rule(id, ending, script);
}

/// A rule throws on from call to call, as its dice alone do from the frame of
/// the first throw: so a copy of the book, which is what a save state and the
/// rewind have, throws the same. A call that fails has thrown nothing, and a
/// load begins again.
#[test]
fn a_script_throws_its_rules_dice() {
    let f = Folder::new();
    let both = [("throws_lua", "lua"), ("throws_rhai", "rhai")];
    both.iter().for_each(|(id, ending)| thrower(&f, id, ending));
    f.sound();
    for (id, _) in both {
        let mut dice = Dice::default();
        let mut five = || json!([0; 5].map(|_| dice.throw(id, 700, 1..=1000).unwrap()));
        let now = |b: &mut Book, hook: &Hook| {
            told(b, hook);
            saved(b, id)["now"].clone()
        };
        let mut b = book(id, &[]);
        b.frame = 700;
        let first = now(&mut b, &entered());
        assert_eq!(first, five());
        b.frame = 900;
        let mut copy = b.clone();
        let fails = Hook::DesktopEntered(DesktopEntered { first: true, areas: 0, ended: true });
        assert_eq!(now(&mut copy, &fails), first, "a fault keeps nothing");
        let second = five();
        assert_ne!(first, second);
        assert_eq!(now(&mut copy, &entered()), second);
        assert_eq!(now(&mut b, &entered()), second);
        let texts = [of_text("one", 1..=1000), of_text("7", -5..=5), of_text("7", -5..=5)];
        assert_eq!(saved(&b, id)["of"], json!(texts), "{id}");
        b.loaded(Volume::Inf, sidecar::Read::default(), &mut SaveData::new());
        b.frame = 700;
        assert_eq!(now(&mut b, &entered()), first, "after a load");
    }
}

/// What a rule throws as another calls it, it has thrown.
#[test]
fn the_called_rule_throws_its_own() {
    let f = Folder::new();
    let offers = "api = 1\nname = \"croupier\"\n[[rule]]\nid = \"croupier\"\nname = \"croupier\"\nabout = \"a test's\"\non = false\nscript = \"s.lua\"\noffers = [\"throw\"]\n";
    f.put("croupier/mod.toml", offers).put("croupier/s.lua", "function throw(most) return random(1, most) end");
    f.rule(
        "gambler",
        "lua",
        "function desktop_entered(e)
            this.saved = { call_rule('croupier', 'throw', 1000), call_rule('croupier', 'throw', 1000), random(1, 1000) }
        end",
    )
    .sound();
    let mut b = book("gambler", &[]);
    let mut config = Config::none_on();
    for id in ["gambler", "croupier"] {
        config.apply_line(&format!("rule {id} on")).unwrap();
    }
    b.configure(&config);
    let (mut theirs, mut own) = (Dice::default(), Dice::default());
    for _ in 0..2 {
        told(&mut b, &entered());
        let mut their = || theirs.throw("croupier", 0, 1..=1000);
        assert_eq!(saved(&b, "gambler"), json!([their(), their(), own.throw("gambler", 0, 1..=1000)]));
    }
}

/// A range with nothing in it, a fraction and a throw outside of a hook's
/// function are faults, and are told.
#[test]
fn a_throw_of_nothing_is_a_fault() {
    let ask = |name: &str, given: Value| {
        let noted = Noted::default();
        noted.begin(known().into());
        let q = QUESTIONS.iter().find(|q| q.name == name).unwrap();
        q.ask(&noted, given.as_array().unwrap().clone())
    };
    assert_eq!(ask("random", json!([4, 4])), Ok(json!(4)));
    assert_eq!(ask("random", json!([5, 4])), Err("random: there is no number from 5 to 4".into()));
    assert_eq!(ask("random_for", json!(["a", 5, 4])), Err("random_for: there is no number from 5 to 4".into()));
    assert!(ask("random", json!([0.5, 4])).is_err());
    let why = ask("random_for", json!([[1], 1, 4])).unwrap_err();
    assert!(why.contains("a text or a whole number first"), "{why}");
    let f = Folder::new();
    f.rule("too_early", "lua", "local lucky = random(1, 6) function desktop_entered(e) end");
    assert!(f.fault().contains("random can only be asked in a hook's function"), "{}", f.fault());
}

/// The example: an item found becomes another of its kind and worth, a foe
/// another the game's areas have of about its level, all of it by the seed.
#[test]
fn the_randomizer_goes_by_its_seed() {
    examples();
    if !has_tables(Volume::Inf) {
        eprintln!("skipped: no tables");
        return;
    }
    let found = |b: &mut Book, v, from, cat, id| {
        let item = Carried { cat, id, count: 1 };
        match &b.hook(v, &Hook::ItemShown(ItemShown { item, from, room: true }), &mut SaveData::new())[..] {
            [] => None,
            &[Action::Instead([c, now])] if c == cat => Some(now),
            other => panic!("{other:?}"),
        }
    };
    let met = |b: &mut Book, v, rows: &[i32]| {
        let at = Place::Field { area: AREA };
        let hook = Hook::FoesChosen(FoesChosen { at, level: 1, foes: rows.to_vec() });
        match &b.hook(v, &hook, &mut SaveData::new())[..] {
            [Action::Foes(now)] => now.clone(),
            other => panic!("{other:?}"),
        }
    };
    let chests =
        |b: &mut Book| (0..60).map(|id| found(b, Volume::Inf, Source::Chest, 0, id).unwrap()).collect::<Vec<_>>();
    let (mut b, mut again, mut other) = (
        book("randomizer", &["seed 7".into()]),
        book("randomizer", &["seed 7".into()]),
        book("randomizer", &["seed 8".into()]),
    );
    other.frame = 9;
    again.frame = 99;
    let all = chests(&mut b);
    assert_eq!(all, chests(&mut again));
    assert_ne!(all, chests(&mut other));
    let price = |id: i32| game_table(&format!("battle.weapon1.{id}.price")).as_i64().unwrap();
    for (was, now) in (0..).zip(&all) {
        assert!(price(was) <= 2 * price(*now) && price(*now) <= 2 * price(was), "{was} {now}");
    }
    for v in [Volume::Inf, Volume::Mut, Volume::Out, Volume::Qua].into_iter().filter(|&v| has_tables(v)) {
        // Infection has two blades with a Japanese name alone, past what is found.
        for (cat, id) in (0..15).flat_map(|cat| (0..20).map(move |id| (cat, id))).chain([(0, 80), (0, 81)]) {
            let now = found(&mut b, v, Source::Chest, cat, id);
            assert!(now.is_none_or(|now| cat > 0 || now < 80), "{v:?} {cat} {id}: {now:?}");
            // No chest of Infection's holds a book.
            assert!(now.is_some() || id > 0 || cat == 12, "{v:?} {cat}: nothing like the first");
        }
        assert_eq!(found(&mut b, v, Source::Chest, bag::IMPORTANT, 0), None, "a key item");
        assert_eq!(found(&mut b, v, Source::Event, 0, 0), None, "the story's");
        let now = met(&mut b, v, &[130, 268, 185]);
        assert_eq!(now.len(), 3);
        assert_eq!(now, met(&mut again, v, &[130, 268, 185]));
    }
    let level = |row: i32| game_table(&format!("battle.enemies.{row}.param.base.level")).as_i64().unwrap();
    let rows = [130, 185, 268, 1, 80];
    for (was, now) in rows.iter().zip(met(&mut b, Volume::Inf, &rows)) {
        assert!(level(*was).abs_diff(level(now)) <= 3 && level(now) > 0 && !(131..=138).contains(&now), "{was} {now}");
    }
    // At 0 a game has one of its own, told and kept.
    let own = |frame| {
        let mut b = book("randomizer", &[]);
        b.frame = frame;
        told(&mut b, &entered());
        let seed = saved(&b, "randomizer")["seed"].as_i64().unwrap();
        assert_eq!(b.take_notes(), [Note::Text(format!("Randomizer: seed {seed}"))]);
        let same = book("randomizer", &[format!("seed {seed}")]);
        assert_eq!(chests(&mut b), chests(&mut { same }));
        seed
    };
    assert_eq!(own(500), own(500));
    assert!((501..510).any(|frame| own(frame) != own(500)));
    let mut off = book("randomizer", &["items off".into(), "foes off".into()]);
    assert_eq!(found(&mut off, Volume::Inf, Source::Chest, 0, 0), None);
    let hook = Hook::FoesChosen(FoesChosen { at: Place::Field { area: AREA }, level: 1, foes: vec![130] });
    assert_eq!(told(&mut off, &hook), []);
}

/// The pages' scripts do what they say: a blessing for some fights, a chest's
/// drink that is the same each time, and a class that waits for its event.
#[test]
fn the_pages_scripts_of_chance_and_of_events_work() {
    let scripts = |page: &'static str, after: &str| {
        let (_, part) = page.split_once(after).unwrap();
        part.split("```lua\n").skip(1).map(|s| s.split("```").next().unwrap()).collect::<Vec<_>>()
    };
    let chance = scripts(include_str!("../../../../docs/port/mods.md"), "### Chance");
    let classes = scripts(include_str!("../../../../docs/port/classes.md"), "## A class that has to be earned");
    let f = Folder::new();
    f.rule("page_blessing", "lua", chance[0]).rule("page_drinks", "lua", chance[1]).rule(
        "page_class",
        "lua",
        classes[0],
    );
    f.sound();
    let mut b = book("page_blessing", &[]);
    for _ in 0..400 {
        told(&mut b, &Hook::FightBegan(FightBegan { party: Vec::new(), at: None }));
    }
    assert!((70..130).contains(&b.take_deeds().len()));
    let mut b = book("page_drinks", &[]);
    let mut drink = |id| {
        let item = Carried { cat: 10, id, count: 1 };
        let does = told(&mut b, &Hook::ItemShown(ItemShown { item, from: Source::Chest, room: true }));
        let [Action::Instead([10, now])] = does[..] else { panic!("{does:?}") };
        now
    };
    let all: Vec<_> = (0..24).map(&mut drink).collect();
    assert_eq!(all, (0..24).map(&mut drink).collect::<Vec<_>>());
    assert!(all.iter().all(|n| (0..24).contains(n)) && all.iter().any(|n| *n != all[0]), "{all:?}");

    let (mut b, mut save) = (book("page_class", &[]), SaveData::new());
    let chosen = |value: Value| {
        let menu = if value.is_null() { "Personal" } else { "class" };
        Hook::MenuAnswered(MenuAnswered { menu: menu.into(), value, at: None })
    };
    let shut = |b: &mut Book, save: &mut SaveData| {
        b.hook(Volume::Inf, &chosen(Value::Null), save);
        b.take_menu().unwrap().menu.rows.iter().map(|r| r.grey).collect::<Vec<_>>()
    };
    assert_eq!(shut(&mut b, &mut save), [false, true, true]);
    save.set_event_flag(11, piney_data::save::EVENT_DONE);
    assert_eq!(shut(&mut b, &mut save), [false, false, true]);
    b.hook(Volume::Inf, &Hook::StoryEnded(StoryEnded { event: 11, at: None }), &mut save);
    assert_eq!(b.take_notes(), [Note::Text("Kite can be a Heavy Blade now.".into())]);
    b.hook(Volume::Inf, &chosen(json!("heavy_blade")), &mut save);
    assert_eq!(b.take_classes().len(), 1);
}
