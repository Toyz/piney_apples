//! Answers `tools/test_effect_spell_rs.py` and `tools/test_effect_skill_rs.py`:
//! runs the port's spells and the skills' other effects on the requests it is
//! sent and prints each answer as one JSON line, so the tests can run the same
//! frames through the game's own code in eemu (`spell_probe ISO < requests`).
//! Numbers are hex; floats travel as their bit patterns. The requests (`reset`,
//! `player`, `camera`, `char`, `skill`, `frame`, `posp`, `affect`, the
//! starters, `spawn`, `set`, `endflag`) are the tests'. `ccSkill::Main` is
//! the battle crate's; the probe does what it does for a spell around
//! [`Effects::spell_system`].

use std::collections::HashMap;
use std::io::BufRead;

use piney_battle::rand::Genrand;
use piney_data::archive::Archive;
use piney_data::iso::Iso;
use piney_effect::draw::{Camera, DrawRec};
use piney_effect::eff::Eff;
use piney_effect::effect::thunder::{Effect2, Lightning, ThunderBolt, ThunderData};
use piney_effect::effect::{Burst, Effect, Obj};
use piney_effect::element::ElmPtr;
use piney_effect::element::drawelm::{AnmObj, DrawElm, DrawKind};
use piney_effect::element::{Animate, Base, Element};
use piney_effect::files::ObjRef;
use piney_effect::particle::{GenRef, Generator};
use piney_effect::spell::Spell;
use piney_effect::spell::summoned::{SummonKind, Summoned};
use piney_effect::spell::upheaval::{MngrKind, PartKind};
use piney_effect::{CharRef, Effects, Event, Host, IntRef, ONE, V4, VecRef, spell::convergence, spell::summons};
use piney_probe::Command;
use piney_world::Rand;

mod args;
use args::{Maybe, Quad, V3};

