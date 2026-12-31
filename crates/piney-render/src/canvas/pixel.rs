//! The GS's pixel stage: `pixel.wgsl` and the state wgpu is given with it.
//! Every renderer's vertices end here, so a pixel comes out the same whoever
//! worked its triangle out.

use std::collections::HashMap;

use crate::{AlphaTest, Blend, BlendAlpha, BlendColour, DepthFog, Fog, Gpu, TexFunc, ZTest};

/// The frame buffer's format: 8-bit channels in the art's own gamma.
pub const TARGET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The Z buffer's: GS Z over 2^32.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// The per-command pixel state the shader reads, packed into one word:
/// bits 0-1 TFX, 2 TCC, 3 textured, 4 alpha test on, 5-7 its method, 8-15
/// its reference, 16-17 AFAIL, 18 fog, 19 passing pixels discarded, 20 the
/// fog's F each vertex's own, 21 REGION_REPEAT, 22 a scaled copy of the
/// frame, 23 and 24 a point-sampled one, 25 cut at the near plane (a vertex
/// stage's own to set), 26 and 27 a picture for an unfiltered texture, 28-29
/// how often it was doubled, 30 the fog's F each pixel's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Params(pub u32);

impl Params {
    /// PRIM.FGE: the fog stage runs.
    pub const FOG: u32 = 1 << 18;
    /// F from `VOut.fog_f`, which is times w.
    pub const DEPTH_FOG: u32 = 1 << 20;
    /// The texel at `(texel & MIN) | MAX` of `VOut.region`, unfiltered.
    pub const REGION: u32 = 1 << 21;
    /// The texture is the frame at the game's size, read as the smaller copy
    /// [`crate::TexRef::ScaledFrame`] of `VOut.region`'s size would be.
    pub const SCALED: u32 = 1 << 22;
    /// The texture is the frame at full size, read as the point-sampled
    /// copy [`crate::TexRef::SampledFrame`] of `VOut.region`'s size would
    /// be; with [`Params::SAMPLED_NEAREST`], that copy read unfiltered.
    pub const SAMPLED: u32 = 1 << 23;
    pub const SAMPLED_NEAREST: u32 = 1 << 24;
    /// Not the GS's: a player's picture in place of a texture it reads
    /// unfiltered, a pixel's corner in the texel it shows. The picture is
    /// read smoothly, so from the middle of what the pixel covers.
    pub const MIDDLE: u32 = 1 << 26;
    /// And only from the part of it `VOut.region` tells.
    pub const WITHIN: u32 = 1 << 27;
    /// How often the picture is the texture doubled, two bits. The parts of
    /// a texel at a sheet's seam have some of its neighbour, and its mean
    /// only together: they are read from its middle.
    pub const DOUBLED: u32 = 28;
    /// The most they hold.
    pub const MOST_DOUBLED: u32 = 3;
    /// With [`Params::DEPTH_FOG`], and not the GS's: `VOut.fog_f` is F by the
    /// pixel's own depth, not times w, and `VOut.region` has the least and the
    /// most it may be ([`fog_ends`]). A triangle of a mod's model may be as
    /// long as a street, and F straight across the screen from its corners is
    /// nothing like the depth between them.
    pub const EVEN_FOG: u32 = 1 << 30;

    /// The same, with a failing alpha test discarding the pixel: the first
    /// pass of an FB_ONLY draw, colour and Z.
    pub fn fail_discards(self) -> Params {
        Params(self.0 & !(3 << 16))
    }

    /// The same, keeping only the pixels that fail the alpha test: the
    /// second pass of an FB_ONLY draw, colour only.
    pub fn pass_discards(self) -> Params {
        Params(self.0 | 1 << 19)
    }

    pub fn new(texture: Option<(TexFunc, bool)>, test: AlphaTest) -> Params {
        let mut p = 0;
        if let Some((func, use_alpha)) = texture {
            p |= func as u32 | u32::from(use_alpha) << 2 | 1 << 3;
        }
        if let AlphaTest::On { method, reference, fail } = test {
            p |= 1 << 4 | (method as u32) << 5 | u32::from(reference) << 8 | (fail as u32) << 16;
        }
        Params(p)
    }
}

