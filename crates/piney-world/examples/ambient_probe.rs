//! Answers `tools/test_field_ambient_rs.py`: a field's weather, ambient
//! pictures and background (`piney_world::field::def`'s systems) as
//! `WORLD::Init`, `Generate` and `Draw` make and draw them, one request a
//! line, one JSON line an answer. Numbers are hex, floats their bit
//! patterns. Requests: `field` (the field made: `Init`'s and `Generate`'s
//! systems, `fieldrand`'s counts, and what the port found for the game's
//! side: the lens flare's sun, type 7's fires, the lake) and `frame` (one
//! `WORLD::Draw`: the pictures in order, the calls in order, Ω's runners'
//! places, the counts of `fieldrand` and `ccRand`). Arguments: the disc's
//! image, then `volumeNum`.

use std::io::BufRead;
use std::sync::Arc;

use piney_battle::rand::Genrand;
use piney_data::archive::Archive;
use piney_data::area::AreaFlags;
use piney_data::dungeon::Rng;
use piney_data::field;
use piney_data::iso::Iso;
use piney_data::volume::Volume;
use piney_probe::Command;
use piney_world::area::Corruption;
use piney_world::camera::{self, Cam, CamId, CamList};
use piney_world::ee::{ONE, V4};
use piney_world::field::area::{FieldArea, active_layer};
use piney_world::systems::bird::Bird;
use piney_world::systems::fireflies::{Fireflies, Fireflies2};
use piney_world::systems::fires::Fires;
use piney_world::systems::flare::LensFlare;
use piney_world::systems::haze::Haze;
use piney_world::systems::lake::Lake;
use piney_world::systems::rain::{Rain, Thunder};
use piney_world::systems::scrolls::Scrolls;
use piney_world::systems::sky::{ClumpName, Sky, SkyLayer};
use piney_world::systems::smoke::Smoke2d;
use piney_world::systems::snow::Snow;
use piney_world::systems::tobj::Tobj;
use piney_world::systems::{
    BuildCx, Carried, Drawn, FieldCx, Kind, MapEvent, MapView, NO_SCREEN, Piece, Request, Systems,
};

#[derive(Command)]
#[command(hex)]
enum Req {
    /// `field SEED TYPE WEATHER GROUND OBJECT EVENT PROTECT HACK CRISIS
    /// HEALED SERVER CENTRE[2]`.
    Field {
        seed: u32,
        field_type: u32,
        weather: u32,
        ground: u32,
        object: u32,
        event: i32,
        protect: bool,
        hack: u32,
        crisis: bool,
        healed: bool,
        server: i32,
        centre: [u32; 2],
    },
    /// `frame PLAYER EYE EYE1 ROT ROT2 VIEW (4 words each) EYEVIEW ODD
    /// OFS[2] CENTRE[2] SUN[4] RUNNER0[4] RUNNER1[4]`. The offset, sun and
    /// runners are the game side's; the port has its own from the field.
    Frame { views: [V4; 6], eye_view: bool, odd: bool, _ofs: [u32; 2], centre: [u32; 2], _sun: V4, _runners: [V4; 2] },
}

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","))
}

fn bits(m: glam::Mat4) -> Vec<u32> {
    m.to_cols_array().iter().map(|f| f.to_bits()).collect()
}

fn flat(m: &[V4; 4]) -> Vec<u32> {
    m.iter().flatten().copied().collect()
}