fn list(v: &[u32]) -> String {
    format!("[{}]", v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "))
}

#[derive(Clone, Copy)]
struct Char {
    pos: V4,
    dirc: V4,
    height: u32,
    width: u32,
    listed: bool,
    dead: i16,
    ty: i32,
    size: i32,
    skill: [i16; 2],
    pos_p: Option<V4>,
    affect: Option<CharRef>,
    /// +0x1e0, an idol's `effsw`.
    effsw: i32,
}

struct Probe {
    rand: Rand,
    mt: Genrand,
    draws: u64,
    player: V4,
    camera: Camera,
    area: (i32, i32, i32),
    ground: u32,
    chars: HashMap<CharRef, Char>,
    /// Every generator started since the reset.
    started: Vec<GenRef>,
}

impl Probe {
    fn new(seed: u64, gseed: u32, area: (i32, i32, i32)) -> Probe {
        Probe {
            rand: Rand(seed),
            mt: Genrand::seeded(gseed),
            draws: 0,
            player: [0, 0, 0, ONE],
            camera: Camera::default(),
            area,
            ground: 0,
            chars: HashMap::new(),
            started: Vec::new(),
        }
    }

    fn ch(&self, c: CharRef) -> Option<&Char> {
        self.chars.get(&c)
    }
}

impl Host for Probe {
    fn rand(&mut self) -> i32 {
        self.rand.rand()
    }
    fn player_pos(&self) -> V4 {
        self.player
    }
    fn camera(&self) -> Camera {
        self.camera
    }
    fn char_pos(&self, c: CharRef) -> V4 {
        self.ch(c).map_or([0, 0, 0, ONE], |c| c.pos)
    }
    fn char_dirc(&self, c: CharRef) -> V4 {
        self.ch(c).map_or([0; 4], |c| c.dirc)
    }
    fn char_height(&self, c: CharRef) -> u32 {
        self.ch(c).map_or(0, |c| c.height)
    }
    fn char_width(&self, c: CharRef) -> u32 {
        self.ch(c).map_or(0, |c| c.width)
    }
    fn check_target(&self, c: CharRef) -> bool {
        self.ch(c).is_some_and(|c| c.listed)
    }
    fn char_dead(&self, c: CharRef) -> i16 {
        self.ch(c).map_or(0, |c| c.dead)
    }
    fn object_size(&self, c: CharRef) -> i32 {
        self.ch(c).map_or(0, |c| c.size)
    }
    fn char_type(&self, c: CharRef) -> i32 {
        self.ch(c).map_or(0, |c| c.ty)
    }
    fn genrand(&mut self) -> u32 {
        self.draws += 1;
        self.mt.next_u32()
    }
    fn area(&self) -> (i32, i32, i32) {
        self.area
    }
    fn char_pos_p(&self, c: CharRef) -> V4 {
        self.ch(c).and_then(|c| c.pos_p).unwrap_or([0; 4])
    }
    fn affect_person(&self, c: CharRef) -> Option<CharRef> {
        self.ch(c).and_then(|c| c.affect)
    }
    /// The ccChar's word at +0x1e0 (an idol's `effsw`), else on.
    fn char_int(&self, c: CharRef, off: u16) -> i32 {
        match off {
            piney_effect::effect::gimmick::IDOL_EFFSW => self.ch(c).map_or(0, |c| c.effsw),
            _ => 1,
        }
    }
    /// The test's flat land at `ground`.
    fn land_hit_check2(&mut self, pos: V4, offset_z: u32, _mask: u32) -> u32 {
        let end = piney_effect::ee::add(pos[2], offset_z);
        let (a, b) = (f32::from_bits(pos[2]), f32::from_bits(end));
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let g = f32::from_bits(self.ground);
        if lo <= g && g <= hi { self.ground } else { piney_effect::NO_HIT }
    }
    /// The test's flat land at `ground`, met on the segment from 105 above
    /// `pos` to 1000 below; else `pos.z`.
    fn land_hit_check(&mut self, pos: V4, _mask: u32) -> u32 {
        let top = f32::from_bits(piney_effect::ee::add(pos[2], 0x42d2_0000));
        let bottom = f32::from_bits(piney_effect::ee::sub(pos[2], 0x447a_0000));
        let g = f32::from_bits(self.ground);
        if bottom <= g && g <= top { self.ground } else { pos[2] }
    }
}

fn who(r: Option<CharRef>) -> i64 {
    r.map_or(-1, i64::from)
}

fn vref(r: Option<VecRef>) -> String {
    match r {
        None => "null".into(),
        Some(VecRef::CharPos(c)) => format!("[\"pos\", {c}]"),
        Some(VecRef::CharDirc(c)) => format!("[\"dirc\", {c}]"),
        Some(VecRef::EffectPos(k)) => format!("[\"effpos\", {k}]"),
        Some(VecRef::EffectRot(k)) => format!("[\"effrot\", {k}]"),
        Some(VecRef::EffectPosT(k)) => format!("[\"effposT\", {k}]"),
        Some(VecRef::CharAt(c, off)) => format!("[\"at\", {c}, {off}]"),
        Some(VecRef::Anchor(k)) => format!("[\"anchor\", {k}]"),
    }
}

fn gref(r: Option<VecRef>) -> String {
    match r {
        Some(VecRef::EffectPos(k)) => format!("[\"eff\", {k}, 0]"),
        Some(VecRef::EffectRot(k)) => format!("[\"eff\", {k}, 32]"),
        r => vref(r),
    }
}

fn slot(fx: &Effects, i: usize, e: &Effect) -> String {
    let bits = u32::from(e.dist_sw)
        | u32::from(e.disp_sw) << 1
        | u32::from(e.pause_sw) << 2
        | u32::from(e.end_flag) << 3
        | u32::from(e.zyx_flag) << 4
        | (u32::from(e.level as u8) & 15) << 5;
    let obj = match &e.obj {
        Obj::None => "null".into(),
        Obj::Clump(o) => format!("[\"clump\", \"{}\"]", fx.assets.name(*o)),
        Obj::Anm { obj, play, .. } => format!("[\"anm\", \"{}\", {}]", fx.assets.name(*obj), play.time),
        Obj::Eff(f) => format!(
            "[\"eff\", {}, {}, {}, {}, {}, {}, {}, {}, {}]",
            f.scale_x,
            f.scale_y,
            f.rotate,
            f.color,
            f.transparency,
            f.flag,
            list(&f.pos),
            f.prim,
            f.clut.map_or("null".into(), |c| format!("\"{}\"", fx.assets.name(c)))
        ),
    };
    // The convergence's pieces keep a pointer to their controller's
    // temp[0]: its slot.
    let temp = if (convergence::PIECE_FIRST..=convergence::PIECE_LAST).contains(&e.id) {
        format!("[[\"eff\", {}], {}, {}, {}]", e.temp[0], e.temp[1], e.temp[2], e.temp[3])
    } else if e.id == summons::DRILL {
        // Its two ccAnm (temp[0], temp[1]): the port keeps them aside.
        let a = |k: usize| {
            fx.spells.drills.get(&i).and_then(|d| d.anm[k].as_ref()).map_or("null".into(), |o| match o {
                Obj::Anm { obj, play, .. } => format!("[\"anm\", \"{}\", {}]", fx.assets.name(*obj), play.time),
                _ => "null".into(),
            })
        };
        format!("[{}, {}, {}, {}]", a(0), a(1), e.temp[2], e.temp[3])
    } else if e.id == summons::LOCKON && e.temp[0] != 0 {
        // The lock-on's pointer to its count: slot + 1 in the port.
        format!("[[\"eff\", {}], {}, {}, {}]", e.temp[0] - 1, e.temp[1], e.temp[2], e.temp[3])
    } else {
        list(&e.temp)
    };
    format!(
        concat!(
            "{{\"i\": {}, \"id\": {}, \"status\": {}, \"life\": {}, \"age\": {}, \"cnt\": {}, \"pat\": {}, ",
            "\"bits\": {}, \"param\": {}, \"flags\": {}, \"pos\": {}, \"offset\": {}, \"rot\": {}, ",
            "\"speed\": {}, \"scale\": {}, \"posT\": {}, \"rotSpeed\": {}, \"velocity\": {}, ",
            "\"transparency\": {}, \"target\": {}, \"posPtr\": {}, \"rotPtr\": {}, \"link\": {}, ",
            "\"temp\": {}, \"sn\": {}, \"obj\": {}}}"
        ),
        i,
        e.id,
        e.status,
        e.life_time,
        e.age,
        e.cnt,
        e.tex_anm_pat,
        bits,
        e.param,
        e.flags,
        list(&e.pos),
        list(&e.offset),
        list(&e.rot),
        list(&e.speed),
        list(&e.scale),
        list(&e.pos_t),
        list(&e.rot_speed.map(u32::from)),
        e.velocity,
        e.transparency,
        who(e.target),
        vref(e.pos_ptr),
        vref(e.rot_ptr),
        e.link.map_or(-1, |l| l as i64),
        temp,
        e.sn,
        obj
    )
}

/// A clump's or animation's fog bit as it draws: (kind, name, bit).
fn fog(fx: &Effects, d: &DrawRec) -> Option<String> {
    let (kind, obj, on) = match d {
        DrawRec::Clump { obj, fog, .. } => ("clump", obj, fog),
        DrawRec::Anm { obj, fog, .. } => ("anm", obj, fog),
        DrawRec::Eff { .. } => return None,
    };
    Some(format!("[\"{kind}\", \"{}\", {}]", fx.assets.name(*obj), u8::from(*on)))
}

fn draw(fx: &Effects, d: &DrawRec) -> String {
    match d {
        DrawRec::Clump { obj, matrix, alpha, layer, clut, .. } => {
            let mut s =
                format!("[\"clump\", \"{}\", {}, {}, {}", fx.assets.name(*obj), list(&matrix.concat()), alpha, layer);
            if clut.is_some() {
                s += &format!(", {}", clut_names(fx, *obj, *clut));
            }
            s + "]"
        }
        DrawRec::Anm { obj, play, matrix, alpha, layer, .. } => format!(
            "[\"anm\", \"{}\", {}, {}, {}, {}]",
            fx.assets.name(*obj),
            play.time,
            list(&matrix.concat()),
            alpha,
            layer
        ),
        DrawRec::Eff { eff, pat, layer } => format!(
            "[\"eff\", {}, {}, {}, {}, {}, {}, {}, {}, {}]",
            eff.chunk,
            pat,
            list(&eff.pos),
            eff.scale_x,
            eff.scale_y,
            eff.rotate,
            eff.color,
            eff.transparency,
            layer
        ),
    }
}

/// `first`: Vol. 1 of Japan's damage calls do not say which spell counts.
fn event(e: &Event, first: bool) -> Option<String> {
    let of = |spell: &u32| if first { "null".to_owned() } else { spell.to_string() };
    Some(match e {
        Event::Sound3d { se, pos } => format!("[\"se3d\", {se}, {}]", list(pos)),
        Event::Sound { se } => format!("[\"se\", {se}]"),
        Event::Sound3dNote { se, pos, note } => format!("[\"se3dnote\", {se}, {}, {note}]", list(pos)),
        Event::CameraShake([power, cycle, time, dirc]) => format!("[\"shake\", {power}, {cycle}, {time}, {dirc}]"),
        Event::Noise { bs } => format!("[\"noise\", {bs}]"),
        Event::SoundNote { se, note } => format!("[\"senote\", {se}, {note}]"),
        Event::SkillDamage { spell, attacker, target, sid } => {
            format!("[\"damage\", {}, {}, {}, {sid}]", who(*attacker), who(*target), of(spell))
        }
        Event::SkillDamageAt { attacker, pos, ttype, sid } => {
            format!("[\"damage_at\", {}, {}, {ttype}, {sid}]", who(*attacker), list(pos))
        }
        Event::SkillDamage2 { spell, attacker, target, pos, ttype, sid } => {
            let (a, t, pos, spell) = (who(*attacker), who(*target), list(pos), of(spell));
            format!("[\"damage2\", {a}, {t}, {pos}, {ttype}, {spell}, {sid}]")
        }
        Event::SkillRelease { .. } => return None,
        Event::Flash { time, color, rect } => format!("[\"flash\", {time}, {color}, {}]", list(rect)),
    })
}

/// A JSON object built member by member, named as DWARF names the game's.
struct J(Vec<String>);

impl J {
    fn new() -> J {
        J(Vec::new())
    }
    fn raw(&mut self, k: &str, v: &str) -> &mut J {
        self.0.push(format!("\"{k}\": {v}"));
        self
    }
    fn i(&mut self, k: &str, v: impl Into<i64>) -> &mut J {
        self.raw(k, &v.into().to_string())
    }
    fn u(&mut self, k: &str, v: u32) -> &mut J {
        self.raw(k, &v.to_string())
    }
    fn v(&mut self, k: &str, v: &[u32]) -> &mut J {
        self.raw(k, &list(v))
    }
    fn s(&self) -> String {
        format!("{{{}}}", self.0.join(", "))
    }
}

fn opt<T: std::fmt::Display>(v: Option<T>) -> String {
    v.map_or("null".into(), |v| v.to_string())
}

fn m4(m: &[[u32; 4]; 4]) -> String {
    format!("[{}]", m.iter().map(|c| list(c)).collect::<Vec<_>>().join(", "))
}

/// `ccAnimateObject`'s members.
fn anim_fields(j: &mut J, a: &Animate) {
    j.u("m_startFade", a.start_fade).u("m_endFade", a.end_fade).u("m_fadeSpd", a.fade_spd);
    j.u("m_fadeAccel", a.fade_accel).i("m_fadeFlag", a.fade_flag);
    j.v("m_startScale", &a.start_scale).v("m_endScale", &a.end_scale).v("m_scaleSpd", &a.scale_spd);
    j.v("m_scaleAccel", &a.scale_accel).i("m_scaleFlag", a.scale_flag).v("m_accel", &a.accel);
    j.v("m_startSpeed", &a.start_speed).v("m_endSpeed", &a.end_speed).i("m_posFlag", a.pos_flag);
    j.i("m_accelFlag", a.accel_flag).v("m_pos", &a.pos).v("m_dirc", &a.dirc).v("m_offset", &a.offset);
    j.v("m_speed", &a.speed).v("m_sp", &a.sp).v("m_ep", &a.ep).v("m_scale", &a.scale);
    j.u("m_transparency", a.transparency);
}

/// An embedded `ccAnimateObject`.
fn animate(a: &Animate) -> String {
    let mut j = J::new();
    anim_fields(&mut j, a);
    j.s()
}

/// `ccAnimateObject` and `ccEffectElement`'s members.
fn base(j: &mut J, b: &Base) {
    anim_fields(j, &b.anim);
    j.raw("m_skillPtr", &opt(b.skill)).raw("m_target", &opt(b.target)).i("m_level", b.level);
    j.i("m_endFlag", b.end_flag).i("m_delFlag", b.del_flag).i("m_life", b.life).i("m_attr", b.attr);
    j.i("m_count", b.count).i("m_proccess", b.proccess).raw("m_status", &format!("{:?}", b.status));
    j.i("m_interval", b.interval).v("m_accel@170", &b.accel);
    j.raw("m_syncPos", &vref(b.sync_pos)).raw("m_syncDirc", &vref(b.sync_dirc));
}

fn thunder_data(d: &ThunderData) -> String {
    let mut j = J::new();
    j.u("DefaultAngle", d.default_angle).u("RandAngle", d.rand_angle).u("DefaultScale", d.default_scale);
    j.u("RandScale", d.rand_scale).i("Mode", d.mode).i("EFF_SW", d.eff_sw).v("RndPoint", &d.rnd_point);
    j.v("OffSet", &d.off_set);
    j.s()
}

fn bolt(fx: &Effects, t: &ThunderBolt) -> String {
    let mut j = J::new();
    base(&mut j, &t.base);
    let tbl: Vec<String> = t.thunder_tbl.iter().map(|p| format!("[{}, {}]", list(&p.spot), p.break_point)).collect();
    j.raw("m_thunderTbl", &format!("[{}]", tbl.join(", "))).v("CenterPos", &t.center_pos).v("TopPos", &t.top_pos);
    j.raw("Pos", "null").raw("Scale", "null").u("TopRange", t.top_range);
    j.u("BottomRange", t.bottom_range).i("Thunder_Mode", t.thunder_mode).i("Num", t.num).i("flg", t.flg);
    j.i("flg2", t.flg2).i("hoge", t.hoge).raw("DefaultData", &thunder_data(&t.default_data));
    j.u("DefaultAngle", t.default_angle).u("RandAngle", t.rand_angle).i("DefaultScale", t.default_scale);
    j.i("RandScale", t.rand_scale).v("RndPoint", &t.rnd_point).raw("SpMat", &m4(&t.sp_mat));
    j.raw("Effccsc", "\"particle\"");
    j.raw("EffCmp", &clump(fx, t.eff_cmp, t.clut)).i("Time", t.time).i("EndFlg", t.end_flg);
    format!("[\"ccThunderBoltElement\", {}]", j.s())
}

/// A CLUT swap (from, to) of `obj`'s file as the harness records
/// `ChangeClut(to, from)`: `[[to, from]]` by name.
fn clut_names(fx: &Effects, obj: ObjRef, clut: Option<(u32, u32)>) -> String {
    let n = |o: u32| format!("\"{}\"", fx.assets.name(ObjRef { file: obj.file, object: o }));
    clut.map_or("null".into(), |(f, t)| format!("[[{}, {}]]", n(t), n(f)))
}

/// A `ccClump *`: its object and CLUT swap.
fn clump(fx: &Effects, obj: Option<ObjRef>, clut: Option<(u32, u32)>) -> String {
    let name = |o: ObjRef| format!("\"{}\"", fx.assets.name(o));
    match obj {
        None => "null".into(),
        Some(o) => {
            let c = clut_names(fx, o, clut);
            format!("[{}, {}]", name(o), c)
        }
    }
}

fn cstr(s: Option<&str>) -> String {
    s.map_or("null".into(), |s| format!("\"{s}\""))
}

fn element(fx: &Effects, e: &Element) -> String {
    let mut j = J::new();
    let cls = match e {
        Element::Busy => "busy",
        Element::Ring(r) => {
            base(&mut j, &r.base);
            j.v("Pos", &r.pos).v("Rot", &r.rot).v("Scale", &r.scale).v("Spoint", &r.spoint);
            j.raw("CMPSTR", &cstr(r.cmp_str)).raw("CLUTSTR", &cstr(r.clut_str)).raw("CLUT", &cstr(r.clut_name));
            j.i("EnyFlg", r.eny_flg).i("Flg", r.flg).raw("FlgP", "null").u("Transparency", r.transparency);
            j.u("Tpoint", r.tpoint).raw("Effccsc", "\"particle\"").raw("EffCmp", &clump(fx, r.eff_cmp, r.clut));
            "ccRingElement"
        }
        Element::Tornade(t) => {
            base(&mut j, &t.base);
            j.i("m_skillPtr@190", t.skill).raw("m_offsets", &m4(&t.offsets)).i("m_index", t.index);
            j.v("m_tPos", &t.t_pos).i("m_skillType", t.skill_type);
            "ccTornadeElement"
        }
        Element::Fall(f) => return fall_elm(fx, f),
        Element::ThunderFall(f) => {
            base(&mut j, &f.base);
            j.raw("m_drawElmTbl", &format!("[{}]", vec!["null"; 256].join(", "))).i("m_elmNum", f.elm_num);
            let el: Vec<String> = f
                .elements
                .iter()
                .map(|s| {
                    let mut k = J::new();
                    k.raw("elm", &draw_elm(fx, &s.elm)).i("interval", s.interval).i("status", s.status);
                    k.s()
                })
                .collect();
            j.raw("m_elements", &format!("[{}]", el.join(", ")));
            j.i("m_skillPtr@5a4", f.skill).v("m_tPos", &f.t_pos);
            "ccThunderFallElement"
        }
        Element::Convergence(c) => {
            base(&mut j, &c.base);
            j.raw("m_drawElmTbl", &format!("[{}]", vec!["null"; 256].join(", "))).i("m_elmNum", c.elm_num);
            let el: Vec<String> = c
                .elements
                .iter()
                .map(|s| {
                    let mut k = J::new();
                    k.raw("elm", &draw_elm(fx, &s.elm)).i("interval", s.interval);
                    k.raw("cp", &format!("[{}, {}]", list(&s.cp[0]), list(&s.cp[1]))).u("time", s.time);
                    k.i("status", s.status).i("life", s.life);
                    k.s()
                })
                .collect();
            j.raw("m_elements", &format!("[{}]", el.join(", "))).i("m_skillPtr@5a4", c.skill);
            j.i("m_generateSEOne", c.generate_se_one).i("m_moveSEOne", c.move_se_one);
            j.i("m_shockSEOne", c.shock_se_one).v("m_tPos", &c.t_pos);
            "ccConvergenceElement"
        }
        Element::Draw(d) => return draw_elm(fx, d),
        Element::Upheaval(u) => {
            base(&mut j, &u.base);
            j.raw("m_drawElmTbl", &format!("[{}]", vec!["null"; 256].join(", "))).i("m_elmNum", 0);
            j.i("m_skillPtr@5a0", u.skill);
            match &u.kind {
                MngrKind::Soil | MngrKind::Dark => {}
                MngrKind::Ice(p) => {
                    let el: Vec<String> = p
                        .elements
                        .iter()
                        .map(|s| {
                            let e = s.elm.as_ref().map_or("null".into(), |e| draw_elm(fx, e));
                            format!("{{\"elm\": {e}, \"status\": {}}}", s.status)
                        })
                        .collect();
                    j.raw("m_elements", &format!("[{}]", el.join(", ")));
                    j.raw("m_bigIce", &p.big_ice.as_ref().map_or("null".into(), |e| draw_elm(fx, e)));
                    j.raw("m_animateBigIce", &animate(&p.animate_big_ice));
                }
                MngrKind::Tree(p) => {
                    j.raw("m_bigTree", &clump(fx, p.big_tree, None)).v("m_treeOffset", &p.tree_offset);
                    j.raw("m_anmRoots", &anm(fx, &p.anm_roots)).raw("m_treeAnimate", &animate(&p.tree_animate));
                    j.raw("m_gpLeaf", if p.gp_leaf.is_some() { "\"ptr\"" } else { "null" });
                }
            }
            j.v("m_tPos", &u.t_pos);
            u.class()
        }
        Element::UpheavalPart(u) => {
            base(&mut j, &u.base);
            match &u.kind {
                PartKind::Rock { rock } => {
                    j.raw("m_rock", &clump(fx, *rock, None));
                }
                PartKind::Tree { tree } => {
                    j.raw("m_tree", &clump(fx, *tree, None));
                }
                PartKind::Hand { hand, offset } => {
                    j.raw("m_hand", &anm(fx, hand)).v("m_offset@1a0", offset);
                }
            }
            u.class()
        }
        Element::Summons(u) => {
            base(&mut j, &u.base);
            j.raw("m_drawElmTbl", &format!("[{}]", vec!["null"; 256].join(", "))).i("m_elmNum", 0);
            j.raw("m_effCircle", &elm_ptr(fx, u.circle)).raw("m_effSummon", &summoned(fx, u.summoned()));
            j.i("m_skillPtr@5a8", u.skill);
            "ccSummonsSystemElement"
        }
        Element::Shield(u) => {
            base(&mut j, &u.base);
            let a = u
                .anm
                .as_ref()
                .map_or("null".into(), |(o, p)| format!("[\"anm\", \"{}\", {}]", fx.assets.name(*o), p.time));
            j.raw("m_anmShield", &a).i("m_targetChar", u.target);
            "ccResistantShieldElement"
        }
        Element::EnergyGrow(u) => {
            base(&mut j, &u.base);
            j.raw("m_energy", &eff_state(fx, u.energy.as_deref()));
            let t: Vec<String> = u
                .tbl
                .iter()
                .map(|p| {
                    let mut k = J::new();
                    k.u("transparency", p.transparency).v("pos", &p.pos).i("status", p.status);
                    k.i("anmIndex", p.anm_index).u("velocity", p.velocity).u("fadeIn", p.fade_in);
                    k.u("fadeOut", p.fade_out).u("noFade", p.no_fade);
                    k.s()
                })
                .collect();
            j.raw("m_energyTbl", &format!("[{}]", t.join(", "))).i("m_tblNum", u.tbl.len() as i64);
            j.i("m_genV", u.gen_v).i("m_genA", u.gen_a).u("m_genRnd", u.gen_rnd);
            j.u("m_movV", u.mov[0]).u("m_movA", u.mov[1]).u("m_movMax", u.mov[2]).u("m_movRnd", u.mov[3]);
            j.u("m_radius", u.rad[0]).u("m_radV", u.rad[1]).u("m_radMax", u.rad[2]).u("m_radRnd", u.rad[3]);
            j.u("m_fadeIn", u.fades[0]).u("m_noFade", u.fades[1]).u("m_fadeOut", u.fades[2]);
            j.u("m_fadeRnd", u.fades[3]);
            "ccEnergyGrowElement"
        }
    };
    format!("[\"{cls}\", {}]", j.s())
}

/// A pointer to an element in the manager: its slot, "gone" once it is
/// not there.
fn elm_ptr(fx: &Effects, p: Option<ElmPtr>) -> String {
    match p {
        None => "null".into(),
        Some(p) => match fx.spells.elements.get_ptr(p) {
            Some(_) => p.slot.to_string(),
            None => "\"gone\"".into(),
        },
    }
}

/// A `ccEff` as the checks compare it: its chunk, position, scale, turn,
/// colour, transparency, PRIM and CLUT.
fn eff_state(fx: &Effects, e: Option<&Eff>) -> String {
    let Some(e) = e else { return "null".into() };
    let clut = e.clut.map_or("null".into(), |c| format!("\"{}\"", fx.assets.name(c)));
    format!(
        "[{}, {}, {}, {}, {}, {}, {}, {}, {clut}]",
        e.chunk,
        list(&e.pos),
        e.scale_x,
        e.scale_y,
        e.rotate,
        e.color,
        e.transparency,
        e.prim
    )
}

fn gp(g: Option<u32>) -> String {
    if g.is_some() { "\"ptr\"".into() } else { "null".into() }
}

fn v2(v: &[V4; 2]) -> String {
    format!("[{}, {}]", list(&v[0]), list(&v[1]))
}

/// A summoned element (`m_effSummon`).
fn summoned(fx: &Effects, u: &Summoned) -> String {
    let mut j = J::new();
    base(&mut j, &u.base);
    j.raw("m_drawElmTbl", &format!("[{}]", vec!["null"; 256].join(", "))).i("m_elmNum", u.elm_num);
    let arr = |v: Vec<String>| format!("[{}]", v.join(", "));
    match &u.kind {
        SummonKind::Fire { elements } => {
            let el =
                elements.iter().map(|s| format!("{{\"elm\": {}, \"interval\": {}}}", draw_elm(fx, &s.elm), s.interval));
            j.raw("m_elements", &arr(el.collect()));
        }
        SummonKind::Water { elements, ice_fall } => {
            let el = elements.as_ref().map_or("null".into(), |els| {
                arr(els
                    .iter()
                    .map(|s| format!("{{\"elm\": {}, \"interval\": {}}}", draw_members(fx, &s.elm), s.interval))
                    .collect())
            });
            j.raw("m_elements", &el).raw("m_gp", "null");
            j.raw("m_iceFall", &ice_fall.as_ref().map_or("null".into(), |f| fall_elm(fx, f)));
        }
        SummonKind::Thunder { bolts, small, base_pos, shock_se_one } => {
            let b =
                bolts.iter().map(|b| format!("{{\"elm\": {}, \"status\": {}}}", draw_members(fx, &b.elm), b.status));
            j.raw("m_thunderTbl", &arr(b.collect()));
            let s =
                small.iter().map(|s| format!("{{\"thunder\": {}, \"status\": {}}}", elm_ptr(fx, s.thunder), s.status));
            j.raw("m_smallThunderTbl", &arr(s.collect())).v("m_basePos", base_pos).i("m_shockSEOne", *shock_se_one);
        }
        SummonKind::Dark { bats, bat_generate_se, bat_shock_se, smoke_generate_se_one, balls, dark_ball } => {
            // Vol. 1 of Japan keeps the curves' points in the world.
            let first = fx.assets.volume.first();
            let cps = if first { "cp" } else { "cpP" };
            let el = bats.as_ref().map_or("null".into(), |v| {
                arr(v
                    .iter()
                    .map(|b| {
                        let mut k = J::new();
                        k.raw("elm", &draw_members(fx, &b.elm)).i("status", b.status).v("spP", &b.sp).v("epP", &b.ep);
                        k.raw(cps, &v2(&b.cp)).u("splineTime", b.t).i("timeMode", b.time_mode);
                        k.s()
                    })
                    .collect())
            });
            j.raw("m_elements", &el).i("m_batGenerateSE", *bat_generate_se).i("m_batShockSE", *bat_shock_se);
            j.i("m_smokeGenerateSEOne", *smoke_generate_se_one);
            let bl = balls.as_ref().map_or("null".into(), |v| {
                arr(v
                    .iter()
                    .map(|b| {
                        let mut k = J::new();
                        k.raw("elm", &draw_members(fx, &b.elm)).v("spP", &b.sp).v("epP", &b.ep);
                        k.raw(cps, &if first { v2(&b.cp) } else { list(&b.cp[0]) });
                        k.i("status", b.status)
                            .u("splineTime", b.t)
                            .u("addTime", b.add_time)
                            .i("timeMode", b.time_mode);
                        k.s()
                    })
                    .collect())
            });
            j.raw("m_ballTbl", &bl).raw("m_darkBall", &draw_elm(fx, dark_ball));
        }
        SummonKind::Soil { elements } => {
            let el = elements.iter().map(|s| {
                format!(
                    "{{\"elm\": {}, \"status\": {}, \"interval\": {}}}",
                    draw_members(fx, &s.elm),
                    s.status,
                    s.interval
                )
            });
            j.raw("m_elements", &arr(el.collect()));
        }
        SummonKind::Tree { needles, roots, gp_leaf, cmp_tree, anm_roots, tree_alpha } => {
            let el = needles.as_ref().map_or("null".into(), |v| {
                arr(v
                    .iter()
                    .map(|n| {
                        let mut k = J::new();
                        k.raw("elm", &draw_members(fx, &n.elm)).i("interval", n.interval).i("status", n.status);
                        k.raw("cp", &v2(&n.cp)).u("splineTime", n.t);
                        k.s()
                    })
                    .collect())
            });
            j.raw("m_needleTbl", &el);
            j.raw("m_rootsTbl", &arr(roots.iter().map(|p| format!("{{\"pos\": {}}}", list(p))).collect()));
            j.raw("m_gpLeaf", &gp(*gp_leaf)).raw("m_cmpTree", &clump(fx, *cmp_tree, None));
            j.raw("m_anmRoots", &anm(fx, &anm_roots.as_deref().cloned())).u("m_treeAlpha", *tree_alpha);
        }
        SummonKind::Goblin { gen_pos, gen_pos_p, elements, stars } => {
            j.v("m_genPos", gen_pos).v("m_genPosP", gen_pos_p);
            let el = elements.as_ref().map_or("null".into(), |v| {
                arr(v
                    .iter()
                    .map(|e| {
                        let mut k = J::new();
                        k.raw("gp", &gp(e.gp)).raw("star", &draw_members(fx, &e.star)).i("status", e.status);
                        k.v("pos", &e.pos).u("splineTime", e.t).u("splineSpd", e.spd).raw("cp", &v2(&e.cp));
                        k.raw("cpP", &v2(&e.cp_p)).v("ep", &e.ep).v("epP", &e.ep_p);
                        k.s()
                    })
                    .collect())
            });
            j.raw("m_elements", &el);
            let st = stars.as_ref().map_or("null".into(), |v| {
                arr(v
                    .iter()
                    .map(|s| {
                        format!(
                            "{{\"elm\": {}, \"interval\": {}, \"status\": {}}}",
                            draw_members(fx, &s.elm),
                            s.interval,
                            s.status
                        )
                    })
                    .collect())
            });
            j.raw("m_starTbl", &st);
        }
    }
    j.v("m_tPos", &u.t_pos);
    format!("[\"{}\", {}]", u.class(), j.s())
}

fn fall_elm(fx: &Effects, f: &piney_effect::spell::fall::FallElement) -> String {
    let mut j = J::new();
    base(&mut j, &f.base);
    j.raw("m_drawElmTbl", &format!("[{}]", vec!["null"; 256].join(", "))).i("m_elmNum", f.elm_num);
    j.u("SPIRAL_RADIUS", f.spiral_radius).u("SPIRAL_HEIGHT", f.spiral_height).i("m_hitCheck", f.hit_check);
    j.u("m_velocity", f.velocity).i("m_skillPtr@5b0", f.skill).i("m_iceShockSEOne", f.ice_shock_se_one);
    let el: Vec<String> = f
        .elements
        .iter()
        .map(|s| {
            let mut k = J::new();
            k.raw("elm", &draw_elm(fx, &s.elm)).u("height", s.height).u("radius", s.radius).u("rad", s.rad);
            k.i("interval", s.interval).i("status", s.status).i("seOn", s.se_on);
            k.s()
        })
        .collect();
    j.raw("m_elements", &format!("[{}]", el.join(", ")));

    format!("[\"ccFallElement\", {}]", j.s())
}

fn anm(fx: &Effects, a: &Option<AnmObj>) -> String {
    a.as_ref().map_or("null".into(), |a| format!("[\"anm\", \"{}\", {}]", fx.assets.name(a.obj), a.play.time))
}

/// A table of `n` generators, those past `g` never set.
fn gps(g: impl IntoIterator<Item = Option<u32>>, n: usize) -> String {
    let all: Vec<String> = g.into_iter().chain(std::iter::repeat(None)).take(n).map(gp).collect();
    format!("[{}]", all.join(", "))
}

/// A drawn element: `[class, {members}]`.
fn draw_elm(fx: &Effects, d: &DrawElm) -> String {
    format!("[\"{}\", {}]", d.class(), draw_members(fx, d))
}

/// A drawn element's members (as one held in a table is dumped).
fn draw_members(fx: &Effects, d: &DrawElm) -> String {
    let mut j = J::new();
    base(&mut j, &d.base);
    match &d.kind {
        DrawKind::Fire { anm: a, kasa, kasa_rot, sync_sw, count, gp } => {
            j.raw("m_anmFire", &anm(fx, a)).raw("m_cmpKasa", &clump(fx, *kasa, None)).u("m_kasaRot", *kasa_rot);
            j.i("m_syncSW", *sync_sw).i("m_count@1a0", *count);
            if fx.assets.volume.first() {
                j.raw("m_gp", &gps(*gp, 3));
            }
        }
        DrawKind::Rock { cmp } => {
            j.raw("m_cmpRock", &clump(fx, *cmp, None));
        }
        DrawKind::Dark { cmp } => {
            j.raw("m_cmpDark", &clump(fx, *cmp, None));
        }
        DrawKind::Ice { cmp } => {
            j.raw("m_cmpIce", &clump(fx, *cmp, None));
        }
        DrawKind::Thunder { bow, sprite, connection, index, anm_index, b_shock } => {
            let first = fx.assets.volume.first();
            let c = connection.iter().zip(index).map(|(c, i)| {
                let mut k = J::new();
                k.v("pos", &c[0]);
                if first {
                    k.i("index", *i);
                } else {
                    k.v("posP", &c[1]);
                }
                k.s()
            });
            let c: Vec<String> = c.collect();
            if first {
                j.raw("m_thunder", &eff_state(fx, sprite.as_deref()));
            }
            j.raw("m_bow", &clump(fx, *bow, None)).raw("m_connection", &format!("[{}]", c.join(", ")));
            j.i("m_anmIndex", *anm_index).i("m_bShock", *b_shock);
        }
        DrawKind::FireBall { anm: a, gp } => {
            j.raw("m_anmBall", &anm(fx, a));
            if fx.assets.volume.first() {
                j.raw("m_gp", &gps(*gp, 2));
            }
        }
        DrawKind::PlasmaBall { anm: a, org_scale, gp: g } => {
            j.raw("m_anmBall", &anm(fx, a)).u("m_orgScale", *org_scale);
            if fx.assets.volume.first() {
                j.raw("m_gp", &gp(*g));
            }
        }
        DrawKind::DarkBat { anm: a } => {
            j.raw("m_anmBat", &anm(fx, a));
        }
        DrawKind::Blantch { cmp } => {
            j.raw("m_cmpTree", &clump(fx, *cmp, None));
        }
        DrawKind::Explode { anm: a, subst } => {
            j.raw("m_anm", &anm(fx, a));
            let s: Vec<String> = subst.iter().map(|(o, c)| format!("[\"{o}\", \"{c}\"]")).collect();
            j.raw("subst", &format!("[{}]", s.join(", ")));
        }
        DrawKind::MagicCircle { cmp, clut, scale_spd, scale_limit, fade_spd, fade_limit } => {
            j.raw("m_cmpCircle", &clump(fx, *cmp, *clut))
                .u("m_scaleSpd@194", *scale_spd)
                .u("m_scaleLimit", *scale_limit);
            j.u("m_fadeSpd@19c", *fade_spd).u("m_fadeLimit", *fade_limit);
        }
        DrawKind::Bubble { eff, pat } => {
            j.raw("m_bubble", &eff_state(fx, eff.as_deref())).u("m_pat", *pat);
        }
        DrawKind::Needle { cmp } => {
            j.raw("m_needle", &clump(fx, *cmp, None));
        }
        DrawKind::Star { eff, gp_sm, gp_tail, gp_tail2 } => {
            j.raw("m_star", &eff_state(fx, eff.as_deref())).raw("m_gpSm", &gp(*gp_sm)).raw("m_gpTail", &gp(*gp_tail));
            j.raw("m_gpTail2", &gp(*gp_tail2));
        }
        DrawKind::DarkBall { gp_star, gp_conv, eff } => {
            // One on America's discs, a table of seven on Vol. 1 of Japan.
            let first = fx.assets.volume.first();
            let stars = gp_star.iter().copied().map(Some);
            let stars = if first { gps(stars, 7) } else { gp(gp_star.first().copied()) };
            j.raw("m_gpStar", &stars).raw("m_gpConv", &gp(*gp_conv)).raw("m_effDark", &eff_state(fx, eff.as_deref()));
        }
        DrawKind::LightBall { gp_ball, cmp_ball } => {
            j.raw("m_gpBall", &gp(*gp_ball)).raw("m_cmpBall", &clump(fx, *cmp_ball, None));
        }
    }
    j.s()
}

fn effect2(fx: &Effects, i: usize, e: &Effect2) -> String {
    format!(
        "{{\"i\": {i}, \"end\": {}, \"id\": {}, \"status\": {}, \"life\": {}, \"age\": {}, \"cnt\": {}, \"target\": {}, \"eff\": {}}}",
        u8::from(e.end_flag),
        e.id,
        e.status,
        e.life_time,
        e.age,
        e.cnt,
        who(e.target),
        match &e.bolt {
            None => "null".into(),
            Some(Lightning::Element(b)) => bolt(fx, b),
            // The bosses' own check compares its strokes.
            Some(Lightning::Boss(_)) => "[\"ccBossEffThunderbolt\"]".into(),
        }
    )
}

/// The volume's `particleForceFieldTbl` (INF main 0x00343850, 4736 bytes).
static FF_TBL: std::sync::OnceLock<std::ops::Range<u32>> = std::sync::OnceLock::new();

fn generator(g: &Generator) -> String {
    // A force field passed to the constructor (outside
    // particleForceFieldTbl), as the harness names it: its address; the
    // row's own: null.
    let tbl = FF_TBL.get().cloned().unwrap_or(0..0);
    let ff: Vec<String> =
        g.ff.iter()
            .map(|f| match f {
                Some(f) if !tbl.contains(&f.va) => f.va.to_string(),
                _ => "null".into(),
            })
            .collect();
    format!(
        concat!(
            "{{\"row\": {}, \"ff\": [{}], \"sync\": [{}, {}, {}], \"syncSW\": {}, \"types\": {}, \"pTexMod\": {}, ",
            "\"rot\": {}, \"pos\": {}, \"pos2\": {}, \"offset\": {}, \"offset2\": {}, \"velocity\": {}}}"
        ),
        if g.row == usize::MAX { format!("[\"va\", {}]", g.param.map_or(0, |p| p.va)) } else { g.row.to_string() },
        ff.join(", "),
        gref(g.sync_rot),
        gref(g.sync_pos),
        gref(g.sync_pos2),
        match g.sync_sw {
            None => "null".into(),
            Some(IntRef::EffectFlags(k)) => format!("[\"eff\", {k}, 104]"),
            Some(IntRef::EffectTemp(k, t)) => format!("[\"eff\", {k}, {}]", 0xa0 + 4 * t),
            Some(IntRef::CharAt(c, off)) => format!("[\"at\", {c}, {off}]"),
        },
        u32::from(g.sync_pos_type) | u32::from(g.sync_pos_type2) << 1,
        g.p_tex_mod,
        list(&g.rot),
        list(&g.pos),
        list(&g.pos2),
        list(&g.offset),
        list(&g.offset2),
        list(&g.velocity)
    )
}

fn skill(fx: &Effects, s: &Spell) -> String {
    let flags = (s.stype as u32 & 15) | ((s.status as u32) & 3) << 4 | u32::from(s.hold) << 8;
    let eff: Vec<String> = s.eff_ptr.iter().map(|e| e.map_or(-1, |k| k as i64).to_string()).collect();
    // +0x70, from Mutation on.
    let req = if !fx.assets.volume.later() { String::new() } else { format!(", \"tPosReq\": {}", list(&s.t_pos_req)) };
    format!(
        concat!(
            "{{\"key\": {}, \"live\": {}, \"id\": {}, \"flags\": {}, \"level\": {}, \"count\": {}, \"trigger\": {}, ",
            "\"step\": {}, \"effNum\": {}, \"atkCnt\": {}, \"tempCnt\": {}, \"skillType\": {}, \"tType\": {}, ",
            "\"cPos\": {}, \"cDirc\": {}, \"cHeight\": {}, \"tPos\": {}, \"creator\": {}, \"target\": {}, ",
            "\"effPtr\": [{}], \"effElm\": {}{}}}"
        ),
        s.key,
        s.live,
        s.id,
        flags,
        s.level,
        s.count,
        s.trigger,
        s.step,
        s.eff_num,
        s.atk_cnt,
        s.temp_cnt,
        s.skill_type,
        s.t_type,
        list(&s.c_pos),
        list(&s.c_dirc),
        s.c_height,
        list(&s.t_pos),
        who(s.creator),
        who(s.target),
        eff.join(", "),
        // An element deleted since is a dangling pointer in the game.
        s.elm.map_or("-1".into(), |e| if fx.spells.elements.get(e).is_some() {
            e.to_string()
        } else {
            "\"gone\"".into()
        }),
        req
    )
}

/// `ccSkill::Main` (gcmn 0x005731d0) for an attack spell with no
/// animation, around the port's system: the battle crate's
/// `SkillRun::main` does the same. Returns the endFlag.
fn skill_main(fx: &mut Effects, host: &mut Probe, key: u32) -> i8 {
    let Some(s) = fx.spells.get(key).cloned() else { return 1 };
    if s.status != 0 {
        return s.status;
    }
    let mut s = s;
    if let Some(c) = s.creator
        && (!host.check_target(c) || !matches!(host.char_dead(c), 0 | 1))
    {
        s.creator = None;
    }
    if let Some(c) = s.creator
        && host.check_target(c)
    {
        s.c_pos = host.char_pos(c);
        s.c_dirc = host.char_dirc(c);
    }
    let goes_on = s.skill_type & 0x4000 != 0;
    let release = |s: &Spell, host: &mut Probe| {
        if let Some(c) = s.creator
            && (s.stype == 0 || s.stype == 2)
            && let Some(ch) = host.chars.get_mut(&c)
        {
            ch.skill = [0, 0];
        }
    };
    if s.stype == 0 || s.stype == 2 {
        let gone = s.creator.is_none_or(|c| !host.check_target(c) || host.char_dead(c) != 0);
        if gone && s.skill_type & 1 != 0 {
            s.status = -1;
            *fx.spells.get_mut(key).unwrap() = s;
            return -1;
        }
    }
    if let Some(t) = s.target {
        if host.check_target(t) {
            if host.char_dead(t) == 0 || goes_on {
                s.t_pos = host.char_pos(t);
            } else {
                s.status = 1;
                release(&s, host);
                *fx.spells.get_mut(key).unwrap() = s;
                return 1;
            }
        } else if goes_on {
            s.target = None;
        } else {
            s.status = 1;
            release(&s, host);
            *fx.spells.get_mut(key).unwrap() = s;
            return 1;
        }
    }
    let count = s.count;
    *fx.spells.get_mut(key).unwrap() = s;
    if fx.spells.get(key).unwrap().skill_type & 2 != 0 {
        if !fx.spell_system(host, key) {
            let s = fx.spells.get_mut(key).unwrap();
            s.status = 1;
            release(s, host);
        }
    } else if fx.spells.get(key).unwrap().id != 0 {
        fx.spells.get_mut(key).unwrap().status = 1;
    }
    // ccSkillHold when holdFlag is set: the battle crate's.
    let s = fx.spells.get_mut(key).unwrap();
    s.count = count.wrapping_add(1);
    s.status
}

/// The harness's requests, numbers in hex.
#[derive(Command)]
#[command(hex)]
enum Req {
    /// The seeds (`rand`'s and `genrand`'s) and the area (a town when its
    /// first is 0).
    Reset {
        seed: u32,
        gseed: u32,
        area: (i32, i32, i32),
    },
    Player(V3),
    Ground(u32),
    Camera {
        eye: V3,
        pos: V3,
        view: V3,
    },
    /// A character: its handle, place, size, direction and state. What the
    /// requests below set on it is kept.
    Char {
        handle: u32,
        pos: V3,
        height: u32,
        width: u32,
        dirc: [u32; 3],
        listed: bool,
        dead: i16,
        ty: i32,
        size: i32,
    },
    /// `ccSkill::Request`: the key, skill, state, caster and target.
    Skill {
        key: u32,
        sid: i32,
        st: i8,
        caster: Maybe,
        target: Maybe,
    },
    Frame,
    Posp {
        handle: u32,
        pos: V4,
    },
    Affect {
        handle: u32,
        by: Maybe,
    },
    Effsw {
        handle: u32,
        sw: i32,
    },
    Endflag(usize),
    /// A slot's field, as the game's code would set it.
    Set {
        slot: usize,
        field: Field,
    },
    #[command(flatten)]
    Start(Start),
}

/// A slot's field and its value.
#[derive(Command)]
#[command(hex)]
enum Field {
    Pos(Quad),
    Offset(Quad),
    Rot(Quad),
    Speed(Quad),
    Scale(Quad),
    #[command(name = "posT")]
    PosT(Quad),
    Temp(Quad),
    Life(i16),
    Transparency(u32),
    Param(i32),
    Flags(i32),
    Target(Maybe),
}

/// The starters: each answers what it returned, the events and the
/// generators it started.
#[derive(Command)]
#[command(hex)]
enum Start {
    #[command(name = "skillstart")]
    Skill {
        ch: u32,
        sid: i32,
        a: i32,
        b: i32,
    },
    #[command(name = "skillstartp")]
    SkillParam {
        ch: u32,
        sid: i32,
        a: i32,
        b: i32,
    },
    #[command(name = "skillstarteffect")]
    SkillEffect {
        ch: u32,
        attr: i32,
        b: i32,
    },
    Shock {
        pos: V3,
        attr: i32,
    },
    Heal {
        ch: u32,
        n: i32,
    },
    #[command(name = "healskill")]
    HealSkill {
        ch: u32,
        sid: i32,
    },
    Cure(u32),
    Sanity(u32),
    Resurrect(u32),
    #[command(name = "openbox")]
    OpenBox(V3),
    #[command(name = "removetrap")]
    RemoveTrap {
        pos: V3,
        a: i32,
        b: i32,
    },
    Virus(V3),
    #[command(name = "crushbarrel")]
    CrushBarrel {
        pos: V3,
        x: i32,
    },
    #[command(name = "crushegg")]
    CrushEgg {
        pos: V3,
        x: i32,
    },
    #[command(name = "crushpot")]
    CrushPot {
        pos: V3,
        x: i32,
    },
    #[command(name = "crushcorpse")]
    CrushCorpse {
        pos: V3,
        x: i32,
    },
    #[command(name = "opentrap")]
    OpenTrap {
        pos: V3,
        kind: i32,
        trap: i32,
    },
    Statue {
        pos: V3,
        idol: u32,
    },
    #[command(name = "abilityup")]
    AbilityUp {
        ch: u32,
        num: i32,
    },
    #[command(name = "abilitydown")]
    AbilityDown {
        ch: u32,
        num: i32,
    },
    Shield {
        ch: u32,
        magic: i32,
        n: i32,
    },
    #[command(name = "brothershield")]
    BrotherShield {
        ch: u32,
        magic: i32,
    },
    #[command(name = "icerock")]
    IceRock {
        pos: V3,
        r: V3,
        v: u32,
        s: u32,
        n: i32,
    },
    Spawn(i16),
}

impl Start {
    /// Runs the starter: the slot it made, if it says.
    fn run(self, fx: &mut Effects, host: &mut Probe) -> Option<usize> {
        use piney_effect::effect::gimmick::Fragment;
        fn crush(fx: &mut Effects, host: &mut Probe, kind: Fragment, pos: V3, x: i32) -> Option<usize> {
            fx.crush(host, kind, pos.0, x);
            Some(1)
        }
        match self {
            Start::Skill { ch, sid, a, b } => fx.skill_start(host, ch, sid, a, b),
            Start::SkillParam { ch, sid, a, b } => {
                let ty = fx.spells.data.skill_type(sid);
                fx.skill_start_param(host, ch, ty, sid == 1, a, b)
            }
            Start::SkillEffect { ch, attr, b } => fx.skill_start_effect(host, ch, attr, b),
            Start::Shock { pos, attr } => fx.shock_wave(host, pos.0, attr),
            Start::Heal { ch, n } => fx.heal(host, ch, n),
            Start::HealSkill { ch, sid } => fx.heal_skill(host, ch, sid),
            Start::Cure(ch) => fx.cure(host, ch),
            Start::Sanity(ch) => fx.sanity(host, ch),
            Start::Resurrect(ch) => fx.resurrect(host, ch),
            Start::OpenBox(pos) => {
                fx.open_box(host, pos.0);
                Some(1)
            }
            Start::RemoveTrap { pos, a, b } => fx.remove_trap(host, pos.0, a, b),
            Start::Virus(pos) => fx.virus_crystal(host, pos.0),
            Start::OpenTrap { pos, kind, trap } => fx.open_trap_box(host, pos.0, kind, trap),
            Start::Statue { pos, idol } => {
                fx.statue_of_god(host, pos.0, idol);
                Some(1)
            }
            Start::AbilityUp { ch, num } => fx.ability_up(host, ch, num),
            Start::AbilityDown { ch, num } => fx.ability_down(host, ch, num),
            Start::Shield { ch, magic, n } => fx.resistant_shield(host, ch, magic, n),
            Start::BrotherShield { ch, magic } => fx.brother_shield(host, ch, magic),
            Start::IceRock { pos, r, v, s, n } => {
                let (ctrl, mut cx) = fx.split(host);
                piney_effect::effect::debris::eff_ice_rock(ctrl, &mut cx, Burst { p: pos.0, r: r.0, v, n }, s)
            }
            Start::Spawn(object) => {
                let (ctrl, cx) = fx.split(host);
                ctrl.new_effect(&cx, object)
            }
            Start::CrushBarrel { pos, x } => crush(fx, host, Fragment::Wood, pos, x),
            Start::CrushEgg { pos, x } => crush(fx, host, Fragment::Eggshell, pos, x),
            Start::CrushPot { pos, x } => crush(fx, host, Fragment::Pot, pos, x),
            Start::CrushCorpse { pos, x } => crush(fx, host, Fragment::Bone, pos, x),
        }
    }
}

fn main() {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path).unwrap();
    let archive = Archive::new(iso.read_path("DATA/DATA.BIN").unwrap()).unwrap();
    let volume = iso.volume().unwrap();
    let t = piney_data::tables::effect::of(volume);
    FF_TBL.set(t.force_fields_va..t.force_fields_va + 0x20 * t.force_fields.len() as u32).unwrap();
    let mut fx = Effects::new(&archive, volume).unwrap();
    let fresh = fx.spells.clone();
    let mut host = Probe::new(0, 4352, (1, 0, 0));
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let line = line.unwrap();
        if line.trim().is_empty() {
            continue;
        }
        match Req::parse(&line).unwrap_or_else(|e| panic!("{e}")) {
            Req::Reset { seed, gseed, area } => {
                fx.ctrl = piney_effect::effect::EffectCtrl::new();
                fx.ctrl.town = area.0 == 0;
                fx.particles = Default::default();
                fx.spells = fresh.clone();
                fx.take_events();
                host = Probe::new(u64::from(seed), gseed, area);
                println!("{{}}");
            }
            Req::Player(pos) => {
                host.player = pos.0;
                println!("{{}}");
            }
            Req::Ground(ground) => {
                host.ground = ground;
                println!("{{}}");
            }
            Req::Camera { eye, pos, view } => {
                host.camera.eye = eye.0;
                host.camera.cam_pos = pos.0;
                host.camera.cam_view = view.0;
                println!("{{}}");
            }
            Req::Char { handle, pos, height, width, dirc: [dx, dy, dz], listed, dead, ty, size } => {
                let (skill, pos_p, affect, effsw) =
                    host.chars.get(&handle).map_or(([0, 0], None, None, 0), |c| (c.skill, c.pos_p, c.affect, c.effsw));
                let dirc = [dx, dy, dz, 0];
                let ch = Char { pos: pos.0, height, width, dirc, listed, dead, ty, size, skill, pos_p, affect, effsw };
                host.chars.insert(handle, ch);
                println!("{{}}");
            }
            Req::Skill { key, sid, st, caster, target } => {
                fx.spell_request(&host, key, sid, st, caster.0, target.0);
                if let Some(c) = caster.0
                    && let Some(ch) = host.chars.get_mut(&c)
                {
                    ch.skill = [sid as i16, 1];
                }
                println!("{{}}");
            }
            Req::Frame => frame(&mut fx, &mut host),
            Req::Posp { handle, pos } => {
                if let Some(c) = host.chars.get_mut(&handle) {
                    c.pos_p = Some(pos);
                }
                println!("{{}}");
            }
            Req::Affect { handle, by } => {
                if let Some(c) = host.chars.get_mut(&handle) {
                    c.affect = by.0;
                }
                println!("{{}}");
            }
            Req::Effsw { handle, sw } => {
                if let Some(c) = host.chars.get_mut(&handle) {
                    c.effsw = sw;
                }
                println!("{{}}");
            }
            Req::Endflag(slot) => {
                fx.ctrl.effects[slot].end_flag = true;
                println!("{{}}");
            }
            Req::Set { slot, field } => {
                let e = &mut fx.ctrl.effects[slot];
                match field {
                    Field::Pos(v) => e.pos = v.0,
                    Field::Offset(v) => e.offset = v.0,
                    Field::Rot(v) => e.rot = v.0,
                    Field::Speed(v) => e.speed = v.0,
                    Field::Scale(v) => e.scale = v.0,
                    Field::PosT(v) => e.pos_t = v.0,
                    Field::Temp(v) => e.temp = v.0,
                    Field::Life(v) => e.life_time = v,
                    Field::Transparency(v) => e.transparency = v,
                    Field::Param(v) => e.param = v,
                    Field::Flags(v) => e.flags = v,
                    Field::Target(v) => e.target = v.0,
                }
                println!("{{}}");
            }
            Req::Start(start) => {
                let ret = start.run(&mut fx, &mut host);
                let first = fx.assets.volume.first();
                let events: Vec<String> = fx.take_events().iter().filter_map(|e| event(e, first)).collect();
                let gens = started(&mut fx, &mut host);
                println!(
                    "{{\"ret\": {}, \"events\": [{}], \"gens\": [{}], \"rand\": {}, \"genrand\": {}}}",
                    ret.map_or(-1, |r| r as i64),
                    events.join(", "),
                    gens.join(", "),
                    host.rand.0,
                    host.draws
                );
            }
        }
    }
}

