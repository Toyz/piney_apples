//! `battle_probe` requests for Skeith (`piney_battle::boss`), as
//! `tools/test_battle_boss_rs.py` sends them: `bossclips` (every clip of `x11`
//! and `xeffect` as `{name: [frames, looping]}`) and `boss ...`: a scene with
//! the boss, Skeith made on it, then FRAMES frames of `Main` with scripted
//! affects on the boss before each (KIND 0 a hit of P0 from Kite, 1 the
//! protect gauge set to P0, 2 affect 13, 3 affect 21, 4 the break count set
//! to P0). One JSON line: the state after the constructor, then each frame.

use piney_battle::boss::blur::{Blur, BlurFunc, Reflex, Statics};
use piney_battle::boss::skeith::{self, Skeith};
use piney_battle::boss::systems::wave::Wave;
use piney_battle::rules::affect::{self, AffectCtx};
use std::cell::RefCell;

use piney_battle::boss::{AfterImageParams, Boss, BossBase, BossEnv, Cams, Cx, EffKind, FxCall, Out, Tbl};
use piney_battle::camera::{Cam, CamId, CamList, Scheme, Shake};
use piney_battle::chara::{AffectFunc, Env};
use piney_battle::enemy::ai::{Genrand, IDENTITY, World};
use piney_battle::event::Events;
use piney_battle::geom::{ONE, V4};
use piney_battle::rand::Rand;
use piney_battle::rules::exp::Party;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;

use piney_probe::{Arg, Counted, Error, Radix, Words};

use crate::Toks;
use crate::probe::{self, BossProbe, Clips, Fighters, Menu, Start, load_clips};

/// Its requests: `bossclips`, `boss` (`run`) and `bossblur`.
pub(crate) struct Cases;

impl BossProbe for Cases {
    const NAME: &'static str = "boss";
    const RUNS: &'static [&'static str] = &["", "blur"];
    type Data = Clips;
    type Case = Case;

    fn case(suffix: &str, _: &str, t: &mut Toks) -> Result<Case, Error> {
        Ok(if suffix == "blur" { Case::Blur(t.arg()?) } else { Case::Fight(t.arg()?) })
    }

    fn load(iso: &str, _: &str) -> Clips {
        load_clips(iso, &["x11", "xeffect"], |_, _, _| {})
    }

    fn clips(data: &Clips) -> &Clips {
        data
    }

    fn run(_: &str, tables: &Tables, clips: &Clips, case: Case) -> String {
        match case {
            Case::Fight(f) => run(tables, clips, *f),
            Case::Blur(b) => blur_main(b),
        }
    }
}

pub(crate) enum Case {
    Fight(Box<Fight>),
    Blur(BlurCase),
}

/// `boss`: scripted affects `FRAME KIND P0`.
pub(crate) type Fight = probe::Fight<(), (usize, i32, i16)>;

