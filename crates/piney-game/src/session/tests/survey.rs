//! A survey of the story's main events (Infection's 1-31, Mutation's
//! 101-116): each `--mode story:N` start driven by the story autopilot
//! ([`StoryPilot`]) for a while, with what it reached and any panic. A
//! diagnostic: `cargo test --release -p piney-game story_survey -- --ignored
//! --nocapture`. `PINEY_SURVEY_ONLY=N` one start, `PINEY_SURVEY_FRAMES` the
//! frames, `PINEY_SURVEY_CALLS` the last host calls, `PINEY_SURVEY_GOD` the
//! party kept up (and the infection at 0), `PINEY_DEBUG_PILOT` the pilot's trace.

use piney_battle::boss::defs;
use piney_battle::enemy::ai::act as enemy_act;
use piney_world::area::SceneTarget;
use piney_world::area::kind;
use piney_world::world::CharId;

use super::shrine::Walker;
use super::*;

/// The story autopilot with the walks: [`story_player`] in the towns, on
/// the desktop and the top page, and whenever an event or a menu holds
/// Kite; in a field whose dungeon the story wants ([`story_wants`]), Kite
/// to the entrance's middle and on west down its steps (as
/// `walk_into_dungeon`); in a dungeon, to the room of the event point the
/// story wants ([`Walker`]).
#[derive(Clone)]
pub(super) struct StoryPilot {
    /// Playing with no aid (no god): the grinding, the boxes, the rests
    /// and the fights in any field, as a player who has no god plays.
    /// Off, the pilot keeps to the story's way, as under god.
    pub(super) unaided: bool,
    walker: Walker,
    /// The way to the entrance's door cells, next point first, and where
    /// Kite stood at the last check.
    path: Vec<[f32; 2]>,
    /// The town walk: the place walked to, and its walker.
    town_walk: Option<([f32; 2], super::town_walk::TownWalker)>,
    mark: Option<[f32; 2]>,
    /// The same for the walk to a field's Data Bug.
    chase: Vec<[f32; 2]>,
    chase_mark: Option<[f32; 2]>,
    /// The golden goblin run after ([`Self::approach_foe`]), kept to while
    /// it lives: turning to whichever is nearest loses them all. Where and
    /// when the last check of the rush found Kite, and until when he goes
    /// round a wall that stopped it.
    quarry: Option<usize>,
    rush_mark: Option<(u64, [f32; 2])>,
    detour_until: u64,
    /// Until when, and to which side (1 or -1, a right angle off the
    /// way), the walk to a dungeon goes round what stopped it.
    sidestep: (u64, f32),
    /// [`Self::walk_after`] found him stopped at its last check.
    chase_held: bool,
    /// The fight's action under way, whether its menus have opened, when
    /// it began; when the last one ended; this fight's Skills! (false) or
    /// Magic! (true) order, once out; the target menu's presses toward a
    /// boss's core.
    action: Option<Action>,
    opened: bool,
    began: u64,
    ended: Option<u64>,
    skills_ordered: Option<bool>,
    target_tries: u32,
    /// The frame, and when First Aid! last went out.
    now: u64,
    first_aid_at: Option<u64>,
    /// A foe of this room has held the walk (see [`Walker::held`]): any
    /// foe's broken protect is drained then, not only a boss's.
    held: bool,
    /// In a field: the event NPCs spoken to here (`add_target`s stay on
    /// the list after), the one just spoken to and when, and the place.
    talked: Vec<i32>,
    talking: Option<(i32, u64)>,
    talk_place: Option<(i32, i32)>,
    /// In a town: the same for its event NPCs, and the town.
    town_talked: Vec<CharId>,
    town_talking: Option<(CharId, u64)>,
    talk_town: Option<i32>,
    /// In a field or dungeon the story wants nothing of: since when, and
    /// whether the pilot is on its way out (PERSONAL, Gate Out).
    idle_since: Option<u64>,
    gating: bool,
    /// Rooms whose box or statue for a wanted item was found opened:
    /// field, dungeon, floor, room.
    statues_done: Vec<(i32, i32, i32, i32)>,
    /// Since when the pilot has stood in such a room finding nothing to open.
    nothing_since: Option<((i32, i32, i32, i32), u64)>,
    /// Since when he has stood in a wanted event point's room (see
    /// [`Self::open_point_statue`]).
    point_since: Option<((i32, i32, i32, i32), u64)>,
    /// What Kite carries out of town (bought there when short), the fields
    /// whose foes it was weighed for (once each), and whether he is on his
    /// way out of one to buy it ([`Self::provision`]).
    buys: Vec<Buy>,
    /// What Kite sells in town, down to the `carry` kept.
    sells: Vec<Buy>,
    stocked: Vec<i32>,
    /// The town and frame a shop goal began, and a town whose shop the
    /// walk did not reach in [`SHOP_TRIES`] frames (its stock given up
    /// until the next town).
    shop_since: Option<(i32, u64)>,
    no_shop: Option<i32>,
    /// The strongest common foe met in this field and its dungeon (the
    /// field's number and the level), which the grinding keeps above.
    seen: Option<(i32, i16)>,
    /// A grinding exit asked for (the area and when), and an area where
    /// one did not come within [`GRIND_EXIT`] frames (the tutorial's field
    /// has no Gate Out): no grinding there.
    pub(super) grind_exit: Option<((i32, i32), u64)>,
    pub(super) no_grind: Option<(i32, i32)>,
    /// The area whose magic portals the grinding has seen: only from such
    /// an area is the way out and back taken (the tutorial's field has
    /// none, and its lessons want no detour).
    pub(super) had_portals: Option<(i32, i32)>,
    /// The last [`Self::grinding`] found the party below its foes, well or
    /// not: then no walk to the story's goal (its fight) until it is.
    grind_wanted: bool,
    /// The grinding was on when last weighed (or its fight still goes on).
    ground_last: bool,
    /// The falls in the party while grinding: the area, how many, and
    /// whether someone was down when last weighed.
    falls: (Place2, u32, bool),
    /// Boxes walked to: the one now (field, floor, room, index) and since
    /// when, and those given up.
    box_since: Option<((i32, i32, i32, usize), u64)>,
    boxes_tried: Vec<(i32, i32, i32, usize)>,
    /// The levels the gate shows the story areas at (`ccAnalyzeEnemyList`
    /// of the field and its dungeon's floors), by (server, area).
    needs: std::collections::HashMap<(i32, i32), i16>,
    /// An area to grind in before a stretch the story wants Kite alone
    /// for, and Kite's level wanted there ([`LONE_OVER`] above that
    /// stretch's area).
    pub(super) detour: Option<i16>,
    /// The detour asked for in town, and since when.
    detour_since: Option<(i16, u64)>,
    /// Since when the members are held back with no protect broken; the
    /// field where that has gone on [`HOLD_TRIES`] frames.
    hold_since: Option<u64>,
    hold_failed: Option<Place2>,
    lone_target: i16,
    /// Detour areas with nothing to fight, and those where the grinding
    /// found portals.
    pub(super) barren: Vec<i16>,
    /// In a field: the foes chased (index, HP then, since when), and those
    /// let be (see [`Self::approach_foe`]).
    field_fought: (Place2, Vec<(usize, i16, u64)>),
    field_hopeless: Vec<usize>,
    /// The Virus Cores (`itemTbl` category 15, A-H) the next gated area's
    /// protect asks more of than Kite holds: (core, how many short).
    pub(super) cores_short: Vec<(i16, i32)>,
    /// The cores the gated area asks, whole (core, count), and whether the
    /// detour is a farm for them.
    cores_need: Vec<(i16, i32)>,
    farming: bool,
    /// The field (area, field) whose portals these are, those given up
    /// on, and the one walked to and since when.
    portals_tried: (Place2, Vec<usize>, Option<(usize, u64)>),
    ground: Vec<i16>,
    pub(super) leaving: bool,
    /// In a boss fight: the party's HP as last seen, what each member lost
    /// a frame over the last second, and the most a member lost in one
    /// second, which the pilot heals ahead of (a player learns the boss's
    /// hits; a Pha spell lands in three blows ten frames apart).
    party_hp: Vec<i16>,
    losses: std::collections::VecDeque<Vec<i32>>,
    worst_hit: i32,
}

/// A field or dungeon by (area kind, field).
type Place2 = (i32, i32);
/// Virus Cores by (core, count).
type Cores = Vec<(i16, i32)>;

/// What the pilot does in a fight through the menus.
#[derive(Clone, Copy, Debug)]
enum Action {
    /// A CHAT order to both members: the page and row (Skill Usage 0:
    /// Skills! 0, First Aid! 1).
    Chat { page: i16, row: i16 },
    /// CHAT's Members page: member `slot` to use `skill` from a page of
    /// his skills (magic 1, recovery 2) on the target's row (Designate
    /// Skill).
    Designate { slot: usize, page: i16, skill: i16, target: i16 },
    /// Kite's own skill from a page of Skills (attack 0, magic 1,
    /// recovery 2), at the target's row, or the one the menu offers.
    Skill { page: i16, skill: i16, target: Option<i16> },
    /// Kite's item (Items, the first page) on the target's row.
    Item { cat: i8, id: i16, target: i16 },
    /// Kite's weapon `id` from the bag worn (Equipment, menu 63, page 0).
    Equip { id: i16 },
}

impl Action {
    /// A heal, revive, cure or soul: before a walk after the foe.
    fn mends(self) -> bool {
        matches!(
            self,
            Action::Item { .. }
                | Action::Designate { page: 2, .. }
                | Action::Skill { page: 2, .. }
                | Action::Chat { page: 0, row: 1 }
        )
    }
}

/// The recovery Kite carries or knows: Repth, a Healing Potion,
/// Resurrect, a Mage's Soul.
const REPTH: i16 = 150;
const DATA_DRAIN: i16 = 2;
const RIP_MAEN: i16 = 180;
const POTION: (i8, i16) = (10, 1);
/// `ccSkillParam.type`'s recovery bit.
const HEAL: u32 = 0x40000;
const RESURRECT: (i8, i16) = (10, 5);
/// Rip Synk (the Restorative's): charm, confusion, sleep and curse cured.
const RIP_SYNK: i16 = 179;
const RESTORATIVE: (i8, i16) = (10, 4);
const MAGES_SOUL: (i8, i16) = (10, 18);
/// A Speed Charm (`itemTblD` row 56): Ap Do (177), haste for 9000 frames.
const SPEED_CHARM: (i8, i16) = (11, 56);
/// The HP one of the Repth heals mends (Repth and La Repth 150, Ol and
/// Ola Repth 400, Pha and Phal Repth all of it), on someone of `max` HP.
fn heal_amount(skill: i16, max: i32) -> i32 {
    match skill {
        150 | 153 => 150,
        151 | 154 => 400,
        152 | 155 => max,
        _ => 0,
    }
}

/// Of the heals in `list` that `sp` pays for, the cheapest that mends
/// `missing` HP of `max`, else the one that mends most: a Repth's 150 is
/// nothing against blows of 600.
fn pick_heal(items: &piney_fieldui::items::ItemTables, list: &[i16], sp: i16, missing: i32, max: i32) -> Option<i16> {
    let cost = |x: i16| items.skill(i32::from(x)).map_or(i32::MAX, |p| p.cost);
    let usable: Vec<i16> =
        list.iter().copied().filter(|&x| x >= 0 && heal_amount(x, max) > 0 && cost(x) <= i32::from(sp)).collect();
    usable
        .iter()
        .copied()
        .filter(|&x| heal_amount(x, max) >= missing)
        .min_by_key(|&x| cost(x))
        .or_else(|| usable.iter().copied().max_by_key(|&x| heal_amount(x, max)))
}

/// What Kite keeps on him, bought in town with the gold the fights bring,
/// as a player stocks up: revives first, then heals, then souls.
/// Quarantine's towns sell no Healing Potion, but the Recovery Drink.
/// Heals before revives: a level-1 party's gold goes on Health Drinks
/// (100 GP, 150 HP), left out of the stock once Kite has 400
/// HP or more.
const STOCK: [((i8, i16), i32); 5] =
    [(HEALTH_DRINK, 10), (POTION, 10), (RECOVERY_DRINK, 10), (RESURRECT, 6), (MAGES_SOUL, 6)];
const HEALTH_DRINK: (i8, i16) = (10, 0);
const RECOVERY_DRINK: (i8, i16) = (10, 23);
/// Frames a walk to a town's shop is given (Mutation's Dun Loireag's
/// item shop, behind its gate, is out of the walk's reach).
const SHOP_TRIES: u64 = 3000;
/// The levels the grinding keeps the party over the strongest common foe
/// it has met here.
const GRIND_OVER: i16 = 3;

/// The frames the members are held back for a drain with no protect
/// broken, before the field's foes are fought as any others.
const HOLD_TRIES: u64 = 3600;

/// The frames in town a detour is asked for before it is given up.
const DETOUR_TRIES: u64 = 6000;

/// The falls in the party that end the grinding in an area.
const GRIND_FALLS: u32 = 2;
/// The levels a lone Kite is kept over the level his stretch's area is
/// shown at: field 18's three level-7 foes felled him at 7.
const LONE_OVER: i16 = 4;
/// Frames the walk to one field portal is given (out of reach behind a
/// cliff, it is passed by).
const PORTAL_TRIES: u64 = 6000;
/// Frames a grinding exit is given before the area's grinding is dropped.
const GRIND_EXIT: u64 = 1500;
/// The blows a Speed Charm's haste (9000 frames) lands on golden goblins,
/// about: 27 in 14,000 frames on GOB3-1's, 37 in 18,000 on GOB3-4's.
const BLOWS_A_CHARM: i32 = 15;

impl Default for StoryPilot {
    fn default() -> Self {
        StoryPilot {
            unaided: false,
            walker: Walker::wary(),
            path: Vec::new(),
            town_walk: None,
            mark: None,
            chase: Vec::new(),
            chase_mark: None,
            quarry: None,
            rush_mark: None,
            detour_until: 0,
            sidestep: (0, -1.0),
            chase_held: false,
            action: None,
            opened: false,
            began: 0,
            ended: None,
            skills_ordered: None,
            target_tries: 0,
            now: 0,
            first_aid_at: None,
            held: false,
            talked: Vec::new(),
            talking: None,
            talk_place: None,
            town_talked: Vec::new(),
            town_talking: None,
            talk_town: None,
            idle_since: None,
            gating: false,
            statues_done: Vec::new(),
            nothing_since: None,
            point_since: None,
            buys: Vec::new(),
            sells: Vec::new(),
            stocked: Vec::new(),
            shop_since: None,
            no_shop: None,
            seen: None,
            grind_exit: None,
            no_grind: None,
            had_portals: None,
            grind_wanted: false,
            ground_last: false,
            falls: ((-1, -1), 0, false),
            box_since: None,
            boxes_tried: Vec::new(),
            needs: std::collections::HashMap::new(),
            detour: None,
            lone_target: 0,
            detour_since: None,
            hold_since: None,
            hold_failed: None,
            barren: Vec::new(),
            field_fought: ((-1, -1), Vec::new()),
            field_hopeless: Vec::new(),
            cores_short: Vec::new(),
            cores_need: Vec::new(),
            farming: false,
            portals_tried: ((-1, -1), Vec::new(), None),
            ground: Vec::new(),
            leaving: false,
            party_hp: Vec::new(),
            losses: std::collections::VecDeque::new(),
            worst_hit: 0,
        }
    }
}

impl StoryPilot {
    /// The fight's action under way, for a trace.
    pub(super) fn doing(&self) -> String {
        format!("{:?} opened {} began {}", self.action, self.opened, self.began)
    }

    /// Whether the walk opens the magic portals on its way, as a player
    /// fights for his levels: while the weakest of the party is below the
    /// strongest common foe met in this field or its dungeon by
    /// [`GRIND_OVER`], and everyone stands with most of his HP (out of a
    /// fight the pilot mends first).
    fn grinding(&mut self, a: &crate::mode::area::AreaMode) -> bool {
        use piney_battle::chara::Body;
        self.grind_wanted = false;
        if !self.unaided {
            return false;
        }
        let w = a.world();
        let c = w.combat();
        let field = w.scene().field;
        if self.seen.is_some_and(|(f, _)| f != field) {
            self.seen = None;
        }
        let area = (w.scene().area, field);
        if self.no_grind.is_some_and(|x| x != area) {
            self.no_grind = None;
        }
        if self.no_grind == Some(area) {
            return false;
        }
        let top = foes(c)
            .into_iter()
            .filter_map(|k| match &c.scene.chars[k].body {
                Body::Foe(fo) if fo.boss.is_none() => Some(fo.row.base.level),
                _ => None,
            })
            .max();
        if let Some(lv) = top {
            let was = self.seen.map_or(0, |(_, l)| l);
            self.seen = Some((field, was.max(lv)));
        }
        if !c.ctrl.list(piney_battle::enemy::entry::Kind::Circle).is_empty() {
            self.had_portals = Some(area);
            if !self.ground.contains(&(field as i16)) {
                self.ground.push(field as i16);
            }
        }
        // The level the gate showed this area at, when the pilot weighed it
        // (a detour's), stands in for the foes not yet met.
        let shown = self.needs.iter().filter(|&(&(_, n), _)| n == field).map(|(_, &lv)| lv).max();
        let Some(seen) = self.seen.map(|(_, l)| l).max(shown) else { return false };
        let party: Vec<&piney_battle::chara::Char> = c.members.iter().map(|&(_, k)| &c.scene.chars[k]).collect();
        let levels: Vec<i16> = party.iter().filter_map(|ch| ch.spc().map(|p| p.base.level)).collect();
        let low = levels.iter().copied().min().unwrap_or(99);
        let high = levels.iter().copied().max().unwrap_or(0);
        let well = party.iter().all(|ch| ch.hp > 0 && i32::from(ch.hp) * 100 >= i32::from(ch.max_hp) * 70);
        // Not while a guest far above leads (Orca at 50 through Infection's
        // tutorial, whose lessons want no detour), nor while the events
        // wait on someone here.
        // (A detour's area is the pilot's own: no lesson there.)
        let led = high >= low + 20 && self.detour != Some(field as i16);
        // In a detour's area, until it has done its part too.
        let detour = self.detour_holds(w, field);
        // The party falling [`GRIND_FALLS`] times while grinding here, or
        // once with no Resurrect left (a fall mended, the grinding goes on
        // as a player's does): the area's foes are more than the grinding
        // should take on (QUA field 100's Dark Maidens, casters that keep
        // away; MUT field 44 wiped the party at its fifth): no more here.
        let down = party.iter().any(|ch| ch.hp <= 0);
        if self.falls.0 != area {
            self.falls = (area, 0, false);
        }
        if self.ground_last && down && !self.falls.2 {
            self.falls.1 += 1;
        }
        self.falls.2 = down;
        let revives = (0..piney_fieldui::items::ITEMS)
            .map(|k| piney_fieldui::items::save_item(w.state(), 0, k))
            .any(|it| (it.cat, it.id) == RESURRECT && it.num > 0);
        if self.ground_last && (self.falls.1 >= GRIND_FALLS || (down && !revives)) {
            (self.no_grind, self.ground_last) = (Some(area), false);
            if self.detour == Some(field as i16) {
                self.barren.push(field as i16);
                self.detour = None;
            }
            return false;
        }
        // By Kite's level (a member just joined some levels under him
        // gains with him; Infection's third held area 30 for some
        // 300,000 frames at lv 8 against foes of 6).
        let kite = levels.first().copied().unwrap_or(99);
        let want = (kite < seen + GRIND_OVER || detour) && !led && w.event_targets().is_empty();
        self.grind_wanted = want;
        let on = want && well;
        self.ground_last = on || (self.ground_last && c.battle.in_battle != 0);
        if std::env::var_os("PINEY_DEBUG_PILOT").is_some() && self.now.is_multiple_of(600) {
            eprintln!(
                "GRINDING {} {area:?} on {on} kite {kite} seen {seen} well {well} led {led} leaving {} exit {:?} no {:?} had {:?}",
                self.now, self.leaving, self.grind_exit, self.no_grind, self.had_portals
            );
        }
        on
    }

    /// A grinding exit: out and back in for the portals anew, unless the
    /// last one asked here has not come in [`GRIND_EXIT`] frames.
    fn grind_leave(&mut self, a: &crate::mode::area::AreaMode, f: u64) {
        let sc = a.world().scene();
        let area = (sc.area, sc.field);
        if self.had_portals != Some(area) {
            return;
        }
        match self.grind_exit {
            Some((x, since)) if x == area && f > since + GRIND_EXIT => {
                (self.no_grind, self.grind_exit, self.leaving) = (Some(area), None, false);
            }
            Some((x, _)) if x == area => self.leaving = true,
            _ => {
                self.grind_exit = Some((area, f));
                self.leaving = true;
            }
        }
    }

    /// Grinding in a field ([`Self::grinding`]): to the nearest magic
    /// portal and X to open it, its foes then fought; with none left, out
    /// by the gate and back for them anew.
    fn grind_field(&mut self, a: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        let w = a.world();
        let c = w.combat();
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        // Nor while an event plays (event 14's lines at field 17's
        // entrance, which hold Kite until read).
        let event = a.vm().is_some_and(|vm| vm.playing().is_some());
        if !playing || event || c.battle.in_battle != 0 || a.ui().menu_type() != -1 || !self.grinding(a) {
            return None;
        }
        let p = w.kite().pos().map(f32::from_bits);
        let dist = |m: usize| {
            let q = c.scene.chars[m].pos.map(f32::from_bits);
            (q[0] - p[0]).hypot(q[1] - p[1])
        };
        let field_now = (w.scene().area, w.scene().field);
        if self.portals_tried.0 != field_now {
            self.portals_tried = (field_now, Vec::new(), None);
        }
        // The nearest not given up on (one the walk has not reached in
        // [`PORTAL_TRIES`] frames: behind a cliff the field's hits close).
        let tried = &self.portals_tried.1;
        let Some(m) = c
            .ctrl
            .list(piney_battle::enemy::entry::Kind::Circle)
            .into_iter()
            .filter(|m| !tried.contains(m))
            .min_by(|&x, &y| dist(x).total_cmp(&dist(y)))
        else {
            // None yet in the field's first 600 frames (they come in after
            // Kite: area 15 judged barren at its 27th): wait.
            if !matches!(w.phase(), piney_world::Phase::Play(n) if n > 600) {
                return None;
            }
            // A detour's field with none: its dungeon's, if it has one;
            // else out and back.
            let field = w.scene().field;
            if self.detour == Some(field as i16) {
                if let Some(raw) = self.walk_into_dungeon(a, f) {
                    return Some(raw);
                }
                // Nothing to fight here (an event's field, its portals
                // spent): another detour from town.
                if !self.ground.contains(&(field as i16)) {
                    self.barren.push(field as i16);
                }
                self.detour = None;
                self.had_portals = Some((w.scene().area, field));
            }
            self.grind_leave(a, f);
            return None;
        };
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        if std::env::var_os("PINEY_DEBUG_PILOT").is_some() && f.is_multiple_of(300) {
            eprintln!("GRIND {f} portal {m} at {:.0} kite {:?}", dist(m), p.map(|v| v as i32));
        }
        match self.portals_tried.2 {
            Some((x, since)) if x == m && f > since + PORTAL_TRIES => {
                self.portals_tried.1.push(m);
                self.portals_tried.2 = None;
                return None;
            }
            Some((x, _)) if x == m => {}
            _ => self.portals_tried.2 = Some((m, f)),
        }
        if dist(m) < 250.0 {
            return Some(if f.is_multiple_of(8) { Raw { buttons: Buttons::CROSS, ..still } } else { still });
        }
        let q = c.scene.chars[m].pos.map(f32::from_bits);
        self.walk_after(w, q, 200.0, f, false)
    }

    /// Out of a fight, someone under 70% of his HP and a heal known in the
    /// party that its caster's SP does not yet pay for: stand still, as a
    /// player rests. SP comes back out of a fight, the faster standing
    /// (`maxSP / 20` a second, `ccSpcChar::CheckSpRegeneSpeed`), and the
    /// heal follows. Not where the events hold the party, nor for one down.
    fn resting(&self, a: &crate::mode::area::AreaMode) -> bool {
        if !self.unaided {
            return false;
        }
        let w = a.world();
        let c = w.combat();
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        if !playing
            || c.battle.in_battle != 0
            || a.ui().menu_type() != -1
            || a.vm().is_some_and(|vm| vm.playing().is_some())
        {
            return false;
        }
        let items = &a.ui().texts().items;
        let party = w.party();
        let chars: Vec<&piney_battle::chara::Char> = c.members.iter().map(|&(_, k)| &c.scene.chars[k]).collect();
        let hurt = chars.iter().any(|ch| ch.hp > 0 && i32::from(ch.hp) * 100 < i32::from(ch.max_hp) * 70);
        if !hurt {
            return false;
        }
        // A healer short of SP now, who will have it.
        party.iter().zip(&chars).any(|(&id, ch)| {
            if id < 0 || ch.hp <= 0 {
                return false;
            }
            let list = piney_fieldui::items::skill_list(items, w.state(), id as usize, 2);
            let costs: Vec<i32> = list
                .iter()
                .filter(|&&x| heal_amount(x, 1) > 0)
                .filter_map(|&x| items.skill(i32::from(x)).map(|p| p.cost))
                .collect();
            costs.iter().any(|&cost| cost <= i32::from(ch.max_sp)) && costs.iter().all(|&cost| cost > i32::from(ch.sp))
        })
    }

