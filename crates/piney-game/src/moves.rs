//! The mods' movements for the game's bodies (docs/port/moves.md): a file of
//! the disc with a body in it is read with those clips made again, so that
//! whatever plays them plays these.

use std::collections::{BTreeMap, HashMap};
use std::sync::OnceLock;

use piney_data::anim::{self, Clip};
use piney_data::archive::{Archive, Others, Versions};
use piney_data::scene::Anime;
use piney_mods::{Mod, OwnMoves};
use piney_render::Body;
use piney_render::assets::File;

/// The clips of a body made again, by their names.
type Made = BTreeMap<String, (Anime, Clip)>;

/// What the mods have for each file, and what each has become.
struct All(HashMap<String, Own>);

/// The movements of several mods for one file by the mods' folders, in the
/// mods' order.
type ByMod = Vec<(String, OwnMoves)>;

#[derive(Default)]
struct Own {
    of: ByMod,
    /// Once it has been read; None where it stays the game's.
    file: OnceLock<Option<Vec<u8>>>,
    /// The sets by their names: those of one name are one.
    sets: BTreeMap<String, ByMod>,
    /// Once the file has been read.
    set_files: OnceLock<Vec<(String, Vec<u8>)>>,
}

/// `archive` with the movements of `mods` in its bodies' files.
pub(crate) fn with_moves(archive: Archive, mods: &[Mod]) -> Archive {
    let mut all: HashMap<String, Own> = HashMap::new();
    for m in mods {
        for (stem, moves) in &m.moves {
            all.entry(stem.clone()).or_default().of.push((m.folder.clone(), moves.clone()));
        }
        for (set, moves) in &m.move_sets {
            for (stem, moves) in moves {
                let sets = &mut all.entry(stem.clone()).or_default().sets;
                sets.entry(set.clone()).or_default().push((m.folder.clone(), moves.clone()));
            }
        }
    }
    if all.is_empty() { archive } else { archive.with_versions(std::sync::Arc::new(All(all))) }
}

impl Versions for All {
    fn of(&self, stem: &str, game: &[u8], disc: &Others) -> Option<Vec<u8>> {
        let own = self.0.get(stem).filter(|own| !own.of.is_empty())?;
        own.file.get_or_init(|| made_or_told(stem, "", &own.of, game, disc)).clone()
    }

    fn sets(&self, stem: &str, file: &[u8], disc: &Others) -> Vec<(String, Vec<u8>)> {
        let Some(own) = self.0.get(stem) else { return Vec::new() };
        let made =
            |(set, of): (&String, &ByMod)| Some((set.clone(), made_or_told(stem, &format!("{set}/"), of, file, disc)?));
        own.set_files.get_or_init(|| own.sets.iter().filter_map(made).collect()).clone()
    }
}

/// [`made`], or None and a line in the log.
fn made_or_told(stem: &str, set: &str, own: &ByMod, file: &[u8], disc: &Others) -> Option<Vec<u8>> {
    made(stem, set, own, file, disc).unwrap_or_else(|why| {
        tracing::warn!("the movements for {set}{stem}: {why}; it moves as before");
        None
    })
}

