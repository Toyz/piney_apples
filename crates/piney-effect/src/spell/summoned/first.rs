//! What the summons of levels 3 and 4 do in their own way on Vol. 1 of Japan
//! (gcmn 0x004a4c70-0x004b1980 of that disc). The creature waits for the
//! magic circle to be gone, no creature strikes anything (the spell's own
//! system does), and the dark's and the none's fly along one curve each.
//! The rest is switched where it stands ([`Cx::first`]).

use super::*;

/// The point at `t` of the curve over four points of the world, worked out
/// round the player.
fn on_curve(cx: &Cx, points: [V4; 4], t: F) -> V4 {
    let (player, bounds) = (cx.host.player_pos(), cx.host.bounds());
    let mut p = ee::apply(&points.map(|p| space::w2p(p, player, bounds)), bernstein(cx, t));
    p[3] = ONE;
    space::p2w(p, player, bounds)
}

/// `(cos a, sin a)` times `d`.
fn round(d: F, a: F) -> [F; 2] {
    [ee::mul(d, ee::cosf(a)), ee::mul(d, ee::sinf(a))]
}

impl SummonsSystem {
    /// `ccSummonsSystemElement::Main` (gcmn 0x004a5330): the magic circle to
    /// its end, and only then the creature.
    pub(super) fn main_first(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx) {
        match self.base.proccess {
            0 => {
                let Some(p) = self.circle else { return };
                let Some(Element::Draw(c)) = cx.spells.elements.get_ptr_mut(p) else { return };
                match c.base.status {
                    [1, ..] => {
                        if self.base.count == 60 {
                            fade_circle(c);
                        }
                        self.base.count += 1;
                    }
                    [3, 1, ..] => {
                        c.base.del_flag = 1;
                        self.circle = None;
                        self.base.proccess = 1;
                    }
                    _ => {}
                }
            }
            1 if self.summon.base().del_flag == 0 => self.summon.main(ctrl, cx),
            1 => self.base.del_flag = 1,
            _ => {}
        }
    }
}

impl Summoned {
    /// A bubble as it bursts (`ccWaterSummonsElement::Level4`, gcmn
    /// 0x004aa130), the `i`th.
    pub(super) fn burst_bubble(ctrl: &mut EffectCtrl, cx: &mut Cx, i: usize, pos: V4, tp: V4) {
        let mut r = VF0;
        r[0] = ee::deg2rad(-16384);
        r[2] = cx.rand_f(PI);
        debris::eff_radiate_something(ctrl, cx, Burst { p: pos, r, v: 0x4234_0000, n: 12 }, attr::WATER);
        debris::eff_radiate_something2(ctrl, cx, Burst { p: pos, r, v: 0x4234_0000, n: 28 }, attr::WATER);
        if i & 3 == 0 {
            cx.raise(Event::Sound3d { se: 35, pos: tp });
            cx.raise(Event::Sound3dNote { se: 66, pos: tp, note: 52 });
        }
        if i & 1 != 0 {
            element_shock(cx, pos, attr::WATER);
            shake_noise(cx, tp);
        }
    }

    /// `ccDarkSummonsElement::Main` (gcmn 0x004ab9a0): the bats of level 3
    /// or the light balls of level 4 for 120 frames, then until the last is
    /// home.
    pub(super) fn dark_main_first(&mut self, cx: &mut Cx) {
        let idle = match self.base.level {
            3 => self.fly_bats(cx),
            4 => self.fly_balls(cx),
            _ => return,
        };
        let SummonKind::Dark { dark_ball, .. } = &mut self.kind else { return };
        dark_ball.main(cx);
        let count = self.base.count;
        if count >= 120 {
            if idle {
                self.base.del_flag = 1;
            }
        } else if self.base.level == 3 {
            if count & 0x20 == 0 {
                self.send_bat(cx);
            }
        } else if count & 15 == 0 {
            let n = (cx.cc_rand() & 3).wrapping_abs() + 1;
            self.send_balls(cx, n);
            if let SummonKind::Dark { smoke_generate_se_one: se @ 0, .. } = &mut self.kind {
                *se = 1;
                cx.raise(Event::Sound3dNote { se: 174, pos: self.t_pos, note: 36 });
            }
        }
        if self.base.level == 3
            && count - self.base.proccess == 60
            && let SummonKind::Dark { bat_shock_se, .. } = &mut self.kind
        {
            *bat_shock_se = 0;
        }
        self.base.count += 1;
    }

