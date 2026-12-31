//! A frame's commands resolved: which texture, palette and pixel state each
//! draws with, the frame-buffer copies they ask for, and in what order.
//! What is left to a renderer is the shapes: its vertices.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use piney_data::model::Model;

use super::figures::Dressed;
use super::pixel::{Carried, Params, PipeKey, fog_ends, fog_word};
use super::textures::{TexKey, Textures, sampler_index, smooth_sampler};
use crate::assets::File;
use crate::{
    AlphaFail, AlphaTest, Assets, Cmd, Compare, Drawn, Filter, Fog, Frame, Gpu, Looks, MmatDraw, ModelDraw, Prim,
    Scissor, ShadowPass, TexRef, Vertex, Wrap,
};

/// One step of drawing a frame, `D` being a draw.
pub enum Step<'a, D> {
    Draw(D),
    /// The frame buffer so far into this frame's copy `n`.
    Copy(usize),
    Shadow(&'a ShadowPass),
}

/// What the GPU is set to for a draw.
#[derive(Clone, Debug)]
pub struct Call {
    pub pipe: PipeKey,
    pub tex: Option<TexKey>,
    /// Its place among the samplers ([`sampler_index`]).
    pub sampler: usize,
    /// ALPHA's FIX, the blend constant.
    pub fix: u8,
    pub scissor: Scissor,
}

/// A draw, all but its vertices.
pub struct Draw<'a> {
    pub call: Call,
    pub carried: Carried,
    /// A pixel failing the alpha test keeps its colour but not its Z (AFAIL
    /// FB_ONLY), which takes two passes. The GS writes Z pixel by pixel in
    /// drawing order, so a model's nearer layer hides the farther ones drawn
    /// after it. The passing pixels are drawn first, with Z, in their order
    /// ([`Params::fail_discards`]); the failing ones then add their colour
    /// without Z ([`Params::pass_discards`]). Only where a failing pixel meets
    /// a passing one drawn after it in the same draw is the order not the GS's.
    pub fb_only: bool,
    pub shape: Shape<'a>,
}

/// What a draw's vertices are made from.
pub enum Shape<'a> {
    /// `size`: its texture's, which its texel coordinates count.
    Prim { prim: Cow<'a, Prim>, size: Option<(u32, u32)> },
    /// A mesh of `model.model` in `file`, which holds it.
    Mmat { file: Arc<File>, model: &'a ModelDraw, mmat: &'a MmatDraw },
}

/// What the EE wrote over a mesh's stored vertices before a draw: the
/// targets `ccMorpher` blends, then [`VertexEdits`](crate::VertexEdits); None
/// for what it left as the file has it.
#[derive(Default)]
pub struct Written {
    pub positions: Option<Vec<[i16; 3]>>,
    pub colours: Option<Vec<[u8; 4]>>,
    pub uvs: Option<Vec<[u16; 2]>>,
}

impl Written {
    /// What `m` has written over its mesh `d` of `file`.
    pub fn of(file: &File, m: &ModelDraw, d: &MmatDraw) -> Written {
        let mut w = Written::default();
        let Some(model) = file.models.get(&m.model) else { return w };
        let Some(mm) = model.mmats.get(d.index as usize) else { return w };
        let targets: Vec<(&Model, f32)> =
            m.morph.iter().filter_map(|&(t, w)| file.models.get(&t).map(|t| (t, w))).collect();
        if !targets.is_empty() {
            w.positions = model.morph(d.index as usize, &targets);
        }
        let Some(e) = &m.edits else { return w };
        for &(_, v, z) in e.z.iter().filter(|e| e.0 == d.index) {
            if let Some(p) = w.positions.get_or_insert_with(|| mm.positions.clone()).get_mut(v as usize) {
                p[2] = z;
            }
        }
        for &(_, v, rgb) in e.rgb.iter().filter(|e| e.0 == d.index) {
            if let Some(c) = w.colours.get_or_insert_with(|| mm.colours.clone()).get_mut(v as usize) {
                c[..3].copy_from_slice(&rgb);
            }
        }
        for &(_, v, st) in e.st.iter().filter(|e| e.0 == d.index) {
            if let Some(uv) = w.uvs.get_or_insert_with(|| mm.uvs.clone()).get_mut(v as usize) {
                *uv = st;
            }
        }
        w
    }

    /// Whether the mesh is as the file has it.
    pub fn is_nothing(&self) -> bool {
        self.positions.is_none() && self.colours.is_none() && self.uvs.is_none()
    }
}

