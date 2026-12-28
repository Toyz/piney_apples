//! Answers `tools/test_battle_rs.py`: runs the port's rules on the states it is
//! sent and prints one JSON line per request, in the shapes the harness reads
//! the game's own results in (`battle_probe ISO < requests`). A request is a
//! command and whitespace-separated integers (hex with `0x`), parsed once
//! into a [`Req`]; characters, skills and scenes are [`Record`]s. The
//! commands (`damage`, `skilldmg`, `value`, `recovery`, `cure`, `calcreal`,
//! the levels, the conditions, `erosion`, `exp`, `scene`, `patch`/`restore`)
//! are the harness's; the other modules answer the other harnesses.

use std::collections::HashMap;
use std::io::{BufRead, Write};

// Requests of the other rule sets, each in its own module: its `Req` the
// requests it knows, `handle` (or the boss's `BossProbe`) their answers.
mod boss;
mod corbenik;
mod corbenik_b;
mod corbenik_c;
mod enemy_ai;
mod enemy_motion;
mod evparty;
mod fellow;
mod fidchell;
mod frame;
mod gorre;
mod innis;
mod items;
mod kite;
mod kyvia;
mod macha;
mod magus;
mod navi;
mod party_ai;
mod probe;
mod spawn;
mod tarvos;

use piney_battle::chara::{self, AffectFunc, Body, Char, Env, Foe};
use piney_battle::enemy::ai::Genrand;
use piney_battle::event::{Event, Who};
use piney_battle::param::*;
use piney_battle::rand;
use piney_battle::rand::Rand;
use piney_battle::rules::BattleCx;
use piney_battle::rules::affect;
use piney_battle::rules::damage::{self, Attack, Roll};
use piney_battle::rules::drain;
use piney_battle::rules::exp;
use piney_battle::rules::flow::{self, SkillRun};
use piney_battle::rules::restock;
use piney_battle::rules::skill;
use piney_battle::scene::Scene;
use piney_battle::tables::Tables;
use piney_data::iso::Iso;
use piney_data::save::SaveData;
use piney_probe::{Arg, Command, Counted, Error, Radix, Words};

use crate::probe::BossReq;

/// A request's words as the harness writes them: decimal, or hex after
/// `0x`. Every reader below takes its record from these.
pub(crate) struct Toks<'w, 'a>(pub(crate) &'w mut Words<'a>);

impl Toks<'_, '_> {
    pub(crate) fn arg<T: Arg>(&mut self) -> Result<T, Error> {
        self.0.arg(Radix::Dec)
    }
    pub(crate) fn word(&mut self) -> Result<&str, Error> {
        self.0.word("word")
    }
}

/// A record its own reader takes from the request; [`Rec`] makes it one
/// of a request's arguments.
pub(crate) trait Record: Sized {
    fn read(t: &mut Toks) -> Result<Self, Error>;
}

pub(crate) struct Rec<T>(pub(crate) T);

impl<T: Record> Arg for Rec<T> {
    fn take(w: &mut Words<'_>, _: Radix) -> Result<Rec<T>, Error> {
        T::read(&mut Toks(w)).map(Rec)
    }
}

/// A flag word, then `T` when it is nonzero.
pub(crate) struct When<T>(pub(crate) Option<T>);

impl<T: Arg> Arg for When<T> {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<When<T>, Error> {
        Ok(When(if w.arg::<bool>(radix)? { Some(w.arg(radix)?) } else { None }))
    }
}

/// `ccGenrand`'s state: its seed, then `mti`.
pub(crate) struct Gen(pub(crate) Genrand);

impl Arg for Gen {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Gen, Error> {
        let mut g = Genrand::seeded(w.arg(radix)?);
        g.mti = w.arg(radix)?;
        Ok(Gen(g))
    }
}

/// An operation by an acting character: `OP ME ARGS..`.
pub(crate) struct Acting<O> {
    pub(crate) me: usize,
    pub(crate) op: O,
}

impl<O: Command> Arg for Acting<O> {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Acting<O>, Error> {
        let name = w.word("operation")?;
        let me = w.arg(radix)?;
        let op = O::parse_named(name, w).unwrap_or_else(|| Err(Error::Unknown(name.into())))?;
        Ok(Acting { me, op })
    }
}

/// Four words.
pub(crate) fn v4(t: &mut Toks) -> Result<[u32; 4], Error> {
    t.arg()
}

pub(crate) fn read_char(t: &mut Toks) -> Result<Char, Error> {
    Char::read(t)
}

pub(crate) fn read_env(t: &mut Toks) -> Result<Env, Error> {
    Env::read(t)
}

/// A character's index, -1 (any negative) for none.
#[derive(Clone, Copy)]
pub(crate) struct Ix(pub(crate) Option<usize>);

impl Arg for Ix {
    fn take(w: &mut Words<'_>, radix: Radix) -> Result<Ix, Error> {
        let v: i64 = w.arg(radix)?;
        Ok(Ix(usize::try_from(v).ok()))
    }
}