    /// The level the gate shows story area `n` at on `server`, as a player
    /// reads it, for its deepest part: `ccAnalyzeEnemyList` of the field's
    /// rank and of its dungeon's first three floors' ([`story_rank`]).
    fn need(&mut self, iso: &std::path::Path, words: &piney_fieldui::words::Words, server: i32, n: i32) -> i16 {
        if let Some(&lv) = self.needs.get(&(server, n)) {
            return lv;
        }
        let lv = Iso::open(iso)
            .ok()
            .and_then(|mut d| crate::mode::area::story_world_man(&mut d, n, false).ok())
            .map_or(0, |wm| {
                let (k, r) = story_rank(&wm, words.volume, server, n);
                (0..4).map(|fl| words.analyze_enemies(server, k, r + fl)).max().unwrap_or(0) as i16
            });
        self.needs.insert((server, n), lv);
        lv
    }

    /// In town, a detour first, to grind with the members in an area of
    /// the gate's list: before a stretch the story wants Kite alone for,
    /// while he is short of its level by [`LONE_OVER`] (the strongest area
    /// within two of his level); before the story's next area while short
    /// of it by [`GRIND_OVER`] (the same, rated above it); or before an
    /// area behind a gate hack, while Virus Cores are short (an area whose
    /// foes' drains give one).
    fn plan_detour(&mut self, s: &Session, w: &crate::mode::area::AreaMode) {
        let Some(vm) = w.vm() else { return };
        let save = &w.world().state().save;
        let wants = story_wants(vm, save);
        let next = wants.iter().find_map(|&x| match x {
            Want::Area(a) => Some(a),
            _ => None,
        });
        let Some(next) = next else {
            (self.detour, self.lone_target, self.farming) = (None, 0, false);
            return;
        };
        let server = w.server().clamp(0, 4);
        let words = &w.ui().texts().words;
        let iso = s.env.iso.clone();
        let level =
            |id: i32| save.i16(piney_data::save::by_id::spc_param(id as usize) + piney_data::save::offset::SPC_LEVEL);
        let next_lv = self.need(&iso, words, server, i32::from(next));
        let lone = wants.contains(&Want::Alone) && level(0) < next_lv + LONE_OVER;
        let farm = !lone && !self.cores_short.is_empty();
        // Short of the story area by [`GRIND_OVER`]: the grinding where a
        // kill gives more, an area rated above it (Infection's area 17
        // rates 4, areas 15 and 30 rate 6: a foe two under Kite gives 40
        // a kill, one at his level 60, `expCalcTbl`).
        let grind = !lone && !farm && level(0) < next_lv + GRIND_OVER;
        if !lone && !farm && !grind {
            (self.detour, self.lone_target, self.farming) = (None, 0, false);
            return;
        }
        let target = match (lone, grind) {
            (true, _) => next_lv + LONE_OVER,
            (_, true) => next_lv + GRIND_OVER,
            _ => 0,
        };
        // Kept while it still pays: its level within two of Kite's (a
        // kill's experience falls off with the gap, `expCalcTbl`).
        if let Some(d) = self.detour
            && self.farming == farm
        {
            let lv = self.need(&iso, words, server, i32::from(d));
            if farm || lv + 2 >= level(0) {
                return;
            }
        }
        use piney_fieldui::menus::gate::GATE_ORDER_LIST;
        let volume = w.world().volume();
        let short: Vec<i32> = self.cores_short.iter().map(|&(id, _)| i32::from(id)).collect();
        let areas: Vec<i16> = (0..64)
            .map(|k| save.i16(GATE_ORDER_LIST + 128 * server as usize + 2 * k))
            .filter(|&a| a > 0 && a != next && !self.barren.contains(&a))
            // Not one behind a gate hack (its protect asks cores).
            .filter(|&a| words.event(i32::from(a)).is_none_or(|e| (0..4).all(|k| e.protect[2 * k + 1] <= 0)))
            .filter(|&a| !farm || area_cores(&iso, volume, server, i32::from(a)).iter().any(|c| short.contains(c)))
            .collect();
        let rated: Vec<(i16, i16)> = areas.iter().map(|&a| (a, self.need(&iso, words, server, i32::from(a)))).collect();
        // A lone stretch's grinding only where it pays: an area within two
        // levels of Kite's either way (two below gives 40 a kill, ten below
        // 1: Infection's area 18 rates 9, so Kite alone wants 13, and the
        // other areas open then rate 6 at most); none, the story on.
        let low = level(0);
        let pays = |lv: i16| lv > 0 && lv <= low + 2 && (farm || lv + 2 >= low);
        let pick = rated
            .iter()
            .filter(|&&(_, lv)| pays(lv) && (!grind || lv > next_lv))
            .max_by_key(|&&(_, lv)| lv)
            .or_else(|| rated.iter().filter(|&&(_, lv)| farm && lv > 0).min_by_key(|&&(_, lv)| lv))
            .map(|&(a, _)| a);
        let changed = pick != self.detour;
        (self.detour, self.lone_target, self.farming) = (pick, target, farm);
        if changed && std::env::var_os("PINEY_DEBUG_PILOT").is_some() {
            eprintln!(
                "DETOUR to {pick:?} for Kite {} (lone to {target}, cores {:?}) before area {next}; rated {rated:?}",
                level(0),
                self.cores_short
            );
        }
    }

    /// Whether the detour still holds the pilot in `field`: a lone
    /// stretch's level not yet reached, or a farm's cores still short.
    fn detour_holds(&self, w: &piney_world::world::World, field: i32) -> bool {
        if self.detour != Some(field as i16) {
            return false;
        }
        let save = &w.state().save;
        let kite = save.i16(piney_data::save::by_id::spc_param(0) + piney_data::save::offset::SPC_LEVEL);
        let held = |id: i16| i32::from(save.u8(piney_data::save::offset::IMP_ITEM_LIST + id as usize) as i8);
        kite < self.lone_target || (self.farming && self.cores_need.iter().any(|&(id, need)| held(id) < need))
    }

    /// Foe `e` Data Drain may give a Virus Core the story's next gated area
    /// is short of (`enemyTbl.item`: three codes, category 15 in the high
    /// half), while Kite's infection is under 60%: kills bring it down.
    fn core_foe(&self, a: &crate::mode::area::AreaMode, e: usize) -> bool {
        if !self.unaided || self.cores_short.is_empty() {
            return false;
        }
        let erosion = a.world().state().save.i16(piney_battle::rules::exp::SAVE_EROSION);
        let c = a.world().combat();
        erosion < 60
            && c.scene.chars[e].foe_state().is_some_and(|f| {
                f.boss.is_none()
                    && f.row.item.iter().any(|&code| {
                        code >> 16 == 15 && self.cores_short.iter().any(|&(id, _)| i32::from(id) == code & 0xffff)
                    })
            })
    }

    /// Kite alone in a stretch the story wants him alone for
    /// ([`Want::Alone`]): he goes past the foes, as a player does, rather
    /// than fight them all on his own (Infection's field 18, foes of 7 in
    /// threes, killed Kite at 9 with his SP and potions spent).
    fn lone_here(&self, a: &crate::mode::area::AreaMode) -> bool {
        let w = a.world();
        self.unaided
            && w.combat().members.len() == 1
            && a.vm().is_some_and(|vm| story_wants(vm, &w.state().save).contains(&Want::Alone))
    }

    /// In a fight, a [`Self::core_foe`] up with its protect whole, unless
    /// holding back here has gone [`HOLD_TRIES`] frames with no break
    /// (QUA's Napylons heal each other faster than Kite's blows hurt).
    fn holds_back(&self, a: &crate::mode::area::AreaMode) -> bool {
        let c = a.world().combat();
        let sc = a.world().scene();
        self.hold_failed != Some((sc.area, sc.field))
            && c.battle.in_battle != 0
            && c.enemies().into_iter().any(|e| {
                c.scene.chars[e].hp > 0 && c.scene.param(e).is_some_and(|p| p.pp_count == 0) && self.core_foe(a, e)
            })
    }

    /// What Kite is to buy here: nothing in a town whose shop the walk
    /// gave up on.
    fn buys(&self) -> &[Buy] {
        if self.no_shop.is_some() { &[] } else { &self.buys }
    }