/// A copy of the target's rectangle, in the frame's pixels.
pub(super) struct FrameCopy {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    /// Brought back to the frame's own size where it is drawn larger.
    pub own_size: bool,
}

impl FrameCopy {
    /// What a frame-buffer texture copies of a `frame`-sized buffer, and how
    /// its texels are read: the rectangle as it is, or the whole frame, the
    /// pixel stage reading it through the smaller texture's grid.
    fn of(tex: &TexRef, frame: (u32, u32)) -> Option<FrameCopy> {
        match *tex {
            TexRef::FrameBuffer { x, y, width, height } => Some(FrameCopy {
                x: x.into(),
                y: y.into(),
                width: width.max(1).into(),
                height: height.max(1).into(),
                own_size: false,
            }),
            TexRef::ScaledFrame { .. } | TexRef::SampledFrame { .. } => Some(FrameCopy {
                x: 0,
                y: 0,
                width: frame.0,
                height: frame.1,
                own_size: matches!(tex, TexRef::ScaledFrame { .. }),
            }),
            _ => None,
        }
    }
}

/// The two halves of a region word.
fn halves(low: u16, high: u16) -> u32 {
    u32::from(low) | u32::from(high) << 16
}

/// The pixel stage's bits and region word for a texture it reads its own way.
fn region(tex: &TexRef, filter: Filter, wrap: Wrap) -> (u32, u32) {
    match (tex, wrap) {
        (&TexRef::ScaledFrame { width, height }, _) => (Params::SCALED, halves(width, height)),
        (&TexRef::SampledFrame { width, height }, _) => {
            let nearest = if filter == Filter::Nearest { Params::SAMPLED_NEAREST } else { 0 };
            (Params::SAMPLED | nearest, halves(width, height))
        }
        (_, Wrap::Region { mask, fix }) => (Params::REGION, halves(mask, fix)),
        _ => (0, 0),
    }
}

/// Whether `test` makes the draw an FB_ONLY one ([`Draw::fb_only`]). NEVER
/// with FB_ONLY (the blended models') takes the Z writes off `pipe` instead:
/// colour always, Z never.
fn fb_only(pipe: &mut PipeKey, test: AlphaTest) -> bool {
    match test {
        AlphaTest::On { method: Compare::Never, fail: AlphaFail::FbOnly, .. } => {
            pipe.write = false;
            false
        }
        // A test that cannot fail (GEQUAL 0 is the models' usual one)
        // changes nothing.
        AlphaTest::On { method: Compare::Always, .. } | AlphaTest::On { method: Compare::GEqual, reference: 0, .. } => {
            false
        }
        AlphaTest::On { fail: AlphaFail::FbOnly, .. } => pipe.write,
        _ => false,
    }
}

/// The part of its texture `p` shows, as [`Params::WITHIN`] tells it; None
/// where it reads past the texture's edges, which then repeats.
fn part(p: &Prim, (w, h): (u32, u32)) -> Option<u32> {
    let along = |at: fn(&Vertex) -> f32, size: u32| {
        let size = size as f32;
        let (first, last) = p.verts.iter().map(at).fold((size, 0f32), |(a, b), at| (a.min(at), b.max(at)));
        // Whole texels of the texture, in 256ths of it.
        let (first, last) = (first.floor() * 256.0 / size, last.ceil() * 256.0 / size);
        let inside = p.verts.iter().all(|v| (0.0..=size).contains(&at(v)));
        // Out of range is held at a byte's ends.
        inside.then_some((first.floor() as u8, (last.ceil() - 1.0) as u8))
    };
    let ((left, right), (top, bottom)) = (along(|v| v.u, w)?, along(|v| v.v, h)?);
    Some(u32::from_le_bytes([left, top, right, bottom]))
}

/// What resolving a frame needs of the canvas.
pub(super) struct Resolver<'c> {
    pub gpu: &'c Gpu,
    pub assets: &'c mut Assets,
    pub textures: &'c mut Textures,
    pub looks: &'c Looks,
    /// The frame's size.
    pub size: (u32, u32),
    /// Its run-time textures by id.
    pub uploads: HashMap<u32, TexKey>,
    pub copies: Vec<FrameCopy>,
}