/// A character: `P type id level exp pMaxHP pMaxSP elm real tune temp time
/// equip[6] job`, `E|B type id level exp rowMaxHP rowMaxSP rowElm beff[5]
/// maxPP pDefPP mDefPP exdef item[3] real temp time PP PPcount PPrestore`
/// or `O type real`, then `HP SP maxHP maxSP cond[16] speedValue
/// conditionNum noDeath entRoot partyFlag ai anmFlag skillID skillStatus
/// posP[4] width affectFunc affectType affectMask actNum flags fellowFlags
/// enemyFlags sysMsgID armsEffectSW attack cnt cloak targetChar pos[4]`.
impl Record for Char {
    fn read(t: &mut Toks) -> Result<Char, Error> {
        let kind = t.word()?.to_string();
        let mut base = Base { ty: t.arg()?, ..Base::default() };
        let body = match kind.as_str() {
            "P" => {
                base.id = t.arg()?;
                base.level = t.arg()?;
                base.exp = t.arg()?;
                let mut p = SpcParam { base, max_hp: t.arg()?, max_sp: t.arg()?, ..SpcParam::default() };
                p.elm = t.arg()?;
                p.real = t.arg()?;
                p.tune = t.arg()?;
                p.temp = t.arg()?;
                p.time = t.arg()?;
                p.equipment = t.arg()?;
                p.job = t.arg()?;
                Body::Spc(Box::new(p))
            }
            "E" | "B" => {
                base.id = t.arg()?;
                base.level = t.arg()?;
                base.exp = t.arg()?;
                let mut row = FoeRow { base, max_hp: t.arg()?, max_sp: t.arg()?, elm: t.arg()?, ..FoeRow::default() };
                row.beff = t.arg()?;
                row.max_pp = t.arg()?;
                row.p_def_pp = t.arg()?;
                row.m_def_pp = t.arg()?;
                row.exdefense = t.arg()?;
                row.item = t.arg()?;
                let mut f = Foe::new(row);
                let param = piney_battle::chara::Param {
                    real: t.arg()?,
                    temp: t.arg()?,
                    time: t.arg()?,
                    pp: t.arg()?,
                    pp_count: t.arg()?,
                    pp_restore: t.arg()?,
                };
                f.param = piney_battle::chara::ParamAt::Own(param);
                Body::Foe(Box::new(f))
            }
            _ => Body::Other { base, real: t.arg()? },
        };
        let mut c = match body {
            Body::Spc(p) => Char::pc(*p),
            Body::Foe(f) => {
                let mut c = Char::foe(f.row.clone());
                c.body = Body::Foe(f);
                c
            }
            Body::Other { base, real } => Char::other(base, real),
        };
        c.hp = t.arg()?;
        c.sp = t.arg()?;
        c.max_hp = t.arg()?;
        c.max_sp = t.arg()?;
        c.cond.v = t.arg()?;
        c.cond.speed_value = t.arg()?;
        c.condition_num = t.arg()?;
        c.no_death = t.arg()?;
        c.ent_root = t.arg()?;
        c.party_flag = t.arg()?;
        c.has_ai = t.arg()?;
        c.anm_flag = t.arg()?;
        c.skill_id = t.arg()?;
        c.skill_status = t.arg()?;
        c.pos_p = t.arg()?;
        c.base_mut().width = t.arg()?;
        c.affect.func = match t.arg::<i64>()? {
            1 => AffectFunc::Enemy,
            2 => AffectFunc::Fellow,
            3 => AffectFunc::Player,
            _ => AffectFunc::None,
        };
        c.affect.ty = t.arg()?;
        c.affect.mask = t.arg()?;
        let s = &mut c.spc_char;
        s.act_num = t.arg()?;
        s.flags = t.arg()?;
        s.fellow_flags = t.arg()?;
        s.enemy_flags = t.arg()?;
        s.sys_msg_id = t.arg()?;
        s.arms_effect_sw = t.arg()?;
        s.attack = t.arg()?;
        s.cnt = t.arg()?;
        s.cloak = t.arg()?;
        c.target_char = t.arg::<Ix>()?.0;
        c.pos = t.arg()?;
        Ok(c)
    }
}

/// A skill: `atk hit attr[6] condition cost type dmgRate triggerRange
/// targetRange targetType`.
impl Record for SkillParam {
    fn read(t: &mut Toks) -> Result<SkillParam, Error> {
        Ok(SkillParam {
            atk: t.arg()?,
            hit: t.arg()?,
            attr: t.arg()?,
            condition: t.arg()?,
            cost: t.arg()?,
            ty: t.arg()?,
            dmg_rate: t.arg()?,
            trigger_range: t.arg()?,
            target_range: t.arg()?,
            target_type: t.arg()?,
            ..SkillParam::default()
        })
    }
}

/// `plcol menuForbid inBattle count menuType spRegeneSpeed area`.
impl Record for Env {
    fn read(t: &mut Toks) -> Result<Env, Error> {
        Ok(Env {
            plcol: t.arg()?,
            menu_forbid: t.arg()?,
            in_battle: t.arg()?,
            count: t.arg()?,
            menu_type: t.arg()?,
            sp_regene_speed: t.arg()?,
            area: t.arg()?,
            ..Env::default()
        })
    }
}

/// A scene: `N CHAR... PCLIST ENELIST`, each list `K i...`.
impl Record for Scene {
    fn read(t: &mut Toks) -> Result<Scene, Error> {
        let chars: Counted<Rec<Char>> = t.arg()?;
        Ok(Scene {
            chars: chars.0.into_iter().map(|c| c.0).collect(),
            pc_list: t.arg::<Counted<usize>>()?.0,
            ene_list: t.arg::<Counted<usize>>()?.0,
            ..Scene::default()
        })
    }
}

pub(crate) fn list<T: std::fmt::Display>(v: impl IntoIterator<Item = T>) -> String {
    let v: Vec<String> = v.into_iter().map(|x| x.to_string()).collect();
    format!("[{}]", v.join(","))
}

/// A character's state as the harness reads the game's.
pub(crate) fn state(c: &Char) -> String {
    let mut s = format!(
        "{{\"cond\":{},\"speedValue\":{},\"conditionNum\":{},\"HP/SP\":{}",
        list(c.cond.v),
        c.cond.speed_value,
        c.condition_num,
        list([c.hp, c.sp, c.max_hp, c.max_sp])
    );
    match &c.body {
        Body::Spc(p) => {
            s += &format!(
                ",\"level_exp\":{},\"pmax\":{},\"elm\":{},\"real\":{},\"tune\":{},\"temp\":{},\"time\":{}",
                list([p.base.level, p.base.exp]),
                list([p.max_hp, p.max_sp]),
                list(p.elm),
                list(p.real),
                list(p.tune),
                list(p.temp),
                list(p.time)
            );
        }
        Body::Foe(_) => {
            // A probe's characters hold their own blocks.
            let f = c.param().expect("a probe's own character");
            s += &format!(
                ",\"real\":{},\"temp\":{},\"time\":{},\"PP\":{}",
                list(f.real),
                list(f.temp),
                list(f.time),
                list([f.pp, f.pp_count, f.pp_restore])
            );
        }
        Body::Other { real, .. } => {
            // The harness reads an object's personality as a foe's.
            s += &format!(
                ",\"real\":{},\"temp\":{},\"time\":{},\"PP\":[0,0,0]",
                list(*real),
                list([0; 16]),
                list([0; 16])
            );
        }
    }
    s + "}"
}

/// Names for the events' characters, as the harness's hooks record them.
pub(crate) struct Names<'a> {
    pub(crate) me: &'a str,
    pub(crate) target: &'a str,
    pub(crate) chars: Vec<String>,
    /// Whether the acting character has an AI (its `ai` pointer).
    pub(crate) ai: bool,
}

impl Names<'_> {
    pub(crate) fn who(&self, w: Who) -> String {
        match w {
            Who::Me => format!("\"{}\"", self.me),
            Who::Target => format!("\"{}\"", self.target),
            Who::Char(i) => format!("\"{}\"", self.chars.get(i).cloned().unwrap_or_else(|| i.to_string())),
            Who::Nobody => "0".to_string(),
        }
    }
    pub(crate) fn ai(&self) -> String {
        if self.ai { "\"ai\"".into() } else { "0".into() }
    }
}

