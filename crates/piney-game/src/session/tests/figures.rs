//! Not the game's: the models of mods (docs/port/models.md), the program's own
//! mod Cut scene models first. `PINEY_SHOTS=DIR` keeps the pictures.

use std::collections::HashMap;
use std::path::Path;

use piney_data::volume::Volume;
use piney_mods::{Models, Recipe, Shape};
use piney_render::assets::File;
use piney_render::{Cmd, Figure, Figures, Frame, Renderer};

use super::party_call::mac_anu_with;
use super::*;
use crate::render::Kind;
use crate::settings::Display;

const MIA: i32 = 1;
const BALMUNG: i32 = 6;
const ELK: i32 = 10;
const BLACK_ROSE: i32 = 15;
const HELBA: i32 = 17;

/// `frame` with the mod as `lines` have it.
pub(super) fn drawn(s: &mut Session, gs: &mut dyn Renderer, frame: &Frame, lines: &[&str], name: &str) -> Vec<u8> {
    for l in lines {
        s.console(&format!("rule cutscene_models {l}"));
    }
    area15::wait(s, 1);
    gs.set_looks(Mode::looks(s));
    // Nothing first: a frame may blend in the picture before it.
    gs.render(&Frame::new());
    gs.render(frame);
    let (w, h) = gs.target_size();
    let rgba = gs.read_back();
    if let Ok(out) = std::env::var("PINEY_SHOTS") {
        let name = format!("figure-{}-{name}.png", s.env.volume.dir());
        std::fs::write(std::path::Path::new(&out).join(name), piney_data::png::encode(w, h, &rgba)).unwrap();
    }
    rgba
}

pub(super) fn apart(a: &[u8], b: &[u8]) -> usize {
    a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0).filter(|(a, b)| a != b).count()
}

/// How often `frame` draws a model of each of `files`.
fn times<const N: usize>(frame: &Frame, files: [&str; N]) -> [usize; N] {
    files.map(|f| frame.cmds.iter().filter(|c| matches!(c, Cmd::Model(m) if m.file == f)).count())
}

/// On every disc each of the six is drawn as the finer model while its switch
/// is on, by both renderers, and the picture is the game's to the byte with
/// the rule off, and with the mods' models off in the settings.
#[test]
fn the_cut_scenes_models_are_drawn_in_play() {
    crate::test_mods::load();
    let parties = [([BLACK_ROSE, BALMUNG], ["chb1body", "cbu1body"]), ([MIA, ELK], ["cbu3body", "cwm1body"])];
    for volume in Volume::PLAYED {
        for (members, files) in parties.into_iter().chain([([HELBA, MIA], ["cwm2body", "cbu3body"])]) {
            let Some(mut s) = mac_anu_with(volume.dir(), &members) else { continue };
            let frame = area15::hold_frame(&mut s, 128, 255, 60);
            let there = times(&frame, files);
            assert!(there.iter().all(|&n| n > 0), "{volume:?}: {files:?} drawn {there:?} times");
            for (kind, called) in [(Kind::Classic, "classic"), (Kind::Modern, "modern")] {
                let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
                let gs = gs.as_mut();
                gs.set_scale(2);
                let [none, all] = [false, true].map(|mod_models| {
                    let screen = Display { mod_models, ..crate::settings::Settings::default().display() };
                    crate::figures::figures(&screen, true, &s.env.iso, &s.env.archive, s.env.volume)
                });
                let shot = |s: &mut Session, gs: &mut dyn Renderer, lines: &[&str], n: &str| {
                    drawn(s, gs, &frame, lines, &format!("{}-{called}-{n}", files[0]))
                };
                let game = shot(&mut s, gs, &["off"], "game");
                gs.set_figures(all);
                assert!(shot(&mut s, gs, &["off"], "off") == game, "{volume:?} {called}: with the rule off");
                let fine = shot(&mut s, gs, &["on"], "fine");
                println!("{volume:?} {files:?} {called}: {} pixels apart", apart(&game, &fine));
                assert!(apart(&game, &fine) > 2000, "{volume:?} {called}: {} apart", apart(&game, &fine));
                gs.set_figures(none);
                assert!(shot(&mut s, gs, &["on"], "none") == game, "{volume:?} {called}: with no models of mods");
            }
        }
    }
}

