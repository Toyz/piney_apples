//! Not the game's: a town's map as a rule has it (docs/port/town-maps.md), in
//! the place of Mac Anu's own; kept by a save state, and gone with the rule.
//! Lia Fail's, which has none, is in the tests of its city. `PINEY_SHOTS=DIR`
//! keeps pictures.

use std::sync::Once;

use piney_render::{Cmd, Frame, Prim, PrimKind, TexRef};
use piney_rules::town_map::{Known, Shows, Side, Sign, TownMap};
use piney_rules::{Action, Cx, Hook, HookKind, Manifest, Rule, State};

use super::no_cheese as nc;
use super::walkers::{in_mac_anu, wait};
use super::*;

const MAPPER: &str = "mapper";
const ISLE: &str = "isle";
const PIG: &str = "pig";

/// A map with two signs from when it is switched on.
struct Mapper;

static MANIFEST: Manifest = Manifest {
    id: MAPPER,
    name: "Mapper",
    about: "a test's",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::SettingsChanged],
    settings: &[],
};

impl Rule for Mapper {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, _: &Cx<'_>, _: &Hook, _: &mut State) -> Vec<Action> {
        let sign = |x, shows| Sign { at: [x, 0], shows, below: x > 0, side: Some(Side::Left) };
        let signs = vec![sign(-1000, Shows::Games(Known::Gate)), sign(1000, Shows::Own(PIG.into()))];
        let map = TownMap { picture: ISLE.into(), height: 200, scale: 1000, middle: [70, 100], signs };
        vec![Action::TownMap(Some(Box::new(map)))]
    }
}

/// The game's 384 lines are drawn on the 448 of the frame.
pub(super) const TALL: f32 = 448.0 / 384.0;

/// The frame's sprites and where each is, in the game's own lines.
fn sprites(f: &Frame) -> impl Iterator<Item = (&Prim, [i32; 4])> {
    f.cmds.iter().filter_map(|c| match c {
        Cmd::Prim(p) if p.kind == PrimKind::Sprite && p.verts.len() == 2 => {
            let [a, b] = [&p.verts[0], &p.verts[1]];
            Some((p, [a.x, a.y / TALL, b.x, b.y / TALL].map(|n| n.round() as i32)))
        }
        _ => None,
    })
}

/// The piece of a town's map that is seen, 140 x 160 at the top right, and the
/// line it begins at.
fn piece(f: &Frame) -> Option<(&Prim, i32)> {
    sprites(f).find(|(_, [x, y, right, foot])| [*x, right - x, foot - y] == [340, 140, 160]).map(|(p, at)| (p, at[1]))
}

pub(super) fn cell(f: &Frame) -> Option<&Prim> {
    piece(f).map(|(p, _)| p)
}

/// The mod's picture `p` shows, by its name.
pub(super) fn own(p: &Prim) -> Option<&str> {
    match &p.state.texture.as_ref()?.tex {
        TexRef::Picture { name, .. } => Some(name),
        _ => None,
    }
}

/// Where each thing is that is drawn after the map, on the frame's 448 lines:
/// its shades, signs and arrow, and what else lies over it.
pub(super) fn over(f: &Frame) -> Vec<[f32; 4]> {
    let map = f.cmds.iter().position(|c| matches!(c, Cmd::Prim(p) if cell(f).is_some_and(|m| std::ptr::eq(p, m))));
    let later = f.cmds.iter().skip(map.map_or(0, |at| at + 1));
    let boxed = later.filter_map(|c| match c {
        Cmd::Prim(p) => Some(p.verts.iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |r, v| {
            [r[0].min(v.x), r[1].min(v.y), r[2].max(v.x), r[3].max(v.y)]
        })),
        _ => None,
    });
    boxed.collect()
}

/// Where the balloons of the signs are on the screen.
pub(super) fn balloons(f: &Frame) -> Vec<[i32; 4]> {
    sprites(f).map(|(_, at)| at).filter(|[x, y, right, foot]| [right - x, foot - y] == [54, 59]).collect()
}

