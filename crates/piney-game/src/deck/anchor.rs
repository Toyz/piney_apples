//! Presentation-only pairing. Particle slots are reused and the draw list
//! is depth sorted, so use serials from the simulation before either can
//! change. The status generators belong to the active ConditionEffect.
//! Unknown and spell particles are observed, never inferred from texture.
use super::Pivot;
use piney_effect::{
    Effects, Host,
    draw::{Camera, DrawRec},
};
use piney_fieldui::cursor_sample::{self, Group};
use piney_render::{AlphaTest, Cmd, Frame, Prim};
use std::{cell::RefCell, collections::HashMap};

#[derive(Clone, Copy, Default)]
pub(crate) struct Counts {
    pub bubble: [usize; 3],
    pub reflect: [usize; 3],
    pub pickup: [usize; 3],
    pub field_fx: [usize; 3],
    pub field_change: [usize; 3],
    pub paw: [usize; 3],
    pub smoke: [usize; 3],
    pub cloud: [usize; 3],
    pub mist: [usize; 3],
    pub trail: [usize; 8],
    pub unknown: [usize; 4],
    pub ring: [usize; 3],
    pub water: [usize; 3],
    pub circles: usize,
    pub status: [usize; 3],
    pub other: usize,
    pub skill_updates: usize,
    pub effect_draws: usize,
    pub spell_steps: usize,
    pub starts: usize,
    pub cursor: [usize; 3],
    pub hud: [[usize; 3]; 5],
    pub chat: [usize; 6],
    pub flares: [usize; 3],
    pub ambiguous: usize,
    pub micros: u64,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Flare,
    Smoke,
    Cloud([u32; 4]),
    Mist,
    Paw,
    Pickup,
    Status,
    Ring { owner: usize, pos: [u32; 4], status: i32, born: i16, random: u32, age: i16 },
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct Id {
    number: u32,
    generator: u32,
    kind: Kind,
}
impl Id {
    fn key(self) -> (Option<usize>, u32, u8) {
        (
            match self.kind {
                Kind::Ring { owner, .. } => Some(owner),
                _ => None,
            },
            self.number,
            match self.kind {
                Kind::Flare => 3,
                Kind::Cloud(_) => 1,
                Kind::Mist => 2,
                _ => 0,
            },
        )
    }
    fn follows(self, a: Self) -> bool {
        let mut expected = a;
        if let (Kind::Cloud(old), Kind::Cloud(new)) = (a.kind, self.kind) {
            if !(0..3).all(|k| (f32::from_bits(old[k]) - f32::from_bits(new[k])).abs() <= 128.) {
                return false;
            }
            expected.kind = self.kind;
        }
        if let Kind::Ring { age, .. } = &mut expected.kind {
            let Some(next) = age.checked_add(1) else { return false };
            *age = next;
        }
        self == expected
    }
}
struct Stamp {
    id: Id,
    layer: i16,
    file: usize,
    chunk: usize,
    prim: Prim,
}
#[derive(Default)]
struct Capture {
    bubbles: Vec<piney_fieldui::bubble_sample::Bubble>,
    sources: HashMap<Source, Option<(u16, u32)>>,
    ids: Vec<Option<Id>>,
    samples: Vec<Stamp>,
    cursor: Vec<Group>,
    counts: Counts,
}
// Compare stationary world effects only. Count requests before culling,
// separately from particles. Ambiguous duplicates never count as matches.
type Source = (&'static str, &'static str, [u32; 4], i16);
pub fn ambient(s: &piney_world::sprite::EffSprite) {
    CAP.with_borrow_mut(|slot| {
        let Some(c) = slot else { return };
        c.counts.field_fx[0] += 1;
        c.counts.field_fx[1] += usize::from(s.eff.starts_with("EFF_sflenz_"));
        c.counts.field_fx[2] += usize::from(s.eff == "EFF_o_spark_s0_");
        c.sources
            .entry((s.file, s.eff, s.pos, s.layer))
            .and_modify(|v| *v = None)
            .or_insert(Some((s.pattern, s.transparency)));
    });
}
thread_local! {static CAP:RefCell<Option<Capture>>=const{RefCell::new(None)};}
// Observe the actual generator slot before depth sorting loses its identity.
fn weather(number: usize, kind: Kind, generator: u32, layer: i16, prim: &Prim) {
    CAP.with_borrow_mut(|cap| {
        if let Some(c) = cap {
            let id = Id { number: number as u32, generator, kind };
            c.samples.push(Stamp { id, layer, file: 0, chunk: 0, prim: prim.clone() });
        }
    });
}
pub fn flare(slot: usize, s: &piney_world::sprite::EffSprite, p: &Prim) {
    weather(slot, Kind::Flare, u32::from(s.pattern), s.layer, p);
}
pub fn cloud(slot: usize, s: &piney_world::sprite::EffSprite, p: &Prim) {
    weather(slot, Kind::Cloud(s.pos), u32::from(s.pattern), s.layer, p);
}
fn mask(slot: usize, layer: i16, prim: &Prim) {
    weather(slot, Kind::Mist, 0, layer, prim);
}
pub fn circle() {
    CAP.with_borrow_mut(|c| {
        if let Some(c) = c {
            c.counts.circles += 1
        }
    });
}
pub fn spark(
    owner: usize,
    pos: [u32; 4],
    slot: usize,
    p: &piney_battle::enemy::entry::McPart,
    draw: &DrawRec,
    assets: &piney_effect::files::Assets,
    camera: &Camera,
) {
    CAP.with_borrow_mut(|c| {
        let Some(c) = c else { return };
        let DrawRec::Eff { eff, pat, layer } = draw else { return };
        let Some(gs) = eff.packet(assets, *pat, camera).and_then(|q| q.gs) else { return };
        let kind = Kind::Ring { owner, pos, status: p.status, born: p.mc_act_cnt, random: p.rnd, age: p.cnt };
        let id = Id { number: slot as u32, generator: 0, kind };
        let prim = gs.prim(&assets.files[eff.file].stem);
        c.samples.push(Stamp { id, layer: *layer, file: eff.file, chunk: eff.chunk, prim });
    });
}
pub fn spell(ran: bool) {
    CAP.with_borrow_mut(|v| {
        if let Some(c) = v {
            c.counts.skill_updates += 1;
            c.counts.spell_steps += usize::from(ran);
        }
    });
}
pub fn start() {
    CAP.with_borrow_mut(|v| {
        if let Some(c) = v {
            c.counts.starts += 1;
        }
    });
}

fn ability_row(condition: i32, row: usize) -> bool {
    matches!((condition, row), (20..=34, 212..=215) | (0..=18, 217..=221))
}

pub fn step<'a>(
    fx: &mut Effects,
    host: &mut dyn Host,
    conditions: impl Iterator<Item = (u32, &'a piney_effect::particle::ConditionEffect)>,
) {
    if !CAP.with_borrow(Option::is_some) {
        fx.step_particles(host);
        return;
    }
    let smoke = fx.particles.statics[0];
    let paw = fx.particles.statics[1];
    let mut other = [None; 4];
    // Row 94 is shared by foods, chests and other open effects. Keep
    // generation identity even when the spawning object has disappeared.
    let pickups: Vec<_> = fx
        .particles
        .gens
        .iter()
        .chain(&fx.particles.dead)
        .filter(|g| g.row == piney_effect::effect::heal::OPEN_BOX_ROW)
        .map(|g| g.sn)
        .collect();
    // Most overhead sprites come from the condition's five direct emitters.
    // Stat sparks use a separate controller. Require its exact generation,
    // character and polarity as well as an ability-specific generator row.
    let mut status = Vec::new();
    for (who, ep) in conditions {
        status.extend(ep.gene.into_iter().flatten());
        let Some(e) = ep.eff.and_then(|slot| fx.ctrl.effects.get(slot)) else { continue };
        if e.sn != ep.eff_sn || e.target != Some(who) || e.status == 0 || e.end_flag {
            continue;
        }
        for g in fx.particles.gens.iter().chain(&fx.particles.dead) {
            if matches!(g.sync_pos,Some(piney_effect::VecRef::CharPos(ch)) if ch==who) && ability_row(ep.now, g.row) {
                status.push(g.sn);
            }
        }
    }
    let mut ids = CAP.with_borrow_mut(|v| std::mem::take(&mut v.as_mut().unwrap().ids));
    ids.clear();
    fx.step_particles_observed(host, |idx, number, g| {
        let Some(generator) = g else { return };
        let kind = if Some(generator) == paw {
            Kind::Paw
        } else if Some(generator) == smoke {
            Kind::Smoke
        } else if pickups.contains(&generator) {
            Kind::Pickup
        } else if status.contains(&generator) {
            Kind::Status
        } else {
            if !other.contains(&Some(generator))
                && let Some(v) = other.iter_mut().find(|v| v.is_none())
            {
                *v = Some(generator);
            }
            return;
        };
        if ids.len() <= idx {
            ids.resize(idx + 1, None);
        }
        ids[idx] = Some(Id { number, generator, kind });
    });
    CAP.with_borrow_mut(|v| {
        let c = v.as_mut().unwrap();
        c.ids = ids;
        // Ages are source ticks, not redraws. The four generator rows are
        // a bounded sample for investigating unidentified battle sprites.
        for (slot, g) in c.counts.unknown.iter_mut().zip(other) {
            if let Some(id) = g
                && let Some(src) = fx.particles.gens.iter().chain(&fx.particles.dead).find(|x| x.sn == id)
            {
                *slot = src.row + 1;
            }
        }
        if smoke.is_some() {
            for p in fx.particles.slots.iter().filter(|p| p.tex_id >= 0 && p.gene == smoke) {
                let t = &mut c.counts.trail;
                t[4] += 1;
                t[5] = t[5].max(p.age.max(0) as usize);
                t[6] = t[6].max(p.life_time.max(0) as usize);
                t[7] += usize::from(p.fade_flag == 2);
            }
        }
    });
}
pub fn draw(fx: &Effects, layers: &mut piney_desktop::draw::layers::Layers, camera: &Camera) {
    CAP.with_borrow_mut(|v| {
        let Some(c) = v else {
            fx.draw_particles(layers, camera);
            return;
        };
        c.counts.effect_draws += fx.draws().len();
        for (i, d) in fx.particle_draws().iter().enumerate() {
            let DrawRec::Eff { eff, pat, layer } = d else {
                d.render(&fx.assets, layers, camera);
                continue;
            };
            let Some(packet) = eff.packet(&fx.assets, *pat, camera) else { continue };
            let Some(gs) = packet.gs else { continue };
            let prim = gs.prim(&fx.assets.files[eff.file].stem);
            if let Some(&Some(id)) = c.ids.get(i) {
                c.samples.push(Stamp { id, layer: *layer, file: eff.file, chunk: eff.chunk, prim: prim.clone() });
            } else {
                c.counts.other += 1;
            }
            layers.sorted(*layer, f32::from_bits(packet.key), Cmd::Prim(prim));
        }
    });
}
#[derive(Default)]
pub(super) struct Frames {
    old: Capture,
    new: Capture,
}
impl Frames {
    pub fn capture(&mut self, step: impl FnOnce() -> Frame) -> Frame {
        struct Guard;
        impl Drop for Guard {
            fn drop(&mut self) {
                CAP.set(None);
            }
        }
        let _guard = Guard;
        let mut next = std::mem::take(&mut self.old);
        next.ids.clear();
        next.sources.clear();
        next.samples.clear();
        next.counts = Counts::default();
        CAP.set(Some(next));
        let ((frame, cursor), bubbles, reasons) = piney_fieldui::bubble_sample::capture(|| {
            cursor_sample::capture(|| piney_world::deck_probe::with_masks(mask, step))
        });
        self.old = std::mem::replace(&mut self.new, CAP.take().unwrap_or_default());
        // Visibility changes include culling. They are not spawn/kill events.
        let visible = |c: &Capture| {
            c.samples
                .iter()
                .filter(|s| s.id.kind == Kind::Smoke)
                .map(|s| (s.id.number, s.id.generator))
                .collect::<std::collections::HashSet<_>>()
        };
        let prev = visible(&self.old);
        let next = visible(&self.new);
        self.new.counts.trail[0] = next.difference(&prev).count();
        self.new.counts.trail[1] = prev.difference(&next).count();
        self.new.cursor = cursor;
        self.new.counts.chat[..4].copy_from_slice(&reasons);
        self.new.counts.chat[4] = bubbles.iter().filter(|b| b.pieces.len() == 7).count();
        self.new.counts.chat[5] = bubbles.iter().filter(|b| b.upload.is_some()).count();
        self.new.bubbles = bubbles;
        for (key, value) in &self.new.sources {
            if let (Some((a, x)), Some(Some((b, y)))) = (value, self.old.sources.get(key)) {
                self.new.counts.field_change[0] += 1;
                self.new.counts.field_change[1] += usize::from(a != b);
                self.new.counts.field_change[2] += usize::from(x != y);
            }
        }
        super::widen_sprites(
            frame.width,
            self.new
                .samples
                .iter_mut()
                .map(|x| &mut x.prim)
                .chain(self.new.bubbles.iter_mut().flat_map(|b| b.pieces.iter_mut()))
                .chain(self.new.cursor.iter_mut().flat_map(|g| g.pieces.iter_mut())),
        );
        frame
    }
    pub fn counts(&self) -> Counts {
        self.new.counts
    }
    pub fn has_samples(&self) -> bool {
        !self.new.samples.is_empty() || !self.new.cursor.is_empty() || !self.new.bubbles.is_empty()
    }
    #[cfg(test)]
    pub fn apply(&self, frame: &mut Frame, mode: Pivot) -> Counts {
        self.sample(frame, mode, false)
    }
    #[cfg(test)]
    pub fn sample(&self, frame: &mut Frame, mode: Pivot, ripple: bool) -> Counts {
        self.sample_prism(frame, mode, ripple, false)
    }
    #[cfg(test)]
    pub fn sample_prism(&self, frame: &mut Frame, mode: Pivot, ripple: bool, prism: bool) -> Counts {
        self.sample_ember(frame, mode, ripple, prism, false)
    }
    #[cfg(test)]
    pub fn sample_ember(&self, frame: &mut Frame, mode: Pivot, ripple: bool, prism: bool, ember: bool) -> Counts {
        self.beacon(frame, mode, ripple, super::prism::Options { smooth: prism, ember, ..Default::default() })
    }
    pub fn beacon(&self, frame: &mut Frame, mode: Pivot, ripple: bool, opt: super::prism::Options) -> Counts {
        let (prism, ember) = (opt.smooth, opt.ember);
        let mut c = self.new.counts;
        if !self.has_samples() {
            return c;
        }
        let start = std::time::Instant::now();
        let show = mode == Pivot::Show;
        c.bubble =
            super::prism::bubbles(frame, &self.old.bubbles, &self.new.bubbles, show && prism && !opt.bubbles_off);
        cursor(frame, &self.old.cursor, &self.new.cursor, show && opt.hud, &mut c);
        // Only index commands once. Reject repeated origins conservatively.
        if !self.new.samples.is_empty() {
            let mut index = HashMap::new();
            for (i, cmd) in frame.cmds.iter().enumerate() {
                if let Cmd::Prim(p) = cmd
                    && let Some(k) = origin(p)
                {
                    index.entry(k).and_modify(|e| *e = None).or_insert(Some(i));
                }
            }
            let mut prev = HashMap::new();
            for a in &self.old.samples {
                prev.entry(a.id.key()).and_modify(|x| *x = None).or_insert(Some(a));
            }
            let mut freq = HashMap::new();
            for b in &self.new.samples {
                *freq.entry(b.id.key()).or_insert(0usize) += 1;
            }
            for b in &self.new.samples {
                let stats = match b.id.kind {
                    Kind::Flare => &mut c.flares,
                    Kind::Smoke => &mut c.smoke,
                    Kind::Cloud(_) => &mut c.cloud,
                    Kind::Mist => &mut c.mist,
                    Kind::Paw => &mut c.paw,
                    Kind::Pickup => &mut c.pickup,
                    Kind::Status => &mut c.status,
                    Kind::Ring { .. } => &mut c.ring,
                };
                stats[0] += 1;
                let Some(&Some(a)) = prev.get(&b.id.key()) else { continue };
                if freq[&b.id.key()] != 1
                    || !b.id.follows(a.id)
                    || a.layer != b.layer
                    || a.file != b.file
                    || a.chunk != b.chunk
                    || !(if b.id.kind == Kind::Mist {
                        mask_pair(&a.prim, &b.prim)
                    } else {
                        compatible(&a.prim, &b.prim)
                    })
                {
                    continue;
                }
                let Some(&Some(i)) = origin(&b.prim).and_then(|k| index.get(&k)) else {
                    c.ambiguous += 1;
                    continue;
                };
                let Cmd::Prim(p) = &mut frame.cmds[i] else { continue };
                if *p != b.prim {
                    c.ambiguous += 1;
                    continue;
                }
                stats[1] += 1;
                if b.id.kind == Kind::Smoke {
                    c.trail[2] +=
                        usize::from(a.prim.verts.iter().zip(&b.prim.verts).any(|(x, y)| x.x != y.x || x.y != y.y));
                    c.trail[3] +=
                        usize::from(a.prim.verts.iter().zip(&b.prim.verts).any(|(x, y)| x.rgba.0[3] != y.rgba.0[3]));
                }
                if b.id.kind == Kind::Flare && !opt.field {
                    continue;
                }
                if !ember && matches!(b.id.kind, Kind::Smoke | Kind::Cloud(_) | Kind::Mist) {
                    continue;
                }
                if show && (ripple || !matches!(b.id.kind, Kind::Ring { .. })) && (prism || b.id.kind != Kind::Pickup) {
                    // Keep the newest UV cell, color and blend. Pickup sparks and foot dust fade
                    // between samples. Status pulses still have their authored timing.
                    let fade =
                        matches!(b.id.kind, Kind::Paw | Kind::Pickup | Kind::Smoke | Kind::Cloud(_) | Kind::Mist);
                    for (v, u) in p.verts.iter_mut().zip(&a.prim.verts) {
                        v.x = v.x.midpoint(u.x);
                        v.y = v.y.midpoint(u.y);
                        v.z = v.z.midpoint(u.z);
                        if fade {
                            v.rgba.0[3] = v.rgba.0[3].midpoint(u.rgba.0[3]);
                        }
                    }
                    if fade
                        && let (AlphaTest::On { reference: x, .. }, AlphaTest::On { reference: y, .. }) =
                            (&mut p.state.alpha_test, &a.prim.state.alpha_test)
                    {
                        *x = (*x).midpoint(*y);
                    }
                    stats[2] += usize::from(*p != b.prim);
                }
            }
        }
        c.micros = start.elapsed().as_micros() as u64;
        c
    }
}
fn origin(p: &Prim) -> Option<(u32, u32, u32)> {
    p.verts.first().map(|v| (v.x.to_bits(), v.y.to_bits(), v.z))
}
// Smoke2d moves 20..39 pixels right and -10..9 vertically.
// Skip a wrap, disappearance, texture swap or a new bank of puffs.
fn mask_pair(a: &Prim, b: &Prim) -> bool {
    a.kind == piney_render::PrimKind::Sprite
        && b.kind == a.kind
        && a.state == b.state
        && a.verts.len() == 2
        && b.verts.len() == 2
        && a.verts.iter().zip(&b.verts).all(|(x, y)| {
            (19.5..=39.5).contains(&(y.x - x.x)) && (x.y - y.y).abs() <= 11. && x.rgba.0[3] != 0 && y.rgba.0[3] != 0
        })
}
fn compatible(a: &Prim, b: &Prim) -> bool {
    a.kind==b.kind && a.state.texture==b.state.texture && a.state.blend==b.state.blend
 && a.state.depth==b.state.depth && a.state.scissor==b.state.scissor
 && a.verts.len()==4 && b.verts.len()==4
 && a.verts.iter().zip(&b.verts).all(|(u,v)|(u.x-v.x).abs()<=80. && (u.y-v.y).abs()<=72.)
 // A sharp rotation can fold a quad in half. Prefer the current sprite.
 && (a.verts[1].x-a.verts[0].x)*(b.verts[1].x-b.verts[0].x)+(a.verts[1].y-a.verts[0].y)*(b.verts[1].y-b.verts[0].y)>0.
}
// Read the actual rendered point so the HUD's 6/7 vertical scale and
// widescreen margin are already included. The pulsing diamond rotates
// around its centre. The health bar's left side does not move with HP.
fn point(g: &Group) -> Option<(f32, f32)> {
    if matches!(g.kind, cursor_sample::Kind::Cursor | cursor_sample::Kind::Attack) {
        let v = &g.pieces.last()?.verts;
        if v.len() != 4 && v.len() != 2 {
            return None;
        }
        Some((v[0].x.midpoint(v.last()?.x), v[0].y.midpoint(v.last()?.y)))
    } else {
        let v = g.pieces.first()?.verts.first()?;
        Some((v.x, v.y))
    }
}
fn cursor(frame: &mut Frame, old: &[Group], new: &[Group], show: bool, c: &mut Counts) {
    let mut moves = Vec::new();
    for next in new {
        use cursor_sample::Kind as Hud;
        let bucket = match next.kind {
            Hud::Cursor => 0,
            Hud::Attack => 1,
            Hud::Health => 2,
            Hud::Broken => 3,
            Hud::Protect(_) => 4,
        };
        c.hud[bucket][0] += 1;
        c.cursor[0] += 1;
        let same = |a: &&Group| a.kind == next.kind && a.id == next.id;
        let mut past = old.iter().filter(same);
        let Some(prev) = past.next() else { continue };
        if next.id == 0 || past.next().is_some() || new.iter().filter(same).count() != 1 {
            continue;
        }
        let (Some((x, y)), Some((u, v))) = (point(next), point(prev)) else { continue };
        if !((u - x).abs() <= 80. && (v - y).abs() <= 72.) {
            continue;
        }
        let n = next.pieces.len();
        let mut groups = frame
            .cmds
            .windows(n)
            .enumerate()
            .filter(|(_, g)| g.iter().zip(&next.pieces).all(|(cmd, b)| matches!(cmd,Cmd::Prim(a) if a==b)));
        let Some((i, _)) = groups.next() else { continue };
        if groups.next().is_some() {
            continue;
        }
        // HP geometry always uses the actual remaining health. For the
        // pulsing reticle, also follow corners, scale and alpha. Do not
        // connect the end of one pulse to a new expansion.
        let pulse = matches!(next.kind, Hud::Cursor | Hud::Attack);
        let shape = next.kind != Hud::Health
            && prev.pieces.len() == n
            && prev.pieces.iter().zip(&next.pieces).all(|(a, b)| {
                a.kind == b.kind
                    && a.verts.len() == b.verts.len()
                    && a.verts.iter().zip(&b.verts).all(|(p, q)| {
                        p.u == q.u
                            && p.v == q.v
                            && ((p.x - q.x) - (u - x)).abs() <= 24.
                            && ((p.y - q.y) - (v - y)).abs() <= 24.
                            && (!pulse || p.rgba.0[3].abs_diff(q.rgba.0[3]) <= 40)
                    })
            });
        moves.push((i, i + n, (u - x) * 0.5, (v - y) * 0.5, bucket, prev, next, shape));
    }
    for &(i, end, dx, dy, bucket, prev, next, shape) in &moves {
        if moves.iter().filter(|&&(j, k, ..)| j < end && k > i).count() != 1 {
            continue;
        }
        c.cursor[1] += 1;
        c.hud[bucket][1] += 1;
        if !show {
            continue;
        }
        let mut changed = false;
        for (j, cmd) in frame.cmds[i..end].iter_mut().enumerate() {
            if let Cmd::Prim(p) = cmd {
                for (k, vert) in p.verts.iter_mut().enumerate() {
                    if shape {
                        let a = &prev.pieces[j].verts[k];
                        vert.x = vert.x.midpoint(a.x);
                        vert.y = vert.y.midpoint(a.y);
                        vert.rgba.0[3] = vert.rgba.0[3].midpoint(a.rgba.0[3]);
                    } else {
                        vert.x += dx;
                        vert.y += dy;
                    }
                }
                changed |= *p != next.pieces[j];
            }
        }
        c.cursor[2] += usize::from(changed);
        c.hud[bucket][2] += usize::from(changed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use piney_render::{Blend, DrawState, PrimKind, Vertex};
    #[test]
    fn separate_status_spark_families() {
        assert!(ability_row(20, 212));
        assert!(ability_row(18, 221));
        assert!(!ability_row(20, 216));
        assert!(!ability_row(20, 219));
        assert!(!ability_row(19, 215));
        assert!(!ability_row(0, 212));
    }
    fn quad(x: f32, a: u8) -> Prim {
        let verts = [(0., 0.), (8., 0.), (0., 8.), (8., 8.)]
            .into_iter()
            .map(|(dx, y)| {
                let mut v = Vertex { x: x + dx, y, u: x, z: 200, ..Default::default() };
                v.rgba.0 = [10, 20, 30, a];
                v
            })
            .collect();
        Prim { kind: PrimKind::Strip, gouraud: false, state: DrawState::sprite(Blend::MIX, None), verts }
    }
    fn stamp(x: f32, alpha: u8, number: u32, kind: Kind) -> Stamp {
        Stamp { id: Id { number, generator: 33, kind }, layer: 1, file: 1, chunk: 1, prim: quad(x, alpha) }
    }
    fn first(f: &Frame, i: usize) -> Vertex {
        let Cmd::Prim(p) = &f.cmds[i] else { unreachable!() };
        p.verts[0]
    }
    #[test]
    fn ember_separates_smoke_and_clouds_from_reused_slots() {
        let mut h = Frames::default();
        h.old.samples = vec![stamp(40., 32, 1, Kind::Smoke), stamp(72., 20, 1, Kind::Cloud([0; 4]))];
        h.new.samples = vec![stamp(48., 64, 1, Kind::Smoke), stamp(82., 20, 1, Kind::Cloud([2.0f32.to_bits(); 4]))];
        let mut f = Frame::new();
        f.cmds = h.new.samples.iter().map(|s| Cmd::Prim(s.prim.clone())).collect();
        let control = f.clone();
        let c = h.sample_ember(&mut f, Pivot::Show, true, true, false);
        assert_eq!(c.smoke, [1, 1, 0]);
        assert_eq!(f, control);
        let c = h.sample_ember(&mut f, Pivot::Show, true, true, true);
        assert_eq!(c.smoke, [1, 1, 1]);
        assert_eq!(c.cloud, [1, 1, 1]);
        assert_eq!(first(&f, 0).x, 44.);
        assert_eq!(first(&f, 0).rgba.0[3], 48);
        assert_eq!(first(&f, 1).x, 77.);
        h.old.samples[0].id.generator += 1;
        h.old.samples[1].id.kind = Kind::Cloud([9000.0f32.to_bits(); 4]);
        let mut f = control.clone();
        let c = h.sample_ember(&mut f, Pivot::Show, true, true, true);
        assert_eq!(c.smoke, [1, 0, 0]);
        assert_eq!(c.cloud, [1, 0, 0]);
        assert_eq!(f, control);
    }
    #[test]
    fn drifting_masks_reject_wraps_and_cuts() {
        let mask = |x, alpha| {
            let mut p = quad(x, alpha);
            p.kind = piney_render::PrimKind::Sprite;
            p.verts.truncate(2);
            p
        };
        assert!(mask_pair(&mask(1., 32), &mask(21., 32)));
        assert!(!mask_pair(&mask(504., 32), &mask(-4., 32)));
        assert!(!mask_pair(&mask(1., 32), &mask(21., 0)));
    }
    #[test]
    fn particles_pair_by_serial_even_after_sort_and_leave_a_cast_alone() {
        let mut h = Frames::default();
        h.old.samples = vec![stamp(40., 40, 1, Kind::Paw), stamp(16., 10, 2, Kind::Status)];
        h.new.samples = vec![stamp(20., 80, 2, Kind::Status), stamp(50., 60, 1, Kind::Paw)];
        let mut f = Frame::new();
        f.cmds = vec![Cmd::Prim(quad(50., 60)), Cmd::Prim(quad(22., 77)), Cmd::Prim(quad(20., 80))];
        let before = f.clone();
        assert_eq!(h.apply(&mut f, Pivot::Observe).paw, [1, 1, 0]);
        assert_eq!(f, before);
        let c = h.apply(&mut f, Pivot::Show);
        assert_eq!(c.status, [1, 1, 1]);
        assert_eq!(c.paw, [1, 1, 1]);
        assert_eq!((first(&f, 0).x, first(&f, 0).u, first(&f, 0).rgba.0[3]), (45., 50., 50));
        assert_eq!((first(&f, 2).x, first(&f, 2).rgba.0[3]), (18., 80));
        assert_eq!(f.cmds[1], before.cmds[1]);
        assert_eq!(h.new.samples[1].prim.verts[0].x, 50.);
    }
    #[test]
    fn reject_reused_ids_jumps_missing_and_duplicate_packets() {
        for mode in 0..6 {
            let mut h = Frames::default();
            h.old.samples.push(stamp(3., 20, 1, Kind::Paw));
            h.new.samples.push(stamp(8., 60, 1, Kind::Paw));
            let mut f = Frame::new();
            f.cmds.push(Cmd::Prim(quad(8., 60)));
            match mode {
                0 => h.old.samples[0].id.number += 1,
                1 => h.old.samples[0].id.generator += 1,
                2 => h.old.samples[0].prim = quad(150., 40),
                3 => f.cmds.clear(),
                4 => f.cmds.push(f.cmds[0].clone()),
                _ => h.old.samples.push(stamp(3., 40, 1, Kind::Paw)),
            }
            let before = f.clone();
            assert_eq!(h.apply(&mut f, Pivot::Show).paw[2], 0);
            assert_eq!(f, before);
        }
    }
    #[test]
    fn spark_requires_adjacent_age_and_same_portal() {
        let ring = |owner, age| Kind::Ring { owner, age, pos: [0; 4], status: 2, born: 4, random: 14 };
        for (owner, age, ok) in [(1, 3, true), (1, 1, false), (2, 3, false)] {
            let mut h = Frames::default();
            h.old.samples.push(stamp(4., 40, 2, ring(1, 2)));
            h.new.samples.push(stamp(8., 40, 2, ring(owner, age)));
            let mut f = Frame::new();
            f.cmds.push(Cmd::Prim(quad(8., 40)));
            assert_eq!(h.sample(&mut f, Pivot::Show, false).ring[2], 0);
            assert_eq!(h.sample(&mut f, Pivot::Show, true).ring[2], usize::from(ok));
        }
    }
    #[test]
    fn pickup_requires_a_continuing_particle_and_generator() {
        let mut h = Frames::default();
        h.old.samples.push(stamp(10., 40, 1, Kind::Pickup));
        h.new.samples.push(stamp(20., 80, 1, Kind::Pickup));
        let mut f = Frame::new();
        f.cmds.push(Cmd::Prim(quad(20., 80)));
        assert_eq!(h.sample_prism(&mut f, Pivot::Show, true, false).pickup, [1, 1, 0]);
        h.old.samples[0].id.generator += 1;
        assert_eq!(h.sample_prism(&mut f, Pivot::Show, true, true).pickup, [1, 0, 0]);
        h.old.samples[0].id.generator -= 1;
        assert_eq!(h.sample_prism(&mut f, Pivot::Show, true, true).pickup, [1, 1, 1]);
        assert_eq!(first(&f, 0).x, 15.);
        assert_eq!(first(&f, 0).rgba.0[3], 60);
    }
    #[test]
    fn attack_sprite_and_protect_follow_one_target_only() {
        use cursor_sample::Kind as Hud;
        for kind in [Hud::Attack, Hud::Cursor, Hud::Broken, Hud::Protect(2)] {
            let group = |id, x, alpha| {
                let mut p = quad(x, alpha);
                for v in &mut p.verts {
                    v.u = 0.;
                }
                if kind != Hud::Cursor {
                    p.verts.truncate(2);
                    p.kind = piney_render::PrimKind::Sprite;
                }
                Group { id, kind, pieces: vec![p] }
            };
            let b = group(7, 20., 80);
            let mut f = Frame::new();
            f.cmds.push(Cmd::Prim(b.pieces[0].clone()));
            let mut c = Counts::default();
            cursor(&mut f, &[group(8, 12., 60)], std::slice::from_ref(&b), true, &mut c);
            assert_eq!(first(&f, 0).x, 20.);
            cursor(&mut f, &[group(7, 12., 60)], std::slice::from_ref(&b), false, &mut c);
            assert_eq!(first(&f, 0).x, 20.);
            cursor(&mut f, &[group(7, 12., 60)], &[b], true, &mut c);
            assert_eq!(first(&f, 0).x, 16.);
            assert_eq!(first(&f, 0).rgba.0[3], 70);
        }
    }
    #[test]
    fn bar_moves_as_a_unit_even_when_hp_changes() {
        let group = |id, x| Group { id, kind: cursor_sample::Kind::Health, pieces: vec![quad(x, 64)] };
        let mut next = group(7, 12.);
        next.pieces.push(quad(16., 78));
        let mut f = Frame::new();
        f.cmds = next.pieces.iter().cloned().map(Cmd::Prim).collect();
        let mut c = Counts::default();
        cursor(&mut f, &[group(8, 4.)], std::slice::from_ref(&next), true, &mut c);
        assert_eq!(c.cursor, [1, 0, 0]);
        cursor(&mut f, &[group(7, 4.)], &[next], true, &mut c);
        assert_eq!(c.cursor, [2, 1, 1]);
        assert_eq!((first(&f, 0).x, first(&f, 1).x), (8., 12.));
    }
    #[test]
    fn wide_capture_tracks_margin_once() {
        let mut h = Frames::default();
        let mut draw = |x| {
            h.capture(|| {
                CAP.with_borrow_mut(|v| v.as_mut().unwrap().samples.push(stamp(x, 60, 2, Kind::Paw)));
                let mut f = Frame::new();
                f.cmds.push(Cmd::Prim(quad(x, 60)));
                f.widen(51);
                f
            })
        };
        draw(10.);
        let mut mid = draw(20.);
        assert_eq!(h.apply(&mut mid, Pivot::Show).paw, [1, 1, 1]);
        assert_eq!(first(&mid, 0).x, 66.);
        assert!(!CAP.with_borrow(Option::is_some));
    }
}
