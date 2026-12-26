//! The finished picture on a window, as the console's display circuits
//! show it on a television.

use wgpu::util::DeviceExt;

use crate::Renderer;

const PRESENT: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;
// The display circuits: the picture moved this much of its own size (x,
// y); read circuit 1's share (z) of the merge with the picture a line (w)
// lower.
@group(0) @binding(2) var<uniform> crtc: vec4<f32>;

struct P {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> P {
    let x = f32(i & 1u) * 4.0 - 1.0;
    let y = f32(i >> 1u) * 4.0 - 1.0;
    var o: P;
    o.pos = vec4<f32>(x, y, 0.0, 1.0);
    o.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return o;
}

// The frame buffer's values are what the television shows; an sRGB surface
// encodes what it is given, so give it the linear value that encodes back
// to them.
fn to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

// Sharp bilinear: each frame-buffer pixel is a solid block at any window
// size, and only the one-window-pixel seam between two blocks is blended.
// Plain bilinear at the 4:3 stretch's non-integer scale draws a 1-pixel
// stroke crisp in one place and smeared over two pixels in another, so text
// such as the desktop's icon labels looks uneven. At a whole-number scale
// this samples texel centres exactly; at scale 1 it is plain bilinear.
fn sharp(texel: vec2<f32>, step: vec2<f32>, size: vec2<f32>) -> vec2<f32> {
    let scale = max(vec2<f32>(1.0) / step, vec2<f32>(1.0));
    let r = vec2<f32>(0.5) - vec2<f32>(0.5) / scale;
    let d = fract(texel) - vec2<f32>(0.5);
    let f = (d - clamp(d, -r, r)) * scale + vec2<f32>(0.5);
    return (floor(texel) + f) / size;
}

// The mean of the `step` texels a window pixel covers, each by how much of
// it is covered: a picture drawn larger than its window (a high render
// scale) is anti-aliased by all it was drawn with, where four texels a
// pixel would leave its edges stepped. Up to one texel a pixel this is
// what `sharp` reads.
fn mean(texel: vec2<f32>, step: vec2<f32>, size: vec2<f32>) -> vec3<f32> {
    let lo = clamp(texel - step * 0.5, vec2<f32>(0.0), size);
    let hi = clamp(texel + step * 0.5, vec2<f32>(0.0), size);
    var sum = vec4<f32>(0.0);
    for (var y = floor(lo.y); y < hi.y; y += 1.0) {
        let high = min(hi.y, y + 1.0) - max(lo.y, y);
        for (var x = floor(lo.x); x < hi.x; x += 1.0) {
            let wide = min(hi.x, x + 1.0) - max(lo.x, x);
            let c = textureLoad(src, vec2<i32>(vec2<f32>(x, y)), 0).rgb;
            sum += vec4<f32>(c, 1.0) * wide * high;
        }
    }
    return sum.rgb / max(sum.a, 1e-6);
}

fn shown(uv: vec2<f32>) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(src));
    let texel = uv * size;
    let step = max(abs(vec2<f32>(dpdx(texel.x), dpdy(texel.y))), vec2<f32>(1e-6));
    // A hair over 1 is a derivative's rounding.
    if (all(step < vec2<f32>(1.001))) {
        return textureSampleLevel(src, samp, sharp(texel, step, size), 0.0).rgb;
    }
    return mean(texel, step, size);
}

// The frame buffer's pixel at `uv` once the display offset moved it; black
// where the moved picture leaves the screen.
fn picture(uv0: vec2<f32>) -> vec3<f32> {
    let uv = uv0 - crtc.xy;
    let c = shown(uv);
    let inside = all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0));
    return select(vec3<f32>(0.0), c, inside);
}

// The merge circuit: read circuit 2's line over circuit 1's, the line above.
fn merged(uv: vec2<f32>) -> vec3<f32> {
    if (crtc.z == 0.0) {
        return picture(uv);
    }
    let above = picture(uv - vec2<f32>(0.0, crtc.w));
    return mix(picture(uv), above, crtc.z);
}

@fragment
fn fs_srgb(p: P) -> @location(0) vec4<f32> {
    return vec4<f32>(to_linear(merged(p.uv)), 1.0);
}

@fragment
fn fs_plain(p: P) -> @location(0) vec4<f32> {
    return vec4<f32>(merged(p.uv), 1.0);
}

// An overlay: its texels as they are, blended by their alpha.
@fragment
fn fs_overlay_srgb(p: P) -> @location(0) vec4<f32> {
    let c = textureSample(src, samp, p.uv);
    return vec4<f32>(to_linear(c.rgb), c.a);
}

@fragment
fn fs_overlay_plain(p: P) -> @location(0) vec4<f32> {
    return textureSample(src, samp, p.uv);
}
"#;

/// Puts the frame buffer on a window: stretched to 4:3 as a television
/// shows 512 x 448 (or as [`Shape`] says), letterboxed in the window, scaled
/// sharp bilinear (each pixel a solid block, only the seams blended) or,
/// larger than the window, averaged down, and made linear for an sRGB
/// surface.
pub struct Presenter {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// [`Overlay`]s: drawn blended, texel for pixel.
    overlay: wgpu::RenderPipeline,
    nearest: wgpu::Sampler,
    /// [`Pcrtc`] as the shader's `crtc`.
    shift: wgpu::Buffer,
}

/// Pixels drawn over the picture at the window's own size, not the PS2
/// frame's (the port's console): `width` x `height` RGBA with straight
/// alpha, at the window's top left.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overlay {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The display's shape.
pub const DISPLAY_ASPECT: f32 = 4.0 / 3.0;

