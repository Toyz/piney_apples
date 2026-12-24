//! How the foes of Japan's Vol. 1 move (gcmn 0x00412ff0-0x0042af00 of that
//! disc). They run straight from a target too close, walk without testing the
//! walls, and every race steers by one plan with rates of its own ([`Gait`]);
//! America's Vol. 1 gave most races their own code. What only differs in a
//! rule or two is switched where it stands. The differences are in
//! docs/engine/japanese-vol1.md ("The enemies' AI").

use super::*;
use crate::enemy::blocks;
use crate::param::ThinkParam;

const K_0_001: F = 0x3a83_126f;
const K_0_002: F = 0x3b03_126f;

/// `actFollow`'s rates: the turn's, the speed's, and the reduction that
/// slows a walk with a turn still to make.
#[derive(Clone, Copy)]
struct Pace(F, F, F);

type Speed = fn(&Enemy) -> F;

/// `0.8 maxSpd`.
fn eight_tenths(e: &Enemy) -> F {
    mul(K_0_8, e.max_spd)
}

/// An attack some foes run into.
#[derive(Clone, Copy)]
struct Lunge {
    who: fn(&Enemy) -> bool,
    /// Turned to the target at once on the attack's first frame.
    faces: bool,
    runs: fn(&Enemy, &ThinkParam) -> bool,
    speed: Speed,
    pace: Pace,
    after: Pace,
}

/// A race's steering, act by act.
#[derive(Clone, Copy)]
struct Gait {
    wait: Pace,
    /// How far a wanderer's heading scatters every 16 frames.
    stray: F,
    wander: (Speed, Pace),
    chase: Pace,
    home: (Speed, Pace),
    stop: Pace,
    /// The rate a stop without a target slows at.
    halt: F,
    attack: Pace,
    lunge: Option<Lunge>,
    /// Closing in tosses two coins first; nothing reads them.
    coins: bool,
    /// Dying slows by half a frame.
    brakes: bool,
}

/// In an attack's first frames, the target still beyond `range`.
fn far(e: &Enemy, frames: i16, range: F) -> bool {
    e.atk_cnt < frames && !le(e.target_dist, range)
}

/// `ccEnemyB::moveEB` (0x0041f6c0), and the same code in `ccEnemy2`, `3`,
/// `4`, `H` and `Z`.
const BEAST: Gait = Gait {
    wait: Pace(K_0_08, K_0_3, 0),
    stray: HALF_PI,
    wander: (half, Pace(K_0_01, K_0_06, ONE)),
    chase: Pace(K_0_03, K_0_02, K_1_5),
    home: (half, Pace(K_0_06, K_0_1, ONE)),
    stop: Pace(K_0_08, K_0_3, ONE),
    halt: K_0_3,
    attack: Pace(K_0_08, K_0_3, 0),
    lunge: None,
    coins: false,
    brakes: true,
};

/// `ccEnemy1::action` (0x0041cc30).
const KNIGHT: Gait = Gait {
    wander: (half, Pace(K_0_1, K_0_06, ONE)),
    home: (six_tenths, Pace(K_0_06, K_0_1, ONE)),
    stop: Pace(K_0_08, K_0_3, 0),
    coins: true,
    brakes: false,
    ..BEAST
};

/// `ccEnemyA::action` (0x0041ec70).
const GOLEM: Gait = Gait {
    stray: K_PI_4,
    wander: (six_tenths, Pace(K_0_01, K_0_06, ONE)),
    home: (six_tenths, Pace(K_0_01, K_0_06, 0)),
    ..KNIGHT
};

/// `ccEnemyC::moveEC` (0x0041fff0).
const CRAB: Gait = Gait { chase: Pace(K_0_03, K_0_02, ONE), ..BEAST };

/// `ccEnemyD::moveED` (0x00420d60) and `ccEnemyS::moveES` (0x00427a80), a
/// copy that still asks for the bats' row.
const BAT: Gait = Gait {
    lunge: Some(Lunge {
        who: |e| e.ene_id == 89,
        faces: false,
        runs: |e, _| far(e, 48, K_200),
        speed: |_| K_30,
        pace: BEAST.attack,
        after: BEAST.attack,
    }),
    ..CRAB
};

