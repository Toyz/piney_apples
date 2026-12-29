//! Not the game's: movements of a mod's (docs/port/moves.md) as they are
//! played: Kite in a town with another's run.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, Once};

use piney_data::volume::Volume;
use piney_mods::{Mod, Of, OwnMoves};
use piney_render::Cmd;
use piney_rules::{Action, Cx, Hook, HookKind, Manifest, Rule, State};

use super::area15::hold_frame;
use super::no_cheese as nc;
use super::party_call::mac_anu_with;
use super::*;
use crate::extra::states::{file, tests as st};

const RUN: &str = "ANM_ctu1run0";

/// What Kite did in a while of running.
#[derive(Debug, PartialEq)]
struct Ran {
    /// Where he was at each frame.
    places: Vec<[u32; 4]>,
    /// Which frames of his run were shown, and how many it has.
    shown: BTreeSet<u32>,
    long: u32,
    /// His body as it was drawn last.
    drawn: Option<Vec<piney_render::Mat4>>,
}

/// He runs for `n` frames, the last 40 of them looked at.
fn ran(s: &mut Session, n: u32) -> Ran {
    let mut ran = Ran { places: Vec::new(), shown: BTreeSet::new(), long: 0, drawn: None };
    for i in 0..n {
        let frame = hold_frame(s, 128, 255, 1);
        let Stage::Area(w) = &s.stage else { panic!("not in a town: {}", Mode::title(s)) };
        let kite = w.world().combat().kite_ref().expect("Kite");
        ran.places.push(kite.ch.pos);
        if i + 40 < n {
            continue;
        }
        let ch = &kite.actor.expect("his body").ch;
        assert_eq!(ch.anim_name(), Some(RUN), "frame {i}");
        ran.shown.insert(ch.play.time >> 8);
        ran.long = ch.body.file.anims[ch.play.anim].frames;
        ran.drawn = frame.cmds.iter().find_map(|c| match c {
            Cmd::Model(m) if m.file == "ctu1body" && !m.nodes.is_empty() => Some(m.nodes.clone()),
            _ => None,
        });
    }
    ran
}

/// `s` kept as the state `name`, to be loaded with whatever mods there are.
pub(super) fn kept(iso: &Path, s: Session, name: &str) -> PathBuf {
    let mut r = st::Run::new(Box::new(s), None);
    r.frame(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
    let path = st::state_dir().join(format!("own_moves_{name}.state"));
    file::save(&path, &r.snapshot(), &file::Here::of(iso).unwrap()).unwrap();
    path
}

pub(super) fn loaded(iso: &Path, state: &Path, archive: &Arc<Archive>) -> st::Run {
    let mut r = st::Run::new(st::mode(iso, archive, "game", false), None);
    let here = file::Here::of(iso).unwrap();
    r.restore(file::load(state, &here, st::into(archive.clone(), iso)).unwrap());
    r
}

/// On every disc a state goes on with the movements there are: with a Heavy
/// Axeman's run in the place of his Kite shows all of it, round and round, and
/// with the mod off his own again. Where he gets to is the same with both.
#[test]
fn he_runs_as_the_mod_has_it() {
    for v in Volume::PLAYED {
        let Some(s) = mac_anu_with(v.dir(), &[]) else { continue };
        let iso = crate::check_image(v.dir());
        let plain = s.env.archive.clone();
        let of = Of { file: Some("cha1body".into()), name: "cha1run0".into() };
        let own = OwnMoves { made: None, of: [("ctu1run0".to_string(), of)].into() };
        let mut m = Mod::default();
        m.moves.insert("ctu1body".to_string(), own);
        let modded = Arc::new(crate::moves::with_moves((*plain).clone(), &[m]));
        let state = kept(&iso, s, "always");
        let of = |archive| ran(loaded(&iso, &state, archive).mode.session().expect("a session"), 90);
        let (his, theirs) = (of(&plain), of(&modded));
        println!("{v:?}: {} frames of his, {} of theirs: {:?}", his.long, theirs.long, theirs.shown);
        assert!(his.places == theirs.places, "{v:?}: he gets somewhere else");
        assert!(his.drawn.is_some() && his.drawn != theirs.drawn, "{v:?}: he looks the same");
        let last = theirs.shown.last().expect("some of it");
        assert!(theirs.long > 40 || last + 2 >= theirs.long, "{v:?}: {:?}", theirs.shown);
        // One kept with the mod on, in the middle of it, goes on without.
        let mut r = loaded(&iso, &state, &modded);
        ran(r.mode.session().expect("a session"), 90);
        file::save(&state, &r.snapshot(), &file::Here::of(&iso).unwrap()).unwrap();
        let back = ran(loaded(&iso, &state, &plain).mode.session().expect("a session"), 41);
        assert_eq!(back.long, his.long, "{v:?}");
    }
}

/// Has Kite move as [`SET`] says.
struct Fencer;

static SET: Mutex<Option<&str>> = Mutex::new(None);

static FENCER: Manifest = Manifest {
    id: "fencer",
    name: "Fencer",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::ScreenDrawn],
    settings: &[],
};