    /// The bats a step along; true when none is out. One that gets there is
    /// free to fly again.
    fn fly_bats(&mut self, cx: &mut Cx) -> bool {
        let tp = self.t_pos;
        let (player, bounds) = (cx.host.player_pos(), cx.host.bounds());
        let SummonKind::Dark { bats: Some(bats), bat_shock_se, .. } = &mut self.kind else { return true };
        let mut idle = true;
        for (i, b) in bats.iter_mut().enumerate().filter(|(_, b)| b.status != 0) {
            idle = false;
            b.elm.main(cx);
            let Animate { pos, dirc, sp, ep, .. } = b.elm.base.anim;
            let p = on_curve(cx, [sp, b.cp[0], b.cp[1], ep], b.t);
            if !ee::lt(b.t, ONE) {
                b.status = 0;
                ring::eff_summon_ring_element(cx, pos, dirc, 194);
                if *bat_shock_se == 0 {
                    cx.raise(Event::Sound3dNote { se: 187, pos: tp, note: 72 });
                    *bat_shock_se = 1;
                    self.base.proccess = self.base.count;
                }
                if i & 3 == 0 {
                    cx.raise(Event::Sound3dNote { se: 170, pos: tp, note: 52 });
                }
            }
            b.t = ee::add(b.t, 0x3cf5_c28f);
            let (from, to) = (space::w2p(pos, player, bounds), space::w2p(p, player, bounds));
            let up = ee::atan2f(ee::sub(from[2], to[2]), ee::get_dist(cx.assets.volume, from, to));
            let an = &mut b.elm.base.anim;
            an.dirc = [0, up, piney_battle::geom::get_dirc(from, to), ONE];
            an.pos = p;
        }
        idle
    }

    /// `EntryBat()` (gcmn 0x004ac430): a free bat off from the summons'
    /// point to its end, by two points 500-1000 out.
    fn send_bat(&mut self, cx: &mut Cx) {
        let (pos, ep) = (self.base.anim.pos, self.base.anim.ep);
        let (player, bounds) = (cx.host.player_pos(), cx.host.bounds());
        let SummonKind::Dark { bats: Some(bats), bat_generate_se, bat_shock_se, .. } = &mut self.kind else {
            return;
        };
        let Some(b) = bats.iter_mut().find(|b| b.status == 0) else {
            *bat_generate_se = 0;
            *bat_shock_se = 0;
            return;
        };
        let mut r = VF0;
        r[1] = ee::from_int(thunder::fptosi(cx.rand_f(PI)).wrapping_abs());
        r[2] = cx.rand_f(PI);
        let d = ee::add(0x43fa_0000, ee::from_int(thunder::fptosi(cx.rand_f(0x43fa_0000)).wrapping_abs()));
        let pp = space::w2p(pos, player, bounds);
        let turns = [vu0::rot_matrix(&vu0::UNIT, r), vu0::rot_matrix_z(&vu0::UNIT, r[2])];
        b.cp = turns.map(|m| space::p2w(ee::vadd(pp, ee::apply(&m, [d, 0, 0, ONE])), player, bounds));
        let an = &mut b.elm.base.anim;
        (an.pos, an.sp, an.ep) = (pos, pos, ep);
        an.scale[..3].fill(0x4040_0000);
        b.status = 1;
        b.t = 0;
        if *bat_generate_se == 0 {
            *bat_generate_se = 1;
            cx.raise(Event::Sound3d { se: 63, pos: self.t_pos });
        }
    }