fn run(tables: &Tables, clips: &Clips, case: Fight) -> String {
    let probe::Fight {
        fighters: Fighters(mut scene),
        party,
        start: Start { me, center, kpos, kdirc, mut rand, cc, count0, frames },
        own: (),
        script: Counted(script),
        menus: Counted(menus),
        after: (),
        mut blur,
        cams: CamSet(cams, post),
    } = case;
    let cc = RefCell::new(cc);
    let (members, ids) = (party.members(), party.ids);
    for m in members.iter().flatten() {
        scene.chars[*m].affect.func = AffectFunc::None;
    }
    scene.chars[me].affect.func = AffectFunc::Boss;
    crate::boss::row_size(&mut scene, me, tables);
    let party = Party { members, ids, num: members.iter().flatten().count() as i32, lead: 0 };
    let clip = |name: &str| clips.get(name).copied();
    // ccMenu's fields the boss writes: forbid, forbidChatExcept,
    // cursolOff, openReqNum, +0xf0, +0xf2.
    let mut menu: Menu = Menu::default();
    let mut lines = Vec::new();
    let menu_at = |f: usize| menus.iter().rfind(|(k, _)| *k <= f).map_or(-1, |(_, v)| *v);
    let env0 = Env { count: count0, menu_type: -1, ..Env::default() };
    let check = |_: usize| 0;
    let benv = BossEnv { t: tables, clips: &clip, env: &env0, game_over: false, cc: &cc, cams: &cams };
    let actx =
        AffectCtx { party: &party, menu: true, skill_check: &check, boss: Some(&benv), volume: crate::probe_volume() };
    let mut held = cc.borrow_mut();
    let mut cx = Cx {
        t: tables,
        scene: &mut scene,
        party: &party,
        world: World { player: members[0], frame: &IDENTITY, ..World::default() },
        env: &env0,
        actx: &actx,
        rand: &mut rand,
        cc: &mut *held,
        clips: &clip,
        field: &mut piney_battle::boss::NoField,
        game_over: false,
        disc: piney_battle::boss::DiscView::default(),
        gen_alive: &|_| true,
        me,
        out: Vec::new(),
        ev: Events::new(),
    };
    let mut boss = skeith::new(&mut cx, kpos, kdirc, center);
    let out = std::mem::take(&mut cx.out);
    drop(cx);
    drop(held);
    post.apply(&cams, &mut boss.base);
    blur.apply(&out);
    lines.push(with_cams(
        &frame_json(&boss, &scene, me, &out, &rand, &cc.borrow())
            .replace("\"rand\":", &format!("\"menu\":[0,0,0,0,0,0],\"blur\":{},\"rand\":", blur.json())),
        &cams,
        &boss.base,
    ));
    for f in 0..frames {
        let env =
            Env { count: count0 + 1 + f as u32, menu_type: menu_at(f), menu_forbid: menu.forbid, ..Env::default() };
        let benv = BossEnv { t: tables, clips: &clip, env: &env, game_over: false, cc: &cc, cams: &cams };
        let actx = AffectCtx {
            party: &party,
            menu: true,
            skill_check: &check,
            boss: Some(&benv),
            volume: crate::probe_volume(),
        };
        // The scripted affects, before the boss's frame.
        scene.chars[me].foe_state_mut().unwrap().boss = Some(Box::new(boss));
        for &(sf, kind, p0) in script.iter().filter(|s| s.0 == f) {
            let mut ev = Events::new();
            let kite = members[0];
            match kind {
                0 => affect::entry_affect(
                    tables,
                    &mut scene,
                    &actx,
                    me,
                    affect::Affect { by: kite, kind: 1, p: [p0, 0, 0] },
                    &mut rand,
                    &mut ev,
                ),
                1 => scene.param_mut(me).unwrap().pp = p0,
                2 => affect::entry_affect(
                    tables,
                    &mut scene,
                    &actx,
                    me,
                    affect::Affect { by: kite, kind: 13, p: [0; 3] },
                    &mut rand,
                    &mut ev,
                ),
                3 => affect::entry_affect(
                    tables,
                    &mut scene,
                    &actx,
                    me,
                    affect::Affect { by: kite, kind: 21, p: [0; 3] },
                    &mut rand,
                    &mut ev,
                ),
                4 => scene.param_mut(me).unwrap().pp_count = p0,
                _ => {}
            }
            let _ = sf;
        }
        boss = *scene.chars[me].foe_state_mut().unwrap().boss.take().unwrap();
        let mut out = boss.base.take_pending();
        // The affects' writes, then the manager's pass, then the boss's.
        blur.apply(&out);
        blur.frame();
        let pre = out.len();
        let mut held = cc.borrow_mut();
        let mut cx = Cx {
            t: tables,
            scene: &mut scene,
            party: &party,
            world: World { player: members[0], frame: &IDENTITY, ..World::default() },
            env: &env,
            actx: &actx,
            rand: &mut rand,
            cc: &mut *held,
            clips: &clip,
            field: &mut piney_battle::boss::NoField,
            game_over: false,
            disc: piney_battle::boss::DiscView::default(),
            gen_alive: &|_| true,
            me,
            out: Vec::new(),
            ev: Events::new(),
        };
        boss.main(&mut cx);
        out.extend(std::mem::take(&mut cx.out));
        drop(cx);
        drop(held);
        blur.apply(&out[pre..]);
        for o in &out {
            menu.take(o);
        }
        let line = frame_json(&boss, &scene, me, &out, &rand, &cc.borrow()).replace(
            "\"rand\":",
            &format!(
                "\"menu\":[{},{},{},{},{},{}],\"blur\":{},\"rand\":",
                menu.words[0],
                menu.words[1],
                menu.words[2],
                menu.words[3],
                menu.words[4],
                menu.words[5],
                blur.json()
            ),
        );
        lines.push(with_cams(&line, &cams, &boss.base));
    }
    format!("[{}]", lines.join(","))
}