    /// The town walk's errands: the stock to buy, what to sell, a detour.
    fn errands(&self) -> Errands<'_> {
        Errands {
            buys: self.buys(),
            sells: if self.no_shop.is_some() { &[] } else { &self.sells },
            detour: self.detour,
        }
    }

    /// The pad for this frame. The pilot thinks in America's buttons; on a
    /// Japanese disc circle decides and cross cancels.
    pub(super) fn next(&mut self, s: &Session, f: u64) -> Raw {
        let raw = self.american(s, f);
        match s.env.volume.region() {
            piney_data::volume::Region::America => raw,
            piney_data::volume::Region::Japan => Raw { buttons: ok_and_cancel_changed(raw.buttons), ..raw },
        }
    }

    fn american(&mut self, s: &Session, f: u64) -> Raw {
        if matches!(s.stage, Stage::Area(ref t) if !t.in_town()) {
            self.detour_since = None;
        }
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
            && !a.streaming()
        {
            self.provision(a);
            // A grinding exit that has not come: given up, and no more
            // grinding here.
            let sc = a.world().scene();
            match self.grind_exit {
                Some((area, since)) if area == (sc.area, sc.field) && f > since + GRIND_EXIT => {
                    (self.no_grind, self.grind_exit, self.leaving) = (Some(area), None, false);
                }
                // Out: it came.
                Some((area, _)) if area != (sc.area, sc.field) => self.grind_exit = None,
                _ => {}
            }
            if self.leaving
                && let Some(raw) = self.gate_out(a, f).or_else(|| out_of_battle(a))
            {
                return raw;
            }
            // On the way out for the portals anew: no other walk meanwhile
            // (the gate's 300 frames of quiet would take Kite into the
            // dungeon the story wants), a fight excepted.
            if self.grind_exit.is_some() && self.leaving && a.world().combat().battle.in_battle == 0 {
                return Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
            }
        }
        if let Stage::Area(w) = &s.stage
            && w.in_town()
        {
            self.leaving = false;
            (self.box_since, self.boxes_tried) = (None, Vec::new());
            if self.unaided {
                self.plan_detour(s, w);
                // A detour the gate does not take him to in [`DETOUR_TRIES`]
                // frames (Mutation's area 58: event 155's lines each time
                // it is asked for): given up, as barren.
                match (self.detour, self.detour_since) {
                    (Some(d), Some((x, since))) if x == d && f > since + DETOUR_TRIES => {
                        self.barren.push(d);
                        (self.detour, self.detour_since) = (None, None);
                    }
                    (Some(d), Some((x, _))) if x == d => {}
                    (Some(d), _) => self.detour_since = Some((d, f)),
                    (None, _) => self.detour_since = None,
                }
            }
            // While a field's goblins want Speed Charms, the gold is kept
            // for them.
            if self.buys.iter().any(|b| b.item == SPEED_CHARM) {
                self.buys.retain(|b| b.item == SPEED_CHARM);
            } else {
                // `spcParam[0].maxHP` (+0x24).
                let save = &w.world().state().save;
                let strong = save.i16(piney_data::save::by_id::spc_param(0) + 0x24) >= 400;
                self.buys.retain(|b| !(strong && b.item == HEALTH_DRINK));
                for (item, carry) in STOCK {
                    if !self.buys.iter().any(|b| b.item == item) && !(strong && item == HEALTH_DRINK) {
                        self.buys.push(Buy { item, carry });
                    }
                }
                self.buys.retain(|b| b.item.0 >= 10);
                if self.unaided
                    && let Some(id) = shop_weapon(w)
                {
                    let (cat, ..) = kite_weapon(w.world().state());
                    self.buys.insert(0, Buy { item: (cat as i8, id), carry: 1 });
                }
            }
            if self.unaided {
                self.sells = spare(w);
                (self.cores_short, self.cores_need) = cores_short(w);
            }
            let town = w.world().scene().town;
            if self.no_shop.is_some_and(|t| t != town) {
                self.no_shop = None;
            }
            let shopping =
                matches!(gate_goal(w, &self.town_talked, &self.errands()), Some(GateGoal::Shop(_) | GateGoal::Sell(_)));
            match (shopping, self.shop_since) {
                (true, Some((t, since))) if t == town && f > since + SHOP_TRIES => self.no_shop = Some(town),
                (true, Some((t, _))) if t == town => {}
                (true, _) => self.shop_since = Some((town, f)),
                (false, _) => self.shop_since = None,
            }
        }
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
            && !a.streaming()
            && let Some(raw) = self.fight(a, f)
        {
            return raw;
        }
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
            && !a.streaming()
            && self.resting(a)
        {
            return Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        }
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
            && !a.streaming()
            && a.world().scene().area == kind::FIELD
            && let Some(raw) = self.talk_in_field(a, f)
        {
            return raw;
        }
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
            && !a.streaming()
            && let Some(vm) = a.vm()
        {
            let w = a.world();
            let sc = w.scene();
            let wants = story_wants(vm, &w.state().save);
            // A point of this dungeon's (a block set in another names its
            // own dungeon's point).
            let here =
                |at: Option<(i16, i16)>| at.is_none_or(|(f, d)| (i32::from(f), i32::from(d)) == (sc.field, sc.dungeon));
            if sc.area == kind::DUNGEON {
                let to = lake_below(w, &wants)
                    .or_else(|| {
                        wants.iter().find_map(|&x| match x {
                            Want::Point(n, at) if here(at) => vm.mng.point(n).filter(|p| p.floor >= 0 && p.block >= 0),
                            _ => None,
                        })
                    })
                    .map(|p| (p.floor as usize, p.block as usize))
                    .or_else(|| self.item_spot(w, &wants).map(|(f, i, _)| (f, i)))
                    .or_else(|| arena_door(w, &wants));
                // Grinding: before the goal, a room of this floor (else
                // of another) with a magic portal still shut.
                let grind = self.grinding(a);
                let portal = if grind { portal_room(w) } else { None };
                // None left: out and back in, for the portals anew (the
                // way out is a member's ocarina).
                let members = w.party().iter().skip(1).any(|&id| id >= 0);
                if grind && portal.is_none() && members && w.combat().battle.in_battle == 0 {
                    self.grind_leave(a, f);
                }
                // Below the foes but hurt: no walk on to the goal (the
                // story's fight there) until mended (`resting`).
                let to =
                    if self.grind_wanted && !grind && w.combat().battle.in_battle == 0 { None } else { portal.or(to) };
                if std::env::var_os("PINEY_DEBUG_PILOT").is_some() && f.is_multiple_of(500) {
                    eprintln!("GOAL {f} {to:?} at {:?} wants {wants:?}", (sc.floor, sc.block));
                }
                // A marker wanted in this room comes before the walker,
                // who stands still once in its goal room.
                if let Some(raw) = self.walk_to_marker(a, &wants, f) {
                    return raw;
                }
                if let Some(raw) = self.open_item(a, &wants, f) {
                    return raw;
                }
                if let Some(raw) = self.open_box(a, f) {
                    return raw;
                }
                if let Some(raw) = self.open_point_statue(a, &wants, f) {
                    return raw;
                }
                self.walker.grind = grind;
                if let Some(to) = to
                    && let Some(raw) = self.walker.step(s, to, f)
                {
                    return raw;
                }
            }
            if sc.area == kind::FIELD
                && let Some(raw) = self.grind_field(a, f)
            {
                return raw;
            }
            if sc.area == kind::FIELD
                && wants.iter().any(|w| matches!(*w, Want::Dungeon(f, _) if f == sc.field as i16))
                && let Some(raw) = self.walk_into_dungeon(a, f)
            {
                return raw;
            }
            if sc.area == kind::FIELD
                && wants
                    .iter()
                    .any(|w| matches!(*w, Want::FieldBlock(f, b) if f == sc.field as i16 && i32::from(b) != sc.block))
                && let Some(raw) = walk_to_door(a)
            {
                return raw;
            }
            if sc.area == kind::FIELD
                && let Some(raw) = self.walk_to_marker(a, &wants, f)
            {
                return raw;
            }
        }
        if let Stage::Area(w) = &s.stage
            && w.in_town()
        {
            self.note_town_talk(w, f);
        }
        if let Stage::Area(w) = &s.stage
            && w.in_town()
            && !w.streaming()
            && let Some(raw) = self.walk_in_town(w, f)
        {
            return raw;
        }
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
            && !a.streaming()
            && let Some(raw) = self.gate_out(a, f)
        {
            return raw;
        }
        if !matches!(&s.stage, Stage::Area(t) if !t.in_town()) {
            (self.idle_since, self.gating) = (None, false);
        }

        if !matches!(&s.stage, Stage::Area(t) if !t.in_town()) {
            self.path.clear();
            self.mark = None;
        }
        story_player_with(s, f, &self.town_talked, &self.errands())
    }

    /// With an important item wanted ([`Want::Item`]): where to take it in
    /// this dungeon, not yet found done. First a box of the story rows
    /// holding it (`GIMMICKDATA` type 0, `flag` its code `0x45_0000 | id`:
    /// area 31's cures, one a floor), at its x, y; else a room whose row
    /// gives its statue an item (`ROOMDATA.itemID`); else the statue room.
    fn item_spot(&self, w: &piney_world::world::World, wants: &[Want]) -> Option<(usize, usize, Option<[f32; 2]>)> {
        let ids: Vec<i16> = wants
            .iter()
            .filter_map(|x| match *x {
                Want::Item(id) => Some(id),
                _ => None,
            })
            .collect();
        if ids.is_empty() {
            return None;
        }
        let MapKind::Dungeon(d) = w.area().kind() else { return None };
        let sc = w.scene();
        let fresh = |f: i32, i: i32| !self.statues_done.contains(&(sc.field, sc.dungeon, f, i));
        // On the way down: the nearest floor from this one first (the walker
        // does not climb), then any.
        let boxed = d.edit.and_then(|e| {
            e.gimmicks
                .iter()
                .filter(|g| g.gim_type == 0 && ids.iter().any(|&id| g.flag == 0x45_0000 | i32::from(id)))
                .filter(|g| g.floor >= 0 && g.index >= 0 && fresh(g.floor, g.index))
                .min_by_key(|g| (g.floor < sc.floor, g.floor))
                .map(|g| (g.floor as usize, g.index as usize, Some([g.x as f32, g.y as f32])))
        });
        let row = || {
            d.edit.and_then(|e| {
                e.rooms
                    .iter()
                    .filter(|r| r.item != 0 && r.floor >= 0 && r.index >= 0)
                    .find(|r| fresh(r.floor, r.index))
                    .map(|r| (r.floor as usize, r.index as usize, None))
            })
        };
        let statue = || d.statue_room().filter(|&(f, i)| fresh(f as i32, i as i32)).map(|(f, i)| (f, i, None));
        boxed.or_else(row).or_else(statue)
    }

    /// In [`Self::item_spot`]'s room: to the box (or statue) and OK once it
    /// is the command target (the box's and the idol's menus are
    /// [`story_player`]'s). With none left to open, the room is noted done.
    fn open_item(&mut self, a: &crate::mode::area::AreaMode, wants: &[Want], f: u64) -> Option<Raw> {
        let w = a.world();
        let sc = w.scene();
        let (fl, room, at) = self.item_spot(w, wants)?;
        if (fl, room) != (sc.floor as usize, sc.block as usize) || a.ui().menu_type() != -1 {
            return None;
        }
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        if !playing || w.combat().battle.in_battle != 0 {
            return None;
        }
        let target = match at {
            Some(p) => w.unopened_gimmick_near(p),
            None => w.unopened_statue(),
        };
        if std::env::var_os("PINEY_DEBUG_PILOT").is_some() && f.is_multiple_of(500) {
            let c = w.combat();
            let gims: Vec<_> = c
                .ctrl
                .list(piney_battle::enemy::entry::Kind::Gimmick)
                .into_iter()
                .map(|i| {
                    let o = c.ctrl.entry_obj(i).map(|o| (o.obj_flag, o.cmnd_flag, o.gim_id));
                    (i, o, c.scene.chars[i].pos.map(|v| f32::from_bits(v) as i32))
                })
                .collect();
            eprintln!(
                "ITEM {f} at {at:?} target {target:?} command {:?} kite {:?} gimmicks {gims:?}",
                w.command_target_id(),
                w.kite().pos().map(|v| f32::from_bits(v) as i32)
            );
        }
        let key = (sc.field, sc.dungeon, sc.floor, sc.block);
        let Some(i) = target else {
            // Done only after a while: the room's boxes switch on with it.
            match self.nothing_since {
                Some((k, since)) if k == key && f > since + 300 => self.statues_done.push(key),
                Some((k, _)) if k == key => {}
                _ => self.nothing_since = Some((key, f)),
            }
            return None;
        };
        self.nothing_since = None;
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        if w.command_target_id() == Some(CharId::Scene(i)) {
            return Some(if f.is_multiple_of(8) { Raw { buttons: Buttons::CROSS, ..still } } else { still });
        }
        let q = w.combat().scene.chars[i].pos.map(f32::from_bits);
        let p = w.kite().pos().map(f32::from_bits);
        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
        Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
    }

    /// In a dungeon room with no foe standing, a treasure box of the room
    /// not yet opened: up to it and X, as a player takes what the
    /// rooms hold (the items sold for gold; `GetItemMenu`'s lines are the
    /// story player's OK).
    fn open_box(&mut self, a: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        if !self.unaided {
            return None;
        }
        let w = a.world();
        let c = w.combat();
        let sc = w.scene();
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        if !playing || c.battle.in_battle != 0 || a.ui().menu_type() != -1 {
            return None;
        }
        if c.enemies().into_iter().any(|e| c.scene.chars[e].hp > 0) {
            return None;
        }
        let p = w.kite().pos().map(f32::from_bits);
        let i = c.ctrl.list(piney_battle::enemy::entry::Kind::Gimmick).into_iter().find(|&i| {
            // `gimmickTbl` rows 0 and 1, `ccGimBox`'s treasure boxes (the
            // breakables and the virus crystal are rows 2-14).
            c.ctrl.entry_obj(i).is_some_and(|o| {
                o.obj_flag
                    && !o.cmnd_flag
                    && matches!(o.gim_id, 0 | 1)
                    && (o.ent.floor, o.ent.block) == (sc.floor, sc.block)
            }) && i < c.scene.chars.len()
                && !self.boxes_tried.contains(&(sc.field, sc.floor, sc.block, i))
        })?;
        // Tried for long enough (out of reach behind a wall): passed by.
        let key = (sc.field, sc.floor, sc.block, i);
        match self.box_since {
            Some((k, since)) if k == key && f > since + 900 => {
                self.boxes_tried.push(key);
                return None;
            }
            Some((k, _)) if k == key => {}
            _ => self.box_since = Some((key, f)),
        }
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        if w.command_target_id() == Some(CharId::Scene(i)) {
            return Some(if f.is_multiple_of(8) { Raw { buttons: Buttons::CROSS, ..still } } else { still });
        }
        let q = c.scene.chars[i].pos.map(f32::from_bits);
        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
        Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
    }

    /// In the room of a wanted event point, no foe about, its Gott statue
    /// still shut after 300 frames there: the statue opened, as
    /// [`Self::open_item`] goes. A block that waits on `no_active` waits on
    /// a switched-on statue too (`no_active_object`): MOON-2's (261) point
    /// 2 gives the Moon Knife it then takes.
    fn open_point_statue(&mut self, a: &crate::mode::area::AreaMode, wants: &[Want], f: u64) -> Option<Raw> {
        let w = a.world();
        let sc = w.scene();
        let vm = a.vm()?;
        let at_point = wants.iter().any(|&x| {
            matches!(x, Want::Point(n, at) if at.is_none_or(|(f, d)| (i32::from(f), i32::from(d)) == (sc.field, sc.dungeon))
                && vm.mng.point(n).is_some_and(|p| (i32::from(p.floor), i32::from(p.block)) == (sc.floor, sc.block)))
        });
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        let quiet = playing && a.ui().menu_type() == -1 && w.combat().battle.in_battle == 0;
        let key = (sc.field, sc.dungeon, sc.floor, sc.block);
        if !at_point || !quiet {
            return None;
        }
        let since = match self.point_since {
            Some((k, since)) if k == key => since,
            _ => {
                self.point_since = Some((key, f));
                f
            }
        };
        let i = w.unopened_statue().filter(|_| f >= since + 300)?;
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        if w.command_target_id() == Some(CharId::Scene(i)) {
            return Some(if f.is_multiple_of(8) { Raw { buttons: Buttons::CROSS, ..still } } else { still });
        }
        let q = w.combat().scene.chars[i].pos.map(f32::from_bits);
        let p = w.kite().pos().map(f32::from_bits);
        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
        Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
    }

    /// Out of a field or dungeon the story wants nothing of (none of its
    /// wants names it; no event NPC waits, no fight, no event playing) for
    /// 300 frames: from a field PERSONAL (menu 1), Gate Out (menu 10), YES,
    /// back to town; from a dungeon a member's Sprite Ocarina (CHAT's
    /// eighth order), back to its field.
    fn gate_out(&mut self, a: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        let w = a.world();
        let sc = w.scene();
        let vm = a.vm()?;
        let wants = story_wants(vm, &w.state().save);
        // A dungeon whose way out leads to a wanted field (an arena) is
        // where the story wants him.
        let exit = match w.area().kind() {
            MapKind::Dungeon(d) => piney_data::dungeon::special::exit_field(d.event_area, w.volume()),
            _ => None,
        };
        let here = wants.iter().any(|x| match *x {
            Want::Area(fd) => i32::from(fd) == sc.field || Some(i32::from(fd)) == exit,
            Want::Dungeon(fd, _) => i32::from(fd) == sc.field,
            Want::Point(_, at) => {
                sc.area == kind::DUNGEON
                    && at.is_none_or(|(f, d)| (i32::from(f), i32::from(d)) == (sc.field, sc.dungeon))
            }
            _ => false,
        });
        let banned = a.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
            "menu_ban true" => Some(true),
            "menu_ban false" => Some(false),
            _ => None,
        }) == Some(true);
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        let busy = !playing
            || banned
            || w.combat().battle.in_battle != 0
            || !w.event_targets().is_empty()
            || vm.playing().is_some();
        // A detour's area is where the pilot wants him until it has done
        // its part.
        let here = here || self.detour_holds(w, sc.field);
        let here = here && !self.leaving;
        if here || (busy && !self.gating) {
            (self.idle_since, self.gating) = (None, false);
            return None;
        }
        let since = *self.idle_since.get_or_insert(f);
        if f < since + 300 && !self.leaving {
            return None;
        }
        self.gating = true;
        let ui = a.ui();
        let m = &ui.ctrl;
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let press = |b: Buttons| if f.is_multiple_of(8) { Raw { buttons: b, ..still } } else { still };
        let go_to = |row: i16| match m.list().select {
            r if r == row => Buttons::CROSS,
            r if r < row => Buttons::DOWN,
            _ => Buttons::UP,
        };
        // A dungeon has no Gate Out: CHAT's eighth order there (Skill
        // Usage, row 7) has a member play his Sprite Ocarina, back to the
        // field (from below a lake, to the lake), as a player leaves one.
        let members = w.party().iter().skip(1).any(|&id| id >= 0);
        // A lake (dungeon type 8 or 9) has the field's PERSONAL, Gate Out
        // and all, and no ocarina.
        let ty = w.world_man().dungeon_type.get(sc.dungeon.max(0) as usize).map_or(0, |&t| i32::from(t));
        if sc.area == kind::DUNGEON && members && !matches!(ty, 8 | 9) {
            if std::env::var_os("PINEY_DEBUG_PILOT").is_some() && f.is_multiple_of(8) {
                let l = m.list();
                eprintln!(
                    "OCARINA {f} menu {} proccess {} page {} select {} y {}",
                    ui.menu_type(),
                    m.proccess,
                    l.page,
                    l.select,
                    l.y
                );
            }
            // Changing menus (88, 92 from Mutation on: `changing`); the
            // ocarina's own (86, `GoField`).
            let t = ui.menu_type();
            return Some(match t {
                _ if m.menu != m.menu_next => still,
                -1 => press(Buttons::SQUARE),
                86 => still,
                3 if m.list().page != 0 => press(Buttons::LEFT),
                3 => press(go_to(7)),
                _ => press(Buttons::CIRCLE),
            });
        }
        Some(match (ui.menu_type(), m.proccess) {
            // A menu changing to the next (88, 92 from Mutation on): wait.
            _ if m.menu != m.menu_next => still,
            (-1, _) => press(Buttons::TRIANGLE),
            // PERSONAL: menu 1 in a field, 2 in a dungeon (0 in a town).
            (1 | 2, 1) => {
                let l = m.list();
                match l.items.iter().take(l.y.max(0) as usize).position(|&it| it == 10) {
                    Some(r) => press(go_to(r as i16)),
                    None => press(Buttons::CIRCLE),
                }
            }
            (10, 1) => press(go_to(0)),
            (10, _) => press(Buttons::CROSS),
            _ => press(Buttons::CIRCLE),
        })
    }

    /// A town's event NPC spoken to: once the talk the pilot started bans
    /// the menus (its event block plays), he is passed by after, as the
    /// `add_target`s of repeatable lines stay on the list (event 108's six).
    fn note_town_talk(&mut self, w: &crate::mode::area::AreaMode, f: u64) {
        let town = w.world().scene().town;
        if self.talk_town != Some(town) {
            (self.town_talked, self.town_talking, self.talk_town) = (Vec::new(), None, Some(town));
        }
        let banned = w.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
            "menu_ban true" => Some(true),
            "menu_ban false" => Some(false),
            _ => None,
        }) == Some(true);
        // The talk's block banned the menus, or the NPC's own menu opened
        // (a shop, a breeder: menus 21-27, 44-46).
        let own_menu = matches!(w.ui().menu_type(), 21..=27 | 44..=46);
        match self.town_talking {
            Some((who, _)) if banned || own_menu => {
                self.town_talked.push(who);
                self.town_talking = None;
            }
            Some((_, at)) if f > at + 120 => self.town_talking = None,
            Some(_) => {}
            None => {
                if let Some(GateGoal::Talk(who)) = gate_goal(w, &self.town_talked, &self.errands())
                    && w.world().command_target_id() == Some(who)
                {
                    self.town_talking = Some((who, f));
                }
            }
        }
    }

    /// In a town, the way round the walls to whom [`gate_goal`] walks to
    /// (an event's NPC, else the Chaos Gate), planned again when Kite
    /// stops; within 400 of him, or with a menu or window up, None (the
    /// straight walk and the talk of [`story_player`]).
    fn walk_in_town(&mut self, w: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        let world = w.world();
        let marker = |m: i16| world.marker(m).map(|mk| mk.pos);
        let (target, to) = match gate_goal(w, &self.town_talked, &self.errands())? {
            GateGoal::Talk(who) => (Some(who), None),
            GateGoal::Shop(code) | GateGoal::Sell(code) => (Some(CharId::Npc(code)), None),
            GateGoal::Marker(m) => (None, Some(marker(m)?)),
            GateGoal::Area(_) | GateGoal::Town(_) => (Some(CharId::Object(16)), None),
            GateGoal::LogOut | GateGoal::Invite(_) | GateGoal::Disband => return None,
        };
        let waiting = w.calls().iter().rev().find_map(|(_, c)| {
            if c.starts_with("message_open") || c.starts_with("announce") || c.starts_with("info_lines") {
                Some(true)
            } else if c.starts_with("message_check") || c.starts_with("message_close") {
                Some(false)
            } else {
                None
            }
        });
        if w.ui().menu_type() != -1
            || waiting == Some(true)
            || (target.is_some() && world.command_target_id() == target)
        {
            self.path.clear();
            return None;
        }
        let to = match to {
            Some(q) => q,
            None => world.char_place(target?)?.0.map(f32::from_bits),
        };
        let p = world.kite().pos().map(f32::from_bits);
        if (to[0] - p[0]).hypot(to[1] - p[1]) < 400.0 {
            self.path.clear();
            return None;
        }
        // A town's walker (round the walls, the people, and where he
        // stopped short), anew for each place walked to.
        if self.town_walk.as_ref().is_none_or(|(at, _)| (at[0] - to[0]).hypot(at[1] - to[1]) > 100.0) {
            self.town_walk = Some(([to[0], to[1]], super::town_walk::TownWalker::new([to[0], to[1]], 400.0)));
        }
        self.town_walk.as_mut()?.1.stick(world, f as u32)
    }

    /// In a field, an event NPC the events wait to be spoken to
    /// (`add_target`) and not yet spoken to here: the way to him round
    /// the walls, and OK once he is the command target. A talk counts once
    /// the event it starts bans the menus; else it is tried again.
    fn talk_in_field(&mut self, a: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        let w = a.world();
        let sc = w.scene();
        if self.talk_place != Some((sc.area, sc.field)) {
            (self.talked, self.talking, self.talk_place) = (Vec::new(), None, Some((sc.area, sc.field)));
        }
        let banned = a.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
            "menu_ban true" => Some(true),
            "menu_ban false" => Some(false),
            _ => None,
        }) == Some(true);
        if let Some((code, at)) = self.talking {
            if banned {
                self.talked.push(code);
                self.talking = None;
            } else if f > at + 120 {
                self.talking = None;
            }
        }
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        if !playing || banned || a.ui().menu_type() != -1 || self.talking.is_some() {
            return None;
        }
        let code = w
            .event_targets()
            .iter()
            .filter(|&&(t, _)| matches!(t, 3 | 4))
            .map(|&(_, c)| i32::from(c))
            .find(|c| !self.talked.contains(c))?;
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let aimed = match w.command_target_id() {
            Some(CharId::Npc(c)) => Some(c),
            _ => None,
        };
        if aimed == Some(code) {
            if f.is_multiple_of(8) {
                self.talking = Some((code, f));
                return Some(Raw { buttons: Buttons::CROSS, ..still });
            }
            return Some(still);
        }
        let to = w.char_pos(3, code as i16)?.map(f32::from_bits);
        let p = w.kite().pos().map(f32::from_bits);
        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
        if (to[0] - p[0]).hypot(to[1] - p[1]) < 400.0 {
            self.path.clear();
            return Some(stick_toward(cam_z, (to[0] - p[0]).atan2(-(to[1] - p[1]))));
        }
        if f.is_multiple_of(60) {
            let stopped = self.mark.is_some_and(|m| (m[0] - p[0]).hypot(m[1] - p[1]) < 60.0);
            if stopped || self.path.is_empty() {
                let mid = [(p[0] + to[0]) / 2.0, (p[1] + to[1]) / 2.0];
                let span = (to[0] - p[0]).abs().max((to[1] - p[1]).abs());
                let n = ((span + 4000.0) / 150.0) as i32 | 1;
                let near = |q: [f32; 2], _| (q[0] - to[0]).hypot(q[1] - to[1]) < 300.0;
                self.path = path_to(w.place_hits(), [p[0], p[1], p[2]], mid, n, 150.0, near);
            }
            self.mark = Some([p[0], p[1]]);
        }
        while self.path.len() > 1 && (self.path[0][0] - p[0]).hypot(self.path[0][1] - p[1]) < 150.0 {
            self.path.remove(0);
        }
        let q = self.path.first().copied().unwrap_or([to[0], to[1]]);
        Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
    }

    /// The fight through the menus, one action at a time ([`Self::choose`]);
    /// a heal, cure or revive before a walk after the foe. Against a boss
    /// the party's HP is watched for the most a member loses in a second.
    fn fight(&mut self, a: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        self.now = f;
        // The hold's clock: from its start to a break or its end.
        let sc = a.world().scene();
        let broke = a
            .world()
            .combat()
            .enemies()
            .into_iter()
            .any(|e| a.world().combat().scene.param(e).is_some_and(|p| p.pp_count > 0) && self.core_foe(a, e));
        match (self.holds_back(a) && !broke, self.hold_since) {
            (true, Some(t)) if f > t + HOLD_TRIES => {
                (self.hold_failed, self.hold_since) = (Some((sc.area, sc.field)), None);
                // A farm whose cores no drain gives: another.
                if self.farming && self.detour == Some(sc.field as i16) {
                    self.barren.push(sc.field as i16);
                    self.detour = None;
                }
            }
            (true, Some(_)) => {}
            (true, None) => self.hold_since = Some(f),
            (false, _) => self.hold_since = None,
        }
        self.held = self.walker.held(a, f);
        let w = a.world();
        let ui = a.ui();
        let m = &ui.ctrl;
        let t = ui.menu_type();
        let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
        let press = |b: Buttons| if f.is_multiple_of(8) { Raw { buttons: b, ..still } } else { still };
        let go_to = |row: i16| match m.list().select {
            s if s == row => Buttons::CROSS,
            s if s < row => Buttons::DOWN,
            _ => Buttons::UP,
        };
        let go_to_item = |item: i16| {
            let l = m.list();
            match l.items.iter().take(l.y.max(0) as usize).position(|&it| it == item) {
                Some(r) => go_to(r as i16),
                None => Buttons::NONE,
            }
        };
        let c = w.combat();
        let fighting = c.battle.in_battle != 0;
        if !fighting {
            self.skills_ordered = None;
        }
        // A boss fight's worst second, and with no aids any fight's
        // (Outbreak's dungeon 71 took lone Kite from 945 to 576 and then
        // to nothing, the second blow above the 45% a heal waits for).
        if fighting && (self.unaided || c.boss.as_ref().is_some_and(|r| !r.exit)) {
            let hp: Vec<i16> = c.members.iter().map(|&(_, k)| c.scene.chars[k].hp).collect();
            if hp.len() == self.party_hp.len() {
                let lost = hp.iter().zip(&self.party_hp).map(|(&now, &was)| i32::from(was - now).max(0)).collect();
                self.losses.push_back(lost);
                if self.losses.len() > 60 {
                    self.losses.pop_front();
                }
                let second = (0..hp.len()).map(|m| self.losses.iter().map(|l| l[m]).sum::<i32>()).max();
                self.worst_hit = self.worst_hit.max(second.unwrap_or(0));
            } else {
                self.losses.clear();
            }
            self.party_hp = hp;
        } else {
            (self.party_hp, self.worst_hit) = (Vec::new(), 0);
            self.losses.clear();
        }
        // Kite held (a boss's cinema), asleep, paralysed, confused or
        // charmed: no menu opens for him, so no action begins, and one not
        // yet open is given up.
        // Getting up from a revive (`dead` 5, 78 frames) too: a menu opened
        // then sleeps the world, and him with it, until the action gives up.
        let stuck = c.members.first().is_some_and(|&(_, k)| {
            use piney_battle::param::cond;
            let v = &c.scene.chars[k].cond;
            v[cond::DEAD] == 5
                || [cond::HOLD, cond::SLEEP, cond::PARALYSIS, cond::CONFUSION, cond::CHARM].iter().any(|&i| v[i] != 0)
        });
        if stuck && t == -1 && (self.action.is_none() || !self.opened) {
            self.action = None;
            return None;
        }
        if let Some(act) = self.action {
            // A menu changing (`CheckMenuType` answers the last list's
            // number, 92 from Mutation on, while `menu` and `menuNext`
            // differ: a window fading out to another or to none): neither
            // open nor shut yet, so no press.
            let changing = m.menu != m.menu_next;
            self.opened |= t != -1 && !changing;
            if f > self.began + 600 {
                self.action = None;
                self.ended = Some(f);
                return None;
            }
            if changing {
                return Some(still);
            }
            if self.opened && t == -1 {
                self.action = None;
                // A heal or item takes its time to land (the HP it mends
                // is read again after); an order or Kite's attack does not.
                self.ended = Some(match act {
                    Action::Designate { .. } => f + 180,
                    _ if act.mends() && !matches!(act, Action::Chat { .. }) => f + 90,
                    _ => f,
                });
                return None;
            }
            // A skill at a boss's part: the cursor down the candidates
            // until the command target is [`focus`]'s (a few rounds at most).
            let aim = (t == 65
                && m.proccess == 1
                && matches!(act, Action::Skill { target: None, .. } | Action::Item { target: -1, .. }))
                || (t == 73 && m.proccess != 10 && matches!(act, Action::Designate { page: 1, .. }));
            let to_drain = || {
                matches!(act, Action::Skill { page: 5, .. })
                    .then(|| drain_candidates(c).into_iter().find(|&e| drainable(&c.scene, e, self.core_foe(a, e))))
                    .flatten()
            };
            if aim && let Some(part) = focus(c).or_else(to_drain).or_else(|| prey(c, &self.field_hopeless)) {
                let on = w.targeting().target == Some(CharId::Scene(part));
                if !on && self.target_tries < 24 {
                    if f.is_multiple_of(8) {
                        self.target_tries += 1;
                    }
                    return Some(press(Buttons::DOWN));
                }
                if on && t == 73 {
                    return Some(press(Buttons::CROSS));
                }
            }
            // The target menu's "no target" (none in the skill's reach):
            // the action given up; the menus are backed out below.
            if t == 65 && m.proccess == 2 && matches!(act, Action::Skill { .. }) {
                self.action = None;
                self.ended = Some(f);
                return Some(press(Buttons::CROSS));
            }
            let party = w.party();
            return Some(match (t, act) {
                (-1, Action::Skill { .. } | Action::Item { .. } | Action::Equip { .. }) => press(Buttons::TRIANGLE),
                (-1, _) => press(Buttons::SQUARE),
                (3, Action::Chat { page, .. }) if m.list().page != page => {
                    press(if m.list().page < page { Buttons::RIGHT } else { Buttons::LEFT })
                }
                (3, Action::Chat { row, .. }) => press(go_to(row)),
                (3, Action::Designate { .. }) if m.list().page != 2 => press(Buttons::RIGHT),
                (3, Action::Designate { slot, .. }) => press(go_to(slot as i16 - 1)),
                // "Use a skill": first, but under the three orders of a
                // fight on Japan's Vol. 1.
                (71, _) => {
                    let below = w.volume().first() && w.combat().battle.in_battle != 0;
                    press(go_to(if below { 3 } else { 0 }))
                }
                (72, Action::Designate { page, .. }) if m.list().page != page => {
                    press(if m.list().page < page { Buttons::RIGHT } else { Buttons::LEFT })
                }
                (72, Action::Designate { slot, page, skill, .. }) => {
                    let list = piney_fieldui::items::skill_list(
                        &ui.texts().items,
                        w.state(),
                        party[slot] as usize,
                        i32::from(page),
                    );
                    press(go_to(list.iter().position(|&x| x == skill).unwrap_or(0) as i16))
                }
                // The target is not among the menu's (his condition
                // other than normal): back out.
                (73, _) if m.proccess == 10 => press(Buttons::CROSS),
                (73, Action::Designate { target, .. }) if target >= m.list().my => press(Buttons::CIRCLE),
                (73, Action::Designate { target, .. }) => press(go_to(target)),
                // "Cannot be used while dead."
                (0..=2, _) if (2..=3).contains(&m.proccess) => press(Buttons::CROSS),
                // A skill refused (SP short, Data Drain barred): its window.
                (4, _) if (2..=3).contains(&m.proccess) => press(Buttons::CROSS),
                // Equipment (63): the weapon page (0), down to the bag's
                // pieces, the one's row, OK; worn, back out.
                (0..=2 | 63, Action::Equip { id }) if kite_weapon(w.state()).2 == id => press(Buttons::CIRCLE),
                (0..=2, Action::Equip { .. }) => press(go_to_item(63)),
                (63, Action::Equip { .. }) if m.list().page != 0 => press(Buttons::R1),
                (63, Action::Equip { .. }) if m.list().index != 1 => press(Buttons::DOWN),
                (63, Action::Equip { id }) => {
                    let (cat, max, worn) = kite_weapon(w.state());
                    let raw = &ui.texts().pers.equip_raw;
                    let row = (0..piney_fieldui::items::ITEMS)
                        .map(|k| piney_fieldui::items::save_item(w.state(), 0, k))
                        .filter(|it| {
                            i32::from(it.cat) == cat && it.id != worn && raw.level(cat, i32::from(it.id)) <= max
                        })
                        .position(|it| it.id == id);
                    press(row.map_or(Buttons::CIRCLE, |r| go_to(r as i16)))
                }
                (0..=2, Action::Skill { .. }) => press(go_to_item(4)),
                (0..=2, Action::Item { .. }) => press(go_to_item(5)),
                (4, Action::Skill { page, .. }) if m.list().page != page => {
                    press(if m.list().page < page { Buttons::RIGHT } else { Buttons::LEFT })
                }
                (4, Action::Skill { page, skill, .. }) => {
                    let list = piney_fieldui::items::skill_list(&ui.texts().items, w.state(), 0, i32::from(page));
                    press(go_to(list.iter().position(|&x| x == skill).unwrap_or(0) as i16))
                }
                (5, Action::Item { cat, .. }) if m.list().page != page_of(&ui.texts().items, cat) => {
                    press(if m.list().page < page_of(&ui.texts().items, cat) { Buttons::RIGHT } else { Buttons::LEFT })
                }
                (5, Action::Item { cat, id, .. }) => {
                    let page = i32::from(page_of(&ui.texts().items, cat));
                    let list = piney_fieldui::items::item_list(&ui.texts().items, w.state(), 0, page);
                    let row = list.iter().position(|it| (it.cat, it.id) == (cat, id));
                    press(row.map_or(Buttons::CIRCLE, |r| go_to(r as i16)))
                }
                (65, _) if m.proccess == 2 => press(Buttons::CROSS),
                // A charm at a foe (`target` -1): on whoever the cursor
                // was walked to.
                (65, Action::Item { target: -1, .. }) => press(Buttons::CROSS),
                (65, Action::Skill { target: Some(r), .. } | Action::Item { target: r, .. }) => {
                    press(if r >= m.list().my { Buttons::CIRCLE } else { go_to(r) })
                }
                (65, _) => press(Buttons::CROSS),
                // Data Drain's own menu: its movie, messages and drops take OK.
                (66, _) => press(Buttons::CROSS),
                // Anything else the action opened: back out.
                _ => press(Buttons::CIRCLE),
            });
        }
        // A menu of the last action's still up (its target gone): out.
        // (The target menu's message, no target left, takes OK.)
        // (In a field or dungeon only the pilot opens these.)
        if !self.gating && [0, 1, 2, 3, 4, 5, 65, 66, 71, 72, 73].contains(&t) {
            let message = t == 66
                || (t == 65 && m.proccess == 2)
                || (t == 73 && m.proccess == 10)
                || (t == 71 && (10..=11).contains(&m.proccess))
                || ((0..=2).contains(&t) && (2..=3).contains(&m.proccess))
                || (t == 4 && (2..=3).contains(&m.proccess));
            return Some(press(if message { Buttons::CROSS } else { Buttons::CIRCLE }));
        }
        // A broken protect does not wait for the last skill to land: the
        // break is short (Fidchell's under 300 frames).
        let broken = drain_candidates(c).into_iter().any(|e| drainable(&c.scene, e, self.core_foe(a, e)));
        // While the last action lands no new one begins; against a boss
        // Kite still goes after it and strikes (nothing else moves him in
        // its arena).
        let waiting = !broken && self.ended.is_some_and(|at| f < at + 60);
        if t != -1 || (waiting && !c.boss.as_ref().is_some_and(|r| !r.exit)) {
            return None;
        }
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        let banned = a.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
            "menu_ban true" => Some(true),
            "menu_ban false" => Some(false),
            _ => None,
        });
        if !playing || banned == Some(true) {
            return None;
        }
        if std::env::var_os("PINEY_DEBUG_PILOT").is_some() && f.is_multiple_of(300) {
            kyvia_trace(a, f);
        }
        if let Some(raw) = flee_wave(a).or_else(|| flee_seeds(a)).or_else(|| kyvia_place(a)) {
            return Some(raw);
        }
        let haste = haste_for_gold(a).filter(|_| !waiting);
        let chosen = haste.or_else(|| self.choose(a)).filter(|_| !waiting);
        if haste.is_none()
            && !chosen.is_some_and(|act| act.mends() || matches!(act, Action::Skill { .. }))
            && let Some(raw) = approach_boss(a)
                .or_else(|| approach_part(a))
                .or_else(|| approach_roamer(a))
                .or_else(|| self.approach_bug(a, f))
                .or_else(|| self.approach_foe(a, f))
        {
            return Some(raw);
        }
        // No skill to pay for (god's SP hid it): the action button's plain
        // blow at the foe the command target names.
        let Some(act) = chosen else {
            // Alone where the story sends him: no blows, the walk on.
            if self.lone_here(a) {
                return None;
            }
            let on_foe = matches!(w.command_target_id(), Some(CharId::Scene(_)));
            // Holding the members back with no foe in his reach (QUA's
            // Napylons stand off at 300, where the walk after foes stops):
            // up to the nearest he holds them for.
            if fighting && !on_foe && self.holds_back(a) {
                let p = w.kite().pos().map(f32::from_bits);
                let near = c
                    .enemies()
                    .into_iter()
                    .filter(|&e| c.scene.chars[e].hp > 0 && self.core_foe(a, e))
                    .map(|e| c.scene.chars[e].pos.map(f32::from_bits))
                    .min_by(|q, r| (q[0] - p[0]).hypot(q[1] - p[1]).total_cmp(&(r[0] - p[0]).hypot(r[1] - p[1])));
                if let Some(q) = near {
                    return self.walk_after(w, q, 120.0, f, false);
                }
            }
            // A golden goblin is in reach for a frame or two: at once.
            let gold = self.quarry.is_some_and(|q| shakes_off_holds(c, q) && c.scene.chars[q].hp > 0);
            let every = if gold { 2 } else { 8 };
            let blow = if f.is_multiple_of(every) { Raw { buttons: Buttons::CROSS, ..still } } else { still };
            return (fighting && on_foe).then_some(blow);
        };
        if std::env::var_os("PINEY_DEBUG_PILOT").is_some() {
            eprintln!("ACT {f} {act:?}");
        }
        match act {
            Action::Chat { page: 0, row: r @ (0 | 6) } => self.skills_ordered = Some(r == 6),
            Action::Chat { page: 0, row: 1 } => self.first_aid_at = Some(f),
            _ => {}
        }
        self.action = Some(act);
        self.opened = false;
        self.began = f;
        self.target_tries = 0;
        Some(still)
    }

    /// The next action: at a fight's start the order to both members
    /// (Magic! or Skills! by the foe's defences); someone down, a member's
    /// Rip Maen, else Kite's Resurrect; someone charmed, confused or asleep,
    /// Kite's Rip Synk or a Restorative; someone low (under 45% of his HP,
    /// 60% or the boss's worst second against a boss, 70% out of a fight),
    /// a member's heal, else Kite's, a potion, First Aid!; someone dry of SP
    /// (a third out of a fight, a sixth against a boss), a Mage's Soul; in a
    /// fight, Kite's strongest skill in reach that hurts the nearest foe.
    fn choose(&self, a: &crate::mode::area::AreaMode) -> Option<Action> {
        let w = a.world();
        let ui = a.ui();
        let c = w.combat();
        let fighting = c.battle.in_battle != 0;
        let party = w.party();
        let chars: Vec<Option<&piney_battle::chara::Char>> =
            party.iter().map(|&id| if id < 0 { None } else { c.who(id).map(|k| &c.scene.chars[k]) }).collect();
        let members = chars.iter().skip(1).filter(|ch| ch.is_some()).count();
        let kite_at = chars.first().copied().flatten().map(|k| k.pos.map(f32::from_bits));
        let foe = focus(c).or_else(|| prey(c, &self.field_hopeless)).or_else(|| {
            foes(c).into_iter().filter(|&e| c.scene.chars[e].hp > 0).min_by(|&x, &y| {
                let d = |e: usize| {
                    let q = c.scene.chars[e].pos.map(f32::from_bits);
                    kite_at.map_or(0.0, |p| (q[0] - p[0]).hypot(q[1] - p[1]))
                };
                d(x).total_cmp(&d(y))
            })
        });
        // What a sure hit of `sk` from Kite does to foe `e` (`CalcBattleDamage`
        // at 100, the foe untouched): 0 while its Exdefense holds against the
        // skill (Gaia Turtle's physical, Black Death's magic).
        let t = &c.data.t;
        let sure = |e: usize, sk: &piney_battle::param::SkillParam| {
            let Some(k) = chars.first().copied().flatten() else { return -1 };
            let mut tgt = c.scene.view(e).into_owned();
            let (mut none, env) = (|| 0, piney_battle::chara::Env::default());
            let roll = piney_battle::rules::damage::Roll::Quiet(100);
            let one = piney_data::vu0::ONE;
            let sw = piney_battle::rules::damage::Swing::new(sk, one, roll, true);
            piney_battle::rules::damage::calc_battle_damage(t, k, &mut tgt, sw, &mut none, &env, &mut Vec::new()).dmg
        };
        let hurts = |sid: i32| t.skill(sid).is_none_or(|sk| foe.is_none_or(|e| sure(e, sk) != 0));
        // Foe `e` barred by its Exdefense from blows (kind 1) or spells (2).
        let bars = |e: usize, kind: i32| {
            t.skill(1).is_some_and(|sk| sure(e, &piney_battle::param::SkillParam { ty: kind, ..sk.clone() }) == 0)
        };
        let barred = |kind: i32| foe.is_some_and(|e| bars(e, kind));
        let by_defence = foe.is_some_and(|e| match &c.scene.chars[e].body {
            piney_battle::chara::Body::Foe(fo) => {
                use piney_battle::param::elm;
                // Gorre's brothers share one protect gauge, which each
                // fills by the lower of its two PP defences (9990 against
                // the other kind): the kind that breaks it.
                if fo.boss.as_ref().is_some_and(|b| b.def == &piney_battle::boss::defs::BROTHER) {
                    fo.row.p_def_pp > fo.row.m_def_pp
                } else {
                    let real = c.scene.real(e);
                    real[elm::P_DEF] > real[elm::M_DEF]
                }
            }
            _ => false,
        });
        let magic = match (barred(1), barred(2)) {
            (true, false) => true,
            (false, true) => false,
            _ => by_defence,
        };
        // A boss that guards neither kind more (Macha's 6000 and 6000):
        // Kite's strongest skill of either page.
        let even = c.boss.as_ref().is_some_and(|r| !r.exit)
            && !barred(1)
            && !barred(2)
            && foe.is_some_and(|e| {
                use piney_battle::param::elm;
                let real = c.scene.real(e);
                real[elm::P_DEF] == real[elm::M_DEF]
            });
        // A boss or a Data Bug with its protect broken (`pp_count` frames
        // left): Kite's Data Drain (Skills, page 5, skill 2) before the
        // break mends.
        let broken = drain_candidates(c).into_iter().any(|e| drainable(&c.scene, e, self.held || self.core_foe(a, e)));
        let drains = piney_fieldui::items::skill_list(&ui.texts().items, w.state(), 0, 5)[0] == DATA_DRAIN;
        let items = &ui.texts().items;
        let state = w.state();
        let carried = |(cat, id): (i8, i16)| {
            (0..piney_fieldui::items::ITEMS)
                .map(|k| piney_fieldui::items::save_item(state, 0, k))
                .any(|it| (it.cat, it.id) == (cat, id) && it.num > 0)
        };
        if fighting
            && broken
            && drains
            && let Some(k) = chars.first().copied().flatten().filter(|k| k.hp > 0)
        {
            // Short of its SP (the menu refuses it): a Mage's Soul first.
            let cost = items.skill(i32::from(DATA_DRAIN)).map_or(0, |p| p.cost);
            if i32::from(k.sp) >= cost {
                return Some(Action::Skill { page: 5, skill: DATA_DRAIN, target: None });
            }
            if carried(MAGES_SOUL) {
                return Some(Action::Item { cat: MAGES_SOUL.0, id: MAGES_SOUL.1, target: 0 });
            }
        }
        let down = |ch: &piney_battle::chara::Char| ch.hp <= 0;
        // Against a boss whose spells take some 700 HP at once (Macha's
        // Pha- spells), before a hit can fell him.
        let boss = c.boss.as_ref().is_some_and(|r| !r.exit);
        let limit = match (fighting, boss) {
            (true, true) => 60,
            (true, false) => 45,
            _ => 70,
        };
        let worst = if fighting && (boss || self.unaided) { self.worst_hit * 5 / 4 } else { 0 };
        let low = |ch: &piney_battle::chara::Char| {
            ch.hp > 0
                && ch.cond.v[0] == 0
                && (i32::from(ch.hp) * 100 < i32::from(ch.max_hp) * limit
                    || (i32::from(ch.hp) <= worst && ch.hp < ch.max_hp))
        };
        // The menus' target rows: the party in order, the fallen for a
        // revive, those in a normal condition else.
        let fallen = |ch: &piney_battle::chara::Char| ch.cond.v[0] != 0 && ch.cond.v[0] != 5;
        let row = |who: usize, revive: bool| {
            chars[..who]
                .iter()
                .filter(|ch| ch.is_some_and(|ch| if revive { fallen(ch) } else { ch.cond.v[0] == 0 }))
                .count() as i16
        };
        let kite = chars.first().copied().flatten().filter(|k| !down(k));
        // ChatMenu1 refuses an order to a member whose `condition[0]` is
        // not 0 (down, or still getting up from a revive: 5).
        let can_order = |ch: &&piney_battle::chara::Char| !down(ch) && ch.cond.v[0] == 0;
        let member_skill = |revive: bool| {
            (1..party.len()).find_map(|slot| {
                let ch = chars[slot].filter(can_order)?;
                let list = piney_fieldui::items::skill_list(items, state, party[slot] as usize, 2);
                let skill = list.iter().copied().filter(|&x| x >= 0).find(|&x| {
                    let cost = items.skill(i32::from(x)).map_or(i32::MAX, |p| p.cost);
                    (x == RIP_MAEN) == revive && !(178..180).contains(&x) && cost <= i32::from(ch.sp)
                })?;
                Some((slot, skill))
            })
        };
        if let Some(who) = chars.iter().position(|ch| ch.is_some_and(down)) {
            let target = row(who, true);
            if let Some((slot, skill)) = member_skill(true) {
                return Some(Action::Designate { slot, page: 2, skill, target });
            }
            if kite.is_some() && carried(RESURRECT) {
                return Some(Action::Item { cat: RESURRECT.0, id: RESURRECT.1, target });
            }
            // A member who knows Rip Maen short of its SP: a Mage's Soul.
            let cost = items.skill(i32::from(RIP_MAEN)).map_or(i32::MAX, |p| p.cost);
            let short = (1..party.len()).find(|&slot| {
                chars[slot].is_some_and(|ch| {
                    !down(ch)
                        && ch.cond.v[0] == 0
                        && i32::from(ch.sp) < cost
                        && piney_fieldui::items::skill_list(items, state, party[slot] as usize, 2).contains(&RIP_MAEN)
                })
            });
            if let Some(slot) = short
                && kite.is_some()
                && carried(MAGES_SOUL)
            {
                return Some(Action::Item { cat: MAGES_SOUL.0, id: MAGES_SOUL.1, target: row(slot, false) });
            }
            if fighting && members > 0 && self.first_aid_at.is_none_or(|at| self.now > at + 600) {
                return Some(Action::Chat { page: 0, row: 1 });
            }
        }
        // A member charmed, confused or asleep (Macha's wave confuses, and
        // the confused strike the party): Kite's Rip Synk, else a
        // Restorative.
        use piney_battle::param::cond;
        let lost = |ch: &piney_battle::chara::Char| {
            !down(ch) && [cond::SLEEP, cond::CONFUSION, cond::CHARM].iter().any(|&i| ch.cond.v[i] != 0)
        };
        if fighting
            && let Some(k) = kite
            && let Some(who) = chars.iter().position(|ch| ch.is_some_and(lost))
        {
            let target = row(who, false);
            let cost = items.skill(i32::from(RIP_SYNK)).map_or(i32::MAX, |p| p.cost);
            let knows = piney_fieldui::items::skill_list(items, state, 0, 2).contains(&RIP_SYNK);
            if knows && i32::from(k.sp) >= cost {
                return Some(Action::Skill { page: 2, skill: RIP_SYNK, target: Some(target) });
            }
            if carried(RESTORATIVE) {
                return Some(Action::Item { cat: RESTORATIVE.0, id: RESTORATIVE.1, target });
            }
        }
        let lowest = chars
            .iter()
            .enumerate()
            .filter(|(_, ch)| ch.is_some_and(low))
            .min_by_key(|(_, ch)| ch.map_or(i32::MAX, |ch| i32::from(ch.hp) * 100 / i32::from(ch.max_hp).max(1)))
            .map(|(k, _)| k);
        if let Some(who) = lowest {
            let target = row(who, false);
            let (missing, max) = chars[who].map_or((0, 0), |ch| (i32::from(ch.max_hp - ch.hp), i32::from(ch.max_hp)));
            let member_heal = (1..party.len()).find_map(|slot| {
                let ch = chars[slot].filter(can_order)?;
                let list = piney_fieldui::items::skill_list(items, state, party[slot] as usize, 2);
                pick_heal(items, &list, ch.sp, missing, max).map(|skill| (slot, skill))
            });
            if let Some((slot, skill)) = member_heal {
                return Some(Action::Designate { slot, page: 2, skill, target });
            }
            if let Some(k) = kite {
                // Kite's heal (Repth, else the cheapest he has the SP for:
                // Quarantine's Kite knows Pha Repth), else a Healing Potion,
                // else the cheapest item that casts a heal (Recovery Drink).
                let heals = |x: i16| items.skill(i32::from(x)).is_some_and(|p| p.kind & HEAL != 0);
                let cost = |x: i16| items.skill(i32::from(x)).map_or(i32::MAX, |p| p.cost);
                let known = piney_fieldui::items::skill_list(items, state, 0, 2);
                let skill = pick_heal(items, &known, k.sp, missing, max).or_else(|| {
                    known
                        .iter()
                        .copied()
                        .filter(|&x| x >= 0 && heals(x) && cost(x) <= i32::from(k.sp))
                        .min_by_key(|&x| (x != REPTH, cost(x)))
                });
                if let Some(skill) = skill {
                    return Some(Action::Skill { page: 2, skill, target: Some(target) });
                }
                // Out of a fight, rest for the SP instead (`resting`).
                let rest = !fighting && self.resting(a);
                if !rest && carried(POTION) {
                    return Some(Action::Item { cat: POTION.0, id: POTION.1, target });
                }
                let potion = (0..piney_fieldui::items::ITEMS)
                    .map(|n| piney_fieldui::items::save_item(state, 0, n))
                    .filter(|it| it.num > 0)
                    .filter_map(|it| {
                        let p = items.item(i32::from(it.cat), i32::from(it.id))?;
                        items.skill(p.skill).is_some_and(|sk| sk.kind & HEAL != 0).then_some((it, p.price))
                    })
                    .min_by_key(|&(_, price)| price);
                if let Some((it, _)) = potion.filter(|_| !rest) {
                    return Some(Action::Item { cat: it.cat, id: it.id, target });
                }
            }
            if fighting && members > 0 && self.first_aid_at.is_none_or(|at| self.now > at + 600) {
                return Some(Action::Chat { page: 0, row: 1 });
            }
        }
        // A foe whose drain gives a core still short ([`Self::core_foe`]),
        // its protect whole: the members told to heal only (Strategy's
        // fourth, strategy 3: they aim and mend, never strike) and Kite's
        // plain blows alone, so the gauge fills before the kill. The
        // party's strategy (`saveData.tactics`) holds into the next fight;
        // with no such foe about, back to the first (7, as a new game's).
        let tactics = state.save.u8(piney_fieldui::menus::chat::TACTICS);
        let holding = self.holds_back(a);
        if members > 0 && kite.is_some() && self.unaided && holding != (tactics == 10) {
            return Some(Action::Chat { page: 1, row: if holding { 3 } else { 0 } });
        }
        if holding {
            return None;
        }
        // The order to both members at a fight's start, once no one needs
        // mending; again when the boss part fought needs the other kind.
        let reorder = focus(c).is_some() && self.skills_ordered != Some(magic);
        if fighting && members > 0 && (self.skills_ordered.is_none() || reorder) {
            return Some(Action::Chat { page: 0, row: if magic { 6 } else { 0 } });
        }
        // Out of a fight, someone under a third of his SP; in a boss fight,
        // someone under a sixth (his heals and revives cost 10-50).
        let dry_under = match (fighting, boss) {
            (false, _) => Some(3),
            (true, true) => Some(6),
            (true, false) => None,
        };
        if let Some(part) = dry_under
            && kite.is_some()
            && carried(MAGES_SOUL)
            && let Some(dry) = chars.iter().position(|ch| {
                ch.is_some_and(|ch| {
                    !down(ch) && ch.cond.v[0] == 0 && ch.max_sp > 0 && i32::from(ch.sp) * part < i32::from(ch.max_sp)
                })
            })
        {
            return Some(Action::Item { cat: MAGES_SOUL.0, id: MAGES_SOUL.1, target: row(dry, false) });
        }
        // Out of a fight, a better weapon in the bag (bought, or a box's)
        // put on.
        if !fighting
            && self.unaided
            && kite.is_some()
            && let Some(id) = bag_weapon(&ui.texts().pers.equip_raw, state)
        {
            return Some(Action::Equip { id });
        }
        if !fighting {
            return None;
        }
        // Else a member's spell of the element the foe resists least, if
        // under 100, at the nearest foe.
        let member_spell = || -> Option<Action> {
            let reach = |e: usize| {
                let q = c.scene.chars[e].pos.map(f32::from_bits);
                kite_at.is_some_and(|p| (q[0] - p[0]).hypot(q[1] - p[1]) < 1500.0)
            };
            if fighting
                && let Some(e) = foe.filter(|&e| reach(e))
                && c.scene.chars[e].foe_state().is_some()
            {
                let real = c.scene.real(e);
                let resist = |x: i16| {
                    let kind = items.skill(i32::from(x)).map_or(0, |p| p.kind);
                    (0..6).filter(|i| kind & (4 << i) != 0).map(|i| real[8 + i]).min().unwrap_or(i16::MAX)
                };
                let best = (1..party.len())
                    .filter_map(|slot| {
                        let ch = chars[slot].filter(can_order)?;
                        let list = piney_fieldui::items::skill_list(items, state, party[slot] as usize, 1);
                        let skill = list
                            .iter()
                            .copied()
                            .filter(|&x| x >= 0)
                            .filter(|&x| items.skill(i32::from(x)).is_some_and(|p| p.cost <= i32::from(ch.sp)))
                            .filter(|&x| hurts(i32::from(x)))
                            .min_by_key(|&x| resist(x))?;
                        Some((slot, skill, resist(skill)))
                    })
                    .min_by_key(|&(_, _, r)| r);
                // At a boss part that magic hurts (Kyvia's core resists no
                // element but guards against one kind), any spell.
                let at_part = magic && focus(c) == Some(e);
                if let Some((slot, skill, r)) = best
                    && (r < 100 || at_part)
                {
                    return Some(Action::Designate { slot, page: 1, skill, target: 0 });
                }
            }
            None
        };
        // Out of a boss fight Kite's own strongest skill in reach first: a
        // member's order holds the pilot for its 180 frames, while Kite
        // stands idle. Against a boss the members' spells first, as tuned.
        let kite_skill = || -> Option<Action> {
            let kite = kite?;
            let p = kite.pos.map(f32::from_bits);
            let dist = |e: usize| {
                let q = c.scene.chars[e].pos.map(f32::from_bits);
                (q[0] - p[0]).hypot(q[1] - p[1])
            };
            // Not a foe the walk has given up on, unless it still goes at it
            // (the room's doors shut until it falls): its blows alone may not
            // do (Deadly Present's Exdefense bars them). A boss as far as a
            // skill reaches (a spell at Macha as she flees).
            // Or one whose skill aims at the party (a caster standing off):
            // a spell reaches it.
            let party_chars: Vec<usize> = c.members.iter().map(|&(_, k)| k).collect();
            let aims = |e: usize| c.scene.chars[e].target_char.is_some_and(|t| party_chars.contains(&t));
            // The party's prey first ([`prey`]), else the nearest.
            let candidates = || {
                foes(c)
                    .into_iter()
                    .filter(|&e| {
                        (!self.walker.hopeless.contains(&e) || self.walker.foe == Some(e))
                            && !self.field_hopeless.contains(&e)
                            && c.scene.chars[e].hp > 0
                    })
                    .map(|e| (e, dist(e)))
                    .filter(|&(e, d)| d < 600.0 || boss || aims(e))
            };
            let (near, nearest) = prey(c, &self.field_hopeless)
                .and_then(|e| candidates().find(|&(x, _)| x == e))
                .or_else(|| candidates().min_by(|x, y| x.1.total_cmp(&y.1)))?;
            // A golden goblin that shakes off holds (see [`shakes_off_holds`]):
            // the plain blow.
            if shakes_off_holds(c, near) {
                return None;
            }
            // Of the skills whose reach (`triggerRange`) holds the nearest foe
            // (the target menu offers no one beyond it: Gale of Swords' 350),
            // the strongest (`atk` by `dmgRate`, over the foe's resistance to
            // its element), of the page the foe is weaker to, else of the other
            // (a spell from afar rather than a chase).
            let resist = |sk: &piney_battle::param::SkillParam| {
                let el = foe.filter(|&e| c.scene.chars[e].foe_state().is_some()).map(|e| *c.scene.real(e));
                (0..6)
                    .filter(|&i| sk.attr[i] != 0)
                    .map(|i| el.map_or(100, |r| i32::from(r[8 + i])))
                    .min()
                    .unwrap_or(100)
                    .max(1)
            };
            let strength = |x: i16| {
                c.data
                    .t
                    .skill(i32::from(x))
                    .map_or(0, |sk| i32::from(sk.atk) * i32::from(sk.dmg_rate) * 100 / resist(sk))
            };
            let pages = if magic { [1, 0] } else { [0, 1] };
            let best = |page: i32| {
                let reach = |x: &i16| {
                    items
                        .skill(i32::from(*x))
                        .is_some_and(|sk| sk.cost <= i32::from(kite.sp) && nearest < sk.trigger_range)
                };
                let list = piney_fieldui::items::skill_list(items, state, 0, page);
                let usable = list.iter().copied().filter(|&x| x >= 0).filter(reach).filter(|&x| hurts(i32::from(x)));
                usable.max_by_key(|&x| strength(x)).map(|x| (page, x))
            };
            let (page, skill) = if even {
                pages.into_iter().filter_map(best).max_by_key(|&(_, x)| strength(x))?
            } else {
                pages.into_iter().find_map(best)?
            };
            // Out of a boss fight, a foe the blows reach: the skill only when
            // its sure hit is three plain blows' or more (a cast and its
            // menus take the time of some three blows).
            // A Data Bug's HP holds until its protect breaks, which the
            // skills' attack fills the faster (`(atk + skill atk)^2`):
            // not there.
            if !boss && nearest < 600.0 && c.scene.chars[near].ty() & DATA_BUG == 0 {
                let blow = t.skill(1).map_or(0, |sk| sure(near, sk));
                let hit = t.skill(i32::from(skill)).map_or(0, |sk| sure(near, sk));
                if blow > 0 && hit < 3 * blow {
                    return None;
                }
            }
            Some(Action::Skill { page: page as i16, skill, target: None })
        };
        // A charm of Kite's (`itemTbl` category 11: a spell for no SP), out
        // of a boss fight, when his own skills give nothing: the strongest
        // whose sure hit on the foe is three blows' or more, in its reach.
        let charm = || -> Option<Action> {
            let kite = kite?;
            let e = foe?;
            let q = c.scene.chars[e].pos.map(f32::from_bits);
            let p = kite.pos.map(f32::from_bits);
            let d = (q[0] - p[0]).hypot(q[1] - p[1]);
            let blow = t.skill(1).map_or(0, |sk| sure(e, sk)).max(1);
            (0..piney_fieldui::items::ITEMS)
                .map(|n| piney_fieldui::items::save_item(state, 0, n))
                .filter(|it| it.cat == 11 && it.num > 0 && (it.cat, it.id) != SPEED_CHARM)
                .filter_map(|it| {
                    let sid = items.item(i32::from(it.cat), i32::from(it.id))?.skill;
                    let hit = sure(e, t.skill(sid)?);
                    let reach = items.skill(sid)?.trigger_range;
                    (d < reach && hit >= 3 * blow).then_some((it, hit))
                })
                .max_by_key(|&(_, hit)| hit)
                .map(|(it, _)| Action::Item { cat: it.cat, id: it.id, target: -1 })
        };
        if boss {
            member_spell().or_else(kite_skill)
        } else if self.lone_here(a) {
            None
        } else {
            kite_skill().or_else(|| if self.unaided { charm() } else { None }).or_else(member_spell)
        }
    }

    /// In a field whose events wait for its foes all down ([`Want::Clear`]),
    /// the first time golden goblins that Kite's blows hurt are seen there:
    /// the Speed Charms (see [`haste_for_gold`]) for the blows their HP
    /// takes, at [`BLOWS_A_CHARM`] a charm, and one more. Short of them, he
    /// goes back to town to buy them (100 GP at any magic shop), as a
    /// player who has met them would; the event's repeatable `entry 5`
    /// block puts them back on his return. GOB3-4's (row 149, pDef 1950:
    /// 70-105 a blow) take some 50 blows: five charms; Kite has two. A
    /// fight that outlasts them (the goblins heal, and one outruns him)
    /// weighs again, at their full HP, one charm more for each run that
    /// fell short (GOB3-1's on Outbreak's own food draws, worklog 596).
    fn provision(&mut self, a: &crate::mode::area::AreaMode) {
        let w = a.world();
        let sc = w.scene();
        // A field whose events want no clearing: no goblins' charms kept
        // for (the town's standing stock comes back).
        if sc.area == kind::FIELD
            && let Some(vm) = a.vm()
            && !story_wants(vm, &w.state().save).contains(&Want::Clear(sc.field as i16))
        {
            self.buys.retain(|b| b.item != SPEED_CHARM);
        }
        if self.leaving || self.action.is_some() || sc.area != kind::FIELD {
            return;
        }
        let charms_left = |w: &piney_world::world::World| -> i32 {
            (0..piney_fieldui::items::ITEMS)
                .map(|n| piney_fieldui::items::save_item(w.state(), 0, n))
                .filter(|it| (it.cat, it.id) == SPEED_CHARM)
                .map(|it| i32::from(it.num))
                .sum()
        };
        let again = self.stocked.contains(&sc.field);
        let hasted = w
            .combat()
            .members
            .first()
            .is_some_and(|&(_, k)| w.combat().scene.chars[k].cond[piney_battle::param::cond::SPEED] != 0);
        if again && (charms_left(w) > 0 || hasted) {
            return;
        }
        let Some(vm) = a.vm() else { return };
        // Once the event's lines are over and Kite is free to act.
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        if !playing
            || vm.playing().is_some()
            || !story_wants(vm, &w.state().save).contains(&Want::Clear(sc.field as i16))
        {
            return;
        }
        let c = w.combat();
        let gold: Vec<usize> = c
            .enemies()
            .into_iter()
            .filter(|&e| c.scene.chars[e].hp > 0 && shakes_off_holds(c, e) && blows_land(c, e))
            .collect();
        if gold.is_empty() {
            return;
        }
        let hp = |e: usize| if again { c.scene.chars[e].max_hp } else { c.scene.chars[e].hp };
        let blows: i32 = gold.iter().map(|&e| i32::from(hp(e)) / kite_hit(c, e, 1, 100).max(1) + 1).sum();
        let short = self.stocked.iter().filter(|&&f| f == sc.field).count() as i32;
        let charms = (blows + BLOWS_A_CHARM - 1) / BLOWS_A_CHARM + 1 + short;
        self.stocked.push(sc.field);
        self.buys.retain(|b| b.item != SPEED_CHARM);
        self.buys.insert(0, Buy { item: SPEED_CHARM, carry: charms });
        self.leaving = charms_left(w) < charms;
        if std::env::var_os("PINEY_DEBUG_PILOT").is_some() {
            eprintln!("PROVISION field {} again {again} charms {charms} leaving {}", sc.field, self.leaving);
        }
    }

    /// In a field, a Data Bug on the lists farther than 350 from Kite, who
    /// knows Data Drain: a walk to it, fight or not (its HP stops at half;
    /// only a drain ends it), as [`Self::walk_after`] goes (event 206's, in
    /// field 13's story map, roams far from the party).
    fn approach_bug(&mut self, a: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        let w = a.world();
        let c = w.combat();
        if piney_fieldui::items::skill_list(&a.ui().texts().items, w.state(), 0, 5)[0] != DATA_DRAIN {
            return None;
        }
        let bug = c.enemies().into_iter().find(|&e| c.scene.chars[e].hp > 0 && c.scene.chars[e].ty() & DATA_BUG != 0);
        let q = bug.map(|e| c.scene.chars[e].pos.map(f32::from_bits))?;
        self.walk_after(w, q, 350.0, f, false)
    }

    /// In a field whose events wait for its foes all down ([`Want::Clear`]),
    /// no live Data Bug ([`Self::approach_bug`]'s: 206's field 13) and no
    /// foe within 300: a walk to the live foe with the least HP (the nearest
    /// of those), as [`Self::walk_after`] goes. Side event 251's three
    /// golden goblins run from Kite and heal: one at a time.
    fn approach_foe(&mut self, a: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        let w = a.world();
        let c = w.combat();
        let sc = w.scene();
        let wants = story_wants(a.vm()?, &w.state().save);
        let clear = wants.contains(&Want::Clear(sc.field as i16));
        if sc.area != kind::FIELD || (!clear && self.lone_here(a)) {
            return None;
        }
        let p = w.kite().pos().map(f32::from_bits);
        let at = |e: usize| c.scene.chars[e].pos.map(f32::from_bits);
        let dist = |e: usize| (at(e)[0] - p[0]).hypot(at(e)[1] - p[1]);
        // Any field's fight: the foes within 1,500 of Kite or aiming at the
        // party, fought back as a player does (the portals the grinding
        // opens bring them); a field to clear: every foe.
        let party: Vec<usize> = c.members.iter().map(|&(_, k)| k).collect();
        let engaged = |e: usize| dist(e) < 1500.0 || c.scene.chars[e].target_char.is_some_and(|t| party.contains(&t));
        // A foe chased in this field that has lost no HP in [`HOPELESS`]
        // frames (a caster keeping its distance) is let be.
        let here = (sc.area, sc.field);
        if self.field_fought.0 != here {
            self.field_fought = (here, Vec::new());
            self.field_hopeless.clear();
        }
        let now = self.now;
        let live: Vec<usize> = c
            .enemies()
            .into_iter()
            .filter(|&e| c.scene.chars[e].hp > 0 && (clear || (self.unaided && engaged(e))))
            .filter(|e| clear || !self.field_hopeless.contains(e))
            .collect();
        if self.unaided {
            for &e in &live {
                let hp = c.scene.chars[e].hp;
                match self.field_fought.1.iter().find(|x| x.0 == e) {
                    None => self.field_fought.1.push((e, hp, now)),
                    Some(&(_, first, since)) if now > since + super::shrine::HOPELESS && hp >= first => {
                        self.field_hopeless.push(e)
                    }
                    Some(_) => {}
                }
            }
        }
        let live: Vec<usize> = live.into_iter().filter(|e| clear || !self.field_hopeless.contains(e)).collect();
        if live.is_empty() {
            return None;
        }
        // Up to a golden goblin that runs: within the command target's
        // reach (150 and both widths in a fight, `ccCheckTargetRange`).
        let close = |e: usize| if shakes_off_holds(c, e) { 150.0 } else { 300.0 };
        if live.iter().any(|&e| c.scene.chars[e].ty() & DATA_BUG != 0 || dist(e) < close(e)) {
            return None;
        }
        // Golden goblins (see [`shakes_off_holds`]): one casting its heal
        // first (see [`casting_gold`]), else the one run after while it
        // stands, else the nearest that stands (the weakest may stand far
        // off, and flee before Kite gets there). On the run one outpaces
        // Kite (see [`haste_for_gold`]); it stops once he is past
        // `atkRangeB`, and from a stand it gathers speed slowly
        // (`goldAccel` is `crisisRate` squared): rushed from there.
        let act = |e: usize| c.foes.get(e).and_then(Option::as_ref).map_or(-1, |f| f.act_num);
        let standing = |e: &usize| shakes_off_holds(c, *e) && !matches!(act(*e), enemy_act::CLOSE | enemy_act::DAMAGE);
        let weakest =
            |x: &usize, y: &usize| c.scene.chars[*x].hp.cmp(&c.scene.chars[*y].hp).then(dist(*x).total_cmp(&dist(*y)));
        let casting = live.iter().copied().filter(|&e| casting_gold(c, e)).min_by(|&x, &y| dist(x).total_cmp(&dist(y)));
        let foe = casting
            .or_else(|| self.quarry.filter(|q| live.contains(q) && standing(q)))
            .or_else(|| live.iter().copied().filter(standing).min_by(|&x, &y| dist(x).total_cmp(&dist(y))))
            .or_else(|| live.iter().copied().min_by(weakest))?;
        self.quarry = shakes_off_holds(c, foe).then_some(foe);
        if self.quarry.is_some() && !standing(&foe) {
            self.rush_mark = None;
            return Some(Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() });
        }
        if self.quarry.is_some() {
            // Straight at it; a rush that a wall stopped (under 60 in 60
            // frames) goes round it on [`Self::walk_after`]'s way a while.
            let stuck = match self.rush_mark {
                Some((at, m)) if f >= at + 60 => {
                    self.rush_mark = Some((f, [p[0], p[1]]));
                    (m[0] - p[0]).hypot(m[1] - p[1]) < 60.0
                }
                Some(_) => false,
                None => {
                    self.rush_mark = Some((f, [p[0], p[1]]));
                    false
                }
            };
            if stuck {
                self.detour_until = f + 180;
            }
            if f < self.detour_until {
                return self.walk_after(w, at(foe), close(foe), f, true);
            }
            let (q, cam_z) = (at(foe), f32::from_bits(w.camera().list.rot()[2]));
            return Some(run_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))));
        }
        self.walk_after(w, at(foe), close(foe), f, false)
    }

    /// Kite to the event position a wanted block waits for him near
    /// ([`Want::Marker`]), in this field or this room of the dungeon, while
    /// nothing holds him: straight at it across a room, the field's way
    /// round its walls as [`Self::walk_after`]'s.
    fn walk_to_marker(&mut self, a: &crate::mode::area::AreaMode, wants: &[Want], f: u64) -> Option<Raw> {
        let w = a.world();
        let sc = w.scene();
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        let banned = a.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
            "menu_ban true" => Some(true),
            "menu_ban false" => Some(false),
            _ => None,
        });
        if !playing || banned == Some(true) || a.ui().menu_type() != -1 {
            return None;
        }
        let vm = a.vm()?;
        let here = |p: &piney_event::vm::EvPos| {
            sc.area != kind::DUNGEON || (i32::from(p.floor), i32::from(p.block)) == (sc.floor, sc.block)
        };
        let q = wants
            .iter()
            .find_map(|x| match *x {
                Want::Marker(m) => vm.mng.position(i32::from(m)).filter(here),
                _ => None,
            })?
            .pos;
        if sc.area != kind::DUNGEON {
            return self.walk_after(w, q, 200.0, f, false);
        }
        let p = w.kite().pos().map(f32::from_bits);
        if (q[0] - p[0]).hypot(q[1] - p[1]) < 200.0 {
            return None;
        }
        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
        Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
    }

    /// Kite to `q` while farther than `close`: straight at it until a check
    /// finds him stopped, then [`path_to`] to within 300 of it on a grid
    /// round both; with `rush`, the stick at the rim ([`run_toward`]). None
    /// in a dungeon, or once close.
    fn walk_after(
        &mut self,
        w: &piney_world::world::World,
        q: [f32; 4],
        close: f32,
        f: u64,
        rush: bool,
    ) -> Option<Raw> {
        let hits = match w.area().kind() {
            MapKind::Field(fa) => &fa.core.hits,
            MapKind::Story(m) => m.hits(),
            MapKind::Dungeon(_) => return None,
        };
        let p = w.kite().pos().map(f32::from_bits);
        let far = (q[0] - p[0]).hypot(q[1] - p[1]);
        if far < close {
            self.chase.clear();
            return None;
        }
        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
        // Held where the hits show no wall (a member standing where he
        // spawned with him: Infection's field 17 held him at its entrance
        // 100,000 frames): sideways a while, the other way each time.
        if f < self.sidestep.0 {
            let h = (q[0] - p[0]).atan2(-(q[1] - p[1])) + self.sidestep.1 * std::f32::consts::FRAC_PI_2;
            return Some(stick_toward(cam_z, h));
        }
        if f.is_multiple_of(60) {
            let stopped = self.chase_mark.is_some_and(|m| (m[0] - p[0]).hypot(m[1] - p[1]) < 60.0);
            let lost = self.chase.last().is_some_and(|e| (e[0] - q[0]).hypot(e[1] - q[1]) > 600.0);
            if stopped && self.chase_held {
                let side = if self.sidestep.1 > 0.0 { -1.0 } else { 1.0 };
                self.sidestep = (f + 45, side);
            }
            self.chase_held = stopped;
            if stopped || lost {
                let mid = [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0];
                let step = (far * 2.2 / 81.0).max(100.0);
                let near = |x: [f32; 2], _| (x[0] - q[0]).hypot(x[1] - q[1]) < 300.0;
                self.chase = path_to(hits, [p[0], p[1], p[2]], mid, 81, step, near);
            }
            self.chase_mark = Some([p[0], p[1]]);
        }
        while self.chase.len() > 1 && (self.chase[0][0] - p[0]).hypot(self.chase[0][1] - p[1]) < 120.0 {
            self.chase.remove(0);
        }
        let to = self.chase.first().copied().unwrap_or([q[0], q[1]]);
        let h = (to[0] - p[0]).atan2(-(to[1] - p[1]));
        Some(if rush { run_toward(cam_z, h) } else { stick_toward(cam_z, h) })
    }

    /// A frame of the walk into the field's dungeon, while nothing holds
    /// Kite: straight at the entrance's middle while far, then along
    /// [`entrance_path`] (made again whenever a check finds him stopped).
    fn walk_into_dungeon(&mut self, a: &crate::mode::area::AreaMode, f: u64) -> Option<Raw> {
        let w = a.world();
        let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
        let banned = a.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
            "menu_ban true" => Some(true),
            "menu_ban false" => Some(false),
            _ => None,
        });
        if !playing || banned == Some(true) || a.ui().menu_type() != -1 {
            return None;
        }
        let MapKind::Field(fa) = w.area().kind() else { return None };
        let mid = fa.dungeon_pos()?.map(f32::from_bits);
        let p = w.kite().pos().map(f32::from_bits);
        let cam_z = f32::from_bits(w.camera().list.rot()[2]);
        let toward = |q: [f32; 2]| stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1])));
        let far = (mid[0] - p[0]).hypot(mid[1] - p[1]);
        // Pressed into a rock or tree with no way found round it (every
        // field object has its hit: worklog 366): sideways a while, the
        // other way each time.
        if f < self.sidestep.0 {
            let h = (mid[0] - p[0]).atan2(-(mid[1] - p[1])) + self.sidestep.1 * std::f32::consts::FRAC_PI_2;
            return Some(stick_toward(cam_z, h));
        }
        if far > 2500.0 && self.path.is_empty() && !f.is_multiple_of(60) {
            return Some(toward([mid[0], mid[1]]));
        }
        if f.is_multiple_of(60) {
            let stopped = self.mark.is_some_and(|m| (m[0] - p[0]).hypot(m[1] - p[1]) < 60.0);
            if far <= 2500.0 && (stopped || self.path.is_empty()) {
                self.path = entrance_path(&fa.core.hits, [p[0], p[1], p[2]], [mid[0], mid[1]]);
            } else if far > 2500.0 && stopped {
                // Far and held by a wall: the same search on a grid wide
                // enough to hold him (81 cells, the step the distance asks).
                let step = (far * 2.2 / 81.0).max(100.0);
                self.path = path_to(&fa.core.hits, [p[0], p[1], p[2]], [mid[0], mid[1]], 81, step, |_, door| door);
                if self.path.is_empty() {
                    let side = if self.sidestep.1 > 0.0 { -1.0 } else { 1.0 };
                    self.sidestep = (f + 90, side);
                }
            }
            self.mark = Some([p[0], p[1]]);
        }
        while self.path.len() > 1 && (self.path[0][0] - p[0]).hypot(self.path[0][1] - p[1]) < 120.0 {
            self.path.remove(0);
        }
        Some(toward(self.path.first().copied().unwrap_or([mid[0], mid[1]])))
    }
}

