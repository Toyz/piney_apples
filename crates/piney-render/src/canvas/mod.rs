//! What every renderer draws on: the frame and Z buffers, the textures, the
//! shadow packets, and the GS's pixel stage. A renderer resolves a frame's
//! commands here ([`Canvas::steps`]), works out their vertices its own way,
//! and draws them in order ([`Canvas::draw`]).

mod figures;
mod pictures;
pub mod pixel;
mod resolve;
mod shadow;
mod textures;

use std::sync::Arc;

use piney_data::archive::Archive;

pub use figures::Dressed;
pub use pictures::read_png;
pub use resolve::{Call, Draw, Shape, Step, Written};
pub use textures::{TexKey, Textures, UploadStats, sampler_index};

use crate::{Assets, Cmd, Figures, Frame, Gpu, GpuHeap, Looks, Memory, ModelDraw, Picture, Pictures, TexRef};
use pixel::{DEPTH_FORMAT, TARGET_FORMAT};
use resolve::{FrameCopy, Resolver};

struct Target {
    color: wgpu::Texture,
    view: wgpu::TextureView,
    depth: wgpu::TextureView,
    width: u32,
    height: u32,
}

/// The frame buffer, the Z buffer, and everything drawn from but geometry.
pub struct Canvas {
    gpu: Gpu,
    next_timestamps: Option<(wgpu::QuerySet, u32)>,
    pub assets: Assets,
    textures: Textures,
    target: Target,
    /// This frame's copies of the frame buffer, by [`TexKey::Copy`] index.
    copies: Vec<FrameCopy>,
    /// The shadow packets' steps ([`crate::Cmd::Shadow`]).
    shadow: shadow::ShadowGpu,
    /// The last frame's [`Frame::field_mode`].
    field_mode: bool,
    /// The last frame's [`Picture::wider`].
    wider: f32,
    /// Not the GS's: the frame buffer this many times the frame's size each
    /// way ([`crate::Renderer::set_scale`]); the draws keep the frame's
    /// coordinates.
    scale: u32,
    /// Not the GS's: how the rules want the frames drawn
    /// ([`crate::Renderer::set_looks`]).
    looks: Looks,
    /// Not the game's: what stands for its models.
    wardrobe: figures::Wardrobe,
}

impl Canvas {
    pub fn new(gpu: Gpu, assets: Assets) -> Canvas {
        let target = make_target(&gpu.device, crate::SCREEN_WIDTH.into(), crate::SCREEN_HEIGHT.into());
        Canvas {
            next_timestamps: None,
            textures: Textures::new(&gpu),
            target,
            copies: Vec::new(),
            shadow: shadow::ShadowGpu::new(&gpu, TARGET_FORMAT),
            field_mode: false,
            wider: 1.0,
            scale: 1,
            looks: Looks::default(),
            wardrobe: figures::Wardrobe::default(),
            assets,
            gpu,
        }
    }