/// An `ENTRYAFTERIMAGE_T` up to `ss`, then its `scaleTime`
/// (tools/test_battle_boss_rs.py `image_words`).
pub(crate) fn image_words(p: &AfterImageParams) -> String {
    [p.color, p.color_alpha, p.color_spd, p.max_frame, p.transparency, p.trans_spd, p.scale_time]
        .map(|w| w.to_string())
        .join(",")
}

/// The effect manager's blur as a harness keeps it: made with the heap's
/// word at `m_exit` and the callbacks' statics the case gives, `Main` run
/// before each boss frame and the boss's writes applied after.
/// The boss's size as `SetBaseParam` leaves it: its base is the boss row's
/// (the request's base id), whose height and width `ccBoss::Draw`'s fade
/// reads; the request carries neither.
pub(crate) fn row_size(scene: &mut Scene, me: usize, tables: &Tables) {
    let id = scene.chars[me].base().id;
    if let Some(r) = usize::try_from(id).ok().and_then(|k| tables.bosses.get(k)) {
        let (height, width) = (r.base.height, r.base.width);
        let b = scene.chars[me].base_mut();
        b.height = height;
        b.width = width;
    }
}

/// camera.cpp as the case lays it in the game's memory
/// (tools/test_battle_boss_rs.py `cam_case`): `setCameraCtrlType(n)`,
/// camID, and tcam, bcam and ecam each: pos and view (x, y, z), rot and
/// rot3 (x, y, z, w), deg (2), type; the shake's slots free; then what the
/// case writes after the constructor ([`Post`]).
pub(crate) struct CamSet(pub(crate) RefCell<Cams>, pub(crate) Post);

/// A camera: pos and view (x, y, z), rot and rot3 (x, y, z, w), deg (2),
/// type.
struct CamArg(Cam);

impl Arg for CamArg {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<CamArg, Error> {
        let ([px, py, pz], [vx, vy, vz]): ([u32; 3], [u32; 3]) = w.arg(radix)?;
        let (rot, rot3, deg, kind) = (w.arg(radix)?, w.arg(radix)?, w.arg(radix)?, w.arg(radix)?);
        Ok(CamArg(Cam { pos: [px, py, pz, ONE], view: [vx, vy, vz, ONE], rot, rot3, deg, kind, ..Cam::default() }))
    }
}

impl Arg for CamSet {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<CamSet, Error> {
        let scheme = Scheme::new(w.arg(radix)?);
        let raw: i32 = w.arg(radix)?;
        let id = CamId::from_raw(raw).ok_or_else(|| Error::Bad { what: "camID 0-3", word: raw.to_string() })?;
        let [CamArg(tcam), CamArg(bcam), CamArg(ecam)] = w.arg(radix)?;
        let mut list = CamList::new(crate::probe_volume(), tcam);
        *list.cam_mut(CamId::Battle) = bcam;
        *list.cam_mut(CamId::Event) = ecam;
        list.change(id);
        let draw = if w.arg::<bool>(radix)? {
            let ([x, y, z], deg1, kind): ([u32; 3], i16, i32) = w.arg(radix)?;
            Some(([x, y, z, ONE], deg1, kind))
        } else {
            None
        };
        let cam_sw = w.arg(radix)?;
        Ok(CamSet(RefCell::new(Cams { list, shake: Shake::default(), scheme }), Post { draw, cam_sw }))
    }
}

