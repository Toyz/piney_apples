//! The boss's effects (gcmn bosseff.cpp): `ccBossEffManager`'s effects as
//! Skeith and Fidchell make them. `ccBossEffManager::Draw` (0x00461750, the
//! task `ccThBossEffect`, priority 66) runs its 1024 slots in order on the
//! effect layer, deleting a disabled one. Skeith's six: WaveShock 0x00478820,
//! MagicSquare 0x00478b10 (with Light 0x00466a30), ForceGenerator 0x004797e0,
//! AutoSamonRing 0x00479900, IceBreak 0x00479240 and Dead 0x004795d0, in
//! docs/engine/boss.md ("The effects' pictures"); Fidchell's spells are
//! [`fidchell`]. A photon's position is published as an anchor for
//! the generator that follows it.

pub mod corbenik;
pub mod fidchell;
pub mod gorre;
pub mod innis;
pub mod kyvia;
pub mod macha;
pub mod magus;
pub mod tarvos;

use crate::ee::{self, F, NEG_HALF_PI, NEG_PI, ONE, PI, V4, VF0, pi_limit};
use crate::effect::dust::Dust;
use std::collections::HashMap;

use piney_data::light::set_color;
use piney_data::names;
use piney_data::volume::Volume;
use piney_data::vu0;

use crate::draw::DrawRec;
use crate::eff::Eff;
use crate::effect::{Burst, EFFECT_LAYER, EffectCtrl};
use crate::files::ObjRef;
use crate::particle::{FfParam, GenParam, GenRef, Generator};
use crate::{Cx, Event, VecRef, effect::debris, element::drawelm};
use piney_battle::boss::{GenOp, GenRow};

/// The manager's slots.
pub const SLOTS: usize = 1024;

/// The files the boss effects draw from on `volume`: `xeffect` (the
/// WaveShock's animation), and on Quarantine Corbenik's (its effects'
/// clumps).
pub fn files(volume: Volume) -> &'static [&'static str] {
    match volume {
        Volume::Qua => &["xeffect", piney_battle::boss::corbenik::FILE],
        _ => &["xeffect"],
    }
}

/// The parameter rows the effects make their generators from (gcmn data),
/// named by Infection's addresses (the rows are the volume's own,
/// `tables::effect`).
pub mod va {
    /// `g_eruptionGenerator`, `g_eruptionForceField`.
    pub const ERUPTION: u32 = 0x005e_ea30;
    pub const ERUPTION_FF: u32 = 0x005e_ea70;
    /// `MagicSquareGenerator`, `MagicSquareForceField`.
    pub const MAGIC_SQUARE: u32 = 0x005e_ff60;
    pub const MAGIC_SQUARE_FF: u32 = 0x005f_0120;
    /// `g_energyOutGenerator`, `g_energyOutForceField`.
    pub const ENERGY_OUT: u32 = 0x005f_0580;
    pub const ENERGY_OUT_FF: u32 = 0x005f_05c0;
    /// `g_IceSmokeGenerator`, `g_IceSmokeForceField`.
    pub const ICE_SMOKE: u32 = 0x005f_02c0;
    pub const ICE_SMOKE_FF: u32 = 0x005f_0300;
    /// `BossDeadGenerator`, `BossDeadForceField`.
    pub const DEAD: u32 = 0x005e_eed0;
    pub const DEAD_FF: u32 = 0x005e_ef80;
    /// Innis's: `InisFieldGenerator`, `TornadoGenerator`,
    /// `BurstGenerator`, `MissileSmokeGenerator`, `BurstSmokeGenerator`
    /// and their force fields.
    pub const INIS_FIELD: u32 = 0x005e_eab0;
    pub const INIS_FIELD_FF: u32 = 0x005e_ebd0;
    pub const TORNADO: u32 = 0x005e_ec50;
    pub const TORNADO_FF: u32 = 0x005e_ec90;
    pub const BURST: u32 = 0x005e_ecf0;
    pub const BURST_FF: u32 = 0x005e_ee10;
    pub const MISSILE_SMOKE: u32 = 0x005e_f060;
    pub const MISSILE_SMOKE_FF: u32 = 0x005e_f6f0;
    pub const BURST_SMOKE: u32 = 0x005e_f9f0;
    pub const BURST_SMOKE_FF: u32 = 0x005e_fd00;
    /// Kyvia's: `KyviaGenerator`, `KyviaDmgGenerator`, `CoreGenerator`,
    /// `GomoraGenerator`, `GomoraAuraGenerator` and their force fields.
    pub const KYVIA: u32 = 0x005f_0db0;
    pub const KYVIA_FF: u32 = 0x005f_14e0;
    pub const KYVIA_DMG: u32 = 0x005f_13d0;
    pub const KYVIA_DMG_FF: u32 = 0x005f_1440;
    pub const CORE: u32 = 0x005f_0b30;
    pub const CORE_FF: u32 = 0x005f_0d30;
    pub const GOMORA: u32 = 0x005f_0620;
    pub const GOMORA_FF: u32 = 0x005f_07b0;
    pub const GOMORA_AURA: u32 = 0x005f_0910;
    pub const GOMORA_AURA_FF: u32 = 0x005f_0ad0;
    /// Magus's: `g_thunderGenerator`, `g_energyChargeGenerator`,
    /// `g_leafMarkerGen`, `g_leafDeadGen` and their force fields.
    pub const THUNDER: u32 = 0x005e_e9b0;
    pub const THUNDER_FF: u32 = 0x005e_e9f0;
    pub const CHARGE: u32 = 0x005f_0360;
    pub const CHARGE_FF: u32 = 0x005f_0480;
    pub const LEAF_MARKER: u32 = 0x005f_1880;
    pub const LEAF_MARKER_FF: u32 = 0x005f_18c0;
    pub const LEAF_DEAD: u32 = 0x005f_1920;
    pub const LEAF_DEAD_FF: u32 = 0x005f_1960;
    /// Tarvos's: `g_transEffGen`, `g_phantomGen` and their force fields.
    pub const TRANS_EFF: u32 = 0x005f_19a0;
    pub const TRANS_EFF_FF: u32 = 0x005f_19e0;
    pub const PHANTOM: u32 = 0x005f_1a00;
    pub const PHANTOM_FF: u32 = 0x005f_1a70;
    /// Corbenik's: `g_seedShotSmokeGen`, `g_rootDrainGen`,
    /// `g_transformGen`, `g_generateEyeGen` and their force fields.
    pub const SEED_SHOT: u32 = 0x005f_1a90;
    pub const SEED_SHOT_FF: u32 = 0x005f_1ad0;
    pub const ROOT_DRAIN: u32 = 0x005f_1b10;
    pub const ROOT_DRAIN_FF: u32 = 0x005f_1bc0;
    pub const TRANSFORM: u32 = 0x005f_1ca0;
    pub const TRANSFORM_FF: u32 = 0x005f_1ce0;
    pub const GENERATE_EYE: u32 = 0x005f_1d00;
    pub const GENERATE_EYE_FF: u32 = 0x005f_1d40;
    /// The tera laser's charge's and fall's rows, from Mutation on right
    /// after `g_generateEyeFF` (QUA 0x00515490, 0x005154d0, 0x005154f0,
    /// 0x00515530): keyed where they would follow it on Infection.
    pub const TERA_CHARGE: u32 = 0x005f_1d60;
    pub const TERA_CHARGE_FF: u32 = 0x005f_1da0;
    pub const TERA_FALL: u32 = 0x005f_1dc0;
    pub const TERA_FALL_FF: u32 = 0x005f_1e00;
}

/// A generator row of one of [`va`]'s tables: its address.
pub fn gen_row(table: u32, row: u32) -> u32 {
    table + 0x38 * row
}

/// A force field row of one of [`va`]'s tables: its address.
pub fn ff_row(table: u32, row: u32) -> u32 {
    table + 0x20 * row
}

/// How the code makes one generator of a boss's: its table's generator
/// and force field rows (by Infection's addresses), the row and the
/// force fields' rows, and what its maker sets after `new` (`distSW`,
/// a forced `gSync`, `pTexMod`; none: as the row has it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GenSpec {
    pub gens: u32,
    pub row: u32,
    pub ffs: u32,
    pub ff: &'static [u8],
    pub dist_sw: Option<bool>,
    pub g_sync: Option<bool>,
    pub tex: Option<i16>,
}

impl GenSpec {
    pub const fn new(gens: u32, row: u32, ffs: u32, ff: &'static [u8]) -> Self {
        GenSpec { gens, row, ffs, ff, dist_sw: None, g_sync: None, tex: None }
    }

    pub const fn dist_sw(self, on: bool) -> Self {
        GenSpec { dist_sw: Some(on), ..self }
    }

    pub const fn g_sync(self, on: Option<bool>) -> Self {
        GenSpec { g_sync: on, ..self }
    }

    pub const fn tex(self, tex: i16) -> Self {
        GenSpec { tex: Some(tex), ..self }
    }

    /// A fight's rows ([`GenRow`]), its tables' addresses by `tables`
    /// (generator rows, force field rows).
    pub fn of<T: Copy>(r: GenRow<T>, tables: impl Fn(T) -> (u32, u32)) -> Self {
        GenSpec {
            gens: tables(r.table).0,
            row: u32::from(r.row),
            ffs: tables(r.ff_table).1,
            ff: r.ff,
            dist_sw: Some(r.dist_sw),
            g_sync: r.g_sync,
            tex: r.tex,
        }
    }

