//! Optional transient copies of the pre-clip field shadow volumes. Re-run
//! the ordinary volume builder against a private copy of the VU state.
//! No changes to the saved draw environment or serialized frame format.
use super::{Cast, Cmd, Setup, ShadowPacket, ShadowPass, Vu1Carry};
use piney_render::Frame;
use std::cell::RefCell;

// A field entry slot can be recycled. Match the row and exact source
// position as well. The common mesh alone cannot distinguish nearby boxes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Enemy(usize, i32, bool),
    Npc(i32),
    Object(usize, i32, [u32; 4]),
    Party(usize, i32),
}
impl Owner {
    fn bucket(self) -> usize {
        match self {
            Self::Enemy(_, _, false) => 0,
            Self::Enemy(_, _, true) => 1,
            Self::Npc(_) => 2,
            Self::Object(..) => 3,
            Self::Party(..) => 4,
        }
    }
}
thread_local! {
    pub(super) static OWNER: std::cell::Cell<Option<Owner>> = const {std::cell::Cell::new(None)};
}
/// Never persist IDs in saves. Restore the enclosing owner on every exit.
#[must_use]
pub struct Scope(Option<Owner>);
impl Drop for Scope {
    fn drop(&mut self) {
        OWNER.set(self.0)
    }
}
pub fn scope(id: Option<Owner>) -> Scope {
    Scope(OWNER.replace(id))
}

pub type Chest = (u32, i32, [u32; 4]);
thread_local! {
    pub(super) static CHEST: std::cell::Cell<Option<Chest>> = const { std::cell::Cell::new(None) };
}
pub fn with_chest(id: Chest, draw: impl FnOnce()) {
    struct Restore(Option<Chest>);
    impl Drop for Restore {
        fn drop(&mut self) {
            CHEST.set(self.0);
        }
    }
    let _restore = Restore(CHEST.replace(Some(id)));
    draw();
}

struct Source {
    packet: ShadowPacket,
    carry: Vu1Carry,
    add: u64,
    output: ShadowPass,
}

thread_local! {
    static CAPTURE: RefCell<Option<Vec<Source>>> = const { RefCell::new(None) };
}

pub(super) fn take(packet: &mut ShadowPacket, rect: [f32; 4], carry: &mut Vu1Carry, add: u64) -> Option<ShadowPass> {
    let snapshot = CAPTURE
        .with_borrow(|slot| (slot.is_some() && !packet.groups.is_empty()).then(|| (packet.clone(), carry.clone())));
    let output = packet.take(rect, carry, add)?;
    if let Some((packet, carry)) = snapshot {
        CAPTURE.with_borrow_mut(|slot| {
            if let Some(batch) = slot {
                batch.push(Source { packet, carry, add, output: output.clone() });
            }
        });
    }
    Some(output)
}

#[derive(Default)]
pub struct History {
    old: Vec<Source>,
    new: Vec<Source>,
}

#[derive(Default, Clone, Copy)]
pub struct Stats {
    pub casts: usize,
    /// Live foes, dying foes, NPCs, objects, party, untagged. Each row
    /// records total, missing/duplicate, alpha mismatch, unsafe, static, rebuilt.
    pub owners: [[usize; 6]; 6],
    pub boxes: [usize; 3],
    pub rebuilt: usize,
    pub unchanged: usize,
    pub ambiguous: usize,
    pub rejected: usize,
    pub changed_passes: usize,
    pub unpaired: usize,
}

fn unique<T>(mut iter: impl Iterator<Item = T>) -> Option<T> {
    let result = iter.next()?;
    iter.next().is_none().then_some(result)
}

fn setup(a: &Setup, b: &Setup) -> Option<Setup> {
    if a.guard != b.guard || a.scissor != b.scissor || a.offset != b.offset || a.blends != b.blends || a.near != b.near
    {
        return None;
    }
    let matrix = |s: &Setup| glam::DMat4::from_cols_array_2d(&s.m.map(|c| c.map(|u| f64::from(f32::from_bits(u)))));
    let (p, q) = (matrix(a), matrix(b));
    let (x, y) = (p.w_axis, q.w_axis);
    // Buffer coordinates before quantisation. Avoid eye crossings, abrupt
    // changes in depth and large projected jumps.
    if x.w <= 0.001
        || y.w <= 0.001
        || (x.w - y.w).abs() > 0.45 * x.w.max(y.w)
        || (x.truncate().truncate() / x.w).distance(y.truncate().truncate() / y.w) > 64.
    {
        return None;
    }
    let mid = p * 0.5 + q * 0.5;
    let (d, e, f) = (p.determinant(), q.determinant(), mid.determinant());
    if ![d, e, f].iter().all(|n| n.is_finite() && *n != 0.)
        || d.signum() != e.signum()
        || f.signum() != e.signum()
        || f.abs() < 0.6 * d.abs().max(e.abs())
    {
        return None;
    }
    let mix = |a: [u32; 4], b: [u32; 4]| {
        let v = glam::Vec4::from_array(a.map(f32::from_bits));
        let w = glam::Vec4::from_array(b.map(f32::from_bits));
        let m = v * 0.5 + w * 0.5;
        (m.is_finite() && v.dot(w) >= 0.).then(|| m.to_array().map(f32::to_bits))
    };
    Some(Setup {
        m: mid.as_mat4().to_cols_array_2d().map(|c| c.map(f32::to_bits)),
        light: mix(a.light, b.light)?,
        stretch: mix(a.stretch, b.stretch)?,
        ..*b
    })
}