/// Kite's outfit goes for the finer Kite as for the game's: green or red, and
/// in another colour, where the two differ and nowhere else. Infection begins
/// with him in green, Quarantine in red.
#[test]
fn the_finer_kite_wears_what_the_rule_says() {
    crate::test_mods::load();
    for volume in [Volume::Inf, Volume::Qua] {
        let Some(mut s) = mac_anu_with(volume.dir(), &[]) else { continue };
        let frame = area15::hold_frame(&mut s, 128, 128, 200);
        let Ok(mut gs) = Kind::Classic.headless(s.env.archive.clone()) else { return };
        let gs = gs.as_mut();
        let screen = crate::settings::Settings::default().display();
        gs.set_figures(crate::figures::figures(&screen, true, &s.env.iso, &s.env.archive, s.env.volume));
        s.console("rule cutscene_models on");
        let mut worn = |lines: &[&str]| {
            for l in ["off", "outfit green", "hue 0"].iter().chain(lines) {
                s.console(&format!("rule kites_outfit {l}"));
            }
            drawn(&mut s, gs, &frame, &["on"], &format!("outfit-{}", lines.join("-").replace(' ', "-")))
        };
        let story = worn(&[]);
        let (green, red) = (worn(&["on"]), worn(&["on", "outfit red"]));
        assert!(story == *if volume == Volume::Inf { &green } else { &red }, "{volume:?}");
        assert!(apart(&green, &red) > 1000, "{volume:?}: {} pixels of an outfit", apart(&green, &red));
        let blue = worn(&["on", "outfit red", "hue 240"]);
        let pixels = |p: &[u8]| p.as_chunks::<4>().0.to_vec();
        let (g, r, b) = (pixels(&green), pixels(&red), pixels(&blue));
        let turned: Vec<_> = (0..r.len()).filter(|&i| b[i] != r[i]).collect();
        let outside = turned.iter().filter(|&&i| g[i] == r[i]).count();
        let bluer = turned.iter().filter(|&&i| b[i][2] > r[i][2] && b[i][0] < r[i][0]).count();
        println!("{volume:?}: {} turned, {outside} outside, {bluer} bluer", turned.len());
        assert!(turned.len() > 1000 && outside * 50 < turned.len(), "{volume:?}: {} turned, {outside}", turned.len());
        assert!(bluer * 10 > turned.len() * 9, "{volume:?}: {bluer} bluer of {}", turned.len());
    }
}

/// The example mod with models of its own, on every disc: Kite's blades are
/// of its wood while its rule is on, swords or knives, and nothing else is
/// another.
#[test]
fn twin_blades_are_wooden_swords() {
    crate::test_mods::load();
    // From the mod itself: the tests' copy of it is gone by now.
    let models = Path::new(crate::test_mods::EXAMPLES).join("wooden-swords/models");
    let own = |side: &str| {
        let shape = Shape::Own(models.join(format!("{side}.glb")));
        (side.to_string(), Recipe { shape, pictures: [].into(), on: Vec::new() })
    };
    let models: Models = ["left", "right", "knife"].map(own).into();
    for volume in Volume::PLAYED {
        let Some(mut s) = mac_anu_with(volume.dir(), &[]) else { continue };
        let frame = area15::hold_frame(&mut s, 128, 128, 60);
        let blades =
            |c: &&Cmd| matches!(c, Cmd::Model(m) if m.file.starts_with("cwdhsw") || m.file.starts_with("cwdhkn"));
        assert_eq!(frame.cmds.iter().filter(blades).count(), 2, "{volume:?}");
        for (kind, called) in [(Kind::Classic, "classic"), (Kind::Modern, "modern")] {
            let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
            let gs = gs.as_mut();
            gs.set_scale(2);
            gs.set_figures(crate::figures::of(models.clone(), true, &s.env.iso, &s.env.archive, s.env.volume));
            let mut shot = |on: &str| {
                s.console(&format!("rule wooden_swords {on}"));
                drawn(&mut s, gs, &frame, &["off"], &format!("{called}-wooden-{on}"))
            };
            let (game, wooden) = (shot("off"), shot("on"));
            let apart = apart(&game, &wooden);
            println!("{volume:?} {called}: {apart} pixels apart");
            assert!((300..20_000).contains(&apart), "{volume:?} {called}: {apart}");
            assert!(shot("off") == game, "{volume:?} {called}: off again");
        }
    }
}

