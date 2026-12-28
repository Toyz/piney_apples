//! Bosses: `ccBoss` (boss.cpp, gcmn 0x0045bcf0-0x0045fbd0) and Skeith
//! (`ccBoss01`, 0x0047b300-0x0047ee68), entry type 7 code 0; Innis (1)
//! [`innis`], Magus (2) [`magus`], Fidchell (3) [`fidchell`], Kyvia (12, 13)
//! [`kyvia`]. `ccBossEntryStart(code)` (0x0045b2a0) starts the effect
//! manager ([`Effects`]) and `bossFunc[code]`, which makes the boss and runs
//! [`Boss::main`] each frame. Each boss's tables are views of the volume's
//! `tables::combat`; sounds, the camera and the pictures are [`Out`]s. docs/engine/boss.md
//! and boss-innis.md, boss-magus.md, boss-kyvia.md, boss-fidchell.md.

pub mod blur;
#[doc(alias = "ccBossCam")]
pub mod cam;
pub mod corbenik;
pub mod defs;
pub mod fidchell;
pub mod gorre;
pub mod innis;
pub mod kyvia;
pub mod macha;
pub mod magus;
pub mod output;
mod part;
pub mod skeith;
mod strength;
pub mod systems;
pub mod tarvos;

use piney_data::cc::FadeBox;
use piney_data::field::ee;
use piney_data::names;
use piney_data::volume::Volume;

use crate::rules::affect::{self, AffectCtx};
use std::cell::{Ref, RefCell, RefMut};

use crate::camera::{CamId, CamList, Scheme, Shake};
use crate::chara::{self, Env};
use crate::enemy::ai::{World, search_near_person};
use crate::event::{Event, Events, Who};
use crate::geom::{self, NEG_HALF_PI, ONE, PI, TWO_PI, V4, get_dirc, rand_f};
use crate::param::{FoeRow, SkillParam, cond};
use crate::rand::Rng;
use crate::rules::damage::{self, Roll};
use crate::rules::exp::Party;
use crate::rules::item::{self, ItemSkill};
use crate::scene::Scene;
use crate::tables::Tables;
use crate::world::CharHit;
pub use defs::BossDef;
pub use output::{AnmLayer, Blend, BodyDraw, Figure, Follow, Output, PicFile, Picture, Root, Spot, Trail};
pub use part::{Part, Parts};
pub use strength::strengthen;
use systems::patterns::{BaseActs, Patterns, base_change_next_pattern, base_exec_pattern_index, word};
pub use systems::{Hook, Kind, Step, System, SystemKind, Systems};

type F = u32;

const HALF: F = 0x3f00_0000;
const VF0: V4 = [0, 0, 0, ONE];
/// `SelectTarget`'s radius everywhere Skeith looks: 1e6.
const FAR: F = 0x4974_23f0;

/// `BossSkillTbl` rows Skeith's attacks use: the cross (0), the wave (1),
/// the magic (2).
pub const SKILL_CROSS: usize = 0;
pub const SKILL_WAVE: usize = 1;
pub const SKILL_MAGIC: usize = 2;
/// The magic's animation and the wave's (in `xeffect`).
pub const ANM_MAGIC: &str = names::ANM_EX11MAG0;
pub const ANM_WAVE: &str = names::ANM_XX11WAVE;

/// The acts (`actNum`) Skeith's `Think` and `Action` switch on.
pub mod act {
    pub const NEUTRAL: i16 = 0;
    pub const DAMAGE0: i16 = 1;
    pub const DAMAGE1: i16 = 2;
    pub const CROSS: i16 = 3;
    pub const WAVE: i16 = 4;
    pub const DRAIN: i16 = 5;
    pub const MAGIC: i16 = 6;
    pub const DASH: i16 = 7;
    pub const WANDER: i16 = 8;
    /// Drained by Kite: to the Epitaph's patterns.
    pub const EPITAPH: i16 = 11;
    pub const EPITAPH_NEUTRAL: i16 = 12;
    pub const EPITAPH_WAVE: i16 = 13;
    pub const DEAD: i16 = 14;
    pub const ESCAPE: i16 = 16;
    pub const RETURN: i16 = 17;
    pub const CHASE: i16 = 18;
    pub const RAND_DRIVE: i16 = 21;
}

/// Which table `patTbl` points at.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Tbl {
    /// Before the constructor's `SetPatternTbl` (a null table).
    #[default]
    None,
    Normal,
    Super,
    Epitaph,
}

/// `ENTRYAFTERIMAGE_T` (0x50 bytes): an after-image's colour blend
/// (`SetFogBlend(colorAlpha, color)`, none for colour -1; `colorAlpha`
/// moves by `colorSpd` a draw, held to 0-100), its transparency (dead once
/// `transSpd` takes it to 0 or 1), `maxFrame` (counted down, never read)
/// and its scale from `ss` to `es` over `scaleTime` draws (1 for none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct AfterImageParams {
    pub color: u32,
    pub color_alpha: F,
    pub color_spd: F,
    pub max_frame: F,
    pub transparency: F,
    pub trans_spd: F,
    pub ss: V4,
    pub es: V4,
    pub scale_time: F,
}

impl AfterImageParams {
    /// The blend `ccBoss::InitAfterImage` leaves for the images
    /// (`SetBlendTypeAfterImage(1)`, +0x292f8): added light, no depth
    /// written. Macha alone turns it off, but for her chase.
    pub const ADDED: u8 = 1;

    /// The `m_eai` of Skeith, Magus and Fidchell: no colour, transparency 1
    /// by -1/20, no scale (`ENTRYAFTERIMAGE_T`'s own constructor clears
    /// `ss`, `es` and `scaleTime`).
    pub const PLAIN: AfterImageParams = AfterImageParams {
        color: u32::MAX,
        color_alpha: 0x42c8_0000,
        color_spd: 0,
        max_frame: 0x41a0_0000,
        transparency: 0x3f80_0000,
        trans_spd: 0xbd4c_cccd,
        ss: [0, 0, 0, 0x3f80_0000],
        es: [0, 0, 0, 0x3f80_0000],
        scale_time: 0,
    };

    /// `ccBossAfterImageManager::EntryAfterImageAnm`'s own, for a null
    /// param (OUT gcmn 0x0046c7b8): colour 0x00505000 at 100, transparency
    /// 1 by -1/80, `maxFrame` 40, `ss` and `es` (0, 0, 0, 1), no scale.
    pub const ENTRY: AfterImageParams = AfterImageParams {
        color: 0x0050_5000,
        color_alpha: 0x42c8_0000,
        color_spd: 0,
        max_frame: 0x4220_0000,
        transparency: 0x3f80_0000,
        trans_spd: 0xbc4c_cccd,
        ss: [0, 0, 0, 0x3f80_0000],
        es: [0, 0, 0, 0x3f80_0000],
        scale_time: 0,
    };
}

/// A `ccAnm` as the rules read it: the clip, `frameNow * 256 + frameCnt`,
/// `frameSpd` (+0x9c), the clip's length and whether it loops.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Anm {
    pub clip: Option<String>,
    pub time: u32,
    pub speed: u16,
    pub frames: u32,
    pub looping: bool,
    /// The time the pose was last evaluated at (`_AnimateForward`'s, before
    /// a looping clip wraps): what the picture poses the body at.
    pub posed: u32,
}

impl Anm {
    /// `ccAnm::ccAnm`: no clip, `frameSpd` 256.
    pub fn new() -> Anm {
        Anm { clip: None, time: 0, speed: 256, frames: 0, looping: false, posed: 0 }
    }

    /// `SetAnm(chunk, 0)`: the clip from frame 0.
    pub fn set(&mut self, clip: &str, clips: &dyn Fn(&str) -> Option<(u32, bool)>) {
        let (frames, looping) = clips(clip).unwrap_or((0, false));
        self.clip = Some(clip.to_string());
        self.time = 0;
        self.posed = 0;
        self.frames = frames;
        self.looping = looping;
    }

    /// `frameNow` (+0x98).
    pub fn frame(&self) -> i32 {
        (self.time >> 8) as i32
    }

    /// `_AnimateForward(frameSpd)` when a clip is set (+0xac), else 0.
    pub fn forward(&mut self) -> bool {
        if self.clip.is_none() {
            return false;
        }
        let f = piney_data::anim::forward_clip(self.frames, self.looping, self.time, u32::from(self.speed));
        self.time = f.time;
        if let Some(t) = f.pose_at {
            self.posed = t;
        }
        f.ended
    }
}

/// `ccAnimateObject`'s fade (`SetFade` gcmn 0x004e8f70, `AnimateFade`
/// 0x004e8fc0): the transparency the dashes and chases blink to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Fade {
    pub start: F,
    pub end: F,
    pub spd: F,
    pub accel: F,
    pub flag: i32,
    pub transparency: F,
}

impl Fade {
    fn set(&mut self, start: F, end: F, time: F) {
        if ee::le(time, 0) {
            self.transparency = end;
            return;
        }
        self.start = start;
        self.end = end;
        self.spd = ee::div(ee::sub(end, start), time);
        self.transparency = start;
        self.flag = 1;
    }

    fn animate(&mut self) -> bool {
        if self.flag == 0 {
            return true;
        }
        self.transparency = ee::add(self.transparency, self.spd);
        if ee::lt(self.end, self.start) {
            if ee::lt(self.transparency, self.end) {
                self.transparency = self.end;
                self.flag = 0;
                return true;
            }
        } else if !ee::le(self.transparency, self.end) {
            self.transparency = self.end;
            self.flag = 0;
            return true;
        }
        self.spd = ee::add(self.spd, self.accel);
        false
    }
}

/// The boss effects whose `m_bEnabled` a boss waits on, as the manager
/// (`ccBossEffManager::Draw`, gcmn 0x00461750) runs them: once a frame
/// before the boss, each enabled effect's `Draw` and each disabled one
/// deleted. Only their lifetimes (and Innis's missiles' flight) are kept
/// here; their pictures are the runtime's ([`Out::Effect`]).
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Effects {
    pub slots: Vec<Option<Eff>>,
}

/// One effect's life: what it is and the frames its `Draw` has run.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Eff {
    pub kind: EffKind,
    pub enabled: bool,
    pub count: i32,
    pub proc: i32,
    /// `ccEffSamonRing.Transparency` (+0x6c) as it bursts.
    pub fade: F,
    /// The effect's own rules, where its `Draw` is its class's.
    pub fx: Option<Fx>,
}

/// A boss effect whose `Draw` its class runs ([`BossBase::effect_pass`]);
/// the others are the lives [`Eff::draw`] keeps.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Fx {
    /// An Innis missile's flight.
    Missile(Box<innis::Missile>),
    /// Kyvia's meteors, a thunderbolt, the magical ball, the hell's express.
    Meteorite(Box<kyvia::Meteorite>),
    Bolt(Box<kyvia::thunder::Bolt>),
    Ball(Box<kyvia::magic_ball::MagicalBall>),
    Hell(Box<kyvia::hell::Hell>),
    /// Magus's needles.
    Needle(Box<magus::Needle>),
    /// Fidchell's spells, Macha's lasers and blast, Tarvos's spike rain and
    /// phantom, Corbenik's wave, flush and the rest.
    Fidchell(Box<fidchell::eff::Fx>),
    Macha(Box<macha::eff::Fx>),
    Tarvos(Box<tarvos::eff::Fx>),
    Corbenik(Box<corbenik::eff::Fx>),
}

/// `Fx`'s variant for each class's effect.
macro_rules! fx_from {
    ($($t:ty => $v:ident),* $(,)?) => {$(
        impl From<$t> for Fx {
            fn from(x: $t) -> Fx {
                Fx::$v(Box::new(x))
            }
        }
    )*};
}