/// What the case writes after the constructor (`post_cams`): the draw
/// camera (eye, `deg[1]`, type) into the active one, and `bossCamSW` with
/// a boss camera.
pub(crate) struct Post {
    draw: Option<(V4, i16, i32)>,
    cam_sw: bool,
}

impl Post {
    pub(crate) fn apply(&self, cams: &RefCell<Cams>, b: &mut BossBase) {
        if let Some((pos, deg1, kind)) = self.draw {
            let mut c = cams.borrow_mut();
            let a = c.list.active_mut();
            a.pos = pos;
            a.deg[1] = deg1;
            a.kind = kind;
        }
        if b.cam.is_some() {
            b.cam_sw = self.cam_sw;
        }
    }
}

/// camera.cpp after a frame, as the harness reads it (`cams_state`):
/// camID, each camera's pos, view, rot's x and z, deg and type, and the
/// shake's slots.
pub(crate) fn cams_json(c: &Cams) -> String {
    let cam = |n: CamId| {
        let a = c.list.cam(n);
        format!(
            "[[{}],[{}],{},{},{},{},{}]",
            crate::corbenik::v3(&a.pos),
            crate::corbenik::v3(&a.view),
            a.rot[0],
            a.rot[2],
            a.deg[0],
            a.deg[1],
            a.kind
        )
    };
    let sf: Vec<String> =
        c.shake.sf.iter().map(|s| format!("[{},{},{},{},{}]", s.power, s.cycle, s.rot, s.time, s.dirc)).collect();
    format!(
        "[{},{},{},{},[{}]]",
        c.list.id().raw(),
        cam(CamId::Field),
        cam(CamId::Battle),
        cam(CamId::Event),
        sf.join(",")
    )
}

/// The boss camera (`ccBoss` +0x14c, +0x150 `bossCamSW`) as the harness
/// reads it (`bosscam_state`): null without one.
pub(crate) fn bcam_json(b: &BossBase) -> String {
    let Some(c) = b.cam.as_ref() else { return "null".into() };
    let v = crate::corbenik::v3;
    format!(
        "[{},{},{},{},{},[{}],[{}],[{}],[{}],[{}],[{}],[{}],{},{},{},{},{},{},{},{},{},{},{},{}]",
        u8::from(b.cam_sw),
        u8::from(c.lock),
        u8::from(c.init_lock),
        u8::from(c.quake_flg),
        c.reset,
        v(&c.view),
        v(&c.pos),
        v(&c.rot),
        v(&c.temp_view),
        v(&c.temp_pos),
        v(&c.move_transfer),
        v(&c.quake),
        c.max_range,
        c.xrot,
        c.deg,
        c.mem_dirc_z,
        c.remit_rot_max,
        c.count,
        c.zrot_cont,
        c.camera_type,
        c.ex_lock,
        u8::from(c.zrot_control),
        c.basis_rot,
        c.limit_rot
    )
}

/// `line` (a frame's JSON) with camera.cpp's and the boss camera's state.
pub(crate) fn with_cams(line: &str, cams: &RefCell<Cams>, b: &BossBase) -> String {
    let at = line.rfind("\"rand\":").expect("a frame's rand");
    format!("{}\"cams\":{},\"bcam\":{},{}", &line[..at], cams_json(&cams.borrow()), bcam_json(b), &line[at..])
}

