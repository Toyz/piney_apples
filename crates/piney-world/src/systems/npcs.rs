//! The entry control's NPC list (`g_entCtrl`'s fourth list, gcmn
//! entctrl.cpp) in every area: `entryNpc` (0x004317b0) appends, and
//! `ccThEntryCtrl` (priority 64, 0x00431970) walks it last, after the
//! enemies, circles and gimmicks, for as many as it held when its turn
//! began: with `objFlag`, `ccEntryObj::routine` then the class's `main`,
//! which draws; a `main` that gives up deletes it (`deleteNpc`, 0x00431860).
//! The class is the row's `entry.func` ([`Npc`]); what each asks of the
//! game goes out in list order as [`NpcEvent`]s.

use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::save::{SaveData, offset};
use piney_data::tables::sjis;
use piney_data::{Error, Result};
use piney_desktop::draw::layers::Layers;

use crate::camera::CamList;
use crate::chara::npc::{Core, EventClass, NpcRow};
use crate::ee::{F, V4};
use crate::event::talk;
use crate::grunty::{self, Grunty, GruntyEvent, RaceLink};
use crate::hit::Hits;
use crate::town::TownLights;
use crate::town::dog::{Dog, DogEvent};
use crate::town::merchant::{self, Merchant, SysopEvent};
use crate::town::pc::{self, PcEvent, RtownPc, TownPcs};
use crate::world::CharId;
use crate::world::cast::Own;
use crate::world::people::{self, Person};
use piney_battle::rand::Genrand;
use piney_event::host::NpcCommand;

/// The rest of the frame as an NPC's task sees it.
pub struct NpcCtx<'a> {
    /// Kite: `plw->pos` and `plw->dirc` after his task this frame.
    pub player: V4,
    pub player_dirc: V4,
    /// camera.cpp's list as each NPC finds it: `ccChar::Draw`'s fade and
    /// the view cone read the active camera at their call, a Grunty's
    /// `changeCamera` and `cameraSetPos/View(camID)` write it at theirs,
    /// so the NPCs after it in the list see the write.
    pub cams: &'a mut CamList,
    /// The area's collision mesh and character list.
    pub hits: &'a mut Hits,
    /// newlib's `rand()`.
    pub rand: &'a mut crate::Rand,
    /// The game's one `ccRand` (`Combat::cc`).
    pub cc: &'a mut Genrand,
    /// `saveData`: the Event NPC's and a SEARCH PC's `eventStatus`, a
    /// Grunty's growth record and the items it reads.
    pub save: &'a mut SaveData,
    /// From Mutation on, while the Flag Race runs in the town (0x005ff790).
    pub race: Option<RaceLink<'a>>,
}

/// One NPC: the class `npcTbl[row].entry.func` made (`ccEntryRtownMerchant`,
/// `ccEntryRtownPC`, `ccEntryDog`, `ccEntryChibiGuso`), or one a rule has
/// put here.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub enum Npc {
    Merchant(Box<Merchant>),
    Pc(Box<RtownPc>),
    Dog(Box<Dog>),
    Grunty(Box<Grunty>),
    Person(Box<Person>),
}

/// What an NPC's frame asked of the game, by class; a grown Grunty's line
/// (`pgChatTbl`) as its text.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum NpcEvent {
    Merchant(SysopEvent),
    Pc(PcEvent),
    Dog(DogEvent),
    Grunty(GruntyEvent),
    Line(Vec<u8>),
    /// The active camera after an NPC's camera write in its `main`: the
    /// 3D sounds after it in the frame are panned by it.
    Ear(piney_battle::camera::Ear),
}

impl Npc {
    pub fn core(&self) -> &Core {
        match self {
            Npc::Merchant(m) => &m.core,
            Npc::Pc(p) => &p.core,
            Npc::Dog(d) => &d.core,
            Npc::Grunty(g) => &g.core,
            Npc::Person(p) => &p.pc.core,
        }
    }

    pub fn core_mut(&mut self) -> &mut Core {
        match self {
            Npc::Merchant(m) => &mut m.core,
            Npc::Pc(p) => &mut p.core,
            Npc::Dog(d) => &mut d.core,
            Npc::Grunty(g) => &mut g.core,
            Npc::Person(p) => &mut p.pc.core,
        }
    }

    /// Its name in the port: the row its entry made it from
    /// ([`Core::id`]).
    pub fn id(&self) -> i32 {
        self.core().id()
    }

