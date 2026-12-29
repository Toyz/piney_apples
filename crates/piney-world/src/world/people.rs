//! Not the game's: the people the rules put in a town, a field or a dungeon
//! (docs/port/people.md), and what can be examined there
//! (docs/port/spots.md). Each is a `ccRtownPC` as an event places one, in its
//! event mode: they stand, walk where they are sent and go as one of the
//! game's does. A spot is one who is hidden and in nobody's way, but for what
//! of a mod's stands there in their place.

use piney_battle::geom::get_dirc;
use piney_battle::party::kite::{fw2lw, w2p_pos};
use piney_data::keyed::{Shared, Source};
use piney_data::light::{Falloff, Light};
use piney_data::tables::newgame;
use piney_data::{Error, Result};
use piney_desktop::draw::kanji::written::own_line;
use piney_desktop::draw::layers::Layers;
use piney_rules::put::{self, Circle, Errand, Lamp, Likeness, Solid, Thing};

use super::cast::Cast;
use super::encounters::units;
use super::{World, kind};
use crate::chara::body::{Body, BodyLook, TRALL, root};
use crate::chara::char::SHADED;
use crate::chara::npc::{NpcRow, TYPE_PC};
use crate::draw::{self, CHAR_LAYER, OBJ_LAYER, Target};
use crate::ee::{self, ONE, V4, add, rad2deg, sub};
use crate::hit::{Hits, LAND_MASK};
use crate::shape;
use crate::systems::npcs::{Npc, NpcCtx, Npcs};
use crate::town::pc::{self, Origin, PcModel, RtownPc, TownPcs};
use crate::town::{TownLights, merchant};

/// Their ids, past every row of `npcTbl`: this and up.
const FIRST: i16 = 0x4000;

/// `evActNum`'s acts ([`RtownPc::command`]).
const WALKS: i16 = -2;
const RUNS: i16 = -1;
const STANDS: i16 = 2;
const ARRIVES: i16 = 3;
const LEAVES: i16 = 5;
const HIDDEN: i16 = 6;
/// The kind of a chest's body (`gimmickTbl`): everyone goes round one, where
/// those of the party an AI moves walk through a townsperson.
const CHEST: u32 = 0x4000;
/// The frames [`LEAVES`] takes after the fade began.
const LEFT: i32 = 141;
/// Whose body a spot has, unseen, and how high it is: the cursor points at
/// the middle of it. One of the party's looks are written on a copy of this
/// row too.
const ANYONE: i32 = 30;
const LOW: f32 = 60.0;
/// How much of a clip's name says whose it is: `ANM_ctu1`.
const STEM: usize = 8;
/// A treasure box's type flag, for which the button's help is "Investigate".
const EXAMINED: u32 = 0x4000;
/// `grotSpd` of a turn to someone, as `npc_face`'s 1.
const TURN: i16 = 64;

/// Someone of a rule's own.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Person {
    pub pc: RtownPc,
    /// The name over them, as the disc's texts are written.
    pub name: Vec<u8>,
    /// The rule that put them here, and what it calls them.
    pub rule: String,
    pub who: String,
    /// What they say where the rule leaves it to them.
    pub says: Vec<String>,
    /// A spot, to be examined and not spoken to.
    pub spot: bool,
    /// The shape of a mod's they are drawn as, on the bones of their look.
    pub model: Option<String>,
    /// What stands at a spot, and what of it is in the way.
    pub thing: Option<Thing>,
    pub solid: Option<Solid>,
    pub shines: Vec<Lamp>,
}

/// What the body is for that is put somewhere.
#[derive(Clone, Copy)]
enum As<'a> {
    /// Someone, who looks this way.
    Someone(V4),
    /// A spot; `held` is one as high as it was put, and not on the ground.
    Spot { site: &'a put::Site, held: bool },
}

impl Person {
    fn act(&mut self, act: i16) {
        (self.pc.ev_act_num, self.pc.ev_act_process) = (act, 0);
    }