/// The field's systems' state as `Init` and `Generate` left it, with the
/// counts of `fieldrand` after each.
fn state_json(f: &FieldArea, init: u32, made: u32, hum: bool) -> String {
    let s = f.systems();
    let snow: Vec<String> = s
        .get::<Snow>()
        .map_or(&[][..], |x| &x.flakes)
        .iter()
        .map(|s| {
            format!(
                "[{},\"{}\",{},{},{},{}]",
                s.kind,
                s.eff.name,
                list(&s.pos[..3]),
                list(&s.vel[..3]),
                s.timer,
                s.turn
            )
        })
        .collect();
    let smoke = match s.get::<Smoke2d>() {
        Some(s) => {
            let p: Vec<String> = s.puffs.iter().map(|p| format!("[{},{},{},{}]", p[0], p[1], p[2], p[3])).collect();
            format!("{{\"sleep\":{},\"puffs\":[{}]}}", s.sleep, p.join(","))
        }
        None => "null".into(),
    };
    let drops: Vec<String> = s
        .get::<Rain>()
        .map_or(&[][..], |r| &r.drops)
        .iter()
        .map(|d| format!("[\"{}\",{}]", d.drop.name, d.pattern))
        .collect();
    let thunder = s.get::<Thunder>().is_some_and(|t| t.effs.is_some());
    let tobj = match s.get::<Tobj>().and_then(|t| t.tobj.as_ref()) {
        Some(t) => format!(
            "[{},{},{},{},{},{}]",
            t.server,
            t.timer,
            list(&t.pos[..2]),
            t.angle,
            list(&t.rot[..3]),
            u8::from(hum)
        ),
        None => "null".into(),
    };
    let flies: Vec<String> = s
        .get::<Fireflies>()
        .map_or(&[][..], |x| &x.fireflies)
        .iter()
        .map(|f| {
            let keys: Vec<String> = f
                .splines
                .iter()
                .map(|s| {
                    let k: Vec<u32> = s.keys.iter().flat_map(|k| [k.val, k.a, k.b, k.c, k.d, k.span]).collect();
                    list(&k)
                })
                .collect();
            format!("[{},{},[{}]]", f.pattern, list(&f.base[..3]), keys.join(","))
        })
        .collect();
    let roamers: Vec<String> = s
        .get::<Fireflies2>()
        .map_or(&[][..], |x| &x.fireflies)
        .iter()
        .map(|r| format!("[{},{},{},{},{}]", list(&r.pos), list(&r.vel[..3]), r.life, r.timer, r.pattern))
        .collect();
    let bird = match s.get::<Bird>().and_then(|b| b.hawk.as_ref()) {
        Some(b) => list(&b.home[..3]),
        None => "null".into(),
    };
    let sun = s.get::<LensFlare>().filter(|l| l.lit).map_or("null".into(), |l| list(&l.sun));
    let fires: Vec<String> = s.get::<Fires>().map_or(&[][..], |x| &x.places).iter().map(|p| list(&p[..3])).collect();
    let lake = s.get::<Lake>().and_then(Lake::at).map_or("null".into(), |p| list(&p[..3]));
    let fog = piney_world::field::area::fog_params(&f.scene.background.fog);
    let [r, g, b] = fog.colour;
    let fog = list(&[
        u32::from_le_bytes([r, g, b, 0]),
        fog.near.to_bits(),
        fog.far.to_bits(),
        fog.near_rate.to_bits(),
        fog.far_rate.to_bits(),
    ]);
    format!(
        "{{\"init\":{init},\"fog\":{fog},\"gen\":{made},\"snow\":[{}],\"smoke\":{smoke},\"drops\":[{}],\"thunder\":{},\"tobj\":{tobj},\
         \"fireflies\":[{}],\"roamers\":[{}],\"bird\":{bird},\"sun\":{sun},\"fires\":[{}],\"lake\":{lake}}}",
        snow.join(","),
        drops.join(","),
        u8::from(thunder),
        flies.join(","),
        roamers.join(","),
        fires.join(",")
    )
}

/// A sprite as the harness records `ccEff::Draw`.
fn eff_json(s: &piney_world::sprite::EffSprite) -> String {
    format!(
        "[\"eff\",{},\"{}\",{},{},{},{},{},{},{}]",
        active_layer(s.layer),
        s.eff,
        list(&s.pos),
        s.pattern,
        s.scale[0],
        s.scale[1],
        s.rotate,
        s.transparency,
        u8::from(s.state.fog)
    )
}

fn model_json(layer: u8, what: &str, m: &[u32], alpha: u32, shadow: Option<(u32, u8)>) -> String {
    let shadow = shadow.map_or("null".into(), |(z, a)| format!("[{z},{a}]"));
    format!("[\"model\",{layer},\"{what}\",{},{alpha},{shadow}]", list(m))
}