/// The file `stem` with the clips `own` has made again, a later mod's before an
/// earlier one's; None where none is another than the game's. `set` is the
/// folder in `moves` they are of, if any.
fn made(
    stem: &str,
    set: &str,
    own: &[(String, OwnMoves)],
    game: &[u8],
    disc: &Others,
) -> Result<Option<Vec<u8>>, String> {
    let read = |bytes: Vec<u8>, name: &str| File::read(bytes).map_err(|e| format!("{name}: {e}"));
    let file = read(game.to_vec(), stem)?;
    let body = Body::of(&file).ok_or("it has no body that moves")?;
    let mut clips = Made::new();
    for (whose, moves) in own {
        let told = |of: &str, why: String| tracing::warn!("mod {whose}, moves/{set}{of}: {why}");
        if let Some(file) = &moves.made {
            match in_glb(&body, file) {
                Ok((new, faults)) => {
                    faults.into_iter().for_each(|why| told(&format!("{stem}.glb"), why));
                    clips.extend(new);
                }
                Err(why) => told(&format!("{stem}.glb"), why),
            }
        }
        for (name, of) in &moves.of {
            let clip = || match &of.file {
                None => body.as_of(name, &body, &of.name),
                Some(other) => {
                    let bytes = disc(other).ok_or_else(|| format!("the disc has no file {other}"))?;
                    let file = read(bytes, other)?;
                    let theirs = Body::of(&file).ok_or_else(|| format!("{other} has no body that moves"))?;
                    body.as_of(name, &theirs, &of.name)
                }
            };
            match clip() {
                Ok(clip) => drop(clips.insert(name.clone(), clip)),
                Err(why) => told(&format!("{stem}.toml"), why),
            }
        }
    }
    if clips.is_empty() {
        return Ok(None);
    }
    tracing::info!("{set}{stem} moves as mods have it: {}", clips.keys().cloned().collect::<Vec<_>>().join(", "));
    let clips: Vec<_> = clips.into_values().collect();
    anim::remade(&file.ccs, &file.scene, &clips).map(Some).map_err(|e| e.to_string())
}

/// The movements in a mod's `file` that are not as the game's go, and what is
/// wrong with others.
fn in_glb(body: &Body, file: &piney_mods::OwnFile) -> Result<(Made, Vec<String>), String> {
    let all = piney_glb::read_moves(&file.read()?).map_err(|e| e.to_string())?;
    let names: Vec<&str> = body.clips().map(|c| c.0).collect();
    let (mut made, mut faults) = (Made::new(), Vec::new());
    for m in &all.all {
        let Some(name) = called(&m.name, &names) else {
            faults.push(format!("no movement {}; there are {}", m.name, names.join(", ")));
            continue;
        };
        match body.remade(name, &all, m) {
            Ok(None) => {}
            Ok(Some(clip)) => drop(made.insert(name.to_string(), clip)),
            Err(why) => faults.push(why),
        }
    }
    Ok((made, faults))
}