pub(crate) fn calls(ev: &[Event], n: &Names) -> String {
    let v: Vec<String> = ev
        .iter()
        .map(|e| match *e {
            Event::Affect { on, by, kind, p } => {
                format!("[\"EntryAffect\",{},{},{},{},{},{}]", n.who(on), n.who(by), kind, p[0], p[1], p[2])
            }
            Event::AttributeGuard { on, by } => format!("[\"ccParticleAttributeGuard\",{},{}]", n.who(on), n.who(by)),
            Event::Critical(w) => format!("[\"ccParticleCritical\",{}]", n.who(w)),
            Event::Dying(w) => format!("[\"ccParticleDying\",{}]", n.who(w)),
            Event::NoDamage(w) => format!("[\"ccParticleNoDamage\",{}]", n.who(w)),
            Event::DrainCtrl { from, to, kind, a, b } => {
                format!("[\"effDrainCtrl\",{},{},{},{},{}]", n.who(from), n.who(to), kind, a, b)
            }
            Event::Protect { on, broken, kind } => format!("[\"effProtect\",{},{},{}]", n.who(on), broken, kind),
            Event::SetProtect { state, on } => format!("[\"SetProtect\",{},{}]", state, n.who(on)),
            Event::RecoveryReq { on, amount } => format!("[\"ccEntryRecoveryReq\",{},{}]", n.who(on), amount),
            Event::DispCondition(w) => format!("[\"DispConditionEffect\",{}]", n.who(w)),
            Event::AttributeCriticalParticle(w) => format!("[\"ccParticleAttributeCritical\",{}]", n.who(w)),
            Event::ChatAttributeCritical(_) => format!("[\"ChatMessageAttributeCritical\",{}]", n.ai()),
            Event::ChatAttack { on, dmg, sid, .. } => {
                let sid = if first() { 0 } else { sid };
                format!("[\"ChatMessageAttack\",{},{},{},{}]", n.ai(), n.who(on), dmg, sid)
            }
            Event::HealSkill { on, sid } => format!("[\"effHealSkill\",{},{}]", n.who(on), sid),
            Event::Cure(w) => format!("[\"effCure\",{}]", n.who(w)),
            Event::Sanity(w) => format!("[\"effSanity\",{}]", n.who(w)),
            Event::Resurrect(w) => format!("[\"effResurrect\",{}]", n.who(w)),
            Event::FlyFont { on, kind, value } => format!("[\"ccEntryFlyFontNew\",{},{},{}]", kind, value, n.who(on)),
            Event::HitMark { on, by } => format!("[\"ccHitMarkDisp\",{},{}]", n.who(on), n.who(by)),
            Event::DamageActuate { value, .. } => format!("[\"DamageActuate\",{value}]"),
            Event::PanelBure { slot, n: k } => format!("[\"SetPanelBure\",{slot},{k}]"),
            Event::CancelAttack(w) => format!("[\"ccSkillRequest\",{},0,0]", n.who(w)),
            Event::HitEnable(w) => format!("[\"HitEnable\",{}]", n.who(w)),
            Event::HitDisable(w) => format!("[\"HitDisable\",{}]", n.who(w)),
            Event::ClearConditionEffect(w) => format!("[\"ClearConditionEffect\",{}]", n.who(w)),
            Event::ChatDamage { value, .. } => format!("[\"ChatMessageDamage\",{},{}]", n.ai(), value),
            Event::ChatResurrectPlz(_) => format!("[\"ChatMessageResurrectPlz\",{}]", n.ai()),
            Event::NoteHit { value, ai, .. } => {
                format!("[\"NoteHit\",{},{}]", if ai { n.ai() } else { "0".into() }, value)
            }
            Event::AffectMessages { kind, by, n: k, .. } => {
                // Japan's Vol. 1 passes no number on.
                format!("[\"AffectMessages\",{},{},{},{}]", n.ai(), kind, n.who(by), if first() { 0 } else { k })
            }
            Event::Greeting { by, n: k, .. } => format!("[\"Greeting\",{},{},{}]", n.ai(), n.who(by), k),
            Event::SysMsgDown { on, id } => format!("[\"ccAISysMsgSendP\",65548,-1,{},65535,{}]", id as u16, n.who(on)),
            Event::SysMsgUp { id, .. } => format!("[\"ccAISysMsgDeleteDelay\",65549,{},{}]", id as u16, id as u16),
            Event::AfterDrain(w) => format!("[\"effAfterDrain\",{},0]", n.who(w)),
            Event::EnemyRetarget(w) => format!("[\"selectTarget\",{}]", n.who(w)),
            Event::ResistantShield { on, magic } => format!("[\"effResistantShield\",{},{},-1]", n.who(on), magic),
            Event::TalkOff(_) => "[\"TalkOff\"]".to_string(),
        })
        .collect();
    format!("[{}]", v.join(","))
}

pub(crate) fn pair_scene(a: Char, b: Char) -> Scene {
    let mut s = Scene::default();
    s.add(a, 0);
    s.add(b, 0);
    s
}

/// The disc's volume, for the rules that differ by it.
static VOLUME: std::sync::OnceLock<piney_data::volume::Volume> = std::sync::OnceLock::new();

pub(crate) fn probe_volume() -> piney_data::volume::Volume {
    VOLUME.get().copied().unwrap_or_default()
}

/// Japan's Vol. 1, whose party AI is the first of the four.
pub(crate) fn first() -> bool {
    probe_volume().revision() == piney_data::volume::Revision::InfJp
}

/// `ccSpcChar::walkRunCnt`; 0 on Japan's Vol. 1, which does without it.
pub(crate) fn walk_run_cnt(s: &piney_battle::party::ai::Spc) -> i32 {
    if first() { 0 } else { s.walk_run_cnt }
}