    /// `new ccParticleGenerator(row, ff...)`, the row changed by `edit`
    /// first (the game writes some rows before it makes them), then the
    /// maker's settings.
    pub(crate) fn make(&self, cx: &mut Cx, t: &Tables, edit: impl FnOnce(&mut GenParam)) -> Option<Generator> {
        let ff = std::array::from_fn(|k| self.ff.get(k).map_or(0, |&f| ff_row(self.ffs, u32::from(f))));
        let mut g = t.generator_edited(cx, gen_row(self.gens, self.row), ff, edit)?;
        if let Some(on) = self.dist_sw {
            g.dist_sw = on;
        }
        if let Some(on) = self.g_sync {
            g.g_sync = on;
        }
        if let Some(tex) = self.tex {
            g.p_tex_mod = tex;
        }
        Some(g)
    }
}

/// The generators a fight keeps, by the key its rules give each (the
/// member that holds the pointer).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
#[serde(bound(serialize = "H: serde::Serialize + Eq + std::hash::Hash"))]
#[serde(bound(deserialize = "H: serde::Deserialize<'de> + Eq + std::hash::Hash"))]
pub struct KeptGens<H>(HashMap<H, GenRef>);

impl<H> Default for KeptGens<H> {
    fn default() -> Self {
        KeptGens(HashMap::new())
    }
}

impl<H: Copy + Eq + std::hash::Hash> KeptGens<H> {
    /// The generator started for `held`, kept (none: let run on its own).
    pub fn keep(&mut self, held: Option<H>, r: GenRef) {
        if let Some(h) = held {
            self.0.insert(h, r);
        }
    }

    /// The kept generator, while the particle system runs it.
    pub fn get_mut<'a>(&self, particles: &'a mut crate::particle::Particles, held: H) -> Option<&'a mut Generator> {
        self.0.get(&held).and_then(|&r| particles.get_mut(r))
    }

    /// What the fight does to one it keeps: `ParticleKill` (kept on), its
    /// `pauseFlag`, or let go.
    pub fn op(&mut self, cx: &mut Cx, held: H, op: GenOp) {
        match op {
            GenOp::Kill => {
                if let Some(&r) = self.0.get(&held) {
                    cx.particles.particle_kill(r);
                }
            }
            GenOp::Pause(on) => {
                if let Some(g) = self.get_mut(cx.particles, held) {
                    g.pause = on;
                }
            }
            GenOp::Forget => {
                self.0.remove(&held);
            }
        }
    }

    /// The keys whose generator the particle system still runs
    /// (`ccCheckParticleGenerator`); those it ended are let go.
    pub fn alive(&mut self, particles: &crate::particle::Particles) -> std::collections::HashSet<H> {
        self.0.retain(|_, r| particles.check(*r));
        self.0.keys().copied().collect()
    }
}

/// The rows of [`va`], and the volume (its square root and its float to
/// unsigned conversion differ).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Tables {
    gens: HashMap<u32, GenParam>,
    ffs: HashMap<u32, FfParam>,
    pub volume: Volume,
}

impl Tables {
    /// The volume's (`tables::effect`).
    pub fn read(volume: Volume) -> Tables {
        let t = piney_data::tables::effect::of(volume);
        let mut out = Tables { volume, ..Tables::default() };
        // Keyed by Infection's addresses (the rows' names in [`va`]).
        let mut gens = |key: u32, rows: &[piney_data::tables::types::ParticleGeneratorParam], at: u32| {
            for k in 0..rows.len() {
                out.gens.insert(key + 0x38 * k as u32, GenParam::other(rows, at, k));
            }
        };
        gens(va::ERUPTION, std::slice::from_ref(&t.boss_eruption), t.boss_eruption_va);
        gens(va::MAGIC_SQUARE, t.boss_magic_square, t.boss_magic_square_va);
        gens(va::ENERGY_OUT, std::slice::from_ref(&t.boss_energy_out), t.boss_energy_out_va);
        gens(va::ICE_SMOKE, std::slice::from_ref(&t.boss_ice_smoke), t.boss_ice_smoke_va);
        gens(va::DEAD, t.boss_dead, t.boss_dead_va);
        gens(va::INIS_FIELD, t.boss_inis_field, t.boss_inis_field_va);
        gens(va::TORNADO, t.boss_tornado, t.boss_tornado_va);
        gens(va::BURST, t.boss_burst, t.boss_burst_va);
        gens(va::MISSILE_SMOKE, t.boss_missile_smoke, t.boss_missile_smoke_va);
        gens(va::BURST_SMOKE, t.boss_burst_smoke, t.boss_burst_smoke_va);
        gens(va::KYVIA, t.boss_kyvia, t.boss_kyvia_va);
        gens(va::KYVIA_DMG, t.boss_kyvia_dmg, t.boss_kyvia_dmg_va);
        gens(va::CORE, t.boss_core, t.boss_core_va);
        gens(va::GOMORA, t.boss_gomora, t.boss_gomora_va);
        gens(va::GOMORA_AURA, t.boss_gomora_aura, t.boss_gomora_aura_va);
        gens(va::THUNDER, t.boss_thunder, t.boss_thunder_va);
        gens(va::CHARGE, t.boss_energy_charge, t.boss_energy_charge_va);
        gens(va::LEAF_MARKER, t.boss_leaf_marker, t.boss_leaf_marker_va);
        gens(va::LEAF_DEAD, t.boss_leaf_dead, t.boss_leaf_dead_va);
        gens(va::TRANS_EFF, t.boss_trans_eff, t.boss_trans_eff_va);
        gens(va::PHANTOM, t.boss_phantom, t.boss_phantom_va);
        gens(va::SEED_SHOT, t.boss_seed_shot, t.boss_seed_shot_va);
        gens(va::ROOT_DRAIN, t.boss_root_drain, t.boss_root_drain_va);
        gens(va::TRANSFORM, t.boss_transform, t.boss_transform_va);
        gens(va::GENERATE_EYE, t.boss_generate_eye, t.boss_generate_eye_va);
        gens(va::TERA_CHARGE, t.boss_tera_charge, t.boss_tera_charge_va);
        gens(va::TERA_FALL, t.boss_tera_fall, t.boss_tera_fall_va);
        let mut ffs = |key: u32, rows: &[piney_data::tables::types::ParticleForceFieldParam], at: u32| {
            for k in 0..rows.len() {
                out.ffs.insert(key + 0x20 * k as u32, FfParam::row(rows, at, k));
            }
        };
        ffs(va::ERUPTION_FF, t.boss_eruption_ff, t.boss_eruption_ff_va);
        ffs(va::MAGIC_SQUARE_FF, t.boss_magic_square_ff, t.boss_magic_square_ff_va);
        ffs(va::ENERGY_OUT_FF, t.boss_energy_out_ff, t.boss_energy_out_ff_va);
        ffs(va::ICE_SMOKE_FF, t.boss_ice_smoke_ff, t.boss_ice_smoke_ff_va);
        ffs(va::DEAD_FF, t.boss_dead_ff, t.boss_dead_ff_va);
        ffs(va::INIS_FIELD_FF, t.boss_inis_field_ff, t.boss_inis_field_ff_va);
        ffs(va::TORNADO_FF, t.boss_tornado_ff, t.boss_tornado_ff_va);
        ffs(va::BURST_FF, t.boss_burst_ff, t.boss_burst_ff_va);
        ffs(va::MISSILE_SMOKE_FF, t.boss_missile_smoke_ff, t.boss_missile_smoke_ff_va);
        ffs(va::BURST_SMOKE_FF, t.boss_burst_smoke_ff, t.boss_burst_smoke_ff_va);
        ffs(va::KYVIA_FF, t.boss_kyvia_ff, t.boss_kyvia_ff_va);
        ffs(va::KYVIA_DMG_FF, t.boss_kyvia_dmg_ff, t.boss_kyvia_dmg_ff_va);
        ffs(va::CORE_FF, t.boss_core_ff, t.boss_core_ff_va);
        ffs(va::GOMORA_FF, t.boss_gomora_ff, t.boss_gomora_ff_va);
        ffs(va::GOMORA_AURA_FF, t.boss_gomora_aura_ff, t.boss_gomora_aura_ff_va);
        ffs(va::THUNDER_FF, t.boss_thunder_ff, t.boss_thunder_ff_va);
        ffs(va::CHARGE_FF, t.boss_energy_charge_ff, t.boss_energy_charge_ff_va);
        ffs(va::LEAF_MARKER_FF, t.boss_leaf_marker_ff, t.boss_leaf_marker_ff_va);
        ffs(va::LEAF_DEAD_FF, t.boss_leaf_dead_ff, t.boss_leaf_dead_ff_va);
        ffs(va::TRANS_EFF_FF, t.boss_trans_eff_ff, t.boss_trans_eff_ff_va);
        ffs(va::PHANTOM_FF, t.boss_phantom_ff, t.boss_phantom_ff_va);
        ffs(va::SEED_SHOT_FF, t.boss_seed_shot_ff, t.boss_seed_shot_ff_va);
        ffs(va::ROOT_DRAIN_FF, t.boss_root_drain_ff, t.boss_root_drain_ff_va);
        ffs(va::TRANSFORM_FF, t.boss_transform_ff, t.boss_transform_ff_va);
        ffs(va::GENERATE_EYE_FF, t.boss_generate_eye_ff, t.boss_generate_eye_ff_va);
        ffs(va::TERA_CHARGE_FF, t.boss_tera_charge_ff, t.boss_tera_charge_ff_va);
        ffs(va::TERA_FALL_FF, t.boss_tera_fall_ff, t.boss_tera_fall_ff_va);
        out
    }

    /// `new ccParticleGenerator(param, f1, f2, f3, f4)` of the rows at
    /// these addresses (0: none).
    pub(crate) fn generator(&self, cx: &mut Cx, param: u32, ff: [u32; 4]) -> Option<Generator> {
        self.generator_edited(cx, param, ff, |_| {})
    }