fx_from! {
    innis::Missile => Missile,
    kyvia::Meteorite => Meteorite,
    kyvia::thunder::Bolt => Bolt,
    kyvia::magic_ball::MagicalBall => Ball,
    kyvia::hell::Hell => Hell,
    magus::Needle => Needle,
    fidchell::eff::Fx => Fidchell,
    macha::eff::Fx => Macha,
    tarvos::eff::Fx => Tarvos,
    corbenik::eff::Fx => Corbenik,
}

/// How a class's pass writes `m_bEnabled` back after its effect's `Draw`:
/// set to what the `Draw` answered, or only ever cleared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub(crate) enum PassMode {
    Set,
    ClearOnly,
}

/// The effects the bosses make (`ccBossEff*Create`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EffKind {
    /// `ccBossEffWaveShockCreate(pos, dirc, scale)` (0x00478820) at 1.0.
    WaveShock,
    /// The same at another scale (Macha's Epitaph's 2.0).
    WaveShockScaled { scale: F },
    /// `ccBossEffMagicSquareCreate(pos, n)` (0x00478b10).
    MagicSquare { n: i32 },
    /// `ccBossEffForceGeneratorCreate(p, rot, speed, r0, r1, num, life,
    /// clt)` (0x004797e0): a `ccBossEffBrightMagicSquare` of `num` photons
    /// living `life` frames.
    ForceGenerator { num: i32, life: i32, speed: F, r0: F, r1: F, clt: i32 },
    /// `ccBossEffAutoSamonRingCreate(pos, rot, param, n)` (0x00479900).
    AutoSamonRing { n: i32 },
    /// The same with another `param` (Macha's blast's (0, 2/3, 10)).
    AutoSamonRingOf { n: i32, param: [F; 4] },
    /// `ccBossEffIceBreakCreate(pos, scale)` (0x00479240).
    IceBreak,
    /// `ccBossEffDeadCreate(pos, pos, 0)` (0x004795d0).
    Dead,
    /// `ccBossEffSamonRingCreate(pos, rot, scale, model)` (MUT gcmn
    /// 0x0048d670) and the burst the caller sets: `BurstScale(spoint)`,
    /// `BurstTransparency(tpoint)`, `EnyFlg` 1.
    SamonRing { model: i32, scale: V4, spoint: V4, tpoint: F },
    /// `ccBossEff{Ice,Lightning,Blaze}MissileCreate(vec, NO, cb, cam)`
    /// (MUT 0x0048d750, 0x0048d830, 0x0048d910): a spline through `ctrl`.
    Missile { element: innis::Element, no: i32, ctrl: [V4; 4] },
    /// `ccBossEffMeteoriteMissileCreate(pos, range, IN, OUT, cb, cam)` (MUT
    /// 0x0048d9f0): `IN` meteors falling round `pos` (Kyvia's MegidFlame).
    Meteorite { count: i32 },
    /// `ccBossEffNeedleCreate(pos, 0, 50, 0.3, n, 3, 15, 15)` (MUT
    /// 0x0048e430): `n` needles out of the ground (Magus's).
    Needle { n: i32 },
    /// `ccBossEffAutoSamonRingCreate(pos, rot, (0.5, 1, 0, 40), 195)`: a
    /// leaf of Magus's dies.
    LeafRing,
    /// `ccBossEffMeteoSwormCreate(sp, ep, n, 500, 50, &camView)` (OUT gcmn
    /// 0x00489de0): Fidchell's meteors ([`fidchell::eff::MeteoSworm`]).
    MeteoSworm { n: i32 },
    /// `ccBossEffThunderStormCreate(pos, 200, n)` (OUT 0x00489fa0).
    ThunderStorm { n: i32 },
    /// `ccBossEffRockTowerCreate(pos, n)` (OUT 0x0048a3a0).
    RockTower { n: i32 },
    /// `ccBossEffFinalPhotonFlashCreate(pos)` (OUT gcmn, Gorre's
    /// `OnThinkKerse`): a finishing flash at the target. No picture yet
    /// (crates/piney-game/src/host/fx.rs); its life (72 frames) is measured.
    FinalPhotonFlash,
    /// `ccBossEffThunderboltCreate(pos, time, range, num, dat)` (OUT gcmn
    /// 0x00489540): `num` bolts of Kyvia's ([`kyvia::thunder::Bolt`]).
    Thunderbolt { num: i32 },
    /// `ccBossEffMagicalBallCreate(ran, pos, blur, cb)` (QUA gcmn
    /// 0x0037ca70): Kyvia's third fight's ball.
    MagicalBall,
    /// `HellSpecialExpressCreate(pos, dataSet)` (QUA gcmn 0x0037bf40):
    /// Kyvia's fourth fight's hell's express.
    HellExpress,
    /// `ccBossEffLaserShotCreate(from, to, speed)` (QUA gcmn 0x0037d250):
    /// a laser of Macha's eyes ([`macha::eff::Laser`]).
    LaserShot,
    /// `ccBossEffLightBallShockCreate(pos)` (QUA gcmn 0x0037d320): Macha's
    /// light ball's blast ([`macha::eff::Shock`]).
    LightBallShock,
    /// `ccBossEffSpikeRainCreate(target, owner, cb)` (QUA gcmn 0x0037d180):
    /// Tarvos's 32 spikes ([`tarvos::eff::SpikeRain`]).
    SpikeRain,
    /// `ccBossEffPhantomCreate(pos, dirc)` (QUA gcmn 0x0037dca0): Tarvos's
    /// phantom ([`tarvos::eff::Phantom`]).
    Phantom,
    /// `ccBossEffEruptionCreate(pos, n, 100, 10)` (QUA gcmn 0x0037b7b0):
    /// made off, its `Draw` empty; the next pass frees its slot.
    Eruption,
    /// `ccBossEffWaveCreate(pos, cb)` (QUA gcmn 0x0037dd60): Corbenik's
    /// wave ([`corbenik::eff::Wave`]).
    CorbenikWave,
    /// `ccBossEffFlushCreate(pos, start, end)` (QUA gcmn 0x0037dec0): a
    /// seed's flush ([`corbenik::eff::Flush`]).
    Flush,
    /// `ccBossEffStarDustFlashCreate(pos, target)` (QUA gcmn 0x0037dbd0):
    /// the second form's star dust ([`corbenik::eff::StarDust`]).
    StarDustFlash,
    /// `ccBossEffTransformCreate(pos)` (QUA gcmn 0x0037e270): its barrier's
    /// transform ([`corbenik::eff::Transform`]).
    Transform,
    /// `ccBossEffThunder3Create(sp, ep, w, life, follow, clut)` (QUA gcmn
    /// 0x0037dc40): a bolt of the star dust's
    /// ([`corbenik::stardust::Thunder`]).
    Thunder3,
    /// `ccBossEffRootDrainCreate(pos)` (QUA gcmn 0x0037e140), a
    /// `ccBossEffDrain`: the root drain ([`corbenik::eff::Drain`]).
    RootDrain,
    /// `ccBossEffTeraLaserCreate(pos, rot, scale, target, cb)` (QUA gcmn
    /// 0x0037e060): the third form's tera laser ([`corbenik::laser::Tera`]).
    TeraLaser,
    /// `ccBossEffRefrectionLaserCreate(sp, ep, eyes, n, cb)` (QUA gcmn
    /// 0x0037da10): a laser bounced off the eyes
    /// ([`corbenik::laser::Refrect`]).
    RefrectionLaser,
}

impl Effects {
    const SLOTS: usize = 1024;

    /// The manager's `Create`: the first free slot, or -1 (none: the
    /// effect is made and lost).
    fn create(&mut self, kind: EffKind) -> i32 {
        if self.slots.is_empty() {
            self.slots = vec![None; Self::SLOTS];
        }
        let e = Eff { kind, enabled: true, count: 0, proc: 0, fade: ONE, fx: None };
        match self.slots.iter().position(Option::is_none) {
            Some(k) => {
                self.slots[k] = Some(e);
                k as i32
            }
            None => -1,
        }
    }

    /// `m_bEnabled` of the effect `ccGetBossEffAdrs(id)` returned; a slot
    /// freed since reads as disabled (the game reads the deleted object,
    /// whose flag was 0 when it went).
    pub fn enabled(&self, id: Option<i32>) -> bool {
        id.and_then(|k| usize::try_from(k).ok())
            .and_then(|k| self.slots.get(k))
            .and_then(|s| s.as_ref())
            .is_some_and(|e| e.enabled)
    }

    /// `_g_bossEffManager->IsValidAdrs(ccGetBossEffAdrs(id))`: still in
    /// the manager (a disabled one until the next pass frees it).
    pub fn valid(&self, id: Option<i32>) -> bool {
        id.and_then(|k| usize::try_from(k).ok()).and_then(|k| self.slots.get(k)).is_some_and(Option::is_some)
    }

    /// One pass of the manager.
    pub fn tick(&mut self) {
        for s in &mut self.slots {
            match s {
                Some(e) if !e.enabled => *s = None,
                Some(e) => e.draw(),
                None => {}
            }
        }
    }
}

impl Eff {
    /// The effect's `Draw` as far as its life goes: the `Draw`s until it
    /// clears `m_bEnabled`, as tools/test_battle_boss_rs.py and
    /// test_battle_innis_rs.py measure them by running the game's `Create`
    /// and `Draw` (docs/engine/boss.md, boss-innis.md). A missile's `Draw`
    /// is [`innis::Missile::draw`].
    pub(crate) fn draw(&mut self) {
        self.count += 1;
        let life = match self.kind {
            // ccBossEffWaveShock::Draw (0x0046b3f0): its ccAnm to the end
            // of ANM_ex31lhit (46 frames).
            EffKind::WaveShock | EffKind::WaveShockScaled { .. } => 45,
            // ccBossEffMagicSquareCreate(pos, n) makes a ccBossEffLight
            // (pos, n, 80, 10), for n 1 (pos, 1, 60, 10): 1 + life + wait.
            EffKind::MagicSquare { n: 1 } => 71,
            EffKind::MagicSquare { .. } => 91,
            // ccBossEffBrightMagicSquare (0x0046dd90): photon k waits
            // (k / 2) * 10 frames, then lives `life`.
            EffKind::ForceGenerator { num, life, .. } => life + (num - 1) / 2 * 10 + 3,
            // ccBossEffAutoSamonRing::Draw (0x0046ed70): its
            // ccEffSamonRing fades out in 20 frames, whatever the model.
            EffKind::AutoSamonRing { .. } | EffKind::AutoSamonRingOf { .. } | EffKind::LeafRing => 20,
            // ccBossEffIceBreak::Draw (0x0046cc10): the flash (1 frame),
            // 61 frames, 61 more; the last one clears it.
            EffKind::IceBreak => 1 + 61 + 61,
            EffKind::Dead => 120,
            // ccBossEffFinalPhotonFlashCreate::Draw (0x0046f460): the life
            // (1000.0, -100.0 a Draw) goes under 0 on the 11th call, which
            // rings and starts a 61-call countdown (old count reaching 60)
            // before m_bEnabled clears: 11 + 61.
            EffKind::FinalPhotonFlash => 72,
            // ccEffSamonRing::Draw (MUT 0x004786b0), bursting: the
            // transparency falls by Tpoint a Draw; gone once below 0.
            EffKind::SamonRing { tpoint, .. } => {
                self.fade = ee::sub(self.fade, tpoint);
                if ee::lt(self.fade, 0) {
                    self.enabled = false;
                }
                return;
            }
            EffKind::Missile { .. }
            | EffKind::Meteorite { .. }
            | EffKind::Needle { .. }
            | EffKind::MeteoSworm { .. }
            | EffKind::ThunderStorm { .. }
            | EffKind::RockTower { .. }
            | EffKind::Thunderbolt { .. }
            | EffKind::MagicalBall
            | EffKind::HellExpress
            | EffKind::LaserShot
            | EffKind::LightBallShock
            | EffKind::SpikeRain
            | EffKind::Phantom
            | EffKind::Eruption
            | EffKind::CorbenikWave
            | EffKind::Flush
            | EffKind::StarDustFlash
            | EffKind::Transform
            | EffKind::Thunder3
            | EffKind::RootDrain
            | EffKind::TeraLaser
            | EffKind::RefrectionLaser => return,
        };
        if self.count >= life {
            self.enabled = false;
        }
    }
}

