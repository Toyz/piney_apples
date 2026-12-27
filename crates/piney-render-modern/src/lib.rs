//! Draws [`piney_render::Frame`]s as `piney-render-classic` does, its picture
//! the same to within the GPU's own rounding, but with the meshes kept on the
//! GPU and VU1's programs run there ([`meshes`], `mesh.wgsl`): a frame sends
//! its models' matrices, lights and fog, not their vertices. The EE's own
//! primitives go as the EE sent them (`prim.wgsl`). What is not geometry is
//! the shared [`Canvas`]'s. Two things it draws its own way: the full model
//! where the game drew a light copy ([`ModelDraw::finest`]), and, when asked,
//! rounder characters ([`round`]).
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod meshes;
pub mod round;

use std::sync::Arc;

use glam::Mat4;
use piney_data::archive::Archive;
use piney_render::buffer::Growing;
use piney_render::canvas::pixel::{Carried, PipeKey, Stage};
use piney_render::canvas::{Call, Canvas, Shape, Step};
use piney_render::{Assets, DepthFog, Frame, Gpu, GpuError, Lights, Memory, ModelDraw, PrimKind, Renderer};

use meshes::{Meshes, Place, Vertex, flag};

/// `prim.wgsl`'s Vertex.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PrimVertex {
    at: [f32; 2],
    z: u32,
    uv: [f32; 2],
    rgba: [u8; 4],
}

/// `prim.wgsl`'s Prim.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PrimRecord {
    first: u32,
    kind: u32,
    gouraud: u32,
    params: u32,
    fog: u32,
    region: u32,
    tex_size: [f32; 2],
}

/// `mesh.wgsl`'s Object.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Object {
    dirs: [[f32; 4]; 3],
    colours: [[f32; 4]; 3],
    ambient: [f32; 4],
    depth_fog: [f32; 4],
}

impl Object {
    fn new(lights: Option<&Lights>, fog: Option<&DepthFog>) -> Object {
        let wide = |[x, y, z]: [f32; 3]| [x, y, z, 0.0];
        Object {
            dirs: lights.map_or_else(Default::default, |l| l.dirs.map(wide)),
            colours: lights.map_or_else(Default::default, |l| l.colours.map(wide)),
            ambient: lights.map_or_else(Default::default, |l| wide(l.ambient)),
            depth_fog: fog.map_or_else(Default::default, |f| [f.a, f.b, f.min, f.max]),
        }
    }
}

/// `mesh.wgsl`'s Mesh.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct MeshRecord {
    first_corner: u32,
    first_vertex: u32,
    first_influence: u32,
    matrices: u32,
    nodes: u32,
    slot: u32,
    object: u32,
    flags: u32,
    params: u32,
    fog: u32,
    region: u32,
    alpha: f32,
    uv_row: [f32; 2],
    div_z: f32,
    /// Pieces a side of its triangles is drawn in, 1 the game's own.
    pieces: u32,
}

/// What one frame draws from, gathered on the CPU and sent at once.
#[derive(Default)]
struct Gathered<'a> {
    prim_vertices: Vec<PrimVertex>,
    prims: Vec<PrimRecord>,
    matrices: Vec<Mat4>,
    objects: Vec<Object>,
    meshes: Vec<MeshRecord>,
    written: Vec<Vertex>,
    /// The model whose object was gathered last, and where its matrices
    /// begin: a model's meshes come one after another.
    model: Option<(&'a ModelDraw, u32)>,
    /// The picture's pixels to one of the frame's.
    scale: f32,
}

/// The most pieces a side is drawn in.
const MOST_PIECES: u32 = 5;
/// n pieces do for a side of n * n times this. A bent side leaves its chord by
/// about a tenth of its length, and n pieces of it leave the curve by the
/// n * n-th part of that: half a pixel.
const PIECE_PIXELS: f32 = 5.0;

/// In how many pieces the sides of a body are drawn, `side` long in the
/// middle in the units `to_screen` takes to `scale` times the frame's pixels.
/// By the model's own place, so that all its meshes agree.
fn pieces(to_screen: &Mat4, side: f32, scale: f32) -> u32 {
    // One whose middle is behind the camera has a part in front at the most.
    let depth = to_screen.w_axis.w.abs();
    let pixels = to_screen.row(0).truncate().length() / depth * side * scale;
    ((pixels / PIECE_PIXELS).sqrt().ceil() as u32).clamp(1, MOST_PIECES)
}

/// A draw's place among the frame's [`PrimRecord`]s or [`MeshRecord`]s.
enum Geometry {
    Prim { record: u32, vertices: u32 },
    Mesh { record: u32, vertices: u32 },
}