    /// [`Tables::generator`] of the row as `edit` leaves it: the game
    /// writes a few rows just before it makes them (Kyvia's thunder).
    pub(crate) fn generator_edited(
        &self,
        cx: &mut Cx,
        param: u32,
        ff: [u32; 4],
        edit: impl FnOnce(&mut GenParam),
    ) -> Option<Generator> {
        let mut p = *self.gens.get(&param)?;
        edit(&mut p);
        let ff = ff.map(|a| self.ffs.get(&a).copied());
        Some(Generator::new(Some(p), ff, &cx.assets.particle.force_fields, &mut cx.particles.generator_serial))
    }
}

/// The boss effect manager's effects (`_g_bossEffManager`).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct BossEffects {
    pub slots: Vec<Option<Slot>>,
    /// The generators Kyvia's fight keeps, by the member that holds each.
    pub kyvia_kept: crate::boss::kyvia::Kept,
    /// Those Magus's leaves keep.
    pub magus_kept: crate::boss::magus::Kept,
    /// Tarvos's phantom's sprite and generators.
    pub tarvos: crate::boss::tarvos::Kept,
    /// The generators Corbenik's fight keeps, and its seeds' charges.
    pub corbenik: crate::boss::corbenik::Kept,
}

/// One slot: `m_bEnabled` and the effect.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Slot {
    pub enabled: bool,
    pub eff: BossEff,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub enum BossEff {
    /// `ccBossEffEruption`: its generator started, nothing to draw; made
    /// disabled.
    Eruption,
    WaveShock(WaveShock),
    Light(Light),
    Bright(Bright),
    Ring(SamonRing),
    IceBreak(IceBreak),
    Dead(Dead),
    /// One of Fidchell's spells ([`fidchell`]).
    Spell(Box<crate::boss::fidchell::Spell>),
    /// One of Innis's missiles ([`innis`]).
    Missile(Box<crate::boss::innis::Missile>),
    /// Kyvia's meteors and thunderbolts ([`kyvia`]).
    Meteorite(Box<crate::boss::kyvia::Meteorite>),
    Bolt(Box<crate::boss::kyvia::Bolt>),
    Ball(Box<crate::boss::kyvia::Ball>),
    Hell(Box<crate::boss::kyvia::Hell>),
    /// Magus's needles ([`magus`]).
    Needles(Box<crate::boss::magus::Needles>),
    /// Gorre's Kerse's flash ([`gorre`]).
    PhotonFlash(Box<crate::boss::gorre::PhotonFlash>),
}

/// `ccBossEffWaveShock` (0x40 bytes).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct WaveShock {
    /// +0x10 pos, +0x20 rot (vf0), +0x34 scale.
    pub pos: V4,
    pub rot: V4,
    pub scale: F,
    /// +0x30: `ANM_ex31lhit` of xeffect.
    pub anm: Option<drawelm::AnmObj>,
}

/// `ccBossEffLight` (0xc0 bytes): an omni light.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Light {
    /// +0x10 its place, +0x50 its offset (turned), +0x70 the base; and
    /// where its `ccOmniLight` stands (+0x9c's matrix), which mode 1 moves
    /// one `Draw` in three.
    pub pos: V4,
    pub offset: V4,
    pub base: V4,
    pub light_pos: V4,
    /// +0x80 the camera's rotation as read, +0x98 the heading the offset
    /// is turned by.
    pub cam_rot: V4,
    pub heading: F,
    /// +0x90 falling, +0x94 the Draws held at 255, +0xa8 life, +0xac the
    /// intensity (mode 1's count), +0xb0 a count, +0xb4 the wait, +0xb8
    /// the type (`Mode`).
    pub falling: bool,
    pub hold: i32,
    pub life: i32,
    pub intensity: i32,
    pub count: i32,
    pub wait: i32,
    pub ty: i32,
    /// The light's colour (`ccSetColor`, r g b / 255) and whether it is in
    /// the light group (`AddGrp` once the wait is over).
    pub colour: [F; 4],
    pub in_group: bool,
}

/// `ccBossEffBrightMagicSquare` (0x60 bytes): its photons.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Bright {
    /// +0x40 the fall a Draw, +0x44 / +0x48 the radius from / to, +0x58
    /// life.
    pub speed: F,
    pub r0: F,
    pub r1: F,
    pub life: i32,
    pub photons: Vec<Photon>,
}

/// One photon (0x60 bytes).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Photon {
    /// +0x00 its generator: made with the photon, started when its wait is
    /// over (None once killed).
    pub pending: Option<Box<Generator>>,
    pub generator: Option<GenRef>,
    /// +0x04 its ccEff.
    pub eff: Option<Box<Eff>>,
    /// +0x10 where it is, +0x20 the centre it circles, +0x38 the angle.
    pub pos: V4,
    pub centre: V4,
    pub angle: F,
    /// +0x40 the wait, +0x44 the state (0 waiting, 1 alive, -1 gone),
    /// +0x50 the radius, +0x54 life.
    pub wait: i32,
    pub state: i8,
    pub radius: F,
    pub life: i32,
    /// The anchor its generator follows.
    pub anchor: u32,
}

/// `ccEffSamonRing` (0x80 bytes) as `ccBossEffAutoSamonRing` keeps it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct SamonRing {
    /// +0x10 pos, +0x20 rot, +0x30 scale, +0x40 the burst's scale step.
    pub pos: V4,
    pub rot: V4,
    pub scale: V4,
    pub burst: V4,
    /// +0x60 bursting, +0x6c transparency, +0x70 its step.
    pub bursting: bool,
    pub transparency: F,
    pub step: F,
    /// +0x78 the clump and its CLUT swap (from, to).
    pub clump: Option<ObjRef>,
    pub clut: Option<(u32, u32)>,
    /// `ccBossEffAutoSamonRing` +0x1c: the step its Draw sets (None for a
    /// plain ring, its burst set once by its maker).
    pub ds: Option<F>,
}

/// `ccBossEffIceBreak` (0x40 bytes).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct IceBreak {
    /// +0x10 the clump (particle's `CMP_x201d`), +0x14 the count, +0x18 the
    /// state, +0x1c the scale, +0x20 pos, +0x30 transparency, +0x34 the
    /// smoke.
    pub clump: Option<ObjRef>,
    pub count: i32,
    pub state: i32,
    pub scale: F,
    pub pos: V4,
    pub transparency: F,
    pub smoke: Option<GenRef>,
}

/// `ccBossEffDead` (0x60 bytes).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Dead {
    /// +0x10 the last generator, +0x30 pos (its z raised stage by stage),
    /// +0x54 the stage, +0x58 the count.
    pub generator: Option<GenRef>,
    pub pos: V4,
    pub stage: i32,
    pub count: i32,
}

/// `ccEffSamonRing::SetModel(n)` (INF gcmn 0x00461bd0, MUT 0x00477c20,
/// alike on every volume): the ring's file, clump, and the CLUT swap its
/// `Duplicate` and `ChangeClut` make (the set's own palette to the one
/// `n` picks). Each set is a short number and seven long ones: the first
/// long one is the set's own palette, the next six its `c1`-`c6`. The
/// long numbers 161-167 and 175-203 read xeffect; the rest particle.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct RingModel {
    #[serde(with = "piney_data::keyed::name")]
    pub file: piney_data::keyed::Name,
    pub clump: String,
    /// (the CLUT replaced, the CLUT drawn).
    pub clut: Option<(String, String)>,
}

/// The sets: (short number, first long number, model, palette).
const RING_SETS: [(i32, i32, &str, &str); 5] = [
    (32, 161, "x030", "x030"),
    (33, 168, "x031", "x031"),
    (35, 175, "x033", "x033"),
    (42, 190, "x037", "x037"),
    (43, 197, "x038", "x003"),
];

pub fn ring_model(n: i32) -> Option<RingModel> {
    if n == 34 {
        return Some(RingModel { file: "particle", clump: names::CMP_X032.into(), clut: None });
    }
    let &(_, first, cmp, clt) = RING_SETS.iter().find(|s| s.0 == n || (s.1..s.1 + 7).contains(&n))?;
    let k = if n < first { 0 } else { n - first };
    let to = if k == 0 { format!("CLT_{clt}") } else { format!("CLT_{clt}c{k}") };
    let file = if (161..168).contains(&n) || (175..182).contains(&n) || (190..204).contains(&n) {
        "xeffect"
    } else {
        "particle"
    };
    Some(RingModel { file, clump: format!("CMP_{cmp}"), clut: Some((format!("CLT_{clt}"), to)) })
}

/// A ring's clump and CLUT swap by [`ring_model`], found in its file.
fn ring_objects(cx: &Cx, n: i32) -> (Option<ObjRef>, Option<(u32, u32)>) {
    let Some(m) = ring_model(n) else { return (None, None) };
    let find = |name: &str| cx.assets.find(m.file, name);
    let clut = m.clut.as_ref().and_then(|(from, to)| find(from).zip(find(to))).map(|(f, t)| (f.object, t.object));
    (find(&m.clump), clut)
}

/// `ccBossEffForceGeneratorCreate`'s arguments: `num` photons about `p`,
/// their radius from `r0` to `r1` at `speed`, for `life` frames; `rot.w`
/// picks the generator, `clt` the colour.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ForceGen {
    pub p: V4,
    pub rot: V4,
    pub speed: F,
    pub r0: F,
    pub r1: F,
    pub num: i32,
    pub life: i32,
    pub clt: i32,
}