/// The frame's pictures in the game's order: each piece as the harness
/// records the call that draws it, with the writes of the scrolls before
/// the lake and the background where the game makes them.
fn draws_json(f: &FieldArea) -> Vec<String> {
    let s = f.systems();
    let rows = f.rows();
    let mut requests = f.requests(&rows).into_iter();
    let mut out = Vec::new();
    let (mut lake_uv, mut bg_v) = (false, false);
    for d in f.frame() {
        let Drawn::Piece(kind, piece) = *d else { continue };
        let request = requests.next();
        match (kind, piece) {
            (Kind::Sky, Piece::Clump(k)) => {
                let (sky, scrolls) = (s.get::<Sky>().unwrap(), s.get::<Scrolls>().unwrap());
                if !std::mem::replace(&mut bg_v, true) {
                    out.push(format!("[\"bgv\",{}]", piney_world::ee::vftoi12(scrolls.before[0])));
                }
                let c = sky.clump(k);
                let slot = match c.name {
                    ClumpName::Row(r) => r,
                    ClumpName::Aurora => {
                        out.push(format!("[\"bgu\",{}]", scrolls.uv(0)));
                        5
                    }
                    ClumpName::Named(_) => 9,
                };
                let SkyLayer::On(layer) = c.layer else { continue };
                out.push(format!("[\"bg\",{slot},{layer},{}]", list(&bits(sky.world(k).unwrap()))));
            }
            (Kind::Lake, Piece::Anim(k)) => {
                let l = s.get::<Lake>().unwrap();
                if !std::mem::replace(&mut lake_uv, true) {
                    out.push(format!("[\"lakeuv\",{},{}]", l.shown[0], l.shown[1]));
                }
                out.push(model_json(if k == 1 { 6 } else { 1 }, &format!("lake{k}"), &flat(&l.matrix), ONE, None));
            }
            (Kind::Haze, _) => {
                out.push(model_json(6, "haze", &flat(&s.get::<Haze>().unwrap().matrix), 0x3f33_3333, None));
            }
            (Kind::Tobj, Piece::Anim(k)) => {
                let d = s.get::<Tobj>().unwrap().drawn[k];
                let what = if d.play == 0 { "tobj".into() } else { format!("runner{}", d.play - 1) };
                out.push(model_json(5, &what, &flat(&d.matrix), d.alpha, Some(d.shadow)));
            }
            (Kind::Bird, _) => out.push(model_json(5, "bird", &flat(&s.get::<Bird>().unwrap().matrix), ONE, None)),
            (Kind::Smoke, _) => {
                for &[alpha, x, y] in &s.get::<Smoke2d>().unwrap().masks {
                    let size = 0x4400_0000u32;
                    out.push(format!("[\"mask\",3,{alpha},0,0,{x},{y},{size},{size},128,128]"));
                }
            }
            _ => match request {
                Some(Request::Sprite(e)) => out.push(eff_json(&e)),
                _ => out.push(format!("[\"{kind:?} {piece:?}\"]")),
            },
        }
    }
    out
}

/// A call as the harness records it.
fn call_json(e: &MapEvent) -> String {
    match *e {
        MapEvent::Smoke(s) => format!(
            "[\"smoke\",{},{},{},{},{},{},{}]",
            list(&s.pos),
            list(&s.v),
            s.s,
            s.life,
            s.t,
            s.fade_in,
            s.fade_out
        ),
        MapEvent::Se(n) => format!("[\"se\",{n}]"),
        MapEvent::Se3d { n, pos } => format!("[\"se3d\",{n},{}]", list(&pos)),
        MapEvent::SeLoop(p, r) => format!("[\"seloop\",{},{r}]", list(&p[..3])),
        MapEvent::Flash { frames, colour, rect } => format!("[\"flash\",{frames},{colour},{}]", list(&rect)),
        MapEvent::SeLoopStart => "[\"seloopstart\"]".into(),
        MapEvent::SmokeN { .. } => "[\"smoken\"]".into(),
    }
}

