//! Not the game's: movements of a mod's (docs/port/moves.md) as they are
//! played: Kite in a town with another's run.

use std::collections::BTreeSet;
use std::path::Path;

use piney_data::volume::Volume;
use piney_mods::{Mod, Of, OwnMoves};
use piney_render::Cmd;

use super::area15::hold_frame;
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

/// `s` kept as a state, to be loaded with whatever mods there are.
fn kept(iso: &Path, s: Session) -> PathBuf {
    let mut r = st::Run::new(Box::new(s), None);
    r.frame(&Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
    let path = st::state_dir().join("own_moves.state");
    file::save(&path, &r.snapshot(), &file::Here::of(iso).unwrap()).unwrap();
    path
}

fn loaded(iso: &Path, state: &Path, archive: &Arc<Archive>) -> st::Run {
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
        let state = kept(&iso, s);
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