/// `ccEnemyD::moveEDD` (0x004210e0) and `ccEnemyG::moveEGGiant`
/// (0x00423240).
const GIANT: Gait = Gait {
    wander: (six_tenths, Pace(K_0_004, K_0_2, ONE)),
    chase: Pace(K_0_0625, K_0_3, ONE),
    home: (six_tenths, Pace(K_0_04, K_0_3, ONE)),
    stop: Pace(K_0_125, K_0_3, 0),
    attack: Pace(K_0_125, K_0_3, 0),
    ..BEAST
};

/// The first row's rush of `ccEnemyE`, `F` and `V`.
const fn rush(who: fn(&Enemy) -> bool) -> Gait {
    let lunge = Lunge {
        who,
        faces: false,
        runs: |e, _| far(e, 32, K_200),
        speed: |_| K_40,
        pace: Pace(K_0_125, K_0_1, 0),
        after: Pace(K_0_125, K_0_3, 0),
    };
    Gait { stray: HALF_PI, stop: Pace(K_0_08, K_0_2, 0), halt: K_0_2, lunge: Some(lunge), ..GOLEM }
}

/// `ccEnemyE::action` (0x004217b0).
const ROCK: Gait = rush(|e| e.ene_type == 0);
/// `ccEnemyF::action` (0x00422270).
const FISH: Gait = rush(|e| e.ene_id == 116);
/// `ccEnemyV::action` (0x004298d0).
const VEHICLE: Gait = rush(|e| e.ene_id == 267);

/// `ccEnemyG::moveEG` (0x00422f80).
const GOBLIN: Gait = Gait {
    wait: Pace(K_0_125, 0, 0),
    wander: (half, Pace(K_0_004, K_0_02, ONE)),
    chase: Pace(K_0_0625, K_0_03, ONE),
    home: (half, Pace(K_0_04, K_0_03, ONE)),
    stop: Pace(K_0_125, K_0_3, 0),
    attack: Pace(K_0_125, K_0_08, 0),
    ..BEAST
};

/// `ccEnemyG::moveEGGold` (0x00423a60).
const GOLD: Gait =
    Gait { wait: Pace(K_0_125, K_0_2, ONE), stop: Pace(K_0_125, K_0_05, ONE), attack: Pace(K_0_125, 0, 0), ..GOBLIN };

/// `ccEnemyK::action` (0x00425780).
const HOUND: Gait = Gait {
    wander: (half, Pace(K_0_1, K_0_06, ONE)),
    chase: Pace(K_0_03, K_0_02, ONE),
    home: (half, Pace(K_0_06, K_0_1, ONE)),
    attack: Pace(K_0_125, K_0_3, 0),
    lunge: Some(Lunge {
        who: |e| e.ene_id == 184,
        faces: true,
        runs: |e, _| far(e, 32, K_200),
        speed: |_| K_40,
        pace: BEAST.attack,
        after: BEAST.attack,
    }),
    ..KNIGHT
};

/// `ccEnemyP::action` (0x00427040).
const PLANT: Gait = Gait {
    lunge: Some(Lunge {
        who: |e| e.ene_id == 218,
        faces: false,
        runs: |e, _| e.atk_cnt < 16,
        speed: |_| K_40,
        pace: BEAST.attack,
        after: BEAST.attack,
    }),
    ..HOUND
};

/// `ccEnemyT::action` (0x00428090).
const BOX: Gait = Gait { lunge: None, coins: false, ..HOUND };

/// `ccEnemyI::action` (0x00424e50).
const MENHIR: Gait = Gait {
    wander: (half, Pace(K_0_02, K_0_06, ONE)),
    chase: Pace(K_0_03, K_0_03, ONE),
    home: (half, Pace(K_0_02, K_0_06, 0)),
    stop: Pace(K_0_08, K_0_2, 0),
    halt: K_0_2,
    lunge: Some(Lunge {
        who: |e| e.ene_id == 178,
        faces: true,
        runs: |e, _| far(e, 24, K_250),
        speed: |_| K_40,
        pace: Pace(K_0_16, K_0_1, 0),
        after: Pace(K_0_16, K_0_3, 0),
    }),
    ..HOUND
};