/// The case's three words: `m_exit`'s, then the statics.
impl Arg for ProbeBlur {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<ProbeBlur, Error> {
        let exit = w.arg(radix)?;
        Ok(ProbeBlur::new(Blur::new(exit), w.arg(radix)?))
    }
}

/// Whether `ccBoss03BlurParamCB` has run (its `init`) and its `blurRad`.
#[derive(Arg, Clone, Copy)]
pub(crate) struct BlurStatics {
    init: bool,
    rad: u32,
}

pub(crate) struct ProbeBlur {
    pub(crate) blur: Blur,
    pub(crate) statics: Statics,
    pub(crate) reflex: Option<Reflex>,
}

impl ProbeBlur {
    /// `blur` with the statics the case gives.
    pub(crate) fn new(blur: Blur, s: BlurStatics) -> ProbeBlur {
        let statics = Statics { boss03_rad: s.init.then_some(s.rad), ..Statics::default() };
        ProbeBlur { blur, statics, reflex: None }
    }

    /// `ccBossBlur::Main`, the manager's pass.
    pub(crate) fn frame(&mut self) {
        self.reflex = self.blur.main(&mut self.statics);
    }

    /// The boss's writes this frame, in order.
    pub(crate) fn apply(&mut self, out: &[Out]) {
        for o in out {
            match o {
                Out::Blur(s) => self.blur.set(*s),
                Out::BlurSinRot(r) => self.statics.sin_rot = *r,
                _ => {}
            }
        }
    }

    /// The blur's members, the statics and the frame's reflex, as the
    /// harness reads them.
    pub(crate) fn json(&self) -> String {
        let b = &self.blur;
        let func = match b.func {
            None => "0",
            Some(BlurFunc::Boss03) => "\"boss03\"",
            Some(BlurFunc::Boss06) => "\"boss06\"",
            Some(BlurFunc::Boss08B) => "\"boss08b\"",
        };
        let reflex = self.reflex.map_or("null".into(), |r| format!("[{},{},{}]", r.scale, r.turn, r.abgr));
        format!(
            "[{},{},{},{},{},{},{},{},{},{},{}]",
            b.scale,
            b.scale0,
            b.turn,
            b.turn0,
            b.abgr,
            b.abgr0,
            u8::from(b.enabled),
            b.exit,
            func,
            self.statics.boss03_rad.unwrap_or(0),
            reflex
        )
    }
}

/// `bossblur`: a blur in any state (scale, its start, turn, its start,
/// colour, its copy, enabled, `m_exit`, callback 0 or 1, then the statics
/// and the frames), `Main` run frame by frame; each frame's state.
#[derive(Arg, Clone, Copy)]
pub(crate) struct BlurCase {
    words: [u32; 6],
    enabled: bool,
    exit: u32,
    boss03: bool,
    statics: BlurStatics,
    frames: usize,
}

fn blur_main(c: BlurCase) -> String {
    let mut b = Blur::new(0);
    [b.scale, b.scale0, b.turn, b.turn0, b.abgr, b.abgr0] = c.words;
    b.enabled = c.enabled;
    b.exit = c.exit;
    b.func = c.boss03.then_some(BlurFunc::Boss03);
    let mut p = ProbeBlur::new(b, c.statics);
    let lines: Vec<String> = (0..c.frames)
        .map(|_| {
            p.frame();
            p.json()
        })
        .collect();
    format!("[{}]", lines.join(","))
}

/// A frame's line with the blur's state put in before `"rand"`.
pub(crate) fn with_blur(line: &str, blur: &ProbeBlur) -> String {
    line.replacen("\"rand\":", &format!("\"blur\":{},\"rand\":", blur.json()), 1)
}

fn tbl_num(t: Tbl) -> i32 {
    match t {
        Tbl::None => -1,
        Tbl::Normal => 0,
        Tbl::Super => 1,
        Tbl::Epitaph => 2,
    }
}