/// A `ccBossEff*Create` call, with its arguments.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Make {
    WaveShock {
        pos: V4,
        dirc: V4,
        scale: F,
    },
    MagicSquare {
        pos: V4,
        n: i32,
    },
    ForceGenerator(ForceGen),
    AutoSamonRing {
        pos: V4,
        rot: V4,
        param: V4,
        n: i32,
    },
    IceBreak {
        pos: V4,
        scale: F,
    },
    Dead {
        pos: V4,
    },
    /// Fidchell's spells run here by their rules ([`fidchell`]):
    /// `ccBossEffMeteoSwormCreate(sp, ep, n, radius, v, &camView)`,
    /// `ccBossEffThunderStormCreate(pos, radius, n)`,
    /// `ccBossEffRockTowerCreate(pos, n)`.
    MeteoSworm {
        sp: V4,
        ep: V4,
        n: i32,
        radius: F,
        v: F,
    },
    ThunderStorm {
        pos: V4,
        radius: F,
        n: i32,
    },
    RockTower {
        pos: V4,
        n: i32,
    },
    /// `ccBossEffSamonRingCreate(pos, rot, scale, model)` (MUT gcmn
    /// 0x0048d670), then the caller's `BurstScale(spoint)`,
    /// `BurstTransparency(tpoint)` and `EnyFlg` 1: Innis's rings.
    SamonRing {
        pos: V4,
        rot: V4,
        scale: V4,
        model: i32,
        spoint: V4,
        tpoint: F,
    },
    /// `ccBossEff{Ice,Lightning,Blaze}MissileCreate` (MUT gcmn 0x0048d750,
    /// 0x0048d830, 0x0048d910): one of Innis's missiles, drawn for the
    /// rules' slot ([`innis`]).
    Missile {
        rules_slot: i32,
        element: piney_battle::boss::innis::Element,
        no: i32,
    },
    /// The same with no callback and no camera, run by this manager (the
    /// probe's): `Create(ctrl, no, 0, 0)`.
    MissileAlone {
        element: piney_battle::boss::innis::Element,
        no: i32,
        ctrl: [V4; 4],
    },
    /// `ccBossEffMeteoriteMissileCreate(pos, range, n, 0, cb, cam)` (MUT
    /// gcmn 0x0048d9f0): Kyvia's `n` meteors, drawn for the rules' slot
    /// ([`kyvia`]); with no callback and no camera, run by this
    /// manager (the probe's).
    Meteorite {
        rules_slot: i32,
        n: i32,
    },
    MeteoriteAlone {
        pos: V4,
        range: F,
        n: i32,
    },
    /// `ccBossEffThunderboltCreate(pos, time, range, num, dat)` (OUT gcmn
    /// 0x00489540): one of Kyvia's bolts, drawn for the rules' slot; or run
    /// here with the caller's offset (the probe's).
    Bolt {
        rules_slot: i32,
    },
    BoltAlone {
        pos: V4,
        time: i32,
        range: i32,
        num: i16,
        dat: piney_battle::boss::kyvia::thunder::BoltData,
        offset: V4,
    },
    /// `ccBossEffMagicalBallCreate(ran, pos, blur, cb)` (QUA gcmn
    /// 0x0037ca70): Kyvia's third fight's ball, drawn for the rules' slot;
    /// or run here with no blur and no callback (the probe's).
    Ball {
        rules_slot: i32,
    },
    BallAlone {
        ran: F,
        pos: V4,
    },
    /// `HellSpecialExpressCreate(pos, data)` (QUA gcmn 0x0037bf40): Kyvia's
    /// fourth fight's hell's express, drawn for the rules' slot; or run here
    /// with no callback (the probe's), the camera's turn `rot`.
    Hell {
        rules_slot: i32,
    },
    HellAlone {
        pos: V4,
        rot: V4,
        kyvia_lv: i32,
    },
    /// `ccBossEffNeedleCreate(pos, scale, speed, alpha, n, t0, t1, t2)`
    /// (MUT gcmn 0x0048e430): Magus's needles, drawn for the rules' slot;
    /// or run here (the probe's).
    Needles {
        rules_slot: i32,
    },
    /// `ccBossEffFinalPhotonFlashCreate(pos)` (OUT gcmn 0x0048a6e0).
    FinalPhotonFlash {
        pos: V4,
    },
    NeedlesAlone {
        pos: V4,
        scale: F,
        speed: F,
        alpha: F,
        n: i32,
        t0: i32,
        t1: i32,
    },
}

impl BossEffects {
    /// The Create `make` names: the slot (or -1).
    pub fn create(&mut self, cx: &mut Cx, t: &Tables, make: Make) -> i32 {
        match make {
            Make::WaveShock { pos, dirc, scale } => self.wave_shock(cx, t, pos, dirc, scale),
            Make::MagicSquare { pos, n } => self.magic_square(cx, t, pos, n),
            Make::ForceGenerator(g) => self.force_generator(cx, t, g),
            Make::AutoSamonRing { pos, rot, param, n } => self.auto_samon_ring(cx, pos, rot, param, n),
            Make::IceBreak { pos, scale } => self.ice_break(cx, t, pos, scale),
            Make::SamonRing { pos, rot, scale, model, spoint, tpoint } => {
                let (clump, clut) = ring_objects(cx, model);
                let r = SamonRing {
                    pos,
                    rot,
                    scale,
                    burst: spoint,
                    bursting: true,
                    transparency: ONE,
                    step: tpoint,
                    clump,
                    clut,
                    ds: None,
                };
                self.put(true, BossEff::Ring(r))
            }
            Make::Missile { rules_slot, element, no } => {
                // A slot of the rules' freed and made again: the new one.
                for s in self.slots.iter_mut() {
                    if matches!(s, Some(Slot { eff: BossEff::Missile(m), .. }) if m.rules_slot == rules_slot) {
                        *s = None;
                    }
                }
                let Some(k) = self.free() else { return -1 };
                let m = crate::boss::innis::Missile::new(cx, t, k, rules_slot, element, no);
                self.put(true, BossEff::Missile(Box::new(m)))
            }
            Make::MissileAlone { element, no, ctrl } => {
                let Some(k) = self.free() else { return -1 };
                let m = crate::boss::innis::Missile::alone(cx, t, k, element, no, ctrl);
                self.put(true, BossEff::Missile(Box::new(m)))
            }
            Make::Meteorite { rules_slot, n } => {
                self.drop_rules_slot(rules_slot);
                let Some(k) = self.free() else { return -1 };
                let m = crate::boss::kyvia::Meteorite::new(cx, t, k, rules_slot, n.max(0) as usize);
                self.put(true, BossEff::Meteorite(Box::new(m)))
            }
            Make::MeteoriteAlone { pos, range, n } => {
                let Some(k) = self.free() else { return -1 };
                let m = crate::boss::kyvia::Meteorite::alone(cx, t, k, pos, range, n.max(0) as usize);
                self.put(true, BossEff::Meteorite(Box::new(m)))
            }
            Make::Bolt { rules_slot } => {
                self.drop_rules_slot(rules_slot);
                let b = crate::boss::kyvia::Bolt::new(cx, rules_slot);
                self.put(true, BossEff::Bolt(Box::new(b)))
            }
            Make::BoltAlone { pos, time, range, num, dat, offset } => {
                let b = crate::boss::kyvia::Bolt::alone(cx, pos, (time, range, num), &dat, offset);
                self.put(true, BossEff::Bolt(Box::new(b)))
            }
            Make::Ball { rules_slot } => {
                self.drop_rules_slot(rules_slot);
                let b = crate::boss::kyvia::Ball::new(cx, rules_slot);
                self.put(true, BossEff::Ball(Box::new(b)))
            }
            Make::BallAlone { ran, pos } => {
                let b = crate::boss::kyvia::Ball::alone(cx, ran, pos);
                self.put(true, BossEff::Ball(Box::new(b)))
            }
            Make::Hell { rules_slot } => {
                self.drop_rules_slot(rules_slot);
                let h = crate::boss::kyvia::Hell::new(cx, rules_slot);
                self.put(true, BossEff::Hell(Box::new(h)))
            }
            Make::HellAlone { pos, rot, kyvia_lv } => {
                let h = crate::boss::kyvia::Hell::alone(cx, t, pos, rot, kyvia_lv);
                self.put(true, BossEff::Hell(Box::new(h)))
            }
            Make::Needles { rules_slot } => {
                self.drop_rules_slot(rules_slot);
                let n = crate::boss::magus::Needles::new(cx, rules_slot);
                self.put(true, BossEff::Needles(Box::new(n)))
            }
            Make::NeedlesAlone { pos, scale, speed, alpha, n, t0, t1 } => {
                let n = crate::boss::magus::Needles::alone(cx, pos, [scale, speed, alpha], n, [t0, t1]);
                self.put(true, BossEff::Needles(Box::new(n)))
            }
            Make::Dead { pos } => self.dead(pos),
            Make::FinalPhotonFlash { pos } => {
                let f = crate::boss::gorre::PhotonFlash::new(cx, pos);
                self.put(true, BossEff::PhotonFlash(Box::new(f)))
            }
            Make::MeteoSworm { .. } | Make::ThunderStorm { .. } | Make::RockTower { .. } => {
                let s = crate::boss::fidchell::Spell::create(cx, t, make);
                s.map_or(-1, |s| self.put(true, BossEff::Spell(Box::new(s))))
            }
        }
    }

    /// A slot of the rules' freed and made again: the old picture goes.
    fn drop_rules_slot(&mut self, rules_slot: i32) {
        for s in self.slots.iter_mut() {
            let held = match s {
                Some(Slot { eff: BossEff::Meteorite(m), .. }) => m.rules_slot,
                Some(Slot { eff: BossEff::Bolt(b), .. }) => b.rules_slot,
                Some(Slot { eff: BossEff::Ball(b), .. }) => b.rules_slot,
                Some(Slot { eff: BossEff::Hell(h), .. }) => h.rules_slot,
                Some(Slot { eff: BossEff::Needles(n), .. }) => n.rules_slot,
                _ => continue,
            };
            if held == rules_slot {
                *s = None;
            }
        }
    }