/// `ccEnemyL::moveEL` (0x00426390).
const SNAKE: Gait = Gait {
    wander: (six_tenths, Pace(K_0_002, K_0_06, ONE)),
    chase: Pace(K_0_03, K_0_02, ONE),
    home: (six_tenths, Pace(K_0_03, K_0_3, ONE)),
    stop: Pace(K_0_08, K_0_3, 0),
    brakes: false,
    ..BEAST
};

/// `ccEnemyL::moveELD` (0x00426640), which turns to attack without a target
/// too.
const DRAGON: Gait = Gait {
    stray: K_PI_4,
    wander: (half, Pace(K_0_01, K_0_06, ONE)),
    chase: Pace(K_0_03, K_0_02, K_1_5),
    home: (half, Pace(K_0_01, K_0_06, 0)),
    ..SNAKE
};

/// `ccEnemyU::moveEU` (0x00428e50).
const UNDEAD: Gait = Gait {
    lunge: Some(Lunge {
        who: |e| e.ene_id == 245,
        faces: true,
        runs: |e, tp| far(e, 32, tp.atk_range_a),
        speed: |e| mul(K_1_5, e.max_spd),
        pace: BEAST.attack,
        after: BEAST.attack,
    }),
    ..CRAB
};

/// `ccEnemyW::action` (0x0042a180).
const GHOST: Gait = Gait {
    stray: PI,
    wander: (half, Pace(K_0_002, K_0_06, ONE)),
    chase: Pace(K_0_02, K_0_02, ONE),
    home: (eight_tenths, Pace(K_0_06, K_0_1, ONE)),
    lunge: Some(Lunge {
        who: |e| matches!(e.ene_type, 0 | 1),
        faces: false,
        runs: |e, _| e.atk_num == 0,
        speed: |e| mul(K_1_2, e.max_spd),
        pace: Pace(K_0_08, K_0_2, ONE),
        after: BEAST.attack,
    }),
    coins: true,
    brakes: false,
    ..BEAST
};

/// The plan `kind`'s foe `e` steers by; none for a scorpion, which slides
/// ([`Motion::move_ecs`]), and a crab's type past it.
fn gait(kind: Kind, e: &Enemy) -> Option<&'static Gait> {
    Some(match (kind, e.ene_type) {
        (Kind::E1, _) => &KNIGHT,
        (Kind::E2 | Kind::E3 | Kind::E4 | Kind::B | Kind::H | Kind::Z, _) => &BEAST,
        (Kind::A, _) => &GOLEM,
        (Kind::C, 0..=2) => &CRAB,
        (Kind::D, 2 | 4) => &GIANT,
        (Kind::D | Kind::S, _) => &BAT,
        (Kind::E, _) => &ROCK,
        (Kind::F, _) => &FISH,
        (Kind::V, _) => &VEHICLE,
        (Kind::G, _) if e.gold.flag => &GOLD,
        (Kind::G, 5 | 6) => &GIANT,
        (Kind::G, _) => &GOBLIN,
        (Kind::K, _) => &HOUND,
        (Kind::P, _) => &PLANT,
        (Kind::T, _) => &BOX,
        (Kind::I, _) => &MENHIR,
        (Kind::L, 3) => &DRAGON,
        (Kind::L, _) => &SNAKE,
        (Kind::U, _) => &UNDEAD,
        (Kind::W, _) => &GHOST,
        (Kind::C | Kind::Other(_), _) => return None,
    })
}