/// The requests `tools/test_battle_rs.py` sends, then every other module's.
/// One is parsed per line and consumed at once, so its size never matters.
#[derive(Command)]
#[allow(clippy::large_enum_variant)]
enum Req {
    Damage {
        att: Rec<Char>,
        tgt: Rec<Char>,
        sk: Rec<SkillParam>,
        mag: u32,
        h: i32,
        env: Rec<Env>,
        seed: u64,
        listed: bool,
    },
    Skilldmg {
        att: Rec<Char>,
        tgt: Rec<Char>,
        sk: Rec<SkillParam>,
        sid: i32,
        ac: i16,
        env: Rec<Env>,
        seed: u64,
    },
    /// The skill's type for the call (-1 to keep the table's).
    Value {
        cp: Rec<Char>,
        tp: Rec<Char>,
        sid: i32,
        ty: i32,
    },
    Recovery {
        cr: Rec<Char>,
        tg: Rec<Char>,
        sid: i32,
        param: i32,
    },
    Cure {
        cr: Rec<Char>,
        tg: Rec<Char>,
        sid: i32,
        count: i16,
        stype: i32,
        ann: bool,
        anm_flag: i16,
    },
    Calcreal {
        ch: Rec<Char>,
        flag: i32,
        env: Rec<Env>,
    },
    /// The effect before (-2 for none), whether it is shown and the eye's.
    Dispcond {
        ch: Rec<Char>,
        ep: i32,
        shown: bool,
        eye: bool,
    },
    Levelup(Rec<Char>),
    Leveldown(Rec<Char>),
    Setlevel {
        ch: Rec<Char>,
        lvs: i32,
    },
    Modcond {
        _creator: Rec<Char>,
        tg: Rec<Char>,
        sid: i32,
    },
    Condsucc {
        tg: Rec<Char>,
        sid: i32,
        seed: u64,
    },
    Targetcond {
        ch: Rec<Char>,
        sid: i32,
    },
    Erosion {
        e: i16,
        n: i32,
        f: u32,
    },
    /// A skill row overwritten until `restore`.
    Patch {
        sid: usize,
        sk: Rec<SkillParam>,
    },
    Restore(usize),
    /// `ccExpDistributor` over up to three party characters and the saved
    /// records of others, each `ID CHAR`.
    Exp {
        level: i16,
        erosion: i16,
        count: u32,
        flags: u32,
        exp_flags: u32,
        party: Counted<(i32, Rec<Char>)>,
        saved: Counted<(i32, Rec<Char>)>,
    },
    Levelabsent {
        area: i32,
        flags: u32,
        exp_flags: u32,
        ids: [i32; 3],
        saved: Counted<(i32, Rec<Char>)>,
    },
    Evolution {
        count: i16,
        evo: i16,
        parody: u8,
        volume: i32,
    },
    Areaitem {
        item: i32,
        kind: i32,
        server: i32,
        field_attr: i32,
        floor: i32,
        base: i32,
        seed: u64,
    },
    /// Reaching a town on a save of these words: the party's kit, else the
    /// trade lists.
    Restock {
        kit: bool,
        server: i32,
        save: Counted<(usize, u32)>,
        seed: u64,
    },
    /// A scene's characters, then a rule run on it: see [`SceneOp`].
    Scene {
        scene: Rec<Scene>,
        op: SceneOp,
    },
    #[command(flatten)]
    EnemyAi(enemy_ai::Req),
    #[command(flatten)]
    PartyAi(party_ai::Req),
    #[command(flatten)]
    Items(items::Req),
    #[command(flatten)]
    Frame(frame::Req),
    #[command(flatten)]
    Kite(kite::Req),
    #[command(flatten)]
    Spawn(spawn::Req),
    #[command(flatten)]
    Navi(navi::Req),
    #[command(flatten)]
    Fellow(fellow::Req),
    #[command(flatten)]
    EnemyMotion(enemy_motion::Req),
    #[command(flatten)]
    Evparty(evparty::Req),
    #[command(flatten)]
    Boss(BossReq<boss::Cases>),
    #[command(flatten)]
    Innis(BossReq<innis::Cases>),
    #[command(flatten)]
    Kyvia(BossReq<kyvia::Cases>),
    #[command(flatten)]
    Magus(BossReq<magus::Cases>),
    #[command(flatten)]
    Fidchell(BossReq<fidchell::Cases>),
    #[command(flatten)]
    Macha(BossReq<macha::Cases>),
    #[command(flatten)]
    Gorre(BossReq<gorre::Cases>),
    #[command(flatten)]
    Tarvos(BossReq<tarvos::Cases>),
    #[command(flatten)]
    Corbenik(BossReq<corbenik::Cases>),
}

/// A rule run on a scene by its acting character, with the arguments
/// `tools/test_battle_rs.py` sends. Characters are named `c0`, `c1`, ... in
/// the events.
type SceneOp = Acting<Op>;