    /// Go on with another device: the files read and the settings are kept.
    pub fn renew(&mut self, gpu: Gpu) {
        let none = Assets::new(self.assets.archive().clone());
        let assets = std::mem::replace(&mut self.assets, none);
        let smooth_far = self.textures.smooth_far();
        let (looks, wardrobe) = (std::mem::take(&mut self.looks), std::mem::take(&mut self.wardrobe));
        *self = Canvas { scale: self.scale, looks, wardrobe, ..Canvas::new(gpu, assets) };
        self.textures.set_smooth_far(smooth_far);
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn textures(&self) -> &Textures {
        &self.textures
    }

    /// The frame buffer's pixels to one of the frame's, each way.
    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// Copies of the frame buffer, scissors and the shadow packets follow;
    /// at 1 it is the GS's own size.
    pub fn set_scale(&mut self, n: u32) {
        self.scale = n.clamp(1, 8);
    }

    pub fn set_smooth_far(&mut self, on: bool) {
        self.textures.set_smooth_far(on);
    }

    pub fn set_pictures(&mut self, pictures: Pictures) {
        self.assets.set_pictures(pictures);
        self.textures.forget_pictures();
    }

    pub fn set_looks(&mut self, looks: Looks) {
        if looks.paints != self.looks.paints {
            self.assets.set_paints(looks.paints.clone());
            self.textures.forget_pictures();
        }
        if (&looks.models, &looks.beside) != (&self.looks.models, &self.looks.beside) {
            self.wardrobe.choose(looks.models.clone(), looks.beside.clone());
        }
        self.looks = looks;
    }

    pub fn set_figures(&mut self, figures: Figures) {
        self.assets.forget_figures();
        self.wardrobe.set(figures);
        self.textures.forget_files();
    }

    /// What stands for `frame`'s models, to go with it into
    /// [`Canvas::steps`].
    pub fn dress(&mut self, frame: &Frame) -> Dressed {
        let mut dressed = self.wardrobe.dress(&mut self.assets, frame);
        for (i, c) in frame.cmds.iter().enumerate() {
            if let Cmd::Model(m) = c
                && let Some(TexRef::Picture { name, .. }) = m.edits.as_ref().and_then(|e| e.tex.as_ref())
            {
                dressed.insert(i, vec![self.pictured(m, name)]);
            }
        }
        self.wardrobe.add_beside(&mut self.assets, frame, &mut dressed);
        dressed
    }

    /// `m` with the mods' own picture `name` on it, or as the game has it.
    fn pictured(&mut self, m: &ModelDraw, name: &str) -> ModelDraw {
        let there = self.textures.own_picture(&self.gpu, &self.assets, name);
        let laid = there.then(|| pictures::laid(m, self.assets.file(&m.file)?.models.get(&m.model)?)).flatten();
        laid.unwrap_or_else(|| ModelDraw { edits: None, ..m.clone() })
    }

    pub fn set_archive(&mut self, archive: Arc<Archive>) {
        self.wardrobe.set(Figures::default());
        self.assets.set_archive(archive);
        self.textures.forget_files();
    }

    /// True when the files are now looked up elsewhere, those read dropped.
    pub fn set_overlay(&mut self, overlay: Option<Arc<Archive>>) -> bool {
        let changed = self.assets.set_overlay(overlay);
        if changed {
            self.textures.forget_files();
        }
        changed
    }

    /// Begin `frame`: the frame buffer at its size, its uploads sent, and
    /// its commands resolved, first to last, what is `dressed` as that.
    pub fn steps<'a>(&mut self, frame: &'a Frame, dressed: &'a Dressed) -> Vec<Step<'a, Draw<'a>>> {
        let size = (u32::from(frame.width.max(1)), u32::from(frame.height.max(1)));
        let (width, height) = (size.0 * self.scale, size.1 * self.scale);
        if (width, height) != (self.target.width, self.target.height) {
            self.target = make_target(&self.gpu.device, width, height);
        }
        self.field_mode = frame.field_mode;
        self.wider = f32::from(frame.width) / f32::from(crate::SCREEN_WIDTH);
        let uploads = self.textures.take_uploads(&self.gpu, &self.assets, &frame.uploads);
        if !frame.reads(&crate::TexRef::Kept) {
            self.textures.forget_kept();
        }
        let mut resolver = Resolver {
            gpu: &self.gpu,
            assets: &mut self.assets,
            textures: &mut self.textures,
            looks: &self.looks,
            size,
            uploads,
            copies: Vec::new(),
        };
        let steps = resolver.steps(frame, dressed);
        self.copies = resolver.copies;
        steps
    }

    /// Mark just the next draw's commands, excluding the queue's earlier uploads
    /// and the window's later presentation. The caller supplies a timestamp
    /// query pair on a device with TIMESTAMP_QUERY_INSIDE_ENCODERS.
    pub fn timestamp_next_draw(&mut self, queries: &wgpu::QuerySet, first: u32) {
        self.next_timestamps = Some((queries.clone(), first));
    }