/// The dust `exclusive()` raises every frame (`note` false) and `note()` on
/// notes 1 and 2: how many `ccEnemyDustInfo` rows from which.
fn dust(kind: Kind, ty: i16, note: bool) -> Option<(InfoRef, i32)> {
    let (table, row, n) = match (kind, ty, note) {
        (Kind::E1, 3, false) => ("e1k1DustInfo", 0, 1),
        (Kind::E1, 4, false) => ("e1z1DustInfo", 0, 1),
        (Kind::E1, 5, false) => ("e1h1DustInfo", 0, 1),
        (Kind::E1, 5, true) => ("e1h1DustInfo", 1, 2),
        (Kind::A, 1, false) => ("eag1DustInfo", 0, 1),
        (Kind::A, 1, true) => ("eag1DustInfo", 1, 2),
        (Kind::A, 2, false) => ("eac1DustInfo", 0, 2),
        (Kind::A, 2, true) => ("eac1DustInfo", 2, 2),
        (Kind::A, 3, false) => ("ea11DustInfo", 0, 1),
        (Kind::B, 1, false) => ("ebl1DustInfo", 0, 1),
        (Kind::B, 1, true) => ("ebl1DustInfo", 1, 2),
        (Kind::B, 2, false) => ("ebq1DustInfo", 0, 1),
        (Kind::B, 2, true) => ("ebq1DustInfo", 1, 2),
        (Kind::C, 1, false) => ("ecc1DustInfo", 0, 1),
        (Kind::C, 3, false) => ("ecs1DustInfo", 0, 4),
        (Kind::D, 1, false) => ("edi1DustInfo", 0, 2),
        (Kind::D, 2, false) => ("edd1DustInfo", 0, 2),
        (Kind::D, 2, true) => ("edd1DustInfo", 2, 1),
        (Kind::D, 3, false) => ("edv1DustInfo", 0, 1),
        (Kind::E, 1, false) => ("eer1DustInfo", 0, 2),
        (Kind::E, 3, false) => (EET1_DUST_INFO, 0, 8),
        (Kind::F, 2, false) => ("efm1DustInfo", 0, 1),
        (Kind::F, 3, false) => ("efs1DustInfo", 0, 1),
        (Kind::G, 1..=4, false) => ("egn1DustInfo", 0, 1),
        (Kind::G, 5, false) => ("ego1DustInfo", 0, 1),
        (Kind::G, 5, true) => ("ego1DustInfo", 1, 2),
        (Kind::G, 6, false) => ("egg1DustInfo", 0, 3),
        (Kind::G, 6, true) => ("egg1DustInfo", 3, 2),
        (Kind::H, 2, false) => ("ehh1DustInfo", 0, 1),
        (Kind::H, 3, false) => ("ehk1DustInfo", 0, 1),
        (Kind::I, 1, false) => ("eii1DustInfo", 0, 2),
        (Kind::I, 1, true) => ("eii1DustInfo", 2, 1),
        (Kind::K, 3, false) => ("eka1DustInfo", 0, 1),
        (Kind::K, 3, true) => ("eka1DustInfo", 1, 2),
        (Kind::L, 2, false) => ("elw1DustInfo", 0, 2),
        (Kind::L, 2, true) => ("elw1DustInfo", 2, 1),
        (Kind::L, 3, false) => ("eld1DustInfo", 0, 3),
        (Kind::L, 3, true) => ("eld1DustInfo", 3, 4),
        (Kind::P, 2, false) => ("epw1DustInfo", 0, 1),
        (Kind::P, 3, false) => ("epm1DustInfo", 0, 1),
        (Kind::S, 2, false) => ("ess1DustInfo", 0, 2),
        (Kind::T, 1, false) => ("etn1DustInfo", 0, 1),
        (Kind::U, 1, false) => ("eus1DustInfo", 0, 1),
        (Kind::U, 2, false) => ("euz1DustInfo", 0, 2),
        (Kind::U, 3, true) => ("eud1DustInfo", 0, 2),
        (Kind::U, 4 | 5, false) => ("eug1DustInfo", 0, 1),
        (Kind::U, 4 | 5, true) => ("eug1DustInfo", 1, 2),
        (Kind::U, 6, false) => ("euc1DustInfo", 0, 1),
        (Kind::U, 6, true) => ("euc1DustInfo", 1, 2),
        (Kind::V, 1, false) => ("evm1DustInfo", 0, 2),
        (Kind::V, 3, false) => ("evr1DustInfo", 0, 4),
        (Kind::W, 2, false) => ("ewp1DustInfo", 0, 1),
        (Kind::W, 3, false) => ("ewi1DustInfo", 0, 2),
        _ => return None,
    };
    Some((InfoRef::new(table, row), n))
}

impl<W: MotionWorld + ?Sized> Motion<'_, '_, W> {
    /// `ccEnemy::actEscape()` (0x00415970): run straight from the target at
    /// 1.2 `maxSpd`, a fifth more or less.
    pub(super) fn run_away(&mut self, me: usize) {
        let m = self.en(me).max_spd;
        let r = rand_f(self.ai.cc, mul(K_0_2, m));
        let spd = add(add(m, r), mul(K_0_2, m));
        let turn = add(K_0_125, rand_f(self.ai.cc, K_0_2));
        let e = self.e(me);
        let away = pi_limit(add(PI, e.target_dirc));
        act_follow(e, away, turn, spd, K_0_04, ONE);
    }