    /// A frame of theirs. They are not among those of whom the game shows ten
    /// at most (`eventMng+0x18`).
    pub(crate) fn step(&mut self, cx: &mut NpcCtx, t: &mut TownPcs) {
        let shown = t.shown;
        let here = self.pc.ev_act_num == ARRIVES && self.pc.ev_act_process == 2;
        self.pc.step(cx, t);
        t.shown = shown;
        // Hidden as they are, the thing in their place is seen, and to the
        // side of the camera too: it may be larger than anyone.
        if self.thing.is_some() {
            let ch = &mut self.pc.core.ch;
            ch.set_transparency = ONE;
            ch.fade(cx.cams, cx.player);
        }
        // An event has its next word for them then; a rule may have none.
        if here {
            self.act(STANDS);
        }
    }

    /// Whether they have gone, and are to be taken off the list.
    pub(crate) fn gone(&self) -> bool {
        self.pc.ev_act_num == LEAVES && self.pc.ev_act_process == 1 && self.pc.core.acts.cnt > LEFT
    }

    pub(crate) fn draw(&self, layers: &mut Layers, to_screen: glam::Mat4, lights: &TownLights) {
        let ch = &self.pc.core.ch;
        // What one stands on is there from everywhere, before who stands on it.
        let far = self.thing.as_ref().is_some_and(|thing| thing.far);
        let whole = far || self.solid == Some(Solid::Shaped);
        let (layer, alpha) = if whole { (OBJ_LAYER, 1.0) } else { (CHAR_LAYER, ee::f(ch.alpha)) };
        if let Some(thing) = self.thing.as_ref().filter(|thing| (whole || ch.drawn) && !thing.unseen) {
            let world = self.stands(thing);
            let shaded = ch.hit_attribute & SHADED != 0;
            let look = BodyLook { shaded, fog: ch.blend.into(), ..BodyLook::new(alpha, lights) };
            draw::alone(&mut Target { layers, layer, to_screen }, &thing.model, world, &look);
        }
        if self.spot {
            return;
        }
        layers.in_shape(&ch.body.file.stem, self.model.as_deref(), |layers| ch.draw(layers, to_screen, lights));
    }

    /// Where its model stands, and as large as it is.
    fn stands(&self, thing: &Thing) -> glam::Mat4 {
        let (ch, size) = (&self.pc.core.ch, thing.size.unwrap_or(100) as f32 / 100.0);
        root(ch.pos, ch.dirc) * glam::Mat4::from_scale(glam::Vec3::splat(size))
    }

    /// The lights of a spot that shines: omni lights as the towns' lamps are,
    /// and those for everywhere after all others, as a distant light is, since
    /// no more than three fall on anyone.
    pub(crate) fn lights(&self) -> impl Iterator<Item = Light> {
        let on_the_map = || glam::Mat4::from_translation(glam::Vec4::from(self.pc.core.ch.pos.map(ee::f)).truncate());
        let from = self.thing.as_ref().map_or_else(on_the_map, |thing| self.stands(thing));
        self.shines.iter().map(move |lamp| {
            let at = from.transform_point3(glam::IVec3::new(lamp.x, lamp.y, lamp.up).as_vec3());
            let colour = lamp.colour.map(|c| (f32::from(c) / 255.0).to_bits());
            let far = Falloff::new(0, lamp.reach.map_or(0, ee::from_int));
            let at = at.extend(1.0).to_array().map(f32::to_bits);
            let light = Light::omni(at, [colour[0], colour[1], colour[2], 0], ONE, far);
            if lamp.reach.is_some() { light } else { Light { priority: -2, ..light } }
        })
    }

    /// Whether they are seen where their body is: not a spot that nothing marks,
    /// nor one whose thing is solid by itself or as large as a place.
    pub(crate) fn seen_there(&self) -> bool {
        let thing = self.thing.as_ref().is_some_and(|t| !t.far && !t.unseen);
        self.solid != Some(Solid::Shaped) && (!self.spot || !self.name.is_empty() || thing)
    }

    fn leaves(&self) -> bool {
        self.pc.ev_act_num == LEAVES
    }

    /// Spoken to: they stop and turn to the player at `at`.
    fn attend(&mut self, at: V4) {
        self.act(STANDS);
        let entry = &mut self.pc.core.entry;
        (entry.grot_deg, entry.grot_spd) = (rad2deg(get_dirc(self.pc.core.ch.pos, at)), TURN);
    }
}