/// What a boss's fight does to a particle generator it keeps (the
/// member that holds its pointer).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GenOp {
    /// `ParticleKill()`: the pointer kept.
    Kill,
    /// +5 bit 0, `pauseFlag`: the generator held still while set.
    Pause(bool),
    /// The pointer cleared: the generator runs out on its own.
    Forget,
}

/// One `new ccParticleGenerator(row, ff...)` of a fight's: the table
/// (`T` names a fight's tables; the effects know their addresses), its
/// row, the rows of its force field table (`ff_table`'s, the table's own
/// but for one of Kyvia's fourth fight's) in order, and what the maker
/// sets after: `distSW` (+4 bit 0), a forced `gSync`, `pTexMod` (none: as
/// the row has it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenRow<T> {
    pub table: T,
    pub row: u8,
    pub ff: &'static [u8],
    pub ff_table: T,
    pub dist_sw: bool,
    pub g_sync: Option<bool>,
    pub tex: Option<i16>,
}

impl<T: Copy> GenRow<T> {
    /// Row `row` of `table` with force fields `ff` of the same table,
    /// `distSW` as given.
    pub const fn new(table: T, row: u8, ff: &'static [u8], dist_sw: bool) -> Self {
        GenRow { table, row, ff, ff_table: table, dist_sw, g_sync: None, tex: None }
    }
}

/// The `ccCoord` setter a wave's `ccAnm` is placed by before its draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum WavePlace {
    /// `SetMatrix_PosRotZYX(pos, dirc)`: the base's, Tarvos's, a Gorre
    /// brother's, Macha's Epitaph wave, Corbenik's second and third forms'.
    Zyx,
    /// `SetMatrix_PosRotXYZ(pos, dirc)`: Kyvia's core (MUT gcmn 0x004f90f0).
    Xyz,
    /// `SetMatrix_PosRotZYXScale(pos, dirc, (s, s, s))`: Macha's wave at
    /// twice its size (QUA gcmn 0x003a6ca4).
    ZyxScale(F),
    /// `sceVu0UnitMatrix` and `TransMatrix(pos)`: Corbenik's
    /// `ccBossEffWave::Draw` (QUA gcmn 0x00377ccc).
    Trans,
}

impl WavePlace {
    /// The matrix the setter leaves.
    pub fn matrix(self, pos: V4, dirc: V4) -> geom::M4 {
        match self {
            WavePlace::Zyx => piney_data::vu0::pos_rot_zyx(pos, dirc),
            WavePlace::Xyz => piney_data::vu0::pos_rot_xyz(pos, dirc),
            WavePlace::ZyxScale(s) => piney_data::vu0::pos_rot_zyx_scale(pos, dirc, [s, s, s, geom::ONE]),
            WavePlace::Trans => piney_data::vu0::translation(pos),
        }
    }
}

/// What the rules ask of the rest of the game, in order.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Out {
    /// `EntryAfterImage(&t)`: an after-image of the boss's pose in the
    /// params its code passes ([`AfterImageParams::ENTRY`] for null), under
    /// the manager's blend ([`AfterImageParams::ADDED`]).
    AfterImage {
        params: AfterImageParams,
        blend: u8,
    },
    /// `m_anmw.SetMatrix_PosRotZYX(pos, dirc)` and `DrawParts(m_anmw, 0)`:
    /// the wave (`xeffect`'s `ANM_xx11wave`, posed as [`Output::wave`])
    /// drawn at the boss this frame, on objLayer.
    DrawWave,
    /// The active camera as the 3D sounds after it are panned by it
    /// ([`crate::camera::Ear`]): written before each (`calcPan` reads
    /// `activeCamPtr` at `ccSeOn3D`'s call, before or after `CamMain`).
    Ear(crate::camera::Ear),
    /// `ccSeOn3D(se, pos)`.
    Se3d {
        se: i32,
        pos: V4,
    },
    /// `ccSeOn(se)`.
    Se {
        se: i32,
    },
    /// `ccSeOn3DNote(se, pos, note)`.
    Se3dNote {
        se: i32,
        pos: V4,
        note: u8,
    },
    /// `scFadeDef->EntryFlash(t, colour, 0, 0, 512, 384)`.
    Flash {
        t: i32,
        colour: u32,
    },
    /// A boss effect made (`ccBossEff*Create`), in [`Boss::effects`]'s
    /// slot `id` (-1 none), with what its picture needs.
    Effect {
        id: i32,
        kind: EffKind,
        pos: V4,
        dirc: V4,
    },
    /// `ccMenu +0x26 cursolOff`.
    CursorOff(bool),
    /// `ccMenu->forbid` (+0xfe) and `forbidChatExcept` (+0x100).
    MenuForbid {
        on: bool,
        chat_except: bool,
    },
    /// A stream shown over the fight: `ccMenu +0xf2` the stream, `+0xf0`
    /// `mask` (a drained member's `1 << slot`, else 0), `openReqNum`
    /// 0x104a (StreamMenu, 74, no dim), `mode` 0, `firstTime` 1.
    StreamMenu {
        stream: i32,
        mask: i32,
    },
    /// `_g_bossEffManager->OnCinemaMode(n)` / `OffCinemaMode()`.
    Cinema(Option<i32>),
    /// `worldman->eventArea->SwitchLayer()`.
    SwitchLayer,
    /// `BeginStageEffect(rgba, t0, t1, t2)` / `EndStageEffect(id, rgba,
    /// t)` on the stage fader, when the stage has one.
    StageBegin {
        rgba: u32,
        t: [i32; 3],
    },
    StageEnd {
        rgba: u32,
        t: i32,
    },
    /// `ccBufferReverce` drawn on its own layer (the magic's last part).
    Reverse,
    /// `ccItemSkillRequest(this, target, sid, flag)`: the target's scene
    /// index and what the request made.
    Skill(usize, ItemSkill),
    /// `ccDeleteCmnd(this)`: off the command lists (done on the scene).
    DeleteCmnd,
    /// `ccHitMarkDisp(this, affectPerson)` and `ccEntryFlyFontNew(kind, n,
    /// pos, this, 1, 1)`: a hit's mark and number.
    HitMark {
        by: Option<usize>,
    },
    FlyFont {
        kind: i32,
        n: i32,
    },
    /// `ccClearSpcCondition()`: the party's conditions cleared (the boss
    /// is down).
    ClearSpcCondition,
    /// A write to the effect manager's blur through `ccBoss` +0x148.
    Blur(blur::Set),
    /// An effect beside the ones the boss keeps, for the effects to make.
    Fx(FxCall),
    /// `effResistantShield(this, magic, -1)`: a blow of the kind the boss
    /// resists (Innis's spells, 1; Gorre's brothers' by row). `stretched`:
    /// a brother's, its element reshaped ([`gorre::brother`]).
    Shield {
        magic: i32,
        stretched: bool,
    },
    /// `EVENTAREAB8::Move()` (MUT gcmn 0x0041e750): the disc on to its next
    /// stage.
    DiscNextStage,
    /// `ccSqFade(0, 0, t, 3)`: the music out.
    MusicFade {
        t: i32,
    },
    /// `ccItemSkillRequest(user, target, sid, flag)` or
    /// `ccSkillRequestParam(user, target, sid, param)` from one of a boss's
    /// parts: the request made.
    SkillFrom {
        user: usize,
        target: usize,
        skill: ItemSkill,
    },
    /// `effSkillStart(who, sid, 0, 0)`.
    SkillStart {
        who: usize,
        sid: i32,
    },
    /// `effSmokeRock(pos, rot, 0, 20, -1, 75)`: a meteor's landing.
    SmokeRock {
        pos: V4,
        rot: V4,
    },
    /// A picture drawn beside the bodies this frame ([`Picture`]): Kyvia's
    /// arm, Macha's light ball, Corbenik's barrier, images, elements, root
    /// and lasers.
    Picture(Picture),
    /// `EntryAfterImageAnm(anm, pos, dirc, params)` (or `EntryAfterImage`
    /// on a part's own `ccAnm`): an after-image of character `who`'s
    /// `clip` at its frame `frame` (`ccBossAfterImageEx::Init`: at frame 0
    /// one step on). Kyvia's arm, a Gorre brother's trail, a Corbenik seed.
    AfterImageAnm {
        who: usize,
        clip: String,
        frame: i32,
        pos: V4,
        dirc: V4,
        params: AfterImageParams,
    },
    /// An after-image of part `who`'s clip at its frame `frame`, drawn with
    /// the part's body in `params` (a leaf of Magus's blinking).
    AfterImagePart {
        who: usize,
        frame: i32,
        params: AfterImageParams,
    },
    /// The wave (`xeffect`'s `ANM_xx11wave`) posed at `time`, placed at
    /// `pos` turned by `dirc` as `place` says (`DrawParts(anmw, ..)` or
    /// `ccAnm::Draw`, objLayer), by character `who`. Macha's, Tarvos's, a
    /// Gorre brother's, Corbenik's; [`Out::DrawWave`] is the base's.
    Wave {
        who: usize,
        time: u32,
        pos: V4,
        dirc: V4,
        place: WavePlace,
    },
    /// `scFadeDef->EntryFlash2(t_in, t_out, colour)` (no hold) or
    /// `EntryFlash3(t_in, t_out, hold, colour)`: in, held, out.
    FlashFade {
        t_in: i32,
        t_out: i32,
        hold: Option<i32>,
        colour: u32,
    },
    /// `scFadeDef->EntryFade(t, from, to, 0, 0, 512, 384)`: from colour
    /// `from` to `to` over `t`, then held.
    EntryFade {
        t: i32,
        from: u32,
        to: u32,
    },
    /// `ccSeOnNote(se, note)`.
    SeNote {
        se: i32,
        note: u8,
    },
    /// `ccSeOn3DLoop(se, pos)` or `ccSeOffLoop(se, id)` on the id the
    /// boss keeps ([`LoopOp`]), kept by its character `keeper`.
    SeLoop {
        se: i32,
        keeper: usize,
        op: LoopOp,
    },
    /// `ccFont` type 1, `MakeSignedNum(2, n)` over a place 100 up
    /// (`ccCalcTagPos`): a leaf's count, a seed's.
    Count {
        at: Spot,
        n: i32,
    },
    /// A clip of the boss's file played on a layer of its own, through the
    /// clip's own camera, no depth test (Fidchell's prediction,
    /// `m_predTxt.anmText`): set anew when it changed or was not up the
    /// frame before, then forward and drawn each frame it is asked.
    AnmText {
        clip: String,
        layer: i16,
    },
    /// `ccEvVoiceRequest(event, msg)`, `ccEvVoiceStop()`.
    Voice {
        event: i32,
        msg: i32,
    },
    VoiceStop,
    /// `OnCinemaMode` with a skill's name (OUT gcmn 0x004733b0): the bars
    /// and the name `sid`'s row gives (OUT 0x00472550).
    CinemaSkill(i32),
    /// `EVENTAREAB8`'s `body[n]` hit off (`HitDisable`) or on, on field 12
    /// (QUA gcmn 0x0030c620, 0x0030c690).
    FieldBodyHit {
        n: usize,
        on: bool,
    },
    /// `ccMenu` +0x238 `dummyTarget` (Quarantine's): the target whose HP
    /// the gauge shows.
    DummyTarget(Option<usize>),
    /// A `ccOmniLight` in the characters' group while Some (Macha's light
    /// ball's).
    Light(Option<crate::gimmick::prim::OmniLight>),
    /// `PreDrawAnm`'s `SetFogBlend` over character `who`'s body (Tarvos's
    /// transfer, an eye's flash).
    Fog {
        who: usize,
        blend: Blend,
    },
    /// `ccMenu->noiz->SetNoizBs(bs)`: the screen broken up for `bs`
    /// frames (Tarvos's magic, a leftover register's 20).
    Noise(i32),
    /// The arena's clump switched (`eventArea` +0x2bc, Corbenik's lasers
    /// on field 8).
    StageClump(bool),
    /// Character `who`, a part, gone with its master's form: off the
    /// field's lists and bodies.
    PartRemoved(usize),
    /// The boss made anew on its character (Corbenik's next form): its
    /// hit, parts, after-images and camera as its def makes them.
    Remade,
    /// `ccMenu->panelStatus` (+0x0c) set.
    PanelStatus(i16),
    /// `g_sinRot` (`ccBoss06BlurParamFuncCB`'s phase) set.
    BlurSinRot(F),
}