    fn free(&mut self) -> Option<usize> {
        if self.slots.is_empty() {
            self.slots = vec![None; SLOTS];
        }
        self.slots.iter().position(Option::is_none)
    }

    /// Into the first free slot: the slot, or -1 (the effect is lost).
    fn put(&mut self, enabled: bool, eff: BossEff) -> i32 {
        match self.free() {
            Some(k) => {
                self.slots[k] = Some(Slot { enabled, eff });
                k as i32
            }
            None => -1,
        }
    }

    /// `m_bEnabled` of slot `id`.
    pub fn enabled(&self, id: i32) -> bool {
        usize::try_from(id).ok().and_then(|k| self.slots.get(k)).and_then(|s| s.as_ref()).is_some_and(|s| s.enabled)
    }

    /// The omni lights in the light group: (place, colour, fall-off's
    /// end): the magic squares' (`ccOmniLight::Init`'s: none) and a
    /// meteor swarm's (500).
    pub fn lights(&self) -> Vec<(V4, [F; 4], F)> {
        self.slots
            .iter()
            .flatten()
            .filter_map(|s| match &s.eff {
                BossEff::Light(l) if l.in_group => Some((l.light_pos, l.colour, 0)),
                BossEff::Spell(x) => x.light(),
                _ => None,
            })
            .collect()
    }

    /// [`BossEffects::lights`] as the characters are lit by them:
    /// `ccLight(4, 1)` after `ccOmniLight::Init` (intensity 1, no start),
    /// priority 1, the fall-off's square as its constructor worked it out.
    pub fn omni_lights(&self) -> Vec<piney_data::light::Light> {
        self.lights()
            .into_iter()
            .map(|(p, c, far)| {
                let far = piney_data::light::Falloff::new(0, far);
                piney_data::light::Light { priority: 1, ..piney_data::light::Light::omni(p, c, ONE, far) }
            })
            .collect()
    }

    /// The pictures of the effects the fight's rules keep, mirrored on
    /// what the rules' pass left this frame, in the frame's order:
    /// Fidchell's spells (a picture made at first sight), Innis's
    /// missiles, Kyvia's meteors, bolts, ball and hell (its members'
    /// places first), Magus's needles (its leaves' markers first, the
    /// bursts after). In each group the pictures whose rules let go are
    /// dropped first.
    pub fn sync(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx, t: &Tables, src: &Source) {
        let fx = src.fx;
        self.sync_spells(cx, fx);
        self.drop_gone(ctrl, fx, &[Mirror::Missile]);
        // In the rules' order, not the pictures'.
        for &(id, f) in fx {
            let Some(f) = crate::boss::innis::Missile::rules(f) else { continue };
            let at = self.slots.iter_mut().flatten().find_map(|s| match &mut s.eff {
                BossEff::Missile(m) if m.rules_slot == id => Some(m),
                _ => None,
            });
            if let Some(m) = at {
                m.mirror(ctrl, cx, t, f);
            }
        }
        // The places the fight's generators follow: Kyvia's members, a
        // leaf's marker.
        for &(f, p) in src.follow {
            let anchor = match f {
                Follow::Marker(c) => Some(crate::boss::magus::marker_anchor(c)),
                f => crate::boss::kyvia::anchor(f),
            };
            if let Some(a) = anchor {
                ctrl.anchors.insert(a, p);
            }
        }
        self.mirror_group(ctrl, cx, t, fx, &[Mirror::Meteorite, Mirror::Bolt, Mirror::Ball, Mirror::Hell]);
        self.mirror_group(ctrl, cx, t, fx, &[Mirror::Needles]);
        for b in src.explodes {
            crate::boss::magus::leaf_explode(cx, b);
        }
    }

    /// Fidchell's spells: each one's picture made at its first sight and
    /// dropped once its slot is gone (or holds another spell).
    fn sync_spells(&mut self, cx: &mut Cx, src: &[(i32, &BFx)]) {
        let spells: Vec<(i32, &piney_battle::boss::fidchell::eff::Fx)> =
            src.iter().filter_map(|&(id, fx)| crate::boss::fidchell::Spell::rules(fx).map(|f| (id, f))).collect();
        for s in self.slots.iter_mut() {
            if let Some(Slot { eff: BossEff::Spell(x), .. }) = s
                && x.rules_slot.is_some_and(|k| !spells.iter().any(|(id, f)| *id == k && x.fits(f)))
            {
                *s = None;
            }
        }
        for &(id, fx) in &spells {
            let at = self
                .slots
                .iter()
                .position(|s| matches!(s, Some(Slot { eff: BossEff::Spell(x), .. }) if x.rules_slot == Some(id)));
            let k = match at {
                Some(k) => k,
                None => {
                    let s = crate::boss::fidchell::Spell::of(cx, fx.clone(), Some(id));
                    match usize::try_from(self.put(true, BossEff::Spell(Box::new(s)))) {
                        Ok(k) => k,
                        Err(_) => continue,
                    }
                }
            };
            if let Some(Slot { eff: BossEff::Spell(x), .. }) = self.slots[k].as_mut() {
                x.fx = fx.clone();
                x.draw(cx);
            }
        }
    }

    /// A group's pictures whose rules let go dropped, then the rest drawn
    /// in slot order.
    fn mirror_group(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx, t: &Tables, src: &[(i32, &BFx)], group: &[Mirror]) {
        self.drop_gone(ctrl, src, group);
        for s in self.slots.iter_mut().flatten() {
            if group.contains(&s.eff.mirror()) {
                s.eff.mirror_draw(ctrl, cx, t, src);
            }
        }
    }

    fn drop_gone(&mut self, ctrl: &mut EffectCtrl, src: &[(i32, &BFx)], group: &[Mirror]) {
        for s in self.slots.iter_mut() {
            if let Some(slot) = s
                && group.contains(&slot.eff.mirror())
                && slot.eff.mirror_gone(ctrl, src)
            {
                *s = None;
            }
        }
    }

    /// `ccBossEffWaveShockCreate(pos, dirc, scale)` (0x00478820).
    pub fn wave_shock(&mut self, cx: &mut Cx, t: &Tables, pos: V4, _dirc: V4, scale: F) -> i32 {
        let w = WaveShock::begin(cx, t, pos, scale);
        self.put_wave_shock(w)
    }

    /// The WaveShock's two slots: the Eruption (disabled) and the wave.
    pub(crate) fn put_wave_shock(&mut self, w: WaveShock) -> i32 {
        self.put(false, BossEff::Eruption);
        self.put(true, BossEff::WaveShock(w))
    }

    /// `ccBossEffMagicSquareCreate(pos, n)` (OUT gcmn 0x00489820): by `n`
    /// a sound, the square's generators at `pos` with distSW off, then
    /// `ccBossEffLightCreate(pos, n, life, 10)`; -1. Skeith's 0: SE 228,
    /// rows 0, 1 and 7, life 80. Fidchell's thunders' 1: SE 68 in fields
    /// 4-8 (else 41 at note 57), row 2 at 350 up, life 60; its meteors' 2:
    /// SE 35 at note 48, rows 6 and 5, life 80. Any other n: nothing.
    pub fn magic_square(&mut self, cx: &mut Cx, t: &Tables, pos: V4, n: i32) -> i32 {
        let ms = |row: u32| va::MAGIC_SQUARE + 0x38 * row;
        let ff = |k: u32| va::MAGIC_SQUARE_FF + 0x20 * k;
        // Made in the game's order, started in the listed one.
        let mut at = pos;
        let (gens, life) = match n {
            0 => {
                cx.raise(Event::Sound3d { se: 228, pos });
                let s1 = t.generator(cx, ms(1), [ff(2), 0, 0, 0]);
                let s2 = t.generator(cx, ms(7), [ff(10), ff(1), 0, 0]);
                let s0 = t.generator(cx, ms(0), [ff(0), ff(12), 0, 0]);
                ([s0, s1, s2], 80)
            }
            1 => {
                if (4..9).contains(&cx.host.game_field()) {
                    cx.raise(Event::Sound3d { se: 68, pos });
                } else {
                    cx.raise(Event::Sound3dNote { se: 41, pos, note: 57 });
                }
                let s2 = t.generator(cx, ms(2), [ff(3), ff(4), 0, 0]);
                at[2] = 0x43af_0000;
                ([None, None, s2], 60)
            }
            2 => {
                cx.raise(Event::Sound3dNote { se: 35, pos, note: 48 });
                let s1 = t.generator(cx, ms(6), [ff(8), ff(7), 0, 0]);
                let s2 = t.generator(cx, ms(5), [ff(6), ff(10), ff(9), 0]);
                ([None, s1, s2], 80)
            }
            _ => return -1,
        };
        for mut g in gens.into_iter().flatten() {
            g.dist_sw = false;
            g.pos = at;
            cx.particles.start(g);
        }
        self.light(pos, n, life, 10);
        -1
    }

    /// `ccBossEffLightCreate(pos, n, life, wait)` (0x004793d0): its
    /// `ccOmniLight` at its place, `ccSetColor(1, 1.0)`.
    pub fn light(&mut self, pos: V4, ty: i32, life: i32, wait: i32) -> i32 {
        let mut offset = [0, 0x4348_0000, 0x4348_0000, ONE];
        if ty == 0 {
            offset[2] = ee::add(offset[2], 0x42c8_0000);
        }
        // ApplyMatrix(unit, offset) + base, four lanes.
        let p = ee::vadd(ee::apply(&vu0::UNIT, offset), pos);
        let mut colour = [0; 4];
        set_color(&mut colour, 1, ONE);
        let l = Light {
            pos: p,
            offset,
            base: pos,
            light_pos: p,
            cam_rot: VF0,
            heading: 0,
            falling: false,
            hold: 0,
            life,
            intensity: 0,
            count: 0,
            wait,
            ty,
            colour,
            in_group: false,
        };
        self.put(true, BossEff::Light(l))
    }