pub(crate) fn eff_num(k: EffKind) -> i32 {
    use piney_battle::boss::innis::Element;
    match k {
        EffKind::WaveShock | EffKind::WaveShockScaled { .. } => 0,
        EffKind::MagicSquare { .. } => 1,
        EffKind::ForceGenerator { .. } => 2,
        EffKind::AutoSamonRing { .. } | EffKind::AutoSamonRingOf { .. } => 3,
        EffKind::IceBreak => 4,
        EffKind::Dead => 5,
        EffKind::SamonRing { .. } => 6,
        EffKind::Missile { element: Element::Ice, .. } => 7,
        EffKind::Missile { element: Element::Lightning, .. } => 8,
        EffKind::Missile { element: Element::Blaze, .. } => 9,
        EffKind::Meteorite { .. } => 10,
        EffKind::Needle { .. } => 11,
        EffKind::LeafRing => 12,
        EffKind::MeteoSworm { .. } => 13,
        EffKind::ThunderStorm { .. } => 14,
        EffKind::RockTower { .. } => 15,
        EffKind::FinalPhotonFlash => 16,
        EffKind::Thunderbolt { .. } => 17,
        EffKind::MagicalBall => 18,
        EffKind::HellExpress => 19,
        EffKind::LaserShot => 20,
        EffKind::LightBallShock => 21,
        EffKind::SpikeRain => 22,
        EffKind::Phantom => 23,
        EffKind::Eruption => 24,
        EffKind::CorbenikWave => 26,
        EffKind::Flush => 27,
        EffKind::StarDustFlash => 28,
        EffKind::Transform => 29,
        EffKind::RootDrain => 30,
        EffKind::Thunder3 => 31,
        EffKind::TeraLaser => 32,
        EffKind::RefrectionLaser => 33,
    }
}

pub(crate) fn out_json(o: &Out) -> Option<String> {
    use piney_battle::boss::innis::Gen;
    Some(match o {
        Out::Se3d { se, .. } => format!("[\"se3d\",{se}]"),
        Out::Se { se } => format!("[\"se\",{se}]"),
        Out::Se3dNote { se, note, .. } => format!("[\"se3dnote\",{se},{note}]"),
        Out::Flash { t, colour } => format!("[\"flash\",{t},{colour}]"),
        Out::Effect { id, kind, .. } => format!("[\"eff\",{},{id}]", eff_num(*kind)),
        Out::Cinema(n) => format!("[\"cinema\",{}]", n.unwrap_or(-99)),
        Out::SwitchLayer => "[\"switch_layer\"]".into(),
        Out::StageBegin { rgba, t } => format!("[\"stage_begin\",{rgba},{},{},{}]", t[0], t[1], t[2]),
        Out::StageEnd { rgba, t } => format!("[\"stage_end\",{rgba},{t}]"),
        Out::Skill(_, s) => format!("[\"skill\",{}]", s.sid),
        Out::HitMark { .. } => "[\"hitmark\"]".into(),
        Out::FlyFont { kind, n } => format!("[\"flyfont\",{kind},{n}]"),
        Out::ClearSpcCondition => "[\"clear_spc\"]".into(),
        Out::AfterImage { params, blend } => format!("[\"afterimage\",{},{blend}]", image_words(params)),
        Out::Shield { magic, .. } => format!("[\"shield\",{magic}]"),
        Out::Fx(FxCall::Innis { which, .. }) => match which {
            Gen::InisField(r) => format!("[\"particles\",\"InisField\",{r}]"),
            Gen::Tornado => "[\"particles\",\"Tornado\",0]".into(),
            Gen::Burst(r) => format!("[\"particles\",\"Burst\",{r}]"),
        },
        // The reverse layer's draw: the runtime's; the menu's writes are
        // compared as the menu's state, the cameras as theirs; the rest by
        // their effects.
        Out::DrawWave
        | Out::Reverse
        | Out::CursorOff(_)
        | Out::MenuForbid { .. }
        | Out::StreamMenu { .. }
        | Out::MusicFade { .. }
        | Out::Blur { .. }
        | Out::DeleteCmnd => return None,
        _ => return None,
    })
}