impl Resolver<'_> {
    pub fn steps<'a>(&mut self, frame: &'a Frame, dressed: &'a Dressed) -> Vec<Step<'a, Draw<'a>>> {
        let mut steps = Vec::with_capacity(frame.cmds.len());
        for (i, cmd) in frame.cmds.iter().enumerate() {
            match cmd {
                Cmd::Prim(p) => self.prim(p, &mut steps),
                Cmd::Shadow(sh) => steps.push(Step::Shadow(sh)),
                Cmd::Model(m) => match dressed.get(&i) {
                    Some(models) => models.iter().for_each(|m| self.model(m, &mut steps)),
                    None => self.model(m, &mut steps),
                },
            }
        }
        steps
    }

    /// The copy `tex` asks for, made at this step.
    fn copy<D>(&mut self, tex: &TexRef, steps: &mut Vec<Step<'_, D>>) -> Option<TexKey> {
        self.copies.push(FrameCopy::of(tex, self.size)?);
        let n = self.copies.len() - 1;
        steps.push(Step::Copy(n));
        Some(TexKey::Copy(n))
    }

    fn prim<'a>(&mut self, p: &'a Prim, steps: &mut Vec<Step<'a, Draw<'a>>>) {
        let texture = p.state.texture.as_ref();
        if texture.is_some_and(|t| t.tex == TexRef::Kept) && !self.textures.keeps() {
            return;
        }
        if let Some(TexRef::Picture { name, .. }) = texture.map(|t| &t.tex)
            && !self.textures.own_picture(self.gpu, self.assets, name)
        {
            return;
        }
        let key = texture.and_then(|ts| match &ts.tex {
            TexRef::Ccs { file, texture, clut } => {
                Some(TexKey::Ccs { file: file.clone(), texture: *texture, clut: *clut })
            }
            TexRef::Upload(id) => self.uploads.get(id).cloned(),
            TexRef::PreviousFrame => Some(TexKey::Previous),
            TexRef::Kept => Some(TexKey::Kept),
            TexRef::Picture { name, .. } => Some(TexKey::Picture(name.clone())),
            copied => self.copy(copied, steps),
        });
        let (key, p) = match key.as_ref().and_then(|k| self.larger_text(k, p)) {
            Some((larger, p)) => (Some(larger), Cow::Owned(p)),
            None => (key, Cow::Borrowed(p)),
        };
        let texture = p.state.texture.as_ref();
        let size = match (&key, texture.map(|ts| &ts.tex)) {
            (_, Some(&TexRef::ScaledFrame { width, height } | &TexRef::SampledFrame { width, height })) => {
                Some((u32::from(width).max(1), u32::from(height).max(1)))
            }
            (_, Some(&TexRef::Picture { width, height, .. })) => Some((width.max(1).into(), height.max(1).into())),
            (Some(key), _) => self.texture_size(key),
            (None, _) => None,
        };
        let tex = key.filter(|_| size.is_some());
        let mut params =
            Params::new(texture.filter(|_| tex.is_some()).map(|t| (t.func, t.use_alpha)), p.state.alpha_test);
        let (bits, mut region) = texture.map_or((0, 0), |t| region(&t.tex, t.filter, t.wrap));
        params.0 |= bits;
        let mut sampler = texture.map_or(0, |t| sampler_index(t.filter, t.wrap));
        // A region is of the texture's own texels, so no picture's.
        if let (Some(t), Some(size)) = (texture.filter(|t| !matches!(t.wrap, Wrap::Region { .. })), size)
            && let Some(doubled) = tex.as_ref().and_then(|k| self.textures.doubled(k))
        {
            let part = part(&p, size);
            // A picture's smaller levels are read from further round, and
            // would bring the opposite edge in.
            sampler = smooth_sampler(if part.is_some() { Wrap::Clamp } else { t.wrap });
            if t.filter == Filter::Nearest {
                params.0 |= Params::MIDDLE;
                if let Some(part) = part {
                    params.0 |= Params::WITHIN | doubled << Params::DOUBLED;
                    region = part;
                }
            }
        }
        // PRIM.FGE: the one F the primitive's vertices carry.
        // Not the GS's: the colour a rule may give in FOGCOL's place.
        let given = self.looks.fog[Drawn::of(p.state.blend) as usize];
        let fog = p.state.fog.map(|f| Fog { colour: given.unwrap_or(f.colour), ..f });
        if fog.is_some() {
            params.0 |= Params::FOG;
        }
        let mut pipe = PipeKey { blend: p.state.blend, test: p.state.depth.test, write: p.state.depth.write };
        let fb_only = fb_only(&mut pipe, p.state.alpha_test);
        let call = Call { pipe, tex, sampler, fix: p.state.blend.map_or(0, |b| b.fix), scissor: p.state.scissor };
        let carried = Carried { params, fog: fog_word(fog), region };
        let shape = Shape::Prim { prim: p, size };
        steps.push(Step::Draw(Draw { call, carried, fb_only, shape }));
    }

    /// The lines of `p`'s text larger, if that is what `key` is, and `p` with
    /// its texels counted from the first of their rows.
    fn larger_text(&self, key: &TexKey, p: &Prim) -> Option<(TexKey, Prim)> {
        let rows = p.verts.iter().map(|v| v.v);
        let (first, last) = rows.fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        let (larger, rows) = self.textures.lines(key, first, last)?;
        let mut p = p.clone();
        p.verts.iter_mut().for_each(|v| v.v -= rows.start as f32);
        Some((larger, p))
    }

    fn texture_size(&mut self, key: &TexKey) -> Option<(u32, u32)> {
        match key {
            TexKey::Copy(n) => self.copies.get(*n).map(|c| (c.width, c.height)),
            TexKey::Previous | TexKey::Kept => Some(self.size),
            _ => self.textures.size(self.gpu, self.assets, key),
        }
    }

    fn model<'a>(&mut self, m: &'a ModelDraw, steps: &mut Vec<Step<'a, Draw<'a>>>) {
        let Some(file) = self.assets.file(&m.file) else { return };
        let Some(model) = file.models.get(&m.model) else { return };
        let fog = fog_word(m.fog.or(m.depth_fog.map(|d| Fog { f: 0xff, colour: d.colour })));
        let fog_bits = match (m.fog, m.depth_fog) {
            (Some(_), _) => Params::FOG,
            (None, Some(_)) => Params::FOG | Params::DEPTH_FOG,
            (None, None) => 0,
        };
        // A texture put in place of the materials': the frame buffer's
        // copied once, before the command's first draw.
        let instead = m.edits.as_ref().and_then(|e| e.tex.as_ref());
        let swap = instead.and_then(|tex| match tex {
            TexRef::FrameBuffer { .. } | TexRef::SampledFrame { .. } => self.copy(tex, steps),
            TexRef::Ccs { file, texture, clut } => {
                Some(TexKey::Ccs { file: file.clone(), texture: *texture, clut: *clut })
            }
            TexRef::Picture { name, .. } => Some(TexKey::Picture(name.clone())),
            _ => None,
        });
        for d in &m.mmats {
            let Some(mm) = model.mmats.get(d.index as usize) else { continue };
            let key = swap.clone().or_else(|| {
                let mat = file.scene.materials.get(&mm.material?)?;
                // ccClump::ChangeTex: another texture for this material, with
                // its own palette.
                let swapped = m.tex_swaps.iter().find(|(from, _)| Some(*from) == mm.material);
                let texture = swapped.map_or(mat.texture, |s| s.1);
                let clut = crate::clut_of(&m.clut_swaps, mm.material, file.texture(texture)?.clut);
                Some(TexKey::Ccs { file: m.file.clone(), texture, clut })
            });
            let tex = key.filter(|k| self.texture_size(k).is_some());
            // The test's method and fail from the state, its reference from
            // the mmat.
            let test = match m.state.alpha_test {
                AlphaTest::On { method, fail, .. } => AlphaTest::On { method, reference: d.alpha_ref, fail },
                AlphaTest::Off => AlphaTest::Off,
            };
            let mut params = Params::new(tex.as_ref().map(|_| (m.tex.func, m.tex.use_alpha)), test);
            params.0 |= fog_bits;
            let mut region_word = 0;
            // The mmat's own wrap is the sampler's alone, as only a copy
            // put in place of its texture is read another way.
            if let (Some(tex @ TexRef::SampledFrame { .. }), true) = (instead, tex.is_some()) {
                let (bits, word) = region(tex, m.tex.filter, d.wrap);
                params.0 |= bits;
                region_word = word;
            }
            if let (Some(fog), None, true, 0) = (&m.depth_fog, m.fog, mm.fine, region_word) {
                params.0 |= Params::EVEN_FOG;
                region_word = fog_ends(fog);
            }
            let mut pipe = PipeKey { blend: m.state.blend, test: m.state.depth.test, write: m.state.depth.write };
            let fb_only = fb_only(&mut pipe, test);
            let sampler = self.textures.model_sampler(tex.as_ref(), m.tex.filter, d.wrap);
            let call = Call { pipe, tex, sampler, fix: m.state.blend.map_or(0, |b| b.fix), scissor: m.state.scissor };
            let shape = Shape::Mmat { file: file.clone(), model: m, mmat: d };
            let carried = Carried { params, fog, region: region_word };
            steps.push(Step::Draw(Draw { call, carried, fb_only, shape }));
        }
    }
}