impl Rule for Fencer {
    fn manifest(&self) -> &'static Manifest {
        &FENCER
    }

    fn hook(&self, _: &Cx<'_>, _: &Hook, _: &mut State) -> Vec<Action> {
        vec![Action::MoveAs { member: 0, set: SET.lock().unwrap().map(String::from) }]
    }
}

/// `n` frames of running: at each where he is, and how far into which of his
/// runs, told by its length.
fn strides(s: &mut Session, n: u32) -> Vec<([u32; 4], u32, u32)> {
    let stride = |_| {
        hold_frame(s, 128, 255, 1);
        let Stage::Area(w) = &s.stage else { panic!("not in a town: {}", Mode::title(s)) };
        let kite = w.world().combat().kite_ref().expect("Kite");
        let ch = &kite.actor.expect("his body").ch;
        assert_eq!(ch.anim_name(), Some(RUN));
        (kite.ch.pos, ch.play.time >> 8, ch.body.file.clip(ch.play.anim).frames)
    };
    (0..n).map(stride).collect()
}

/// A rule has him run as a Heavy Axeman from one stride to the next, and as
/// himself again. He gets as far as ever, and a state kept meanwhile goes on
/// with the mod and without it.
#[test]
fn a_rule_has_him_run_by_a_set() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Fencer).expect("the toy rule"));
    for v in [Volume::Inf, Volume::Qua, Volume::InfJp] {
        *SET.lock().unwrap() = None;
        let Some(s) = mac_anu_with(v.dir(), &[]) else { continue };
        let iso = crate::check_image(v.dir());
        let plain = s.env.archive.clone();
        let of = Of { file: Some("cha1body".into()), name: "cha1run0".into() };
        let own = OwnMoves { made: None, of: [("ctu1run0".to_string(), of)].into() };
        let mut m = Mod::default();
        m.move_sets.insert("axe".into(), [("ctu1body".to_string(), own)].into());
        let modded = Arc::new(crate::moves::with_moves((*plain).clone(), &[m]));
        let state = kept(&iso, s, "set");
        // Which rules are on is the player's setting and not in the state.
        let fenced = |archive| {
            let mut r = loaded(&iso, &state, archive);
            r.mode.session().expect("a session").console("rule fencer on");
            r
        };
        // The state has him standing, and he takes a while to be on his way.
        let running = |archive| {
            let mut r = fenced(archive);
            let s = r.mode.session().expect("a session");
            let off = (0..100).position(|_| {
                hold_frame(s, 128, 255, 1);
                nc::world(s).combat().member_actor(0).is_some_and(|a| a.ch.anim_name() == Some(RUN))
            });
            println!("{v:?}: he runs from frame {off:?} on");
            assert!(off.is_some(), "{v:?}: he does not run");
            r
        };
        let his = strides(running(&plain).mode.session().expect("a session"), 120);
        let long = his[60].2;

        let mut r = running(&modded);
        let s = r.mode.session().expect("a session");
        let mut all = strides(s, 60);
        assert!(all == his[..60], "{v:?}: a set nobody asks for changes nothing");
        *SET.lock().unwrap() = Some("axe");
        all.extend(strides(s, 30));
        file::save(&state, &r.snapshot(), &file::Here::of(&iso).unwrap()).unwrap();
        all.extend(strides(r.mode.session().expect("a session"), 10));
        *SET.lock().unwrap() = None;
        all.extend(strides(r.mode.session().expect("a session"), 20));
        let as_ever = all.iter().zip(&his).all(|(a, b)| a.0 == b.0);
        assert!(as_ever, "{v:?}: he gets somewhere else");
        let runs: BTreeSet<u32> = all.iter().map(|a| a.2).collect();
        println!("{v:?}: runs of {runs:?} frames, his of {long}: {:?}", all.iter().map(|a| a.1).collect::<Vec<_>>());
        let theirs = *runs.iter().find(|&&n| n != long).expect("another's run");
        assert!(all[63..100].iter().all(|a| a.2 == theirs) && all[103..].iter().all(|a| a.2 == long));
        // From one frame to the next he is as far into the stride as he was.
        for pair in all.windows(2).filter(|w| w[0].2 != w[1].2) {
            let part = |(_, at, of): ([u32; 4], u32, u32)| at as f32 / (of - 1) as f32;
            let on = (part(pair[1]) - part(pair[0])).rem_euclid(1.0);
            assert!(on < 3.0 / theirs.min(long) as f32, "{v:?}: from {:?} to {:?}", pair[0], pair[1]);
        }

        *SET.lock().unwrap() = Some("axe");
        let on = strides(fenced(&modded).mode.session().expect("a session"), 10);
        assert!(on == all[90..100], "{v:?}: another way on from the state");
        let without = strides(fenced(&plain).mode.session().expect("a session"), 10);
        assert!(without.iter().all(|a| a.2 == long), "{v:?}: {without:?}");
        *SET.lock().unwrap() = None;
    }
}