/// The way from `from` to the nearest door floor of the dungeon entrance
/// round `mid` (attribute bit 0x80000, where `ccPlayer::CollisionTest` calls
/// `WORLD_MAN::Enter`): [`path_to`] over a 100-unit grid 3000 either side.
/// Each cell holds every floor a line straight down meets (the entrance's
/// roof, ramp and doorway), or the height map's ground.
fn entrance_path(hits: &piney_world::hit::Hits, from: [f32; 3], mid: [f32; 2]) -> Vec<[f32; 2]> {
    path_to(hits, from, mid, 61, 100.0, |_, door| door)
}

/// A way for Kite at `from` over an `n` by `n` grid of `step` round `mid`
/// to the first floor `goal` takes (its place, whether it is a door):
/// breadth first, a step open where no wall crosses it at knee and waist
/// height [`WIDE`] either side and the floor moves less than 120. The turns
/// only, the end last; empty with no way.
pub(super) fn path_to(
    hits: &piney_world::hit::Hits,
    from: [f32; 3],
    mid: [f32; 2],
    n: i32,
    step: f32,
    goal: impl Fn([f32; 2], bool) -> bool,
) -> Vec<[f32; 2]> {
    path_wide(hits, from, mid, &Look { n, step, wide: WIDE, heights: &[30.0, 95.0], avoid: &[] }, goal)
}