/// The example mod's hat, on every disc with both renderers: on the heads of
/// those it names and on nobody else's, on the finer bodies' of the cut scenes
/// too, and beside a body that is drawn as it was.
#[test]
fn a_hat_is_worn_beside_the_body() {
    crate::test_mods::load();
    let hats = piney_mods::loaded().iter().find(|m| m.id == "straw-hats").unwrap();
    let hat = |on: &[String]| {
        // From the mod itself: the tests' copy of it is gone by now.
        let own = Path::new(crate::test_mods::EXAMPLES).join("straw-hats/models/straw-hat.glb");
        let recipe = Recipe { shape: Shape::Own(own), pictures: [].into(), on: on.to_vec() };
        ("straw-hat".to_string(), recipe)
    };
    let worn = &hats.models["straw-hat"].on;
    assert!(worn.iter().any(|on| on == "ctu1body") && worn.iter().all(|on| on != "cbu2body"));
    for volume in Volume::PLAYED {
        let Some(mut s) = mac_anu_with(volume.dir(), &[BLACK_ROSE, BALMUNG]) else { continue };
        let frame = area15::hold_frame(&mut s, 128, 255, 60);
        for (kind, called) in [(Kind::Classic, "classic"), (Kind::Modern, "modern")] {
            let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
            let gs = gs.as_mut();
            gs.set_scale(2);
            let mut shot = |on: Option<&[String]>, rule: &str, name: &str| {
                let shipped = piney_mods::shipped().iter().chain(piney_mods::loaded());
                let shapes = shipped.flat_map(|m| m.models.clone()).filter(|(name, _)| name != "straw-hat");
                let all: Models = shapes.chain(on.map(hat)).collect();
                gs.set_figures(crate::figures::of(all, true, &s.env.iso, &s.env.archive, s.env.volume));
                drawn(&mut s, gs, &frame, &[rule], &format!("{called}-hat-{name}"))
            };
            let bare = shot(None, "off", "none");
            let (all, kites) = (shot(Some(worn), "off", "all"), shot(Some(&["ctu1body".into()]), "off", "kites"));
            let (three, one) = (apart(&bare, &all), apart(&bare, &kites));
            println!("{volume:?} {called}: {three} pixels of hats, {one} of Kite's");
            assert!(one > 500 && three > one + 500, "{volume:?} {called}: {three} pixels of hats, {one} of Kite's");
            assert!(shot(Some(&["cbu2body".into()]), "off", "nobodys") == bare, "{volume:?} {called}: on another");
            let (fine, both) = (shot(None, "on", "fine"), shot(Some(worn), "on", "fine-all"));
            assert!(apart(&fine, &both) > 1000, "{volume:?} {called}: {} on the finer", apart(&fine, &both));
        }
    }
}

