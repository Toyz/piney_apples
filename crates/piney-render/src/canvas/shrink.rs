//! Not the GS's: a frame drawn larger, brought back to the game's own size
//! for a smaller copy of it ([`crate::TexRef::ScaledFrame`]). A texel of that
//! copy is read from four pixels. Of a frame drawn larger those are a small
//! part of what the texel stands for, and what is made of such texels, the
//! far blur of a field, flickers as the picture moves.

use super::pixel::TARGET_FORMAT;
use crate::Gpu;

const SHADER: &str = r#"
override K: u32;
@group(0) @binding(0) var frame: texture_2d<f32>;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    // The mean of the K by K pixels one of the game's is drawn as.
    let first = vec2<u32>(p.xy) * K;
    var sum = vec4<f32>(0.0);
    for (var y = 0u; y < K; y++) {
        for (var x = 0u; x < K; x++) {
            sum += textureLoad(frame, first + vec2<u32>(x, y), 0);
        }
    }
    return sum / f32(K * K);
}
"#;

/// The pipeline for the scale it was last asked for.
#[derive(Default)]
pub(super) struct Shrink(Option<(u32, wgpu::RenderPipeline)>);

impl Shrink {
    /// `frame`, `scale` times the size of `to` each way, into `to`.
    pub fn run(
        &mut self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        frame: &wgpu::TextureView,
        to: &wgpu::Texture,
        scale: u32,
    ) {
        let kept = self.0.take().filter(|(k, _)| *k == scale);
        let (_, pipeline) = self.0.insert(kept.unwrap_or_else(|| (scale, pipeline(&gpu.device, scale))));
        let group = gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shrink"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(frame) }],
        });
        let view = to.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shrink"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn pipeline(device: &wgpu::Device, scale: u32) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("shrink"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("shrink"),
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("K", f64::from(scale))],
                ..Default::default()
            },
            targets: &[Some(TARGET_FORMAT.into())],
        }),
        multiview_mask: None,
        cache: None,
    })
}