/// Half Kite's width, and some.
const WIDE: f32 = 100.0;

/// How [`path_wide`] looks: an `n` by `n` grid of `step`, `wide` clear
/// either side, walls looked for at `heights`, and the places Kite found
/// he could not pass (`avoid`, closing the cells within two steps of each).
#[derive(Clone)]
pub(super) struct Look<'a> {
    pub n: i32,
    pub step: f32,
    pub wide: f32,
    pub heights: &'a [f32],
    pub avoid: &'a [[f32; 2]],
}

/// [`path_to`] as `look` has it: a town's lanes between hedges want less
/// width, and a kerb he stopped at a way round.
pub(super) fn path_wide(
    hits: &piney_world::hit::Hits,
    from: [f32; 3],
    mid: [f32; 2],
    look: &Look,
    goal: impl Fn([f32; 2], bool) -> bool,
) -> Vec<[f32; 2]> {
    let Look { n, step, wide, heights, avoid } = *look;
    let mut hits = hits.clone();
    let v = |x: f32, y: f32, z: f32| [x.to_bits(), y.to_bits(), z.to_bits(), 1f32.to_bits()];
    let at = |i: i32, j: i32| [mid[0] + (i - n / 2) as f32 * step, mid[1] + (j - n / 2) as f32 * step];
    let key = |(i, j): (i32, i32)| (j * n + i) as usize;
    let inside = |(i, j): (i32, i32)| (0..n).contains(&i) && (0..n).contains(&j);
    // Each cell's floors: (z, a door).
    let mut floors: Vec<Vec<(f32, bool)>> = vec![Vec::new(); (n * n) as usize];
    for j in 0..n {
        for i in 0..n {
            let [x, y] = at(i, j);
            hits.line(v(x, y, from[2] + 1500.0), v(x, y, from[2] - 1500.0), 0x2000_0001, 1);
            let mut fl: Vec<(f32, bool)> =
                hits.results.iter().map(|r| (f32::from_bits(r.cp[2]), r.att & 0x80000 != 0)).collect();
            if fl.is_empty() {
                fl.push((f32::from_bits(hits.ground_height(x.to_bits(), y.to_bits())), false));
            }
            fl.sort_by(|a, b| b.0.total_cmp(&a.0));
            fl.dedup_by(|a, b| (a.0 - b.0).abs() < 1.0);
            if avoid.iter().any(|q| (q[0] - x).hypot(q[1] - y) < 2.0 * step) {
                fl.clear();
            }
            floors[key((i, j))] = fl;
        }
    }
    let mut clear = |a: [f32; 3], b: [f32; 3]| {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let n = dx.hypot(dy).max(1.0);
        let (sx, sy) = (-dy / n * wide, dx / n * wide);
        (a[2] - b[2]).abs() < 120.0
            && heights.iter().all(|&h| {
                [-1.0f32, 0.0, 1.0].into_iter().all(|k| {
                    let (ox, oy) = (sx * k, sy * k);
                    // Both ways: a wall stops a line only from its front.
                    let (p, q) = (v(a[0] + ox, a[1] + oy, a[2] + h), v(b[0] + ox, b[1] + oy, b[2] + h));
                    hits.line(p, q, 0x4000_0001, 1).is_none() && hits.line(q, p, 0x4000_0001, 1).is_none()
                })
            })
    };
    // A node: a cell and one of its floors.
    type Node = ((i32, i32), usize);
    let point = |(c, l): Node| {
        let q = at(c.0, c.1);
        [q[0], q[1], floors[key(c)][l].0]
    };
    // The floor of cell `c` a step from height `z` reaches.
    let level = |c: (i32, i32), z: f32| floors[key(c)].iter().position(|f| (f.0 - z).abs() < 120.0);
    let i0 = ((from[0] - mid[0]) / step).round() as i32 + n / 2;
    let j0 = ((from[1] - mid[1]) / step).round() as i32 + n / 2;
    let mut prev: std::collections::HashMap<Node, Node> = std::collections::HashMap::new();
    let mut queue = std::collections::VecDeque::new();
    // The cells round him he can walk straight to, on his floor.
    for (di, dj) in (-2..=2).flat_map(|i| (-2..=2).map(move |j| (i, j))) {
        let c = (i0 + di, j0 + dj);
        if !inside(c) {
            continue;
        }
        if let Some(l) = level(c, from[2])
            && clear(from, point((c, l)))
        {
            prev.insert((c, l), (c, l));
            queue.push_back((c, l));
        }
    }
    let mut end = None;
    while let Some(n) = queue.pop_front() {
        if goal(at(n.0.0, n.0.1), floors[key(n.0)][n.1].1) {
            end = Some(n);
            break;
        }
        let z = point(n)[2];
        for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (1, -1), (-1, 1), (-1, -1)] {
            let c = (n.0.0 + di, n.0.1 + dj);
            if !inside(c) {
                continue;
            }
            let Some(l) = level(c, z) else { continue };
            if prev.contains_key(&(c, l)) {
                continue;
            }
            // A diagonal only where both sides are open too.
            if di != 0 && dj != 0 {
                let sides = [(n.0.0 + di, n.0.1), (n.0.0, n.0.1 + dj)];
                let open = sides.iter().all(|&s| level(s, z).is_some_and(|ls| clear(point(n), point((s, ls)))));
                if !open {
                    continue;
                }
            }
            if clear(point(n), point((c, l))) {
                prev.insert((c, l), n);
                queue.push_back((c, l));
            }
        }
    }
    let Some(end) = end else { return Vec::new() };
    let (mut n, mut cells) = (end, vec![end.0]);
    while let Some(&b) = prev.get(&n).filter(|&&b| b != n) {
        cells.push(b.0);
        n = b;
    }
    cells.reverse();
    // Only the turns.
    let mut out: Vec<[f32; 2]> = Vec::new();
    for w in cells.windows(3) {
        let (d0, d1) = ((w[1].0 - w[0].0, w[1].1 - w[0].1), (w[2].0 - w[1].0, w[2].1 - w[1].1));
        if d0 != d1 {
            out.push(at(w[1].0, w[1].1));
        }
    }
    out.push(at(end.0.0, end.0.1));
    out
}

/// Cross for circle and circle for cross.
fn ok_and_cancel_changed(b: Buttons) -> Buttons {
    let pair = Buttons::CROSS | Buttons::CIRCLE;
    if b.contains(pair) || !b.intersects(pair) { b } else { Buttons(b.bits() ^ pair.bits()) }
}

#[test]
#[ignore]
fn story_survey() {
    survey_events("infection", 1..=31);
}

/// The same on Japan's Vol. 1.
#[test]
#[ignore]
fn japans_vol_1_story_survey() {
    survey_events("infection-jp", 1..=31);
}

/// Japan's Vol. 2.
#[test]
#[ignore]
fn japans_vol_2_story_survey() {
    survey_events("mutation-jp", 101..=116);
}

/// Japan's Vol. 3.
#[test]
#[ignore]
fn japans_vol_3_story_survey() {
    survey_events("outbreak-jp", 201..=219);
}

/// Japan's Vol. 4.
#[test]
#[ignore]
fn japans_vol_4_story_survey() {
    survey_events("quarantine-jp", 301..=314);
}

/// Mutation's (M2, 101-116).
#[test]
#[ignore]
fn mutation_story_survey() {
    survey_events("mutation", 101..=116);
}

/// Outbreak's (M3, 201-219).
#[test]
#[ignore]
fn outbreak_story_survey() {
    survey_events("outbreak", 201..=219);
}

/// Quarantine's (M4, 301-314).
#[test]
#[ignore]
fn quarantine_story_survey() {
    survey_events("quarantine", 301..=314);
}

/// Kite's level in the save (0 off the field, town or desktop): the
/// members come and go.
fn party_levels(s: &Session) -> i32 {
    let state = match &s.stage {
        Stage::Area(a) if !a.in_town() => a.world().state(),
        Stage::Area(w) if w.in_town() => w.world().state(),
        _ => return 0,
    };
    i32::from(state.save.i16(piney_data::save::by_id::spc_param(0) + piney_data::save::offset::SPC_LEVEL))
}

/// Kite's gold, the party's levels and Kite's stock (revives, heals,
/// souls), for a whole run's lines.
fn purse(s: &Session) -> String {
    let (state, party) = match &s.stage {
        Stage::Area(a) if !a.in_town() => (a.world().state(), a.world().party()),
        Stage::Area(w) if w.in_town() => (w.world().state(), w.world().party()),
        _ => return String::new(),
    };
    let count = |(cat, id): (i8, i16)| -> i32 {
        (0..piney_fieldui::items::ITEMS)
            .map(|k| piney_fieldui::items::save_item(state, 0, k))
            .filter(|it| (it.cat, it.id) == (cat, id))
            .map(|it| i32::from(it.num))
            .sum()
    };
    let save = &state.save;
    let levels: Vec<i16> = party
        .iter()
        .filter(|&&id| id >= 0)
        .map(|&id| save.i16(piney_data::save::by_id::spc_param(id as usize) + piney_data::save::offset::SPC_LEVEL))
        .collect();
    let carried: Vec<(i8, i16, u8)> = (0..piney_fieldui::items::ITEMS)
        .map(|k| piney_fieldui::items::save_item(state, 0, k))
        .filter(|it| it.num > 0)
        .map(|it| (it.cat, it.id, it.num as u8))
        .collect();
    format!(
        "gold {} levels {levels:?} stock {:?} items {carried:?}",
        save.i32(piney_fieldui::menus::shop::GOLD),
        STOCK.map(|(it, _)| count(it))
    )
}

/// The party, the members' address and call bits and the story's wants,
/// for `mutation_whole_story`'s trace.
fn whole_state(s: &Session) -> String {
    let (party, vm, save) = match &s.stage {
        Stage::Area(a) if !a.in_town() => (a.world().party(), a.vm(), &a.world().state().save),
        Stage::Area(w) if w.in_town() => (w.world().party(), w.vm(), &w.world().state().save),
        _ => return String::new(),
    };
    let wants = vm.map(|vm| story_wants(vm, save));
    let o = piney_data::save::offset::PARTY_MEMBER_FLAG;
    let c = piney_data::save::offset::PARTY_MEMBER_CALL;
    let area = match &s.stage {
        Stage::Area(a) if !a.in_town() => {
            let w = a.world();
            let c = w.combat();
            let kite = w.kite().pos().map(f32::from_bits);
            let near = foes(c)
                .iter()
                .map(|&i| {
                    let ch = &c.scene.chars[i];
                    let p = ch.pos.map(f32::from_bits);
                    let o = c.foes.get(i).and_then(|e| e.as_ref()).map(|e| {
                        let bp = e.bpos.map(|v| f32::from_bits(v) as i32);
                        (e.act_num, e.target, e.freeze_flag, e.obj_flag, e.ent.ent_root, e.ent.ty, e.ene_id, bp)
                    });
                    (
                        (p[0] - kite[0]).hypot(p[1] - kite[1]) as i32,
                        ch.hp,
                        ch.id(),
                        p.map(|v| v as i32),
                        ch.spc_char.act_num,
                        ch.target_char,
                        o,
                    )
                })
                .min();
            format!(
                " targets {:?} foes {} nearest {near:?} battle {} menu {} phase {:?} playing {:?} fighters {}",
                w.event_targets(),
                foes(c).len(),
                c.battle.in_battle,
                a.ui().menu_type(),
                w.phase(),
                a.vm().and_then(|v| v.playing()),
                fighters(a)
            )
        }
        _ => String::new(),
    };
    format!("party {party:?} address {:x} call {:x} wants {wants:?}{area}", save.i32(o), save.i32(c))
}

/// With the gate hack (62) open, the Virus Cores its area asks for, given
/// through the console: the pilot drains no common foes to find them. A
/// harness aid, as god is.
pub(super) fn cores_for_hack(s: &mut Session) {
    let Stage::Area(w) = &s.stage else { return };
    if !w.in_town() {
        return;
    }
    let Some(h) = w.ui().ctrl.hack.as_deref() else { return };
    let save = &w.world().state().save;
    let short: Vec<(i32, i32)> = (0..4)
        .map(|k| (h.protect[2 * k], h.protect[2 * k + 1]))
        .filter(|&(_, need)| need > 0)
        .map(|(id, need)| (id, need - i32::from(save.u8(piney_data::save::offset::IMP_ITEM_LIST + id as usize) as i8)))
        .filter(|&(_, n)| n > 0)
        .collect();
    for (id, n) in short {
        s.console(&format!("core {} {n}", (b'A' + id as u8) as char));
    }
}