    /// `ccEnemy::actEscape(float)` (0x00415a50), a gold goblin's: faster
    /// (by `zoom`) and straighter the nearer the target is within
    /// `atkRangeA`.
    fn run_away_by(&mut self, me: usize, zoom: F) {
        let range = self.think(me).atk_range_a;
        let e = self.en(me);
        let mut far = div(e.target_dist, range);
        if !le(far, ONE) {
            far = ONE;
        }
        if lt(far, 0) {
            far = 0;
        }
        let near = sub(ONE, far);
        let spd = add(e.max_spd, mul(zoom, mul(e.max_spd, near)));
        let away = pi_limit(add(PI, e.target_dirc));
        let far = sub(ONE, near);
        let r = rand_f(self.ai.cc, mul(K_0_2, far));
        let turn = add(r, mul(K_0_5, r));
        let off = rand_f2(self.ai.cc, mul(PI, far), mul(K_PI_10, far));
        act_follow(self.e(me), add(away, off), turn, spd, near, ONE);
    }

    /// `ccEnemy::moveEnemy()` (0x00412ff0): the step along `mdirc.z`, up to
    /// six times against the other bodies, each hit pushing it off and
    /// turning it the way it was pushed; the last push counts twice in the
    /// player's frame. The walls are not asked.
    pub(super) fn step(&mut self, me: usize) {
        const TURN: i32 = 256;
        let (pos, pos_p, width, height) = {
            let ch = &self.ai.scene.chars[me];
            (ch.pos, ch.pos_p, ch.base().width, ch.base().height)
        };
        let (mut speed, mut heading) = (self.en(me).speed, self.en(me).mdirc[2]);
        let (mut np, mut pp) = (pos, pos_p);
        let mut hits = 0;
        let mut push = None;
        while hits < 6 {
            pp = self.w.w2p(pos);
            pp[0] = add(pp[0], mul(speed, sinf(heading)));
            pp[1] = sub(pp[1], mul(speed, cosf(heading)));
            np = self.w.p2w(pp);
            let ground = self.w.land(np, GROUND_MASK);
            let e = self.ai.foes[me].as_mut().expect("an enemy's state");
            pp[2] = add(e.zoffs, ground);
            np[2] = pp[2];
            e.hit.pos = np;
            push = (self.w.collide(me, &mut e.hit) != 0).then_some(e.hit.offset);
            let Some(off) = push else { break };
            pp = vadd(pp, off);
            heading = set_dirc(heading, get_dirc(pos_p, pp), TURN);
            speed = mul(speed, sub(ONE, mul(K_0_001, e.hit.radius)));
            e.hit.radius = mul(e.hit.radius, K_0_9);
            e.hit.height = mul(e.hit.height, K_0_9);
            hits += 1;
        }
        if hits == 0 {
            self.e(me).hit_cnt = 0;
            let coin = self.cc() & 1 != 0;
            self.e(me).opt_flag1 = coin;
        } else {
            let e = self.e(me);
            e.hit_cnt = e.hit_cnt.wrapping_add(1);
        }
        let e = self.e(me);
        e.mdirc[2] = set_dirc(e.mdirc[2], heading, TURN);
        if let Some(off) = push {
            np = vadd(np, off);
            pp = vadd(pp, off);
            np[3] = ONE;
            pp[3] = ONE;
        }
        set_dist(&mut e.hit_spd, if push.is_some() { K_0_8 } else { ONE }, K_0_06);
        e.hit.radius = width;
        e.hit.height = div(height, K_2);
        e.hit.pos = np;
        let ch = &mut self.ai.scene.chars[me];
        ch.pos = np;
        ch.pos_p = pp;
    }

    /// `animEnemy`'s frame speed (0x004132d0): a walk's by its share of the
    /// row's `maxSpd`, else 1; at least a quarter, but for a middle boss's
    /// second model, whose floor lands on the first.
    pub(super) fn clip_steps(&self, me: usize) -> (u16, u16) {
        let tp = self.think(me);
        let e = self.en(me);
        if e.move_flag == 0 || eq(ONE, tp.anm_spd) {
            return (256, 256);
        }
        let step = fptoui(mul(tp.anm_spd, mul(K_256, div(e.speed, tp.max_spd)))) as u16;
        (step.max(64), step)
    }