    /// On a command list (`ccEntryCmnd`): it can be targeted and spoken to.
    pub fn listed(&self) -> bool {
        self.core().entry.listed
    }

    /// `affectFunc` (`ccChar` +0x94) as `ccChar::EntryAffect` calls it with
    /// `cmd` and the menu's two values: the merchants' (`breederInfluence`
    /// and the rest), the walking PCs' `rTownNPCInfluence` (with their
    /// state `pcs`), the dogs' `dogAction`, a Grunty's (`dogAction`,
    /// `dogAction2`, `dogActionAdult`, which read `ccRand` and Kite's
    /// heading).
    fn affect(
        &mut self,
        cmd: i16,
        [a1, a2]: [i16; 2],
        pcs: Option<&mut TownPcs>,
        cc: &mut Genrand,
        kite_dirc: V4,
        cams: &mut CamList,
    ) {
        match self {
            Npc::Merchant(m) => m.influence(cmd),
            Npc::Pc(p) => {
                if let Some(t) = pcs {
                    p.influence(cmd, t);
                }
            }
            Npc::Dog(d) => d.action(cmd),
            Npc::Grunty(g) => g.affect(cmd, a1, a2, cc, kite_dirc, cams),
            Npc::Person(_) => {}
        }
    }

    /// What the talk shows once the menu opens: the message table
    /// (`base->msg`) and the line, when the class chooses one (a shop's
    /// greeting, a walking PC's first line).
    pub fn talk_line(&self) -> Option<(u32, i32)> {
        match self {
            Npc::Merchant(m) => m.talk_line(),
            Npc::Pc(p) => p.talk_line(),
            Npc::Dog(_) | Npc::Grunty(_) | Npc::Person(_) => None,
        }
    }

    /// An event's NPC instruction through the class's own event mode, with
    /// the marker it names (position, heading) and the character it faces:
    /// true when handled. The world does puts and instant turns itself
    /// when this declines.
    pub fn command(&mut self, c: &NpcCommand, marker: Option<(V4, F)>, target: Option<V4>) -> bool {
        match self {
            Npc::Merchant(m) => m.command(c, marker, target),
            Npc::Pc(p) => p.command(c, marker, target),
            Npc::Dog(_) | Npc::Grunty(_) | Npc::Person(_) => false,
        }
    }

    /// What its `main` drew this frame.
    fn draw(&self, layers: &mut Layers, to_screen: glam::Mat4, lights: &TownLights) {
        match self {
            Npc::Merchant(m) => m.draw(layers, to_screen, lights),
            Npc::Grunty(g) => g.draw(layers, to_screen, lights),
            Npc::Pc(_) | Npc::Dog(_) => self.core().ch.draw(layers, to_screen, lights),
            Npc::Person(p) => p.draw(layers, to_screen, lights),
        }
    }
}

/// The list, with what its classes share: the walking PCs' state
/// (`rtownnpc.cpp`'s globals) and the Grunties' tables.
#[derive(Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Npcs {
    list: Vec<Npc>,
    pcs: Option<TownPcs>,
    grunty_tables: Option<piney_data::keyed::Keyed<grunty::Tables>>,
    /// What the list's tasks asked since the last take, by NPC, in order.
    events: Vec<(i32, NpcEvent)>,
    /// Not the game's: what the Grunties among them have eaten, for the rules.
    meals: Vec<(i32, grunty::Meal)>,
}

/// What making a town's NPCs takes: the disc's files, the character list
/// they join, the town and where Kite stands.
pub struct NpcCast<'a> {
    pub archive: &'a Arc<Archive>,
    pub hits: &'a mut Hits,
    pub town: i32,
    pub player: V4,
}

impl Npcs {
    /// `entryNpc`: onto the list's end.
    pub fn push(&mut self, npc: Npc) {
        self.list.push(npc);
    }