/// The level the party is held at while a boss's parts are up (Kyvia's).
const BOSS_PARTS_LEVEL: i16 = 60;
/// The level against Fidchell, whose gauge (a physical defence of 2000)
/// and self-healing Epitaph outlast the story's levels (50 or so).
const FIDCHELL_LEVEL: i16 = 75;
/// The level against Gorre: its two brothers share its protect gauge, so
/// neither goes down quickly at the story's levels either.
const GORRE_LEVEL: i16 = 75;
/// The level of a Kite the story sends into a dungeon alone (event 206):
/// at the new game's 50, its locked rooms of Napylons (healers) hold him
/// some 25,000 frames each, and in the goal room the Data Bug's drained
/// form (Comad Goo) fells his 963 HP in one blow, past god's heal.
pub(super) const LONE_LEVEL: i16 = 75;

/// With a boss's parts up, the party raised to [`BOSS_PARTS_LEVEL`]
/// (with Fidchell or Gorre up, [`FIDCHELL_LEVEL`]/[`GORRE_LEVEL`]; Kite
/// alone in a dungeon where the story wants him alone, [`LONE_LEVEL`])
/// through the console's `exp` (the game's own level-ups): the pilot does
/// not grind, and at the story's start levels (30 or so) the party cannot
/// outpace Kyvia's healing gomora. A harness aid, as god is.
pub(super) fn levels_for_boss(s: &mut Session) {
    let Stage::Area(a) = &s.stage else { return };
    if a.in_town() {
        return;
    }
    let w = a.world();
    let c = w.combat();
    let boss = c.boss.as_ref().filter(|r| !r.exit).map(|r| r.look.def);
    let alone = || {
        w.scene().area == kind::DUNGEON
            && c.members.len() == 1
            && a.vm().is_some_and(|vm| story_wants(vm, &w.state().save).contains(&Want::Alone))
    };
    let level = match boss {
        Some(d) if d == &defs::FIDCHELL => FIDCHELL_LEVEL,
        Some(d) if d == &defs::GORRE => GORRE_LEVEL,
        _ if focus(c).is_some() => BOSS_PARTS_LEVEL,
        _ if alone() => LONE_LEVEL,
        _ => return,
    };
    let low = c.members.iter().filter_map(|&(_, k)| c.scene.chars[k].spc()).map(|p| p.base.level).min();
    if let Some(lv) = low.filter(|&lv| lv < level) {
        let n = (i32::from(level - lv) * 1000).min(30000);
        s.console(&format!("exp {n}"));
    }
}

/// Event `n`'s flag, from the save of whatever stage the session is on.
pub(super) fn event_flag(s: &mut Session, n: i32) -> Option<u64> {
    let save = match &mut s.stage {
        Stage::Area(w) if w.in_town() => Some(&w.world().state().save),
        Stage::Area(a) if !a.in_town() => Some(&*a.save_mut()),
        Stage::Desktop(d) => d.save_mut().map(|s| &*s),
        Stage::TopPage(t) => t.save_mut().map(|s| &*s),
        _ => None,
    };
    save.map(|s| s.event_flag(n as usize))
}

/// Infection from its first story start (event 3) to its last event's end
/// under the autopilot, as [`mutation_whole_story`].
#[test]
#[ignore]
fn infection_whole_story() {
    whole_story("infection");
}

/// Japan's Vol. 1, as [`infection_whole_story`].
#[test]
#[ignore]
fn japans_vol_1_whole_story() {
    whole_story("infection-jp");
}

/// Japan's Vol. 2, as [`infection_whole_story`]: 101 to 116.
#[test]
#[ignore]
fn japans_vol_2_whole_story() {
    whole_story("mutation-jp");
}

/// Japan's Vol. 3, as [`infection_whole_story`]: 201 to 219.
#[test]
#[ignore]
fn japans_vol_3_whole_story() {
    whole_story("outbreak-jp");
}

/// Japan's Vol. 4, as [`infection_whole_story`]: 301 to 314.
#[test]
#[ignore]
fn japans_vol_4_whole_story() {
    whole_story("quarantine-jp");
}

/// Mutation from a new game to its ending under the autopilot, the party
/// kept up: each story event's end as it comes, until event 116's. A
/// diagnostic (`--ignored --nocapture`; `PINEY_SURVEY_FRAMES`, 2,000,000).
#[test]
#[ignore]
fn mutation_whole_story() {
    whole_story("mutation");
}

/// Outbreak's, as [`mutation_whole_story`]: 201 to 219.
#[test]
#[ignore]
fn outbreak_whole_story() {
    whole_story("outbreak");
}

/// Quarantine's, as [`mutation_whole_story`]: 301 to 314.
#[test]
#[ignore]
fn quarantine_whole_story() {
    whole_story("quarantine");
}

/// The survey's aids in a whole story (`PINEY_SURVEY_AIDS`). A run without
/// god stops at the first game over, which takes the game to the title.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Aids {
    /// God, the infection held at 0, the hacks' cores, the levels for the
    /// bosses (unset).
    All,
    /// No god: the party levelled to the foes it meets and Kite's potions
    /// and souls topped up in town instead, as a player grinds and shops
    /// (`levels`).
    Levels,
    /// None (`0`).
    None,
}

impl Aids {
    fn from_env() -> Aids {
        match std::env::var("PINEY_SURVEY_AIDS").as_deref() {
            Ok("0") => Aids::None,
            Ok("levels") => Aids::Levels,
            _ => Aids::All,
        }
    }
}

/// The levels a player keeps over the foes he meets ([`levels_for_foes`]).
const OVER_FOES: i16 = 3;

/// Without god: each member below the strongest foe (not a boss) standing
/// here and [`OVER_FOES`] gets the experience to that level (the game's own
/// level-ups on his next frame, as the console's `exp` gives them), as a
/// player who fights his way up would have. A harness aid.
fn levels_for_foes(s: &mut Session) {
    use piney_battle::chara::Body;
    let Stage::Area(a) = &mut s.stage else { return };
    if a.in_town() {
        return;
    }
    let c = a.world_mut().combat_mut();
    // A boss's row level (Skeith's 99) is nominal: [`levels_for_boss`]'s.
    let top = foes(c)
        .into_iter()
        .filter_map(|k| match &c.scene.chars[k].body {
            Body::Foe(f) if f.boss.is_none() => Some(f.row.base.level),
            _ => None,
        })
        .max();
    let Some(top) = top.map(|lv| lv + OVER_FOES) else { return };
    let members: Vec<usize> = c.members.iter().map(|&(_, k)| k).collect();
    for k in members {
        if let Some(p) = c.scene.chars[k].spc_mut()
            && p.base.level < top
        {
            let n = (i32::from(top - p.base.level) * 1000).min(30000) as i16;
            p.base.exp = p.base.exp.saturating_add(n);
        }
    }
}

/// In a town, Kite's Healing Potions and Mage's Souls topped up to five
/// each, as a player buys them (the pilot does not shop). A harness aid.
fn supplies(s: &mut Session) {
    let Stage::Area(w) = &s.stage else { return };
    if !w.in_town() {
        return;
    }
    let state = w.world().state();
    let count = |(cat, id): (i8, i16)| -> i32 {
        (0..piney_fieldui::items::ITEMS)
            .map(|k| piney_fieldui::items::save_item(state, 0, k))
            .filter(|it| (it.cat, it.id) == (cat, id))
            .map(|it| i32::from(it.num))
            .sum()
    };
    let short: Vec<((i8, i16), i32)> =
        [POTION, MAGES_SOUL].into_iter().map(|it| (it, 5 - count(it))).filter(|&(_, n)| n > 0).collect();
    for ((cat, id), n) in short {
        s.console(&format!("item {cat} {id} {n}"));
    }
}

/// The disc's story from its new game to its last event's end under the
/// autopilot, the survey's aids on. `PINEY_SURVEY_BUILD=DIR` takes the
/// tables from that build's discs alone, as a player's game has them.
fn whole_story(disc: &str) {
    if let Ok(dir) = std::env::var("PINEY_SURVEY_BUILD") {
        let discs = piney_data::pack::volumes_in(std::path::Path::new(&dir));
        assert!(!discs.is_empty(), "no build in {dir}");
        for (v, disc) in discs {
            piney_data::store::use_disc(v, disc).unwrap();
        }
    }
    let frames: u64 = std::env::var("PINEY_SURVEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(2_000_000);
    let iso = crate::check_image(disc);
    let Some(volume) = Iso::open(&iso).ok().and_then(|mut d| d.volume().ok()) else { return };
    let story = crate::mode::start::story(volume);
    // The first event a story start can be made at (Infection's 1 and 2 are
    // the desktop's).
    let first = story.iter().copied().find(|n| crate::mode::start::POINTS.contains(n));
    let (Some(first), Some(&last)) = (first, story.last()) else { return };
    let Some(mut s) = story_session_on(disc, first, |_| {}) else { return };
    let aids = Aids::from_env();
    if aids == Aids::All {
        s.console("god");
    }
    let mut pad = Pad::default();
    let mut pilot = StoryPilot { unaided: aids == Aids::None, ..StoryPilot::default() };
    let mut ended: Vec<i32> = Vec::new();
    // The last place in The World and its state, for a game over's report.
    let mut last_place = String::new();
    // The fight's last 20 seconds (a line each half second), for the same.
    let mut fight: std::collections::VecDeque<String> = std::collections::VecDeque::new();
    // `PINEY_SURVEY_STALL`: frames with no event ended before the run is
    // given up (200,000).
    let stall: u64 = std::env::var("PINEY_SURVEY_STALL").ok().and_then(|v| v.parse().ok()).unwrap_or(200_000);
    let mut last_end = 0u64;
    let mut best_levels = 0i32;
    // `PINEY_SURVEY_SAVE=FRAME:FILE` writes the game as it stands at that
    // frame, and `PINEY_SURVEY_LOAD=FILE` goes on from there with a new
    // pilot: a fight far into the story looked at again in seconds.
    let keep = std::env::var("PINEY_SURVEY_SAVE").ok();
    let keep = keep.as_deref().and_then(|v| v.split_once(':')).map(|(at, file)| (at.parse::<u64>().unwrap(), file));
    if let Ok(file) = std::env::var("PINEY_SURVEY_LOAD") {
        let (archive, disc, card) = (s.env.archive.clone(), s.env.iso.clone(), s.env.card.clone());
        let against = piney_data::keyed::Against { archive, volume, disc: Some(disc), card };
        s.restore(piney_data::keyed::read(&std::fs::read(file).unwrap(), against).unwrap()).unwrap();
    }
    for f in 0..frames {
        if let Some((at, file)) = keep
            && f == at
        {
            std::fs::write(file, piney_data::keyed::write(&s.view(), volume).unwrap()).unwrap();
        }
        // As the survey's god: the infection held at 0, the hack's cores.
        if aids != Aids::None && f.is_multiple_of(30) {
            s.console("infection 0");
            cores_for_hack(&mut s);
            levels_for_boss(&mut s);
            if aids == Aids::Levels {
                levels_for_foes(&mut s);
                supplies(&mut s);
            }
        }
        let raw = pilot.next(&s, f);
        // `PINEY_DEBUG_FROM`: from this frame on, every 25 frames the place,
        // the pad and the pilot's grinding state.
        if std::env::var("PINEY_DEBUG_FROM").ok().and_then(|v| v.parse::<u64>().ok()).is_some_and(|from| f >= from)
            && f.is_multiple_of(25)
        {
            eprintln!(
                "STEP {f} {} {:?} stick {} {} leaving {} detour {:?} exit {:?} no {:?} had {:?} barren {:?} doing {}",
                Mode::title(&s),
                raw.buttons,
                raw.lx,
                raw.ly,
                pilot.leaving,
                pilot.detour,
                pilot.grind_exit,
                pilot.no_grind,
                pilot.had_portals,
                pilot.barren,
                pilot.doing(),
            );
            if let Stage::Area(a) = &s.stage
                && !a.in_town()
            {
                eprintln!("STEPF {f} {}", fighters(a));
            }
            if let Stage::Area(w) = &s.stage
                && w.in_town()
            {
                let calls: Vec<&String> = w.calls().iter().rev().take(4).map(|(_, c)| c).collect();
                let gate = w.world().char_place(CharId::Object(16)).map(|g| g.0.map(f32::from_bits));
                eprintln!(
                    "STEPG {f} {:?} calls {calls:?} gate {gate:?} target {:?} raw {raw:?}",
                    gate_goal(w, &pilot.town_talked, &pilot.errands()),
                    w.world().command_target()
                );
            }
        }
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        if matches!(s.stage, Stage::Area(ref t) if !t.in_town()) && f.is_multiple_of(30) {
            last_place = format!("{} {} {}", Mode::title(&s), purse(&s), whole_state(&s));
        }
        // `PINEY_TRACE_BOSS`: a boss fight a line a second: the party, the
        // boss's act, HP and protect.
        if std::env::var_os("PINEY_TRACE_BOSS").is_some()
            && f.is_multiple_of(60)
            && let Stage::Area(a) = &s.stage
            && !a.in_town()
            && let Some(me) = a.world().combat().boss_char()
        {
            let c = a.world().combat();
            let ch = &c.scene.chars[me];
            let pp = c.scene.param(me).map_or(0, |p| p.pp);
            let b = ch.foe_state().and_then(|fo| fo.boss.as_ref().map(|b| (b.base.act_num, pp)));
            println!("BOSS {f} {b:?} hp {}/{} {}", ch.hp, ch.max_hp, fighters(a));
        }
        if f.is_multiple_of(30)
            && let Stage::Area(a) = &s.stage
            && !a.in_town()
            && a.world().combat().battle.in_battle != 0
        {
            fight.push_back(format!("{f} {}", fighters(a)));
            if fight.len() > 400 {
                fight.pop_front();
            }
        }
        if matches!(s.stage, Stage::Title(_)) && !last_place.is_empty() {
            for l in &fight {
                println!("FIGHT {l}");
            }
            panic!("a game over after {ended:?} at frame {f}; last in The World: {last_place}");
        }
        if !f.is_multiple_of(300) {
            continue;
        }
        if std::env::var_os("PINEY_DEBUG_PILOT").is_some() && f.is_multiple_of(3000) {
            eprintln!("WHOLE {f} {} {} {}", Mode::title(&s), purse(&s), whole_state(&s));
        }
        for &n in story {
            if !ended.contains(&n) && event_flag(&mut s, n).is_some_and(|x| x & 3 << 62 != 0) {
                ended.push(n);
                last_end = f;
                println!("{f}: event {n} ended - {} - {}", Mode::title(&s), purse(&s));
            }
        }
        if ended.contains(&last) {
            return;
        }
        // A level gained is progress too (the grinding between events).
        let lv = party_levels(&s);
        if lv > best_levels {
            best_levels = lv;
            last_end = f;
            println!("{f}: Kite at level {lv} - {}", purse(&s));
        }
        if f - last_end > stall {
            let menu = match &s.stage {
                Stage::Area(a) if !a.in_town() => {
                    let m = &a.ui().ctrl;
                    format!(
                        "menu {} proccess {} status {} wait {} list {:?}",
                        a.ui().menu_type(),
                        m.proccess,
                        m.menu_status,
                        m.wait_count,
                        m.list()
                    )
                }
                _ => String::new(),
            };
            panic!(
                "the story stalled after {ended:?} at frame {f}: {} {} | {menu} | pilot {:?} opened {} began {}",
                Mode::title(&s),
                whole_state(&s),
                pilot.action,
                pilot.opened,
                pilot.began
            );
        }
    }
    panic!("the story stopped after {ended:?} at {frames} frames: {}", Mode::title(&s));
}

/// The disc's `events`, or the one `PINEY_SURVEY_ONLY` names.
fn survey_events(disc: &str, events: std::ops::RangeInclusive<i32>) {
    let only: Option<i32> = std::env::var("PINEY_SURVEY_ONLY").ok().and_then(|v| v.parse().ok());
    survey(disc, only.map_or(events, |n| n..=n));
}

/// Each start among `events` on the disc `disc`, driven for
/// `PINEY_SURVEY_FRAMES` frames (4000).
fn survey(disc: &str, events: std::ops::RangeInclusive<i32>) {
    let frames: u64 = std::env::var("PINEY_SURVEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(4000);
    for n in events {
        let iso = crate::check_image(disc);
        if !iso.exists() {
            return;
        }
        if crate::mode::start::build(&iso, n).is_err() {
            println!("story {n:2}: no start");
            continue;
        }
        piney_event::host::take_unported();
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut s = story_session_on(disc, n, |_| {})?;
            // `PINEY_SURVEY_GOD`: the console's god (the party at full HP
            // and SP in the fields and dungeons), to follow the story past
            // fights the pilot would lose; Kite's infection held at 0, so a
            // boss's Data Drain cannot roll its game over (effect 30); the
            // gate hack's Virus Cores given; the party's levels for Kyvia.
            let god = std::env::var_os("PINEY_SURVEY_GOD").is_some();
            if god {
                s.console("god");
            }
            // `PINEY_SURVEY_EXP`: a diagnostic, the experience the party is
            // short of a fight by (the console's `exp`, once, in the field).
            let mut exp: Option<i32> = std::env::var("PINEY_SURVEY_EXP").ok().and_then(|v| v.parse().ok());
            let mut pad = Pad::default();
            let mut titles: Vec<String> = Vec::new();
            let mut flag = 0u64;
            let mut pilot = StoryPilot { unaided: !god, ..StoryPilot::default() };
            for f in 0..frames {
                if god && f.is_multiple_of(30) {
                    s.console("infection 0");
                    cores_for_hack(&mut s);
                    levels_for_boss(&mut s);
                }
                if let Some(n) = exp
                    && let Stage::Area(a) = &s.stage
                    && !a.in_town()
                    && matches!(a.world().phase(), piney_world::Phase::Play(p) if p > 30)
                    && !a.world().combat().members.is_empty()
                {
                    s.console(&format!("exp {n}"));
                    exp = None;
                }
                let raw = pilot.next(&s, f);
                // `PINEY_DEBUG_PILOT`: the pilot's actions and goals, and
                // every 50 frames in a field or dungeon the place, the
                // pad, the party and the foes.
                if std::env::var_os("PINEY_DEBUG_PILOT").is_some()
                    && f.is_multiple_of(50)
                    && let Stage::Area(a) = &s.stage
                    && !a.in_town()
                {
                    let m = &a.ui().ctrl;
                    eprintln!(
                        "PILOT {f} {} {:?} proccess {} status {} {} walk at {:?} hopeless {:?} doing {}",
                        Mode::title(&s),
                        raw.buttons,
                        m.proccess,
                        m.menu_status,
                        fighters(a),
                        pilot.walker.foe,
                        pilot.walker.hopeless,
                        pilot.doing()
                    );
                }
                if std::env::var_os("PINEY_DEBUG_PILOT").is_some()
                    && f.is_multiple_of(50)
                    && let Stage::Area(w) = &s.stage
                    && w.in_town()
                {
                    let world = w.world();
                    let at = |p: [u32; 4]| p.map(|v| f32::from_bits(v) as i32);
                    let targets: Vec<_> = world
                        .event_targets()
                        .iter()
                        .map(|&(t, c)| (t, c, world.char_place(CharId::Npc(i32::from(c))).map(|p| at(p.0))))
                        .collect();
                    eprintln!(
                        "TOWN {f} {} {:?} proccess {} page {} select {} wait {} {} kite {:?} targets {targets:?} command {:?} {}",
                        Mode::title(&s),
                        raw.buttons,
                        w.ui().ctrl.proccess,
                        w.ui().ctrl.list().page,
                        w.ui().ctrl.list().select,
                        w.ui().ctrl.wait_count,
                        purse(&s),
                        at(world.kite().pos()),
                        world.command_target(),
                        whole_state(&s)
                    );
                }
                pad.read(&raw);
                s.step(&pad);
                s.take_events();
                let t = Mode::title(&s);
                let key: String = t
                    .split(" - ")
                    .filter(|p| !p.starts_with("frame") && !p.starts_with("play") && !p.starts_with("Kite at"))
                    .collect::<Vec<_>>()
                    .join(" - ");
                if titles.last() != Some(&key) {
                    titles.push(key);
                }
                if let Some(x) = event_flag(&mut s, n) {
                    flag = x;
                }
            }
            if std::env::var("PINEY_SURVEY_CALLS").is_ok() {
                let calls = match &s.stage {
                    Stage::Area(w) if w.in_town() => w.calls().iter().rev().take(40).cloned().collect::<Vec<_>>(),
                    Stage::Area(a) if !a.in_town() => a.calls().iter().rev().take(40).cloned().collect::<Vec<_>>(),
                    _ => Vec::new(),
                };
                for c in calls.iter().rev() {
                    eprintln!("CALL {c:?}");
                }
            }
            Some((titles, flag))
        }));
        let unported = piney_event::host::take_unported();
        match r {
            Ok(Some((t, flag))) => {
                // Closed (bit 63, its `end_event` played) turns done (62) at
                // the next mode's `ccStartThEvent`: both are the end.
                let state = if flag & 3 << 62 != 0 { "done".to_string() } else { format!("blocks {:#x}", flag) };
                println!("story {n:2}: {state}; {} places; last: {}", t.len(), t.last().cloned().unwrap_or_default());
                if t.len() > 1 {
                    // `PINEY_SURVEY_PATH` prints every place, one a line.
                    if std::env::var("PINEY_SURVEY_PATH").is_ok() {
                        for p in &t {
                            println!("          {p}");
                        }
                    } else {
                        println!(
                            "          path: {}",
                            t.iter().rev().take(6).rev().cloned().collect::<Vec<_>>().join(" | ")
                        );
                    }
                }
            }
            Ok(None) => println!("story {n:2}: no session"),
            Err(e) => {
                let msg =
                    e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()));
                println!("story {n:2}: PANIC {}", msg.unwrap_or_default());
            }
        }
        if !unported.is_empty() {
            println!("          unported: {unported:?}");
        }
    }
}

/// A lake's dungeon 1 wanted from its dungeon 0: a goal one floor past the
/// lake's last, which takes that floor's stairs down (`Enter`'s -1 on field
/// type 4: `ChangeScene(2, -2, -2, 1, 0, 0)`).
fn lake_below(w: &piney_world::world::World, wants: &[Want]) -> Option<piney_event::vm::EvPoint> {
    let sc = w.scene();
    let MapKind::Dungeon(d) = w.area().kind() else { return None };
    let below =
        wants.iter().any(|x| matches!(*x, Want::Dungeon(f, n) if f == sc.field as i16 && i32::from(n) > sc.dungeon));
    below.then_some(piney_event::vm::EvPoint { floor: d.floors.len() as i16, block: 0, num: -1 })
}

/// A Data Bug: `type` 0x40 (the common foes are 0x20), a foe of some
/// 20,000 HP that the story drains (Infection's rows 115, 201, 224, 235;
/// Outbreak's event 203 row 164).
const DATA_BUG: i32 = 0x40;

/// A boss or a Data Bug alive with its protect broken (`pp_count` frames
/// left), or with `any` any foe (a fight that holds the walk: event 206's
/// Napylons, who heal each other faster than a lone Kite hurts them):
/// Data Drain's to take.
fn drainable(scene: &piney_battle::scene::Scene, e: usize, any: bool) -> bool {
    let ch = &scene.chars[e];
    let count = scene.param(e).map_or(0, |p| p.pp_count);
    ch.hp > 0
        && matches!(&ch.body, piney_battle::chara::Body::Foe(f)
            if (any || f.boss.is_some() || ch.ty() & DATA_BUG != 0) && count > 0)
}

/// Data Drain's reach (2000 plus the boss's width).
const DRAIN_NEAR: f32 = 1200.0;

/// In a fight, a boss with its protect broken farther than [`DRAIN_NEAR`]
/// from Kite, who knows Data Drain: the stick toward it (the target menu
/// finds no one out of reach, and Innis roams where Skeith came to him).
fn approach_boss(a: &crate::mode::area::AreaMode) -> Option<Raw> {
    let w = a.world();
    let c = w.combat();
    if c.battle.in_battle == 0
        || piney_fieldui::items::skill_list(&a.ui().texts().items, w.state(), 0, 5)[0] != DATA_DRAIN
    {
        return None;
    }
    let boss = drain_candidates(c).into_iter().find(|&e| drainable(&c.scene, e, false))?;
    let p = w.kite().pos().map(f32::from_bits);
    let q = c.scene.chars[boss].pos.map(f32::from_bits);
    if (q[0] - p[0]).hypot(q[1] - p[1]) < DRAIN_NEAR {
        return None;
    }
    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
    Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
}

/// What Data Drain may take: the foes on the lists, and Gorre's brothers
/// (Gorre itself is never listed; its brothers carry the protect gauge).
fn drain_candidates(c: &piney_world::combat::Combat) -> Vec<usize> {
    let mut v = c.enemies();
    if let Some(r) = c.boss.as_ref().filter(|r| !r.exit && r.look.def == &defs::GORRE) {
        v.extend(r.parts.iter().copied().filter(|&p| c.scene.listed(p)));
    }
    v
}

/// [`stick_toward`] with the stick pushed to the square's rim: a lean
/// that the per-axis dead zone leaves under 231 walks (`ControlMove`'s
/// 230), and Kite walking cannot close on a goblin.
pub(super) fn run_toward(cam_z: f32, h: f32) -> Raw {
    use std::f32::consts::PI;
    let want = (cam_z - PI - h).rem_euclid(2.0 * PI);
    (0..128)
        .map(|k| {
            let a = k as f32 * PI / 64.0;
            let r = 127.0 / a.cos().abs().max(a.sin().abs());
            let (lx, ly) =
                ((128.0 + r * a.cos()).clamp(0.0, 255.0) as u8, (128.0 + r * a.sin()).clamp(0.0, 255.0) as u8);
            Raw { analog: true, lx, ly, rx: 128, ry: 128, ..Raw::default() }
        })
        .filter_map(|raw| {
            let mut p = Pad::default();
            p.read(&raw);
            let d = (p.dirc_l.rem_euclid(2.0 * PI) - want).abs();
            (p.pow_l > 230).then_some((d.min(2.0 * PI - d), raw))
        })
        .min_by(|x, y| x.0.total_cmp(&y.0))
        .map_or_else(|| stick_toward(cam_z, h), |(_, raw)| raw)
}