/// How the picture fills the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// 512 columns at 4:3, more of them ([`crate::Frame::widen`]) as much
    /// wider; black where the window is of another shape.
    #[default]
    Kept,
    /// Not the PS2's: pulled to the window's own shape.
    Stretched,
}

impl Shape {
    /// The part of a window of `w` by `h` a picture [`crate::Picture::wider`]
    /// takes. A wide one is a whole number of columns, so what is left of
    /// less than two is the picture's.
    fn fit(self, wider: f32, [w, h]: [f32; 2]) -> [f32; 2] {
        let aspect = DISPLAY_ASPECT * wider;
        let near = wider > 1.0 && (w / h - aspect).abs() < 2.0 * DISPLAY_ASPECT / 512.0;
        match self {
            Shape::Stretched => [w, h],
            Shape::Kept if near => [w, h],
            Shape::Kept if w / h > aspect => [h * aspect, h],
            Shape::Kept => [w, w / aspect],
        }
    }
}

impl Presenter {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("present"),
            source: wgpu::ShaderSource::Wgsl(PRESENT.into()),
        });
        let layout = present_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("present"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("present"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if format.has_srgb_suffix() { "fs_srgb" } else { "fs_plain" }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("present"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let overlay = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("overlay"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some(if format.has_srgb_suffix() { "fs_overlay_srgb" } else { "fs_overlay_plain" }),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("overlay"), ..Default::default() });
        let shift = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("present shift"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Presenter { pipeline, layout, sampler, overlay, nearest, shift }
    }

    /// Draw `renderer`'s picture into `view`, `width` x `height` pixels, as
    /// `crtc` shows it, and `overlay` over it.
    pub fn present(
        &self,
        renderer: &dyn Renderer,
        view: &wgpu::TextureView,
        width: u32,
        height: u32,
        crtc: Pcrtc,
        overlay: Option<&Overlay>,
    ) -> wgpu::CommandBuffer {
        let (gpu, picture) = (renderer.gpu(), renderer.picture());
        let device = &gpu.device;
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(picture.view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) },
                wgpu::BindGroupEntry { binding: 2, resource: self.shift.as_entire_binding() },
            ],
        });
        let merge = if crtc.deflicker && !picture.field_mode { MERGE_ALP } else { 0.0 };
        let frac = [crtc.offset[0] / (512.0 * picture.wider), crtc.offset[1] / 448.0, merge, 1.0 / 448.0];
        let bytes: Vec<u8> = frac.iter().flat_map(|v: &f32| v.to_le_bytes()).collect();
        gpu.queue.write_buffer(&self.shift, 0, &bytes);
        let (w, h) = (width.max(1) as f32, height.max(1) as f32);
        let [vw, vh] = crtc.shape.fit(picture.wider, [w, h]);
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_viewport((w - vw) / 2.0, (h - vh) / 2.0, vw, vh, 0.0, 1.0);
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
            if let Some(o) = overlay.filter(|o| o.width > 0 && o.height > 0) {
                let texture = device.create_texture_with_data(
                    &gpu.queue,
                    &wgpu::TextureDescriptor {
                        label: Some("overlay"),
                        size: wgpu::Extent3d { width: o.width, height: o.height, depth_or_array_layers: 1 },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                        view_formats: &[],
                        texture_binding_view_dimension: None,
                    },
                    wgpu::util::TextureDataOrder::LayerMajor,
                    &o.rgba,
                );
                let tv = texture.create_view(&Default::default());
                let og = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: None,
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&tv) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.nearest) },
                        wgpu::BindGroupEntry { binding: 2, resource: self.shift.as_entire_binding() },
                    ],
                });
                let (ow, oh) = (o.width.min(width.max(1)) as f32, o.height.min(height.max(1)) as f32);
                pass.set_viewport(0.0, 0.0, ow, oh, 0.0, 1.0);
                pass.set_pipeline(&self.overlay);
                pass.set_bind_group(0, &og, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        encoder.finish()
    }
}

/// How the display circuits show the frame buffer.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pcrtc {
    /// `ccSystem::SetDisplayOffset`'s move, in pixels of the 512 x 448
    /// frame.
    pub offset: [f32; 2],
    /// Read circuit 1's copy a line lower, merged as in frame mode. The
    /// game's deflicker for an interlaced TV; off, the picture is sharp as
    /// PCSX2's anti-blur shows it.
    pub deflicker: bool,
    pub shape: Shape,
}

/// PMODE.ALP in frame mode (`SetScreenModeMain`, 0x0010b51c): read circuit
/// 1's share of the merge, of 255.
const MERGE_ALP: f32 = 127.0 / 255.0;

/// A picture and its sampler, and the display offset's uniform at 2.
fn present_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("present"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 2,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::Shape::{Kept, Stretched};

    #[test]
    fn the_picture_in_its_window() {
        assert_eq!(Kept.fit(1.0, [1920.0, 1080.0]), [1440.0, 1080.0]);
        assert_eq!(Kept.fit(1.0, [600.0, 900.0]), [600.0, 450.0]);
        assert_eq!(Stretched.fit(1.0, [1920.0, 1080.0]), [1920.0, 1080.0]);
        // 85 columns more at each side is 16:9 but for a third of one.
        assert_eq!(Kept.fit(682.0 / 512.0, [1920.0, 1080.0]), [1920.0, 1080.0]);
        // The widest picture in a window wider still.
        let [w, h] = Kept.fit(928.0 / 512.0, [5120.0, 1440.0]);
        assert_eq!((w.round(), h), (3480.0, 1440.0));
    }
}