    /// The light balls a step along, each bursting as it gets there; true
    /// when none is out.
    fn fly_balls(&mut self, cx: &mut Cx) -> bool {
        let tp = self.t_pos;
        let SummonKind::Dark { balls: Some(balls), .. } = &mut self.kind else { return true };
        let mut idle = true;
        for b in balls.iter_mut().filter(|b| b.status != 0) {
            idle = false;
            b.elm.main(cx);
            let Animate { sp, ep, .. } = b.elm.base.anim;
            if !ee::lt(b.t, ONE) {
                b.status = 0;
                drawelm::eff_explode3(cx, ep, VF0, ONE, 4);
                if let DrawKind::LightBall { gp_ball, .. } = b.elm.kind {
                    pause(cx, gp_ball, true);
                }
                shake_noise(cx, tp);
                cx.raise(Event::Sound3d { se: 57, pos: tp });
                cx.raise(Event::Sound3dNote { se: 35, pos: tp, note: 55 });
            }
            b.elm.base.anim.pos = on_curve(cx, [sp, b.cp[0], b.cp[1], ep], b.t);
            b.t = ee::add(b.t, 0x3cf5_c28f);
        }
        idle
    }

    /// `EntryBall(n)` (gcmn 0x004ac100): n free balls off, up 500 from the
    /// summons' point, out 500-1000 and down to within 300 of its end.
    fn send_balls(&mut self, cx: &mut Cx, n: i32) {
        let (pos, end) = (self.base.anim.pos, self.base.anim.ep);
        let (player, bounds) = (cx.host.player_pos(), cx.host.bounds());
        let SummonKind::Dark { balls: Some(balls), .. } = &mut self.kind else { return };
        for b in balls.iter_mut().filter(|b| b.status == 0).take(n as usize) {
            let z = cx.rand_f(PI);
            // Drawn and dropped.
            cx.rand_f(0x43fa_0000);
            let up = ee::vadd(space::w2p(pos, player, bounds), [0, 0, 0x43fa_0000, ONE]);
            b.cp[0] = space::p2w(up, player, bounds);
            let [x, y] = round(thunder::add_abs(500.0, cx.rand_f(0x43fa_0000)), z);
            b.cp[1] = ee::vadd(b.cp[0], [x, y, 0, ONE]);
            let [x, y] = round(ee::fabsf(cx.rand_f(0x4396_0000)), z);
            let an = &mut b.elm.base.anim;
            (an.pos, an.sp, an.ep) = (pos, pos, end);
            an.ep[0] = ee::add(end[0], x);
            an.ep[1] = ee::add(end[1], y);
            b.status = 1;
            b.t = 0;
            if let DrawKind::LightBall { gp_ball, .. } = b.elm.kind {
                pause(cx, gp_ball, false);
            }
        }
    }

    /// `ccGoblinSummonsElement::Main`'s level 4 (gcmn 0x004af290): every star
    /// that lands bursts with a ring of any colour and debris.
    pub(super) fn stars_main_first(&mut self, ctrl: &mut EffectCtrl, cx: &mut Cx) {
        let tp = self.t_pos;
        let SummonKind::Goblin { gen_pos, elements: Some(els), .. } = &mut self.kind else { return };
        let mut idle = true;
        for e in els.iter_mut().filter(|e| e.status != 0) {
            idle = false;
            let p = on_curve(cx, [*gen_pos, e.cp[0], e.cp[1], e.ep], e.t);
            e.t = ee::add(e.t, e.spd);
            if !ee::le(e.t, ONE) {
                let colour = (cx.cc_rand() & 7).wrapping_abs();
                let mut r = random_turn(cx);
                e.status = 0;
                pause(cx, e.gp, true);
                ring::eff_summon_ring_element(cx, e.ep, r, 190 + colour);
                drawelm::eff_explode3(cx, e.ep, VF0, 0x4000_0000, -1);
                shake_noise(cx, tp);
                r[0] = ee::deg2rad(-16384);
                debris::eff_radiate_something2(ctrl, cx, Burst { p: e.pos, r, v: 0x4234_0000, n: 16 }, -1);
                eff_skill_break_se(cx, tp, attr::FIRE);
            }
            e.pos = p;
            e.star.base.anim.pos = p;
            e.star.main(cx);
            if let Some(g) = e.gp {
                follow(cx, g, p);
            }
        }
        self.base.count += 1;
        if self.base.count <= 60 {
            if self.base.count & 0x1f != 0 {
                self.goblin_entry(cx, 3);
            }
        } else if idle {
            self.base.del_flag = 1;
        }
    }
}
