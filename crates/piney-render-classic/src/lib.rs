//! Draws [`piney_render::Frame`]s as the GS draws them, on wgpu, into the game's
//! own 512 x 448 frame buffer in the art's gamma (only [`Presenter`](piney_render::Presenter)
//! linearises, stretching to 4:3). Geometry is the CPU's ([`convert`], moved
//! half a pixel for the top-left rule); the rest is the shared
//! [`Canvas`]'s: pixels the shader's, blending the pipeline's, GS Z as depth. A
//! frame-buffer texture ends the render pass and copies its rectangle. Not modelled: a
//! failing alpha test's FB_ONLY / RGB_ONLY sparing depth and alpha (here they
//! write them with the colour), dithering, 8-bit rounding in the pipeline.
//! The frame's vertices go in kept buffers within the device's size limit;
//! a lost device stops the drawing until [`Renderer::renew`] (worklog 408).
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

pub mod convert;

use std::ops::Range;

use piney_render::canvas::pixel::{PipeKey, Stage};
use piney_render::canvas::{Call, Canvas, Draw, Shape, Step};
use piney_render::{Assets, Frame, Gpu, GpuError, Memory, Renderer};

use convert::{GVertex, Screen};

/// The GS: what it draws on, and the triangles the CPU makes for it.
pub struct Gs {
    pub canvas: Canvas,
    stage: Stage,
    /// The last frame's vertices, for timing tools and tests.
    vertices: usize,
    /// The vertex buffers, kept from frame to frame: each holds the next
    /// `chunk` vertices of the frame, within the device's buffer size.
    vertex_buffers: Vec<wgpu::Buffer>,
    chunk: usize,
}

impl Gs {
    pub fn new(gpu: Gpu, assets: Assets) -> Self {
        let canvas = Canvas::new(gpu, assets);
        let stage = stage(&canvas);
        let chunk = vertex_chunk(canvas.gpu().device.limits().max_buffer_size);
        Gs { canvas, stage, vertices: 0, vertex_buffers: Vec::new(), chunk }
    }

    /// A GS with no window, on the process's own device: for tests and
    /// `--shot`.
    pub fn headless(assets: Assets) -> Result<Self, GpuError> {
        Ok(Gs::new(Gpu::headless()?, assets))
    }

    /// The frame's vertices into the kept buffers, `chunk` to a buffer; a
    /// buffer too small is made again, twice what is needed up to the chunk.
    fn fill_vertex_buffers(&mut self, verts: &[GVertex]) {
        let unit = std::mem::size_of::<GVertex>() as u64;
        for (n, part) in verts.chunks(self.chunk).enumerate() {
            let need = part.len() as u64 * unit;
            if self.vertex_buffers.get(n).is_none_or(|b| b.size() < need) {
                let size = need.next_power_of_two().min(self.chunk as u64 * unit);
                let buffer = self.canvas.gpu().device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("gs vertices"),
                    size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                match self.vertex_buffers.get_mut(n) {
                    Some(b) => *b = buffer,
                    None => self.vertex_buffers.push(buffer),
                }
            }
            self.canvas.gpu().queue.write_buffer(&self.vertex_buffers[n], 0, bytemuck::cast_slice(part));
        }
    }
}

impl Renderer for Gs {
    fn canvas(&self) -> &Canvas {
        &self.canvas
    }

    fn canvas_mut(&mut self) -> &mut Canvas {
        &mut self.canvas
    }

    fn renew(&mut self, gpu: Gpu) {
        self.canvas.renew(gpu);
        self.stage = stage(&self.canvas);
        self.chunk = vertex_chunk(self.canvas.gpu().device.limits().max_buffer_size);
        self.vertex_buffers.clear();
    }

    fn render(&mut self, frame: &Frame) {
        if self.canvas.gpu().lost() {
            return;
        }
        let dressed = self.canvas.dress(frame);
        let steps = self.canvas.steps(frame, &dressed);
        let screen = Screen {
            width: f32::from(frame.width.max(1)),
            height: f32::from(frame.height.max(1)),
            scale: self.canvas.scale() as f32,
        };
        let mut verts: Vec<GVertex> = Vec::new();
        let mut drawn = Vec::with_capacity(steps.len());
        for step in steps {
            match step {
                Step::Draw(d) => push(&mut verts, &mut drawn, d, screen),
                Step::Copy(n) => drawn.push(Step::Copy(n)),
                Step::Shadow(sh) => drawn.push(Step::Shadow(sh)),
            }
        }
        for step in &drawn {
            if let Step::Draw((call, _)) = step {
                self.stage.prepare(self.canvas.gpu(), call.pipe);
            }
        }
        self.vertices = verts.len();
        self.fill_vertex_buffers(&verts);
        let (stage, buffers, chunk) = (&self.stage, &self.vertex_buffers, self.chunk as u32);
        self.canvas.draw(frame, &drawn, |pass, call, range| {
            pass.set_pipeline(stage.pipeline(&call.pipe));
            draw_chunked(pass, buffers, chunk, range.clone());
        });
    }

    fn memory(&self) -> Memory {
        Memory {
            vertex_bytes: self.vertex_buffers.iter().map(wgpu::Buffer::size).sum(),
            pipelines: self.stage.made(),
            ..self.canvas.memory()
        }
    }

    fn counts(&self) -> (usize, usize) {
        let (files, uploads) = self.canvas.textures().held();
        (files + uploads, self.stage.made())
    }

    fn vertices(&self) -> usize {
        self.vertices
    }
}

/// The vertices as they are, then the pixel stage.
fn stage(canvas: &Canvas) -> Stage {
    const ATTRIBUTES: [wgpu::VertexAttribute; 7] = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x2, 2 => Float32x4, 3 => Uint32, 4 => Uint32, 5 => Float32, 6 => Uint32];
    let vertices = wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<GVertex>() as u64,
        step_mode: wgpu::VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    };
    let groups = [Some(canvas.textures().layout())];
    Stage::new(canvas.gpu(), "gs", include_str!("vertex.wgsl"), &groups, Some(vertices))
}

/// Vertices per vertex buffer: as many whole triangles as a buffer of the
/// device's largest size holds.
fn vertex_chunk(max_buffer_size: u64) -> usize {
    let n = max_buffer_size / std::mem::size_of::<GVertex>() as u64;
    (n.min(u64::from(u32::MAX)) as usize / 3 * 3).max(3)
}

/// Draw the frame's vertices `range`, from each buffer it lies in. The
/// chunk is whole triangles and every draw starts on one, so a draw
/// split between two buffers splits between triangles.
fn draw_chunked(pass: &mut wgpu::RenderPass<'_>, buffers: &[wgpu::Buffer], chunk: u32, range: Range<u32>) {
    let mut at = range.start;
    while at < range.end {
        let n = at / chunk;
        let end = range.end.min((n + 1) * chunk);
        pass.set_vertex_buffer(0, buffers[n as usize].slice(..));
        pass.draw(at - n * chunk..end - n * chunk, 0..1);
        at = end;
    }
}