/// What every vertex of a draw carries to the pixel stage: `VOut`'s
/// `params`, `fog` and `region`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Carried {
    pub params: Params,
    /// [`fog_word`]'s.
    pub fog: u32,
    /// With [`Params::REGION`]: REGION_REPEAT's MINU/MINV in bits 0-15 and
    /// MAXU/MAXV in 16-31 (the same both ways). With [`Params::SCALED`] or
    /// [`Params::SAMPLED`]: the smaller copy's width in bits 0-15, its height
    /// in 16-31. With [`Params::WITHIN`]: the first and the last of the
    /// texture's 256 columns and rows, a byte each: left, top, right, bottom.
    /// With [`Params::EVEN_FOG`]: [`fog_ends`]'s.
    pub region: u32,
}

/// The least and the most of `fog`'s F, a byte each.
pub fn fog_ends(fog: &DepthFog) -> u32 {
    let [min, max] = [fog.min, fog.max].map(|f| f.clamp(0.0, 255.0) as u32);
    max << 8 | min
}

/// The fog word of `VOut.fog`.
pub fn fog_word(fog: Option<Fog>) -> u32 {
    fog.map_or(0, |f| {
        u32::from(f.f) << 24 | u32::from(f.colour[2]) << 16 | u32::from(f.colour[1]) << 8 | u32::from(f.colour[0])
    })
}

/// What a pipeline is made for: the blend, the depth test and whether Z is
/// written.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PipeKey {
    pub blend: Option<Blend>,
    pub test: ZTest,
    /// Z writes.
    pub write: bool,
}

/// A vertex stage with the pixel stage after it, and the pipelines made of
/// the two so far.
pub struct Stage {
    label: &'static str,
    module: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
    vertices: Option<wgpu::VertexBufferLayout<'static>>,
    pipelines: HashMap<PipeKey, wgpu::RenderPipeline>,
}

