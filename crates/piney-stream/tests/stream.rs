//! The port against the game's own stream code: `stream_fixture.txt`, written
//! by `python3 tools/test_stream_rs.py fixture` from the game's functions run
//! in `tools/eemu.py` on streams 0, 106, 2, 15's first scene, 6 and 18 (over
//! the desktop's resident `str8000e`, `str8001e` and `str8800e`). Bit for
//! bit: the tables and file lists, the skip rule, the draw list, and per frame
//! the frame number, the end, the notes, every object drawn, `world_screen`
//! and `SetLightMatrix`'s light matrix and colours; on each disc a stream with
//! direct or spot lights (`stream_lights_*.txt`). Skipped without the disc.

use std::collections::HashMap;
use std::path::PathBuf;

use piney_data::iso::Iso;
use piney_data::volume::Volume;
use piney_desktop::draw::view::View;
use piney_stream::file::StreamFile;
use piney_stream::scene::{Loaded, Scene};
use piney_stream::{draw, load, table};

fn iso_path() -> Option<PathBuf> {
    let p = std::env::var_os("PINEY_ISO")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso"));
    p.exists().then_some(p)
}

fn fixture() -> Vec<Vec<String>> {
    include_str!("stream_fixture.txt")
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|l| l.split_whitespace().map(str::to_string).collect())
        .collect()
}