pub(super) fn single<'a>(
    packet: &'a ShadowPacket,
    target: &Cast,
    ripple: bool,
    owners: bool,
) -> Option<(u8, &'a Cast)> {
    unique(packet.groups.iter().flat_map(|g| g.casts.iter().map(move |c| (g.alpha, c))).filter(|(_, c)| {
        c.mesh.key() == target.mesh.key()
            && (!ripple || c.chest == target.chest)
            && (!owners || c.owner == target.owner)
    }))
}

impl History {
    pub fn capture(&mut self, step: impl FnOnce() -> Frame) -> Frame {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                CAPTURE.set(None);
            }
        }
        let _reset = Reset;
        self.old.clear();
        CAPTURE.set(Some(std::mem::take(&mut self.old)));
        let frame = step();
        self.old = std::mem::replace(&mut self.new, CAPTURE.take().unwrap_or_default());
        // Session widens the finished frame after packet capture. Match its
        // horizontal shift exactly, without stretching the shadow buffer.
        let margin = f32::from(frame.width.saturating_sub(piney_render::SCREEN_WIDTH) / 2);
        if margin > 0. {
            for s in &mut self.new {
                s.output.rect[0] += margin;
                s.output.rect[2] += margin;
            }
        }
        frame
    }

    /// Only replace a pass when both source packets can be tied to the
    /// actual render commands, even if the layer order changed.
    #[cfg(test)]
    pub fn apply(&self, old: &Frame, mid: &mut Frame) -> Stats {
        self.sample(old, mid, false)
    }
    pub fn sample(&self, old: &Frame, mid: &mut Frame, ripple: bool) -> Stats {
        self.ember(old, mid, ripple, false)
    }
    pub fn ember(&self, old: &Frame, mid: &mut Frame, ripple: bool, owners: bool) -> Stats {
        let mut stats = Stats::default();
        for cmd in &mut mid.cmds {
            let Cmd::Shadow(out) = cmd else { continue };
            let Some(b) = unique(self.new.iter().filter(|s| s.output == **out)) else {
                stats.unpaired += 1;
                continue;
            };
            let Some(a) = unique(self.old.iter().filter(|s| {
                s.packet.layer == b.packet.layer
                    && s.packet.mode == b.packet.mode
                    && s.output.width == out.width
                    && s.output.height == out.height
                    && s.output.darkness == out.darkness
                    && s.output.rect == out.rect
                    && s.output.taps == out.taps
                    && s.add == b.add
                    && old.cmds.iter().any(|c| matches!(c, Cmd::Shadow(p) if **p==s.output))
            })) else {
                stats.unpaired += 1;
                continue;
            };
            let mut packet = b.packet.clone();
            let before = stats.rebuilt;
            for group in &mut packet.groups {
                for cast in &mut group.casts {
                    stats.casts += 1;
                    let row = &mut stats.owners[cast.owner.map_or(5, Owner::bucket)];
                    row[0] += 1;
                    let chest = usize::from(cast.chest.is_some());
                    stats.boxes[0] += chest;
                    let Some((alpha, last)) = single(&a.packet, cast, ripple, owners)
                        .filter(|_| single(&b.packet, cast, ripple, owners).is_some())
                    else {
                        row[1] += 1;
                        stats.ambiguous += 1;
                        continue;
                    };
                    stats.boxes[1] += chest;
                    if alpha != group.alpha {
                        row[2] += 1;
                        stats.rejected += 1;
                        continue;
                    }
                    if last.setup == cast.setup {
                        row[4] += 1;
                        stats.unchanged += 1;
                        continue;
                    }
                    if let Some(m) = setup(&last.setup, &cast.setup) {
                        cast.setup = m;
                        row[5] += 1;
                        stats.rebuilt += 1;
                        stats.boxes[2] += chest;
                    } else {
                        row[3] += 1;
                        stats.rejected += 1;
                    }
                }
            }
            if stats.rebuilt > before
                && let Some(pass) = packet.take(out.rect, &mut b.carry.clone(), b.add)
                && pass != **out
            {
                **out = pass;
                stats.changed_passes += 1;
            }
        }
        stats
    }
}