/// An effect a boss's rules ask beside the ones it keeps rules of:
/// particle generators, smoke, bursts, rings, as each boss's effects
/// module in the effects makes them.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum FxCall {
    /// Innis's and its images' generators (`startParticleGenerator`), by
    /// their rows, at `pos`.
    Innis {
        which: innis::Gen,
        pos: V4,
    },
    /// A generator of Kyvia's fight started: which, where, and the member
    /// that keeps it; what the fight does to one it keeps.
    KyviaParticles {
        which: kyvia::Gen,
        at: kyvia::Place,
        held: Option<kyvia::Held>,
    },
    KyviaGen {
        held: kyvia::Held,
        op: kyvia::GenOp,
    },
    Magus(magus::Pic),
    Fidchell(fidchell::Pic),
    Macha(macha::Pic),
    Tarvos(tarvos::Pic),
    Corbenik(corbenik::Pic),
}

/// `Out::Fx` of each boss's effect calls.
macro_rules! fx_call {
    ($($t:ty => $v:ident),* $(,)?) => {$(
        impl From<$t> for Out {
            fn from(p: $t) -> Out {
                Out::Fx(FxCall::$v(p))
            }
        }
    )*};
}

fx_call! {
    magus::Pic => Magus,
    fidchell::Pic => Fidchell,
    macha::Pic => Macha,
    tarvos::Pic => Tarvos,
    corbenik::Pic => Corbenik,
}

impl From<FxCall> for Out {
    fn from(c: FxCall) -> Out {
        Out::Fx(c)
    }
}

impl From<Picture> for Out {
    fn from(p: Picture) -> Out {
        Out::Picture(p)
    }
}

/// A boss: what it is ([`BossDef`]), `ccBoss`'s members every system
/// shares, its systems ([`Systems`]: its class's own members, by kind) and
/// what it shows ([`Output`]).
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Boss {
    #[serde(with = "piney_data::keyed::fixed")]
    pub def: &'static BossDef,
    pub base: BossBase,
    pub systems: Systems,
    pub output: Output,
}

impl Default for Boss {
    fn default() -> Boss {
        Boss::build(&defs::BASE_BOSS, BossBase::default())
    }
}

impl Boss {
    /// The boss's own `bossTbl` row: its code's (`bossFunc`'s index is the
    /// row), or a later form's (Corbenik's second and third set their own);
    /// not the row its param holds this frame, which a guard (Tarvos's
    /// rows 42 and 43) or a part's share changes. None for a part.
    pub fn own_row(&self) -> Option<usize> {
        self.def.row
    }

    /// The foe the events tell this boss as ([`Boss::own_row`]).
    pub fn foe(&self) -> Option<piney_events::Foe> {
        Some(piney_events::Foe::Boss(u16::try_from(self.own_row()?).ok()?))
    }
}

/// `ccBoss`'s members. Floats are bits;
/// positions `[x, y, z, w]`.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BossBase {
    // ccBoss
    /// +0x14c `bossCam`, which `InitBossCamera` makes, and +0x150
    /// `bossCamSW`: `Main` runs its `CamMain` after `Move` while both hold
    /// (`OffBossCamera` clears the switch).
    pub cam: Option<cam::BossCam>,
    pub cam_sw: bool,
    /// `actAnmTbl` (+0x1a8): the act's clip, by act (none for some).
    #[serde(with = "piney_data::keyed::wired")]
    pub anm_tbl: &'static [Option<&'static str>],
    pub target_pos: V4,
    pub target_pos_p: V4,
    pub target_dist: F,
    pub target_dirc: F,
    pub move_spd: F,
    pub move_dirc: F,
    pub move_vector: V4,
    pub stop_count: i16,
    pub act_num: i16,
    pub act_proccess: i16,
    pub act_count: i16,
    /// `ccChar.dirc` (+0x60): the heading, z the yaw.
    pub dirc: V4,
    pub act_forbid: i8,
    pub anm_status: i8,
    pub stop: i8,
    pub cheat_hp: i8,
    pub exit: i8,
    pub draw_sw: i8,
    pub body_hit_sw: i8,
    pub lock_player: i8,
    pub epitaph: i8,
    pub menu_forbid: i32,
    pub center_pos: V4,
    pub center_pos_p: V4,
    pub center_dist: F,
    pub center_dirc: F,
    pub pat_tbl: Tbl,
    pub pat_index: i32,
    pub pat_num: i32,
    pub wait_pat_num: i32,
    pub dash_pos: V4,
    pub dash_prev_pos: V4,
    pub erase_target: i32,
    pub body_hit_on_erase: i32,
    pub stop_time: i32,
    pub stop_counter: i32,
    pub reserve_forbid_menu: i32,
    pub reserve_forbid_chat_except: i32,
    /// `useStageEff`: the stage has a fader (`InitStageEffect`).
    pub use_stage_eff: bool,
    /// `actDirc` (+0x1c0): the act's heading (Magus's escape, Corbenik's
    /// turns).
    pub act_dirc: V4,
    /// `transparency` (+0x88) and `setTransparency` (+0x8c) of the
    /// `ccChar`: what the draw blends to.
    pub transparency: F,
    pub set_transparency: F,
    /// Whether the last `ccBoss::Draw` drew the clip ([`Boss::draw`]).
    pub drawn: bool,
    /// `transDist` (+0x90) cleared: no camera fade. `ccBoss`'s constructor
    /// sets it; only Kyvia's third and fourth constructors clear it.
    pub trans_dist_off: bool,
    pub anm: Anm,
    pub effects: Effects,
    /// What an affect asked for between frames ([`entry`]), for the
    /// runtime to take ([`Boss::take_pending`]).
    pub pending: Vec<Out>,
    /// Affects that reached the boss from a frame with no [`BossEnv`]
    /// (Kite's or a member's): type, params and who, in order, for
    /// [`apply_queued`] at the start of the boss's own task.
    pub queued: Vec<(i16, [i16; 3], Option<usize>)>,
}

/// The rest of the game the rules read and write: the scene (the boss is
/// `scene.chars[me]`), the party (`ccPartyManager.memberChar`), the
/// player's frame, both generators and what a frame knows.
pub struct Cx<'a> {
    pub t: &'a Tables,
    pub scene: &'a mut Scene,
    pub party: &'a Party,
    pub world: World<'a>,
    pub env: &'a Env,
    pub actx: &'a AffectCtx<'a>,
    /// newlib's `rand()`.
    pub rand: &'a mut dyn Rng,
    /// `ccRand()`.
    pub cc: &'a mut dyn Rng,
    /// A clip's (frames, looping) in the boss's files (`x11`, `xeffect`).
    pub clips: &'a dyn Fn(&str) -> Option<(u32, bool)>,
    /// What the boss reaches of the field ([`Field`]).
    pub field: &'a mut dyn Field,
    /// `compulsionGameOver`.
    pub game_over: bool,
    /// `EVENTAREAB8`'s disc as Kyvia reads it ([`DiscView`]).
    pub disc: DiscView,
    /// `ccCheckParticleGenerator(g)` of a generator the rules made and
    /// keyed ([`corbenik::Pic::Gen`]): still on the particle system's
    /// list (its life and its particles' run out on their own).
    pub gen_alive: &'a dyn Fn(u32) -> bool,
    pub me: usize,
    pub out: Vec<Out>,
    pub ev: Events,
}

/// A boss's looping sound effect ([`Out::SeLoop`]): started at a place,
/// its id kept; or ended, if the kept id is not -1, and with `forget` the
/// id set -1 after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum LoopOp {
    On(V4),
    Off { forget: bool },
}

/// What a boss reaches of the field in its frame: the collision list
/// (`ccCharHitTop`, main 0x0037890c) as its parts reach it, each `bodyHit`
/// by its part's character (Kyvia's gomoras, `kyviaGomora::Move`), the
/// land, its bodies as last drawn and a character's heading. Each method's
/// default is what a field with nothing in it does ([`NoField`]).
pub trait Field {
    /// `ccCharHit::HitEnable` (`on`) or `HitDisable`: `hit` into the list
    /// at its tail, or out of it; `hit.sw` follows.
    fn switch(&mut self, _who: usize, hit: &mut CharHit, on: bool) {
        hit.sw = on;
    }
    /// `ccCharHit::CollisionDetection` of the bodies (`mask2` 0): the
    /// list's copy made `hit`, then `hit.offset` the push out of the
    /// others ([`crate::world::char_push`]); true when one was touched.
    fn collide(&mut self, _who: usize, hit: &mut CharHit) -> bool {
        hit.offset = [0; 4];
        false
    }
    /// The list's copy of `who`'s body made `hit` (its owner moved it).
    fn sync(&mut self, _who: usize, _hit: &CharHit) {}
    /// `ccBoss::Move`'s `CollisionDetection` of the boss `who`'s own body
    /// at `pos`: the push out of whatever it overlaps.
    fn push(&mut self, _who: usize, _pos: V4) -> Option<V4> {
        None
    }
    /// `ccLandHitCheck(pos, 0x20000000)`: the ground's height under `pos`.
    fn land(&mut self, _pos: V4) -> F {
        0
    }
    /// `ccHitCheckLM(sp, ep, mask)` on the land: where the segment first
    /// meets it (Macha's lasers). None without land.
    fn line(&mut self, _sp: V4, _ep: V4, _mask: u32) -> Option<V4> {
        None
    }
    /// The world place of node `name` of character `who`'s body as it was
    /// last drawn (`GetSubstAdrsF`'s matrix); None without one.
    fn node(&mut self, _who: usize, _name: &str) -> Option<V4> {
        None
    }
    /// The entries `names` of `clip` posed at `time` (`posed` the pose's)
    /// on `who`'s body where it was last drawn: each one's place and own
    /// matrix, None where the clip has none. False, `out` untouched, when
    /// the field holds no body to pose.
    fn clip_entries(
        &mut self,
        _who: usize,
        _clip: &str,
        _time: [u32; 2],
        _names: &[&str],
        _out: &mut [Option<(V4, geom::M4)>],
    ) -> bool {
        false
    }
    /// `ccChar.dirc` of character `who` as the field keeps it.
    fn dirc(&mut self, _who: usize) -> Option<V4> {
        None
    }
}