/// The bodies of `files` as `--export-models` makes them.
pub(super) fn bodies(s: &Session, files: &[&str]) -> Vec<(String, piney_glb::Shape)> {
    let shape = |stem: &&str| {
        let file = File::read(s.env.archive.inflate_named(stem).unwrap()).unwrap();
        let body = file.models.iter().find(|(_, m)| m.bends()).map(|(&o, _)| o).unwrap();
        (stem.to_string(), piney_render::shape_of(&file, body).unwrap())
    };
    files.iter().map(shape).collect()
}

/// `shapes` as `--export-models` writes them and a mod has them back; or those
/// of the folder `variable` names, as Blender has written them again.
pub(super) fn back(shapes: Vec<(String, piney_glb::Shape)>, variable: &str) -> Figures {
    let glb = |(stem, shape): (String, piney_glb::Shape)| {
        let through = std::env::var(variable).map(|dir| std::fs::read(format!("{dir}/{stem}.glb")).unwrap());
        (stem, through.unwrap_or_else(|_| piney_glb::write(&shape)))
    };
    let made: HashMap<String, Vec<u8>> = shapes.into_iter().map(glb).collect();
    let names = Arc::new(made.keys().cloned().collect());
    let make = move |name: &str| Some(Figure::of(name, &piney_glb::read(&made[name]).unwrap(), &[]).unwrap());
    Figures { names, make: Some(Arc::new(make)), waits: true, ..Figures::default() }
}

/// A model written out for its author to work on and brought back untouched is
/// the game's to the eye, by both renderers: at the edges a pixel goes to the
/// one or the other, and no more. So is a finer one of the cut scenes the one
/// the mod of those draws.
#[test]
fn a_model_comes_back_as_it_was() {
    crate::test_mods::load();
    let parties = [([BLACK_ROSE, BALMUNG], ["chb1body", "cbu1body"]), ([MIA, ELK], ["cbu3body", "cwm1body"])];
    for volume in Volume::PLAYED {
        for (members, files) in parties {
            let Some(mut s) = mac_anu_with(volume.dir(), &members) else { continue };
            let frame = area15::hold_frame(&mut s, 128, 255, 60);
            let there = times(&frame, files);
            assert!(there.iter().all(|&n| n > 0), "{volume:?}: {files:?} drawn {there:?} times");
            let own = back(bodies(&s, &["ctu1body", files[0], files[1]]), "PINEY_MODELS");
            let screen = crate::settings::Settings::default().display();
            let recipes = crate::figures::figures(&screen, true, &s.env.iso, &s.env.archive, s.env.volume);
            let finer = crate::figures::finer(&s.env.iso, &s.env.archive, s.env.volume);
            assert_eq!(finer.len(), 6, "{volume:?}");
            let finer = back(finer, "PINEY_FINER");
            for (kind, called) in [(Kind::Classic, "classic"), (Kind::Modern, "modern")] {
                let Ok(mut gs) = kind.headless(s.env.archive.clone()) else { return };
                let gs = gs.as_mut();
                gs.set_scale(2);
                // The ends of the finer Balmung's feathers let what is behind them
                // through, and are drawn after his legs once he comes back.
                let sets = [("out", Figures::default(), &own, 1000), ("finer", recipes.clone(), &finer, 3000)];
                for (what, game, back, most) in sets {
                    let mut shot = |figures: Figures, on: &str, name: &str| {
                        gs.set_figures(figures);
                        drawn(&mut s, gs, &frame, &[on], &format!("{}-{called}-{what}{name}", files[0]))
                    };
                    let same = shot(back.clone(), "off", "-back");
                    let game = shot(game, if what == "finer" { "on" } else { "off" }, "");
                    let far = |(a, b): (&[u8; 4], &[u8; 4])| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 24);
                    let pixels = game.as_chunks::<4>().0.iter().zip(same.as_chunks::<4>().0);
                    let far = pixels.filter(|p| far(*p)).count();
                    println!("{volume:?} {files:?} {called} {what}: {} apart, {far} far", apart(&game, &same));
                    assert!((1..most).contains(&far), "{volume:?} {called} {what}: {far} pixels are others");
                }
            }
        }
    }
}