/// The row `look` is of, or for one of the party a row like it: their file and
/// their size (`charTbl`).
fn row_of(w: &World, look: Likeness) -> Result<NpcRow> {
    let none = |what: &str, n: i32| Error::NotFound(format!("{what} {n}"));
    match look {
        Likeness::Row(n) => NpcRow::of(w.volume, usize::try_from(n).map_err(|_| none("npcTbl row", n))?),
        Likeness::Member(n) => {
            let who = usize::try_from(n).ok().and_then(|n| newgame::of(w.volume).chars.get(n));
            let base = &who.ok_or_else(|| none("charTbl row", n))?.base;
            let (height, width) = (base.height.to_bits(), base.width.to_bits());
            let file = base.ccsname.unwrap_or_default().to_string();
            Ok(NpcRow { height, width, file, clut: String::new(), ..NpcRow::of(w.volume, ANYONE as usize)? })
        }
    }
}

/// The looks of `row`: a player character's of the towns with what they carry,
/// a merchant's, or one of the party's with the weapon they have by now.
fn model(w: &World, tables: &pc::Tables, look: Likeness, row: &NpcRow) -> Result<PcModel> {
    if matches!(look, Likeness::Row(_)) && tables.ccs_names.contains(&row.stem()) {
        return pc::load_model(&w.archive, &mut pc::Files::new(), tables, row);
    }
    let mut body = Body::read(&w.archive, &row.stem(), TRALL)?;
    if let Likeness::Member(n) = look {
        body.equip(&w.archive, &w.combat.data.t, &w.carry.state.save, n);
    }
    Ok(PcModel { body: Shared::new(body), ccs_type: -1, weapons: Vec::new(), tex_swap: None })
}

/// Standing, walking and running for someone who has one clip for all three, as
/// the merchants and the story's characters do, since no event has them walk;
/// or whose table names one their file has not got (.hack//SIGN's on America's
/// Infection). The characters' files have the clips.
fn clips(body: &Body, stand: &str) -> Vec<String> {
    let has = |clip: &String| body.anim(clip).is_some();
    let of = |what: &str| stand.get(..STEM).map(|whose| format!("{whose}{what}")).filter(has);
    let still = Some(stand.to_string()).filter(has).or_else(|| ["nut4", "nut2"].into_iter().find_map(of));
    let still = still.unwrap_or_default();
    let walk = of("wal0").unwrap_or_else(|| still.clone());
    let run = of("run0").unwrap_or_else(|| walk.clone());
    vec![still, walk, run]
}

/// The clip at rest of someone who is not among the towns' player characters:
/// a merchant's, or a member's at ease in a town.
fn rest(look: Likeness, row: &NpcRow) -> Option<String> {
    match look {
        Likeness::Row(n) => {
            let town = merchant::TOWN_ROWS.iter().position(|rows| rows.contains(&(n as usize))).unwrap_or_default();
            merchant::anm_tbl(n, town as i32).map(|[rest, ..]| rest.to_string())
        }
        Likeness::Member(_) => Some(format!("ANM_{}nut2", row.stem().get(..4)?)),
    }
}