/// No field: a switch only sets `sw`, nothing is ever touched, the ground
/// is at 0 and no body is posed.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct NoField;

impl Field for NoField {}

/// camera.cpp as a boss reaches it: `cameraList` and `camID` (every
/// `changeCamera`, `cameraGet/Set*` and `activeCamPtr` of the rules, at
/// their call), the shake (`cameraShake`) and `cameraControlType`
/// (`ccBossCam::Pad_Control`'s). The field's own, taken for the boss's
/// task and its affects (as its `ccRand` is) and put back after.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Cams {
    pub list: CamList,
    pub shake: Shake,
    pub scheme: Scheme,
}

impl Cams {
    /// Zeroed cameras on camera 1 of `volume`, a free shake, scheme A-1,
    /// the pad at rest (a test's).
    pub fn at_rest(volume: piney_data::volume::Volume) -> Cams {
        Cams { list: CamList::new(volume, crate::camera::Cam::default()), scheme: Scheme::new(0), ..Cams::default() }
    }
}

/// `WORLD_MAN.eventmap` as an `EVENTAREAB8` for Kyvia's rules: `IsMove()`,
/// `discPrevPos` (+0xca0), `DMY_marker01`'s place in its file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DiscView {
    pub moving: bool,
    /// On Japan's Vol. 2 the path's own point now, from the marker.
    pub prev_pos: V4,
    pub marker: V4,
    /// The effect manager's blur colour (`ccBossBlur` +0x1c) as the boss's
    /// task starts, and `scFadeDef`'s four elements (`CheckFade`, the free
    /// one `EntryFlash3` takes): the fourth fight reads both.
    pub blur_abgr: u32,
    pub blur_scale: F,
    /// The blur's `m_exit` (+0x28) as the boss's task starts (Macha's
    /// `Transfer` waits on it).
    pub blur_exit: u32,
    pub fades: [FadeView; 4],
}

/// A `ccScFadeElement`'s `status`, `cnt` and `tcnt` (main fade.cpp).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct FadeView {
    pub status: i16,
    pub cnt: i16,
    pub tcnt: i16,
}

impl<'a> Cx<'a> {
    /// `EntryAfterImage(&params)` under the blend every boss starts with.
    pub fn after_image(&mut self, params: AfterImageParams) {
        self.out(Out::AfterImage { params, blend: AfterImageParams::ADDED });
    }

    fn out(&mut self, o: impl Into<Out>) {
        let o = o.into();
        if matches!(o, Out::Se3d { .. } | Out::Se3dNote { .. } | Out::SeLoop { op: LoopOp::On(_), .. }) {
            let ear = self.cams_ref().ear();
            self.out.push(Out::Ear(ear));
        }
        self.out.push(o);
    }

    /// The boss's looping sound effect `se`, its id kept by its character.
    fn se_loop(&mut self, se: i32, op: LoopOp) {
        let keeper = self.me;
        self.out(Out::SeLoop { se, keeper, op });
    }

    /// camera.cpp ([`BossEnv::cams`]), held for the call.
    fn camera(&self) -> RefMut<'a, Cams> {
        self.actx.boss.expect("a boss's context").cams.borrow_mut()
    }

    /// The cameras (`cameraList`, `camID`) for the call.
    fn cams(&self) -> RefMut<'a, CamList> {
        RefMut::map(self.camera(), |c| &mut c.list)
    }

    fn cams_ref(&self) -> Ref<'a, CamList> {
        Ref::map(self.actx.boss.expect("a boss's context").cams.borrow(), |c| &c.list)
    }

    /// `checkCameraShakeRange(pos)` (main 0x00162f10) by the cameras as
    /// they stand.
    fn in_shake_range(&self, pos: V4) -> bool {
        crate::camera::shake_range(&self.cams_ref(), self.world.frame, pos)
    }

    /// `if (checkCameraShakeRange(pos)) cameraShake(s[0], s[1], s[2],
    /// s[3])` (main 0x00162f10, 0x00162cd0): the range by the cameras as
    /// they stand, the shake's `rand()` at the call.
    fn camera_shake(&mut self, pos: V4, s: [i32; 4]) {
        let mut c = self.camera();
        if crate::camera::shake_range(&c.list, self.world.frame, pos) {
            let rand = &mut *self.rand;
            c.shake.shake(s[0], s[1], s[2], s[3], &mut || rand.rand());
        }
    }

    fn pos(&self) -> V4 {
        self.scene.chars[self.me].pos
    }

    fn se3d(&mut self, se: i32) {
        let pos = self.pos();
        self.out(Out::Se3d { se, pos });
    }

    /// `ccCheckTarget(c)`: on a command list.
    fn valid(&self, c: Option<usize>) -> bool {
        c.is_some_and(|c| self.scene.listed(c))
    }

    fn dead(&self, c: usize) -> bool {
        self.scene.chars[c].cond[cond::DEAD] != 0
    }

    /// `ccGetBossParam(row)`, as strong as a rule has the boss.
    pub(crate) fn boss_row(&self, row: usize) -> Option<FoeRow> {
        Some(self.scene.bosses.of_row(self.t.bosses.get(row)?.clone()))
    }

    /// `bossTbl[row].maxPP`, as large as a rule has it; 0 for a row there is
    /// not.
    pub(crate) fn boss_max_pp(&self, row: usize) -> i16 {
        self.t.bosses.get(row).map_or(0, |r| self.scene.bosses.of_protect(r.max_pp))
    }

    /// The HP a boss's class gives it, by a number of its own.
    pub(crate) fn boss_hp(&self, hp: i16) -> i16 {
        self.scene.bosses.of_hp(hp)
    }

    /// The disc's volume.
    fn volume(&self) -> piney_data::volume::Volume {
        self.actx.volume
    }

    fn annihilated(&self) -> bool {
        self.party.annihilated(self.scene)
    }

    /// `c->EntryAffect(this, kind, p0, 0, 0)`.
    /// A broken protect's count (`ppCount`) on a frame, when it runs.
    fn pp_count_tick(&mut self) {
        if let Some(p) = self.scene.param_mut(self.me)
            && p.pp_count > 0
        {
            p.pp_count += 1;
        }
    }

    /// Japan's Vol. 1.
    fn first(&self) -> bool {
        self.volume().first()
    }

    /// Japan's Vols. 1 and 2.
    fn early(&self) -> bool {
        self.volume().early()
    }

    /// `ccMenu`'s cursor off (or back on); Japan's first two leave it.
    fn cursor(&mut self, on: bool) {
        if !self.early() {
            self.out(Out::CursorOff(on));
        }
    }

    /// The cinema's bars on over skill `n`'s name, and off. Japan's first
    /// two have no cinema.
    fn cinema(&mut self, n: i32) {
        if !self.early() {
            self.out(Out::Cinema(Some(n)));
        }
    }

    fn cinema_off(&mut self) {
        if !self.early() {
            self.out(Out::Cinema(None));
        }
    }

    /// A drained boss: a tenth of `mhp` left to it, its protect gone.
    fn drain_boss(&mut self, mhp: i16) {
        let v = (i32::from(mhp) / 10) as i16;
        let ch = &mut self.scene.chars[self.me];
        ch.hp = v;
        ch.max_hp = v;
        if let Some(p) = self.scene.param_mut(self.me) {
            p.pp = -1;
            p.pp_count = 0;
        }
    }

    /// `ccCheckTarget(t)` and not dead.
    fn target_ok(&self, t: Option<usize>) -> bool {
        self.valid(t) && t.is_some_and(|t| !self.dead(t))
    }

    fn affect(&mut self, on: usize, kind: i16, p0: i16) {
        let me = self.me;
        let mut ev = Events::new();
        affect::entry_affect(
            self.t,
            self.scene,
            self.actx,
            on,
            affect::Affect { by: Some(me), kind, p: [p0, 0, 0] },
            self.rand,
            &mut ev,
        );
        self.ev.extend(ev);
    }
}

/// The `bossTbl` rows the fight `bossFunc[code]` starts reads, its def's
/// [`BossDef::rows`]: none for a code with no fight (8-11).
pub fn fight_rows(code: i32) -> &'static [usize] {
    BossDef::of(code).map_or(&[], |d| d.rows)
}

/// `cam->QuakeCam(q)` (0x0045ff80) on a boss camera as a part holds it
/// (a gomora's `DammyBossCam`): the three `ccRandF` drawn whatever.
pub(crate) fn quake_on(cam: &mut Option<cam::BossCam>, cx: &mut Cx, q: [F; 3]) {
    let v = std::array::from_fn(|k| rand_f(cx.cc, q[k]));
    if let Some(c) = cam.as_mut() {
        c.quake(v);
    }
}

fn w2p(cx: &Cx, v: V4) -> V4 {
    cx.world.frame.w2p(v)
}

fn p2w(cx: &Cx, v: V4) -> V4 {
    cx.world.frame.p2w(v)
}

/// The square root `ccGetDist` and `_ccBossSkillDamage` take: newlib's
/// `sqrtf` on Infection and Mutation, the FPU's `sqrt.s` (truncating)
/// inline on Outbreak and Quarantine (OUT main 0x001e6ec0).
fn sqrt_of(cx: &Cx, v: F) -> F {
    geom::sqrt_on(cx.actx.volume, v)
}

/// `ccGetDist(a, b)` as the volume's main has it: its square root is
/// [`sqrt_of`]'s.
fn dist(cx: &Cx, a: V4, b: V4) -> F {
    geom::get_dist(cx.actx.volume, a, b)
}

/// An `Affect`'s heal (7, 9): `hp + p0`, no more than `mhp`. Every class
/// adds in `int` but keeps the sum in a `short` before the clamp (`addu`,
/// then a sign extension from bit 15: INF 0x0045c9f0, QUA 0x003b2f40), so
/// it wraps as an `i16`.
pub(crate) fn heal_hp(hp: i16, p0: i16, mhp: i16) -> i16 {
    hp.wrapping_add(p0).min(mhp)
}

/// An `Affect`'s hit (1, 3): `hp - p0` kept in a `short` as the heal is;
/// under `cheatHP` (`cheat`, its divisor: 10, or the Killer Eye's and the
/// seeds' 5) `hp - p0 / cheat`, never below half of `mhp`.
pub(crate) fn hit_hp(hp: i16, p0: i16, cheat: Option<i16>, mhp: i16) -> i16 {
    match cheat {
        Some(by) => hp.wrapping_sub(p0 / by).max(mhp / 2),
        None => hp.wrapping_sub(p0),
    }
}

impl Boss {
    /// A boss of `def` with these `ccBoss` members and its systems as its
    /// class's constructor starts them, nothing shown yet.
    pub fn build(def: &'static BossDef, base: BossBase) -> Boss {
        Boss { def, base, systems: Systems::of(def.systems), output: Output::default() }
    }
}

impl BossBase {
    // --- the frame ----------------------------------------------------------------------

    /// `ccChar::CalcReal(0)` (gcmn 0x0056ba30) on the boss: what it raises
    /// on itself (the protect's return and its picture, the condition
    /// effect) named by its index. The ticks it enters on itself
    /// (`EntryAffect(this, this, 9 | 3 | 10 | 4)`) are queued for its
    /// `Affect`, which runs them at the start of its next task.
    pub(crate) fn calc_real(&mut self, cx: &mut Cx) {
        let me = cx.me;
        let mut ev = Events::new();
        // On the block its `param` points at (Gorre's, for a brother after
        // the drain's 21).
        let (t, env) = (cx.t, cx.env);
        cx.scene.lend(me, |ch| chara::calc_real(t, ch, 0, env, &mut ev));
        for mut e in ev {
            e.map_who(|w| if w == Who::Me { Who::Char(me) } else { w });
            match e {
                Event::Affect { on: Who::Char(c), kind, p, .. } if c == me => self.queued.push((kind, p, Some(me))),
                e => cx.ev.push(e),
            }
        }
    }