    /// The list in its order.
    pub fn iter(&self) -> impl Iterator<Item = &Npc> {
        self.list.iter()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    /// The NPC named `id` ([`Npc::id`]).
    pub fn get(&self, id: i32) -> Option<&Npc> {
        self.list.iter().find(|n| n.id() == id)
    }

    pub fn get_mut(&mut self, id: i32) -> Option<&mut Npc> {
        self.list.iter_mut().find(|n| n.id() == id)
    }

    /// `ccEvent::GetNpc(code)` (INF main 0x001b2cc0, MUT 0x001c8150, OUT
    /// 0x001be6e0, QUA 0x001c5d60): the first on the list whose base type
    /// has bit 4 (the Administrator, for codes 29 and 158) or bit 3 (a
    /// PC), and whose base id (+0x0c) is `code`. No merchant, dog or Grunty
    /// is one.
    pub fn get_npc(&self, code: i32) -> Option<&Npc> {
        let i = self.find_npc(code)?;
        self.list.get(i)
    }

    pub fn get_npc_mut(&mut self, code: i32) -> Option<&mut Npc> {
        let i = self.find_npc(code)?;
        self.list.get_mut(i)
    }

    fn find_npc(&self, code: i32) -> Option<usize> {
        piney_battle::evparty::get_npc(self.list.iter().map(|n| (n.core().row.flags, n.core().code())), code)
    }

    /// The walking PCs' state, once made.
    pub fn pcs(&self) -> Option<&TownPcs> {
        self.pcs.as_ref()
    }

    pub fn pcs_mut(&mut self) -> Option<&mut TownPcs> {
        self.pcs.as_mut()
    }

    /// The walking PCs' state, made by `make` with the first PC.
    pub fn pcs_or(&mut self, make: impl FnOnce() -> Result<TownPcs>) -> Result<&mut TownPcs> {
        match self.pcs {
            Some(ref mut t) => Ok(t),
            None => Ok(self.pcs.insert(make()?)),
        }
    }

    pub fn set_grunty_tables(&mut self, t: piney_data::keyed::Keyed<grunty::Tables>) {
        self.grunty_tables = Some(t);
    }

    /// The merchants, the walking PCs, the dogs and the Grunties on the
    /// list, each in its order.
    pub fn merchants(&self) -> impl Iterator<Item = &Merchant> {
        self.list.iter().filter_map(|n| if let Npc::Merchant(m) = n { Some(m.as_ref()) } else { None })
    }

    pub fn walkers(&self) -> impl Iterator<Item = &RtownPc> {
        self.list.iter().filter_map(|n| if let Npc::Pc(p) = n { Some(p.as_ref()) } else { None })
    }

    pub fn dogs(&self) -> impl Iterator<Item = &Dog> {
        self.list.iter().filter_map(|n| if let Npc::Dog(d) = n { Some(d.as_ref()) } else { None })
    }

    pub fn grunties(&self) -> impl Iterator<Item = &Grunty> {
        self.list.iter().filter_map(|n| if let Npc::Grunty(g) = n { Some(g.as_ref()) } else { None })
    }

    /// The rules' people on the list.
    pub fn people(&self) -> impl Iterator<Item = &Person> {
        self.list.iter().filter_map(|n| if let Npc::Person(p) = n { Some(p.as_ref()) } else { None })
    }

    pub(crate) fn people_mut(&mut self) -> impl Iterator<Item = &mut Person> {
        self.list.iter_mut().filter_map(|n| if let Npc::Person(p) = n { Some(p.as_mut()) } else { None })
    }

    pub fn person(&self, id: i32) -> Option<&Person> {
        self.people().find(|p| p.pc.core.id() == id)
    }

    /// The one `rule` calls `who`.
    pub(crate) fn person_mut(&mut self, rule: &str, who: &str) -> Option<&mut Person> {
        self.people_mut().find(|p| p.rule == rule && p.who == who)
    }

    /// The one `rule` calls `who` off the list at once.
    pub(crate) fn drop_person(&mut self, rule: &str, who: &str, hits: &mut Hits) {
        if let Some(p) = self.person_mut(rule, who) {
            people::off(p, hits);
            let id = p.pc.core.id();
            self.list.retain(|n| n.id() != id);
        }
    }

    /// The PCs who walk about the town off the list at once, but not one an
    /// event has placed.
    pub(crate) fn drop_walkers(&mut self, hits: &mut Hits) {
        let mut shown = 0;
        self.list.retain_mut(|n| {
            let Npc::Pc(p) = n else { return true };
            let stays = p.think_mode != 0 || p.search;
            if !stays {
                hits.set_hit_sw(&mut p.core.ch.hit, false);
                shown += i32::from(p.core.entry.listed);
            }
            stays
        });
        if let Some(t) = self.pcs.as_mut() {
            t.shown -= shown;
        }
    }

    /// The Grunties of a rule's ranch off the list at once.
    pub(crate) fn drop_ranch(&mut self, hits: &mut Hits) {
        self.list.retain_mut(|n| {
            let Npc::Grunty(g) = n else { return true };
            if g.own.is_some() {
                hits.set_hit_sw(&mut g.core.ch.hit, false);
            }
            g.own.is_none()
        });
    }

    /// The meals since the last take, each with who had it.
    pub(crate) fn take_meals(&mut self) -> Vec<(i32, grunty::Meal)> {
        std::mem::take(&mut self.meals)
    }

    /// The Grunty named `id`.
    pub fn grunty(&self, id: i32) -> Option<&Grunty> {
        self.grunties().find(|g| g.core.id() == id)
    }

    pub fn grunty_mut(&mut self, id: i32) -> Option<&mut Grunty> {
        self.list.iter_mut().find_map(|n| match n {
            Npc::Grunty(g) if g.core.id() == id => Some(g.as_mut()),
            _ => None,
        })
    }

    /// An event's NPC (`ccEntryEventMng`'s types 3 and 4): row `row` made
    /// as its class (`ccSetRtownPC(code, -1)` or `ccSetMerchant(code)`) onto
    /// the list's end, then put at `at` (the marker's `pos` and `dirc`
    /// alone, +0x40 and +0x60, INF main 0x001b6960). A PC needs the walking
    /// PCs' state made.
    pub fn enter_event(
        &mut self,
        cx: &mut NpcCast,
        files: &mut pc::Files,
        row: &NpcRow,
        class: EventClass,
        cc: &mut Genrand,
        at: Option<(V4, V4)>,
    ) -> Result<()> {
        let NpcCast { archive, ref mut hits, town, player } = *cx;
        let mut npc = match class {
            EventClass::Pc => {
                let t = self.pcs.as_mut().ok_or_else(|| Error::NotFound("the walking PCs' state".into()))?;
                let model = pc::load_model(archive, files, &t.tables, row)?;
                Npc::Pc(Box::new(RtownPc::place(t, row, &model, -1, player, hits, cc)?))
            }
            EventClass::Merchant => {
                Npc::Merchant(Box::new(merchant::event_merchant(archive, row, hits, town, player, None)?))
            }
        };
        if let Some((pos, dirc)) = at {
            let ch = &mut npc.core_mut().ch;
            (ch.pos, ch.dirc) = (pos, dirc);
        }
        self.push(npc);
        Ok(())
    }

    /// `ccThEntryCtrl`'s turn at the list: each NPC with `objFlag`, for as
    /// many as the list held, its class's step (`routine`, then the
    /// vtable's `main`); a merchant whose `main` gives up is deleted there
    /// and then, its body off the character list. After each Grunty,
    /// `inuCheckNote` on the notes its anms passed, with `pgPtr` the last
    /// Grunty made.
    pub fn step(&mut self, ctx: &mut NpcCtx) {
        let status_on = ctx.save.u8(offset::EVENT_STATUS + merchant::EVENT_NPC_STATUS) != 0;
        let mut k = 0;
        for _ in 0..self.list.len() {
            // A deletion leaves the walk's next link null short of the count.
            let Some(npc) = self.list.get_mut(k) else { break };
            if !npc.core().entry.obj_flag {
                k += 1;
                continue;
            }
            let id = npc.id();
            let mut notes = Vec::new();
            let gone = match npc {
                Npc::Merchant(m) => {
                    m.status_on = status_on;
                    m.step(ctx);
                    self.events.extend(m.sysop_events.drain(..).map(|e| (id, NpcEvent::Merchant(e))));
                    m.gone
                }
                Npc::Pc(p) => {
                    if let Some(t) = self.pcs.as_mut() {
                        p.step(ctx, t);
                        self.events.extend(p.events.iter().map(|&e| (id, NpcEvent::Pc(e))));
                    }
                    false
                }
                Npc::Person(p) => {
                    if let Some(t) = self.pcs.as_mut() {
                        p.step(ctx, t);
                        self.events.extend(p.pc.events.iter().map(|&e| (id, NpcEvent::Pc(e))));
                    }
                    p.gone()
                }
                Npc::Dog(d) => {
                    d.step(ctx);
                    self.events.extend(d.events.iter().map(|&e| (id, NpcEvent::Dog(e))));
                    false
                }
                Npc::Grunty(g) => {
                    g.step(ctx);
                    notes = std::mem::take(&mut g.notes);
                    let events = std::mem::take(&mut g.events);
                    self.grunty_events(id, events);
                    false
                }
            };
            let pg = self.list.iter().rposition(|n| matches!(n, Npc::Grunty(_)));
            if let Some(p) = pg
                && matches!(self.list[k], Npc::Grunty(_))
                && let Npc::Grunty(g) = &mut self.list[p]
            {
                grunty::inu_check_note(&notes, g, p == k, ctx.rand);
                let (pid, events) = (g.core.id(), std::mem::take(&mut g.events));
                self.grunty_events(pid, events);
            }
            if gone {
                self.list.remove(k);
            } else {
                k += 1;
            }
        }
    }

    /// A Grunty's asks: its line as text, the camera after a write of its
    /// as an [`NpcEvent::Ear`], the debug line dropped, the rest out in
    /// order; Kite's place (only the fixed camera's affect puts him) back
    /// to the caller.
    fn grunty_events(&mut self, id: i32, events: Vec<GruntyEvent>) -> Option<(V4, F)> {
        let mut put = None;
        for e in events {
            match e {
                GruntyEvent::Player { pos, dirc_z } => put = Some((pos, dirc_z)),
                GruntyEvent::Ear(ear) => self.events.push((id, NpcEvent::Ear(ear))),
                GruntyEvent::Debug(_) => {}
                GruntyEvent::Fed(meal) => self.meals.push((id, meal)),
                GruntyEvent::Chat(k) => {
                    let text = self.grunty_tables.as_ref().and_then(|t| t.chat.get(k).cloned()).unwrap_or_default();
                    self.events.push((id, NpcEvent::Line(text)));
                }
                e => self.events.push((id, NpcEvent::Grunty(e))),
            }
        }
        put
    }

    /// `ccChar::EntryAffect(npc, plw, cmd, a1, a2, 0)` on the NPC named `id`
    /// ([`Npc::affect`]), its camera writes on `cams` at the call; what a
    /// Grunty asks is taken as from its frame, but for where it put Kite
    /// (`plw->pos` and `plw->dirc.z`), handed back.
    pub fn affect(
        &mut self,
        id: i32,
        cmd: i16,
        args: [i16; 2],
        cc: &mut Genrand,
        kite_dirc: V4,
        cams: &mut CamList,
    ) -> Option<(V4, F)> {
        let i = self.list.iter().position(|n| n.id() == id)?;
        let npc = &mut self.list[i];
        npc.affect(cmd, args, self.pcs.as_mut(), cc, kite_dirc, cams);
        let Npc::Grunty(g) = npc else { return None };
        let events = std::mem::take(&mut g.events);
        self.grunty_events(id, events)
    }

    /// What the list asked since the last take, by NPC, in order.
    pub fn take_events(&mut self) -> Vec<(i32, NpcEvent)> {
        std::mem::take(&mut self.events)
    }

    /// Each one's draw in list order, as its `main` left it.
    pub fn draw(&self, layers: &mut Layers, to_screen: glam::Mat4, lights: &TownLights) {
        for n in &self.list {
            use piney_desktop::draw::shadow::sample::{Owner, scope};
            let _owner = scope(Some(Owner::Npc(n.id())));
            n.draw(layers, to_screen, lights);
        }
    }

    /// `ccSortCmnd`'s candidates of the list: those on the command list, at
    /// their posP as their last frame left it. They come after the battle's
    /// lists, where the game has them on `objList` in the order each was
    /// listed; `ccSortCmnd` places each before the first farther one, so
    /// only an exact tie of distance could tell.
    pub fn cmnds(&self, out: &mut Vec<talk::Cmnd>) {
        out.extend(self.list.iter().filter(|n| n.listed()).map(|n| {
            let c = n.core();
            talk::Cmnd::new(CharId::Npc(n.id()), c.row.flags, c.ch.width, c.ch.pos_p)
        }));
    }

    /// The NPC named `id` as the world reads its `ccChar`: its place, its
    /// base's height, type flags and name (a Grunty's as it has grown), as
    /// the disc's texts are written.
    pub fn own(&self, id: i32) -> Option<Own> {
        let n = self.get(id)?;
        let c = n.core();
        Some(Own {
            pos: c.ch.pos,
            height: c.ch.height,
            flags: c.row.flags,
            name: Some(match n {
                Npc::Person(p) => p.name.clone(),
                _ => sjis::encode(&c.row.name),
            }),
            listed: n.listed(),
        })
    }

    /// Each one's name in list order (the menus' reads of each
    /// `entParam.id`).
    pub fn ids(&self) -> Vec<i32> {
        self.list.iter().map(Npc::id).collect()
    }
}