/// `person` of `rule`'s made at `at` and on the cast's list; the one of that
/// name before them gone.
fn enter(c: &mut dyn Cast, w: &mut World, rule: String, person: &put::Person, mut at: V4, whom: As) -> Result<()> {
    let (volume, scene, player) = (w.volume, w.carry.scene, w.player().pos());
    let npcs = c.npcs_mut().ok_or_else(|| Error::NotFound("a place for people".into()))?;
    let mut row = row_of(w, person.look)?;
    let core = w.area.core();
    let town = npcs.pcs_or(|| match scene.area {
        kind::TOWN => TownPcs::new(volume, scene.town, &core.file),
        area => TownPcs::outside(volume, area, scene.town),
    })?;
    let model = model(w, &town.tables, person.look, &row)?;
    let rest = rest(person.look, &row).filter(|_| model.ccs_type < 0);
    let hits = &mut w.area.core_mut().hits;
    npcs.drop_person(&rule, &person.who, hits);
    let id = (FIRST..).find(|&id| npcs.get(id.into()).is_none()).unwrap_or(FIRST);
    let (spot, solid, thing, shines) = match whom {
        As::Someone(_) => (false, None, None, Vec::new()),
        As::Spot { site, held } => {
            if !held {
                at[2] = hits.land(at, LAND_MASK);
            }
            (true, site.solid, site.thing.as_ref(), site.shines.clone())
        }
    };
    (row.id, row.flags, row.msg) = (id, if spot { EXAMINED } else { TYPE_PC }, 0);
    if spot {
        row.height = LOW.to_bits();
    }
    row.name.clone_from(&person.name);
    let town = npcs.pcs_mut().ok_or_else(|| Error::NotFound("the walking PCs' state".into()))?;
    // Their bodies' ids are apart from the town's own, who are counted.
    let placed = std::mem::replace(&mut town.placed, id as u32);
    let (hits, cc) = (&mut w.area.core_mut().hits, &mut w.carry.state.main.gens.cc);
    let made = RtownPc::place_as(town, &row, &model, Origin::Event, player, hits, cc);
    town.placed = placed;
    let mut pc = made?;
    let stand = rest.or_else(|| pc.anm_tbl.first().cloned()).unwrap_or_default();
    let lacks = |clip: &String| *clip == stand || model.body.anim(clip).is_none();
    if pc.anm_tbl.iter().all(lacks) || model.body.anim(&stand).is_none() {
        pc.anm_tbl = clips(&model.body, &stand);
    }
    pc.core.ch.pos = at;
    match whom {
        As::Someone(dirc) => pc.core.ch.dirc = dirc,
        As::Spot { .. } => {
            // The game hides one, their body too, as this begins at 0.
            (pc.ev_act_process, pc.transrate) = (1, 0);
            let turn = thing.and_then(|thing| thing.turn);
            pc.core.ch.dirc = turn.map_or_else(|| w.to_player(at), heading);
        }
    }
    if let Some(Solid::Round(solid)) = solid {
        let solid = ee::from_int(solid);
        (pc.core.ch.width, pc.core.ch.hit.radius) = (solid, solid);
    }
    let stands = thing.filter(|_| solid == Some(Solid::Shaped)).map(|thing| {
        let size = thing.size.unwrap_or(100);
        shape::stands(&Source::new(&w.archive, volume), &thing.model, size, [at, pc.core.ch.dirc], id as u32)
    });
    let stands = stands.transpose()?;
    pc.ev_act_num = match (spot, person.arrives) {
        (true, _) => HIDDEN,
        (false, true) => ARRIVES,
        (false, false) => STANDS,
    };
    let name = own_line(volume, &person.name);
    let put::Person { who, says, model, .. } = person.clone();
    let mut person = Box::new(Person { pc, name, rule, who, says, spot, model, thing: thing.cloned(), solid, shines });
    if spot {
        let hits = &mut w.area.core_mut().hits;
        off(&mut person, hits);
        // One hidden never takes the step that has the body follow.
        let hit = &mut person.pc.core.ch.hit;
        (hit.pos, hit.kind) = (at, CHEST);
        hits.set_hit_sw(hit, matches!(solid, Some(Solid::Round(_))));
        hits.own.extend(stands);
    }
    if spot && !person.name.is_empty() {
        person.pc.core.entry.entry_cmnd();
    }
    npcs.push(Npc::Person(person));
    Ok(())
}

impl World {
    /// `person` of `rule`'s put at `at`, looking at the player.
    pub(super) fn put_person(&mut self, rule: String, person: &put::Person, at: V4) -> bool {
        self.put_as(rule, person, at, As::Someone(self.to_player(at)))
    }

    fn put_as(&mut self, rule: String, person: &put::Person, at: V4, whom: As) -> bool {
        let who = person.who.clone();
        self.circle(&rule, &who, at, person.radius);
        let made = self.with_cast(|c, w| enter(c, w, rule, person, at, whom));
        made.inspect_err(|e| tracing::warn!("{who}, of look {:?}: {e}", person.look)).is_ok()
    }

    /// `site` of `rule`'s at `at`, or `held` there on the ground under it:
    /// with a name, on the command list.
    pub(super) fn put_site(&mut self, rule: String, site: &put::Site, at: V4, held: bool) -> bool {
        if site.name.is_empty() && site.solid.is_none() && site.thing.is_none() && site.shines.is_empty() {
            self.circle(&rule, &site.who, at, site.radius);
            if let Some(npcs) = self.cast.npcs_mut() {
                npcs.drop_person(&rule, &site.who, &mut self.area.core_mut().hits);
            }
            return true;
        }
        let put::Site { who, radius, name, says, .. } = site.clone();
        let nobody = put::Person { who, name, look: ANYONE.into(), says, radius, ..put::Person::default() };
        self.put_as(rule, &nobody, at, As::Spot { site, held })
    }