    /// `ccBossEffForceGeneratorCreate(p, rot, speed, r0, r1, num, life,
    /// clt)` (0x004797e0): a `ccBossEffBrightMagicSquare` (0x0046dd90).
    pub fn force_generator(&mut self, cx: &mut Cx, t: &Tables, g: ForceGen) -> i32 {
        let ForceGen { p, rot, speed, r0, r1, num, life, clt } = g;
        let clt_name = if clt == 3 { names::CLT_X000.to_string() } else { format!("CLT_x000c{}", clt - 3) };
        let clut = cx.assets.find("particle", &clt_name);
        let key = self.free().unwrap_or(SLOTS) as u32;
        let mut photons = Vec::new();
        for k in 0..num.max(0) {
            let mut eff = particle_eff(cx, "EFF_x000");
            if let Some(e) = eff.as_mut() {
                e.clut = clut;
            }
            let mut off = VF0;
            off[0] = r0;
            let a = if k & 1 != 0 { PI } else { 0 };
            let m = vu0::rot_matrix_z(&vu0::UNIT, a);
            let off = ee::apply(&m, off);
            let pos = ee::vadd(p, off);
            let anchor = (key << 8) | k as u32;
            // The generator by rot.w: 1 (energyOutFF +0x20, +0x40), 0 (+0x20),
            // else (+0, +0x20).
            let ff = if ee::eq(rot[3], ONE) {
                [va::ENERGY_OUT_FF + 0x20, va::ENERGY_OUT_FF + 0x40, 0, 0]
            } else if ee::eq(rot[3], 0) {
                [va::ENERGY_OUT_FF + 0x20, 0, 0, 0]
            } else {
                [va::ENERGY_OUT_FF, va::ENERGY_OUT_FF + 0x20, 0, 0]
            };
            let generator = t.generator(cx, va::ENERGY_OUT, ff).map(|mut g| {
                g.sync_pos_type = false;
                g.sync_pos = Some(VecRef::Anchor(anchor));
                g
            });
            photons.push(Photon {
                pending: generator.map(Box::new),
                generator: None,
                eff,
                pos,
                centre: p,
                angle: a,
                wait: (k / 2) * 10,
                state: 0,
                radius: r0,
                life,
                anchor,
            });
        }
        let b = Bright { speed, r0, r1, life, photons };
        self.put(true, BossEff::Bright(b))
    }

    /// `ccBossEffAutoSamonRingCreate(pos, rot, param, n)` (0x00479900): the
    /// ring bursting from scale `param.x` (all three) by `param.y` a Draw.
    pub fn auto_samon_ring(&mut self, cx: &mut Cx, pos: V4, rot: V4, param: V4, n: i32) -> i32 {
        let s = param[0];
        let (clump, clut) = ring_objects(cx, n);
        let r = SamonRing {
            pos,
            rot,
            scale: [s, s, s, ONE],
            burst: [0x3f00_0000; 4],
            bursting: true,
            transparency: ONE,
            step: 0x3d4c_cccd,
            clump,
            clut,
            ds: Some(param[1]),
        };
        self.put(true, BossEff::Ring(r))
    }

    /// `ccBossEffIceBreakCreate(pos, scale)` (0x00479240): its constructor
    /// (0x0046c950) draws `ccRand()` once and starts the smoke.
    pub fn ice_break(&mut self, cx: &mut Cx, t: &Tables, pos: V4, scale: F) -> i32 {
        let _ = cx.host.genrand();
        let clump = cx.assets.find("particle", names::CMP_X201D);
        let mut smoke = None;
        if let Some(mut g) =
            t.generator(cx, va::ICE_SMOKE, [va::ICE_SMOKE_FF, va::ICE_SMOKE_FF + 0x20, va::ICE_SMOKE_FF + 0x40, 0])
        {
            let mut p = pos;
            p[2] = 0x4334_0000;
            g.pos = p;
            p[2] = ee::add(p[2], 0x42c8_0000);
            g.offset = p;
            smoke = Some(cx.particles.start(g));
        }
        let b = IceBreak { clump, count: 0, state: 0, scale, pos, transparency: 0, smoke };
        self.put(true, BossEff::IceBreak(b))
    }

    /// `ccBossEffDeadCreate(pos, pos2, n)` (0x004795d0).
    pub fn dead(&mut self, pos: V4) -> i32 {
        self.put(true, BossEff::Dead(Dead { generator: None, pos, stage: 1, count: 0 }))
    }

    /// `ccBossEffManager::Draw` (0x00461750): each slot's Draw in order, a
    /// disabled one deleted.
    pub fn draw(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx, t: &Tables) {
        for k in 0..self.slots.len() {
            let Some(s) = self.slots[k].as_mut() else { continue };
            if !s.enabled {
                if let BossEff::Bright(b) = &s.eff {
                    for p in &b.photons {
                        ctrl.anchors.remove(&p.anchor);
                    }
                }
                self.slots[k] = None;
                continue;
            }
            let mut square = None;
            let mut wave = None;
            let mut ring = None;
            let on = match &mut s.eff {
                BossEff::Eruption => false,
                BossEff::WaveShock(w) => w.draw(cx),
                BossEff::Light(l) => l.draw(cx, t),
                BossEff::Bright(b) => b.draw(ctrl, cx),
                BossEff::Ring(r) => r.draw(cx),
                BossEff::IceBreak(i) => i.draw(ctrl, cx),
                BossEff::Dead(d) => d.draw(cx, t),
                // The fight's spells are drawn as its rules leave them
                // ([`BossEffects::sync`]).
                BossEff::Spell(x) if x.rules_slot.is_some() => continue,
                // Innis's missiles are drawn as its rules leave them
                // ([`BossEffects::sync`]), but those run here.
                BossEff::Missile(m) if m.runs_alone() => {
                    let (on, w) = m.run(ctrl, cx, t);
                    wave = w;
                    on
                }
                BossEff::Missile(_) => continue,
                // Kyvia's meteors and bolts likewise
                // ([`BossEffects::sync`]).
                BossEff::Meteorite(m) if m.runs_alone() => m.run(ctrl, cx, t),
                BossEff::Bolt(b) if b.runs_alone() => b.run(cx, t),
                BossEff::Ball(b) if b.runs_alone() => b.run(ctrl, cx, t),
                BossEff::Hell(h) if h.runs_alone() => h.run(ctrl, cx, t),
                BossEff::Meteorite(_) | BossEff::Bolt(_) | BossEff::Ball(_) | BossEff::Hell(_) => continue,
                // Magus's needles likewise ([`BossEffects::sync`]).
                BossEff::Needles(n) if n.runs_alone() => n.run(cx),
                BossEff::Needles(_) => continue,
                BossEff::PhotonFlash(f) => {
                    let d = f.draw(cx, t);
                    ring = d.ring;
                    d.on
                }
                BossEff::Spell(x) => {
                    let (on, sq) = x.run(ctrl, cx, t);
                    square = sq;
                    on
                }
            };
            if !on {
                s.enabled = false;
            }
            // A storm's first bolt gone: its magic square, which this pass
            // reaches when its slot comes later.
            if let Some(p) = square {
                self.magic_square(cx, t, p, 1);
            }
            // A lightning's landing: its WaveShock, made in its Draw.
            if let Some(w) = wave {
                self.put_wave_shock(w);
            }
            // The flash's burst: its ring, made in its Draw.
            if let Some(p) = ring {
                self.auto_samon_ring(cx, p, VF0, [0, 0x3f2a_aaab, 0x4120_0000, 0], 176);
            }
        }
    }
}

/// `new ccEff`, `Init(GetChunkAdrsF("particle", name), 1)`: fog on.
pub(crate) fn particle_eff(cx: &Cx, name: &str) -> Option<Box<Eff>> {
    let o = cx.assets.find("particle", name)?;
    let (j, c) = cx.assets.eff_chunk(o)?;
    Some(Box::new(Eff::init(o.file, j, c, true, &cx.assets.alpha_blend)))
}

/// `ccBossEffExplode2Create(pos)` (QUA 0x0037d760, Gorre's flash's
/// `Explode` the same): five `BurstSmokeGenerator`s up the place (rows 2
/// at +100 and 2 and 3 at +170 with ff 2, 4 at z 0 with ff 3 and 2, 7 at
/// z 90 with ff 6, 7 and 8); `ccEnemyEffDust(pos, 10, 5)`.
pub(crate) fn explode2(cx: &mut Cx, t: &Tables, pos: V4) {
    let mut at = pos;
    let rows: [(u32, &[u32], Option<F>); 5] = [
        (2, &[2], Some(0x42c8_0000)),
        (2, &[2], Some(0x428c_0000)),
        (3, &[2], None),
        (4, &[3, 2], None),
        (7, &[6, 7, 8], Some(0x42b4_0000)),
    ];
    for (k, (row, ffs, up)) in rows.into_iter().enumerate() {
        // The fourth's z is set to 0 before its start.
        if k == 3 {
            at[2] = 0;
        }
        if let Some(dz) = up {
            at[2] = ee::add(at[2], dz);
        }
        let ff = std::array::from_fn(|j| ffs.get(j).map_or(0, |&r| ff_row(va::BURST_SMOKE_FF, r)));
        if let Some(mut g) = t.generator(cx, gen_row(va::BURST_SMOKE, row), ff) {
            g.pos = at;
            cx.particles.start(g);
        }
    }
    let (life, tex) = (crate::effect::dust::DUST_LIFE, crate::effect::dust::DUST_TEX);
    crate::effect::dust::enemy_eff_dust(cx, pos, Dust { n: 10, s: 0x40a0_0000, life, t: tex });
}

