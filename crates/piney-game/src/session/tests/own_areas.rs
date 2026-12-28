//! Not the game's: an address that leads where a rule has it lead
//! (docs/port/areas.md), from the Chaos Gate to the dungeon and back.
//! `PINEY_SHOTS=DIR` keeps pictures.

use std::sync::Once;

use piney_input::Buttons;
use piney_rules::area::{FieldKind, Time, Weather, Wish};
use piney_rules::{Action, Cx, Hook, HookKind, Manifest, Rule, State};
use piney_world::area::kind;
use piney_world::dungeon::DungeonArea;

use super::no_cheese as nc;
use super::own_menus::shot;
use super::quick_slots::until;
use super::ride::{field_words, new_game_in_field};
use super::town06::{area_mut, arrive, down, menus, open};
use super::*;

const ATLAS: &str = "atlas";
const WARP_HISTORY: i16 = 60;
/// Dun Loireag, and its server.
const TOWN: i32 = 1;

/// What the test's rule has the address be.
const THERE: Wish = Wish {
    field: Some(FieldKind::Autumn),
    weather: Some(Weather::Storm),
    time: Some(Time::Night),
    level: Some(4),
    foes: Some(-9),
    items: None,
    hills: Some(0),
    scenery: None,
    circles: None,
    floors: Some(1),
    rooms: Some(4),
    dungeon: Some(3),
    corrupted: Some(true),
    seed: Some(20),
};

struct Atlas;

static MANIFEST: Manifest = Manifest {
    id: ATLAS,
    name: "Atlas",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::AreaMade],
    settings: &[],
};

impl Rule for Atlas {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    /// Every area of keywords is this one, and the last it heard of is kept.
    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let Hook::AreaMade(made) = hook else { return Vec::new() };
        state.set_saved(&Some(*made));
        vec![Action::MakeArea(THERE)]
    }
}

/// To the gate's question about the newest address of Warp History.
pub(super) fn asked(s: &mut Session, pad: &mut Pad, disc: &str) {
    let v = volume_of(&s.env.iso);
    open(s, pad, WARP_HISTORY, 2);
    down(s, pad, confirm(v), 1);
    for _ in 0..200 {
        down(s, pad, Buttons::NONE, 1);
        if menus(s).proccess == 4 {
            down(s, pad, Buttons::NONE, 40);
            return;
        }
    }
    panic!("{disc}: menu {} step {}", menus(s).menu, menus(s).proccess);
}

#[test]
fn an_address_leads_where_a_rule_has_it_lead() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Atlas).unwrap());
    for disc in ["infection", "infection-jp", "outbreak-jp", "quarantine"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let mut pad = Pad::default();
        s.console("god");
        let words = field_words(disc, TOWN).unwrap();
        let save = &mut area_mut(&mut s).world_mut().state_mut();
        save.operate = 0;
        let newest = piney_fieldui::menus::gate::GATE_RECORD + 80 * TOWN as usize;
        save.save.set_i32(newest, words[0] * 1_000_000 + words[1] * 1000 + words[2]);
        down(&mut s, &mut pad, Buttons::NONE, 60);
        area_mut(&mut s).world_mut().change_area(kind::TOWN, TOWN);
        arrive(&mut s, &mut pad, (kind::TOWN, TOWN, TOWN));

        // The gate shows the game's, and with the rule on the rule's.
        asked(&mut s, &mut pad, disc);
        let games = menus(&s).generated.clone();
        assert!(games.ids == words && games.attrs.field_type != FieldKind::Autumn as i32, "{disc}: {games:?}");
        down(&mut s, &mut pad, cancel(v), 1);
        down(&mut s, &mut pad, Buttons::NONE, 60);
        down(&mut s, &mut pad, cancel(v), 1);
        down(&mut s, &mut pad, Buttons::NONE, 60);
        s.console("rule atlas on");
        asked(&mut s, &mut pad, disc);
        let rules = menus(&s).generated.clone();
        assert_eq!((rules.ids, rules.seed, rules.event), (words, games.seed, 0), "{disc}");
        assert_eq!((rules.attrs.field_type, rules.attrs.area_level, rules.attrs.enemy_ofs), (9, 4, -9), "{disc}");
        assert_eq!(rules.attrs.item_ofs, games.attrs.item_ofs, "{disc}: not asked for");
        let heard =
            nc::world(&s).state().rules.state(ATLAS).and_then(State::saved::<Option<piney_rules::hook::AreaMade>>);
        let heard = heard.expect("told");
        assert_eq!((heard.area.words, heard.area.server, heard.area.field), (words, TOWN, 0), "{disc}");
        assert_eq!(heard.plan.field as i32, games.attrs.field_type, "{disc}: told what the words make");
        shot(&mut s, &format!("{disc}-area-gate"));

        // There: the field, and the dungeon under it.
        down(&mut s, &mut pad, confirm(v), 1);
        arrive(&mut s, &mut pad, (kind::FIELD, TOWN, TOWN));
        let wm = *nc::world(&s).world_man();
        assert_eq!((wm.words, wm.field_type, wm.hack, wm.area_level), (words, 9, 3, 4), "{disc}");
        assert_eq!((wm.dungeon_type, wm.level_max, wm.room_max), ([7, 0, 0], 1, 4), "{disc}");
        assert_eq!(menus(&s).generated.attrs, wm.attrs(), "{disc}: Area Information");
        shot(&mut s, &format!("{disc}-area-field"));
        let mut s = nc::through_a_state_file(&s.env.iso.clone(), s, "area");
        assert_eq!(*nc::world(&s).world_man(), wm, "{disc}: the state file's");
        area_mut(&mut s).world_mut().change_area(kind::DUNGEON, 0);
        arrive(&mut s, &mut pad, (kind::DUNGEON, TOWN, TOWN));
        let rooms = |d: &DungeonArea| d.floors[0].rooms.iter().filter(|r| r.made).count();
        let floors = nc::dungeon_at(&s, 30).map(|d| (d.dtype, d.floors.len(), rooms(d)));
        assert!(matches!(floors, Some((7, 1, 4..=8))), "{disc}: {floors:?}");
        shot(&mut s, &format!("{disc}-area-dungeon"));
        area_mut(&mut s).world_mut().change_area(kind::FIELD, 0);
        arrive(&mut s, &mut pad, (kind::FIELD, TOWN, TOWN));
        assert_eq!((nc::world(&s).world_man().hack, nc::world(&s).world_man().own), (3, wm.own), "{disc}: back up");
    }
}