fn fnv(h: u64, bytes: &[u8]) -> u64 {
    bytes.iter().fold(h, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

/// A fixture's word for the stream tables a row was read from.
fn version(word: &str) -> table::Version {
    match word {
        "0" => table::Version::Japanese,
        "1" => table::Version::English,
        "2" => table::Version::Parody,
        _ => panic!("version {word}"),
    }
}

/// The `table` rows of a fixture against the port's tables of `volume`:
/// each stream's header, scenes and files read whole first, as
/// `ccStreamInit` and `RequestStrPlay` make them. The rows checked.
fn check_tables(volume: Volume, rows: &[Vec<String>]) -> usize {
    let mut n = 0;
    for f in rows.iter().filter(|f| f[0] == "table") {
        let num: usize = f[1].parse().unwrap();
        let d = table::Def::read(volume, num, version(&f[2])).unwrap();
        let h = &d.header;
        let got = [h.name.clone(), h.ofs.to_string(), h.size.to_string(), h.kind.to_string(), h.flag.to_string()];
        assert_eq!(&got[..], &f[3..8], "{volume:?} stream {num} header");
        let files = d.files(0);
        let at = f.iter().position(|x| x == "scenes").unwrap();
        let pre = f.iter().position(|x| x == "preload").unwrap();
        let scenes: Vec<String> = files
            .scenes
            .iter()
            .map(|e| format!("{}:{}:{}:{}:{}:{}", e.name, e.kind, e.flag, e.gzip, e.ofs, e.size))
            .collect();
        let want: Vec<String> = f[at + 1..pre].iter().filter(|x| *x != "-").cloned().collect();
        assert_eq!(scenes, want, "{volume:?} stream {num} {} scenes", f[2]);
        let preload: Vec<String> = files.preload.iter().map(|e| e.name.clone()).collect();
        let want: Vec<String> = f[pre + 1..].iter().filter(|x| *x != "-").cloned().collect();
        assert_eq!(preload, want, "{volume:?} stream {num} {} preloads", f[2]);
        n += 1;
    }
    n
}

#[test]
fn tables_and_file_lists_match_the_game() {
    let Some(p) = iso_path() else {
        eprintln!("infection.iso not present; skipped");
        return;
    };
    let volume = Iso::open(p).unwrap().volume().unwrap();
    assert_eq!(check_tables(volume, &fixture()), 2 * table::count(volume));
}

/// The later volumes' 140 streams (`stream_tables_mut.txt`, `_out`,
/// `_qua`: `PINEY_VOLUME=... python3 tools/test_stream_rs.py tables`):
/// six new ones before `str6100`, so the covers are 118-125 and the
/// shared `STRSUB` ones run to 138, which events 359 and 360 play. Japan's
/// Vol. 1 (`_inf_jp`) has 106, its Vol. 2 (`_mut_jp`) Infection's 134 and
/// its Vols. 3 and 4 the 140, and as many for Parody Mode.
#[test]
fn the_other_discs_tables_match_the_game() {
    let fixtures = [
        (Volume::Mut, "mutation", include_str!("stream_tables_mut.txt"), 140),
        (Volume::Out, "outbreak", include_str!("stream_tables_out.txt"), 140),
        (Volume::Qua, "quarantine", include_str!("stream_tables_qua.txt"), 140),
        (Volume::InfJp, "infection-jp", include_str!("stream_tables_inf_jp.txt"), 106),
        (Volume::MutJp, "mutation-jp", include_str!("stream_tables_mut_jp.txt"), 134),
        (Volume::OutJp, "outbreak-jp", include_str!("stream_tables_out_jp.txt"), 140),
        (Volume::QuaJp, "quarantine-jp", include_str!("stream_tables_qua_jp.txt"), 140),
    ];
    for (volume, name, text, count) in fixtures {
        let iso = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../work/{name}/{name}.iso"));
        if !volume.taken() || !iso.exists() {
            eprintln!("{name}.iso not present, or a build that does not take it; skipped");
            continue;
        }
        let rows: Vec<Vec<String>> = text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| l.split_whitespace().map(str::to_string).collect())
            .collect();
        assert_eq!(table::count(volume), count);
        assert_eq!(check_tables(volume, &rows), 2 * count, "{volume:?}");
    }
}

/// `RequestStrPlayGH` (`gate_hack_fixture.txt`, `python3
/// tools/test_stream_rs.py gatehack`): the gate hack's scenes and the files
/// read whole first, for every town, the fields `str7000Out` lists and
/// others, crisis or not, in both languages.
#[test]
fn gate_hack_stream_matches_request_str_play_gh() {
    let Some(p) = iso_path() else {
        eprintln!("infection.iso not present; skipped");
        return;
    };
    assert_eq!(gate_hacks(Iso::open(p).unwrap().volume().unwrap(), include_str!("gate_hack_fixture.txt")), 768);
}

/// Japan's Vol. 1's: stream 92, for Parody Mode too; Vol. 2's, 107, and
/// Vols. 3 and 4's, 113.
#[test]
fn japans_gate_hack_matches_request_str_play_gh() {
    for (volume, fixture) in [
        (Volume::InfJp, include_str!("gate_hack_fixture_inf_jp.txt")),
        (Volume::MutJp, include_str!("gate_hack_fixture_mut_jp.txt")),
        (Volume::OutJp, include_str!("gate_hack_fixture_out_jp.txt")),
        (Volume::QuaJp, include_str!("gate_hack_fixture_qua_jp.txt")),
    ] {
        if !piney_data::store::has_tables(volume) {
            eprintln!("skipped: no tables");
            continue;
        }
        assert_eq!(gate_hacks(volume, fixture), 768, "{volume:?}");
    }
}

/// Every line of `fixture` against [`table::gate_hack_files`]; how many.
fn gate_hacks(volume: Volume, fixture: &str) -> usize {
    let mut n = 0;
    for line in fixture.lines().filter(|l| l.starts_with("gate ")) {
        let f: Vec<&str> = line.split_whitespace().collect();
        let v: Vec<i32> = f[2..5].iter().map(|x| x.parse().unwrap()).collect();
        let (crisis, town, field) = (v[0] != 0, v[1], v[2]);
        let d = table::Def::read(volume, piney_data::streams::gate(volume), version(f[1])).unwrap();
        let files = table::gate_hack_files(volume, &d, town, field, crisis).unwrap();
        let at = f.iter().position(|x| *x == "scenes").unwrap();
        let pre = f.iter().position(|x| *x == "preload").unwrap();
        let scenes: Vec<String> = files
            .scenes
            .iter()
            .map(|e| format!("{}:{}:{}:{}:{}:{}", e.name, e.kind, e.flag, e.gzip, e.ofs, e.size))
            .collect();
        assert_eq!(scenes, f[at + 1..pre].to_vec(), "{line}");
        let preload: Vec<&str> = files.preload.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(preload, f[pre + 1..].to_vec(), "{line}");
        n += 1;
    }
    n
}

#[test]
fn skips_match_wait_end() {
    let mut n = 0;
    for f in fixture().iter().filter(|f| f[0] == "skip") {
        let v: Vec<u32> = f[1..].iter().map(|x| x.parse().unwrap()).collect();
        let (mode, desk, flag, push, cancel, skipped) = (v[0], v[1], v[2] as i16, v[3], v[4], v[5] != 0);
        assert_eq!(table::skips(flag, push, cancel, mode == 2 && desk == 1), skipped, "{f:?}");
        n += 1;
    }
    assert!(n > 100);
}

/// Stream `num`'s files loaded as the stream does, over `resident`
/// (`DATA.BIN`'s, loaded first), scene `stem` built.
fn scene(
    iso: &mut Iso,
    volume: piney_data::volume::Volume,
    num: usize,
    stem: &str,
    resident: &[String],
) -> (Loaded, Scene) {
    let d = table::Def::read(volume, num, table::Version::Japanese).unwrap();
    let files = d.files(0);
    let members: Vec<load::Member> =
        files.preload.iter().chain(&files.scenes).map(|e| load::read(iso, &d, e).unwrap()).collect();
    let archive = load::archive(&members.iter().collect::<Vec<_>>()).unwrap();
    let mut loaded = Loaded { volume, ..Loaded::default() };
    if !resident.is_empty() {
        let data = piney_data::archive::Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap();
        loaded.files.extend(resident.iter().map(|stem| StreamFile::read(&data, stem).unwrap()));
    }
    for m in &members {
        loaded.files.push(StreamFile::read(&archive, &m.stem()).unwrap());
    }
    let f = loaded.files.iter().position(|f| f.stem == stem).unwrap_or_else(|| panic!("stream {num}: no {stem}"));
    let s = Scene::new(&loaded, f, 0);
    (loaded, s)
}

#[test]
fn scenes_play_as_the_game_plays_them() {
    let Some(p) = iso_path() else {
        eprintln!("infection.iso not present; skipped");
        return;
    };
    let mut iso = Iso::open(p).unwrap();
    let volume = iso.volume().unwrap();
    let fx = fixture();
    let groups: Vec<usize> = fx.iter().filter(|f| f[0] == "scene").map(|f| f[1].parse().unwrap()).collect();
    let (mut frames, mut lit) = (0, 0);
    for &num in &groups {
        let (f, l) = play(&mut iso, volume, &fx, num);
        (frames, lit) = (frames + f, lit + l);
    }
    eprintln!("{frames} frames, {lit} lit; world_screen and the light matrix bit for bit");
    assert_eq!(groups, vec![0, 106, 2, 15, 6, 18]);
}

/// Each disc's stream with direct or spot lights (`stream_lights_*.txt`,
/// `tools/test_stream_rs.py lights`: Infection's and Mutation's str0090,
/// Outbreak's str1070, Quarantine's str2062, its spot lights the only ones
/// on the four discs) played as the game plays it, the light matrix at the
/// first object drawn bit for bit; some frames lit by a beam or a cone.
#[test]
fn direct_and_spot_lights_on_every_disc() {
    let fixtures = [
        ("infection", include_str!("stream_lights_inf.txt")),
        ("mutation", include_str!("stream_lights_mut.txt")),
        ("outbreak", include_str!("stream_lights_out.txt")),
        ("quarantine", include_str!("stream_lights_qua.txt")),
    ];
    for (name, text) in fixtures {
        let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../work/{name}/{name}.iso"));
        if !p.exists() {
            eprintln!("{name}.iso not present; skipped");
            continue;
        }
        let mut iso = Iso::open(p).unwrap();
        let volume = iso.volume().unwrap();
        let fx: Vec<Vec<String>> = text
            .lines()
            .filter(|l| !l.starts_with('#') && !l.is_empty())
            .map(|l| l.split_whitespace().map(str::to_string).collect())
            .collect();
        let num = fx.iter().find(|f| f[0] == "scene").unwrap()[1].parse().unwrap();
        let (frames, lit) = play(&mut iso, volume, &fx, num);
        eprintln!(
            "{name}: stream {num}, {frames} frames, {lit} lit, {} objects reached by a beam or cone",
            BEAMS.take()
        );
        assert!(lit > 100, "{name}");
    }
}

/// Whether `l` is a direct or spot light whose light reaches `at`.
fn beam(l: &piney_stream::scene::Light, volume: Volume, at: [u32; 4]) -> bool {
    use piney_data::light::Kind;
    matches!(l.light.kind, Kind::Direct { .. } | Kind::Spot { .. })
        && l.light.check_range(volume, at).is_some_and(|(_, c)| c != [0; 4])
}

thread_local! {
    /// The objects drawn that a direct or spot light reached.
    static BEAMS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Stream `num`'s lines of fixture `fx` against the port on `volume`'s
/// disc: the draw list, then per frame the frame, the end, the notes,
/// every object drawn, `world_screen`, the effects and the light matrix,
/// all bit for bit. (frames, lit frames).
fn play(iso: &mut Iso, volume: Volume, fx: &[Vec<String>], num: usize) -> (usize, usize) {
    let (mut frames, mut lit) = (0, 0);
    let lines: Vec<&Vec<String>> =
        fx.iter().filter(|f| f[0] != "table" && f[0] != "skip" && f[1] == num.to_string()).collect();
    let head = lines.iter().find(|f| f[0] == "scene").unwrap();
    let resident = lines.iter().find(|f| f[0] == "resident").map_or(&[][..], |f| &f[2..]);
    let (loaded, mut sc) = scene(iso, volume, num, &head[2], resident);
    let file = &loaded.files[sc.file];
    let name = |obj: u32| file.index_name(obj).unwrap_or_else(|| "?".to_string());
    // A name as the fixture's lines write it, one word.
    let word = |n: String| n.replace('%', "%25").replace(' ', "%20");
    // The draw list.
    assert_eq!(sc.frame_end.to_string(), head[4], "stream {num} frameEnd");
    let want: Vec<(String, String, String)> =
        lines.iter().filter(|f| f[0] == "draw").map(|f| (f[3].clone(), f[4].clone(), f[5].clone())).collect();
    let got: Vec<(String, String, String)> = sc
        .walk()
        .map(|(l, i)| {
            let n = &sc.nodes[i];
            (l.to_string(), word(name(n.obj)), n.parent.map_or("-".to_string(), |p| word(name(sc.nodes[p].obj))))
        })
        .collect();
    assert_eq!(got, want, "stream {num} draw list");
    // The frames.
    let by_step: HashMap<(&str, u32), &Vec<String>> =
        lines.iter().filter(|f| f.len() > 3).map(|f| ((f[0].as_str(), f[3].parse().unwrap_or(0)), *f)).collect();
    sc.decode(&loaded);
    let mut notes = std::mem::take(&mut sc.notes);
    let mut k = 1u32;
    while let Some(f) = by_step.get(&("frame", k)) {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        let mut drawn = 0;
        let mut first = None;
        let mut hl = 0xcbf2_9ce4_8422_2325u64;
        for (_, i) in sc.walk() {
            let Some(tp) = sc.visible(i) else { continue };
            let w = sc.world(i);
            first.get_or_insert(w);
            let (normals, colours) = draw::light_matrix(&sc, w[3]);
            for x in normals.iter().chain(&colours).flatten() {
                hl = fnv(hl, &x.to_le_bytes());
            }
            if sc.lights.iter().any(|l| beam(l, volume, w[3])) {
                BEAMS.set(BEAMS.get() + 1);
            }
            h = fnv(h, name(sc.nodes[i].obj).as_bytes());
            h = fnv(h, &tp.to_bits().to_le_bytes());
            for c in w {
                for x in c {
                    h = fnv(h, &x.to_le_bytes());
                }
            }
            drawn += 1;
        }
        let note_text: Vec<String> =
            notes.iter().rev().map(|n| format!("{}:{:x}:{}", n.frame, n.event, n.param)).collect();
        let note_text = if note_text.is_empty() { "-".to_string() } else { note_text.join(" ") };
        let got = format!("{} {:x} {} {:016x} notes {}", sc.frame_now, sc.state & 0x14, drawn, h, note_text);
        assert_eq!(got, f[4..].join(" "), "stream {num} step {k}");
        // The effect nodes that draw: pattern, place, scale, turn and
        // transparency, hashed in sorted order.
        let mut effs: Vec<Vec<u8>> = sc
            .effs
            .iter()
            .enumerate()
            .filter(|(_, e)| e.pattern != piney_stream::scene::PATTERN_STOP)
            .map(|(j, e)| {
                let w = sc.eff_world(j);
                let mut b = e.pattern.to_le_bytes().to_vec();
                for x in [w[3][0], w[3][1], w[3][2], e.scale[0], e.scale[1], e.rotate, e.transparency] {
                    b.extend(x.to_le_bytes());
                }
                b
            })
            .collect();
        effs.sort();
        match by_step.get(&("eff", k)) {
            Some(l) => {
                let mut he = 0xcbf2_9ce4_8422_2325u64;
                for e in &effs {
                    he = fnv(he, e);
                }
                assert_eq!(format!("{} {:016x}", effs.len(), he), l[4..].join(" "), "stream {num} step {k} effects");
            }
            None => {
                assert!(effs.is_empty(), "stream {num} step {k}: {} effects the game does not draw", effs.len())
            }
        }
        // The camera: SetMatrix_PosRotXYZDebug and SetView in VU0's
        // arithmetic, bit for bit (the fixture's %.9g reads back exact).
        let c = by_step[&("camera", k)];
        let view = View::new(piney_desktop::draw::camera::default_projection(), sc.view_camera());
        let got: Vec<u32> = view.world_screen_bits().concat();
        let want: Vec<u32> = c[4..20].iter().map(|x| x.parse::<f32>().unwrap().to_bits()).collect();
        assert_eq!(got, want, "stream {num} step {k} world_screen");
        // The light at the first object drawn: SetLightMatrix's light
        // matrix (normalised, transposed) and colours, word for word.
        if let Some(l) = by_step.get(&("light", k)) {
            let want: Vec<u32> = l[5..].iter().map(|x| x.parse::<f32>().unwrap().to_bits()).collect();
            let at = first.map_or([0, 0, 0, 0x3f80_0000], |w| w[3]);
            let (normals, colours) = draw::light_matrix(&sc, at);
            let got: Vec<u32> = normals.iter().chain(&colours).flatten().copied().collect();
            lit += 1;
            assert_eq!(got, want, "stream {num} step {k} light matrix and colours");
        }
        // Every object drawn's (a lights fixture's).
        if let Some(l) = by_step.get(&("lights", k)) {
            lit += 1;
            assert_eq!(format!("{drawn} {hl:016x}"), l[4..].join(" "), "stream {num} step {k} lights");
        }
        frames += 1;
        if sc.ended() {
            break;
        }
        sc.decode(&loaded);
        notes = std::mem::take(&mut sc.notes);
        k += 1;
    }
    assert!(!by_step.contains_key(&("frame", k + 1)), "stream {num}: the port ended at step {k}");

    (frames, lit)
}

/// Stream 2's ribbons are morphed (`ccMorpher`, `F_Morpher`): at frame 822
/// each of the four draws with its two targets, whose weights sum to 1, and
/// the blend moves the positions away from the base shape.
#[test]
fn ribbons_are_morphed() {
    let Some(iso) = iso_path() else {
        eprintln!("infection.iso not present; skipped");
        return;
    };
    let mut iso = Iso::open(iso).unwrap();
    let mut rand = piney_data::rand::Rand::default();
    let mut s = piney_stream::Stream::new(&mut iso, 2, &mut rand).unwrap();
    let pad = piney_input::Pad::default();
    let mut frame = piney_render::Frame::new();
    for _ in 0..822 {
        frame = s.step(&pad, &mut rand);
        s.take_requests();
    }
    let archive = s.archive();
    let morphed: Vec<&piney_render::ModelDraw> = frame
        .cmds
        .iter()
        .filter_map(|c| match c {
            piney_render::Cmd::Model(m) if !m.morph.is_empty() => Some(&**m),
            _ => None,
        })
        .collect();
    assert_eq!(morphed.len(), 4);
    for m in morphed {
        let sum: f32 = m.morph.iter().map(|t| t.1).sum();
        assert_eq!(m.morph.len(), 2);
        assert!((sum - 1.0).abs() < 1e-6, "{:?}", m.morph);
        let ccs = piney_data::ccs::Ccs::parse(archive.inflate_named(&m.file).unwrap()).unwrap();
        let models = piney_data::model::models(&ccs).unwrap();
        let find = |o: u32| models.iter().find(|x| x.object == o).unwrap();
        let targets: Vec<_> = m.morph.iter().map(|&(t, w)| (find(t), w)).collect();
        let base = find(m.model);
        let blended = base.morph(0, &targets).unwrap();
        assert_ne!(blended, base.mmats[0].positions, "{}", ccs.object_name(m.model).unwrap_or("?"));
    }
}

/// Outbreak's and Quarantine's streams carry a PCM track a voice language
/// (each Pcm chunk and F_Pcm record its language; `DecodeF_Pcm`, OUT
/// 0x0014d240, reads past the other): the opening (Outbreak's 52,
/// Quarantine's 77) plays its sound through all its frames, about 1600
/// stereo samples a frame, on either voice, and the two differ.
#[test]
fn later_volumes_play_their_voice_track() {
    use piney_input::Pad;
    use piney_stream::{Options, Stream};
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work");
    for (disc, num) in [("outbreak/outbreak.iso", 52), ("quarantine/quarantine.iso", 77)] {
        let path = root.join(disc);
        if !path.exists() {
            eprintln!("skipped: no {disc}");
            continue;
        }
        let mut tracks = Vec::new();
        for english in [false, true] {
            let mut iso = Iso::open(&path).unwrap();
            let mut rand = piney_data::rand::Rand::default();
            let mut s =
                Stream::with_options(&mut iso, num, Options { english, ..Options::default() }, &mut rand).unwrap();
            let pad = Pad::default();
            let (mut frames, mut pcm) = (0u32, Vec::new());
            while !s.done() && frames < 20_000 {
                s.step(&pad, &mut rand);
                frames += 1;
                for r in s.take_requests() {
                    if let piney_stream::Request::Pcm(p) = r {
                        pcm.extend_from_slice(p.samples());
                    }
                }
            }
            let per_frame = pcm.len() as f64 / 2.0 / f64::from(frames);
            assert!((1500.0..1700.0).contains(&per_frame), "{disc} {num} english {english}: {per_frame:.1} a frame");
            tracks.push(pcm);
        }
        let n = tracks[0].len().min(tracks[1].len());
        assert_ne!(tracks[0][..n], tracks[1][..n], "{disc} {num}: the two voices are the same");
    }
}

/// Japan's volumes in Parody Mode: the story's scenes play out of `STR1P.BIN`
/// (2-16), `STR2P.BIN` (24-35), `STR3P.BIN` (53-65) and `STR4P.BIN` (78-93),
/// each as long as the story's own and spoken anew, but for stream 10: Kite's
/// one line there has only its caption changed. The openings of the later
/// three (23, 52, 77) and what follows their stories are copies.
#[test]
fn parody_modes_scenes_are_the_storys_spoken_anew() {
    use piney_input::Pad;
    use piney_stream::{Options, Stream};
    let image = |v: Volume| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../work/{0}/{0}.iso", v.dir()));
    let play = |volume: Volume, num: usize, parody: bool| {
        let mut iso = Iso::open(image(volume)).unwrap();
        let mut rand = piney_data::rand::Rand::default();
        let mut s = Stream::with_options(&mut iso, num, Options { parody, ..Options::default() }, &mut rand)
            .unwrap_or_else(|e| panic!("{volume}: stream {num}, parody {parody}: {e}"));
        let pad = Pad::default();
        let (mut frames, mut voice) = (0u32, 0xcbf2_9ce4_8422_2325);
        while !s.done() && frames < 20_000 {
            s.step(&pad, &mut rand);
            frames += 1;
            for r in s.take_requests() {
                if let piney_stream::Request::Pcm(p) = r {
                    voice = p.samples().iter().fold(voice, |h, x| fnv(h, &x.to_le_bytes()));
                }
            }
        }
        assert!(s.done(), "{volume}: stream {num}, parody {parody}");
        (frames, voice)
    };
    let scenes = [
        (Volume::InfJp, 2..=16),
        (Volume::MutJp, 23..=36),
        (Volume::OutJp, 52..=66),
        (Volume::QuaJp, 77..=91),
        (Volume::QuaJp, 93..=94),
    ];
    let scenes: Vec<(Volume, usize)> = scenes
        .into_iter()
        .filter(|(v, _)| {
            let here = image(*v).exists() && piney_data::store::has_tables(*v);
            if !here {
                eprintln!("skipped: no {v}");
            }
            here
        })
        .flat_map(|(v, nums)| nums.map(move |n| (v, n)))
        .collect();
    std::thread::scope(|s| {
        for first in 0..3 {
            let (scenes, play) = (&scenes, &play);
            s.spawn(move || {
                for &(v, num) in scenes.iter().skip(first).step_by(3) {
                    let (story, parody) = (play(v, num, false), play(v, num, true));
                    assert_eq!(story.0, parody.0, "{v}: stream {num}'s frames");
                    let copied = matches!(num, 10 | 23 | 36 | 52 | 66 | 77 | 94);
                    assert_eq!(story.1 == parody.1, copied, "{v}: stream {num}'s voice");
                }
            });
        }
    });
}

/// Every file each disc's stream table lists opens, by the table's place and
/// under its name, where the disc has the archive (an earlier volume's or a
/// later one's is not there). America's Mutation lists leftovers: its
/// `STRSUBE.BIN` holds 127 to 130 alone, the four its events play.
#[test]
fn every_listed_file_is_where_the_table_says() {
    use piney_data::Error;
    use table::Version;
    for volume in Volume::ALL.into_iter().filter(|&v| piney_data::store::has_tables(v)) {
        let image = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../work/{0}/{0}.iso", volume.dir()));
        if !image.exists() {
            eprintln!("skipped: no {volume}");
            continue;
        }
        let mut iso = Iso::open(image).unwrap();
        let versions: &[Version] = match volume {
            Volume::Inf | Volume::Mut => &[Version::Japanese, Version::English],
            v if v.japan() => &[Version::Japanese, Version::Parody],
            _ => &[Version::English],
        };
        let (mut opened, mut refused) = (0, std::collections::BTreeSet::new());
        for (&version, num) in versions.iter().flat_map(|v| (0..table::count(volume)).map(move |n| (v, n))) {
            let def = table::Def::read(volume, num, version).unwrap();
            let files = def.files(0);
            for e in files.preload.iter().chain(&files.scenes) {
                match load::read(&mut iso, &def, e) {
                    Ok(_) => opened += 1,
                    Err(Error::NotFound(_)) => {}
                    Err(_) => _ = refused.insert(num),
                }
            }
        }
        let leftovers: Vec<usize> =
            if volume == Volume::Mut { vec![92, 126, 131, 132, 133, 134, 135, 136, 137, 138] } else { vec![] };
        assert_eq!(refused.into_iter().collect::<Vec<_>>(), leftovers, "{volume}");
        assert!(opened > 100, "{volume}: {opened}");
    }
}