/// A float to the unsigned colour `ccBossEffLight::Draw` hands on:
/// Infection's and Mutation's `fptoui` (0x00129d08: 0 below 1, a negative
/// too); Outbreak's and Quarantine's inline `cvt.w.s`, which keeps a
/// negative as its two's complement.
fn to_uint(v: F, volume: Volume) -> u32 {
    match volume {
        Volume::Inf | Volume::Mut => fptoui(v),
        Volume::Out | Volume::Qua => {
            if ee::le(0x4f00_0000, v) {
                ee::to_int(ee::sub(v, 0x4f00_0000)) as u32 | 0x8000_0000
            } else {
                ee::to_int(v) as u32
            }
        }
    }
}

/// `fptoui` (0x00129d08) of a float: 0 below 1 (a negative too).
fn fptoui(v: F) -> u32 {
    let f = ee::f(v);
    if f.is_nan() || f < 1.0 { 0 } else { f as u32 }
}

impl WaveShock {
    /// `ccBossEffWaveShock::Draw` (0x0046b3f0): a step of the animation,
    /// drawn at `PosRotZYXScale(pos, rot, 5 scale)`; false at its end.
    fn draw(&mut self, cx: &mut Cx) -> bool {
        let s = ee::mul(0x40a0_0000, self.scale);
        let Some(a) = self.anm.as_mut() else { return false };
        let ended = a.forward(cx);
        let m = vu0::pos_rot_zyx_scale(self.pos, self.rot, [s, s, s, ONE]);
        a.draw(cx, m, ONE);
        !ended
    }
}

impl Light {
    /// `ccBossEffLight::Draw` (OUT gcmn 0x00478260) by mode: 0 (Skeith's
    /// square) swings over the base against the camera's heading and
    /// pulses blue; 1 (the thunders') faces the camera, flickers between
    /// grey and orange and moves its light one `Draw` in three (a
    /// `ccRandF(0.5)` drawn and lost); 2 (the meteors') swings as 0, its
    /// turn falling behind after 15, and pulses red. False once its life
    /// has run out.
    fn draw(&mut self, cx: &mut Cx, t: &Tables) -> bool {
        const NEG_TILT: F = 0xbfc5_0a6b;
        if self.wait > 0 {
            self.wait -= 1;
            return self.life >= 0;
        }
        if self.wait == 0 {
            self.wait = -1;
            self.in_group = true;
        }
        self.life -= 1;
        match self.ty {
            0 => {
                self.cam_rot = cx.host.camera_rot(VF0);
                self.heading = self.cam_rot[2];
                self.count += 1;
                self.cam_rot[2] = pi_limit(self.cam_rot[2]);
                self.heading = pi_limit(self.heading);
                let m = vu0::rot_matrix_z(&vu0::rot_matrix_x(&vu0::UNIT, NEG_HALF_PI), self.heading);
                self.pos = ee::vadd(ee::apply(&m, self.offset), self.base);
                self.pulse();
                let c = u32::from(self.intensity >= 2);
                let v = ((self.intensity as u32) << 16) | (c << 8) | c;
                set_color(&mut self.colour, to_uint(ee::from_int(v as i32), t.volume), ONE);
                self.light_pos = self.pos;
            }
            1 => {
                self.cam_rot = cx.host.camera_rot(VF0);
                self.cam_rot[2] = pi_limit(self.cam_rot[2]);
                // RotMatrixX of the unit matrix, then RotMatrixZ of the unit
                // matrix again: the tilt is lost.
                let _ = cx.rand_f(0x3f00_0000);
                let m = vu0::rot_matrix_z(&vu0::UNIT, self.cam_rot[2]);
                self.intensity += 1;
                self.pos = ee::vadd(ee::apply(&m, self.offset), self.base);
                if self.intensity % 3 == 0 {
                    set_color(&mut self.colour, 0x0055_5555, ONE);
                    self.light_pos = self.pos;
                } else {
                    set_color(&mut self.colour, 0x00ff_ab44, ONE);
                }
            }
            2 => {
                self.cam_rot = cx.host.camera_rot(VF0);
                self.count += 1;
                if self.count < 15 {
                    self.heading = self.cam_rot[2];
                } else {
                    self.heading = ee::sub(self.heading, 0x3f19_999a);
                    self.count = 15;
                }
                self.cam_rot[2] = pi_limit(self.cam_rot[2]);
                self.heading = pi_limit(self.heading);
                let m = vu0::rot_matrix_z(&vu0::rot_matrix_x(&vu0::UNIT, NEG_TILT), self.heading);
                self.pos = ee::vadd(ee::apply(&m, self.offset), self.base);
                self.pulse();
                let c = to_uint(ee::from_int(self.intensity), t.volume);
                set_color(&mut self.colour, c, ONE);
                self.light_pos = self.pos;
            }
            _ => {}
        }
        self.life >= 0
    }

    /// Modes 0 and 2: up 10 a `Draw` to 250, held at 255 for 15, then
    /// down 10 a `Draw`.
    fn pulse(&mut self) {
        if self.intensity >= 250 {
            self.falling = true;
        }
        self.intensity += if self.falling { -10 } else { 10 };
        if self.falling && self.hold < 15 {
            self.hold += 1;
            self.intensity = 255;
        }
    }
}

impl Bright {
    /// `ccBossEffBrightMagicSquare::Draw` (0x0046e320): false once every
    /// photon is gone.
    fn draw(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx) -> bool {
        let mut done = true;
        let span = ee::sub(self.r1, self.r0);
        for p in &mut self.photons {
            match p.state {
                0 => {
                    let w = p.wait;
                    p.wait -= 1;
                    if w <= 0 {
                        p.state = 1;
                        if let Some(g) = p.pending.take() {
                            p.generator = Some(cx.particles.start(*g));
                        }
                    }
                    done = false;
                }
                1 => {
                    done = false;
                    p.centre[2] = ee::sub(p.centre[2], self.speed);
                    let mut off = VF0;
                    off[0] = ee::mul(p.radius, ee::cosf(p.angle));
                    off[1] = ee::mul(p.radius, ee::sinf(p.angle));
                    p.pos = ee::vadd(p.centre, off);
                    let a = pi_limit(ee::add(p.angle, 0x3e49_0fdb));
                    p.angle = a;
                    let mut r = ee::add(p.radius, ee::div(span, ee::from_int(self.life)));
                    if ee::lt(span, 0) {
                        if ee::lt(r, self.r1) {
                            r = self.r1;
                        }
                    } else if !ee::le(r, self.r1) {
                        r = self.r1;
                    }
                    p.radius = r;
                    let l = p.life;
                    p.life -= 1;
                    if l <= 0 {
                        if let Some(g) = p.generator.take()
                            && cx.particles.check(g)
                        {
                            cx.particles.particle_kill(g);
                        }
                        p.life = 0;
                        p.state = -1;
                    }
                    ctrl.anchors.insert(p.anchor, p.pos);
                    if let Some(e) = p.eff.as_mut() {
                        e.scale_x = 0x4120_0000;
                        e.scale_y = 0x4120_0000;
                        drawelm::draw_eff_at(cx, e, p.pos, 0);
                    }
                }
                _ => {}
            }
        }
        !done
    }
}

impl WaveShock {
    /// The Create's sounds (36, 68, 56 at note 60), the Eruption's
    /// generator at `pos` (`pTexMod` 158) and the wave's `ANM_ex31lhit`.
    pub(crate) fn begin(cx: &mut Cx, t: &Tables, pos: V4, scale: F) -> WaveShock {
        for se in [36, 68, 56] {
            cx.raise(Event::Sound3dNote { se, pos, note: 60 });
        }
        let w = WaveShock { pos, rot: VF0, scale, anm: drawelm::AnmObj::new(cx, "xeffect", names::ANM_EX31LHIT) };
        if let Some(mut g) = t.generator(cx, va::ERUPTION, [va::ERUPTION_FF, va::ERUPTION_FF + 0x20, 0, 0]) {
            g.pos = pos;
            g.offset = VF0;
            g.p_tex_mod = 158;
            cx.particles.start(g);
        }
        w
    }
}

impl SamonRing {
    /// `ccBossEffAutoSamonRing::Draw` (0x0046ed70): the burst's step set,
    /// then `ccEffSamonRing::Draw` (0x00462660); false once the ring's
    /// transparency has fallen below 0.
    fn draw(&mut self, cx: &mut Cx) -> bool {
        if let Some(ds) = self.ds {
            self.burst = [ds, ds, ds, ONE];
        }
        let mut alpha = ONE;
        if self.bursting {
            for k in 0..3 {
                self.scale[k] = ee::add(self.scale[k], self.burst[k]);
            }
            alpha = self.transparency;
            self.transparency = ee::sub(self.transparency, self.step);
        }
        let m = vu0::pos_rot_xyz_scale(self.pos, self.rot, self.scale);
        let on = !ee::lt(self.transparency, 0);
        if let Some(obj) = self.clump {
            cx.draws.push(DrawRec::Clump { obj, matrix: m, alpha, layer: EFFECT_LAYER, clut: self.clut, fog: true });
        }
        on
    }
}

