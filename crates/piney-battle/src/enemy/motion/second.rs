//! How the foes of Japan's Vol. 2 step (gcmn 0x00430b00 of that disc) and
//! raise dust. Between Vol. 1, whose foes never look at the walls, and
//! America's Vol. 1, whose foes swerve along them, these stop half way up to
//! a wall and turn back. What only differs in a rate or a rule is switched
//! where it stands. The differences are in docs/engine/japanese-vol2.md
//! ("The foes").

use super::*;

/// The dust `exclusive()` raises every frame (`note` false) and `note()` on
/// notes 1 and 2: Vol. 1's, with the rows of the races' new types, Vol. 1's
/// last dog and lizard types being America's fourth.
fn dust(kind: Kind, ty: i16, note: bool) -> Option<(InfoRef, i32)> {
    let (table, row, n) = match (kind, ty, note) {
        (Kind::E1, 5, false) => ("e1h1DustInfo", 0, 3),
        (Kind::E1, 5, true) => ("e1h1DustInfo", 3, 2),
        (Kind::A, 4, false) => ("eak1DustInfo", 0, 4),
        (Kind::D, 4, false) => ("ede1DustInfo", 0, 5),
        (Kind::D, 4, true) => ("ede1DustInfo", 5, 1),
        (Kind::F, 4, false) => ("efe1DustInfo", 0, 2),
        (Kind::F, 4, true) => ("efe1DustInfo", 2, 1),
        (Kind::U, 5, false) => ("eugzDustInfo", 0, 5),
        (Kind::U, 5, true) => ("eugzDustInfo", 5, 2),
        (Kind::V, 4, false) => ("evg1DustInfo", 0, 3),
        (Kind::L, 3, _) => return None,
        (Kind::H | Kind::L, 4, _) => return first::dust(kind, 3, note),
        _ => return first::dust(kind, ty, note),
    };
    Some((InfoRef::new(table, row), n))
}

impl<W: MotionWorld + ?Sized> Motion<'_, '_, W> {
    /// The dust of the race's `exclusive()` or `note()` on Japan's Vols. 1
    /// and 2: `ccEnemyGenerateDust(n, info, this)` (0x00437370; Vol. 1
    /// 0x00418940).
    pub(super) fn raise_dust(&mut self, me: usize, kind: Kind, note: bool) {
        let ty = self.en(me).ene_type;
        let row = if self.first() { first::dust(kind, ty, note) } else { dust(kind, ty, note) };
        if let Some((info, n)) = row {
            let at = DustAt { info: Some(info), n, ..self.dust_at(me) };
            self.call(me, Call::GenerateDust(at));
        }
    }

    /// `ccEnemy::moveEnemy()` (0x00430b00): the step along `mdirc.z`, tried
    /// up to six times against the other bodies, then the walls: into one, it
    /// goes half way up to it, back when it is already within its width, and
    /// turns half way round to where that took it.
    pub(super) fn step_by_walls(&mut self, me: usize) {
        let (pos, width, height) = {
            let ch = &self.ai.scene.chars[me];
            (ch.pos, ch.base().width, ch.base().height)
        };
        let e = self.e(me);
        let fast = div(e.speed, K_30);
        let mut turn = 128;
        if !le(fast, ONE) {
            e.hit.radius = mul(e.hit.radius, add(K_0_6, fast));
            if !le(e.hit.radius, K_600) {
                e.hit.radius = K_600;
            }
            turn = 32;
        }
        let (mut speed, mut heading) = (e.speed, e.mdirc[2]);
        let mut to = [0; 4];
        let mut hits = 0;
        let mut blocked = false;
        while hits < 6 {
            let mv = [mul(speed, sinf(heading)), neg(mul(speed, cosf(heading))), 0, 0];
            let mut pp = vadd(self.w.w2p(pos), mv);
            pp[3] = ONE;
            to = self.w.p2w(pp);
            let zoffs = self.en(me).zoffs;
            to[2] = sub(to[2], zoffs);
            to[2] = add(zoffs, self.w.land(to, GROUND_MASK));
            let e = self.ai.foes[me].as_mut().expect("an enemy's state");
            e.hit.pos = to;
            blocked = self.w.collide(me, &mut e.hit) != 0;
            if !blocked {
                break;
            }
            to = vadd(vadd(mv, e.hit.offset), pos);
            to[3] = ONE;
            heading = set_dirc(heading, get_dirc(pos, to), turn);
            speed = mul(speed, sub(ONE, mul(K_WIDTH_DRAG, width)));
            e.hit.radius = mul(e.hit.radius, K_0_9);
            if !lt(height, K_300) {
                e.hit.height = mul(e.hit.height, K_0_9);
            }
            hits += 1;
        }
        let pp = self.w.w2p(pos);
        let np = self.w.p2w(pp);
        let half = div(height, K_2);
        let raised = |mut v: V4| {
            v[2] = add(v[2], half);
            v
        };
        let room = self.w.line(raised(np), raised(to), WALL_MASK, 1);
        let wall = !eq(MINUS_ONE, room);
        let mv = if wall {
            let mut room = sub(room, width);
            if !le(room, 0) {
                room = mul(room, K_0_5);
            }
            let mut way = vsub(to, np);
            way[2] = 0;
            vscale(normalize(way), room)
        } else {
            vsub(to, np)
        };
        let (np, pp) = (vadd(np, mv), vadd(pp, mv));
        let e = self.e(me);
        if wall {
            set_rad(&mut e.mdirc[2], get_dirc(to, np), K_0_5);
        } else if hits != 0 {
            e.mdirc[2] = set_dirc(e.mdirc[2], heading, turn >> 1);
        }
        if wall || hits != 0 {
            e.hit_cnt = e.hit_cnt.wrapping_add(1);
        } else {
            e.hit_cnt = 0;
            let coin = self.cc() & 1 != 0;
            self.e(me).opt_flag1 = coin;
        }
        let e = self.e(me);
        set_dist(&mut e.hit_spd, if wall || blocked { K_0_8 } else { ONE }, K_0_06);
        e.hit.radius = width;
        e.hit.height = half;
        e.hit.pos = np;
        let ch = &mut self.ai.scene.chars[me];
        ch.pos = np;
        ch.pos_p = pp;
    }
}