/// Which of `names` a movement called `own` is for: Blender may have put
/// something behind it, `ctu1run0.001` or `ctu1run0_Skeleton`.
fn called<'a>(own: &str, names: &[&'a str]) -> Option<&'a str> {
    let own = own.strip_prefix("ANM_").unwrap_or(own);
    let of = |name: &&&str| {
        let rest = own.strip_prefix(**name);
        rest.is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_alphanumeric()))
    };
    names.iter().filter(of).max_by_key(|name| name.len()).copied()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use piney_data::anim::Animation;
    use piney_data::keyed::Shared;
    use piney_data::volume::Volume;
    use piney_mods::{Of, OwnFile};
    use piney_world::chara::body::Body as Drawn;
    use piney_world::chara::char::Char;

    use super::*;

    /// The files of the discs that are there.
    fn discs() -> impl Iterator<Item = (Volume, Archive)> {
        Volume::PLAYED.into_iter().filter_map(|v| {
            let mut disc = crate::open_disc(crate::check_image(v.dir())).ok()?;
            Some((v, Archive::read(&mut disc, &piney_data::archive::Origin::Data).unwrap()))
        })
    }

    fn file(archive: &Archive, stem: &str) -> File {
        File::read(archive.inflate_named(stem).unwrap()).unwrap()
    }

    /// `archive` with one mod that has `moves` for `stem`.
    fn with(archive: Archive, stem: &str, moves: OwnMoves) -> Archive {
        let mut m = Mod::default();
        m.moves.insert(stem.to_string(), moves);
        with_moves(archive, &[m])
    }

    /// `file`'s body and its movements as `--export-models` writes them, but
    /// for what `change` does to those.
    fn made(file: &File, change: impl FnOnce(&mut Vec<piney_glb::Move>)) -> OwnMoves {
        let body = Body::of(file).unwrap();
        let mut moves = body.moves();
        change(&mut moves);
        let shape = piney_render::shape_of(file, body.model()).unwrap();
        let bytes = Box::leak(piney_glb::write_moving(&shape, &moves).into_boxed_slice());
        OwnMoves { made: Some(OwnFile::Given("moves.glb", bytes)), of: BTreeMap::new() }
    }

    fn clip(file: &File, name: &str) -> Animation {
        let scene = &file.scene;
        let of = |a: &&Anime| file.ccs.object_name(a.object) == Some(&format!("ANM_{name}"));
        Animation::read(&file.ccs, scene, scene.animes.iter().find(of).unwrap()).unwrap()
    }

    /// The body's bones at frame `f` of `clip`, in the game's units.
    fn bones(file: &File, clip: &Animation, f: u32) -> BTreeMap<String, glam::Mat4> {
        let at = piney_data::anim::world(&file.scene, &clip.locals_at(f << 8));
        let of = |(o, m): (u32, glam::Mat4)| Some((file.ccs.object_name(o)?.to_string(), m));
        at.into_iter().filter_map(of).filter(|(n, _)| n.starts_with("OBJ_t0")).collect()
    }

    /// Where its joints are.
    fn joints(file: &File, clip: &Animation, f: u32) -> BTreeMap<String, glam::Vec3> {
        bones(file, clip, f).into_iter().map(|(n, m)| (n, m.w_axis.truncate())).collect()
    }

    /// How each of its bones is turned on the one it is on.
    fn turns(file: &File, clip: &Animation, f: u32) -> BTreeMap<String, glam::Quat> {
        let turn = |m: glam::Mat4| m.to_scale_rotation_translation().1;
        let of = |(o, m): (u32, glam::Mat4)| Some((file.ccs.object_name(o)?.to_string(), turn(m)));
        clip.locals_at(f << 8).into_iter().filter_map(of).filter(|(n, _)| n.starts_with("OBJ_t0")).collect()
    }

    /// How far they are from where they are in `b` at the most, at frame `f`
    /// of `a` and the one of `b` with it.
    fn apart((a, clip_a): (&File, &Animation), (b, clip_b): (&File, &Animation), f: u32) -> f32 {
        let there = joints(b, clip_b, anim::stretched(f, clip_a.frames, clip_b.frames));
        let all = joints(a, clip_a, f);
        all.iter().filter_map(|(n, p)| Some((*p - *there.get(n)?).length())).fold(0.0, f32::max)
    }

    /// On every disc, a man, one with wings, a mage and a Goblin written out for
    /// their author and brought back untouched move as the game has them: not a
    /// byte of their files is another.
    #[test]
    fn what_was_not_changed_is_the_games() {
        for (volume, archive) in discs() {
            for stem in ["ctu1body", "cbu1body", "cwm1body", "egn1"] {
                let Some(game) = archive.find(stem).map(|_| file(&archive, stem)) else {
                    println!("{volume:?}: no {stem}");
                    continue;
                };
                let own = made(&game, |_| {});
                let count = Body::of(&game).unwrap().clips().count();
                let new = with(archive.clone(), stem, own).inflate_named(stem).unwrap();
                println!("{volume:?} {stem}: {count} movements");
                assert!(count > 0 && new == game.ccs.data, "{volume:?} {stem}");
            }
        }
    }

    /// One that was changed goes as it was made, to where the joints are, as
    /// long as that and with its steps in their places; the others stay.
    #[test]
    fn a_movement_made_is_the_one_played() {
        for (volume, archive) in discs() {
            let game = file(&archive, "ctu1body");
            let own = made(&game, |moves| {
                let of = |name: &str| moves.iter().position(|m| m.name == name).unwrap();
                let (run, act) = (of("ctu1run0"), of("ctu1nut3"));
                moves[run].frames = moves[act].frames.clone();
                moves[run].name = "ctu1run0_Skeleton".into();
            });
            let new = file(&with(archive, "ctu1body", own), "ctu1body");
            let (act, run, was) = (clip(&game, "ctu1nut3"), clip(&new, "ctu1run0"), clip(&game, "ctu1run0"));
            assert_eq!((run.frames, run.looping), (act.frames, was.looping), "{volume:?}");
            let far = (0..run.frames).map(|f| apart((&new, &run), (&game, &act), f)).fold(0.0, f32::max);
            println!("{volume:?}: {far} units off");
            assert!(far < 0.2, "{volume:?}: {far}");
            let steps = |a: &Animation| a.notes.iter().map(|n| n.frame as f32 / a.frames as f32).collect::<Vec<_>>();
            let (a, b) = (steps(&run), steps(&was));
            assert!(a.len() == b.len() && a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 0.05), "{a:?} {b:?}");
            for name in ["ctu1atc0", "ctu1wal0", "ctu1nut3"] {
                let (new_one, old_one) = (clip(&new, name), clip(&game, name));
                assert_eq!(apart((&new, &new_one), (&game, &old_one), 3), 0.0, "{volume:?} {name}");
            }
        }
    }

    /// Kite runs as a Heavy Axeman and swings as BlackRose, every bone turned as
    /// theirs, on his own legs: as long as they do, heard and hitting when they
    /// are.
    #[test]
    fn another_ones_movement_is_his() {
        for (volume, archive) in discs() {
            let of = |file: &str, name: &str| Of { file: Some(file.into()), name: name.into() };
            let of = [("ctu1run0", of("cha1body", "cha1run0")), ("ctu1atc0", of("chb1body", "chb1atc0"))];
            let own = OwnMoves { made: None, of: of.clone().map(|(n, of)| (n.to_string(), of)).into() };
            let new = file(&with(archive.clone(), "ctu1body", own), "ctu1body");
            let game = file(&archive, "ctu1body");
            for (name, of) in of {
                let theirs = file(&archive, of.file.as_deref().unwrap());
                let (is, want, was) = (clip(&new, name), clip(&theirs, &of.name), clip(&game, name));
                assert_eq!((is.frames, is.looping), (want.frames, want.looping), "{volume:?} {name}");
                let notes = |a: &Animation| a.notes.iter().map(|n| (n.frame, n.event, n.param)).collect::<Vec<_>>();
                assert_eq!(notes(&is), notes(&want), "{volume:?} {name}");
                let turned = |f: u32| {
                    let there = turns(&theirs, &want, f);
                    let off = |(n, q): (String, glam::Quat)| Some(q.angle_between(*there.get(&n)?).to_degrees());
                    turns(&new, &is, f).into_iter().filter_map(off).fold(0.0, f32::max)
                };
                let off = (0..is.frames).map(turned).fold(0.0, f32::max);
                let from_his = (0..is.frames).map(|f| apart((&new, &is), (&game, &was), f)).fold(0.0, f32::max);
                // What is lowest of him at any time, his toes, and of them.
                let low = |file: &File, clip: &Animation| {
                    let toes = |f| ["OBJ_t0 l toe0", "OBJ_t0 r toe0"].map(|toe| joints(file, clip, f)[toe].z);
                    (0..clip.frames).flat_map(toes).fold(f32::INFINITY, f32::min)
                };
                let toes = [low(&new, &is), low(&theirs, &want), low(&game, &was)];
                println!("{volume:?} {name}: {off} degrees off, {from_his} units from his own; toes {toes:?}");
                assert!(off < 0.2 && from_his > 10.0, "{volume:?} {name}: {off} {from_his}");
                assert!((toes[0] - toes[1]).abs() < 2.5, "{volume:?} {name}: {toes:?}");
            }
        }
    }

    /// A skeleton of two bones with none between them, whose back goes down by
    /// 42 degrees and its head by 14 more.
    fn nod() -> &'static [u8] {
        use glam::{Mat4, Vec3};
        let (back, head) = (Vec3::Y, Vec3::Y * 1.4);
        let bone = |name: &str, on, at| piney_glb::Bone { name: name.into(), on, rest: Mat4::from_translation(at) };
        let bones = vec![bone("OBJ_t0 spine1", None, back), bone("OBJ_t0 head", Some(0), head)];
        let bent = |f: u32| {
            let part = (std::f32::consts::PI * f as f32 / 70.0).sin();
            let turn = |degrees: f32| Mat4::from_rotation_x((degrees * part).to_radians());
            let back = Mat4::from_translation(back) * turn(42.0);
            vec![back, back * Mat4::from_translation(Vec3::Y * 0.4) * turn(14.0)]
        };
        let moves = [piney_glb::Move { name: "ctu1nut3".into(), frames: (0..=70).map(bent).collect() }];
        Box::leak(piney_glb::write_moving(&piney_glb::Shape { bones, ..Default::default() }, &moves).into_boxed_slice())
    }

    /// Two bones are enough: he bends once and no more, and stands on the legs
    /// the game gives him.
    #[test]
    fn he_nods_on_his_own_legs() {
        for (volume, archive) in discs() {
            let own = OwnMoves { made: Some(OwnFile::Given("nod.glb", nod())), of: BTreeMap::new() };
            let new = file(&with(archive.clone(), "ctu1body", own), "ctu1body");
            let game = file(&archive, "ctu1body");
            let (bows, was) = (clip(&new, "ctu1nut3"), clip(&game, "ctu1nut3"));
            assert_eq!((bows.frames, bows.looping), (71, was.looping), "{volume:?}");
            for (f, down, bent) in [(0, 0.0..1.0, 0.0..20.0), (30, 2.0..10.0, 40.0..60.0), (70, 0.0..1.0, 0.0..20.0)] {
                let then = anim::stretched(f, 71, was.frames);
                let head = |file, clip, f| glam::Quat::from_mat4(&bones(file, clip, f)["OBJ_t0 head"]);
                let nod = head(&new, &bows, f).angle_between(head(&game, &was, then)).to_degrees();
                let (a, b) = (joints(&new, &bows, f), joints(&game, &was, then));
                let lower = b["OBJ_t0 head"].z - a["OBJ_t0 head"].z;
                println!("{volume:?} {f}: {lower} lower, {} from there", a["OBJ_t0 head"] - b["OBJ_t0 head"]);
                println!("    its head {nod} degrees from as it was");
                assert!(down.contains(&lower.max(0.0)) && bent.contains(&nod), "{volume:?} {f}: {lower} {nod}");
                for foot in ["OBJ_t0 l foot", "OBJ_t0 r foot", "OBJ_t0 pelvis"] {
                    assert!((a[foot] - b[foot]).length() < 0.01, "{volume:?} {f} {foot}");
                }
            }
        }
    }

    /// The example mod's bow has hips and legs too: he stands on the ground,
    /// straight, where the game has him jump.
    #[test]
    fn he_bows_where_he_stands() {
        let example = std::path::Path::new(crate::test_mods::EXAMPLES).join("good-manners/moves/ctu1body.glb");
        for (volume, archive) in discs() {
            let own = OwnMoves { made: Some(OwnFile::At(example.clone())), of: BTreeMap::new() };
            let new = file(&with(archive.clone(), "ctu1body", own), "ctu1body");
            let game = file(&archive, "ctu1body");
            let (bows, was) = (clip(&new, "ctu1nut3"), clip(&game, "ctu1nut3"));
            // How high something of him is at the least and the most.
            let high = |file: &File, clip: &Animation, of: &str| {
                let all = (0..clip.frames).map(|f| joints(file, clip, f)[of].z);
                all.fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), z| (a.min(z), b.max(z)))
            };
            for of in ["pelvis", "l toe0", "r toe0", "l hand", "head"].map(|n| format!("OBJ_t0 {n}")) {
                println!("{volume:?} {of}: {:?}, the game's {:?}", high(&new, &bows, &of), high(&game, &was, &of));
            }
            let spread = |(low, high): (f32, f32)| high - low;
            assert!(spread(high(&game, &was, "OBJ_t0 pelvis")) > 20.0 && bows.frames == 71, "{volume:?}");
            assert!(spread(high(&new, &bows, "OBJ_t0 pelvis")) < 0.1, "{volume:?}");
            assert!(spread(high(&new, &bows, "OBJ_t0 head")) > 5.0, "{volume:?}");
            for toe in ["OBJ_t0 l toe0", "OBJ_t0 r toe0"] {
                let (low, top) = high(&new, &bows, toe);
                assert!(low > -5.0 && top < 5.0, "{volume:?} {toe}: {low} {top}");
            }
        }
    }

    /// What will not do is left out, and the game's stays.
    #[test]
    fn a_movement_that_is_not_there_changes_nothing() {
        let Some((_, archive)) = discs().next() else { return };
        let game = archive.inflate_named("ctu1body").unwrap();
        for (name, file, of) in [
            ("ctu1run0", Some("nobody"), "x"),
            ("ctu1fly0", None, "ctu1run0"),
            ("ctu1run0", Some("cha1body"), "cha1fly0"),
        ] {
            let of = Of { file: file.map(Into::into), name: of.into() };
            let own = OwnMoves { made: None, of: [(name.to_string(), of)].into() };
            assert!(with(archive.clone(), "ctu1body", own).inflate_named("ctu1body").unwrap() == game, "{name}");
        }
        let own = OwnMoves { made: Some(OwnFile::Given("moves.glb", b"PK")), of: BTreeMap::new() };
        assert!(with(archive, "ctu1body", own).inflate_named("ctu1body").unwrap() == game);
    }

    #[test]
    fn a_movement_is_known_by_the_games_name() {
        let names = ["ctu1run0", "ctu1run", "ctu1atc0"];
        let of = |own| called(own, &names);
        assert_eq!(of("ctu1run0"), Some("ctu1run0"));
        assert_eq!(of("ANM_ctu1run0"), Some("ctu1run0"));
        assert_eq!(of("ctu1run0.001"), Some("ctu1run0"));
        assert_eq!(of("ctu1atc0_Skeleton"), Some("ctu1atc0"));
        assert_eq!((of("ctu1run01"), of("Action")), (None, None));
    }

    /// Chosen in the middle of a movement: a run goes over to the set's at the
    /// same part of the stride, a swing is seen through as it was begun, and
    /// the next is the set's. A set his file has not is his own.
    #[test]
    fn a_set_is_chosen_while_he_moves() {
        const RUN: &str = "ANM_ctu1run0";
        const SWING: &str = "ANM_ctu1atc0";
        for (volume, archive) in discs() {
            let of = |name: &str| Of { file: Some("cha1body".into()), name: name.into() };
            let of = [("ctu1run0", of("cha1run0")), ("ctu1atc0", of("cha1atc0"))];
            let own = OwnMoves { made: None, of: of.map(|(n, of)| (n.to_string(), of)).into() };
            let mut m = Mod::default();
            m.move_sets.insert("axe".into(), [("ctu1body".to_string(), own)].into());
            let archive = Arc::new(with_moves(archive, &[m]));
            let theirs = file(&archive, "cha1body");
            let long = [clip(&theirs, "cha1run0").frames, clip(&theirs, "cha1atc0").frames];
            let kite = |anim| {
                let body = Drawn::read(&archive, "ctu1body", "CMP_trall").unwrap();
                Char::new(Shared::new(body), anim, [0; 4], [0; 4], 0, 0).unwrap()
            };
            let frames = |ch: &Char| ch.body.file.clip(ch.play.anim).frames;

            let mut ch = kite(RUN);
            let his = frames(&ch);
            (0..his / 2).for_each(|_| _ = ch.forward());
            let part = |ch: &Char| ch.play.time as f32 / 256.0 / (frames(ch) - 1) as f32;
            let was = part(&ch);
            ch.move_as(Some("sword"));
            assert_eq!(frames(&ch), his, "{volume:?}: there is no such set");
            ch.move_as(Some("axe"));
            assert_eq!((frames(&ch), ch.anim_name()), (long[0], Some(RUN)), "{volume:?}");
            assert!((part(&ch) - was).abs() < 0.01, "{volume:?}: {was} and {}", part(&ch));
            ch.move_as(None);
            assert!(frames(&ch) == his && (part(&ch) - was).abs() < 0.01, "{volume:?}");

            let mut ch = kite(SWING);
            let his = frames(&ch);
            assert_ne!(his, long[1], "{volume:?}: no test of anything");
            (0..5).for_each(|_| _ = ch.forward());
            let at = ch.play.clone();
            ch.move_as(Some("axe"));
            assert_eq!(ch.play, at, "{volume:?}: a swing begun goes on");
            assert!(ch.set_anim(SWING) && frames(&ch) == long[1] && ch.play.time == 0, "{volume:?}");
            ch.move_as(None);
            assert_eq!(frames(&ch), long[1], "{volume:?}: and so does theirs");
            assert!(ch.set_anim(SWING) && frames(&ch) == his, "{volume:?}");
        }
    }
}