impl IceBreak {
    /// `ccBossEffIceBreak::Draw` (0x0046cc10).
    fn draw(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx) -> bool {
        const FULL: [F; 4] = [0, 0, 0x4400_0000, 0x43c0_0000];
        let mut on = true;
        match self.state {
            0 => {
                cx.raise(Event::Flash { time: 60, color: 0x80e0_ffff, rect: FULL });
                self.count = 0;
                self.state += 1;
            }
            1 => {
                self.transparency = ONE;
                let c = self.count;
                self.count += 1;
                if c == 60 {
                    if let Some(g) = self.smoke.take() {
                        cx.particles.particle_kill(g);
                    }
                    self.state += 1;
                    self.count = 0;
                }
            }
            2 => {
                let c = self.count;
                self.count += 1;
                if c >= 60 {
                    let mut p = self.pos;
                    self.state += 1;
                    cx.raise(Event::Flash { time: 30, color: 0x80e0_ffff, rect: FULL });
                    p[2] = ee::add(p[2], 0x42c8_0000);
                    for dir in [0, ee::HALF_PI, NEG_PI, NEG_HALF_PI] {
                        let r = [0, 0, dir, 0];
                        debris::eff_ice_rock(ctrl, cx, Burst { p, r, v: 0x4248_0000, n: 10 }, 0x3e4c_cccd);
                        debris::eff_ice_rock(ctrl, cx, Burst { p, r, v: 0x41c8_0000, n: 5 }, ONE);
                        debris::eff_ice_rock(ctrl, cx, Burst { p, r, v: 0x4120_0000, n: 1 }, 0x40a0_0000);
                    }
                    on = false;
                }
            }
            _ => {}
        }
        if matches!(self.state, 1 | 2) {
            let s = self.scale;
            let m = vu0::pos_rot_zyx_scale(self.pos, [0; 4], [s, s, s, ONE]);
            if let Some(obj) = self.clump {
                cx.draws.push(DrawRec::Clump {
                    obj,
                    matrix: m,
                    alpha: self.transparency,
                    layer: EFFECT_LAYER,
                    clut: None,
                    fog: true,
                });
            }
        }
        on
    }
}

impl Dead {
    /// `ccBossEffDead::Draw` (0x0046a440).
    fn draw(&mut self, cx: &mut Cx, t: &Tables) -> bool {
        let row = |k: u32| va::DEAD + 0x38 * k;
        let ff = |k: u32| va::DEAD_FF + 0x20 * k;
        let start = |cx: &mut Cx, param: u32, f: [u32; 4], dz: F, pos: &mut V4| -> Option<GenRef> {
            let g = t.generator(cx, param, f);
            pos[2] = ee::add(pos[2], dz);
            g.map(|mut g| {
                g.dist_sw = false;
                g.pos = *pos;
                cx.particles.start(g)
            })
        };
        match self.stage {
            1 => {
                self.stage += 1;
                start(cx, row(0), [ff(0), ff(1), 0, 0], 0x435c_0000, &mut self.pos);
                cx.raise(Event::SoundNote { se: 56, note: 56 });
            }
            2 => {
                let c = self.count;
                self.count += 1;
                if c == 35 {
                    self.stage += 1;
                    start(cx, row(1), [ff(6), 0, 0, 0], 0x41a0_0000, &mut self.pos);
                    self.count = 0;
                    cx.raise(Event::SoundNote { se: 104, note: 36 });
                }
            }
            3 => {
                let c = self.count;
                self.count += 1;
                if c == 60 {
                    self.stage += 1;
                    start(cx, row(1), [ff(3), ff(2), 0, 0], 0x41a0_0000, &mut self.pos);
                    self.count = 0;
                }
            }
            4 => {
                let c = self.count;
                self.count += 1;
                if c == 20 {
                    self.stage += 1;
                    self.generator = start(cx, row(2), [ff(4), ff(2), ff(5), 0], 0x41a0_0000, &mut self.pos);
                }
            }
            5 => {
                return self.generator.is_some_and(|g| cx.particles.check(g));
            }
            _ => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `ccEffSamonRing::SetModel`'s sets: Skeith's 35, Innis's images'
    /// 191 and 193 and its fall's 192, Magus's leaf's 195; the file each
    /// long number reads; the clump with no palette (34); none past them.
    #[test]
    fn the_rings_models() {
        let m = |n: i32| ring_model(n).map(|m| (m.file, m.clump, m.clut));
        let c = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(m(35), Some(("particle", names::CMP_X033.into(), c(names::CLT_X033, names::CLT_X033))));
        assert_eq!(m(191), Some(("xeffect", names::CMP_X037.into(), c(names::CLT_X037, names::CLT_X037C1))));
        assert_eq!(m(192), Some(("xeffect", names::CMP_X037.into(), c(names::CLT_X037, names::CLT_X037C2))));
        assert_eq!(m(195), Some(("xeffect", names::CMP_X037.into(), c(names::CLT_X037, names::CLT_X037C5))));
        assert_eq!(m(190), Some(("xeffect", names::CMP_X037.into(), c(names::CLT_X037, names::CLT_X037))));
        assert_eq!(m(34), Some(("particle", names::CMP_X032.into(), None)));
        assert_eq!(m(170), Some(("particle", names::CMP_X031.into(), c(names::CLT_X031, names::CLT_X031C2))));
        assert_eq!(m(200), Some(("xeffect", names::CMP_X038.into(), c(names::CLT_X003, names::CLT_X003C3))));
        assert_eq!(m(162), Some(("xeffect", names::CMP_X030.into(), c(names::CLT_X030, names::CLT_X030C1))));
        assert!(ring_model(36).is_none() && ring_model(182).is_none() && ring_model(204).is_none());
    }
}

use piney_battle::boss::{Follow, Fx as BFx};

/// What the fight's rules left this frame for the boss effects' pictures
/// ([`BossEffects::sync`]): each effect with its rules by its slot there,
/// the places the generators follow ([`piney_battle::boss::Output::follow`])
/// and the bursts drawn ([`piney_battle::boss::Output::explodes`]).
#[derive(Clone, Copy, Default)]
pub struct Source<'a> {
    pub fx: &'a [(i32, &'a BFx)],
    pub follow: &'a [(Follow, V4)],
    pub explodes: &'a [piney_battle::boss::magus::leaf::Explode],
}

/// A picture of an effect the fight's rules keep: the rules' state it
/// mirrors (found in a slot's [`BFx`]), the rules' slot it follows, and
/// its draw of that state.
pub trait Mirrored {
    type Rules;
    fn rules(fx: &BFx) -> Option<&Self::Rules>;
    fn rules_slot(&self) -> i32;
    /// Runs on its own: kept when its rules' slot is gone.
    fn unmirrored(&self) -> bool;
    /// What dropping it lets go of (its trails' anchors).
    fn forget(&self, _ctrl: &mut EffectCtrl) {}
    fn mirror(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx, t: &Tables, rules: &Self::Rules);
}

/// The rules' state for picture `M` in slot `id`: the first entry there
/// of `M`'s kind.
fn rules_at<'a, M: Mirrored>(src: &[(i32, &'a BFx)], id: i32) -> Option<&'a M::Rules> {
    src.iter().filter(|(k, _)| *k == id).find_map(|(_, fx)| M::rules(fx))
}

/// Dropped, its anchors let go, when its rules' slot is gone.
fn gone<M: Mirrored>(m: &M, ctrl: &mut EffectCtrl, src: &[(i32, &BFx)]) -> bool {
    let gone = !m.unmirrored() && rules_at::<M>(src, m.rules_slot()).is_none();
    if gone {
        m.forget(ctrl);
    }
    gone
}

fn draw<M: Mirrored>(m: &mut M, ctrl: &mut EffectCtrl, cx: &mut Cx, t: &Tables, src: &[(i32, &BFx)]) {
    if let Some(f) = rules_at::<M>(src, m.rules_slot()) {
        m.mirror(ctrl, cx, t, f);
    }
}

/// The mirrored pictures' kinds, for [`BossEffects::sync`]'s groups.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
enum Mirror {
    None,
    Missile,
    Meteorite,
    Bolt,
    Ball,
    Hell,
    Needles,
}

impl BossEff {
    fn mirror(&self) -> Mirror {
        match self {
            BossEff::Missile(_) => Mirror::Missile,
            BossEff::Meteorite(_) => Mirror::Meteorite,
            BossEff::Bolt(_) => Mirror::Bolt,
            BossEff::Ball(_) => Mirror::Ball,
            BossEff::Hell(_) => Mirror::Hell,
            BossEff::Needles(_) => Mirror::Needles,
            _ => Mirror::None,
        }
    }

    fn mirror_gone(&self, ctrl: &mut EffectCtrl, src: &[(i32, &BFx)]) -> bool {
        match self {
            BossEff::Missile(m) => gone(&**m, ctrl, src),
            BossEff::Meteorite(m) => gone(&**m, ctrl, src),
            BossEff::Bolt(m) => gone(&**m, ctrl, src),
            BossEff::Ball(m) => gone(&**m, ctrl, src),
            BossEff::Hell(m) => gone(&**m, ctrl, src),
            BossEff::Needles(m) => gone(&**m, ctrl, src),
            _ => false,
        }
    }

    fn mirror_draw(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx, t: &Tables, src: &[(i32, &BFx)]) {
        match self {
            BossEff::Missile(m) => draw(&mut **m, ctrl, cx, t, src),
            BossEff::Meteorite(m) => draw(&mut **m, ctrl, cx, t, src),
            BossEff::Bolt(m) => draw(&mut **m, ctrl, cx, t, src),
            BossEff::Ball(m) => draw(&mut **m, ctrl, cx, t, src),
            BossEff::Hell(m) => draw(&mut **m, ctrl, cx, t, src),
            BossEff::Needles(m) => draw(&mut **m, ctrl, cx, t, src),
            _ => {}
        }
    }
}