impl<'a> Gathered<'a> {
    fn prim(&mut self, p: &piney_render::Prim, size: Option<(u32, u32)>, carried: Carried) -> Geometry {
        let n = p.verts.len() as u32;
        let vertices = match p.kind {
            PrimKind::Sprite => n / 2 * 6,
            PrimKind::Triangles => n / 3 * 3,
            PrimKind::Strip | PrimKind::Fan => n.saturating_sub(2) * 3,
        };
        let (width, height) = size.unwrap_or((1, 1));
        self.prims.push(PrimRecord {
            first: self.prim_vertices.len() as u32,
            kind: p.kind as u32,
            gouraud: p.gouraud.into(),
            params: carried.params.0,
            fog: carried.fog,
            region: carried.region,
            tex_size: [width as f32, height as f32],
        });
        let sent = |v: &piney_render::Vertex| PrimVertex { at: [v.x, v.y], z: v.z, uv: [v.u, v.v], rgba: v.rgba.0 };
        self.prim_vertices.extend(p.verts.iter().map(sent));
        Geometry::Prim { record: self.prims.len() as u32 - 1, vertices }
    }

    /// Where `m`'s matrices begin: to the screen, its nodes', and for a lit
    /// body the nodes' turning a normal into the object's space, where the
    /// lights are (`mc03m`), the last of those for a node it does not carry.
    fn object(&mut self, m: &'a ModelDraw) -> u32 {
        if let Some((_, at)) = self.model.filter(|(last, _)| std::ptr::eq(*last, m)) {
            return at;
        }
        let at = self.matrices.len() as u32;
        let to_screen = Mat4::from_cols_array_2d(&m.to_screen);
        self.matrices.push(to_screen);
        self.matrices.extend(m.nodes.iter().map(Mat4::from_cols_array_2d));
        if m.lights.is_some() {
            let to_object = to_screen.inverse();
            self.matrices.extend(m.nodes.iter().map(|n| to_object * Mat4::from_cols_array_2d(n)));
            self.matrices.push(Mat4::IDENTITY);
        }
        self.objects.push(Object::new(m.lights.as_ref(), m.depth_fog.as_ref().filter(|_| m.fog.is_none())));
        self.model = Some((m, at));
        at
    }

    fn mesh(&mut self, m: &'a ModelDraw, d: &piney_render::MmatDraw, place: Place, carried: Carried) -> Geometry {
        let matrices = self.object(m);
        let lit = if m.lights.is_some() { flag::LIT } else { 0 };
        let reject = if m.reject_outside { flag::REJECT_OUTSIDE } else { 0 };
        let round = place.side.filter(|_| m.lights.is_some());
        let pieces = round.map_or(1, |side| pieces(&self.matrices[matrices as usize], side, self.scale));
        self.meshes.push(MeshRecord {
            first_corner: place.first_corner,
            first_vertex: place.first_vertex,
            first_influence: place.first_influence,
            matrices,
            nodes: m.nodes.len() as u32,
            slot: place.slot,
            object: self.objects.len() as u32 - 1,
            flags: place.flags | lit | reject,
            params: carried.params.0,
            fog: carried.fog,
            region: carried.region,
            alpha: d.alpha,
            uv_row: std::array::from_fn(|i| (f32::from(d.uv_row[i]) + if d.uv_half[i] { 0.5 } else { 0. }) / 256.0),
            div_z: m.div_z,
            pieces,
        });
        Geometry::Mesh { record: self.meshes.len() as u32 - 1, vertices: place.corners * pieces * pieces }
    }
}

/// A vertex stage, what it reads besides its texture, and the bind group of
/// that, made again when one of the buffers is another.
struct Reader {
    stage: Stage,
    layout: wgpu::BindGroupLayout,
    bound: Option<(Vec<wgpu::Buffer>, wgpu::BindGroup)>,
}

impl Reader {
    /// `source` reads the screen and `storages` storage buffers after it.
    fn new(canvas: &Canvas, label: &'static str, source: &str, storages: u32) -> Reader {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let storage = wgpu::BufferBindingType::Storage { read_only: true };
        let entries: Vec<_> = std::iter::once(entry(0, wgpu::BufferBindingType::Uniform))
            .chain((1..=storages).map(|n| entry(n, storage)))
            .collect();
        let layout = canvas
            .gpu()
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries: &entries });
        let source = format!("{}\n{source}", include_str!("screen.wgsl"));
        let groups = [Some(canvas.textures().layout()), Some(&layout)];
        let stage = Stage::new(canvas.gpu(), label, &source, &groups, None);
        Reader { stage, layout, bound: None }
    }

    fn bind(&mut self, gpu: &Gpu, buffers: &[&wgpu::Buffer]) {
        if self.bound.as_ref().is_some_and(|(held, _)| held.iter().eq(buffers.iter().copied())) {
            return;
        }
        let entries: Vec<_> = (0..)
            .zip(buffers)
            .map(|(binding, b)| wgpu::BindGroupEntry { binding, resource: b.as_entire_binding() })
            .collect();
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &entries,
        });
        self.bound = Some((buffers.iter().copied().cloned().collect(), group));
    }

    /// Set `pass` to draw with it.
    fn set(&self, pass: &mut wgpu::RenderPass<'_>, pipe: &PipeKey) {
        pass.set_pipeline(self.stage.pipeline(pipe));
        pass.set_bind_group(1, self.bound.as_ref().map(|(_, group)| group), &[]);
    }
}

