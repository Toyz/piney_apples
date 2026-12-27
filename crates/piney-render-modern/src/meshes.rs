//! The files' meshes on the GPU: each sent once, on its first draw, and
//! drawn from there. Vertices the EE wrote over a mesh go with the frame,
//! or are kept too when the same ones are drawn again: a field's ground is
//! the same from its making to its end, a town's water another each frame.

use std::collections::HashMap;
use std::sync::Arc;

use piney_data::keyed::SharedSync;
use piney_data::model::{Kind, Mmat, Model};
use piney_render::assets::File;
use piney_render::buffer::Growing;
use piney_render::canvas::Written;
use piney_render::{Gpu, MmatDraw, ModelDraw, VertexEdits};

use crate::round::Sides;

/// `mesh.wgsl`'s Vertex. A skin's has no place of its own: `normal` is its
/// first influence, `rgba` how many.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Vertex {
    position: [f32; 3],
    normal: u32,
    rgba: u32,
    st: [u16; 2],
}

/// `mesh.wgsl`'s Influence.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Influence {
    position: [f32; 3],
    normal: u32,
    slot: u16,
    weight: u16,
}

/// `mesh.wgsl`'s flags.
pub mod flag {
    pub const BONE: u32 = 1;
    pub const SKIN: u32 = 2;
    pub const LIT: u32 = 4;
    pub const REJECT_OUTSIDE: u32 = 8;
    pub const COLOURED: u32 = 16;
    pub const WRITTEN: u32 = 32;
}

/// Set on a corner whose side to the triangle's next one may bend
/// ([`Sides::bent`]); no mesh has that many vertices.
pub const BENDS: u32 = 1 << 31;

/// Where a mesh is in the buffers.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub first_corner: u32,
    pub corners: u32,
    pub first_vertex: u32,
    pub first_influence: u32,
    /// Bone: the node every vertex follows.
    pub slot: u32,
    /// What kind it is, and [`flag::WRITTEN`] when its vertices are the
    /// frame's.
    pub flags: u32,
    /// A body's when rounder: [`Sides::length`] of its model.
    pub side: Option<f32>,
}

/// A mesh by the file read (which its entry holds, so no other is at that
/// address), the model and the mmat.
type Key = (usize, u32, u32);

/// A mesh the EE wrote over, while it is drawn.
struct Edited {
    edits: SharedSync<VertexEdits>,
    /// The frame it was last drawn in.
    last: u64,
    /// Where its vertices are kept, once drawn in two frames.
    kept: Option<u32>,
    vertices: u32,
}

/// Frames an edited mesh is kept after its last draw.
const EDITED_KEEP: u64 = 120;
/// Vertices no longer drawn before everything is sent again without them.
const WASTE: u32 = 1 << 16;

pub struct Meshes {
    pub corners: Growing,
    pub vertices: Growing,
    pub influences: Growing,
    /// None: nothing to draw.
    sent: HashMap<Key, (Arc<File>, Option<Place>)>,
    edited: HashMap<(usize, Key), Edited>,
    /// The kept vertices of edited meshes gone since.
    waste: u32,
    frame: u64,
    /// Bodies are sent to be drawn rounder.
    round: bool,
    /// The sides of the model whose mesh was sent last: a model's come one
    /// after another.
    sides: Option<((usize, u32), Sides)>,
}

impl Meshes {
    pub fn new(gpu: &Gpu) -> Meshes {
        let storage = |label| Growing::new(gpu, label, wgpu::BufferUsages::STORAGE);
        Meshes {
            corners: storage("mesh corners"),
            vertices: storage("mesh vertices"),
            influences: storage("mesh influences"),
            sent: HashMap::new(),
            edited: HashMap::new(),
            waste: 0,
            frame: 0,
            round: false,
            sides: None,
        }
    }

    /// Whether bodies are drawn rounder from here on.
    pub fn set_round(&mut self, on: bool) {
        if std::mem::replace(&mut self.round, on) != on {
            self.clear();
        }
    }

    pub fn round(&self) -> bool {
        self.round
    }

    /// Forget everything: other files are read from here on, or too much is
    /// held for nothing.
    pub fn clear(&mut self) {
        self.corners.clear();
        self.vertices.clear();
        self.influences.clear();
        self.sent.clear();
        self.edited.clear();
        self.sides = None;
        self.waste = 0;
    }

    /// A new frame: what was not drawn lately is let go.
    pub fn begin(&mut self) {
        self.frame += 1;
        let (now, waste) = (self.frame, &mut self.waste);
        self.edited.retain(|_, e| {
            // Water's are never drawn again: gone by the next frame.
            let keep = now - e.last <= if e.kept.is_some() { EDITED_KEEP } else { 1 };
            if !keep && e.kept.is_some() {
                *waste += e.vertices;
            }
            keep
        });
        if self.waste > WASTE {
            self.clear();
        }
    }

