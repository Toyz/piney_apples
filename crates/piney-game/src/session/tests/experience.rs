//! Not the game's: the rules' `ExperienceGained` hook (docs/port/rules.md)
//! at the first field's goblins felled, and the bundled rule Experience on
//! it. A toy rule writes down what it is told in its state.

use std::sync::Once;

use piney_battle::rules::exp::{SAVE_PARTY_MEMBER_EXP, SAVE_PARTY_MEMBER_FLAG};
use piney_rules::hook::{EarnedBy, ExperienceGained, Hook, HookKind};
use piney_rules::{Action, Config, Cx, Manifest, Rule, State};

use super::*;

const GAINS: &str = "experience_gains";
/// Mia, who is not with them but earns.
const AWAY: i32 = 1;

static MANIFEST: Manifest = Manifest {
    id: GAINS,
    name: "Experience gains",
    about: "a test's: every gain of experience written down",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ExperienceGained],
    settings: &[],
};

struct Gains;

impl Rule for Gains {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, hook: &Hook, state: &mut State) -> Vec<Action> {
        if let Hook::ExperienceGained(g) = hook {
            let mut told = state.saved::<Vec<ExperienceGained>>();
            told.push(*g);
            state.set_saved(&told);
        }
        Vec::new()
    }
}

/// What the party has: each member's number, and level * 1000 + experience.
fn party(s: &Session) -> Vec<(i32, i32)> {
    let Stage::Area(a) = &s.stage else { panic!("not in The World") };
    let c = a.world().combat();
    let of = |&(id, k): &(i32, usize)| {
        let p = &c.scene.chars[k].spc().expect("a member").base;
        (id, i32::from(p.level) * 1000 + i32::from(p.exp))
    };
    c.members.iter().map(of).collect()
}

/// What the goblins of the first field gave.
struct Felled {
    foes: usize,
    told: Vec<ExperienceGained>,
    /// By a member of the party.
    gained: Vec<(i32, i32)>,
    /// The levels Kite went up.
    levels: i32,
}

/// The first field's goblins felled at once under the console's `rules`,
/// everyone halfway to the next level; None without the disc.
fn felled(rules: &[&str]) -> Option<Felled> {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Gains).expect("the toy rule"));
    let (mut s, mut f) = story_to_field(0)?;
    story_until(&mut s, &mut f, "menu_ban false", 60, &mut Vec::new());
    s.console(&Config::line(GAINS, true));
    for r in rules {
        s.console(r);
    }
    let mut pad = Pad::default();
    let foes = to_the_goblins(&mut s, &mut pad);
    {
        let Stage::Area(a) = &mut s.stage else { panic!("left the field") };
        let save = &mut a.world_mut().state_mut().save;
        for flags in [SAVE_PARTY_MEMBER_FLAG, SAVE_PARTY_MEMBER_EXP] {
            save.set_i32(flags, save.i32(flags) | 1 << AWAY);
        }
        let c = a.world_mut().combat_mut();
        c.scene.chars.iter_mut().filter_map(|ch| ch.spc_mut()).for_each(|p| p.base.exp = 500);
    }
    let before = party(&s);
    s.console("kill");
    pad.read(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
    // A foe's experience is given out 91 frames into its fall.
    for _ in 0..150 {
        s.step(&pad);
        s.take_events();
    }
    let Stage::Area(a) = &s.stage else { panic!("left the field") };
    let told = a.world().state().rules.state(GAINS).map(|r| r.saved()).unwrap_or_default();
    let after = party(&s);
    let gained = before.iter().zip(&after).map(|(b, now)| (b.0, now.1 - b.1)).collect();
    Some(Felled { foes, told, gained, levels: after[0].1 / 1000 - before[0].1 / 1000 })
}

/// Kite and Orca are told of once for each goblin, and get what the game
/// gives; with the rule on so much of it, levels and all; with 0 % none. Who is
/// not with them gets 60 % of the whole, which is told too.
#[test]
fn foes_felled_give_so_much_of_it() {
    let Some(game) = felled(&[]) else { return };
    assert!(game.foes > 0 && game.gained.len() == 2, "{:?}", game.gained);
    for &(id, gained) in &game.gained {
        let told: Vec<_> = game.told.iter().filter(|g| g.member == id).collect();
        assert_eq!(told.len(), game.foes, "one for each goblin: {told:?}");
        assert!(told.iter().all(|g| g.in_party
            && g.gained > 0
            && g.full == g.gained
            && matches!(g.by, EarnedBy::Felled { level } if level > 0)));
        assert_eq!(told.iter().map(|g| g.gained).sum::<i32>(), gained, "{told:?}");
    }
    let away: Vec<_> = game.told.iter().filter(|g| !g.in_party).collect();
    assert_eq!(away.len(), game.foes, "{away:?}");
    assert!(away.iter().all(|g| g.member == AWAY && g.full > 0 && g.gained == g.full * 60 / 100), "{away:?}");
    let much = felled(&["rule experience on", "rule experience percent 1000"]).unwrap();
    assert_eq!(much.gained, game.gained.iter().map(|&(id, n)| (id, n * 10)).collect::<Vec<_>>());
    assert_eq!((game.levels, much.levels), (0, 1), "{:?}", much.gained);
    let none = felled(&["rule experience on", "rule experience percent 0"]).unwrap();
    assert!(none.gained.iter().all(|g| g.1 == 0), "{:?}", none.gained);
    assert_eq!(none.told, game.told, "the rule is told what the game gives");
}