/// The example mod `mods/white-devil`, played: the mail in Mac Anu, the gate,
/// the field in the snow and what stands in it, and the book it leaves.
#[test]
fn the_white_devil_waits_in_the_snow() {
    use piney_battle::enemy::entry::Kind;
    const DEVIL: &str = "white_devil";
    crate::test_mods::load();
    for disc in ["infection", "infection-jp"] {
        let Some((mut s, _)) = new_game_in_field(disc) else { continue };
        let v = volume_of(&s.env.iso);
        let mut pad = Pad::default();
        s.console("god");
        s.console("rule white_devil on");
        area_mut(&mut s).world_mut().state_mut().operate = 0;
        down(&mut s, &mut pad, Buttons::NONE, 60);
        area_mut(&mut s).world_mut().change_area(kind::TOWN, 0);
        arrive(&mut s, &mut pad, (kind::TOWN, 0, 0));
        let gone = |s: &Session| nc::world(s).state().rules.state(DEVIL).and_then(State::saved::<Option<String>>);
        until(&mut s, &mut pad, "no mail", |s| gone(s).as_deref() == Some("told"));
        let save = &mut area_mut(&mut s).world_mut().state_mut().save;
        assert!([10, 24, 31].into_iter().all(|n| save.word(n)), "{disc}: the words are his");
        save.set_i32(piney_fieldui::menus::gate::GATE_RECORD, 10_024_031);
        asked(&mut s, &mut pad, disc);
        shot(&mut s, &format!("{disc}-devil-gate"));
        down(&mut s, &mut pad, confirm(v), 1);
        arrive(&mut s, &mut pad, (kind::FIELD, 0, 0));

        let devil = |s: &Session| {
            let c = nc::world(s).combat();
            c.ctrl
                .list(Kind::Enemy)
                .into_iter()
                .find(|&i| c.scene.chars[i].foe_state().and_then(|f| f.own.as_deref()).is_some_and(|o| o.rule == DEVIL))
        };
        until(&mut s, &mut pad, "nothing in the snow", |s| devil(s).is_some());
        down(&mut s, &mut pad, Buttons::NONE, 60);
        let i = devil(&s).unwrap();
        let ch = &nc::world(&s).combat().scene.chars[i];
        assert_eq!((ch.shown_name(), ch.level()), (b"White Devil".to_vec(), 3), "{disc}");
        shot(&mut s, &format!("{disc}-devil-field"));
        // It howls from where it is, with a recording the mod has.
        let howls = |s: &Session| match nc::world(s).state().rules.lasting() {
            [(by, sound)] => Some((by.clone(), sound.what.clone())),
            _ => None,
        };
        let howl = piney_rules::sound::Source::Own("white-devil-howl".into());
        assert_eq!(howls(&s), Some((DEVIL.into(), howl)), "{disc}");
        assert!(nc::world(&s).whereabouts(DEVIL, "devil").is_some(), "{disc}");
        let sounds = std::path::Path::new("white-devil/sounds");
        let mut mods = piney_mods::loaded().iter().filter_map(|m| m.sounds.as_ref());
        assert!(mods.any(|dir| dir.ends_with(sounds)), "{disc}");
        let kept = std::path::Path::new(crate::test_mods::EXAMPLES).join(sounds);
        assert!(kept.join("white-devil-howl.ogg").is_file());

        // It falls, and a book lies there.
        let boxes = nc::world(&s).combat().ctrl.list(Kind::Gimmick).len();
        let kite = nc::world(&s).combat().who(0).expect("Kite");
        nc::world_mut(&mut s).entry_affect(i, Some(kite), 1, [9999, 0, 0]);
        until(&mut s, &mut pad, "it does not fall", |s| gone(s).as_deref() == Some("done"));
        down(&mut s, &mut pad, Buttons::NONE, 5);
        assert_eq!(howls(&s), None, "{disc}");
        let c = nc::world(&s).combat();
        let all = c.ctrl.list(Kind::Gimmick);
        assert_eq!(all.len(), boxes + 1, "{disc}");
        let left = c.ctrl.entry_obj(*all.last().unwrap()).unwrap();
        assert_eq!(left.ent.param[1], 12 << 16 | 19, "{disc}");
    }
}