/// No field, but whether the body is pushed (by nothing) this frame.
pub(crate) struct Pushed {
    pub(crate) pushing: bool,
}

impl piney_battle::boss::Field for Pushed {
    fn push(&mut self, _: usize, _: [u32; 4]) -> Option<[u32; 4]> {
        self.pushing.then_some([0; 4])
    }
}

fn frame_json(b: &Boss, scene: &Scene, me: usize, out: &[Out], rand: &Rand, cc: &Genrand) -> String {
    let ch = &scene.chars[me];
    let f = scene.param(me).unwrap();
    let outs: Vec<String> = out.iter().filter_map(out_json).collect();
    let effs: Vec<String> = b
        .base
        .effects
        .slots
        .iter()
        .enumerate()
        .filter_map(|(k, s)| s.as_ref().map(|e| format!("[{k},{},{}]", eff_num(e.kind), u8::from(e.enabled))))
        .collect();
    let party: Vec<String> = scene
        .pc_list
        .iter()
        .map(|&c| format!("[{},{},{}]", scene.chars[c].hp, scene.chars[c].cond[1], scene.chars[c].cond[0]))
        .collect();
    let sk = b.systems.get::<Skeith>().expect("Skeith's own");
    let wave = &b.systems.get::<Wave>().expect("his wave").anm;
    format!(
        "{{\"act\":[{},{},{}],\"pat\":[{},{},{},{}],\"stop\":[{},{},{},{}],\"move\":[{},{},{},{},{}],\
         \"tgt\":[{},{},{}],\"pos\":[{},{},{}],\"posp\":[{},{},{}],\"dirc\":{},\"hp\":[{},{}],\"pp\":[{},{}],\
         \"flags\":[{},{},{},{},{},{},{},{},{},{},{}],\"anm\":[\"{}\",{}],\"wave\":[\"{}\",{},{}],\
         \"tr\":[{},{},{}],\"center\":[{},{}],\"eff\":[{}],\"party\":[{}],\"out\":[{}],\"rand\":{},\"cc\":{}}}",
        b.base.act_num,
        b.base.act_proccess,
        b.base.act_count,
        tbl_num(b.base.pat_tbl),
        b.base.pat_index,
        b.base.pat_num,
        sk.pat_mode,
        b.base.stop_time,
        b.base.stop_counter,
        b.base.stop,
        b.base.stop_count,
        b.base.move_spd,
        b.base.move_dirc,
        b.base.move_vector[0],
        b.base.move_vector[1],
        b.base.move_vector[2],
        ch.target_char.map_or(-1, |t| t as i64),
        b.base.target_dist,
        b.base.target_dirc,
        ch.pos[0],
        ch.pos[1],
        ch.pos[2],
        ch.pos_p[0],
        ch.pos_p[1],
        ch.pos_p[2],
        b.base.dirc[2],
        ch.hp,
        ch.max_hp,
        f.pp,
        f.pp_count,
        b.base.epitaph,
        b.base.cheat_hp,
        b.base.lock_player,
        b.base.erase_target,
        b.base.body_hit_sw,
        b.base.draw_sw,
        b.base.exit,
        b.base.act_forbid,
        b.base.reserve_forbid_menu,
        b.base.reserve_forbid_chat_except,
        b.base.anm_status,
        b.base.anm.clip.as_deref().unwrap_or(""),
        b.base.anm.frame(),
        wave.clip.as_deref().unwrap_or(""),
        wave.frame(),
        wave.speed,
        sk.animate.transparency,
        b.base.set_transparency,
        b.base.transparency,
        b.base.center_dist,
        b.base.center_dirc,
        effs.join(","),
        party.join(","),
        outs.join(","),
        rand.0,
        cc.mti,
    )
}