/// The generators started since the last answer.
fn started(fx: &mut Effects, host: &mut Probe) -> Vec<String> {
    let new = std::mem::take(&mut fx.particles.started);
    host.started.extend(new.iter().map(|g| g.sn));
    new.iter().map(generator).collect()
}

/// One frame: the effects' pass, then `ccSkill::Main` on every live spell,
/// answered as every slot, draw, event and run.
fn frame(fx: &mut Effects, host: &mut Probe) {
    fx.step(host);
    let keys: Vec<u32> = fx.spells.runs.iter().filter(|s| s.live).map(|s| s.key).collect();
    for k in keys {
        if skill_main(fx, host, k) != 0 {
            fx.spell_remove(k);
        }
    }
    let events = fx.take_events();
    for e in &events {
        if let Event::SkillRelease { ch } = e
            && let Some(c) = host.chars.get_mut(ch)
        {
            c.skill = [0, 0];
        }
    }
    let slots: Vec<String> =
        fx.ctrl.effects.iter().enumerate().filter(|(_, e)| e.status != 0).map(|(i, e)| slot(fx, i, e)).collect();
    let draws: Vec<String> = fx.draws().iter().map(|d| draw(fx, d)).collect();
    let fogs: Vec<String> = fx.draws().iter().filter_map(|d| fog(fx, d)).collect();
    let events: Vec<String> = events.iter().filter_map(|e| event(e, fx.assets.volume.first())).collect();
    let gens = started(fx, host);
    let held: Vec<String> = host
        .started
        .iter()
        .filter_map(|&g| fx.particles.get(g))
        .map(|g| format!("[{}, {}]", u8::from(g.kill_flag != 0), u8::from(g.pause)))
        .collect();
    let mut skills: Vec<&Spell> = fx.spells.runs.iter().collect();
    skills.sort_by_key(|s| s.key);
    let skills: Vec<String> = skills.iter().map(|s| skill(fx, s)).collect();
    let elements: Vec<String> = fx
        .spells
        .elements
        .slots
        .iter()
        .enumerate()
        .filter_map(|(i, e)| e.as_ref().map(|e| format!("[{i}, {}]", element(fx, e)[1..].trim_end_matches(']'))))
        .collect();
    let eff2: Vec<String> =
        fx.spells.effect2.iter().enumerate().filter(|(_, e)| e.status != 0).map(|(i, e)| effect2(fx, i, e)).collect();
    let mut ids: Vec<&CharRef> = host.chars.keys().collect();
    ids.sort();
    let chars: Vec<String> =
        ids.iter().map(|c| format!("\"{}\": [{}, {}]", c, host.chars[c].skill[0], host.chars[c].skill[1])).collect();
    println!(
        concat!(
            "{{\"slots\": [{}], \"draws\": [{}], \"fog\": [{}], \"events\": [{}], \"gens\": [{}], ",
            "\"held\": [{}], \"skills\": [{}], \"chars\": {{{}}}, \"elements\": [{}], \"eff2\": [{}], \"rand\": {}, ",
            "\"genrand\": {}}}"
        ),
        slots.join(", "),
        draws.join(", "),
        fogs.join(", "),
        events.join(", "),
        gens.join(", "),
        held.join(", "),
        skills.join(", "),
        chars.join(", "),
        elements.join(", "),
        eff2.join(", "),
        host.rand.0,
        host.draws
    );
}