/// A finer one's ankle is as far over the ground as its own shoe has it, not
/// the body's: with that the heels of these two were off the ground, and their
/// shoes bent down to it. And the ears of the finer Mia begin in her head: on
/// the body's joints they stood 3.5 cm over it.
#[test]
fn the_finer_ones_have_shoes_and_ears_of_their_own() {
    crate::test_mods::load();
    for volume in Volume::PLAYED {
        let Some(iso) = crate::testing::check_disc(volume) else { continue };
        let mut disc = Iso::open(&iso).unwrap();
        let archive = Arc::new(Archive::new(disc.read_path("DATA/DATA.BIN").unwrap()).unwrap());
        let finer = crate::figures::finer(&iso, &archive, volume);
        let of = |name: &str| &finer.iter().find(|(body, _)| body == name).expect("a finer one").1;
        // How low what a bone moves alone comes, and how high, in metres.
        let reach = |shape: &piney_glb::Shape, bone: usize| {
            let vertices = shape.meshes.iter().flat_map(|m| &m.vertices);
            let its = vertices.filter(|v| v.on.iter().any(|&(b, much)| b == bone && much > 0.99));
            let heights: Vec<f32> = its.map(|v| v.place.y).collect();
            let of = |pick: fn(f32, f32) -> f32| heights.iter().copied().reduce(pick).expect("some of it");
            [of(f32::min), of(f32::max)]
        };
        for name in ["ctu1body", "cbu1body"] {
            let shape = of(name);
            for side in ["l", "r"] {
                let [heel, toes] = ["foot", "toe0"].map(|part| {
                    let bone = shape.bones.iter().position(|b| b.name.ends_with(&format!(" {side} {part}")));
                    reach(shape, bone.expect("the bone"))[0]
                });
                assert!((heel - toes).abs() < 0.01, "{volume:?} {name} {side}: {heel}, {toes}");
            }
        }
        let mia = of("cbu3body");
        let head = mia.bones.iter().position(|b| b.name.ends_with(" head")).expect("a head");
        let on_it = (0..mia.bones.len()).filter(|&i| mia.bones[i].on == Some(head));
        let ears: Vec<usize> = on_it.filter(|&i| mia.bones[i].name.ends_with(['1', '2'])).collect();
        assert_eq!(ears.len(), 2);
        for ear in ears {
            let ([low, _], [_, top]) = (reach(mia, ear), reach(mia, head));
            assert!(low < top, "{volume:?} {}: {low} over {top}", mia.bones[ear].name);
        }
    }
}

/// Not a check: the six in a field, each frame as the game has it and with the
/// mod, to look at. `PINEY_SHOTS` says where to.
#[test]
#[ignore = "pictures"]
fn the_six_in_a_field() {
    crate::test_mods::load();
    for (members, called) in [([BLACK_ROSE, BALMUNG], "rose"), ([MIA, ELK], "mia"), ([HELBA, MIA], "helba")] {
        let Some(mut s) = super::revive::field_with(members) else { return };
        let Ok(mut gs) = Kind::Modern.headless(s.env.archive.clone()) else { return };
        let gs = gs.as_mut();
        gs.set_scale(4);
        let screen = crate::settings::Settings::default().display();
        gs.set_figures(crate::figures::figures(&screen, true, &s.env.iso, &s.env.archive, s.env.volume));
        for (n, (lx, ly, frames)) in
            [(128, 255, 25), (200, 200, 20), (128, 128, 40), (128, 0, 30)].into_iter().enumerate()
        {
            let frame = area15::hold_frame(&mut s, lx, ly, frames);
            for on in ["off", "on"] {
                drawn(&mut s, gs, &frame, &[on], &format!("field-{called}-{n}-{on}"));
            }
        }
    }
}