    /// The race's `action()`: the act's clip, its steering, `moveFlag` while
    /// walking.
    pub(super) fn act(&mut self, me: usize) {
        let kind = Kind::of_row(self.ai.t, self.en(me).ene_id);
        if matches!(kind, Kind::Other(_)) {
            return;
        }
        if kind == Kind::E1 {
            let e = self.e(me);
            if e.anm_num == 7 && e.ene_type != 0 {
                e.target_dirc &= 0xffc0_0000;
            }
        }
        self.clip(me, kind);
        match kind {
            Kind::G => {
                if self.en(me).gold.flag && self.en(me).act_cnt & 1 != 0 && self.cc() & 1 != 0 {
                    self.ai.select_target_by(me, 0);
                    self.flush(me);
                }
                if self.en(me).gold.flag || !matches!(self.en(me).ene_type, 5 | 6) {
                    self.e(me).target_dirc &= 0xffe0_0000;
                }
            }
            Kind::U => {
                let low = (self.cc() & 3) + 18;
                let e = self.e(me);
                e.target_dirc = (((e.target_dirc as i32) >> low) << low) as u32;
            }
            // A box gives up closing in.
            Kind::T if self.en(me).act_num == act::CLOSE && self.en(me).act_cnt >= 49 => {
                let e = self.e(me);
                e.act_num = act::STOP;
                e.act_cnt = 0;
                return;
            }
            _ => {}
        }
        if let Some(g) = gait(kind, self.en(me)) {
            self.steer(me, kind, g);
        } else if kind == Kind::C && self.en(me).ene_type == 3 {
            if self.en(me).act_num == act::CLOSE {
                self.run_away(me);
            } else {
                self.move_ecs(me);
            }
        }
        match kind {
            Kind::U => self.bob_eu(me),
            Kind::W => self.bob_w(me),
            _ => {}
        }
        self.walk_flag(me);
    }

    /// The act's clip on its first frame, and an attack's or a flinch's
    /// end.
    fn clip(&mut self, me: usize, kind: Kind) {
        let act = self.en(me).act_num;
        match act {
            act::WAIT if kind == Kind::T => self.box_wait(me),
            act::WAIT => self.clip_on_start(me, 6),
            act::CLOSE..=act::RETURN if kind == Kind::T => self.box_walk(me),
            act::CLOSE..=act::RETURN => {
                self.clip_on_start(me, 7);
                let e = self.e(me);
                if kind == Kind::W && act == act::CHASE && e.act_cnt == 0 {
                    e.act_cnt = 1;
                }
            }
            act::STOP if kind == Kind::T && self.en(me).ene_type == 1 => self.clip_on_start(me, 12),
            act::ATTACK => self.attack_count(me),
            act::DAMAGE if matches!(kind, Kind::T | Kind::W) => self.flinch_8(me),
            act::DAMAGE => self.flinch_clip(me),
            act::DYING if kind == Kind::G => self.clip_on_start(me, 10),
            act::DYING => self.dying(me),
            _ => {}
        }
    }