    /// Where the mesh `d` of `m` is, sent on its first draw; its vertices onto
    /// `frame` when they are this draw's own.
    pub fn place(
        &mut self,
        gpu: &Gpu,
        file: &Arc<File>,
        m: &ModelDraw,
        d: &MmatDraw,
        frame: &mut Vec<Vertex>,
    ) -> Option<Place> {
        let key = (Arc::as_ptr(file) as usize, m.finest(), d.index);
        if !self.sent.contains_key(&key) {
            let place = self.send(gpu, file, key);
            self.sent.insert(key, (file.clone(), place));
        }
        let place = self.sent[&key].1?;
        let own = |frame: &mut Vec<Vertex>, vertices: Vec<Vertex>| {
            let first_vertex = frame.len() as u32;
            frame.extend(vertices);
            Some(Place { first_vertex, flags: place.flags | flag::WRITTEN, ..place })
        };
        let edits = m.edits.as_ref().filter(|e| !(e.z.is_empty() && e.rgb.is_empty() && e.st.is_empty()));
        let (Some(edits), true) = (edits, m.morph.is_empty()) else {
            if m.morph.is_empty() {
                return Some(place);
            }
            return own(frame, written(file, m, d)?);
        };
        let edited = self.edited.entry((Arc::as_ptr(&edits.0) as usize, key));
        let e = edited.or_insert_with(|| Edited { edits: edits.clone(), last: self.frame, kept: None, vertices: 0 });
        debug_assert!(SharedSync::ptr_eq(&e.edits, edits));
        let again = e.last != self.frame;
        e.last = self.frame;
        if e.kept.is_none() {
            let vertices = written(file, m, d)?;
            if !again {
                return own(frame, vertices);
            }
            e.vertices = vertices.len() as u32;
            e.kept = Some(self.vertices.append(gpu, &vertices));
        }
        e.kept.map(|first_vertex| Place { first_vertex, ..place })
    }

    /// Send a mesh as the file has it; None where it draws nothing.
    fn send(&mut self, gpu: &Gpu, file: &File, (at, object, index): Key) -> Option<Place> {
        let model = file.models.get(&object)?;
        let mm = model.mmats.get(index as usize)?;
        if mm.kind == Kind::Shadow {
            return None;
        }
        let count = mm.vertex_count() as u32;
        let sides = self.round.then(|| self.sides((at, object), model));
        let bent = sides.and_then(|s| s.bent.get(index as usize)?.as_ref());
        let corner = |(t, corners): (usize, &[u32; 3])| {
            let bent = bent.map_or([false; 3], |b| b[t]);
            std::array::from_fn::<_, 3, _>(|k| corners[k] | if bent[k] { BENDS } else { 0 })
        };
        let whole = |(_, t): &(usize, &[u32; 3])| t.iter().all(|&i| i < count);
        let corners: Vec<u32> = mm.triangles.iter().enumerate().filter(whole).flat_map(corner).collect();
        if corners.is_empty() {
            return None;
        }
        let side = bent.and(sides).map(|s| s.length);
        let influences: Vec<Influence> = mm
            .skin
            .iter()
            .flatten()
            .map(|e| Influence {
                position: model.body_position(e.position).to_array(),
                normal: normal_word(e.normal),
                slot: e.slot.into(),
                weight: e.weight,
            })
            .collect();
        let flags = match mm.kind {
            Kind::Bone => flag::BONE,
            Kind::Skin => flag::SKIN,
            Kind::Rigid | Kind::Shadow => 0,
        } | if mm.colours.is_empty() { 0 } else { flag::COLOURED };
        Some(Place {
            first_corner: self.corners.append(gpu, &corners),
            corners: corners.len() as u32,
            first_vertex: self.vertices.append(gpu, &vertices(model, mm, &Written::default())),
            first_influence: self.influences.append(gpu, &influences),
            slot: mm.slot.unwrap_or(0),
            flags,
            side,
        })
    }

    fn sides(&mut self, of: (usize, u32), model: &Model) -> &Sides {
        let held = self.sides.take().filter(|(last, _)| *last == of);
        &self.sides.insert(held.unwrap_or_else(|| (of, Sides::of(model)))).1
    }

    /// The bytes it holds on the GPU.
    pub fn bytes(&self) -> u64 {
        self.corners.size() + self.vertices.size() + self.influences.size()
    }
}

/// The vertices of a mesh the EE wrote over.
fn written(file: &File, m: &ModelDraw, d: &MmatDraw) -> Option<Vec<Vertex>> {
    let model = file.models.get(&m.model)?;
    Some(vertices(model, model.mmats.get(d.index as usize)?, &Written::of(file, m, d)))
}

fn normal_word([x, y, z]: [i8; 3]) -> u32 {
    u32::from_le_bytes([x as u8, y as u8, z as u8, 0])
}

fn vertices(model: &Model, mm: &Mmat, written: &Written) -> Vec<Vertex> {
    let body = matches!(mm.kind, Kind::Bone | Kind::Skin);
    let uvs = written.uvs.as_ref().unwrap_or(&mm.uvs);
    // Decode_Mmat02 keeps a body's STs to 12 bits.
    let st = |i: usize| uvs.get(i).map_or([0; 2], |&st| if body { st.map(|c| c & 0xfff) } else { st });
    if mm.kind == Kind::Skin {
        let mut first = 0;
        let vertex = |(i, entries): (usize, &Vec<_>)| {
            let v = Vertex { position: [0.0; 3], normal: first, rgba: entries.len() as u32, st: st(i) };
            first += v.rgba;
            v
        };
        return mm.skin.iter().enumerate().map(vertex).collect();
    }
    let positions = written.positions.as_ref().unwrap_or(&mm.positions);
    let colours = written.colours.as_ref().unwrap_or(&mm.colours);
    let vertex = |(i, &p): (usize, &[i16; 3])| Vertex {
        position: if body { model.body_position(p) } else { model.position(p) }.to_array(),
        normal: mm.normals.get(i).map_or(0, |&n| normal_word(n)),
        rgba: u32::from_le_bytes(colours.get(i).copied().unwrap_or([0x80; 4])),
        st: st(i),
    };
    positions.iter().enumerate().map(vertex).collect()
}
