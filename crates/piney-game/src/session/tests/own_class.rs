//! Not the game's: a character made one of another class by a rule while the
//! game runs (docs/port/classes.md): what is in whose hand, how they fight with
//! it, and what is left of it in the next place.

use std::sync::Once;

use piney_battle::param::{job_weapon, ty};
use piney_battle::rules::skill::bits;
use piney_data::names::{OBJ_T0_L_HAND, OBJ_T0_R_HAND};
use piney_data::save::{Class, Stock};
use piney_data::volume::Volume;
use piney_fieldui::ctrl::MENU_PERSONAL_FIELD;
use piney_fieldui::menus::own::MENUS;
use piney_input::Buttons;
use piney_rules::harm::{Share, Side};
use piney_rules::hook::{HookKind, Target};
use piney_rules::put::Habits;
use piney_rules::{Action, Cx, Hook, Manifest, Rule, State};

use super::area15::hold_frame;
use super::foe_habits::{drill, foe, put};
use super::no_cheese as nc;
use super::own_menus::{push, up};
use super::own_weapon::{EQUIPMENT, go, has};
use super::quick_slots::{down, menus, plays, until};
use super::ride::field_with_party;
use super::*;

const GUILD: &str = "guild";
const GOBLIN: i32 = 130;
const KITE: i32 = 0;
const MIA: i32 = 1;
/// The acts of Kite's arts, by the skill's type (`kite::skill_state`).
const ARTS: std::ops::RangeInclusive<i16> = 17..=21;

/// Makes of whom the test names what it says, once, and counts Kite's blows,
/// which take nothing, for the foe is to outlive them all.
struct Guild;

static MANIFEST: Manifest = Manifest {
    id: GUILD,
    name: "Guild",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn, HookKind::BlowLanded],
    settings: &[],
};

type Wanted = Option<(i32, Class, Option<i32>)>;
/// What is asked for, and how many blows have landed and missed.
type Kept = (Wanted, [u32; 2]);

impl Rule for Guild {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        let (wanted, mut blows) = state.saved::<Kept>();
        if let Hook::BlowLanded(b) = hook {
            if b.by == Some(Target::Member(KITE)) {
                blows[usize::from(b.amount.is_none())] += 1;
            }
            state.set_saved::<Kept>(&(wanted, blows));
            return Vec::new();
        }
        state.set_saved::<Kept>(&(None, blows));
        let harmless = Action::ScaleHarm(Share { by: Side::Party, on: Side::Foes, percent: 0 });
        let class = wanted.map(|(member, class, weapon)| Action::SetClass { member, class, weapon });
        [harmless].into_iter().chain(class).collect()
    }
}

fn ask(s: &mut Session, member: i32, class: Class, weapon: Option<i32>) {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Guild).expect("the toy rule"));
    s.console("rule guild on");
    let blows = blows(s);
    let guild = nc::world_mut(s).state_mut().rules.state_mut(GUILD);
    guild.set_saved::<Kept>(&(Some((member, class, weapon)), blows));
}

/// How many of Kite's blows have landed, and how many reached and missed.
fn blows(s: &Session) -> [u32; 2] {
    nc::world(s).state().rules.state(GUILD).map(|g| g.saved::<Kept>().1).unwrap_or_default()
}

fn class(s: &Session, member: i32) -> Option<Class> {
    nc::world(s).state().save.class(member as usize)
}

/// What a member holds, right and left, as a mod may call it.
fn hands(s: &Session, member: i32) -> [Option<String>; 2] {
    let body = &nc::world(s).combat().member_actor(member).expect("in the party").ch.body;
    [OBJ_T0_R_HAND, OBJ_T0_L_HAND].map(|hand| {
        let node = body.node(hand).expect("a hand");
        body.attached.iter().find(|a| a.node == node).and_then(|a| a.item.clone())
    })
}

/// How row `row` of the class's weapons is held.
fn held(class: Class, row: i32) -> [Option<String>; 2] {
    let one = || Some(format!("weapon{}.{row}", class.job() + 1));
    match class {
        Class::TwinBlade => [one(), one()],
        Class::HeavyAxeman => [None, one()],
        _ => [one(), None],
    }
}

/// The rows of the class's weapons in Kite's bag.
fn carried(s: &Session, class: Class) -> Vec<i32> {
    let (cat, _) = job_weapon(class.job().into());
    let bag = nc::world(s).state().save.stock(Stock::Bag(KITE as usize));
    bag.filter(|h| i32::from(h.category) == cat).map(|h| h.id.into()).collect()
}