/// `fieldrand`'s count after `Init`'s systems alone, made again from the
/// seed over the field as made.
fn init_count(
    archive: &Arc<Archive>,
    volume: Volume,
    f: &FieldArea,
    seed: u32,
    corruption: Corruption,
    centre: V4,
) -> u32 {
    let weather = piney_world::field::ambient::Weather { field_type: f.def.ty, b: f.field.params.weather, corruption };
    let fcx = FieldCx { def: f.def, weather, server: 0, field: Some(f), centre };
    let mut cx = BuildCx {
        archive,
        volume,
        file: &f.bg,
        stem: "",
        crisis: false,
        rng: &mut Rng::new(seed),
        map: None,
        cc: None,
        field: Some(fcx),
        made: Vec::new(),
        rooms: None,
    };
    Systems::build(f.def.init, &mut cx).expect("Init's systems");
    cx.rng.count
}

fn main() {
    let iso_path = std::env::args().nth(1).expect("the disc's image");
    let mut iso = Iso::open(&iso_path).unwrap();
    let volume = iso.volume().unwrap();
    assert_eq!(Some(volume), std::env::args().nth(2).and_then(|n| Volume::from_id(n.parse().ok()?)));
    let archive = Arc::new(Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let mut st: Option<(FieldArea, Genrand, u32)> = None;
    let mut rng = Rng::POWER_ON;
    let mut kept = piney_desktop::SaveState::fresh();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        let out = match Req::parse(&line) {
            Ok(Req::Field {
                seed,
                field_type,
                weather,
                ground,
                object,
                event,
                protect,
                hack,
                crisis,
                healed,
                server,
                centre: [cx, cy],
            }) => {
                let params =
                    field::Params { seed, field_type, weather, ground, object, event, protect, skip_init: false };
                let centre = [cx, cy, 0, ONE];
                let corruption = Corruption::of(volume, hack, AreaFlags { crisis, healed, ..AreaFlags::default() });
                let mut f = FieldArea::with_world(&archive, volume, params, corruption, server, Some(centre), &mut rng)
                    .unwrap();
                kept = piney_desktop::SaveState::fresh();
                let init = init_count(&archive, volume, &f, params.seed, corruption, centre);
                let hum = f.take_made().contains(&MapEvent::SeLoopStart);
                let made = rng.count;
                let answer = state_json(&f, init, made, hum);
                st = Some((f, Genrand::default(), 0));
                answer
            }
            Ok(Req::Frame { views: [player, eye, eye1, rot, rot2, view], eye_view, odd, centre, .. }) => {
                let (f, cc, cc_count) = st.as_mut().unwrap();
                f.core.hits.center = centre;
                // The harness's cameras: tcam (camera 1) and, active, ecam.
                let kind = if eye_view { camera::kind::EYE } else { 0 };
                let mut cams = CamList::new(volume, Cam { pos: eye1, rot, rot3: rot2, ..Cam::default() });
                *cams.cam_mut(CamId::Event) = Cam { pos: eye, view, kind, ..Cam::default() };
                cams.change(CamId::Event);
                let v = MapView { player, odd, ..MapView::new(&cams, &NO_SCREEN) };
                let mut count = 0u32;
                let mut counted = || {
                    count += 1;
                    piney_battle::rand::Rng::rand(cc)
                };
                let events = f.step(&v, true, Some(&mut counted), &mut Carried::with_rng(&mut rng, &mut kept));
                *cc_count += count;
                let draws = draws_json(f);
                let calls: Vec<String> = events.iter().map(call_json).collect();
                let runners: Vec<String> = f
                    .systems()
                    .get::<Tobj>()
                    .map_or(&[][..], |t| &t.drawn)
                    .iter()
                    .filter(|d| d.play > 0)
                    .map(|d| list(&d.matrix[3]))
                    .collect();
                format!(
                    "{{\"draws\":[{}],\"calls\":[{}],\"runners\":[{}],\"rand\":{},\"cc\":{cc_count}}}",
                    draws.join(","),
                    calls.join(","),
                    runners.join(","),
                    rng.count
                )
            }
            Err(e) => format!("{{\"error\":\"{e}\"}}"),
        };
        println!("{out}");
    }
}