    // --- the camera (`bossCam`) ------------------------------------------------------------

    /// `InitBossCamera(z, y)` (INF gcmn 0x0045e750), from the class's
    /// constructor: the old camera deleted (`~ccBossCam`: `changeCamera(1)`),
    /// a new `ccBossCam` over the player (`plw+0x20`, `tempChar`) at
    /// transfer (0, y, z, 1) on camera 2, `bossCamSW` set.
    pub(crate) fn init_boss_camera(&mut self, cx: &mut Cx, z: F, y: F) {
        if self.cam.take().is_some() {
            cx.cams().change(CamId::Field);
        }
        let player = cx.world.player.map_or(VF0, |p| cx.scene.chars[p].pos);
        let mut c = cx.camera();
        let scheme = c.scheme;
        self.cam = Some(cam::BossCam::new(&mut c.list, scheme, [0, y, z, ONE], player));
        self.cam_sw = true;
    }

    /// `if (bossCam && bossCamSW) bossCam->CamMain()` (ccBoss::Main, INF
    /// gcmn 0x0045c52c): the eye over the player, the boss's `pos` (`PView`)
    /// ahead, set on camera 2.
    pub(crate) fn cam_main(&mut self, cx: &mut Cx) {
        let (Some(c), true, Some(p)) = (self.cam.as_mut(), self.cam_sw, cx.world.player) else { return };
        let (player, at) = (cx.scene.chars[p].pos, cx.scene.chars[cx.me].pos);
        let heading = c.heading(player, at, |p| w2p(cx, p));
        let mut k = cx.camera();
        let scheme = k.scheme;
        c.cam_main(&mut k.list, scheme, &cx.env.pad, player, at, heading);
    }

    /// `bossCam->SetMode(mode, 0, 0, 0)` (MUT gcmn 0x00475ae0).
    pub(crate) fn cam_mode(&mut self, cx: &mut Cx, mode: i32) {
        if let Some(c) = self.cam.as_mut() {
            c.set_mode(mode, &mut cx.cams());
        }
    }

    /// `bossCam->SetMode(mode, range, 0, 0)`: modes 3 and 4 with a range.
    pub(crate) fn cam_mode_range(&mut self, cx: &mut Cx, mode: i32, range: F) {
        if let Some(c) = self.cam.as_mut() {
            c.set_mode_range(mode, range, &mut cx.cams());
        }
    }

    /// `bossCam->SetFreeCamPosView(pos, view)` (MUT 0x00475c90).
    pub(crate) fn cam_pos_view(&mut self, pos: V4, view: V4) {
        if let Some(c) = self.cam.as_mut() {
            c.free_cam_pos_view(pos, view);
        }
    }

    /// The camera free (mode 5) at `pos`, looking at `view`.
    pub(crate) fn free_cam(&mut self, cx: &mut Cx, pos: V4, view: V4) {
        self.cam_mode(cx, 5);
        self.cam_pos_view(pos, view);
    }

    /// The camera free looking at `vp`, its eye `off` from it turned by
    /// `Rz(-pi/2)`, then `d`'s x, y and z turns (Macha's action cameras).
    pub(crate) fn free_cam_from(&mut self, cx: &mut Cx, vp: V4, d: V4, off: V4) {
        let m = geom::rot_matrix_z(&geom::UNIT, NEG_HALF_PI);
        let m = geom::rot_matrix_z(&geom::rot_matrix_y(&geom::rot_matrix_x(&m, d[0]), d[1]), d[2]);
        let eye = p2w(cx, geom::vadd(w2p(cx, vp), geom::apply(&m, off)));
        self.free_cam(cx, eye, vp);
    }

    /// `if (bossCam) bossCam->QuakeCam((q, q, q, 1))` (0x0045ff80): three
    /// `ccRandF(q)` for x, y and z.
    pub(crate) fn quake_cam(&mut self, cx: &mut Cx, q: F) {
        if self.cam.is_some() {
            self.quake_vec(cx, [q; 3]);
        }
    }

    /// `bossCam->QuakeCam(q)` (0x0045ff80) where the caller has no
    /// `if (bossCam)`: the three `ccRandF` drawn whatever.
    pub(crate) fn quake_vec(&mut self, cx: &mut Cx, q: [F; 3]) {
        quake_on(&mut self.cam, cx, q);
    }

    /// `QuakeCam` by `q` on each axis, with the boss's camera made.
    pub(crate) fn quake(&mut self, cx: &mut Cx, q: [F; 3]) {
        if self.cam.is_some() {
            self.quake_vec(cx, q);
        }
    }

    /// A write to `bossCam`'s members, with the camera made.
    pub(crate) fn with_cam(&mut self, f: impl FnOnce(&mut cam::BossCam)) {
        if let Some(c) = self.cam.as_mut() {
            f(c);
        }
    }

    /// `bossCam->CamPos` (+0x20) and `CamView` (+0x10).
    pub(crate) fn cam_eye(&self) -> V4 {
        self.cam.as_ref().map_or([0; 4], |c| c.pos)
    }

    pub(crate) fn cam_view(&self) -> V4 {
        self.cam.as_ref().map_or([0; 4], |c| c.view)
    }

    /// `bossCam->ResetFlg` (+0x04): 0 once a mode 3 or 4 move is done.
    pub(crate) fn cam_reset(&self) -> i32 {
        self.cam.as_ref().map_or(0, |c| c.reset)
    }

    /// `bossCam->CheckMoveCamera()`.
    pub(crate) fn cam_moving(&self) -> bool {
        self.cam.as_ref().is_some_and(cam::BossCam::check_move_camera)
    }

    /// `OffBossCamera()` (0x0045ede0): while `bossCamSW`, camera 2's eye,
    /// view and turn to camera 1 (with a camera) and `changeCamera(1)`;
    /// then `bossCamSW` 0.
    pub(crate) fn off_boss_camera(&mut self, cx: &mut Cx) {
        if self.cam_sw {
            if self.cam.is_some() {
                cam::off_boss_camera(&mut cx.cams());
            } else {
                cx.cams().change(CamId::Field);
            }
        }
        self.cam_sw = false;
    }

    // --- actions --------------------------------------------------------------------------

    /// `ccBoss::ChangeAction(n, forbid, af)` (0x0045d310): `af` nonzero
    /// sets the act's animation.
    fn change_action(&mut self, cx: &mut Cx, n: i16, forbid: i16, af: bool) {
        let ok = match forbid {
            0 => self.act_forbid == 0,
            1 => {
                self.act_forbid = 0;
                true
            }
            2 | 3 => {
                self.act_forbid = forbid as i8;
                true
            }
            _ => false,
        };
        if !ok {
            return;
        }
        self.act_num = n;
        self.act_proccess = 0;
        self.act_count = 0;
        if af && let Some(Some(clip)) = usize::try_from(n).ok().and_then(|k| self.anm_tbl.get(k)) {
            self.anm.set(clip, cx.clips);
        }
        if self.epitaph == 0 && self.act_num == act::EPITAPH_NEUTRAL {
            self.epitaph = 1;
        }
    }

    fn set_pattern_tbl(&mut self, t: Tbl) {
        self.pat_tbl = t;
        self.pat_index = 0;
    }

    // --- targets ----------------------------------------------------------------------------

    /// `ccBoss::SelectTarget(type, radius)` (0x0045e070).
    fn select_target(&mut self, cx: &mut Cx, ty: i32, radius: F) -> Option<usize> {
        let me = cx.me;
        let pcs = cx.scene.pc_list.clone();
        if pcs.len() == 1 && cx.dead(pcs[0]) {
            self.target_dirc = self.dirc[2];
            self.move_dirc = self.dirc[2];
            return None;
        }
        match ty {
            0 => return search_near_person(cx.scene, &cx.world, cx.actx.volume, me, 3, 0, radius),
            1 => {
                let mut best = 0x0080_0000;
                let mut pick = None;
                let pp = cx.scene.chars[me].pos_p;
                for &c in &pcs {
                    if cx.dead(c) {
                        continue;
                    }
                    let d = dist(cx, pp, cx.scene.chars[c].pos_p);
                    if ee::lt(best, d) {
                        best = d;
                        pick = Some(c);
                    }
                }
                return pick;
            }
            _ => {}
        }
        // Japan's Vol. 1 has no 8 to 11: its 8, 9 and 10 are 12, 13, 14.
        let ty = if cx.first() && ty >= 8 { ty + 4 } else { ty };
        // Types 2-14 compare the members alive (jump table @2063, INF
        // gcmn 0x006aa3d0): `a0` the most, `v1` the least of HP (2, 3),
        // `real`'s physical attack (4, 5) and defence (6, 7), magic attack
        // (8, 9) and defence (10, 11); 12 the last with no condition, 13
        // the most conditions; 14 counts them as 13 does but against the
        // least's 32767, and never picks.
        let (mut hi, mut lo) = (i32::from(i16::MIN), i32::from(i16::MAX));
        let (mut a0, mut v1) = (None, None);
        for &c in &pcs {
            let ch = &cx.scene.chars[c];
            if ch.hp <= 0 {
                continue;
            }
            let real = cx.scene.real(c);
            let field = |k: usize| i32::from(real[k]);
            let conds = || {
                let v = &ch.cond.v;
                let slow = v[15] != 0 && ee::lt(ch.cond.speed_value, ONE);
                [v[8], v[9], v[10], v[11], v[13], v[14]].iter().filter(|&&x| x != 0).count() as i32 + i32::from(slow)
            };
            let (most, v) = match ty {
                2 => (true, i32::from(ch.hp)),
                3 => (false, i32::from(ch.hp)),
                4 => (true, field(crate::param::elm::P_ATK)),
                5 => (false, field(crate::param::elm::P_ATK)),
                6 => (true, field(crate::param::elm::P_DEF)),
                7 => (false, field(crate::param::elm::P_DEF)),
                8 => (true, field(crate::param::elm::M_ATK)),
                9 => (false, field(crate::param::elm::M_ATK)),
                10 => (true, field(crate::param::elm::M_DEF)),
                11 => (false, field(crate::param::elm::M_DEF)),
                12 => {
                    let v = &ch.cond.v;
                    if [v[8], v[9], v[10], v[11], v[13], v[14], v[15]].iter().all(|&x| x == 0) {
                        v1 = Some(c);
                    }
                    continue;
                }
                13 => (true, conds()),
                _ => continue,
            };
            if most && hi < v {
                hi = v;
                a0 = Some(c);
            } else if !most && v < lo {
                lo = v;
                v1 = Some(c);
            }
        }
        let pick = v1.or(a0)?;
        if !geom::eq(0, radius) {
            let p = w2p(cx, cx.scene.chars[me].pos);
            if !ee::le(dist(cx, p, cx.scene.chars[pick].pos_p), radius) {
                return None;
            }
        }
        Some(pick)
    }

    /// `targetChar = SelectTarget(ty, 999999)`.
    fn select(&mut self, cx: &mut Cx, ty: i32) -> Option<usize> {
        let t = self.select_target(cx, ty, FAR);
        cx.scene.chars[cx.me].target_char = t;
        t
    }

    /// `ccBoss::CalcTargetInfo` (0x0045ec60).
    fn calc_target_info(&mut self, cx: &mut Cx) {
        let me = cx.me;
        let Some(t) = cx.scene.chars[me].target_char.filter(|&t| cx.scene.listed(t)) else { return };
        self.target_pos_p = cx.scene.chars[t].pos_p;
        self.target_pos = cx.scene.chars[t].pos;
        let pp = cx.scene.chars[me].pos_p;
        self.target_dirc = get_dirc(pp, self.target_pos_p);
        self.target_dist = dist(cx, pp, self.target_pos_p);
    }