    fn circle(&mut self, rule: &str, who: &str, at: V4, radius: i32) {
        let rules = &mut self.carry.state.rules;
        rules.drop_circle(rule, who);
        if radius > 0 {
            let (by, who, at) = (rule.to_string(), who.to_string(), units(at));
            rules.draw_circle(Circle { by, who, at, radius, inside: false });
        }
    }

    /// The people here do what their rules have asked of them; those whose
    /// rule is off go.
    pub(super) fn rules_people(&mut self) {
        for s in self.carry.state.rules.take_sent() {
            let (act, to) = match s.errand {
                Errand::Walk(to) => (WALKS, Some(self.spot(to))),
                Errand::Run(to) => (RUNS, Some(self.spot(to))),
                Errand::Leave => (LEAVES, None),
            };
            if act == LEAVES {
                self.carry.state.rules.drop_circle(&s.by, &s.who);
            }
            let from = self.whereabouts(&s.by, &s.who);
            let to = to.zip(from).map(|(to, from)| self.beside(to, from));
            let p = self.cast.npcs_mut().and_then(|n| n.person_mut(&s.by, &s.who));
            let Some(p) = p.filter(|p| !p.spot || act == LEAVES) else {
                if act != LEAVES {
                    tracing::warn!("rule {}: {} cannot be sent anywhere", s.by, s.who);
                }
                continue;
            };
            p.act(act);
            p.pc.ev_next_pos = to.unwrap_or(p.pc.ev_next_pos);
        }
        let (bounds, player) = (self.bounds(), self.player().pos());
        let goes_round = self.area.core().hits.bounds.is_some();
        let Some(npcs) = self.cast.npcs_mut() else { return };
        for p in npcs.people_mut().filter(|p| !p.leaves() && !self.carry.state.rules.is_on(&p.rule)) {
            p.act(LEAVES);
        }
        // Over a field's edge they are on the player's side of it, as the
        // game keeps its own (P2WPos of W2PPos), and so is where they go.
        for p in npcs.people_mut() {
            let was = p.pc.core.ch.pos;
            if goes_round && w2p_pos(&bounds, player, was).1 {
                let at = fw2lw(&bounds, player, was);
                p.pc.core.ch.pos = at;
                for (to, (at, was)) in p.pc.ev_next_pos.iter_mut().zip(at.into_iter().zip(was)).take(2) {
                    *to = add(*to, sub(at, was));
                }
                // A spot takes no step that would have its body follow.
                if p.spot {
                    p.pc.core.ch.hit.pos = at;
                }
            }
        }
        // Nobody sees a spot go, by a light or otherwise.
        let gone: Vec<_> =
            npcs.people().filter(|p| p.spot && p.leaves()).map(|p| (p.rule.clone(), p.who.clone())).collect();
        for (rule, who) in gone {
            npcs.drop_person(&rule, &who, &mut self.area.core_mut().hits);
        }
    }

    /// Everyone and everything of a rule's own that is here.
    pub fn people(&self) -> impl Iterator<Item = &Person> {
        self.cast.npcs().into_iter().flat_map(Npcs::people)
    }

    /// The one `id` names, if they are a rule's.
    pub fn person(&self, id: i32) -> Option<&Person> {
        self.cast.npcs()?.person(id)
    }

    /// The one `id` names stops and turns to the player who speaks to them.
    pub fn person_attends(&mut self, id: i32) {
        let at = self.player().pos();
        let at = self.person(id).map_or(at, |p| self.beside(at, p.pc.core.ch.pos));
        if let Some(Npc::Person(p)) = self.cast.npcs_mut().and_then(|n| n.get_mut(id))
            && !p.spot
        {
            p.attend(at);
        }
    }
}

/// The `dirc` of a heading in degrees.
pub(super) fn heading(degrees: i32) -> V4 {
    let turn = (degrees as f32).to_radians();
    [0, 0, turn.sin().atan2(turn.cos()).to_bits(), ONE]
}

/// What of a person is in the way off the lists, as they go.
pub(crate) fn off(p: &mut Person, hits: &mut Hits) {
    hits.set_hit_sw(&mut p.pc.core.ch.hit, false);
    hits.own.retain(|own| own.id != p.pc.core.id() as u32);
}