/// A Speed Charm on Kite while a golden goblin that runs (see
/// [`shakes_off_holds`]) is on the field and he is not hasted. One runs at
/// `maxSpd` (22) times 1 + 1.6 `crisisRate` squared (`moveGold` act 1,
/// `crisisRate` 1 - distance / 1300): 40 within 400. Kite runs about 26 a
/// frame, 46 hasted (x1.75).
fn haste_for_gold(a: &crate::mode::area::AreaMode) -> Option<Action> {
    let w = a.world();
    let c = w.combat();
    let &(_, k) = c.members.first()?;
    let state = w.state();
    let carried = (0..piney_fieldui::items::ITEMS)
        .map(|n| piney_fieldui::items::save_item(state, 0, n))
        .any(|it| (it.cat, it.id) == SPEED_CHARM && it.num > 0);
    let gold = c.enemies().into_iter().any(|e| c.scene.chars[e].hp > 0 && shakes_off_holds(c, e) && blows_land(c, e));
    (gold && carried && c.scene.chars[k].hp > 0 && c.scene.chars[k].cond[piney_battle::param::cond::SPEED] == 0)
        .then_some(Action::Item { cat: SPEED_CHARM.0, id: SPEED_CHARM.1, target: 0 })
}

/// Whether foe `e` is a golden goblin that a blow frees from a hold
/// (`goldFlag`, `goldVolume` 2 up: `thinkGold`'s `goldDisHold`): an art
/// lands one hit of its combo, the normal attack (which holds nothing)
/// one blow before the goblin flinches and runs (`moveGold` act 7).
fn shakes_off_holds(c: &piney_world::combat::Combat, e: usize) -> bool {
    c.foes.get(e).and_then(Option::as_ref).is_some_and(|f| f.gold.flag && f.gold.volume >= 2)
}

/// Whether foe `e` is a golden goblin that shakes off holds in its attack
/// act: GOB3-1's cast La Repth (`mag0` 153) there, backing off at no more
/// than `maxSpd`. `interruptThink` makes no foe in its attack act flinch,
/// so both swings of the normal attack land.
fn casting_gold(c: &piney_world::combat::Combat, e: usize) -> bool {
    shakes_off_holds(c, e) && c.foes.get(e).and_then(Option::as_ref).is_some_and(|f| f.act_num == enemy_act::ATTACK)
}

/// What Kite's skill `sid` does to foe `e` at the roll `roll`
/// (`CalcBattleDamage` on a copy of the foe, no side effects): -1 a miss,
/// 0 a hit its Exdefense bars.
fn kite_hit(c: &piney_world::combat::Combat, e: usize, sid: i32, roll: i32) -> i32 {
    let (Some(&(_, k)), Some(sk)) = (c.members.first(), c.data.t.skill(sid)) else { return -1 };
    let mut tgt = c.scene.view(e).into_owned();
    let (mut none, env) = (|| 0, piney_battle::chara::Env::default());
    let roll = piney_battle::rules::damage::Roll::Quiet(roll);
    let (t, one) = (&c.data.t, piney_data::vu0::ONE);
    let sw = piney_battle::rules::damage::Swing::new(sk, one, roll, true);
    piney_battle::rules::damage::calc_battle_damage(
        t,
        &c.scene.chars[k],
        &mut tgt,
        sw,
        &mut none,
        &env,
        &mut Vec::new(),
    )
    .dmg
}

/// Whether Kite's plain blow can hurt foe `e`: at the best roll short of
/// a sure hit (94) it lands and does damage. GOB3-5's golden goblins
/// (row 156, pEva 9990) evade all but the sure hits, at pDef 9990.
fn blows_land(c: &piney_world::combat::Combat, e: usize) -> bool {
    kite_hit(c, e, 1, 94) > 0
}

/// In a fight with nothing holding Kite: away from the nearest foe until
/// the fight is over (Gate Out refuses in one: `GateoutMenu`).
fn out_of_battle(a: &crate::mode::area::AreaMode) -> Option<Raw> {
    let w = a.world();
    let c = w.combat();
    let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
    if c.battle.in_battle == 0 || !playing || a.ui().menu_type() != -1 {
        return None;
    }
    let p = w.kite().pos().map(f32::from_bits);
    let d = |e: usize| {
        let q = c.scene.chars[e].pos.map(f32::from_bits);
        (q[0] - p[0]).hypot(q[1] - p[1])
    };
    let e = c.enemies().into_iter().filter(|&e| c.scene.chars[e].hp > 0).min_by(|&x, &y| d(x).total_cmp(&d(y)))?;
    let q = c.scene.chars[e].pos.map(f32::from_bits);
    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
    Some(run_toward(cam_z, (p[0] - q[0]).atan2(-(p[1] - q[1]))))
}

/// The foes the pilot fights: the field's, and a boss's parts while its
/// lists hold them (Kyvia's core and gomoras; the body is not a target).
fn foes(c: &piney_world::combat::Combat) -> Vec<usize> {
    let mut v = c.enemies();
    if let Some(r) = c.boss.as_ref().filter(|r| !r.exit) {
        v.extend(r.parts.iter().copied().filter(|&p| c.scene.listed(p) && c.scene.chars[p].hp > 0));
    }
    v
}

/// The boss part to fight first while the lists hold it: a gomora of
/// attribute 0 (its attack heals Kyvia's core 200), Gorre's brother of the
/// lower physical PP defence, else the core (the first part).
fn focus(c: &piney_world::combat::Combat) -> Option<usize> {
    use piney_battle::boss::kyvia::gomora::Gomora;
    let r = c.boss.as_ref().filter(|r| !r.exit)?;
    let up = |p: usize| c.scene.listed(p) && c.scene.chars[p].hp > 0;
    let healer = r.parts.iter().skip(1).copied().filter(|&p| up(p)).find(|&p| {
        let b = c.scene.chars[p].foe_state().and_then(|f| f.boss.as_ref());
        b.and_then(|b| b.systems.get::<Gomora>()).is_some_and(|g| g.my_attribute == 0)
    });
    // Gorre's brothers share one protect gauge: the one a physical hit
    // fills (row 41's physical PP defence is 2000, row 40's 9990).
    let brother = r
        .parts
        .iter()
        .copied()
        .filter(|&p| up(p))
        .filter_map(|p| {
            let f = c.scene.chars[p].foe_state()?;
            f.boss.as_ref().is_some_and(|b| b.def == &piney_battle::boss::defs::BROTHER).then_some((p, f.row.p_def_pp))
        })
        .min_by_key(|&(_, d)| d)
        .map(|(p, _)| p);
    healer.or(brother).or_else(|| nearest_seed(c)).or_else(|| r.parts.first().copied().filter(|&p| up(p)))
}

/// The Virus Cores the next area the story wants asks more of than Kite
/// holds (`impItemList`, the cores at category 15), when the gate will
/// ask its hack: its words' protect (`EVENTAREA_INFO.protect`, four
/// (core, count) pairs), and the whole ask.
fn cores_short(w: &crate::mode::area::AreaMode) -> (Cores, Cores) {
    let Some(vm) = w.vm() else { return (Vec::new(), Vec::new()) };
    let save = &w.world().state().save;
    let words = &w.ui().texts().words;
    let held = |id: i32| i32::from(save.u8(piney_data::save::offset::IMP_ITEM_LIST + id as usize) as i8);
    // The gate opens the hack (`GateMenu`) for an area of this server not
    // yet in `protectArea` whose protect asks any core.
    use piney_fieldui::menus::gate::PROTECT_AREA;
    let hacked =
        |code: i32| code >= 0 && save.i32(PROTECT_AREA + 4 * (code as usize >> 5)) as u32 & (1 << (code & 31)) != 0;
    let server = w.server();
    let next = story_wants(vm, save).iter().find_map(|&x| match x {
        Want::Area(a) => Some(a),
        _ => None,
    });
    let need = next
        .and_then(|a| words.event(i32::from(a)))
        .filter(|e| !hacked(e.code) && e.server == server)
        .map(|e| (0..4).map(|k| (e.protect[2 * k], e.protect[2 * k + 1])).collect::<Vec<_>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|&(_, need)| need > 0)
        .map(|(id, need)| (id as i16, need))
        .collect::<Vec<_>>();
    let short = need.iter().map(|&(id, n)| (id, n - held(i32::from(id)))).filter(|&(_, n)| n > 0).collect();
    (short, need)
}

/// `ccRegisterDifficultyEnemy`'s list type and rank in story field `n`'s
/// field (`piney_battle::enemy::entry::difficulty`).
fn story_rank(wm: &piney_world::area::WorldMan, volume: piney_data::volume::Volume, server: i32, n: i32) -> (i32, i32) {
    let d = wm.difficulty_in(1, server, n, 0, 0);
    piney_battle::enemy::entry::difficulty(volume, &d).map_or((6, 0), |(_, k, r)| (k, r))
}

/// The Virus Cores (their ids, A-H as 0-7) the foes of story area `n`'s
/// field and dungeon may give to Data Drain: the rows `ccRegisterEnemyList`
/// registers from its rank ([`story_rank`], the next three, and each floor's
/// one on) and their `enemyTbl.item` codes of category 15.
fn area_cores(iso: &std::path::Path, volume: piney_data::volume::Volume, server: i32, n: i32) -> Vec<i32> {
    let Some(wm) = Iso::open(iso).ok().and_then(|mut d| crate::mode::area::story_world_man(&mut d, n, false).ok())
    else {
        return Vec::new();
    };
    let (k, r) = story_rank(&wm, volume, server, n);
    let t = piney_battle::Tables::of(volume);
    let lists = piney_data::tables::battle::of(volume).enemy_lists;
    let Some(list) =
        lists.get(server.clamp(0, 4) as usize).and_then(|l| l.get(k.clamp(0, 6) as usize)).and_then(|l| l.list)
    else {
        return Vec::new();
    };
    let mut out: Vec<i32> = Vec::new();
    for at in r.max(0)..r.max(0) + 6 {
        let Some(&row) = list.get(at as usize) else { continue };
        let Some(e) = usize::try_from(row).ok().and_then(|i| t.enemies.get(i)) else { continue };
        for &code in &e.param.item {
            if code >> 16 == 15 && !out.contains(&(code & 0xffff)) {
                out.push(code & 0xffff);
            }
        }
    }
    out
}

/// Kite's job's weapon category, the most a weapon's level may be for it
/// (`job_weapon`), and the weapon worn.
fn kite_weapon(state: &piney_desktop::save::SaveState) -> (i32, i16, i16) {
    let p = piney_battle::param::SpcParam::from_save(&state.save, 0);
    let (cat, max) = piney_fieldui::menus::equip::job_weapon(i32::from(p.job));
    (cat, max, p.equipment[4])
}

/// Of the weapons `ids` (Kite's job's category), the one a player would
/// wear over the one worn: of the most physical attack (Kite's arts and
/// blows go by it), more than the worn one's, of a level his job wears.
fn better_weapon(
    raw: &piney_fieldui::menus::equip::EquipRaw,
    state: &piney_desktop::save::SaveState,
    ids: impl Iterator<Item = i16>,
) -> Option<i16> {
    use piney_battle::param::elm;
    let (cat, max, worn) = kite_weapon(state);
    let atk = |id: i16| raw.elm(cat, i32::from(id))[elm::P_ATK];
    ids.filter(|&id| id != worn && raw.level(cat, i32::from(id)) <= max && atk(id) > atk(worn))
        .max_by_key(|&id| (atk(id), raw.elm(cat, i32::from(id))[elm::P_HIT]))
}

/// A weapon to buy first in this town (a player's first errand: Infection's
/// Kite starts with 1000 GP and a blade of 20 attack, Mac Anu's sells 40):
/// one over the one worn that the server's weapon shop sells and the gold
/// pays for, none while the bag holds one to put on.
fn shop_weapon(w: &crate::mode::area::AreaMode) -> Option<i16> {
    let world = w.world();
    let state = world.state();
    let raw = &w.ui().texts().pers.equip_raw;
    if bag_weapon(raw, state).is_some() {
        return None;
    }
    let (cat, ..) = kite_weapon(state);
    let gold = state.save.i32(piney_fieldui::menus::shop::GOLD);
    let shop = piney_data::tables::fieldui::of(world.volume()).equip_shop;
    let stock = shop.get(w.server().clamp(0, 4) as usize)?;
    let sold = stock
        .iter()
        .take_while(|&&c| c > 0)
        .filter(|&&c| c >> 16 == cat && raw.price(cat, c & 0xffff) <= gold)
        .map(|&c| (c & 0xffff) as i16);
    better_weapon(raw, state, sold)
}

/// The weapon in Kite's bag to put on, if any.
fn bag_weapon(raw: &piney_fieldui::menus::equip::EquipRaw, state: &piney_desktop::save::SaveState) -> Option<i16> {
    let (cat, ..) = kite_weapon(state);
    let bag = (0..piney_fieldui::items::ITEMS)
        .map(|k| piney_fieldui::items::save_item(state, 0, k))
        .filter(|it| it.num > 0 && i32::from(it.cat) == cat)
        .map(|it| it.id);
    better_weapon(raw, state, bag)
}

/// What Kite sells in town, as a player clears his bag for gold: the
/// equipment he carries (categories 0-9; none is worn from the bag), the
/// gifts and odds (13 but the Fairy's Orb, 14), and of the spell charms
/// (11) all but three of each (the Speed Charms kept whole).
fn spare(w: &crate::mode::area::AreaMode) -> Vec<Buy> {
    let state = w.world().state();
    let wear = bag_weapon(&w.ui().texts().pers.equip_raw, state);
    let mut out: Vec<Buy> = Vec::new();
    for it in (0..piney_fieldui::items::ITEMS).map(|k| piney_fieldui::items::save_item(state, 0, k)) {
        if it.num <= 0 || out.iter().any(|b| b.item == (it.cat, it.id)) {
            continue;
        }
        let keep = match it.cat {
            // The weapon he is to put on.
            _ if Some(it.id) == wear && i32::from(it.cat) == kite_weapon(state).0 => continue,
            0..=9 | 14 => 0,
            13 if it.id != 2 => 0,
            11 if (it.cat, it.id) != SPEED_CHARM => 3,
            _ => continue,
        };
        out.push(Buy { item: (it.cat, it.id), carry: keep });
    }
    out
}

/// The room of a magic portal still standing in this dungeon, this floor's
/// first: (floor, room).
fn portal_room(w: &piney_world::world::World) -> Option<(usize, usize)> {
    let c = w.combat();
    let sc = w.scene();
    let rooms: Vec<(i32, i32)> = c
        .ctrl
        .list(piney_battle::enemy::entry::Kind::Circle)
        .into_iter()
        .filter_map(|m| match c.ctrl.objs.get(m) {
            Some(piney_battle::enemy::entry::Obj::Circle(o)) => Some((o.obj.ent.floor, o.obj.ent.block)),
            _ => None,
        })
        .filter(|&(fl, b)| fl >= 0 && b >= 0)
        .collect();
    rooms.iter().find(|&&(fl, _)| fl == sc.floor).or_else(|| rooms.first()).map(|&(fl, b)| (fl as usize, b as usize))
}

/// Out of a boss fight, the foe the party strikes together: of those
/// within 1500 of Kite or whose skill aims at the party, the one with the
/// least HP (one down is one less hitting the party; blows spread over
/// three foes leave all three standing).
fn prey(c: &piney_world::combat::Combat, skip: &[usize]) -> Option<usize> {
    if c.boss.as_ref().is_some_and(|r| !r.exit) {
        return None;
    }
    let k = c.kite?;
    let p = c.scene.chars[k].pos.map(f32::from_bits);
    let party: Vec<usize> = c.members.iter().map(|&(_, m)| m).collect();
    foes(c)
        .into_iter()
        .filter(|&e| c.scene.chars[e].hp > 0 && !skip.contains(&e))
        .filter(|&e| {
            let q = c.scene.chars[e].pos.map(f32::from_bits);
            (q[0] - p[0]).hypot(q[1] - p[1]) < 1500.0
                || c.scene.chars[e].target_char.is_some_and(|t| party.contains(&t))
        })
        .min_by_key(|&e| c.scene.chars[e].hp)
}

/// Corbenik's seeds counting down to their burst (boss skill 31: 600 at
/// 990, 800 around, setting off every seed within it): each with its
/// frames left. Magic cannot touch them (mDef 9990); blows can (250 HP).
fn live_seeds(c: &piney_world::combat::Combat) -> Vec<(usize, i32)> {
    use piney_battle::boss::corbenik::seed::act;
    let Some(r) = c.boss.as_ref().filter(|r| !r.exit && r.look.def == &defs::CORBENIK) else {
        return Vec::new();
    };
    (r.parts.iter().copied())
        .filter(|&k| c.scene.listed(k) && c.scene.chars[k].hp > 0)
        .filter_map(|k| {
            let b = c.scene.chars[k].foe_state()?.boss.as_ref()?;
            let x = b.systems.get::<piney_battle::boss::corbenik::seed::Seed>()?;
            (b.base.act_num == act::COUNT_DOWN).then_some((k, x.exp_count))
        })
        .collect()
}

/// The counting seed nearest Kite, to break before it bursts.
fn nearest_seed(c: &piney_world::combat::Combat) -> Option<usize> {
    let kite = c.members.first().map(|&(_, k)| c.scene.chars[k].pos.map(f32::from_bits))?;
    let d = |k: usize| {
        let q = c.scene.chars[k].pos.map(f32::from_bits);
        (q[0] - kite[0]).hypot(q[1] - kite[1])
    };
    live_seeds(c).into_iter().map(|(k, _)| k).min_by(|&x, &y| d(x).total_cmp(&d(y)))
}

/// A Corbenik seed about to burst (under 40 frames left) within 950 of
/// Kite: he runs from the nearest such, as a player who has seen the
/// count does.
fn flee_seeds(a: &crate::mode::area::AreaMode) -> Option<Raw> {
    let w = a.world();
    let c = w.combat();
    let p = w.kite().pos().map(f32::from_bits);
    let (q, d) = live_seeds(c)
        .into_iter()
        .filter(|&(_, n)| n < 40)
        .map(|(k, _)| {
            let q = c.scene.chars[k].pos.map(f32::from_bits);
            (q, (q[0] - p[0]).hypot(q[1] - p[1]))
        })
        .min_by(|x, y| x.1.total_cmp(&y.1))?;
    if d >= 950.0 {
        return None;
    }
    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
    Some(stick_toward(cam_z, (p[0] - q[0]).atan2(-(p[1] - q[1]))))
}

/// In a fight with no field foe near, a walk to within 350 of [`focus`]'s
/// part, else of the boss's nearest listed part.
fn approach_part(a: &crate::mode::area::AreaMode) -> Option<Raw> {
    let w = a.world();
    let c = w.combat();
    if c.battle.in_battle == 0 {
        return None;
    }
    let r = c.boss.as_ref().filter(|r| !r.exit)?;
    let p = w.kite().pos().map(f32::from_bits);
    let dist = |e: usize| {
        let q = c.scene.chars[e].pos.map(f32::from_bits);
        (q[0] - p[0]).hypot(q[1] - p[1])
    };
    let part = focus(c).or_else(|| {
        r.parts
            .iter()
            .copied()
            .filter(|&e| c.scene.listed(e) && c.scene.chars[e].hp > 0)
            .min_by(|&x, &y| dist(x).total_cmp(&dist(y)))
    })?;
    if dist(part) < 350.0 || c.enemies().into_iter().any(|e| c.scene.chars[e].hp > 0 && dist(e) < 400.0) {
        return None;
    }
    let q = c.scene.chars[part].pos.map(f32::from_bits);
    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
    Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
}

/// In a fight with no field foe near, a walk to within 350 of a boss
/// that roams its arena and is a target (Fidchell's chases and dashes,
/// Gorre's dash to the centre, Macha's escapes), and on until it is his
/// command target (Macha floats out of his facing); battle mode or not
/// (Macha's escapes take her past its 2,200).
fn approach_roamer(a: &crate::mode::area::AreaMode) -> Option<Raw> {
    let w = a.world();
    let c = w.combat();
    let r = c
        .boss
        .as_ref()
        .filter(|r| !r.exit && [&defs::FIDCHELL, &defs::GORRE, &defs::MACHA, &defs::TARVOS].contains(&r.look.def))?;
    let me = &c.scene.chars[r.me];
    if !c.scene.listed(r.me) || me.hp <= 0 || me.cond[piney_battle::param::cond::DEAD] != 0 {
        return None;
    }
    let p = w.kite().pos().map(f32::from_bits);
    let dist = |e: usize| {
        let q = c.scene.chars[e].pos.map(f32::from_bits);
        (q[0] - p[0]).hypot(q[1] - p[1])
    };
    let aimed = matches!(w.command_target_id(), Some(CharId::Scene(_)));
    if (dist(r.me) < 350.0 && aimed)
        || c.enemies().into_iter().any(|e| e != r.me && c.scene.chars[e].hp > 0 && dist(e) < 400.0)
    {
        return None;
    }
    let q = me.pos.map(f32::from_bits);
    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
    Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
}

/// Kyvia's fourth fight a line (`PINEY_DEBUG_PILOT`).
fn kyvia_trace(a: &crate::mode::area::AreaMode, f: u64) {
    use piney_battle::boss::kyvia::fourth::Places;
    use piney_battle::boss::kyvia::{Disc, Kyvia, SlaveCore};
    let w = a.world();
    let c = w.combat();
    let Some(r) = c.boss.as_ref().filter(|r| r.look.def == &defs::KYVIA_FOURTH) else { return };
    let Some(b) = c.scene.chars[r.me].foe_state().and_then(|f| f.boss.as_ref()) else { return };
    let s = &b.systems;
    let (Some(x), Some(d), Some(pl), Some(me)) =
        (s.get::<Kyvia>(), s.get::<Disc>(), s.get::<Places>(), s.get::<SlaveCore>().map(|c| c.me))
    else {
        return;
    };
    let core = &c.scene.chars[me];
    let p = w.kite().pos().map(|v| f32::from_bits(v) as i32);
    let fourth = x.fourth.as_ref().map(|f| (pl.core_lv_count, pl.rising, f.fight_flg));
    eprintln!(
        "KYVIA {f} exit {} act {} st {} disc {} fourth {fourth:?} core {}/{} listed {} kite {p:?} | {}",
        r.exit,
        b.base.act_num,
        d.st_flg,
        d.lv,
        core.hp,
        core.max_hp,
        c.scene.listed(me),
        fighters(a)
    );
}

/// Kyvia's fourth body waiting for Kite (`StFlg` 1, not rising): the walk
/// to the next place it opened (`CoreAppearPos[CoreLvCount]`), to within
/// 100, as a player goes on past the opened gate.
fn kyvia_place(a: &crate::mode::area::AreaMode) -> Option<Raw> {
    use piney_battle::boss::kyvia::Disc;
    use piney_battle::boss::kyvia::fourth::Places;
    let w = a.world();
    let c = w.combat();
    let r = c.boss.as_ref().filter(|r| !r.exit && r.look.def == &defs::KYVIA_FOURTH)?;
    let b = c.scene.chars[r.me].foe_state()?.boss.as_ref()?;
    let riding = b.systems.get::<Disc>().is_some_and(|d| d.st_flg == 1);
    let f = b.systems.get::<Places>().filter(|f| riding && f.rising == 0)?;
    let at = *f.core_appear_pos.get(usize::try_from(f.core_lv_count).ok()?)?;
    let p = w.kite().pos().map(f32::from_bits);
    let q = at.map(f32::from_bits);
    if (q[0] - p[0]).hypot(q[1] - p[1]) < 100.0 {
        return None;
    }
    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
    Some(stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1]))))
}

/// Macha winding up her wave (its blow 55 frames on reaches 900, takes
/// SP and confuses): Kite runs from her while within 1,000, as a player
/// who has seen it does.
fn flee_wave(a: &crate::mode::area::AreaMode) -> Option<Raw> {
    use piney_battle::boss::macha::act;
    let w = a.world();
    let c = w.combat();
    let r = c.boss.as_ref().filter(|r| !r.exit && r.look.def == &defs::MACHA)?;
    let me = &c.scene.chars[r.me];
    let b = me.foe_state()?.boss.as_ref()?;
    if !matches!(b.base.act_num, act::WAVE | act::EPITAPH_WAVE) {
        return None;
    }
    let p = w.kite().pos().map(f32::from_bits);
    let q = me.pos.map(f32::from_bits);
    if (q[0] - p[0]).hypot(q[1] - p[1]) >= 1000.0 {
        return None;
    }
    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
    Some(stick_toward(cam_z, (p[0] - q[0]).atan2(-(p[1] - q[1]))))
}

/// Kite straight to the story map's door ([`piney_world::world::World::door`]),
/// the story wanting the block beyond it: while the field plays, no menu
/// is up and the events do not bar it.
fn walk_to_door(a: &crate::mode::area::AreaMode) -> Option<Raw> {
    let w = a.world();
    let playing = matches!(w.phase(), piney_world::Phase::Play(n) if n > 12);
    let banned = a.calls().iter().rev().find_map(|(_, c)| match c.as_str() {
        "menu_ban true" => Some(true),
        "menu_ban false" => Some(false),
        _ => None,
    });
    if !playing || banned == Some(true) || a.ui().menu_type() != -1 {
        return None;
    }
    let door = w.area().get::<piney_world::story_map::StoryArea>()?.door()?.map(f32::from_bits);
    let p = w.kite().pos().map(f32::from_bits);
    let cam_z = f32::from_bits(w.camera().list.rot()[2]);
    Some(stick_toward(cam_z, (door[0] - p[0]).atan2(-(door[1] - p[1]))))
}