    /// `ccBoss::Draw` (INF gcmn 0x0045d4b0, QUA 0x00361040), every boss's:
    /// `transparency` is `setTransparency` times the active camera's fade
    /// at the boss's place (`transDist` is set on every boss), or as it is
    /// in the eye view; whether the clip is drawn (0.05 or more, or the
    /// camera inside it).
    pub(crate) fn draw(&mut self, cx: &Cx) -> bool {
        let me = cx.me;
        let pos = cx.scene.chars[me].pos;
        let (w, h) = (cx.scene.chars[me].base().width, cx.scene.chars[me].base().height);
        // ccGetCameraTransparency (main 0x001da8b0): the active camera's
        // eye and pitch, none in the eye view (`checkCameraType() == 1`),
        // the far end and fade `game.area` picks.
        let (kind, eye, deg1) = {
            let c = cx.cams_ref();
            (c.active().kind, c.active().pos, c.active().deg[1])
        };
        let (t, hide) = match kind {
            crate::camera::kind::EYE => (self.set_transparency, false),
            _ if self.trans_dist_off => (self.set_transparency, false),
            _ => {
                let mut hide = false;
                let at = w2p(cx, eye);
                let (far, fade) = if cx.env.area == 0 {
                    (geom::TOWN_FAR, geom::TOWN_FADE)
                } else {
                    (geom::AREA_FAR, geom::AREA_FADE)
                };
                let k = geom::camera_transparency(
                    cx.actx.volume,
                    w2p(cx, pos),
                    at,
                    deg1,
                    FadeBox { width: w, height: h, far, fade },
                    &mut hide,
                );
                (ee::mul(self.set_transparency, k), hide)
            }
        };
        self.transparency = t;
        self.drawn = hide || !ee::lt(t, 0x3d4c_cccd);
        self.drawn
    }

    /// `ccBoss::EraseCmndTarget` (0x0045df40): the boss "dead" to the
    /// party's targeting while it runs off or dashes.
    fn erase_cmnd_target(&mut self, cx: &mut Cx) {
        let me = cx.me;
        if cx.scene.chars[me].cond[cond::DEAD] == 0 && cx.scene.listed(me) {
            cx.scene.chars[me].cond[cond::DEAD] = 1;
            self.body_hit_on_erase = i32::from(self.body_hit_sw);
            self.body_hit_sw = 0;
            self.erase_target = 1;
        }
    }

    /// `ccBoss::EntryCmndTarget` (0x0045dfc0).
    fn entry_cmnd_target(&mut self, cx: &mut Cx) {
        let me = cx.me;
        if self.exit == 0 && cx.scene.listed(me) {
            cx.scene.chars[me].cond[cond::DEAD] = 0;
            if self.body_hit_on_erase != 0 {
                self.body_hit_sw = 1;
                self.body_hit_on_erase = 0;
            }
            self.erase_target = 0;
        }
    }

    /// `ccBoss::BeginStageEffect(rgba, t0, t1, t2)` (0x0045e8d0): the
    /// stage fader's element (the first, 0), or -1 without a fader.
    fn begin_stage_effect(&mut self, cx: &mut Cx, rgba: u32, t: [i32; 3]) -> i32 {
        if !self.use_stage_eff {
            return -1;
        }
        cx.out(Out::StageBegin { rgba, t });
        0
    }

    /// `ccBoss::EndStageEffect(id, rgba, t)` (0x0045e9b0), for an element
    /// 0-3 (the runtime checks it still runs).
    fn end_stage_effect(&mut self, cx: &mut Cx, id: i32, rgba: u32, t: i32) {
        if self.use_stage_eff && (0..4).contains(&id) {
            cx.out(Out::StageEnd { rgba, t });
        }
    }

    /// `ccBoss::LockPlayer(chatExcept)`: the menus' forbid is asked for,
    /// and set once no menu is open ([`Self::lock_party`]); Japan's Vol. 1
    /// sets it here.
    fn lock_player(&mut self, cx: &mut Cx, chat_except: bool) {
        self.menu_forbid = i32::from(cx.env.menu_forbid);
        self.lock_player = 1;
        if cx.first() {
            cx.out(Out::MenuForbid { on: true, chat_except });
        } else {
            self.reserve_forbid_menu = 1;
            self.reserve_forbid_chat_except = i32::from(chat_except);
        }
    }

    fn unlock_player(&mut self, cx: &mut Cx) {
        self.lock_player = 0;
        if cx.first() {
            cx.out(Out::MenuForbid { on: false, chat_except: false });
        } else {
            self.reserve_forbid_menu = -1;
        }
    }

    fn spd_up(&mut self, ms: F, rate: F) {
        if ee::lt(self.move_spd, ms) {
            self.move_spd = ee::add(self.move_spd, rate);
            if !ee::lt(self.move_spd, ms) {
                self.move_spd = ms;
            }
        }
    }

    fn spd_down(&mut self, ms: F, rate: F) {
        if !ee::le(self.move_spd, ms) {
            self.move_spd = ee::sub(self.move_spd, rate);
            if ee::le(self.move_spd, ms) {
                self.move_spd = ms;
            }
        }
    }

    fn set_dirc(&mut self, to: F) {
        self.dirc[2] = geom::set_dirc(self.dirc[2], to, 256);
    }

    // --- the damage ---------------------------------------------------------------------------

    /// The `bossSkillTbl` row of America's number `i`: Japan's Vol. 2 keeps
    /// Cubia's six in rows of its own.
    fn skill(cx: &Cx, i: usize) -> SkillParam {
        let row = match i {
            32..=35 if cx.volume() == Volume::MutJp => i - 11,
            39 if cx.volume() == Volume::MutJp => 30,
            54 if cx.volume() == Volume::MutJp => 37,
            _ => i,
        };
        cx.t.boss_skills.get(row).cloned().unwrap_or_default()
    }

    /// `ccBossSkillDamage(this, target | pos, i)` (0x0045f8b0,
    /// 0x0045f9f0): targetable while it hits.
    fn skill_damage(&mut self, cx: &mut Cx, target: Option<usize>, pos: Option<V4>, i: usize) -> i32 {
        let erased = self.erase_target;
        self.entry_cmnd_target(cx);
        let sk = Self::skill(cx, i);
        let n = match pos {
            Some(p) => self.damage_at(cx, p, &sk),
            None => self.damage_on(cx, target, &sk),
        };
        if erased != 0 {
            self.erase_cmnd_target(cx);
        }
        n
    }

    /// `ccBossSkillDamage(this, pos, &sk)` (MUT gcmn 0x00475140): as
    /// [`Boss::skill_damage`] at a place with a skill of the boss's own.
    fn skill_damage_with(&mut self, cx: &mut Cx, pos: V4, sk: &SkillParam) -> i32 {
        let erased = self.erase_target;
        self.entry_cmnd_target(cx);
        let n = self.damage_at(cx, pos, sk);
        if erased != 0 {
            self.erase_cmnd_target(cx);
        }
        n
    }

    fn hit(&mut self, cx: &mut Cx, m: usize, sk: &SkillParam, half: bool) {
        let me = cx.me;
        let att = cx.scene.lend(me, |c| c.clone());
        let listed = true;
        let (t, env) = (cx.t, cx.env);
        let (rand, ev) = (&mut *cx.rand, &mut cx.ev);
        let sw = damage::Swing::new(sk, ONE, Roll::Draw, listed);
        let d = cx.scene.lend(m, |tgt| damage::calc_battle_damage(t, &att, tgt, sw, rand, env, ev));
        let mut dmg = d.dmg as i16;
        if half {
            dmg = ee::to_int(ee::mul(ee::from_int(i32::from(dmg)), HALF)) as i16;
        }
        cx.affect(m, 1, dmg);
    }

    fn in_range(cx: &Cx, m: usize, c: V4, range: F) -> bool {
        let p = cx.scene.chars[m].pos_p;
        let v = [ee::sub(p[0], c[0]), ee::sub(p[1], c[1]), 0, ONE];
        let dd = geom::dot(v, v);
        let d = ee::sub(sqrt_of(cx, dd), cx.scene.chars[m].base().width);
        ee::le(d, range)
    }

    /// `_ccBossSkillDamage(this, target, sk)` (0x0045f0e0).
    fn damage_on(&mut self, cx: &mut Cx, target: Option<usize>, sk: &SkillParam) -> i32 {
        let me = cx.me;
        if !cx.scene.listed(me) || cx.scene.chars[me].cond[cond::DEAD] != 0 {
            return 0;
        }
        let half = sk.ty & 0x8000 != 0;
        let range = sk.target_range;
        if !ee::lt(range, 0) && (!cx.valid(target) || target.is_some_and(|t| cx.dead(t))) {
            return 0;
        }
        let mut n = 0;
        if !ee::le(range, 0) {
            let Some(t) = target else { return 0 };
            let c = cx.scene.chars[t].pos_p;
            for m in cx.party.members.into_iter().flatten() {
                if cx.valid(Some(m)) && !cx.dead(m) && Self::in_range(cx, m, c, range) {
                    self.hit(cx, m, sk, half && Some(m) != target);
                    n += 1;
                }
            }
        } else if ee::lt(range, 0) {
            for m in cx.party.members.into_iter().flatten() {
                if cx.valid(Some(m)) && !cx.dead(m) {
                    self.hit(cx, m, sk, false);
                    n += 1;
                }
            }
        } else if let Some(t) = target {
            self.hit(cx, t, sk, false);
            n = 1;
        }
        n
    }

    /// `_ccBossSkillDamage(this, pos, sk)` (0x0045f470).
    fn damage_at(&mut self, cx: &mut Cx, pos: V4, sk: &SkillParam) -> i32 {
        let me = cx.me;
        if !cx.scene.listed(me) {
            return 0;
        }
        let half = sk.ty & 0x8000 != 0;
        let range = sk.target_range;
        let c = if sk.ty & 0x2000 != 0 { cx.scene.chars[me].pos_p } else { w2p(cx, pos) };
        let mut n = 0;
        if !ee::le(range, 0) {
            for m in cx.party.members.into_iter().flatten() {
                if cx.valid(Some(m)) && !cx.dead(m) && Self::in_range(cx, m, c, range) {
                    self.hit(cx, m, sk, half);
                    n += 1;
                }
            }
        } else if ee::lt(range, 0) {
            for m in cx.party.members.into_iter().flatten() {
                if cx.valid(Some(m)) && !cx.dead(m) {
                    self.hit(cx, m, sk, false);
                    n += 1;
                }
            }
        }
        n
    }

    // --- Think ------------------------------------------------------------------------------

    /// The wait of `OnThinkNeutral` and `OnThinkEpitaphNeutral`: true when
    /// it is over.
    fn wait_over(&mut self, cx: &Cx) -> bool {
        if self.stop_time > 0 {
            let c = self.stop_counter;
            self.stop_counter = c + 1;
            if self.stop_time < c {
                self.stop_time = 0;
                return true;
            }
            return false;
        }
        match self.stop_time {
            -1 => false,
            -2 => {
                if cx.scene.chars[cx.me].skill_id != 0 {
                    return false;
                }
                self.stop_time = 0;
                true
            }
            _ => true,
        }
    }

    // --- attacks -------------------------------------------------------------------------------