    /// Draw `frame`'s `steps`, `shape` setting each draw's pipeline and
    /// vertices and drawing them. The draws between two frame-buffer copies
    /// or shadow packets are one render pass; the first clears, the rest keep
    /// the picture and the Z buffer.
    pub fn draw<G>(
        &mut self,
        frame: &Frame,
        steps: &[Step<'_, (Call, G)>],
        mut shape: impl FnMut(&mut wgpu::RenderPass<'_>, &Call, &G),
    ) {
        let (width, height, k) = (self.target.width, self.target.height, self.scale);
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let timestamps = self.next_timestamps.take();
        if let Some((queries, first)) = &timestamps {
            encoder.write_timestamp(queries, *first);
        }
        // The last frame's picture, taken before this frame clears it.
        if frame.reads_previous() {
            let previous = self.textures.previous(&self.gpu, (width, height));
            copy_region(&mut encoder, &self.target.color, previous, 0, 0, width, height);
        }
        let copies = self.copies.iter().map(|c| {
            let within = |at: i32, len: u32, max: u32| at >= 0 && (at as u32 + len) * k <= max;
            ((c.width * k, c.height * k), within(c.x, c.width, width) && within(c.y, c.height, height))
        });
        self.textures.make_copies(&self.gpu, copies);
        self.shadow.begin();
        let [r, g, b, _] = frame.clear.0.map(|c| f64::from(c) / 255.0);
        let mut clear = Some(wgpu::Color { r, g, b, a: 0.0 });
        for run in steps.split_inclusive(|s| !matches!(s, Step::Draw(_))) {
            let draws = run.iter().filter_map(|s| if let Step::Draw(d) = s { Some(d) } else { None });
            if clear.is_some() || draws.clone().next().is_some() {
                let mut pass = self.pass(&mut encoder, clear.take());
                for (call, geometry) in draws {
                    if self.set(&mut pass, call) {
                        shape(&mut pass, call, geometry);
                    }
                }
            }
            match run.last() {
                Some(&Step::Copy(n)) => {
                    let c = &self.copies[n];
                    let (x, y) = (c.x * k as i32, c.y * k as i32);
                    let to = self.textures.copy(n);
                    copy_region(&mut encoder, &self.target.color, to, x, y, c.width * k, c.height * k);
                }
                Some(Step::Shadow(sh)) => {
                    let Target { view, depth, .. } = &self.target;
                    let target = shadow::Target { frame: view, depth, size: (width, height), scale: k };
                    self.shadow.run(&self.gpu, &mut encoder, target, sh);
                }
                _ => {}
            }
        }
        // A frame of nothing is its clear colour.
        if clear.is_some() {
            self.pass(&mut encoder, clear);
        }
        if let Some((queries, first)) = &timestamps {
            encoder.write_timestamp(queries, first + 1);
        }
        self.gpu.queue.submit([encoder.finish()]);
    }

    /// A pass over the frame, cleared to `clear` or going on from the last.
    fn pass<'e>(&self, encoder: &'e mut wgpu::CommandEncoder, clear: Option<wgpu::Color>) -> wgpu::RenderPass<'e> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("gs"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: clear.map_or(wgpu::LoadOp::Load, wgpu::LoadOp::Clear),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.target.depth,
                // GS Z 0, the farthest.
                depth_ops: Some(wgpu::Operations {
                    load: clear.map_or(wgpu::LoadOp::Load, |_| wgpu::LoadOp::Clear(0.0)),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// Set `pass` up for a draw but for its pipeline and vertices; false
    /// where its scissor leaves nothing.
    fn set(&self, pass: &mut wgpu::RenderPass<'_>, call: &Call) -> bool {
        // SCISSOR_1, inclusive, within the frame buffer.
        let (k, s) = (self.scale, call.scissor);
        let at = |v: u32, max: u32| (v * k).min(max);
        let (x0, y0) = (at(s.x0.into(), self.target.width), at(s.y0.into(), self.target.height));
        let (x1, y1) = (at(u32::from(s.x1) + 1, self.target.width), at(u32::from(s.y1) + 1, self.target.height));
        if x1 <= x0 || y1 <= y0 {
            return false;
        }
        pass.set_scissor_rect(x0, y0, x1 - x0, y1 - y0);
        pass.set_bind_group(0, self.textures.group(call.tex.as_ref(), call.sampler), &[]);
        let fix = f64::from(call.fix) / 128.0;
        pass.set_blend_constant(wgpu::Color { r: fix, g: fix, b: fix, a: fix });
        true
    }

    pub fn picture(&self) -> Picture<'_> {
        Picture { view: &self.target.view, field_mode: self.field_mode, wider: self.wider }
    }

    /// The picture put aside, for the frames from here on to draw as
    /// [`TexRef::Kept`](crate::TexRef::Kept); it goes with the first that
    /// does not. It stays on the GPU: as an upload it would be up to 78 MB
    /// for every one of them to copy and sum.
    pub fn keep(&mut self) {
        let (width, height) = self.target_size();
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        let to = self.textures.keep(&self.gpu, (width, height));
        copy_region(&mut encoder, &self.target.color, to, 0, 0, width, height);
        self.gpu.queue.submit([encoder.finish()]);
    }

    pub fn target_size(&self) -> (u32, u32) {
        (self.target.width, self.target.height)
    }

    pub fn read_back(&self) -> Vec<u8> {
        let (width, height) = (self.target.width, self.target.height);
        if self.gpu.lost() {
            return [0, 0, 0, 255].repeat((width * height) as usize);
        }
        let row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let readback = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: u64::from(row * height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &self.target.color,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &readback,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
        self.gpu.queue.submit([encoder.finish()]);
        readback.map_async(wgpu::MapMode::Read, .., |_| {});
        let polled = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
        // A lost device reads back black.
        let black = || [0, 0, 0, 255].repeat((width * height) as usize);
        let Ok(data) = polled.map_err(|_| ()).and_then(|_| readback.get_mapped_range(..).map_err(|_| ())) else {
            return black();
        };
        let mut out = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height as usize {
            out.extend_from_slice(&data[y * row as usize..y * row as usize + width as usize * 4]);
        }
        // The frame buffer's alpha is the GS's, not an opacity.
        out.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p[3] = 255);
        out
    }

    /// What it holds; the vertices and pipelines are the renderer's to add.
    pub fn memory(&self) -> Memory {
        let (file_textures, uploads) = self.textures.held();
        let (files, file_bytes) = self.assets.held();
        let gpu = self.gpu.device.generate_allocator_report().map(|r| GpuHeap {
            allocated: r.total_allocated_bytes,
            reserved: r.total_reserved_bytes,
            blocks: r.blocks.len(),
            allocations: r.allocations.len(),
        });
        Memory {
            file_textures,
            uploads,
            pictures: self.textures.pictures(),
            texture_bytes: self.textures.bytes(),
            target_bytes: 8 * u64::from(self.target.width) * u64::from(self.target.height),
            vertex_bytes: 0,
            pipelines: 0,
            files,
            file_bytes,
            gpu,
        }
    }
}

fn make_target(device: &wgpu::Device, width: u32, height: u32) -> Target {
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let color = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frame buffer"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let depth_texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("z buffer"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        // The shadow packets read it.
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let depth = depth_texture.create_view(&Default::default());
    let view = color.create_view(&Default::default());
    Target { color, view, depth, width, height }
}

/// Copy the `width` x `height` rectangle of `src` at (`x`, `y`) to the
/// corner of `dst`, texel (0, 0) from pixel (`x`, `y`); what lies outside
/// `src` is left as `dst` has it.
fn copy_region(
    encoder: &mut wgpu::CommandEncoder,
    src: &wgpu::Texture,
    dst: &wgpu::Texture,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
) {
    let clip = |at: i32, len: u32, size: u32| {
        let lo = at.max(0) as i64;
        let hi = (i64::from(at) + i64::from(len)).min(i64::from(size));
        (hi > lo).then(|| (lo as u32, (lo - i64::from(at)) as u32, (hi - lo) as u32))
    };
    let (Some((sx, dx, w)), Some((sy, dy, h))) = (clip(x, width, src.width()), clip(y, height, src.height())) else {
        return;
    };
    encoder.copy_texture_to_texture(
        wgpu::TexelCopyTextureInfo {
            texture: src,
            mip_level: 0,
            origin: wgpu::Origin3d { x: sx, y: sy, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyTextureInfo {
            texture: dst,
            mip_level: 0,
            origin: wgpu::Origin3d { x: dx, y: dy, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
}