/// `draw`'s vertices onto `verts`, and the draws they are for onto `drawn`:
/// none without vertices, two for an FB_ONLY one ([`Draw::fb_only`]).
fn push<'a>(verts: &mut Vec<GVertex>, drawn: &mut Vec<Step<'a, (Call, Range<u32>)>>, draw: Draw<'a>, screen: Screen) {
    let first = verts.len();
    match &draw.shape {
        Shape::Prim { prim, size } => verts.extend(convert::prim(prim, *size, screen, draw.carried)),
        Shape::Mmat { file, model, mmat } => verts.extend(convert::model_mmat(file, model, mmat, screen, draw.carried)),
    }
    let end = verts.len();
    if end == first {
        return;
    }
    let range = |a: usize, b: usize| a as u32..b as u32;
    if !draw.fb_only {
        drawn.push(Step::Draw((draw.call, range(first, end))));
        return;
    }
    let params = draw.carried.params;
    verts.extend_from_within(first..);
    let (passing, failing) = verts[first..].split_at_mut(end - first);
    passing.iter_mut().for_each(|v| v.params = params.fail_discards().0);
    failing.iter_mut().for_each(|v| v.params = params.pass_discards().0);
    let colour_only = Call { pipe: PipeKey { write: false, ..draw.call.pipe }, ..draw.call.clone() };
    drawn.push(Step::Draw((draw.call, range(first, end))));
    drawn.push(Step::Draw((colour_only, range(end, verts.len()))));
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use piney_data::archive::Archive;
    use piney_data::iso::Iso;
    use piney_render::gpu::filled;
    use piney_render::{
        AlphaFail, AlphaTest, Blend, Cmd, Compare, DrawState, Filter, Pcrtc, Presenter, Prim, PrimKind, Rgba, TexRef,
        Vertex, Wrap, ZTest,
    };
    use wgpu::util::DeviceExt;

    use super::*;

    /// A headless GS over Infection's archive, which the tests share (its
    /// 136 MB once, not once a test).
    fn gs() -> Option<Gs> {
        gs_on(Gpu::headless)
    }

    fn gs_on(gpu: fn() -> Result<Gpu, GpuError>) -> Option<Gs> {
        static ARCHIVE: std::sync::OnceLock<Option<Arc<Archive>>> = std::sync::OnceLock::new();
        let archive = ARCHIVE.get_or_init(|| {
            let iso = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../work/infection/infection.iso");
            if !iso.exists() {
                eprintln!("infection.iso not present; skipped");
                return None;
            }
            let data = Iso::open(iso).ok()?.read_path("DATA/DATA.BIN").ok()?;
            Archive::new(data).ok().map(Arc::new)
        });
        let assets = Assets::new(archive.clone()?);
        match gpu() {
            Ok(gpu) => Some(Gs::new(gpu, assets)),
            Err(e) => {
                eprintln!("no GPU ({e}); skipped");
                None
            }
        }
    }

    fn rect(x0: f32, y0: f32, x1: f32, y1: f32, c: Rgba, state: DrawState) -> Cmd {
        let v = |x, y| Vertex { x, y, rgba: c, ..Default::default() };
        Cmd::Prim(Prim { kind: PrimKind::Sprite, gouraud: false, state, verts: vec![v(x0, y0), v(x1, y1)] })
    }

    fn pixel(rgba: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * width + x) * 4) as usize;
        [rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]]
    }

    /// Untextured sprites land on exactly the pixels the GS fills, with the
    /// GS's colours, and blend as its ALPHA register says.
    #[test]
    fn sprites_fill_and_blend_like_the_gs() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        frame.clear = Rgba::new(0x40, 0x40, 0x40, 0);
        let opaque = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, None) };
        // 10..20 x 10..20: pixels 10-19 inclusive.
        frame.cmds.push(rect(10.0, 10.0, 20.0, 20.0, Rgba::new(0xff, 0, 0, 0x80), opaque.clone()));
        // Half-transparent white over the grey: (0xff - 0x40) * 0x40 / 0x80 + 0x40.
        frame.cmds.push(rect(
            30.0,
            10.0,
            40.0,
            20.0,
            Rgba::new(0xff, 0xff, 0xff, 0x40),
            DrawState::sprite(Blend::MIX, None),
        ));
        // Additive: 0x40 + 0x20 * 0x80 / 0x80.
        frame.cmds.push(rect(
            50.0,
            10.0,
            60.0,
            20.0,
            Rgba::new(0x20, 0x20, 0x20, 0x80),
            DrawState::sprite(Blend::ADD, None),
        ));
        // An alpha test that fails everything, keeping nothing.
        let test = AlphaTest::On { method: Compare::Never, reference: 0, fail: AlphaFail::Keep };
        frame.cmds.push(rect(
            70.0,
            10.0,
            80.0,
            20.0,
            Rgba::new(0, 0xff, 0, 0x80),
            DrawState { alpha_test: test, ..opaque },
        ));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        assert_eq!(pixel(&img, w, 10, 10), [0xff, 0, 0, 255]);
        assert_eq!(pixel(&img, w, 19, 19), [0xff, 0, 0, 255]);
        assert_eq!(pixel(&img, w, 20, 20), [0x40, 0x40, 0x40, 255]);
        assert_eq!(pixel(&img, w, 9, 10), [0x40, 0x40, 0x40, 255]);
        let mixed = pixel(&img, w, 35, 15)[0];
        assert!((0x9f..=0xa0).contains(&mixed), "{mixed:#x}");
        let added = pixel(&img, w, 55, 15)[0];
        assert!((0x5f..=0x61).contains(&added), "{added:#x}");
        assert_eq!(pixel(&img, w, 75, 15), [0x40, 0x40, 0x40, 255]);
    }

    /// A GS on a device of the first adapter whose buffers may be at most
    /// `max_buffer_size` bytes.
    fn gs_limited(max_buffer_size: u64) -> Option<Gs> {
        let assets = gs()?.canvas.assets;
        let gpu = device(wgpu::Limits { max_buffer_size, ..Default::default() })?;
        Some(Gs::new(gpu, assets))
    }

    /// A device of the first adapter with `required_limits`.
    fn device(required_limits: wgpu::Limits) -> Option<Gpu> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        let desc = wgpu::DeviceDescriptor { required_limits, ..Default::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&desc)).ok()?;
        Some(Gpu::new(device, queue))
    }

    /// 3000 sprites, then one prim of 3000 triangles, each in a 4 x 4 cell
    /// of its own colour: 27,000 vertices.
    fn many_cells() -> Frame {
        let mut frame = Frame::new();
        let state = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, None) };
        let cell = |n: usize, top: f32| ((n % 128) as f32 * 4.0, top + (n / 128) as f32 * 4.0);
        let colour = |n: usize| Rgba::new((n * 7) as u8, ((n * 13) >> 2) as u8, (n >> 4) as u8 | 0x80, 0x80);
        for n in 0..3000 {
            let (x, y) = cell(n, 0.0);
            frame.cmds.push(rect(x, y, x + 4.0, y + 4.0, colour(n), state.clone()));
        }
        let verts = (0..3000)
            .flat_map(|n| {
                let (x, y) = cell(n, 100.0);
                let v = |x, y| Vertex { x, y, rgba: colour(n), ..Default::default() };
                [v(x, y), v(x + 4.0, y), v(x, y + 4.0)]
            })
            .collect();
        frame.cmds.push(Cmd::Prim(Prim { kind: PrimKind::Triangles, gouraud: false, state, verts }));
        frame
    }

    /// Issue #65: a frame needs more vertex memory than one buffer may
    /// hold. Here a buffer holds 18,723 vertices (1 MiB); the frame is
    /// drawn from two, the triangles' prim split between them, and the
    /// picture is the one a single buffer draws.
    #[test]
    fn a_frame_past_the_buffer_limit_draws_whole() {
        let (Some(mut whole), Some(mut limited)) = (gs(), gs_limited(1 << 20)) else { return };
        let frame = many_cells();
        whole.render(&frame);
        limited.render(&frame);
        assert_eq!(limited.vertices(), 27_000);
        assert_eq!((whole.vertex_buffers.len(), limited.vertex_buffers.len()), (1, 2));
        assert_eq!(limited.chunk, 18_723);
        let img = limited.read_back();
        assert!(img == whole.read_back(), "the split frame draws as the whole one");
        // The seam is (18,723 - 18,000) / 3 = 241 triangles into the prim:
        // triangle 240 is the first buffer's last, 241 the second's first.
        let w = limited.target_size().0;
        let Cmd::Prim(p) = &frame.cmds[3000] else { unreachable!() };
        for t in [240, 241] {
            let [r, g, b, _] = p.verts[t * 3].rgba.0;
            let (x, y) = ((t % 128) as u32 * 4, 100 + (t / 128) as u32 * 4);
            assert_eq!(pixel(&img, w, x, y), [r, g, b, 255], "triangle {t}");
        }
    }

    /// Issue #65's panic: `create_buffer_init` on a lost device, as the
    /// GS made its vertex buffer, fails to map the invalid buffer. The GS
    /// now writes its buffers through the queue, stops drawing once the
    /// device is lost, and draws again on a new one.
    #[test]
    fn a_lost_device_stops_the_drawing_and_a_new_one_resumes_it() {
        // A device of its own to destroy: the headless one is shared.
        let (Some(assets), Some(own), Some(another)) =
            (gs().map(|g| g.canvas.assets), device(Default::default()), device(Default::default()))
        else {
            return;
        };
        let mut gs = Gs::new(own, assets);
        let frame = many_cells();
        gs.render(&frame);
        gs.gpu().device.destroy();
        gs.gpu().device.poll(wgpu::PollType::wait_indefinitely()).ok();
        assert!(gs.gpu().lost());
        // What wgpu's own helper does on it.
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            gs.gpu().device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("gs vertices"),
                contents: &[0; 56],
                usage: wgpu::BufferUsages::VERTEX,
            })
        }));
        let panic = made.err().and_then(|e| e.downcast::<String>().ok()).expect("create_buffer_init panics");
        assert!(panic.contains("Buffer with 'gs vertices' label is invalid"), "{panic}");
        // The GS's own writes fail quietly.
        let verts = vec![GVertex::default(); 30_000];
        gs.fill_vertex_buffers(&verts);
        filled(&gs.gpu().device, &gs.gpu().queue, "shadow", wgpu::BufferUsages::UNIFORM, &[0; 48]);
        gs.render(&frame);
        assert!(gs.read_back().as_chunks::<4>().0.iter().all(|p| *p == [0, 0, 0, 255]));
        // On another device it draws again.
        gs.set_scale(2);
        gs.renew(another);
        assert!(!gs.gpu().lost());
        assert_eq!(gs.canvas.scale(), 2);
        gs.render(&frame);
        let img = gs.read_back();
        let Cmd::Prim(p) = &frame.cmds[5] else { unreachable!() };
        let [r, g, b, _] = p.verts[0].rgba.0;
        assert_eq!(pixel(&img, gs.target_size().0, 5 * 4 * 2 + 1, 1), [r, g, b, 255]);
    }

    /// A movie uploads a new true-colour picture every frame; only the
    /// current one stays cached. A small upload survives frames without it.
    #[test]
    fn movie_pictures_do_not_pile_up() {
        let Some(mut gs) = gs() else { return };
        let picture = |n: u8| piney_render::Upload {
            id: 1,
            width: 640,
            height: 448,
            format: piney_render::UploadFormat::Psmct32,
            pixels: vec![n; 640 * 448 * 4],
            clut: None,
            text: Default::default(),
        };
        let line = piney_render::Upload {
            id: 2,
            width: 16,
            height: 16,
            format: piney_render::UploadFormat::Psmct32,
            pixels: vec![0x80; 16 * 16 * 4],
            clut: None,
            text: Default::default(),
        };
        let uploads = |gs: &Gs| gs.canvas.textures().held().1;
        let mut frame = Frame::new();
        frame.uploads = vec![line.clone()];
        gs.render(&frame);
        for n in 0..20 {
            frame.uploads = vec![picture(n)];
            gs.render(&frame);
            assert_eq!(uploads(&gs), 2);
        }
        frame.uploads = vec![line];
        gs.render(&frame);
        assert_eq!(uploads(&gs), 1);
    }

    /// [`Gs::memory`] counts the textures a frame leaves held, and a new
    /// movie picture a frame for 200 frames leaves the device's heap no
    /// fuller than the first 20 did: what a frame makes is let go.
    #[test]
    fn memory_says_what_is_held() {
        // What the tests beside it make is not to be counted.
        let Some(mut gs) = gs_on(Gpu::alone) else { return };
        let picture = |n: u8| piney_render::Upload {
            id: 1,
            width: 640,
            height: 448,
            format: piney_render::UploadFormat::Psmct32,
            pixels: vec![n; 640 * 448 * 4],
            clut: None,
            text: Default::default(),
        };
        let mut frame = Frame::new();
        let mut run = |gs: &mut Gs, frames: std::ops::Range<u32>| {
            for n in frames {
                frame.uploads = vec![picture(n as u8)];
                gs.render(&frame);
            }
            let _ = gs.gpu().device.poll(wgpu::PollType::wait_indefinitely());
            gs.memory()
        };
        let early = run(&mut gs, 0..20);
        assert_eq!((early.file_textures, early.uploads, early.files), (0, 1, 0));
        assert_eq!(early.texture_bytes, 4 * 640 * 448);
        assert_eq!(early.target_bytes, 8 * 512 * 448);
        let late = run(&mut gs, 20..220);
        assert_eq!((late.uploads, late.texture_bytes), (1, early.texture_bytes));
        if let (Some(a), Some(b)) = (early.gpu, late.gpu) {
            assert!(b.allocations <= a.allocations && b.reserved <= a.reserved, "{early} / {late}");
        }
    }

    /// NEVER with FB_ONLY, a blended model's test: the colour is drawn and
    /// the Z is not, so a farther draw after it still lands.
    #[test]
    fn never_fb_only_writes_no_z() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        let depth = piney_render::Depth { test: ZTest::GEqual, write: true };
        let test = AlphaTest::On { method: Compare::Never, reference: 0, fail: AlphaFail::FbOnly };
        let add = DrawState { depth, alpha_test: test, ..DrawState::sprite(Blend::ADD, None) };
        let opaque = DrawState { blend: None, depth, ..DrawState::sprite(Blend::MIX, None) };
        let sprite = |state: DrawState, z: u32, c: Rgba| {
            let v = |x, y| Vertex { x, y, z, rgba: c, ..Default::default() };
            Cmd::Prim(Prim { kind: PrimKind::Sprite, gouraud: false, state, verts: vec![v(10.0, 10.0), v(20.0, 20.0)] })
        };
        frame.cmds.push(sprite(add.clone(), 200, Rgba::new(0x40, 0x40, 0x40, 0x80)));
        frame.cmds.push(sprite(add, 200, Rgba::new(0x40, 0x40, 0x40, 0x80)));
        gs.render(&frame);
        let w = gs.target_size().0;
        // Additive: 0x40 twice over black.
        let c = pixel(&gs.read_back(), w, 15, 15)[0];
        assert!((0x7f..=0x81).contains(&c), "{c:#x}");
        frame.cmds.push(sprite(opaque, 100, Rgba::new(0xff, 0, 0, 0x80)));
        gs.render(&frame);
        assert_eq!(pixel(&gs.read_back(), w, 15, 15)[..3], [0xff, 0, 0]);
    }

    /// Issue #28's render scale: at 2 the frame buffer is twice the frame's
    /// size each way and a frame of flat sprites, a scissored one and a
    /// copy of the frame buffer drawn back (nearest) is the scale-1 picture
    /// with each pixel doubled; a shadow packet darkens the same places by
    /// the same amount.
    #[test]
    fn a_scaled_frame_buffer_draws_the_frame_bigger() {
        use piney_render::{ShadowGroup, ShadowPass, ShadowTri};
        let Some(mut gs) = gs() else { return };
        let flat = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, None) };
        let mut frame = Frame::new();
        frame.clear = Rgba::new(0x20, 0x30, 0x40, 0);
        frame.cmds.push(rect(10.0, 10.0, 90.0, 50.0, Rgba::new(0xc8, 0x10, 0x10, 0x80), flat.clone()));
        let clipped = DrawState { scissor: piney_render::Scissor { x0: 30, x1: 40, y0: 20, y1: 70 }, ..flat.clone() };
        frame.cmds.push(rect(0.0, 0.0, 512.0, 448.0, Rgba::new(0x10, 0xc8, 0x10, 0x80), clipped));
        let copy = piney_render::TexState {
            tex: TexRef::FrameBuffer { x: 0, y: 0, width: 64, height: 64 },
            func: piney_render::TexFunc::Modulate,
            use_alpha: false,
            filter: Filter::Nearest,
            wrap: Wrap::Clamp,
        };
        let v = |x, y, u, v| Vertex { x, y, u, v, rgba: Rgba::NEUTRAL, ..Default::default() };
        frame.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state: DrawState { texture: Some(copy), ..flat },
            verts: vec![v(200.0, 200.0, 0.0, 0.0), v(264.0, 264.0, 64.0, 64.0)],
        }));
        let quad = |x0: f32, y0: f32, x1: f32, y1: f32, z: u32, add: bool| {
            let [x0, y0, x1, y1] = [x0, y0, x1, y1].map(|v| (v * 16.0) as i32);
            let tri = |xy| ShadowTri { xy, z: [z; 3], add };
            [tri([[x0, y0], [x1, y0], [x1, y1]]), tri([[x0, y0], [x1, y1], [x0, y1]])]
        };
        frame.cmds.push(Cmd::Shadow(Box::new(ShadowPass {
            width: 256,
            height: 256,
            rect: [0.0, 0.0, 512.0, 448.0],
            darkness: 0x30,
            taps: vec![[0.0, 0.0]],
            groups: vec![ShadowGroup {
                alpha: 0x80,
                tris: [quad(300.0, 300.0, 400.0, 400.0, 2000, true), quad(300.0, 300.0, 400.0, 400.0, 0, false)]
                    .concat(),
            }],
        })));
        gs.render(&frame);
        let one = gs.read_back();
        let (w1, h1) = gs.target_size();
        gs.set_scale(2);
        gs.render(&frame);
        let two = gs.read_back();
        let (w2, h2) = gs.target_size();
        assert_eq!((w2, h2), (w1 * 2, h1 * 2));
        let mut off = Vec::new();
        for y in 0..h2 {
            for x in 0..w2 {
                let (a, b) = (pixel(&one, w1, x / 2, y / 2), pixel(&two, w2, x, y));
                let near = a.iter().zip(&b).all(|(&p, &q)| p.abs_diff(q) <= 2);
                // The shadow's edge, read bilinearly, may fall a pixel apart.
                let edge = (290..410).contains(&(x / 2)) && (290..410).contains(&(y / 2));
                if !near && !edge {
                    off.push((x, y, a, b));
                }
            }
        }
        assert!(off.is_empty(), "{} pixels differ, first {:?}", off.len(), &off[..off.len().min(4)]);
        assert_eq!(pixel(&two, w2, 70, 70), pixel(&one, w1, 35, 35), "the scissored sprite");
        assert_eq!(pixel(&two, w2, 430, 430), pixel(&one, w1, 215, 215), "the copy");
        let (a, b) = (pixel(&one, w1, 350, 350), pixel(&two, w2, 700, 700));
        assert!(a[0] < 0x40 && a[0].abs_diff(b[0]) <= 2, "the shadow: {a:x?} {b:x?}");
    }

    /// A shadow packet: the floor's Z copied small, a volume's near face
    /// (in front of the floor, counting up) and far face (behind it,
    /// counting down) over its left half, both faces in front over its
    /// right: the left half darkens by 0x30 of 0x80, the right does not.
    /// Two groups over one spot: the earlier in the list gives the alpha.
    #[test]
    fn shadows_darken_where_a_volume_meets_the_floor() {
        use piney_render::{ShadowGroup, ShadowPass, ShadowTri};
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        let depth = piney_render::Depth { test: ZTest::Always, write: true };
        let opaque = DrawState { blend: None, depth, ..DrawState::sprite(Blend::MIX, None) };
        let v = |x, y| Vertex { x, y, z: 1000, rgba: Rgba::new(0x80, 0x80, 0x80, 0x80), ..Default::default() };
        frame.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state: opaque,
            verts: vec![v(0.0, 0.0), v(512.0, 448.0)],
        }));
        // Buffer pixels are 2 x 1.75 frame pixels.
        let quad = |x0: f32, y0: f32, x1: f32, y1: f32, z: u32, add: bool| {
            let [x0, y0, x1, y1] = [x0, y0, x1, y1].map(|v| (v * 16.0) as i32);
            let tri = |xy| ShadowTri { xy, z: [z; 3], add };
            [tri([[x0, y0], [x1, y0], [x1, y1]]), tri([[x0, y0], [x1, y1], [x0, y1]])]
        };
        let volume = [
            quad(20.0, 20.0, 60.0, 60.0, 2000, true),
            quad(20.0, 20.0, 40.0, 60.0, 500, false),
            quad(40.0, 20.0, 60.0, 60.0, 1500, false),
        ]
        .concat();
        let other = quad(100.0, 100.0, 140.0, 140.0, 2000, true).to_vec();
        frame.cmds.push(Cmd::Shadow(Box::new(ShadowPass {
            width: 256,
            height: 256,
            rect: [0.0, 0.0, 512.0, 448.0],
            darkness: 0x30,
            taps: vec![[0.0, 0.0]],
            groups: vec![
                ShadowGroup { alpha: 0x80, tris: volume },
                ShadowGroup { alpha: 0x40, tris: other.clone() },
                ShadowGroup { alpha: 0x80, tris: other },
            ],
        })));
        gs.render(&frame);
        let (w, _) = gs.target_size();
        let rgba = gs.read_back();
        // Buffer (30, 40) is frame (60, 70); (50, 40) is (100, 70).
        let left = pixel(&rgba, w, 60, 70);
        assert!((0x4f..=0x51).contains(&left[0]), "{left:x?}");
        assert_eq!(pixel(&rgba, w, 100, 70)[0], 0x80);
        assert_eq!(pixel(&rgba, w, 400, 400)[0], 0x80);
        // Of the two groups over (120, 120), the earlier's 0x40:
        // 0x80 - 0x80 * (0x40 * 0x30 / 0x80) / 0x80.
        let both = pixel(&rgba, w, 240, 210);
        assert!((0x67..=0x69).contains(&both[0]), "{both:x?}");
    }

    /// FB_ONLY with every pixel passing: Z is written triangle by triangle,
    /// so a farther layer drawn after a nearer one in the same draw is
    /// hidden, as a translucent model's back faces are on the GS.
    #[test]
    fn fb_only_hides_later_farther_layers() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        let test = AlphaTest::On { method: Compare::GEqual, reference: 0x40, fail: AlphaFail::FbOnly };
        let state = DrawState {
            depth: piney_render::Depth { test: ZTest::GEqual, write: true },
            alpha_test: test,
            ..DrawState::sprite(Blend::MIX, None)
        };
        let v = |x, y, z| Vertex { x, y, z, rgba: Rgba::new(0xff, 0xff, 0xff, 0x60), ..Default::default() };
        // One draw: the nearer sprite, then a farther one over the same pixels.
        frame.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state,
            verts: vec![v(10.0, 10.0, 200), v(20.0, 20.0, 200), v(10.0, 10.0, 100), v(20.0, 20.0, 100)],
        }));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        // One layer over black: 0xff * 0x60 / 0x80.
        let c = pixel(&img, w, 15, 15)[0];
        assert!((0xbe..=0xc0).contains(&c), "{c:#x}");
    }

    /// Z a few units apart at the small GS Z the desktop's camera gives
    /// still decides: a farther sprite drawn later does not cover a nearer
    /// one, and a nearer one does.
    #[test]
    fn small_z_differences_decide() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        let state = DrawState {
            blend: None,
            depth: piney_render::Depth { test: ZTest::GEqual, write: true },
            ..DrawState::sprite(Blend::MIX, None)
        };
        let at = |x: f32, z: u32, c: Rgba| {
            let v = |x, y| Vertex { x, y, z, rgba: c, ..Default::default() };
            Cmd::Prim(Prim {
                kind: PrimKind::Sprite,
                gouraud: false,
                state: state.clone(),
                verts: vec![v(x, 10.0), v(x + 10.0, 20.0)],
            })
        };
        let (red, blue) = (Rgba::new(0xff, 0, 0, 0x80), Rgba::new(0, 0, 0xff, 0x80));
        // Nearer (7,400) first, then farther (7,390) over it: red stays.
        // A tie (7,400.6 is Z 7,400) lets the later one through, as GEQUAL
        // does on the GS's integer Z.
        frame.cmds.push(at(10.0, 7400, red));
        frame.cmds.push(at(10.0, 7390, blue));
        // Farther first, then nearer: blue wins.
        frame.cmds.push(at(30.0, 7390, red));
        frame.cmds.push(at(30.0, 7400, blue));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        assert_eq!(pixel(&img, w, 15, 15)[..3], [0xff, 0, 0]);
        assert_eq!(pixel(&img, w, 35, 15)[..3], [0, 0, 0xff]);
    }

    /// SCISSOR_1 keeps a sprite inside its inclusive bounds.
    #[test]
    fn scissor_clips() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        let state = DrawState {
            blend: None,
            scissor: piney_render::Scissor { x0: 12, x1: 15, y0: 12, y1: 13 },
            ..DrawState::sprite(Blend::MIX, None)
        };
        frame.cmds.push(rect(10.0, 10.0, 20.0, 20.0, Rgba::new(0xff, 0xff, 0xff, 0x80), state));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        let drawn = |x, y| pixel(&img, w, x, y)[0] == 0xff;
        assert!(drawn(12, 12) && drawn(15, 13));
        assert!(!drawn(11, 12) && !drawn(16, 12) && !drawn(12, 14) && !drawn(12, 11));
    }

    /// A command textured with the frame buffer sees what the commands
    /// before it drew and not what comes after (the pass splits around the
    /// copy); texels past the frame buffer are 0; a repeating copy wraps at
    /// its own height; the previous frame is the last one as it was left.
    #[test]
    fn frame_buffer_textures() {
        let Some(mut gs) = gs() else { return };
        let opaque = |tex: Option<TexRef>, wrap| DrawState {
            blend: None,
            texture: tex.map(|tex| piney_render::TexState {
                tex,
                func: piney_render::TexFunc::Modulate,
                use_alpha: false,
                filter: Filter::Nearest,
                wrap,
            }),
            ..DrawState::sprite(Blend::MIX, None)
        };
        let sprite = |x0: f32, y0: f32, x1: f32, y1: f32, uv: [f32; 4], rgba, state| {
            let v = |x, y, u, v| Vertex { x, y, u, v, rgba, ..Default::default() };
            Cmd::Prim(Prim {
                kind: PrimKind::Sprite,
                gouraud: false,
                state,
                verts: vec![v(x0, y0, uv[0], uv[1]), v(x1, y1, uv[2], uv[3])],
            })
        };
        let (red, blue) = (Rgba::new(0xc8, 0, 0, 0x80), Rgba::new(0, 0, 0xc8, 0x80));
        let mut frame = Frame::new();
        frame.clear = Rgba::new(0x40, 0x40, 0x40, 0);
        // Red on the frame's last 8 rows, then a copy of rows 440..456 drawn
        // 1:1 at (100, 100), then blue over the red.
        frame.cmds.push(sprite(0.0, 440.0, 16.0, 448.0, [0.0; 4], red, opaque(None, Wrap::Clamp)));
        let copy = TexRef::FrameBuffer { x: 0, y: 440, width: 16, height: 16 };
        frame.cmds.push(sprite(
            100.0,
            100.0,
            116.0,
            116.0,
            [0.0, 0.0, 16.0, 16.0],
            Rgba::NEUTRAL,
            opaque(Some(copy.clone()), Wrap::Clamp),
        ));
        frame.cmds.push(sprite(0.0, 440.0, 16.0, 448.0, [0.0; 4], blue, opaque(None, Wrap::Clamp)));
        // The copy again, 16 rows tall, read at v 16..24: it repeats.
        frame.cmds.push(sprite(
            200.0,
            100.0,
            216.0,
            108.0,
            [0.0, 16.0, 16.0, 24.0],
            Rgba::NEUTRAL,
            opaque(Some(copy), Wrap::Repeat),
        ));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        assert_eq!(pixel(&img, w, 105, 103)[..3], [0xc8, 0, 0], "copied before the blue");
        assert_eq!(pixel(&img, w, 105, 110)[..3], [0, 0, 0], "past the frame buffer");
        assert_eq!(pixel(&img, w, 5, 443)[..3], [0, 0, 0xc8]);
        assert_eq!(pixel(&img, w, 205, 103)[..3], [0, 0, 0xc8], "the second copy, wrapped");
        // The next frame shows the last one through the previous picture.
        let mut next = Frame::new();
        next.cmds.push(sprite(
            0.0,
            0.0,
            512.0,
            448.0,
            [0.0, 0.0, 512.0, 448.0],
            Rgba::NEUTRAL,
            opaque(Some(TexRef::PreviousFrame), Wrap::Clamp),
        ));
        gs.render(&next);
        let img = gs.read_back();
        assert_eq!(pixel(&img, w, 5, 443)[..3], [0, 0, 0xc8]);
        assert_eq!(pixel(&img, w, 105, 103)[..3], [0xc8, 0, 0]);
        assert_eq!(pixel(&img, w, 300, 300)[..3], [0x40, 0x40, 0x40]);
    }

    /// `gs`'s frame put on a `w` x `h` sRGB surface by the [`Presenter`],
    /// shown as `crtc` says, read back: RGB at (x, y).
    fn presented(gs: &Gs, w: u32, h: u32, crtc: Pcrtc) -> impl Fn(u32, u32) -> [u8; 3] + use<> {
        let format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let target = gs.gpu().device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = target.create_view(&Default::default());
        let presenter = Presenter::new(&gs.gpu().device, format);
        gs.gpu().queue.submit([presenter.present(gs, &view, w, h, crtc, None)]);
        let row = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buf = gs.gpu().device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(row * h),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = gs.gpu().device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        gs.gpu().queue.submit([enc.finish()]);
        buf.map_async(wgpu::MapMode::Read, .., |r| r.expect("map"));
        gs.gpu().device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let data = buf.get_mapped_range(..).expect("range").to_vec();
        move |x: u32, y: u32| {
            let i = (y * row + x * 4) as usize;
            [data[i], data[i + 1], data[i + 2]]
        }
    }

    /// On an sRGB surface the frame buffer's values arrive as they are,
    /// stretched to 4:3 between black bars.
    /// REGION_REPEAT (the stream shades' `SetShade(4, ...)`): mask 1024 - 4,
    /// fix 2, so each block of four texels reads its third.
    #[test]
    fn region_repeat_reads_in_blocks() {
        let Some(mut gs) = gs() else { return };
        let state = |tex: Option<TexRef>, wrap| DrawState {
            blend: None,
            texture: tex.map(|tex| piney_render::TexState {
                tex,
                func: piney_render::TexFunc::Modulate,
                use_alpha: false,
                filter: Filter::Nearest,
                wrap,
            }),
            ..DrawState::sprite(Blend::MIX, None)
        };
        let sprite = |x0: f32, x1: f32, y0: f32, y1: f32, uv: [f32; 4], rgba, st| {
            let v = |x, y, u, v| Vertex { x, y, u, v, rgba, ..Default::default() };
            Cmd::Prim(Prim {
                kind: PrimKind::Sprite,
                gouraud: false,
                state: st,
                verts: vec![v(x0, y0, uv[0], uv[1]), v(x1, y1, uv[2], uv[3])],
            })
        };
        let mut frame = Frame::new();
        // Eight one-texel columns of rising red on the frame's last rows.
        for k in 0..8u8 {
            let c = Rgba::new(0x10 * (k + 1), 0, 0, 0x80);
            let x = f32::from(k);
            frame.cmds.push(sprite(x, x + 1.0, 440.0, 448.0, [0.0; 4], c, state(None, Wrap::Clamp)));
        }
        let copy = TexRef::FrameBuffer { x: 0, y: 440, width: 8, height: 8 };
        let region = Wrap::Region { mask: 1024 - 4, fix: 2 };
        frame.cmds.push(sprite(
            100.0,
            108.0,
            100.0,
            104.0,
            [0.0, 0.0, 8.0, 4.0],
            Rgba::NEUTRAL,
            state(Some(copy), region),
        ));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        let reds: Vec<u8> = (100..108).map(|x| pixel(&img, w, x, 101)[0]).collect();
        assert_eq!(reds, [0x30, 0x30, 0x30, 0x30, 0x70, 0x70, 0x70, 0x70]);
    }

    /// The frame read through a copy at half its width
    /// (`TexRef::ScaledFrame`, the field's depth shade): a black left half
    /// and a red right half copy to 128 black and 128 red texels (each the
    /// mean of two pixels), which a 512-wide sprite reads back bilinearly:
    /// black, a pixel halfway, red.
    #[test]
    fn a_scaled_frame_reads_through_the_smaller_copy() {
        let Some(mut gs) = gs() else { return };
        let plain = DrawState::sprite(Blend::MIX, None);
        let sprite = |x0: f32, x1: f32, y0: f32, y1: f32, uv: [f32; 4], rgba, st: DrawState| {
            let v = |x, y, u, v| Vertex { x, y, u, v, rgba, ..Default::default() };
            Cmd::Prim(Prim {
                kind: PrimKind::Sprite,
                gouraud: false,
                state: st,
                verts: vec![v(x0, y0, uv[0], uv[1]), v(x1, y1, uv[2], uv[3])],
            })
        };
        let mut frame = Frame::new();
        frame.cmds.push(sprite(0.0, 256.0, 0.0, 448.0, [0.0; 4], Rgba::new(0, 0, 0, 0x80), plain.clone()));
        frame.cmds.push(sprite(256.0, 512.0, 0.0, 448.0, [0.0; 4], Rgba::new(0xff, 0, 0, 0x80), plain.clone()));
        let scaled = DrawState {
            blend: None,
            texture: Some(piney_render::TexState {
                tex: TexRef::ScaledFrame { width: 256, height: 128 },
                func: piney_render::TexFunc::Decal,
                use_alpha: false,
                filter: Filter::Linear,
                wrap: Wrap::Clamp,
            }),
            ..plain
        };
        frame.cmds.push(sprite(0.0, 512.0, 0.0, 448.0, [0.0, 0.0, 256.0, 128.0], Rgba::NEUTRAL, scaled));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        let reds: Vec<u8> = (253..259).map(|x| pixel(&img, w, x, 200)[0]).collect();
        assert_eq!(reds[..2], [0, 0], "{reds:?}");
        assert!(reds[3].abs_diff(0x80) <= 2, "{reds:?}");
        assert_eq!(reds[4..], [0xff, 0xff], "{reds:?}");
    }

    /// The same copy of a frame drawn four times as large, where a quarter of
    /// each of the game's pixels is red: every texel is a quarter red, not
    /// what the four pixels at its middle happen to be.
    #[test]
    fn a_scaled_frame_is_of_whole_pixels_of_the_games() {
        let Some(mut gs) = gs() else { return };
        gs.set_scale(4);
        let plain = DrawState::sprite(Blend::MIX, None);
        let sprite = |x: [f32; 2], uv: [f32; 2], rgba, state: DrawState| {
            let v = |x, y, u, v| Vertex { x, y, u, v, rgba, ..Default::default() };
            let verts = vec![v(x[0], 0.0, 0.0, 0.0), v(x[1], 448.0, uv[0], uv[1])];
            Cmd::Prim(Prim { kind: PrimKind::Sprite, gouraud: false, state, verts })
        };
        let mut frame = Frame::new();
        frame.cmds.push(sprite([0.0, 512.0], [0.0; 2], Rgba::new(0, 0, 0, 0x80), plain.clone()));
        let red = Rgba::new(0xff, 0, 0, 0x80);
        frame.cmds.extend((0..512).map(|x| x as f32).map(|x| sprite([x, x + 0.25], [0.0; 2], red, plain.clone())));
        let scaled = DrawState {
            blend: None,
            texture: Some(piney_render::TexState {
                tex: TexRef::ScaledFrame { width: 256, height: 128 },
                func: piney_render::TexFunc::Decal,
                use_alpha: false,
                filter: Filter::Linear,
                wrap: Wrap::Clamp,
            }),
            ..plain
        };
        frame.cmds.push(sprite([0.0, 512.0], [256.0, 128.0], Rgba::NEUTRAL, scaled));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        let reds: Vec<u8> = (800..808).map(|x| pixel(&img, w, x, 800)[0]).collect();
        assert!(reds.iter().all(|r| r.abs_diff(0x40) <= 1), "{reds:?}");
    }

    /// The frame point-sampled into a small copy (`TexRef::SampledFrame`,
    /// a water's `MakePacketDrawBuffTrans`): one red pixel column at x 64
    /// is texel 0 of a 4-wide copy (each texel the pixel at its centre,
    /// 64 + 128 i), read back unfiltered over the whole width: red over
    /// the first quarter, black past it.
    #[test]
    fn a_sampled_frame_reads_the_pixels_at_its_texels_centres() {
        let Some(mut gs) = gs() else { return };
        let plain = DrawState::sprite(Blend::MIX, None);
        let sprite = |x0: f32, x1: f32, y0: f32, y1: f32, uv: [f32; 4], rgba, st: DrawState| {
            let v = |x, y, u, v| Vertex { x, y, u, v, rgba, ..Default::default() };
            Cmd::Prim(Prim {
                kind: PrimKind::Sprite,
                gouraud: false,
                state: st,
                verts: vec![v(x0, y0, uv[0], uv[1]), v(x1, y1, uv[2], uv[3])],
            })
        };
        let mut frame = Frame::new();
        frame.cmds.push(sprite(0.0, 512.0, 0.0, 448.0, [0.0; 4], Rgba::new(0, 0, 0, 0x80), plain.clone()));
        frame.cmds.push(sprite(64.0, 65.0, 0.0, 448.0, [0.0; 4], Rgba::new(0xff, 0, 0, 0x80), plain.clone()));
        let sampled = DrawState {
            blend: None,
            texture: Some(piney_render::TexState {
                tex: TexRef::SampledFrame { width: 4, height: 1 },
                func: piney_render::TexFunc::Decal,
                use_alpha: false,
                filter: Filter::Nearest,
                wrap: Wrap::Clamp,
            }),
            ..plain
        };
        frame.cmds.push(sprite(0.0, 512.0, 0.0, 448.0, [0.0, 0.0, 4.0, 1.0], Rgba::NEUTRAL, sampled));
        gs.render(&frame);
        let img = gs.read_back();
        let w = gs.target_size().0;
        let reds: Vec<u8> = [10u32, 120, 140, 300, 500].iter().map(|&x| pixel(&img, w, x, 200)[0]).collect();
        assert_eq!(reds, [0xff, 0xff, 0, 0, 0]);
    }

    /// A primitive with PRIM.FGE (a fogged `ccEff` sprite): its colour
    /// through the fog stage, `(Cs F + FOGCOL (0xff - F)) >> 8`.
    #[test]
    fn a_fogged_primitive_takes_its_f() {
        let Some(mut gs) = gs() else { return };
        let fogged = DrawState {
            blend: None,
            fog: Some(piney_render::Fog { f: 0x40, colour: [0, 0, 200] }),
            ..DrawState::sprite(Blend::MIX, None)
        };
        let v = |x, y| Vertex { x, y, rgba: Rgba::new(200, 0, 0, 0x80), ..Default::default() };
        let mut frame = Frame::new();
        frame.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state: fogged,
            verts: vec![v(0.0, 0.0), v(512.0, 448.0)],
        }));
        gs.render(&frame);
        let img = gs.read_back();
        let p = pixel(&img, gs.target_size().0, 100, 100);
        assert!(p[0].abs_diff(50) <= 1 && p[1] == 0 && p[2].abs_diff(149) <= 1, "{p:?}");
    }

    /// A fogged additive sprite's black (a glow's border, GH 107): the GS
    /// adds FOGCOL's share; with black for the fog of what is added, nothing.
    #[test]
    fn a_fogged_glow_adds_the_fog_it_is_given() {
        let Some(mut gs) = gs() else { return };
        let glow = DrawState {
            fog: Some(piney_render::Fog { f: 0x40, colour: [0, 0, 200] }),
            ..DrawState::sprite(Blend::ADD, None)
        };
        let v = |x, y| Vertex { x, y, rgba: Rgba::new(0, 0, 0, 0x80), ..Default::default() };
        let mut frame = Frame::new();
        frame.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state: glow,
            verts: vec![v(0.0, 0.0), v(512.0, 448.0)],
        }));
        let mut at = |drawn: piney_render::Drawn, colour| {
            let mut looks = piney_render::Looks::default();
            looks.fog[drawn as usize] = colour;
            gs.set_looks(looks);
            gs.render(&frame);
            let img = gs.read_back();
            pixel(&img, gs.target_size().0, 100, 100)
        };
        use piney_render::Drawn::{Added, Mixed};
        let fogged = at(Added, None);
        assert!(fogged[0] == 0 && fogged[2] > 100, "{fogged:?}");
        assert_eq!(at(Added, Some([0; 3]))[..3], [0, 0, 0]);
        assert!(at(Added, Some([200, 0, 0]))[0] > 100);
        assert_eq!(at(Mixed, Some([0; 3])), fogged, "another way of drawing");
    }

    #[test]
    fn present_letterboxes_and_keeps_values() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        frame.clear = Rgba::new(0x33, 0x66, 0x99, 0);
        gs.render(&frame);
        let at = presented(&gs, 800, 450, Pcrtc::default());
        // 450 high at 4:3 is 600 wide: bars of 100 each side.
        assert_eq!(at(50, 225), [0, 0, 0]);
        assert_eq!(at(750, 225), [0, 0, 0]);
        let mid = at(400, 225);
        for (got, want) in mid.iter().zip([0x33u8, 0x66, 0x99]) {
            assert!(got.abs_diff(want) <= 1, "{mid:?}");
        }
    }

    /// The display offset moves the picture inside its 4:3 box, and black
    /// shows where it left: an eighth across and down is 75 pixels of 600
    /// and 56 of 450 (rounded).
    #[test]
    fn present_moves_the_picture_by_the_display_offset() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        frame.clear = Rgba::new(0x33, 0x66, 0x99, 0);
        gs.render(&frame);
        let at = presented(&gs, 600, 450, Pcrtc { offset: [64.0, 56.0], ..Pcrtc::default() });
        assert_eq!(at(70, 225), [0, 0, 0], "left of the moved picture");
        assert_eq!(at(300, 52), [0, 0, 0], "above it");
        for p in [at(80, 225), at(300, 60), at(599, 449)] {
            for (got, want) in p.iter().zip([0x33u8, 0x66, 0x99]) {
                assert!(got.abs_diff(want) <= 1, "{p:?}");
            }
        }
    }

    /// With the deflicker, each line is merged with the one above it at
    /// PMODE.ALP 127: a white line on black comes out in two rows of about
    /// half, the first a little brighter. A movie's frame (field mode) is not
    /// merged.
    #[test]
    fn present_merges_the_line_above_in_frame_mode() {
        let Some(mut gs) = gs() else { return };
        let line = |field_mode| {
            let mut frame = Frame::new();
            frame.clear = Rgba::new(0, 0, 0, 0);
            frame.field_mode = field_mode;
            let opaque = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, None) };
            frame.cmds.push(rect(0.0, 200.0, 512.0, 201.0, Rgba::new(0xff, 0xff, 0xff, 0x80), opaque));
            frame
        };
        // 448 rows high: a row of the frame is a row of the window.
        let (w, h) = (640, 448);
        let on = Pcrtc { deflicker: true, ..Pcrtc::default() };
        gs.render(&line(false));
        let sharp = presented(&gs, w, h, Pcrtc::default());
        assert_eq!([sharp(320, 199)[0], sharp(320, 200)[0], sharp(320, 201)[0]], [0, 255, 0]);
        let at = presented(&gs, w, h, on);
        let rows = [at(320, 199)[0], at(320, 200)[0], at(320, 201)[0], at(320, 202)[0]];
        assert!(rows[0] == 0 && rows[3] == 0, "{rows:?}");
        assert!(rows[1].abs_diff(128) <= 1 && rows[2].abs_diff(127) <= 1, "{rows:?}");
        gs.render(&line(true));
        let movie = presented(&gs, w, h, on);
        assert_eq!([movie(320, 200)[0], movie(320, 201)[0]], [255, 0]);
    }

    /// A picture larger than its window is averaged down, every pixel of it
    /// counted by how much of the window's it covers: white from a quarter
    /// into a window pixel leaves that one three quarters white, at any
    /// render scale. A sampler reads four texels, and misses the edge at 8.
    #[test]
    fn present_averages_a_picture_larger_than_its_window() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        frame.clear = Rgba::new(0, 0, 0, 0);
        let opaque = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, None) };
        // 100.25 of the frame's pixels: a quarter into window pixel 100.
        frame.cmds.push(rect(100.25, 0.0, 512.0, 448.0, Rgba::new(0xff, 0xff, 0xff, 0x80), opaque));
        let stretched = Pcrtc { shape: piney_render::Shape::Stretched, ..Pcrtc::default() };
        for (scale, (w, h)) in [(4, (512, 448)), (8, (512, 448)), (8, (1024, 896))] {
            gs.set_scale(scale);
            gs.render(&frame);
            let at = presented(&gs, w, h, stretched);
            let k = w / 512;
            // What of the edge's window pixel is white, and its neighbours.
            let edge = 100.25 * k as f32;
            let white = 255.0 * (1.0 - edge.fract());
            let x = edge as u32;
            let row = [at(x - 1, 200)[0], at(x, 200)[0], at(x + 1, 200)[0]];
            assert!(row[0] == 0 && row[2] == 255, "scale {scale} on {w}: {row:?}");
            assert!((f32::from(row[1]) - white).abs() <= 2.0, "scale {scale} on {w}: {row:?}, not {white}");
        }
    }

    /// Scaled up by more than 2, a 1-pixel line keeps a pure core wherever
    /// it falls against the window's pixels (sharp bilinear). Plain
    /// bilinear at this scale greys some lines' peaks, which is what made
    /// the desktop's labels look uneven.
    #[test]
    fn present_keeps_thin_lines_whole() {
        let Some(mut gs) = gs() else { return };
        let mut frame = Frame::new();
        frame.clear = Rgba::new(0, 0, 0, 0);
        let opaque = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, None) };
        let lines: Vec<u32> = (0..12).map(|k| 100 + 7 * k).collect();
        for &x in &lines {
            frame.cmds.push(rect(
                x as f32,
                0.0,
                x as f32 + 1.0,
                448.0,
                Rgba::new(0xff, 0xff, 0xff, 0x80),
                opaque.clone(),
            ));
        }
        gs.render(&frame);
        let (w, h) = (1600u32, 1200u32);
        let at = presented(&gs, w, h, Pcrtc::default());
        let src_w = gs.target_size().0 as f32;
        let scale = w as f32 / src_w;
        assert!(scale > 2.0, "scale {scale}");
        for &x in &lines {
            let lo = (x as f32 * scale).floor() as u32;
            let hi = ((x + 1) as f32 * scale).ceil() as u32;
            let peak = (lo..hi).map(|px| at(px, h / 2)[0]).max().unwrap();
            assert!(peak >= 254, "line at {x}: peak {peak} over window pixels {lo}..{hi}");
        }
    }

    /// A texture drawn with MODULATE at 0x80 comes out as stored.
    #[test]
    fn modulate_at_0x80_is_the_texture() {
        let Some(mut gs) = gs() else { return };
        let f = gs.canvas.assets.file("xddesk01").expect("xddesk01");
        let t = f.textures.iter().find(|t| t.width(0) >= 16 && t.height(0) >= 16).expect("a texture");
        let (tex, clut, tw, th) = (t.object, t.clut, t.width(0), t.height(0));
        let img = gs.canvas.assets.image("xddesk01", tex, clut, false).unwrap();
        let mut frame = Frame::new();
        let state = DrawState {
            blend: None,
            ..DrawState::sprite(
                Blend::MIX,
                Some(piney_render::TexState::modulate(TexRef::Ccs { file: "xddesk01".into(), texture: tex, clut })),
            )
        };
        let v = |x: f32, y: f32, u: f32, vv: f32| Vertex { x, y, u, v: vv, rgba: Rgba::NEUTRAL, ..Default::default() };
        frame.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state,
            verts: vec![v(0.0, 0.0, 0.0, 0.0), v(tw as f32, th as f32, tw as f32, th as f32)],
        }));
        gs.render(&frame);
        let out = gs.read_back();
        let w = gs.target_size().0;
        let mut worst = 0;
        for y in 0..th.min(64) {
            for x in 0..tw.min(64) {
                let got = pixel(&out, w, x, y);
                let i = ((y * tw + x) * 4) as usize;
                for (g, want) in got.iter().zip(&img.rgba[i..i + 3]) {
                    worst = worst.max((i32::from(*g) - i32::from(*want)).abs());
                }
            }
        }
        assert!(worst <= 1, "worst channel difference {worst}");
    }
}