#[derive(Command)]
enum Op {
    Skilldmg {
        target: usize,
        sk: Rec<SkillParam>,
        sid: i32,
        ac: i16,
        env: Rec<Env>,
        seed: u64,
    },
    Skilldmgat {
        pos: [u32; 4],
        ttype: i32,
        sk: Rec<SkillParam>,
        sid: i32,
        env: Rec<Env>,
        seed: u64,
    },
    Skilldmg2 {
        target: usize,
        pos: [u32; 4],
        ttype: i32,
        sk: Rec<SkillParam>,
        sid: i32,
        ac: i16,
        env: Rec<Env>,
        seed: u64,
    },
    Recovery {
        target: usize,
        sid: i32,
        param: i32,
    },
    Recoveryat {
        pos: [u32; 4],
        sid: i32,
        param: i32,
    },
    Hold {
        target: usize,
        sk: Rec<SkillParam>,
    },
    Holdat {
        pos: [u32; 4],
        ttype: i32,
        sk: Rec<SkillParam>,
    },
    Modify {
        target: usize,
        sid: i32,
        stype: i32,
        force: bool,
        seed: u64,
    },
    Modifyat {
        pos: [u32; 4],
        ttype: i32,
        sid: i32,
        stype: i32,
        force: bool,
        seed: u64,
    },
    Request {
        target: usize,
        sid: i32,
        stype: i32,
        running: bool,
        seed: u64,
    },
    Skillmain {
        run: Rec<SkillRun>,
        env: Rec<Env>,
        anim_done: bool,
        annihilated: bool,
        seed: u64,
    },
    Noteaffect {
        run: Rec<SkillRun>,
        env: Rec<Env>,
        kind: u32,
        seed: u64,
    },
    Skillcheck {
        runs: Counted<Rec<SkillRun>>,
        act: i16,
    },
    Drain {
        target: usize,
        sid: i32,
        erosion: i16,
        seed: u64,
    },
    /// The party, the erosion and the 40 item slots (`id category num`).
    Drainfx {
        party: [Ix; 3],
        erosion: i16,
        items: [(i16, u8, u8); 40],
        seed: u64,
    },
    Condadj {
        act_num_old: i16,
    },
    Playernote {
        last: i32,
        target: Ix,
        env: Rec<Env>,
        seed: u64,
    },
    Fellownote {
        arms: u32,
        dist_tg: u32,
        target: Ix,
        env: Rec<Env>,
        seed: u64,
    },
    Affect {
        by: Ix,
        kind: i16,
        p: [i16; 3],
        running: i32,
        menu: bool,
        ids: [i32; 3],
        seed: u64,
    },
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let iso_path = std::env::args().nth(1).unwrap_or_else(|| "work/infection/infection.iso".into());
    let mut iso = Iso::open(&iso_path)?;
    let _ = VOLUME.set(iso.volume()?);
    let mut tables = Tables::read(&mut iso)?;
    let mut saved: HashMap<usize, SkillParam> = HashMap::new();
    let mut probe = probe::Probe::new(iso_path);
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = std::io::BufWriter::new(stdout.lock());
    for line in stdin.lock().lines() {
        let line = line?;
        let reply = match Req::parse(&line) {
            Ok(req) => answer(req, &mut tables, &mut saved, &mut probe),
            Err(piney_probe::Error::Empty) => continue,
            Err(e) => format!("{{\"error\":\"{e}\"}}"),
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}

fn answer(req: Req, tables: &mut Tables, saved: &mut HashMap<usize, SkillParam>, probe: &mut probe::Probe) -> String {
    match req {
        Req::Damage { att: Rec(att), tgt: Rec(mut tgt), sk: Rec(sk), mag, h, env: Rec(env), seed, listed } => {
            let mut rng = Rand(seed);
            let mut ev = Vec::new();
            let sw = damage::Swing::new(&sk, mag, Roll::from_h(probe_volume(), h), listed);
            let r = damage::calc_battle_damage(tables, &att, &mut tgt, sw, &mut rng, &env, &mut ev);
            let n = Names { me: "att", target: "t", chars: vec![], ai: att.has_ai };
            format!("{{\"ret\":{},\"rand\":{},\"calls\":{},\"tgt\":{}}}", r.dmg, rng.0, calls(&ev, &n), state(&tgt))
        }
        Req::Skilldmg { att: Rec(att), tgt: Rec(tgt), sk: Rec(sk), sid, mut ac, env: Rec(env), seed } => {
            let mut rng = Rand(seed);
            let ai = att.has_ai;
            let mut s = pair_scene(att, tgt);
            let mut ev = Vec::new();
            let mut cx = BattleCx { t: tables, scene: &mut s, rng: &mut rng, env: &env, ev: &mut ev };
            let n = damage::skill_damage(&mut cx, Attack { me: 0, sk: &sk, sid }, 1, &mut ac);
            let names = Names { me: "att", target: "t", chars: vec!["att".into(), "t".into()], ai };
            format!(
                "{{\"ret\":{},\"ac\":{},\"rand\":{},\"calls\":{},\"tgt\":{}}}",
                n,
                ac,
                rng.0,
                calls(&ev, &names),
                state(&s.chars[1])
            )
        }
        Req::Value { cp: Rec(cp), tp: Rec(tp), sid, ty } => {
            let keep = tables.skills[sid as usize].ty;
            if ty != -1 {
                tables.skills[sid as usize].ty = ty;
            }
            let v = damage::skill_damage_value(tables, &cp, &tp, sid, true, true, &Env::default());
            tables.skills[sid as usize].ty = keep;
            format!("[{},{},{}]", v.dmg, u8::from(v.critical), u8::from(v.guard))
        }
        Req::Recovery { cr: Rec(cr), tg: Rec(tg), sid, param } => {
            // As the harness lays it out: only the creator is listed.
            let mut s = pair_scene(cr, tg);
            s.pc_list = vec![0];
            let mut ev = Vec::new();
            let n = skill::recovery(tables, &s, 0, 1, sid, param, &mut ev);
            let names = Names { me: "creator", target: "t", chars: vec!["creator".into(), "t".into()], ai: false };
            format!("{{\"ret\":{},\"calls\":{}}}", n, calls(&ev, &names))
        }
        Req::Cure { cr: Rec(mut cr), tg: Rec(mut tg), sid, count, stype, ann, anm_flag } => {
            cr.anm_flag = anm_flag;
            cr.skill_id = 55;
            cr.skill_status = 3;
            let mut ev = Vec::new();
            let r = skill::recovery_system(
                tables,
                Some(&mut cr),
                &mut tg,
                &skill::Cure { sid, count, stype, annihilated: ann, listed: true },
                &mut ev,
            );
            let names = Names { me: "creator", target: "t", chars: vec![], ai: false };
            let st = state(&tg);
            format!(
                "{},\"calls\":{},\"end\":{},\"caster\":{}}}",
                &st[..st.len() - 1],
                calls(&ev, &names),
                u8::from(r.end),
                list([cr.hp, cr.sp, cr.skill_id, cr.skill_status])
            )
        }
        Req::Calcreal { ch: Rec(mut ch), flag, env: Rec(env) } => {
            let mut ev = Vec::new();
            chara::calc_real(tables, &mut ch, flag, &env, &mut ev);
            let names = Names { me: "self", target: "t", chars: vec![], ai: false };
            let st = state(&ch);
            format!("{},\"calls\":{}}}", &st[..st.len() - 1], calls(&ev, &names))
        }
        Req::Dispcond { ch: Rec(mut ch), ep, shown, eye } => {
            let ep = (ep != -2).then_some(ep);
            let act = chara::disp_condition_effect(&mut ch, ep, shown, eye, crate::probe_volume());
            let num = ch.condition_num;
            let mut calls = Vec::new();
            let left = match act {
                chara::CondFx::Keep => {
                    if ep.is_some() {
                        "\"old\"".to_string()
                    } else {
                        "0".to_string()
                    }
                }
                chara::CondFx::Kill => {
                    calls.push("[\"kill\",\"old\"]".to_string());
                    "0".to_string()
                }
                chara::CondFx::Delete => {
                    calls.push("[\"delete\",\"old\"]".to_string());
                    "0".to_string()
                }
                chara::CondFx::Set => {
                    calls.push(format!("[\"set\",{num}]"));
                    "\"new\"".to_string()
                }
                chara::CondFx::Replace => {
                    calls.push("[\"kill\",\"old\"]".to_string());
                    calls.push(format!("[\"set\",{num}]"));
                    "\"new\"".to_string()
                }
            };
            format!("{{\"num\":{num},\"ep\":{left},\"calls\":[{}]}}", calls.join(","))
        }
        Req::Levelup(Rec(mut ch)) => {
            let ret = chara::check_level_up(tables, &mut ch);
            let st = state(&ch);
            format!("{},\"ret\":{}}}", &st[..st.len() - 1], ret)
        }
        Req::Leveldown(Rec(mut ch)) => {
            chara::level_down(tables, &mut ch);
            let st = state(&ch);
            format!("{},\"ret\":0}}", &st[..st.len() - 1])
        }
        Req::Setlevel { ch: Rec(ch), lvs } => {
            let mut p = *ch.spc().unwrap();
            chara::set_level_param(tables, &mut p, lvs);
            format!("{{\"level\":{},\"pmax\":{},\"elm\":{}}}", p.base.level, list([p.max_hp, p.max_sp]), list(p.elm))
        }
        Req::Modcond { tg: Rec(mut tg), sid, .. } => {
            let mut ev = Vec::new();
            skill::modify_condition(tables, &mut tg, sid, &mut ev);
            let names = Names { me: "creator", target: "t", chars: vec![], ai: false };
            let st = state(&tg);
            format!("{},\"calls\":{}}}", &st[..st.len() - 1], calls(&ev, &names))
        }
        Req::Condsucc { tg: Rec(tg), sid, seed } => {
            let mut rng = Rand(seed);
            let ok = skill::condition_success(&tg, sid, true, &mut rng);
            format!("{{\"ret\":{},\"rand\":{}}}", u8::from(ok), rng.0)
        }
        Req::Targetcond { ch: Rec(ch), sid } => skill::target_condition_by_skill(&ch, sid).to_string(),
        Req::Erosion { e, n, f } => exp::add_lv_erosion(tables, e, n, f).to_string(),
        Req::Patch { sid, sk: Rec(sk) } => {
            let row = &mut tables.skills[sid];
            saved.entry(sid).or_insert_with(|| row.clone());
            row.atk = sk.atk;
            row.hit = sk.hit;
            row.attr = sk.attr;
            row.condition = sk.condition;
            row.cost = sk.cost;
            row.ty = sk.ty;
            row.dmg_rate = sk.dmg_rate;
            row.trigger_range = sk.trigger_range;
            row.target_range = sk.target_range;
            row.target_type = sk.target_type;
            "0".into()
        }
        Req::Restore(sid) => {
            if let Some(row) = saved.remove(&sid) {
                tables.skills[sid] = row;
            }
            "0".into()
        }
        Req::Exp { level, erosion, count, flags, exp_flags, party, saved } => {
            exp_request(tables, level, erosion, count, (flags, exp_flags), party.0, saved.0)
        }
        Req::Levelabsent { area, flags, exp_flags, ids, saved } => {
            let party = exp::Party { ids, ..exp::Party::default() };
            let mut save = SaveData::new();
            save.set_i32(exp::SAVE_PARTY_MEMBER_FLAG, flags as i32);
            save.set_i32(exp::SAVE_PARTY_MEMBER_EXP, exp_flags as i32);
            let ids: Vec<i32> = saved
                .0
                .into_iter()
                .map(|(id, Rec(c))| {
                    c.spc().unwrap().store(&mut save, id as usize);
                    id
                })
                .collect();
            exp::level_up_absent(tables, &mut save, &party, area);
            let v: Vec<String> = ids
                .iter()
                .map(|&id| {
                    let p = SpcParam::from_save(&save, id as usize);
                    format!(
                        "\"{id}\":{}",
                        list([p.base.level, p.base.exp, p.max_hp, p.max_sp].into_iter().chain(p.elm))
                    )
                })
                .collect();
            format!("{{{}}}", v.join(","))
        }
        Req::Evolution { count, evo, parody, volume } => {
            let mut save = SaveData::new();
            save.set_i16(drain::SAVE_DRAIN_COUNT, count);
            save.set_i16(drain::SAVE_DRAIN_EVOLUTION, evo);
            save.set_u8(drain::SAVE_PARODY, parody);
            let (stage, item) = drain::evolution(&mut save, volume);
            format!(
                "{{\"count\":{},\"evo\":{},\"stage\":{},\"item\":{}}}",
                save.i16(drain::SAVE_DRAIN_COUNT),
                save.i16(drain::SAVE_DRAIN_EVOLUTION),
                stage.unwrap_or(0),
                item.unwrap_or(-1)
            )
        }
        Req::Areaitem { item, kind, server, field_attr, floor, base, seed } => {
            let area = exp::AreaInfo { server, field_attr, floor, base };
            let mut rng = Rand(seed);
            let v = exp::area_item(tables, item, kind, &area, &mut rng);
            format!("{{\"ret\":{},\"rand\":{}}}", v, rng.0)
        }
        Req::Restock { kit, server, save: Counted(words), seed } => {
            let mut save = SaveData::new();
            for (at, w) in words {
                save.record_mut()[at..at + 4].copy_from_slice(&w.to_le_bytes());
            }
            let before = save.clone();
            let mut rng = Rand(seed);
            if kit {
                restock::set_spc_item_town(&mut save, tables.volume, |_, _, _| 99);
            } else {
                restock::set_trade_item_town(&mut save, tables.volume, server, &mut || rng.rand());
            }
            let bytes = before.record().iter().zip(save.record()).enumerate();
            let changed: Vec<String> =
                bytes.filter(|(_, (a, b))| a != b).map(|(at, (_, b))| format!("[{at},{b}]")).collect();
            format!("{{\"changed\":[{}],\"rand\":{}}}", changed.join(","), rng.0)
        }
        Req::Scene { scene: Rec(s), op } => scene_request(tables, s, op),
        Req::EnemyAi(r) => enemy_ai::handle(r, tables),
        Req::PartyAi(r) => party_ai::handle(r, tables),
        Req::Items(r) => items::handle(r, tables),
        Req::Frame(r) => frame::handle(r, tables),
        Req::Kite(r) => kite::handle(r, tables),
        Req::Spawn(r) => spawn::handle(r, tables),
        Req::Navi(r) => navi::handle(r, tables),
        Req::Fellow(r) => fellow::handle(r, tables),
        Req::EnemyMotion(r) => enemy_motion::handle(r, tables),
        Req::Evparty(r) => evparty::handle(r, tables),
        Req::Boss(r) => probe::answer(probe, r, tables),
        Req::Innis(r) => probe::answer(probe, r, tables),
        Req::Kyvia(r) => probe::answer(probe, r, tables),
        Req::Magus(r) => probe::answer(probe, r, tables),
        Req::Fidchell(r) => probe::answer(probe, r, tables),
        Req::Macha(r) => probe::answer(probe, r, tables),
        Req::Gorre(r) => probe::answer(probe, r, tables),
        Req::Tarvos(r) => probe::answer(probe, r, tables),
        Req::Corbenik(r) => probe::answer(probe, r, tables),
    }
}

/// `ccExpDistributor` over up to three party characters and the saved
/// records of others. Prints every exp and the infection.
fn exp_request(
    tables: &Tables,
    level: i16,
    erosion: i16,
    count: u32,
    (flags, exp_flags): (u32, u32),
    members: Vec<(i32, Rec<Char>)>,
    saved: Vec<(i32, Rec<Char>)>,
) -> String {
    let mut save = SaveData::new();
    save.set_i16(exp::SAVE_EROSION, erosion);
    save.set_i32(exp::SAVE_PARTY_MEMBER_FLAG, flags as i32);
    save.set_i32(exp::SAVE_PARTY_MEMBER_EXP, exp_flags as i32);
    let mut scene = Scene::default();
    let mut party = exp::Party::default();
    let mut ids = Vec::new();
    for (n, (id, Rec(c))) in members.into_iter().enumerate() {
        let i = scene.add(c, 0);
        party.members[n] = Some(i);
        party.ids[n] = id;
        party.num += 1;
        ids.push((id, Some(i)));
    }
    for (id, Rec(c)) in saved {
        c.spc().unwrap().store(&mut save, id as usize);
        ids.push((id, None));
    }
    exp::exp_distributor(tables, &mut scene, &party, &mut save, level, count, &mut |_, e| e.gain.exp);
    let v: Vec<String> = ids
        .iter()
        .map(|&(id, i)| {
            let e = match i {
                Some(i) => scene.chars[i].spc().unwrap().base.exp,
                None => SpcParam::from_save(&save, id as usize).base.exp,
            };
            format!("\"{id}\":{e}")
        })
        .collect();
    format!("{{\"exp\":{{{}}},\"erosion\":{}}}", v.join(","), save.i16(exp::SAVE_EROSION))
}

/// A rule run on a scene. Prints the return, the RNG, the events and every
/// character's state.
fn scene_request(tables: &Tables, mut s: Scene, Acting { me, op }: SceneOp) -> String {
    let n = s.chars.len();
    let names =
        Names { me: "c?", target: "c?", chars: (0..n).map(|i| format!("c{i}")).collect(), ai: s.chars[me].has_ai };
    let mut ev = Vec::new();
    let mut rng = Rand(0);
    let mut extra = String::new();
    let ret = match op {
        Op::Skilldmg { target, sk: Rec(sk), sid, mut ac, env: Rec(env), seed } => {
            rng = Rand(seed);
            let mut cx = BattleCx { t: tables, scene: &mut s, rng: &mut rng, env: &env, ev: &mut ev };
            let r = damage::skill_damage(&mut cx, Attack { me, sk: &sk, sid }, target, &mut ac);
            extra = format!(",\"ac\":{ac}");
            r
        }
        Op::Skilldmgat { pos, ttype, sk: Rec(sk), sid, env: Rec(env), seed } => {
            rng = Rand(seed);
            let mut cx = BattleCx { t: tables, scene: &mut s, rng: &mut rng, env: &env, ev: &mut ev };
            damage::skill_damage_at(&mut cx, Attack { me, sk: &sk, sid }, pos, ttype)
        }
        Op::Skilldmg2 { target, pos, ttype, sk: Rec(sk), sid, mut ac, env: Rec(env), seed } => {
            rng = Rand(seed);
            let mut cx = BattleCx { t: tables, scene: &mut s, rng: &mut rng, env: &env, ev: &mut ev };
            let r = damage::skill_damage2(&mut cx, Attack { me, sk: &sk, sid }, target, pos, ttype, &mut ac);
            extra = format!(",\"ac\":{ac}");
            r
        }
        Op::Recovery { target, sid, param } => skill::recovery(tables, &s, me, target, sid, param, &mut ev),
        Op::Recoveryat { pos, sid, param } => skill::recovery_at(tables, &s, me, pos, sid, param, &mut ev),
        Op::Hold { target, sk: Rec(sk) } => skill::hold(tables.volume, &s, me, target, &sk, &mut ev),
        Op::Holdat { pos, ttype, sk: Rec(sk) } => skill::hold_at(tables.volume, &s, me, pos, ttype, &sk, &mut ev),
        Op::Modify { target, sid, stype, force, seed } => {
            rng = Rand(seed);
            let mut m = skill::ModifyEvents::default();
            let r = skill::skill_modify_condition(
                tables,
                &mut s,
                &skill::Modify { creator: me, sid, stype, force },
                target,
                &mut rng,
                &mut m,
            );
            ev = m.events;
            extra = format!(",\"started\":{},\"resisted\":{}", list(m.started), list(m.resisted));
            r
        }
        Op::Modifyat { pos, ttype, sid, stype, force, seed } => {
            rng = Rand(seed);
            let mut m = skill::ModifyEvents::default();
            let r = skill::skill_modify_condition_at(
                tables,
                &mut s,
                &skill::Modify { creator: me, sid, stype, force },
                pos,
                ttype,
                &mut rng,
                &mut m,
            );
            ev = m.events;
            extra = format!(",\"started\":{},\"resisted\":{}", list(m.started), list(m.resisted));
            r
        }
        Op::Request { target, sid, stype, running, seed } => {
            rng = Rand(seed);
            let mut skills = flow::Skills::default();
            if running {
                let mut r = flow::SkillRun::new(1);
                r.creator = Some(me);
                skills.runs.push(r);
            }
            match skills.request(
                tables,
                &mut s,
                skill::SkillCall { cp: me, tp: Some(target), sid, stype: stype as i8 },
                &mut rng,
            ) {
                (Some(i), Some(r)) => {
                    let run = &skills.runs[i];
                    extra =
                        format!(
                            ",\"ac\":{},\"modify\":{},\"hold\":{},\"words\":{},\"start\":{},\"new\":{},\"old\":{}",
                            r.ac_flag,
                            u8::from(r.modify),
                            u8::from(r.hold),
                            if r.words { format!("[[{sid},{me}]]") } else { "[]".to_string() },
                            list(r.skill_start.iter().map(|&(w, a, b)| {
                                format!("[{},{},{}]", if w == Who::Me { me } else { target }, a, b)
                            })),
                            list(
                                [
                                    i64::from(run.id),
                                    i64::from(run.stype),
                                    i64::from(run.target_type),
                                    i64::from(run.ty),
                                    i64::from(run.height)
                                ]
                                .into_iter()
                                .chain(run.pos.iter().map(|&v| i64::from(v)))
                                .chain(run.target_pos.iter().map(|&v| i64::from(v)))
                            ),
                            skills.runs.first().filter(|_| running).map_or(0, |r| r.status)
                        );
                    1
                }
                _ => 0,
            }
        }
        Op::Skillmain { run: Rec(mut run), env: Rec(env), anim_done, annihilated, seed } => {
            rng = Rand(seed);
            let r;
            (r, extra) =
                skill_main(tables, &mut s, &mut run, &env, Main::Run { anim_done, annihilated }, &mut rng, &mut ev);
            r
        }
        Op::Noteaffect { run: Rec(mut run), env: Rec(env), kind, seed } => {
            rng = Rand(seed);
            let r;
            (r, extra) = skill_main(tables, &mut s, &mut run, &env, Main::NoteAffect(kind), &mut rng, &mut ev);
            r
        }
        Op::Skillcheck { runs, act } => {
            let mut sk = flow::Skills::default();
            for Rec(mut r) in runs.0 {
                r.creator = Some(me);
                sk.runs.push(r);
            }
            sk.check(tables, &s, me, act)
        }
        Op::Drain { target, sid, erosion, seed } => {
            let mut save = SaveData::new();
            save.set_i16(exp::SAVE_EROSION, erosion);
            rng = Rand(seed);
            // The fade's noise draws once before the drain.
            let _ = rand::Rng::rand(&mut rng);
            drain::drain_start(tables, &s, me, target, &mut ev);
            let d = drain::drain(tables, &s, &mut save, me, target, sid, &mut rng);
            let side = drain::side_effect_happens(&save, &mut rng);
            extra = format!(
                ",\"erosion\":{},\"drops\":{},\"count\":{},\"remove\":{},\"side\":{}",
                d.erosion,
                list(d.drops),
                d.count,
                u8::from(d.remove_target),
                u8::from(side)
            );
            0
        }
        Op::Drainfx { party, erosion, items, seed } => {
            let party = exp::Party { members: party.map(|m| m.0), ..exp::Party::default() };
            let mut save = SaveData::new();
            save.set_i16(exp::SAVE_EROSION, erosion);
            for (i, (id, cat, num)) in items.into_iter().enumerate() {
                let a = drain::SAVE_ITEM_LIST + 4 * i;
                save.set_i16(a, id);
                save.set_u8(a + 2, cat);
                save.set_u8(a + 3, num);
            }
            rng = Rand(seed);
            let fx = drain::side_effect(tables, &mut s, &party, me, &mut save, &mut rng);
            // Each start as [kind, who, value]: 0 effHeal, 1 the MISS, 2
            // effSkillStartEffect, 3 the exp's number, 4 effAfterDrain.
            let starts = fx.starts.iter().flat_map(|st| match *st {
                drain::SideStart::Heal(c) => [0, c as i32, 0],
                drain::SideStart::Miss(c) => [1, c as i32, 0],
                drain::SideStart::Effect(c) => [2, c as i32, 0],
                drain::SideStart::Exp { who, value } => [3, who as i32, value],
                drain::SideStart::AfterDrain(c) => [4, c as i32, 0],
            });
            extra = format!(
                ",\"fx\":{},\"items\":{},\"missed\":{},\"shown\":{},\"healed\":{},\"starts\":{}",
                list([fx.id, i32::from(fx.level_down), fx.lost, fx.exp_lost]),
                list((0..40).flat_map(|i| {
                    let (id, cat, num) = drain::item_slot(&save, i);
                    [i32::from(id), i32::from(cat), i32::from(num)]
                })),
                list(fx.missed().iter()),
                list(fx.shown().iter()),
                list(fx.healed().iter()),
                list(starts)
            );
            0
        }
        Op::Condadj { act_num_old } => {
            s.chars[me].spc_char.act_num_old = act_num_old;
            let mut e = Vec::new();
            affect::condition_adjustment(tables.volume, &mut s.chars[me], Who::Char(me), &mut e);
            ev = e;
            let sc = &s.chars[me].spc_char;
            extra = format!(
                ",\"spc\":{}",
                list([
                    i64::from(sc.act_num),
                    i64::from(sc.act_num_old),
                    i64::from(sc.flags),
                    i64::from(sc.cnt),
                    i64::from(sc.cloak)
                ])
            );
            0
        }
        Op::Playernote { mut last, target, env: Rec(env), seed } => {
            s.chars[me].target_char = target.0;
            rng = Rand(seed);
            let mut cx = BattleCx { t: tables, scene: &mut s, rng: &mut rng, env: &env, ev: &mut ev };
            flow::player_attack_note(&mut cx, me, &mut last);
            extra = format!(",\"dist\":{last}");
            0
        }
        Op::Fellownote { arms, dist_tg, target, env: Rec(env), seed } => {
            s.chars[me].target_char = target.0;
            rng = Rand(seed);
            let mut cx = BattleCx { t: tables, scene: &mut s, rng: &mut rng, env: &env, ev: &mut ev };
            flow::fellow_attack_note(&mut cx, me, arms, dist_tg);
            0
        }
        Op::Affect { by, kind, p, running, menu, ids, seed } => {
            let party = exp::Party { ids, ..exp::Party::default() };
            rng = Rand(seed);
            let check = move |_: usize| running;
            let ctx = affect::AffectCtx {
                party: &party,
                menu,
                skill_check: &check,
                boss: None,
                volume: crate::probe_volume(),
            };
            affect::entry_affect(tables, &mut s, &ctx, me, affect::Affect { by: by.0, kind, p }, &mut rng, &mut ev);
            let c = &s.chars[me];
            let a = &c.affect;
            let sc = &c.spc_char;
            extra = format!(
                ",\"affect\":{},\"spc\":{},\"target\":{}",
                list([
                    i64::from(a.ty),
                    i64::from(a.param[0]),
                    i64::from(a.param[1]),
                    i64::from(a.param[2]),
                    a.person.map_or(-1, |i| i as i64),
                    i64::from(a.color_cnt),
                    i64::from(a.color_rate),
                    i64::from(a.color),
                    i64::from(a.cond_color_cnt),
                    i64::from(a.cond_color_rate),
                    i64::from(a.cond_color)
                ]),
                list([
                    i64::from(sc.act_num),
                    i64::from(sc.flags),
                    i64::from(sc.fellow_flags),
                    i64::from(sc.enemy_flags),
                    i64::from(sc.arms_effect_sw),
                    i64::from(sc.attack),
                    i64::from(sc.cnt),
                    i64::from(sc.cloak)
                ]),
                c.target_char.map_or(-1, |i| i as i64)
            );
            0
        }
    };
    format!(
        "{{\"ret\":{},\"rand\":{},\"calls\":{},\"chars\":{}{}}}",
        ret,
        rng.0,
        calls(&ev, &names),
        list(s.chars.iter().map(state)),
        extra
    )
}

/// Which of a `ccSkill`'s passes a scene's `skillmain` or `noteaffect` runs.
#[derive(Clone, Copy)]
enum Main {
    Run { anim_done: bool, annihilated: bool },
    NoteAffect(u32),
}

/// `ccSkill::Main` or its note's affect on `run`: what it returns, and its
/// state and what it started as the reply's `extra`.
fn skill_main(
    tables: &Tables,
    s: &mut Scene,
    run: &mut SkillRun,
    env: &Env,
    pass: Main,
    rng: &mut Rand,
    ev: &mut Vec<Event>,
) -> (i32, String) {
    let id = |p: [u32; 4]| p;
    let (anim_done, annihilated) = match pass {
        Main::Run { anim_done, annihilated } => (anim_done, annihilated),
        Main::NoteAffect(_) => (false, false),
    };
    let f = flow::Frame { w2p: &id, anim_done, notes: &[], annihilated };
    let mut out = flow::MainOut::default();
    let mut cx = BattleCx { t: tables, scene: s, rng, env, ev };
    let r = match pass {
        Main::Run { .. } => i32::from(run.main(&mut cx, &f, &mut out)),
        Main::NoteAffect(kind) => {
            run.note_event_affect(&mut cx, &f, kind);
            0
        }
    };
    let extra = format!(
        ",\"run\":{},\"started\":{},\"resisted\":{},\"spell\":{},\"heal\":{}",
        run_state(run),
        list(out.modify.started.iter()),
        list(out.modify.resisted.iter()),
        out.spell.map_or(-1, |s| s as i32),
        u8::from(out.heal_sound)
    );
    (r, extra)
}

/// A `ccSkill`: `id stype status modify report hold force level count type
/// targetType param pos[4] targetPos[4] acFlag creator target hasAnm`
/// (creator and target -1 for none).
impl Record for SkillRun {
    fn read(t: &mut Toks) -> Result<SkillRun, Error> {
        let mut r = SkillRun::new(t.arg()?);
        r.stype = t.arg()?;
        r.status = t.arg()?;
        r.modify = t.arg()?;
        r.report = t.arg()?;
        r.hold = t.arg()?;
        r.force = t.arg()?;
        r.level = t.arg()?;
        r.count = t.arg()?;
        r.ty = t.arg()?;
        r.target_type = t.arg()?;
        r.param = t.arg()?;
        r.pos = t.arg()?;
        r.target_pos = t.arg()?;
        r.ac_flag = t.arg()?;
        r.creator = t.arg::<Ix>()?.0;
        r.target = t.arg::<Ix>()?.0;
        r.has_anm = t.arg()?;
        Ok(r)
    }
}

/// The `ccSkill` fields the harness reads back.
fn run_state(r: &flow::SkillRun) -> String {
    list([
        i64::from(r.status),
        i64::from(r.modify),
        i64::from(r.hold),
        i64::from(r.force),
        i64::from(r.count),
        i64::from(r.ac_flag),
        r.creator.map_or(-1, |i| i as i64),
        r.target.map_or(-1, |i| i as i64),
        i64::from(r.pos[0]),
        i64::from(r.pos[1]),
        i64::from(r.pos[2]),
        i64::from(r.pos[3]),
        i64::from(r.target_pos[0]),
        i64::from(r.target_pos[1]),
        i64::from(r.target_pos[2]),
        i64::from(r.target_pos[3]),
    ])
}