    /// A race's movement by its plan.
    fn steer(&mut self, me: usize, kind: Kind, g: &Gait) {
        fn follow_by(e: &mut Enemy, to: F, spd: F, Pace(turn, accel, reduce): Pace) {
            act_follow(e, to, turn, spd, accel, reduce);
        }
        let tp = self.think(me);
        let e = self.e(me);
        let (target, to) = (e.target_flag, e.target_dirc);
        match e.act_num {
            act::WAIT if target => follow_by(e, to, 0, g.wait),
            act::WAIT => set_dist(&mut e.speed, 0, K_0_3),
            act::CLOSE if kind == Kind::G && e.gold.flag => {
                self.run_away_by(me, K_0_6);
                self.run_away_by(me, K_0_8);
            }
            act::CLOSE => {
                if g.coins && e.act_cnt == 0 {
                    self.coins(me);
                }
                self.run_away(me);
            }
            act::WANDER => {
                self.wander_by(me, g.stray);
                let e = self.e(me);
                follow_by(e, e.target_dirc, g.wander.0(e), g.wander.1);
            }
            act::CHASE if target => follow_by(e, to, e.max_spd, g.chase),
            act::RETURN => follow_by(e, e.base_dirc, g.home.0(e), g.home.1),
            act::STOP if target => follow_by(e, to, 0, g.stop),
            act::STOP => set_dist(&mut e.speed, 0, g.halt),
            act::ATTACK if target || (kind == Kind::L && e.ene_type == 3) => match g.lunge.filter(|l| (l.who)(e)) {
                Some(l) => {
                    if l.faces && e.atk_cnt == 0 {
                        e.mdirc[2] = to;
                        e.dirc[2] = to;
                    }
                    if (l.runs)(e, &tp) {
                        follow_by(e, to, (l.speed)(e), l.pace);
                    } else {
                        follow_by(e, to, 0, l.after);
                    }
                }
                None => {
                    // The empty chest leans in before it turns.
                    if e.ene_id == 239 {
                        follow_by(e, to, K_30, Pace(K_0_2, K_0_3, 0));
                    }
                    follow_by(e, to, 0, g.attack);
                }
            },
            // `flinch_8` has slowed these already.
            act::DAMAGE if matches!(kind, Kind::T | Kind::W) => {}
            act::DAMAGE => set_dist(&mut e.speed, 0, K_0_5),
            act::DYING if g.brakes => set_dist(&mut e.speed, 0, K_0_5),
            _ => {}
        }
    }

    /// The dust of the race's `exclusive()` or `note()`:
    /// `ccEnemyGenerateDust(n, info, this)` (0x00418940).
    pub(super) fn raise_dust(&mut self, me: usize, kind: Kind, note: bool) {
        if let Some((info, n)) = dust(kind, self.en(me).ene_type, note) {
            let at = DustAt { info: Some(info), n, ..self.dust_at(me) };
            self.call(me, Call::GenerateDust(at));
        }
    }

    /// Foe `me` breathes flame `param` from each of `slots`, its attack
    /// `atk` running at a target: `setBreath(param)`, asked for in the
    /// parameter's own frames. It looks at no transparency.
    fn breathe(&mut self, me: usize, slots: usize, atk: i16, param: InfoRef) {
        let e = self.en(me);
        if !e.target_flag || e.act_num != act::ATTACK || e.atk_num != atk {
            return;
        }
        let act_cnt = e.act_cnt;
        let p = blocks::br_param(self.ai.t.volume, param);
        let now = i32::from(act_cnt);
        if !(i32::from(p.start)..=i32::from(p.end)).contains(&now) || now & i32::from(p.mask) != 0 {
            return;
        }
        for slot in 0..slots {
            self.call(me, Call::BreathSet { slot, param, disp: true, transparency: ONE, act_cnt });
        }
    }

    /// `ccEnemyH::exclEHK` (0x00424ad0), `ccEnemyL::exclELW` (0x00426a10)
    /// and `exclELD` (0x00426af0): the fire breaths of a foe on show, a
    /// dog's both at once; a dragon rises in attack 4.
    pub(super) fn excl_breath(&mut self, me: usize, kind: Kind) {
        let e = self.e(me);
        if !e.disp_sw {
            return;
        }
        match (kind, e.ene_type) {
            (Kind::H, 3) => {
                for slot in 0..2 {
                    self.call(me, Call::BreathCtrl { slot });
                }
                self.breathe(me, 2, 4, EHK_BR_PARAM);
            }
            (Kind::L, 2) if e.breath => {
                self.call(me, Call::BreathCtrl { slot: 0 });
                self.breathe(me, 1, 4, InfoRef::new(EL_BR_PARAM, 2));
            }
            (Kind::L, 3) => {
                if e.act_num == act::ATTACK && e.atk_num == 4 && e.act_cnt < 190 {
                    set_dist(&mut e.yoffs, K_300, K_0_04);
                } else {
                    set_dist(&mut e.yoffs, 0, K_0_1);
                }
                if e.breath {
                    self.call(me, Call::BreathCtrl { slot: 0 });
                    self.breathe(me, 1, 4, InfoRef::new(EL_BR_PARAM, 0));
                    self.breathe(me, 1, 5, InfoRef::new(EL_BR_PARAM, 1));
                }
            }
            _ => {}
        }
    }
}