pub struct Modern {
    canvas: Canvas,
    parts: Parts,
    /// The last frame's vertices, for timing tools and tests.
    vertices: usize,
}

/// What is on the device, but for the canvas.
struct Parts {
    prim_reader: Reader,
    mesh_reader: Reader,
    meshes: Meshes,
    screen: wgpu::Buffer,
    prim_vertices: Growing,
    prims: Growing,
    matrices: Growing,
    objects: Growing,
    records: Growing,
    written: Growing,
}

impl Parts {
    fn new(canvas: &Canvas) -> Parts {
        let gpu = canvas.gpu();
        let storage = |label| Growing::new(gpu, label, wgpu::BufferUsages::STORAGE);
        Parts {
            prim_reader: Reader::new(canvas, "prims", include_str!("prim.wgsl"), 2),
            mesh_reader: Reader::new(canvas, "meshes", include_str!("mesh.wgsl"), 7),
            meshes: Meshes::new(gpu),
            screen: gpu.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("screen"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            prim_vertices: storage("prim vertices"),
            prims: storage("prims"),
            matrices: storage("matrices"),
            objects: storage("objects"),
            records: storage("mesh draws"),
            written: storage("written vertices"),
        }
    }

    /// Send what a frame draws from, and bind it.
    fn send(&mut self, gpu: &Gpu, g: &Gathered, screen: [f32; 4]) {
        gpu.queue.write_buffer(&self.screen, 0, bytemuck::cast_slice(&screen));
        self.prim_vertices.fill(gpu, &g.prim_vertices);
        self.prims.fill(gpu, &g.prims);
        let matrices: Vec<[[f32; 4]; 4]> = g.matrices.iter().map(Mat4::to_cols_array_2d).collect();
        self.matrices.fill(gpu, &matrices);
        self.objects.fill(gpu, &g.objects);
        self.records.fill(gpu, &g.meshes);
        self.written.fill(gpu, &g.written);
        self.prim_reader.bind(gpu, &[&self.screen, self.prim_vertices.buffer(), self.prims.buffer()]);
        let m = &self.meshes;
        let kept = [m.corners.buffer(), m.vertices.buffer()];
        let sent = [self.matrices.buffer(), self.objects.buffer(), self.records.buffer()];
        let [corners, vertices] = kept;
        let [matrices, objects, records] = sent;
        let (written, influences) = (self.written.buffer(), m.influences.buffer());
        let all = [&self.screen, corners, vertices, written, influences, matrices, objects, records];
        self.mesh_reader.bind(gpu, &all);
    }

    fn bytes(&self) -> u64 {
        let frame = [&self.prim_vertices, &self.prims, &self.matrices, &self.objects, &self.records, &self.written];
        self.meshes.bytes() + frame.iter().map(|b| b.size()).sum::<u64>()
    }
}

impl Modern {
    pub fn new(gpu: Gpu, assets: Assets) -> Modern {
        let canvas = Canvas::new(gpu, assets);
        let parts = Parts::new(&canvas);
        Modern { canvas, parts, vertices: 0 }
    }

    /// One with no window, on the process's own device: for tests and
    /// `--shot`.
    pub fn headless(assets: Assets) -> Result<Modern, GpuError> {
        Ok(Modern::new(Gpu::headless()?, assets))
    }
}

impl Renderer for Modern {
    fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    fn canvas_mut(&mut self) -> &mut Canvas {
        &mut self.canvas
    }

    fn set_rounder(&mut self, on: bool) {
        self.parts.meshes.set_round(on);
    }

    fn renew(&mut self, gpu: Gpu) {
        let round = self.parts.meshes.round();
        self.canvas.renew(gpu);
        self.parts = Parts::new(&self.canvas);
        self.parts.meshes.set_round(round);
    }

