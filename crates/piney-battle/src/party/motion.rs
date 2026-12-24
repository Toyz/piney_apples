//! The party's movement assembled: one [`Movement`] that performs every
//! movement call the party AI makes with the ported code: the following
//! ([`crate::party::follow::Follow`]), `PathFinding`
//! ([`crate::party::navi::Navi::path_finding`]), the movers
//! ([`crate::party::ai_move::perform`]), `PlayerAttack` ([`crate::party::kite::attack`]) and
//! `HitEnable` ([`World::hit_switch`]); the rest goes on to the world's own
//! runtime. It borrows the world once and is both the runtime and the world
//! a member's frame is handed: the queries go straight through to it.

use piney_data::volume::Volume;

use crate::geom::V4;
use crate::party::ai::{Call, Crew, Game, Parts, Runtime};
use crate::party::fellow::{FellowWorld, MotionTables};
use crate::party::follow::{Follow, FollowState};
use crate::party::navi::{Navi, NaviWorld, PathMap, TownMap, Way};
use crate::rand::Rng;
use crate::rules::exp::Party;
use crate::scene::Scene;
use crate::tables::Tables;
use crate::world::World;

/// What the party's movement keeps between frames: the following's
/// `aiOpenDirc`, the dungeon's path-finding map (`buf`, `buf2`,
/// `bufFlag`), the Root Town's landmarks.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Keep {
    pub follow: FollowState,
    pub path: PathMap,
    pub town: TownMap,
}

/// The party's movement for a frame, over the world `W` it borrows: the
/// movement calls performed here, every other call and query `W`'s own.
pub struct Movement<'a, W> {
    pub t: &'a Tables,
    pub mt: &'a MotionTables,
    /// `ccPartyManager`: Kite is member 0.
    pub party: &'a Party,
    /// `ccGame.area`: 0 the Root Town, 1 a field, 2 a dungeon.
    pub game: &'a Game,
    pub keep: &'a mut Keep,
    /// `ccSpcRegistryNum()` (gcmn 0x005a1620): the members registered.
    pub spc_registry_num: i32,
    pub world: &'a mut W,
}

/// The follow calls' world ([`Follow::world`]): `PathFinding` performed on
/// the member's navigation, every other call and query `W`'s.
struct PathRuntime<'a, W> {
    volume: Volume,
    area: i32,
    path: &'a mut PathMap,
    world: &'a mut W,
}

/// `ccNavi::PathFindingInDungeon(from, to)` (gcmn 0x005148e0) of `me`'s
/// AI, as [`crate::party::ai_move`]'s `Ctx::path_finding` does it.
fn path_finding(
    crew: &mut Crew,
    me: usize,
    area: i32,
    path: &mut PathMap,
    w: &mut dyn NaviWorld,
    from: V4,
    to: V4,
) -> Way {
    let Some(a) = crew.ais.get_mut(&me) else { return Way::None };
    let mut finish = a.navi_finish;
    let r = a.navi.path_finding(&mut finish, area, path, w, from, to);
    a.navi_finish = finish;
    r
}

impl<W: NaviWorld + Runtime> Runtime for PathRuntime<'_, W> {
    fn call(&mut self, call: Call, scene: &mut Scene, crew: &mut Crew, rng: &mut dyn Rng) -> i32 {
        match call {
            Call::PathFinding { me, from, to } => {
                path_finding(crew, me, self.area, self.path, &mut *self.world, from, to).code(self.volume)
            }
            other => self.world.call(other, scene, crew, rng),
        }
    }
    fn call_ctx(&mut self, call: Call, p: Parts<'_>) -> i32 {
        match call {
            Call::PathFinding { .. } => self.call(call, p.scene, p.crew, p.rng),
            other => self.world.call_ctx(other, p),
        }
    }
    fn w2p(&mut self, pos: V4) -> V4 {
        World::w2p(&mut *self.world, pos)
    }
}

impl<W: World> World for PathRuntime<'_, W> {
    crate::world_via!(world);
}

/// The runtime of the calls [`crate::party::ai_move`]'s movers make while they
/// hold the navigation map: the following (`ActInTown`'s `FollowPlayer`
/// and `LeavePlayer`), `HitEnable`, and the rest passed on. A path search
/// asked from here (a follow in a dungeon, which no mover makes) has no
/// map to search and is passed on as well. The movers' queries go to the
/// world ([`Runtime::navi`]).
struct Nested<'a, W> {
    t: &'a Tables,
    mt: &'a MotionTables,
    party: &'a Party,
    game: &'a Game,
    follow: &'a mut FollowState,
    world: &'a mut W,
}