/// The PNG of a map, two of its pixels to a texel, by the texel, and how wide
/// it is.
pub(super) fn paper(png: &[u8]) -> (impl Fn(i32, i32) -> [i32; 4], u32) {
    let (w, _, rgba) = piney_render::read_png(std::io::Cursor::new(png)).unwrap();
    let by = w as i32 / TownMap::WIDE;
    let texel = move |x: i32, y: i32| {
        let of = |c: usize| {
            let all = (0..by * by).map(|n| (y * by + n / by) * w as i32 + x * by + n % by);
            all.map(|at| i32::from(rgba[at as usize * 4 + c])).sum::<i32>() / (by * by)
        };
        [0, 1, 2, 3].map(of)
    };
    (texel, w)
}

/// `f` as both renderers draw it with the mods' pictures: its pixels, how many
/// are in a row, and how many to one of the game's.
pub(super) fn pixels(s: &Session, f: &Frame, name: &str, seen: impl Fn(&[u8], i32, i32)) {
    use crate::render::Kind;
    const SCALE: u32 = 2;
    let screen = crate::settings::Settings::default().display();
    for kind in [Kind::Classic, Kind::Modern] {
        let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
        gs.set_pictures(crate::render::pictures(&screen, true));
        let own = crate::figures::figures(&screen, true, &s.env.iso, &s.env.archive, s.env.volume);
        gs.set_figures(own);
        gs.set_scale(SCALE);
        gs.render(f);
        let ((w, h), rgba) = (gs.target_size(), gs.read_back());
        if let Ok(dir) = std::env::var("PINEY_SHOTS") {
            let to = std::path::Path::new(&dir).join(format!("{name}-{kind:?}.png"));
            std::fs::write(to, piney_data::png::encode(w, h, &rgba)).unwrap();
        }
        seen(&rgba, w as i32, SCALE as i32);
    }
}

#[test]
fn a_rules_map_takes_the_place_of_a_towns() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| piney_rules::register(&Mapper).expect("the toy rule"));
    for volume in [Volume::Inf, Volume::InfJp, Volume::Qua] {
        let Some(mut s) = in_mac_anu(volume) else { continue };
        let disc = volume.dir();
        let pad = Pad::default();
        wait(&mut s, 60);
        let games = s.step(&pad);
        assert_eq!(cell(&games).map(own), Some(None), "{disc}: the town's own");
        let theirs = balloons(&games).len();

        s.console("rule mapper on");
        wait(&mut s, 3);
        assert!(nc::world(&s).state().rules.town_map().is_some(), "{disc}: the rule has asked");
        for again in [false, true] {
            if again {
                s = nc::through_a_state_file(&s.env.iso.clone(), s, &format!("mapper-{disc}"));
                assert_eq!(nc::world(&s).state().rules.town_map().map(|m| &m.picture[..]), Some(ISLE));
                // The switches are the player's, not the save state's.
                s.console("rule mapper on");
            }
            let f = s.step(&pad);
            assert_eq!(cell(&f).map(own), Some(Some(ISLE)), "{disc}");
            assert_eq!(sprites(&f).filter(|(p, _)| own(p) == Some(PIG)).count(), 1, "{disc}: its own sign");
            // The one over its place, the other under it, both to the left.
            let y = f32::from_bits(nc::world(&s).player().pos()[1]);
            let above = (20.0 - y / 100.0).clamp(0.0, 40.0).trunc();
            let row = piece(&f).unwrap().1 + 100 - above as i32;
            let [under, over] = [[340 + 80 + 6 - 54, row], [340 + 60 + 6 - 54, row - 59]];
            let places: Vec<_> = balloons(&f).iter().map(|r| [r[0], r[1]]).collect();
            assert!(places.contains(&over) && places.contains(&under), "{disc}: {places:?}");
        }

        s.console("rule mapper off");
        wait(&mut s, 3);
        let back = s.step(&pad);
        assert_eq!((cell(&back).map(own), balloons(&back).len()), (Some(None), theirs), "{disc}: the town's again");
    }
}