    fn render(&mut self, frame: &Frame) {
        if self.canvas.gpu().lost() {
            return;
        }
        let steps = self.canvas.steps(frame);
        let (gpu, parts) = (self.canvas.gpu(), &mut self.parts);
        parts.meshes.begin();
        let mut gathered = Gathered { scale: self.canvas.scale() as f32, ..Gathered::default() };
        let mut drawn: Vec<Step<'_, (Call, Geometry)>> = Vec::with_capacity(steps.len());
        self.vertices = 0;
        for step in steps {
            let draw = match step {
                Step::Copy(n) => {
                    drawn.push(Step::Copy(n));
                    continue;
                }
                Step::Shadow(sh) => {
                    drawn.push(Step::Shadow(sh));
                    continue;
                }
                Step::Draw(d) => d,
            };
            // An FB_ONLY draw's two passes are the same shape twice, their
            // pixels told apart by the alpha test.
            let params = draw.carried.params;
            let passes = if draw.fb_only {
                vec![(params.fail_discards(), draw.call.pipe.write), (params.pass_discards(), false)]
            } else {
                vec![(params, draw.call.pipe.write)]
            };
            let place = match &draw.shape {
                Shape::Prim { .. } => None,
                Shape::Mmat { file, model, mmat } => {
                    let Some(place) = parts.meshes.place(gpu, file, model, mmat, &mut gathered.written) else {
                        continue;
                    };
                    Some(place)
                }
            };
            for (params, write) in passes {
                let carried = Carried { params, ..draw.carried };
                let call = Call { pipe: PipeKey { write, ..draw.call.pipe }, ..draw.call.clone() };
                let geometry = match (&draw.shape, place) {
                    (Shape::Prim { prim, size }, _) => gathered.prim(prim, *size, carried),
                    (Shape::Mmat { model, mmat, .. }, Some(place)) => gathered.mesh(model, mmat, place, carried),
                    (Shape::Mmat { .. }, None) => continue,
                };
                let (reader, vertices) = match geometry {
                    Geometry::Prim { vertices, .. } => (&mut parts.prim_reader, vertices),
                    Geometry::Mesh { vertices, .. } => (&mut parts.mesh_reader, vertices),
                };
                if vertices > 0 {
                    reader.stage.prepare(gpu, call.pipe);
                    self.vertices += vertices as usize;
                    drawn.push(Step::Draw((call, geometry)));
                }
            }
        }
        let size = [frame.width, frame.height].map(|v| f32::from(v.max(1)));
        parts.send(gpu, &gathered, [size[0], size[1], self.canvas.scale() as f32, 0.0]);
        let parts = &self.parts;
        self.canvas.draw(frame, &drawn, |pass, call, geometry| {
            let (reader, record, vertices) = match *geometry {
                Geometry::Prim { record, vertices } => (&parts.prim_reader, record, vertices),
                Geometry::Mesh { record, vertices } => (&parts.mesh_reader, record, vertices),
            };
            reader.set(pass, &call.pipe);
            pass.draw(0..vertices, record..record + 1);
        });
    }

    fn set_archive(&mut self, archive: Arc<Archive>) {
        self.canvas.set_archive(archive);
        self.parts.meshes.clear();
    }

    fn set_overlay(&mut self, overlay: Option<Arc<Archive>>) {
        if self.canvas.set_overlay(overlay) {
            self.parts.meshes.clear();
        }
    }

    fn memory(&self) -> Memory {
        Memory { vertex_bytes: self.parts.bytes(), pipelines: self.pipelines(), ..self.canvas.memory() }
    }

    fn counts(&self) -> (usize, usize) {
        let (files, uploads) = self.canvas.textures().held();
        (files + uploads, self.pipelines())
    }

    fn vertices(&self) -> usize {
        self.vertices
    }
}

impl Modern {
    fn pipelines(&self) -> usize {
        self.parts.prim_reader.stage.made() + self.parts.mesh_reader.stage.made()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// By the pixels a side covers: its distance, before the camera or behind
    /// it, and the render scale; one at the least and five at the most.
    #[test]
    fn the_nearer_a_body_the_more_pieces() {
        let at = |depth: f32| {
            let mut m = Mat4::from_diagonal(glam::Vec4::new(500.0, 500.0, 1.0, 0.0));
            m.w_axis.w = depth;
            m
        };
        // 500 times 6 over the depth: 20 pixels, 2 and 300.
        assert_eq!([150.0, 1500.0, 10.0].map(|d| pieces(&at(d), 6.0, 1.0)), [2, 1, 5]);
        assert_eq!(pieces(&at(150.0), 6.0, 4.0), 4);
        assert_eq!(pieces(&at(-150.0), 6.0, 1.0), 2);
        assert_eq!([6.0, 0.0].map(|side| pieces(&at(0.0), side, 1.0)), [5, 1]);
    }
}