impl<W: NaviWorld + Runtime> Runtime for Nested<'_, W> {
    fn call(&mut self, call: Call, scene: &mut Scene, crew: &mut Crew, rng: &mut dyn Rng) -> i32 {
        match call {
            Call::FollowPlayer { .. }
            | Call::LeavePlayer { .. }
            | Call::FollowTarget { .. }
            | Call::FollowTargetDirc { .. } => {
                let mut f = Follow {
                    t: self.t,
                    mt: self.mt,
                    party: self.party,
                    game: self.game,
                    state: &mut *self.follow,
                    world: &mut *self.world,
                };
                f.call(call, scene, crew, rng)
            }
            Call::HitEnable { ch } => {
                hit_enable(&mut *self.world, crew, ch);
                0
            }
            other => self.world.call(other, scene, crew, rng),
        }
    }
    fn call_ctx(&mut self, call: Call, p: Parts<'_>) -> i32 {
        match call {
            Call::FollowPlayer { .. }
            | Call::LeavePlayer { .. }
            | Call::FollowTarget { .. }
            | Call::FollowTargetDirc { .. }
            | Call::HitEnable { .. } => self.call(call, p.scene, p.crew, p.rng),
            other => self.world.call_ctx(other, p),
        }
    }
    fn w2p(&mut self, pos: V4) -> V4 {
        World::w2p(&mut *self.world, pos)
    }
    fn navi(&mut self) -> Option<&mut dyn NaviWorld> {
        Some(&mut *self.world)
    }
}

/// `ccCharHit::HitEnable()` (main 0x00153310) on `ch`'s `bodyHit`.
fn hit_enable(world: &mut impl World, crew: &mut Crew, ch: usize) {
    let s = crew.spc.entry(ch).or_default();
    world.hit_switch(ch, &mut s.body_hit, true);
}

impl<W: NaviWorld + Runtime> Movement<'_, W> {
    fn follow_call(&mut self, call: Call, scene: &mut Scene, crew: &mut Crew, rng: &mut dyn Rng) -> i32 {
        let mut pr = PathRuntime {
            volume: self.t.volume,
            area: self.game.area,
            path: &mut self.keep.path,
            world: &mut *self.world,
        };
        let mut f = Follow {
            t: self.t,
            mt: self.mt,
            party: self.party,
            game: self.game,
            state: &mut self.keep.follow,
            world: &mut pr,
        };
        f.call(call, scene, crew, rng)
    }
}

impl<W: NaviWorld + Runtime> Runtime for Movement<'_, W> {
    fn call(&mut self, call: Call, scene: &mut Scene, crew: &mut Crew, rng: &mut dyn Rng) -> i32 {
        match call {
            Call::FollowPlayer { .. }
            | Call::LeavePlayer { .. }
            | Call::FollowTarget { .. }
            | Call::FollowTargetDirc { .. } => self.follow_call(call, scene, crew, rng),
            Call::PathFinding { me, from, to } => {
                path_finding(crew, me, self.game.area, &mut self.keep.path, &mut *self.world, from, to)
                    .code(self.t.volume)
            }
            Call::HitEnable { ch } => {
                hit_enable(&mut *self.world, crew, ch);
                0
            }
            other => self.world.call(other, scene, crew, rng),
        }
    }

    fn call_ctx(&mut self, call: Call, p: Parts<'_>) -> i32 {
        match call {
            Call::FollowBeacon { .. }
            | Call::GoalBeacon { .. }
            | Call::ManualControl { .. }
            | Call::ActInTown { .. } => {
                let mut nested = Nested {
                    t: self.t,
                    mt: self.mt,
                    party: self.party,
                    game: self.game,
                    follow: &mut self.keep.follow,
                    world: &mut *self.world,
                };
                let mut nav = crate::party::ai_move::Nav {
                    path: &mut self.keep.path,
                    town: &self.keep.town,
                    spc_registry_num: self.spc_registry_num,
                };
                let mut ctx = p.ctx(&mut nested);
                crate::party::ai_move::perform(call, &mut ctx, &mut nav).unwrap_or(0)
            }
            Call::PlayerAttack { me, target, n } => {
                let mut ctx = p.ctx(self);
                crate::party::kite::attack(&mut ctx, me, target, n)
            }
            Call::FollowPlayer { .. }
            | Call::LeavePlayer { .. }
            | Call::FollowTarget { .. }
            | Call::FollowTargetDirc { .. }
            | Call::PathFinding { .. }
            | Call::HitEnable { .. } => self.call(call, p.scene, p.crew, p.rng),
            other => self.world.call_ctx(other, p),
        }
    }

    fn w2p(&mut self, pos: V4) -> V4 {
        World::w2p(&mut *self.world, pos)
    }

    fn navi(&mut self) -> Option<&mut dyn NaviWorld> {
        Some(&mut *self.world)
    }
}

impl<W: World> World for Movement<'_, W> {
    crate::world_via!(world);
}

impl<W: NaviWorld> NaviWorld for Movement<'_, W> {
    fn map_2d_info(&mut self) -> [i32; 3] {
        self.world.map_2d_info()
    }
    fn map_2d(&mut self) -> &[u8] {
        self.world.map_2d()
    }
    fn route_search_by_map(&mut self, navi: &mut Navi, finish: &mut i16, start: V4, goal: V4) -> i32 {
        self.world.route_search_by_map(navi, finish, start, goal)
    }
    fn navi_point(&mut self, name: i16) -> V4 {
        self.world.navi_point(name)
    }
    fn marker(&mut self, k: i32) -> V4 {
        self.world.marker(k)
    }
}

impl<W: FellowWorld> FellowWorld for Movement<'_, W> {
    fn trans_mode(&mut self) -> bool {
        self.world.trans_mode()
    }
    fn trans_center(&mut self) -> V4 {
        self.world.trans_center()
    }
    fn event_area(&mut self) -> bool {
        self.world.event_area()
    }
    fn draw(&mut self, who: usize) -> bool {
        self.world.draw(who)
    }
}