/// The room of this dungeon whose door leads out to a boss arena the story
/// wants: `GotoNextRoom`'s -255 into `special::exit_field`'s field, through
/// the dungeon's room of type 16 or more (area 46's to field 2).
fn arena_door(w: &piney_world::world::World, wants: &[Want]) -> Option<(usize, usize)> {
    let MapKind::Dungeon(d) = w.area().kind() else { return None };
    let field = piney_data::dungeon::special::exit_field(d.event_area, w.volume())?;
    wants.contains(&Want::Area(field as i16)).then_some(())?;
    let r = d.edit?.rooms.iter().find(|r| r.room_type >= 16)?;
    Some((r.floor as usize, r.index as usize))
}

/// The party's and the foes' HP and levels (the foes by name), for
/// `PINEY_DEBUG_PILOT`.
pub(super) fn fighters(a: &crate::mode::area::AreaMode) -> String {
    use piney_battle::chara::Body;
    let c = a.world().combat();
    let one = |k: usize| {
        let ch = &c.scene.chars[k];
        match &ch.body {
            Body::Spc(p) => format!(
                "{}/{} sp {}/{} lv {} cond {:?} skill {}/{} act {} cnt {} flags {:#x}",
                ch.hp,
                ch.max_hp,
                ch.sp,
                ch.max_sp,
                p.base.level,
                &ch.cond.v[..2],
                ch.skill_id,
                ch.skill_status,
                ch.spc_char.act_num,
                ch.spc_char.cnt,
                ch.spc_char.flags
            ),
            Body::Foe(f) => {
                let p = c.scene.param(k).cloned().unwrap_or_default();
                // How far from Kite, and whom its skill aims at.
                let d = c.kite.map_or(0.0, |kk| {
                    let (a, b) = (c.scene.chars[kk].pos.map(f32::from_bits), ch.pos.map(f32::from_bits));
                    (a[0] - b[0]).hypot(a[1] - b[1])
                });
                // A boss's act and its Epitaph flag.
                let boss = f
                    .boss
                    .as_ref()
                    .map_or(String::new(), |b| format!(" boss act {} epitaph {}", b.base.act_num, b.base.epitaph));
                format!(
                    "{} act {} {}/{} lv {} pp {} break {}{boss} at {d:.0} aims {:?} skill {}/{}",
                    String::from_utf8_lossy(&f.row.name),
                    c.foes.get(k).and_then(Option::as_ref).map_or(-1, |e| e.act_num),
                    ch.hp,
                    ch.max_hp,
                    f.row.base.level,
                    p.pp,
                    p.pp_count,
                    ch.target_char,
                    ch.skill_id,
                    ch.skill_status
                )
            }
            Body::Other { .. } => String::new(),
        }
    };
    let party: Vec<_> = c.members.iter().map(|&(_, k)| one(k)).collect();
    let foes: Vec<_> = foes(c).into_iter().map(one).collect();
    // The skills under way: id, caster to target, status, frames run.
    let skills = c.skills.borrow();
    let runs: Vec<_> = skills
        .runs
        .iter()
        .map(|r| format!("{} {:?}>{:?} st {} f {}", r.id, r.creator, r.target, r.status, r.count))
        .collect();
    format!("party {party:?} foes {foes:?} runs {runs:?}")
}

/// Outbreak's story start 211 in area 47's field: the straight walk to
/// the dungeon's mouth runs into a rock (every field object has its hit,
/// worklog 366), and no way round is found from where he stands
/// pressed to it. The pilot steps aside and goes on: Kite is in the
/// dungeon within 10,000 frames.
#[test]
fn story_211_walks_round_the_rock_into_area_47_s_dungeon() {
    let Some(mut s) = story_session_on("outbreak", 211, |_| {}) else { return };
    s.console("god");
    let (mut pad, mut pilot) = (Pad::default(), StoryPilot::default());
    for f in 0..10_000u64 {
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
            && a.world().scene().area == kind::DUNGEON
            && a.world().scene().field == 47
        {
            return;
        }
    }
    panic!("not in area 47's dungeon: {}", Mode::title(&s));
}

/// Event 18 to its end in area 19's dungeon (the autopilot, the party
/// kept up), then block 20's `scene area=0 town=0` back in Mac Anu: how
/// long the town's loading card stays up and what each frame costs there.
/// A diagnostic: `cargo test --release -p piney-game event_18_back_in_town
/// -- --ignored --nocapture`.
#[test]
#[ignore]
fn event_18_back_in_town() {
    let Some(mut s) = story_session_on("infection", 18, |_| {}) else { return };
    s.console("god");
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    let mut was_dungeon = false;
    let mut back = None;
    for f in 0..400_000u64 {
        if f.is_multiple_of(30) {
            cores_for_hack(&mut s);
        }
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        let t0 = std::time::Instant::now();
        s.step(&pad);
        let took = t0.elapsed();
        s.take_events();
        match &s.stage {
            Stage::Area(a) if !a.in_town() && a.world().scene().area == 2 => was_dungeon = true,
            Stage::Area(t) if t.in_town() && was_dungeon && back.is_none() => {
                back = Some(f);
                eprintln!("{f}: back in town: {}", Mode::title(&s));
            }
            _ => {}
        }
        if let Some(b) = back {
            let k = f - b;
            if k < 20 || k % 60 == 0 || took.as_millis() > 30 {
                eprintln!(
                    "+{k}: {:.1} ms, card {}, started {}, {}",
                    took.as_secs_f64() * 1000.0,
                    s.load_disp.is_some(),
                    s.load_started,
                    Mode::title(&s)
                );
            }
            if k > 900 {
                break;
            }
        }
    }
    assert!(back.is_some(), "never back in town: {}", Mode::title(&s));
}

/// `--mode story:18`: Log in to Mac Anu, where block 2 (Mia and Elk)
/// opens at once: the town's loading card, `gameStart` and each frame's
/// cost, printed. A diagnostic (`--ignored --nocapture`).
#[test]
#[ignore]
fn event_18_town_card() {
    let Some(mut s) = story_session_on("infection", 18, |_| {}) else { return };
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    for f in 0..1500u64 {
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        let t0 = std::time::Instant::now();
        s.step(&pad);
        let took = t0.elapsed();
        s.take_events();
        if f < 10 || f % 50 == 0 || took.as_millis() > 30 {
            eprintln!(
                "{f}: {:.1} ms, card {}, started {}, {}",
                took.as_secs_f64() * 1000.0,
                s.load_disp.is_some(),
                s.load_started,
                Mode::title(&s)
            );
        }
    }
}

/// A long autopilot run (`PINEY_SURVEY_ONLY`, default event 17, the party
/// kept up): each 1000 frames' mean and worst step time and the effects'
/// census, to see whether a frame's cost climbs as the fights go on.
/// A diagnostic (`--ignored --nocapture`; `PINEY_SURVEY_FRAMES`).
#[test]
#[ignore]
fn frame_cost_over_a_long_run() {
    let n = std::env::var("PINEY_SURVEY_ONLY").ok().and_then(|v| v.parse().ok()).unwrap_or(17);
    let frames: u64 = std::env::var("PINEY_SURVEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(20000);
    let Some(mut s) = story_session_on("infection", n, |_| {}) else { return };
    s.console("god");
    // `PINEY_SURVEY_GS`: each frame drawn by a headless GS too, its texture
    // and pipeline counts and the draw's time printed.
    let mut gs = std::env::var_os("PINEY_SURVEY_GS").map(|_| crate::render::headless(s.env.archive.clone()).unwrap());
    let mut draw_ms = 0f64;
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    let (mut sum, mut worst) = (0f64, 0f64);
    for f in 1..=frames {
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        let t0 = std::time::Instant::now();
        let frame = s.step(&pad);
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        s.take_events();
        if let Some(gs) = &mut gs {
            let t1 = std::time::Instant::now();
            gs.set_overlay(Mode::archive(&s));
            gs.render(&frame);
            draw_ms += t1.elapsed().as_secs_f64() * 1000.0;
        }
        sum += ms;
        worst = worst.max(ms);
        if f % 1000 == 0 {
            eprint!("{} draw commands; ", frame.cmds.len());
            if let Some(gs) = &gs {
                let (t, p) = gs.counts();
                eprint!("gs textures {t} pipelines {p}, draw mean {:.2} ms; ", draw_ms / 1000.0);
                draw_ms = 0.0;
            }
            let census = match &s.stage {
                Stage::Area(a) if !a.in_town() => {
                    let c = a.world().fx().census();
                    format!("effects {} particles {} gens {}", c.effects.len(), c.particles, c.weapon_generators)
                }
                _ => String::new(),
            };
            eprintln!("{f}: mean {:.2} ms, worst {worst:.1} ms, {census} - {}", sum / 1000.0, Mode::title(&s));
            (sum, worst) = (0.0, 0.0);
        }
    }
}

/// A long autopilot run drawn by a headless GS with every event routed
/// into a headless audio engine, as the window runs it: the process's
/// resident and peak memory with the GS's holdings ([`piney_render::Memory`])
/// at each change of place, every 1000 frames, and whenever the resident
/// memory moves 30 MB (worklog 622). A diagnostic (`--ignored --nocapture`;
/// `PINEY_SURVEY_DISC`, mutation; `PINEY_SURVEY_ONLY`, 101;
/// `PINEY_SURVEY_FRAMES`, 20000).
#[test]
#[ignore]
fn memory_over_a_long_run() {
    let disc = std::env::var("PINEY_SURVEY_DISC").unwrap_or_else(|_| "mutation".into());
    let n = std::env::var("PINEY_SURVEY_ONLY").ok().and_then(|v| v.parse().ok()).unwrap_or(101);
    let frames: u64 = std::env::var("PINEY_SURVEY_FRAMES").ok().and_then(|v| v.parse().ok()).unwrap_or(20000);
    let Some(mut s) = story_session_on(&disc, n, |st| st.vm.trace = None) else { return };
    s.console("god");
    let mut gs = crate::render::headless(s.env.archive.clone()).unwrap();
    let audio = crate::sound::Audio::headless(&s.env.iso).unwrap();
    let mut chunk = vec![0i16; 1600];
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    // VmRSS and VmHWM, in MB.
    let resident = || {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let mb = |key: &str| {
            let line = status.lines().find(|l| l.starts_with(key));
            line.and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).map_or(0, |kb| kb / 1024)
        };
        (mb("VmRSS:"), mb("VmHWM:"))
    };
    let place = |title: &str| title.split(" - ").take(2).collect::<Vec<_>>().join(" - ");
    let (mut was, mut shown) = (String::new(), 0u64);
    for f in 1..=frames {
        if f.is_multiple_of(30) {
            s.console("infection 0");
            cores_for_hack(&mut s);
            levels_for_boss(&mut s);
        }
        pad.read(&pilot.next(&s, f));
        let frame = s.step(&pad);
        crate::handle(s.take_events(), Some(&audio));
        audio.frame();
        audio.render(&mut chunk);
        gs.set_overlay(Mode::archive(&s));
        gs.render(&frame);
        let title = Mode::title(&s);
        let (now, peak) = resident();
        if f.is_multiple_of(1000) || place(&title) != was || now.abs_diff(shown) >= 30 {
            // Resources the GPU is done with are freed before the count.
            let _ = gs.gpu().device.poll(wgpu::PollType::Poll);
            println!("{f}: resident {now} MB, peak {peak} MB; {} | {title}", gs.memory());
            (was, shown) = (place(&title), now);
        }
    }
}

/// Event 3's goblins fought to the end (god mode, the action button on
/// the nearest foe) and the field shot headless as BATTLE MODE OFF comes
/// and after: what the fallen foes leave drawn. `PINEY_SHOTS=DIR cargo
/// test --release -p piney-game after_a_fight_shots -- --ignored
/// --nocapture` (default `/mnt/data/claude/scratch/afterfight`).
#[test]
#[ignore]
fn after_a_fight_shots() {
    let Some((mut s, mut f)) = story_to_field(0) else { return };
    let dir = std::env::var("PINEY_SHOTS").unwrap_or_else(|_| "/mnt/data/claude/scratch/afterfight".into());
    std::fs::create_dir_all(&dir).unwrap();
    let iso = crate::check_image("infection");
    let archive = Arc::new(Archive::new(Iso::open(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let mut gs = crate::render::headless(archive).unwrap();
    let mut log = Vec::new();
    story_until(&mut s, &mut f, "menu_ban false", 60, &mut log);
    s.console("god");
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let mut pad = Pad::default();
    let mut fought = false;
    let mut ended = None;
    let mut shots = 0;
    for n in 0..6000u32 {
        let (raw, in_battle) = {
            let Stage::Area(a) = &s.stage else { panic!("left the area") };
            if a.in_town() {
                panic!("left the area")
            }
            let w = a.world();
            let c = w.combat();
            let k = c.kite.unwrap();
            let p = c.scene.chars[k].pos.map(f32::from_bits);
            let alive: Vec<usize> = c.enemies().into_iter().filter(|&e| !c.dead(e)).collect();
            let in_battle = c.battle.in_battle != 0;
            let raw = if let Some(&e) = alive.iter().min_by_key(|&&e| {
                let q = c.scene.chars[e].pos.map(f32::from_bits);
                ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)) as i64
            }) {
                let q = c.scene.chars[e].pos.map(f32::from_bits);
                let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
                if dx * dx + dy * dy < 250.0 * 250.0 || in_battle && n.is_multiple_of(2) {
                    Raw { buttons: if n % 6 == 0 { Buttons::CROSS } else { Buttons::NONE }, ..still }
                } else {
                    stick_toward(f32::from_bits(w.camera().list.rot()[2]), dx.atan2(-dy))
                }
            } else {
                let (dx, dy) = (28600.0 - p[0], 24600.0 - p[1]);
                if dx * dx + dy * dy < 1500.0 * 1500.0 || fought {
                    still
                } else {
                    stick_toward(f32::from_bits(w.camera().list.rot()[2]), dx.atan2(-dy))
                }
            };
            (raw, in_battle)
        };
        fought |= in_battle;
        if fought && !in_battle && ended.is_none() {
            ended = Some(n);
            println!("the fight ended at {n}");
        }
        pad.read(&raw);
        let frame = s.step(&pad);
        s.take_events();
        if let Some(e) = ended
            && [0u32, 40, 120, 300].contains(&(n - e))
        {
            gs.set_overlay(Mode::archive(&s));
            gs.render(&frame);
            let (w, h) = gs.target_size();
            let path = format!("{dir}/after-{}.png", n - e);
            std::fs::write(&path, piney_data::png::encode(w, h, &gs.read_back())).unwrap();
            println!("{path}: {}", Mode::title(&s));
            shots += 1;
            if shots == 4 {
                break;
            }
        }
    }
    assert!(ended.is_some(), "no fight ended");
}

/// Event 115 in field 13 with blocks 0-12 played: block 11's `area 13`
/// gives `WORLD_MAN` area 13's row, so the field is `EVENTAREA01`; block
/// 14's `marker_pos` reads its `DMY_marker_evNN` dummies and puts the six
/// NPCs there; the pilot talks to each (block 15-20's statuses), and block
/// 21 goes on to the arena, field 3.
#[test]
fn event_115_field_13_talks_to_six() {
    let iso = crate::check_image("mutation");
    if !iso.exists() {
        return;
    }
    let mut d = Iso::open(&iso).unwrap();
    let archive = std::sync::Arc::new(Archive::new(d.read_path("DATA/DATA.BIN").unwrap()).unwrap());
    let start = crate::mode::start::build(&iso, 115).unwrap();
    let mut state = start.state;
    let flag = state.save.event_flag(115);
    state.save.set_event_flag(115, flag | ((1 << 13) - 1));
    state.save.set_u8(piney_data::save::offset::EVENT_STATUS, 1);
    let mut scene = piney_world::area::Scene::first_log_in(volume_of(&iso), &mut state.save);
    let wm = crate::mode::area::story_world_man(&mut d, 52, false).unwrap();
    let wm = crate::mode::area::ev_area_number(&iso, 13, &wm, &state.save).unwrap();
    scene.change_scene(SceneTarget::field(2, 13), &mut state.save);
    let mut s = Session::in_world(iso, archive, None, state, Some(start.vm), scene, Some(wm)).unwrap();
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    let (mut story_map, mut placed, mut arena) = (false, false, false);
    for f in 0..8000u64 {
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        if let Stage::Area(a) = &s.stage
            && !a.in_town()
        {
            let w = a.world();
            if w.scene().field == 13 {
                story_map |= matches!(w.area().kind(), MapKind::Story(_));
                placed |= w.event_targets().len() == 6
                    && w.event_targets().iter().all(|&(t, c)| w.char_pos(t, c).is_some_and(|p| p[0] != 0 || p[1] != 0));
            }
            if w.scene().field == 3 {
                arena = true;
                break;
            }
        }
    }
    let status: Vec<u8> = match &s.stage {
        Stage::Area(a) if !a.in_town() => {
            (10..16).map(|k| a.world().state().save.u8(piney_data::save::offset::EVENT_STATUS + k)).collect()
        }
        _ => Vec::new(),
    };
    assert!(story_map, "field 13 was not EVENTAREA01");
    assert!(placed, "the six NPCs were not at their markers");
    assert_eq!(status, vec![1; 6], "not every talk ran");
    assert!(arena, "block 21 did not go to field 3: {}", Mode::title(&s));
}

/// Event 13 (MG0340) in Mac Anu: Mia and Elk are entered for the talk
/// (`entry 2 1`, `entry 2 10`); block 2, near marker 31, runs `remove -1
/// -1` and `scene -2` to reload the town. The old scene's fellow tasks
/// drop them from the registry, so the town comes back without them.
/// (Kite is put at the marker; the pilot does not walk to markers.)
#[test]
fn event_13_leaves_mia_and_elk_out() {
    let Some(mut s) = story_session_on("infection", 13, |_| {}) else { return };
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    let registered = |s: &Session, id: i32| match &s.stage {
        Stage::Area(w) if w.in_town() => w.world().spcs().registry.iter().any(|r| r.id == id),
        _ => false,
    };
    let (mut met, mut done) = (false, None);
    for f in 0..30000u64 {
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        met |= registered(&s, 1) && registered(&s, 10);
        if f.is_multiple_of(60)
            && event_flag(&mut s, 13).is_some_and(|x| x & 2 != 0)
            && let Stage::Area(w) = &mut s.stage
            && w.in_town()
            && !w.streaming()
        {
            w.world_mut().pc_command(piney_event::host::PcCommand::PutMarker { pc: 0, marker: 31 });
        }
        if done.is_none() && event_flag(&mut s, 13).is_some_and(|x| x & 3 << 62 != 0) {
            done = Some(f);
        }
        if let Some(d) = done
            && f > d + 600
            && matches!(s.stage, Stage::Area(ref t) if t.in_town())
        {
            break;
        }
    }
    assert!(met, "Mia and Elk were never entered: {}", Mode::title(&s));
    assert!(done.is_some(), "event 13 did not end: {}", Mode::title(&s));
    assert!(!registered(&s, 1) && !registered(&s, 10), "still in the town: {}", Mode::title(&s));
}

/// Event 13's block 2: Kite put at marker 31, the fade and `scene -2` set
/// Mac Anu up again with nothing new to read, so `loadCheck` puts up no
/// card (the town's card showed over the scene), and block 3's stream 13
/// plays.
#[test]
fn event_13_s_town_again_has_no_card() {
    let Some(mut s) = story_session_on("infection", 13, |_| {}) else { return };
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    let mut put = None;
    for f in 0..30000u64 {
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        if let Some(p) = put {
            assert!(s.load_disp.is_none(), "a card at {}: {}", f - p, Mode::title(&s));
            if matches!(&s.stage, Stage::Area(w) if w.in_town() && w.streaming()) {
                return;
            }
            assert!(f < p + 600, "no stream 13: {}", Mode::title(&s));
        } else if event_flag(&mut s, 13).is_some_and(|x| x & 2 != 0)
            && let Stage::Area(w) = &mut s.stage
            && w.in_town()
            && !w.streaming()
        {
            w.world_mut().pc_command(piney_event::host::PcCommand::PutMarker { pc: 0, marker: 31 });
            put = Some(f);
        }
    }
    panic!("block 1 never ended: {}", Mode::title(&s));
}

/// Event 14 at the Expansive Haunted Sea of Sand's dungeon: the pilot to
/// the room where block 5 puts the Administrator (type 4, code 29), then
/// Kite talks to him (block 7) and to BlackRose (15), and what the screen
/// does after is printed. A diagnostic (`--ignored --nocapture`).
#[test]
#[ignore]
fn event_14_blackrose_after_the_administrator() {
    let Some(mut s) = story_session_on("infection", 14, |_| {}) else { return };
    s.console("god");
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    let still = Raw { analog: true, lx: 128, ly: 128, rx: 128, ry: 128, ..Raw::default() };
    let press = |b: Buttons| Raw { buttons: b, ..still };
    // 0 the pilot, 1 to the Administrator, 2 his talk, 3 to BlackRose, 4 after.
    let (mut step, mut at) = (0, 0u64);
    for f in 0..80000u64 {
        let raw = match &s.stage {
            Stage::Area(a) if !a.in_town() && step > 0 => {
                let w = a.world();
                let c = w.combat();
                let playing = a.vm().is_some_and(|v| v.playing().is_some()) || a.streaming();
                let aimed = match w.command_target_id() {
                    Some(CharId::Npc(c)) => Some((4, c)),
                    Some(CharId::Member(id)) => Some((2, id)),
                    _ => None,
                };
                let p = w.kite().pos().map(f32::from_bits);
                let cam_z = f32::from_bits(w.camera().list.rot()[2]);
                let toward = |q: [f32; 4]| stick_toward(cam_z, (q[0] - p[0]).atan2(-(q[1] - p[1])));
                match step {
                    1 | 3 if playing || a.ui().menu_type() != -1 => {
                        if f.is_multiple_of(24) {
                            press(Buttons::CROSS)
                        } else {
                            still
                        }
                    }
                    1 if aimed == Some((4, 29)) => {
                        step = 2;
                        at = f;
                        press(Buttons::CROSS)
                    }
                    1 => w.char_pos(4, 29).map(|q| toward(q.map(f32::from_bits))).unwrap_or(still),
                    2 if playing || a.ui().menu_type() != -1 => {
                        if f.is_multiple_of(24) {
                            press(Buttons::CROSS)
                        } else {
                            still
                        }
                    }
                    2 if f > at + 120 => {
                        step = 3;
                        still
                    }
                    3 if aimed == Some((2, 15)) => {
                        step = 4;
                        at = f;
                        println!("{f}: to BlackRose - {}", Mode::title(&s));
                        press(Buttons::CROSS)
                    }
                    3 => c.who(15).map(|k| toward(c.scene.chars[k].pos.map(f32::from_bits))).unwrap_or(still),
                    _ if playing => {
                        if f.is_multiple_of(24) {
                            press(Buttons::CROSS)
                        } else {
                            still
                        }
                    }
                    _ if a.ui().menu_type() != -1 && f > at + 300 => {
                        if f.is_multiple_of(40) {
                            press(Buttons::CIRCLE)
                        } else {
                            still
                        }
                    }
                    _ => still,
                }
            }
            _ => pilot.next(&s, f),
        };
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        if step == 0
            && let Stage::Area(a) = &s.stage
            && !a.in_town()
            && a.world().event_targets().contains(&(4, 29))
            && a.world().char_pos(4, 29).is_some()
            && matches!(a.world().phase(), piney_world::Phase::Play(n) if n > 12)
        {
            step = 1;
            println!("{f}: the Administrator - {}", Mode::title(&s));
        }
        if step >= 1 && f.is_multiple_of(60) {
            let (menu, cam) = match &s.stage {
                Stage::Area(a) if !a.in_town() => {
                    let c = a.world().camera();
                    let cam = format!(
                        "cam {} dist {:.0} kind {} puppet {} lock {}",
                        c.list.id().raw(),
                        f32::from_bits(c.list.cam(piney_world::camera::CamId::Field).dist),
                        c.list.cam(piney_world::camera::CamId::Field).kind,
                        c.puppet_show,
                        c.type_lock
                    );
                    (a.ui().menu_type(), cam)
                }
                _ => (-9, String::new()),
            };
            println!("{f} step {step} menu {menu} {cam} - {}", Mode::title(&s));
        }
        if step == 4 && f > at + 1500 {
            break;
        }
    }
    println!("end: step {step} - {}", Mode::title(&s));
}

/// Issue #39: Bob gives story area 24's keywords in a field (event 26,
/// `gate_add_msg 24`), and `DispInfo`'s window came up empty: the field's
/// host composed only a member's address. Its two lines are the
/// desktop's: the gate address, and `getItemMenuStr[7]`.
#[test]
fn bob_s_keywords_show_in_the_field() {
    let Some(mut s) = story_session_on("infection", 26, |_| {}) else { return };
    s.console("god");
    let mut pad = Pad::default();
    let mut pilot = StoryPilot::default();
    for f in 0..200_000u64 {
        let raw = pilot.next(&s, f);
        pad.read(&raw);
        s.step(&pad);
        s.take_events();
        let Stage::Area(a) = &s.stage else { continue };
        if a.in_town() {
            continue;
        }
        if a.calls().iter().any(|(_, c)| c == "announce GateAddress { area: 24 }") {
            let sf = a.ui().ctrl.msg.sf;
            assert!(sf[0] > 0 && sf[1] > 0, "the window's lines: {sf:?}");
            return;
        }
    }
    panic!("Bob never gave the keywords: {}", Mode::title(&s));
}