    /// An effect with its class's rules made in the first free slot, and
    /// shown at `pos`.
    fn make_fx(&mut self, cx: &mut Cx, kind: EffKind, fx: impl Into<Fx>, pos: V4, dirc: V4) -> i32 {
        let id = self.effects.create(kind);
        if let Some(e) = usize::try_from(id).ok().and_then(|k| self.effects.slots.get_mut(k)).and_then(|s| s.as_mut()) {
            e.fx = Some(fx.into());
        }
        cx.out(Out::Effect { id, kind, pos, dirc });
        id
    }

    /// `ccBossEffManager::Draw`'s pass: each enabled effect's `Draw` in
    /// slot order, a disabled one freed. An effect with its class's rules
    /// runs `draw` (taken out of its slot meanwhile, so the `Draw` reaches
    /// the manager, and an effect it makes in a later slot is reached in
    /// the same pass); the others keep their lives ([`Eff::draw`]).
    fn effect_pass(&mut self, mode: PassMode, mut draw: impl FnMut(&mut BossBase, usize, EffKind, &mut Fx) -> bool) {
        for k in 0..self.effects.slots.len() {
            let Some(e) = self.effects.slots[k].as_mut() else { continue };
            if !e.enabled {
                self.effects.slots[k] = None;
                continue;
            }
            let Some(mut fx) = e.fx.take() else {
                e.draw();
                continue;
            };
            let kind = e.kind;
            let alive = draw(self, k, kind, &mut fx);
            if let Some(e) = self.effects.slots[k].as_mut() {
                e.fx = Some(fx);
                match mode {
                    PassMode::Set => e.enabled = alive,
                    PassMode::ClearOnly => e.enabled &= alive,
                }
            }
        }
    }

    fn effect(&mut self, cx: &mut Cx, kind: EffKind) -> i32 {
        let pos = cx.pos();
        let dirc = self.dirc;
        self.effect_at(cx, kind, pos, dirc)
    }

    fn effect_at(&mut self, cx: &mut Cx, kind: EffKind, pos: V4, dirc: V4) -> i32 {
        let id = self.effects.create(kind);
        cx.out(Out::Effect { id, kind, pos, dirc });
        id
    }

    // --- Action ---------------------------------------------------------------------------------

    /// `ccBoss::CalcEffectCameraPos(p, d, out)` (OUT gcmn 0x0046ffb0): `d`
    /// from `p` along the way from it to the centre.
    fn calc_effect_camera_pos(&self, cx: &Cx, p: V4, d: F) -> V4 {
        let pp = w2p(cx, p);
        let r = get_dirc(pp, self.center_pos_p);
        let m = geom::rot_matrix_z(&geom::rot_matrix_z(&geom::UNIT, NEG_HALF_PI), r);
        let v = geom::apply(&m, [d, 0, 0, ONE]);
        p2w(cx, geom::vadd(pp, v))
    }

    /// `ccBoss::BeginDeadEffect(dist, height)` (0x0045ee90): the camera
    /// behind the boss, the party held, the music out, the effect.
    fn begin_dead_effect(&mut self, cx: &mut Cx, dist: F, height: F) -> i32 {
        let me = cx.me;
        let m = geom::rot_matrix_z(&geom::rot_matrix_z(&geom::UNIT, self.dirc[2]), NEG_HALF_PI);
        let v = geom::apply(&m, [dist, 0, height, ONE]);
        let eye = p2w(cx, geom::vadd(cx.scene.chars[me].pos_p, v));
        let id = i32::from(cx.scene.chars[me].id());
        let view = cx.pos();
        // Camera 1 takes the boss camera's place, then camera 3 behind the
        // boss looking at it (0x0045ef34-0x0045efe0).
        self.off_boss_camera(cx);
        let mut cams = cx.cams();
        cams.change(CamId::Event);
        let e = cams.cam_mut(CamId::Event);
        e.pos = eye;
        e.view = view;
        drop(cams);
        if !(7..10).contains(&id) {
            cx.out(Out::MusicFade { t: 30 });
        }
        self.lock_player(cx, false);
        self.effect(cx, EffKind::Dead)
    }

    // --- Affect ----------------------------------------------------------------------------------

    /// `ccBoss::Affect` (0x0045c730).
    fn base_affect(&mut self, cx: &mut Cx) {
        self.base_affect_with(cx, &mut |b, cx, n, forbid, af| b.change_action(cx, n, forbid, af));
    }

    /// `ccBoss::Affect` with the class's `ChangeAction` (`ca`), which it
    /// calls through the vtable. On Japan's Vol. 1 there is no 21: a drain
    /// (13) takes the HP and the protect itself; and a hit counts whatever
    /// became of the party.
    pub(crate) fn base_affect_with(&mut self, cx: &mut Cx, ca: &mut dyn FnMut(&mut BossBase, &mut Cx, i16, i16, bool)) {
        let me = cx.me;
        let (t, p0, person) = {
            let a = &cx.scene.chars[me].affect;
            (a.ty, a.param[0], a.person)
        };
        let first = cx.first();
        if (first || t != 21) && (self.act_forbid == 2 || self.lock_player != 0) {
            return;
        }
        let hp = cx.scene.chars[me].hp;
        let mhp = cx.scene.chars[me].max_hp;
        match t {
            6 => self.stop = 0,
            5 => self.stop = 1,
            21 if !first => cx.drain_boss(mhp),
            13 => {
                ca(self, cx, act::EPITAPH, 2, true);
                cx.scene.chars[me].affect.ty = 0;
                if first {
                    cx.drain_boss(mhp);
                }
            }
            7 | 9 => {
                cx.out(Out::FlyFont { kind: 20, n: i32::from(p0) });
                cx.scene.chars[me].hp = heal_hp(hp, p0, mhp);
            }
            1 | 3 => {
                if !first && (cx.annihilated() || cx.game_over) {
                    return;
                }
                cx.out(Out::FlyFont { kind: 2, n: i32::from(p0) });
                if p0 < 0 {
                    return;
                }
                cx.out(Out::HitMark { by: person });
                // cheatHP: a tenth of the hit, never below half.
                let mut h = hit_hp(hp, p0, (self.cheat_hp != 0).then_some(10), mhp);
                if h <= 0 {
                    h = 0;
                    if !first {
                        cx.out(Out::ClearSpcCondition);
                    }
                    affect::clear_conditions(&mut cx.scene.chars[me]);
                    ca(self, cx, act::DEAD, 2, true);
                } else if t == 1 {
                    let n = if cx.env.count & 1 != 0 { act::DAMAGE0 } else { act::DAMAGE1 };
                    ca(self, cx, n, 0, true);
                }
                cx.scene.chars[me].hp = h;
            }
            _ => {}
        }
    }

    /// What affects asked for since the last frame.
    pub fn take_pending(&mut self) -> Vec<Out> {
        std::mem::take(&mut self.pending)
    }

    /// The blur's writes its affects asked since its last frame, out of
    /// [`Boss::pending`] (the manager's pass applies them before `Main`).
    pub fn take_blur(&mut self) -> Vec<blur::Set> {
        let mut sets = Vec::new();
        self.pending.retain(|o| match o {
            Out::Blur(s) => {
                sets.push(*s);
                false
            }
            _ => true,
        });
        sets
    }
}

/// What a boss's affect needs from outside the scene ([`AffectCtx::boss`]).
#[derive(Clone)]
pub struct BossEnv<'a> {
    pub t: &'a Tables,
    pub clips: &'a dyn Fn(&str) -> Option<(u32, bool)>,
    pub env: &'a Env,
    /// `compulsionGameOver`.
    pub game_over: bool,
    /// The fight's `ccRand`, for an Affect that draws it (Tarvos's blows'
    /// notes, a table its gauge brings). The boss's task borrows the same
    /// cell for its frame.
    pub cc: &'a RefCell<crate::rand::Genrand>,
    /// camera.cpp ([`Cams`]): the boss's task and every `Affect`
    /// (`bossAffectFunc`, at the hit) call it (Gorre's brothers' reports
    /// end in `OffBossCamera`).
    pub cams: &'a RefCell<Cams>,
}

/// `bossAffectFunc` (gcmn 0x0045f090) from `EntryAffect` on the boss
/// `on`: its `Affect` at once, what it asks kept in [`Boss::pending`].
/// Nothing without a [`BossEnv`] in the context.
pub fn entry(scene: &mut Scene, ctx: &AffectCtx, on: usize, rng: &mut dyn Rng, ev: &mut Events) {
    let Some(benv) = ctx.boss else {
        let a = &scene.chars[on].affect;
        let q = (a.ty, a.param, a.person);
        let Some(b) = scene.chars[on].foe_state_mut().and_then(|f| f.boss.as_mut()) else { return };
        b.base.queued.push(q);
        // Every class's Affect takes a drain (13) at once unless held, and
        // leaves the type 0; kept at 13 until the boss's frame, it would
        // stop the drain menu's 21 (the world paused) at `EntryAffect`.
        if q.0 == 13 && b.base.act_forbid != 2 && b.base.lock_player == 0 {
            scene.chars[on].affect.ty = 0;
        }
        return;
    };
    let Some(mut boss) = scene.chars[on].foe_state_mut().and_then(|f| f.boss.take()) else { return };
    let mut cc = benv.cc.borrow_mut();
    let mut cx = Cx {
        t: benv.t,
        scene: &mut *scene,
        party: ctx.party,
        world: World::default(),
        env: benv.env,
        actx: ctx,
        rand: rng,
        cc: &mut *cc,
        clips: benv.clips,
        field: &mut NoField,
        game_over: benv.game_over,
        disc: DiscView::default(),
        gen_alive: &|_| true,
        me: on,
        out: Vec::new(),
        ev: Events::new(),
    };
    boss.affect(&mut cx);
    let (out, e) = (cx.out, cx.ev);
    boss.base.pending.extend(out);
    ev.extend(e);
    if let Some(f) = scene.chars[on].foe_state_mut() {
        f.boss = Some(boss);
    }
}

/// The affects [`entry`] queued, each put back in the boss's affect
/// fields and applied as `bossAffectFunc` would have: the port's stand-in
/// for the game's immediate call from inside Kite's and the members'
/// frames, run first thing in the boss's task of the same frame.
pub fn apply_queued(scene: &mut Scene, ctx: &AffectCtx, on: usize, rng: &mut dyn Rng, ev: &mut Events) {
    let q = match scene.chars[on].foe_state_mut().and_then(|f| f.boss.as_mut()) {
        Some(b) => std::mem::take(&mut b.base.queued),
        None => return,
    };
    for (ty, param, person) in q {
        let a = &mut scene.chars[on].affect;
        a.ty = ty;
        a.param = param;
        a.person = person;
        entry(scene, ctx, on, rng, ev);
    }
}

#[cfg(test)]
mod fight_rows_tests {
    use super::fight_rows;

    /// Each fight's rows are `bossTbl` rows, once each; codes 8-11 start
    /// nothing; Kyvia's fights take their level's core and gomoras.
    #[test]
    fn rows_of_each_fight() {
        let qua = piney_data::volume::Volume::Qua;
        if !piney_data::store::has_tables(qua) {
            return;
        }
        let tbl = piney_data::tables::battle::of(qua).bosses.len();
        for code in 0..16 {
            let rows = fight_rows(code);
            assert_eq!(rows.is_empty(), (8..12).contains(&code), "{code}");
            let mut once = rows.to_vec();
            once.sort_unstable();
            once.dedup();
            assert_eq!(once.len(), rows.len(), "{code}");
            assert!(rows.iter().all(|&r| r < tbl), "{code}");
        }
        assert_eq!(fight_rows(12), [12, 32, 33, 16, 17, 18, 19]);
        assert_eq!(fight_rows(15), [15, 38, 39, 28, 29, 30, 31]);
        assert_eq!(fight_rows(7), [7, 8, 9, 44, 48, 45, 46, 47]);
    }
}