/// The first weapon of the class with an art, and the art.
fn with_an_art(s: &Session, class: Class) -> Option<(i32, i32)> {
    let t = &nc::world(s).combat().data.t;
    let art = |n: i32| t.skill(n).is_some_and(|k| k.ty & bits::PHYSICAL != 0);
    (0..200).find_map(|row| {
        let skills = t.job_weapon(class.job().into(), row)?.skill_id;
        skills.into_iter().map(i32::from).find(|&n| n > 1 && art(n)).map(|n| (row, n))
    })
}

/// Skill `sid` of Kite's on the foe, both of them kept up: the acts he goes
/// through until he stands again, the blows that land and that miss by the
/// game's own dice, and the frames his weapon leaves a trail.
fn strikes(s: &mut Session, pad: &mut Pad, sid: i32) -> (Vec<i16>, [u32; 2], usize) {
    let (mut acts, mut trails) = (Vec::new(), 0);
    let had = blows(s);
    for n in 0..400 {
        let (it, ..) = foe(s, 0).expect("the Goblin");
        let w = nc::world_mut(s);
        for ch in &mut w.combat_mut().scene.chars {
            (ch.hp, ch.max_hp, ch.sp, ch.max_sp) = (9999, 9999, 999, 999);
        }
        let kite = w.combat().who(KITE).expect("Kite");
        if n % 30 == 0 && acts.is_empty() {
            w.player_skill_request(Some(it), sid);
        }
        down(s, pad, Buttons::NONE, 1);
        let c = nc::world(s).combat();
        let act = c.scene.chars[kite].spc_char.act_num;
        let arms = c.member_actor(KITE).and_then(|a| a.weapon.as_ref());
        trails += usize::from(!acts.is_empty() && arms.is_some_and(|a| !a.strips.is_empty()));
        match act {
            5.. if acts.last() != Some(&act) => acts.push(act),
            ..5 if !acts.is_empty() => break,
            _ => {}
        }
    }
    let now = blows(s);
    (acts, [now[0] - had[0], now[1] - had[1]], trails)
}

/// On every disc Kite is of each class in turn, in a fight: its weapon in the
/// hand it is held in and nothing in the other, a plain swing that gets to the
/// foe and an art of the weapon's. Himself again he has his two blades. What he
/// is he is in the next place too.
#[test]
fn he_fights_as_one_of_each_class() {
    for v in Volume::PLAYED {
        let Some((mut s, _)) = field_with_party(v.dir(), &[MIA]) else { continue };
        let (s, mut pad) = (&mut s, Pad::default());
        until(s, &mut pad, "not in play", plays);
        let own = i32::from(piney_battle::param::SpcParam::from_save(&nc::world(s).state().save, 0).equipment[4]);
        assert_eq!(hands(s, KITE), held(Class::TwinBlade, own), "{v}");
        drill(s);
        put(s, &mut pad, &[(GOBLIN, Habits { sees: Some(0), ..Habits::default() }, [200, 0])]);
        for of in Class::ALL.into_iter().rev() {
            // A Wavemaster's have spells alone.
            let (row, art) = with_an_art(s, of).map_or((3, None), |(row, art)| (row, Some(art)));
            ask(s, KITE, of, Some(row));
            until(s, &mut pad, "still what he was", |s| class(s, KITE) == Some(of));
            assert_eq!(hands(s, KITE), held(of, row), "{v}: a {of:?}");
            down(s, &mut pad, Buttons::NONE, 5);
            own_menus::shot(s, &format!("class-{}-{of:?}", v.dir()));
            let c = nc::world(s).combat();
            let ch = &c.scene.chars[c.who(KITE).unwrap()];
            assert_eq!((ch.spc().unwrap().job, ch.base().ty & ty::PC != 0), (of.job(), true), "{v}: in the fight");
            let swung = strikes(s, &mut pad, 1);
            let done = art.map(|art| strikes(s, &mut pad, art));
            println!("{v}: a {of:?} with row {row}: {swung:?}, skill {art:?} {done:?}");
            assert!(swung.1 != [0, 0] && swung.2 > 0, "{v}: a {of:?} swings {swung:?}");
            let Some((acts, blows, trails)) = done else { continue };
            let did = acts.iter().any(|a| ARTS.contains(a));
            assert!(did && blows != [0, 0] && trails > 0, "{v}: {of:?} {acts:?} {blows:?} {trails}");
        }
        assert_eq!(has(s, 0, own as i16), i32::from(with_an_art(s, Class::TwinBlade).unwrap().0 != own), "{v}");

        ask(s, KITE, Class::HeavyAxeman, None);
        until(s, &mut pad, "no axeman", |s| class(s, KITE) == Some(Class::HeavyAxeman));
        ask(s, MIA, Class::LongArm, Some(4));
        until(s, &mut pad, "no lancer", |s| class(s, MIA) == Some(Class::LongArm));
        assert_eq!(hands(s, MIA), held(Class::LongArm, 4), "{v}");
        let now = hands(s, KITE);
        assert!(now[0].is_none() && now[1].is_some(), "{v}: {now:?}");
        for page in [8, EQUIPMENT] {
            own_icons::open_page(s, &mut pad, page);
            down(s, &mut pad, Buttons::NONE, 40);
            own_menus::shot(s, &format!("class-{}-{page}", v.dir()));
            town06::area_mut(s).ui_mut().open_menu(-1);
            down(s, &mut pad, Buttons::NONE, 60);
        }
        go(s, &mut pad, 1);
        assert_eq!((hands(s, KITE), class(s, KITE)), (now, Some(Class::HeavyAxeman)), "{v}: in the next place");
        assert_eq!(hands(s, MIA), held(Class::LongArm, 4), "{v}");
    }
}