impl Stage {
    /// `source` holds the entry point `vs`, which returns `pixel.wgsl`'s
    /// `VOut`, and reads `vertices`; `groups` are its bind groups, the
    /// texture's first ([`Textures::layout`](super::Textures::layout)).
    pub fn new(
        gpu: &Gpu,
        label: &'static str,
        source: &str,
        groups: &[Option<&wgpu::BindGroupLayout>],
        vertices: Option<wgpu::VertexBufferLayout<'static>>,
    ) -> Stage {
        let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(format!("{}\n{source}", include_str!("pixel.wgsl")).into()),
        });
        let layout = gpu.device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: groups,
            immediate_size: 0,
        });
        Stage { label, module, layout, vertices, pipelines: HashMap::new() }
    }

    /// Make `key`'s pipeline unless it is made.
    pub fn prepare(&mut self, gpu: &Gpu, key: PipeKey) {
        if !self.pipelines.contains_key(&key) {
            let made = self.make(&gpu.device, key);
            self.pipelines.insert(key, made);
        }
    }

    /// `key`'s pipeline, once [`Stage::prepare`]d.
    pub fn pipeline(&self, key: &PipeKey) -> &wgpu::RenderPipeline {
        &self.pipelines[key]
    }

    /// How many are made.
    pub fn made(&self) -> usize {
        self.pipelines.len()
    }

    fn make(&self, device: &wgpu::Device, key: PipeKey) -> wgpu::RenderPipeline {
        let buffers = std::slice::from_ref(&self.vertices);
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(&self.layout),
            vertex: wgpu::VertexState {
                module: &self.module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: if self.vertices.is_some() { buffers } else { &[] },
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                // The GS does not cull.
                cull_mode: None,
                ..Default::default()
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(key.write),
                depth_compare: Some(depth_compare(key.test)),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &self.module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: TARGET_FORMAT,
                    blend: key.blend.map(blend_state),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

/// The GS blend `((A - B) * C >> 7) + D` as a wgpu blend state, where the
/// shader writes alpha as As / 0x80 (so C's factors are 0x80 = 1.0) and the
/// blend constant is FIX / 0x80. The forms the hardware can express exactly
/// are all the ones the game's tables use; anything else falls back to the
/// nearest.
pub fn blend_state(b: Blend) -> wgpu::BlendState {
    use BlendColour::{Dest, Source, Zero};
    use wgpu::{BlendComponent, BlendFactor as F, BlendOperation as Op};
    let (c, one_minus_c) = match b.c {
        BlendAlpha::Source => (F::SrcAlpha, F::OneMinusSrcAlpha),
        BlendAlpha::Dest => (F::DstAlpha, F::OneMinusDstAlpha),
        BlendAlpha::Fix => (F::Constant, F::OneMinusConstant),
    };
    let colour = |src_factor, dst_factor, operation| BlendComponent { src_factor, dst_factor, operation };
    let component = match (b.a, b.b, b.d) {
        // A = B: D alone.
        (a, bb, Source) if a == bb => colour(F::One, F::Zero, Op::Add),
        (a, bb, Dest) if a == bb => colour(F::Zero, F::One, Op::Add),
        (a, bb, Zero) if a == bb => colour(F::Zero, F::Zero, Op::Add),
        (Source, Dest, Dest) => colour(c, one_minus_c, Op::Add),
        (Source, Zero, Dest) => colour(c, F::One, Op::Add),
        (Source, Zero, Zero) => colour(c, F::Zero, Op::Add),
        (Zero, Source, Dest) => colour(c, F::One, Op::ReverseSubtract),
        (Dest, Zero, Source) => colour(F::One, c, Op::Add),
        (Dest, Source, Source) => colour(one_minus_c, c, Op::Add),
        (Source, Dest, Zero) => colour(c, c, Op::Subtract),
        (Dest, Source, Zero) => colour(c, c, Op::ReverseSubtract),
        (Zero, Dest, Source) => colour(F::One, c, Op::Subtract),
        (Dest, Zero, Zero) => colour(F::Zero, c, Op::Add),
        (Zero, Dest, Dest) => colour(F::Zero, one_minus_c, Op::Add),
        (Zero, Source, Zero) => colour(F::Zero, F::Zero, Op::Add),
        // (Cs - Cd) * C + Cs and (Cd - Cs) * C + Cd need a factor above 1;
        // drawn as plain transparency.
        _ => colour(c, one_minus_c, Op::Add),
    };
    // The frame buffer's alpha is written as it is (the GS does not blend
    // alpha).
    wgpu::BlendState { color: component, alpha: colour(F::One, F::Zero, Op::Add) }
}

/// wgpu's compare for a GS depth test: depth runs the GS's way, larger
/// nearer.
pub fn depth_compare(t: ZTest) -> wgpu::CompareFunction {
    match t {
        ZTest::Never => wgpu::CompareFunction::Never,
        ZTest::Always => wgpu::CompareFunction::Always,
        ZTest::GEqual => wgpu::CompareFunction::GreaterEqual,
        ZTest::Greater => wgpu::CompareFunction::Greater,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{AlphaFail, Compare};

    #[test]
    fn table_blends_are_exact_forms() {
        use wgpu::{BlendFactor as F, BlendOperation as Op};
        let mix = blend_state(Blend::MIX).color;
        assert_eq!((mix.src_factor, mix.dst_factor, mix.operation), (F::SrcAlpha, F::OneMinusSrcAlpha, Op::Add));
        let sub = blend_state(Blend::SUB).color;
        assert_eq!((sub.src_factor, sub.dst_factor, sub.operation), (F::SrcAlpha, F::One, Op::ReverseSubtract));
        // `(Cs - Cd) * FIX + Cd` with FIX 0x80, a constant of 1.0: Cs.
        let rep = blend_state(Blend::REPLACE).color;
        assert_eq!((rep.src_factor, rep.dst_factor), (F::Constant, F::OneMinusConstant));
        let dm = blend_state(Blend::DEST_MUL).color;
        assert_eq!((dm.src_factor, dm.dst_factor), (F::One, F::SrcAlpha));
        let af = blend_state(Blend::ADD_FIX).color;
        assert_eq!((af.src_factor, af.dst_factor), (F::Constant, F::One));
    }

    #[test]
    fn params_pack() {
        let p = Params::new(
            Some((TexFunc::Modulate, true)),
            AlphaTest::On { method: Compare::GEqual, reference: 0x40, fail: AlphaFail::Keep },
        );
        assert_eq!(p.0, 0b100 | 0b1000 | 0b1_0000 | 5 << 5 | 0x40 << 8);
    }
}