/// The mod's row in PERSONAL, the last there is, and row `n` of the menu it
/// opens. PERSONAL comes up on the row it was left on, as in the game.
fn pick(s: &mut Session, pad: &mut Pad, v: Volume, n: usize) {
    push(s, pad, Buttons::TRIANGLE);
    until(s, pad, "no PERSONAL", |s| up(s, MENU_PERSONAL_FIELD));
    if menus(s).lists[MENU_PERSONAL_FIELD as usize].select == 0 {
        push(s, pad, Buttons::UP);
    }
    push(s, pad, confirm(v));
    until(s, pad, "its row opens nothing", |s| up(s, MENUS[0]));
    (0..n).for_each(|_| push(s, pad, Buttons::DOWN));
    push(s, pad, confirm(v));
    until(s, pad, "the menu stays", plays);
}

/// The example mod `mods/other-schools`, played: by its row in PERSONAL he is
/// one of each class, with one of its weapons that he carries or else its plain
/// one, and with its run, and himself again with the blades he had.
#[test]
fn the_examples_row_makes_him_one() {
    crate::test_mods::load();
    let school = piney_mods::loaded().iter().find(|m| m.folder == "other-schools").expect("the example");
    let sets = [None, Some("blademaster"), Some("heavy_blade"), Some("heavy_axeman"), Some("long_arm"), None];
    for disc in ["infection", "infection-jp", "quarantine", "outbreak-jp"] {
        let Some((s, _)) = field_with_party(disc, &[]) else { continue };
        let iso = crate::check_image(disc);
        let v = volume_of(&iso);
        let modded = Arc::new(crate::moves::with_moves((*s.env.archive).clone(), std::slice::from_ref(school)));
        let mut run = own_moves::loaded(&iso, &own_moves::kept(&iso, s, &format!("schools_{disc}")), &modded);
        let (s, mut pad) = (run.mode.session().expect("a session"), Pad::default());
        s.console("rule change_of_class on");
        s.console("god");
        until(s, &mut pad, "not in play", plays);
        let own = hands(s, KITE);
        // There and back again, or he runs into the dungeon.
        for (n, ly) in [(3, 0), (2, 255), (1, 0), (4, 255), (5, 0), (0, 255)] {
            let of = Class::ALL[n];
            // Nobody is to knock him down on the way.
            s.console("kill");
            let carried = carried(s, of);
            pick(s, &mut pad, v, n);
            until(s, &mut pad, "still what he was", |s| class(s, KITE) == Some(of));
            let now = hands(s, KITE);
            let right = match (n, carried.as_slice()) {
                (0, _) => now == own,
                (_, []) => now == held(of, 0),
                (_, rows) => rows.iter().any(|&row| now == held(of, row)),
            };
            assert!(right, "{disc}: a {of:?} with {now:?} of {carried:?}");
            hold_frame(s, 128, ly, 60);
            let ch = &nc::world(s).combat().member_actor(KITE).unwrap().ch;
            let set = sets[n].map(|name| ch.body.file.set(name).expect("the mod's")).unwrap_or_default();
            let anim = ch.anim_name().map(|a| a.to_string());
            let (played, his) = (ch.play.anim, ch.body.file.in_set(set, ch.play.anim));
            println!("{disc}: a {of:?} goes by {anim:?}, {:?}", sets[n]);
            // The picture goes on a frame without the stick, so it comes after.
            own_menus::shot(s, &format!("school-{disc}-{of:?}"));
            assert!(anim.as_ref().is_some_and(|a| a.contains("run")), "{disc}: {anim:?}");
            assert_eq!(played, his, "{disc}: not a {of:?}'s run");
            down(s, &mut pad, Buttons::NONE, 40);
        }
    }
}
