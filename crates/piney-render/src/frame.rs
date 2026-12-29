//! One frame of drawing, as the game tells the GS to draw it: a [`Frame`] the
//! game logic builds per game frame and a renderer turns into pixels. The
//! types mirror what the EE sends down PATH1/PATH3, so the render can be
//! exact: [`Prim`], [`ModelDraw`] (`docs/engine/render.md`), [`Upload`] and
//! the frame buffer as a texture ([`TexRef::FrameBuffer`],
//! [`TexRef::PreviousFrame`]); [`Frame::cmds`] run first to last. Units are
//! the GS's: pixels of the 512 x 448 buffer (`ccSystem::Init` 0x0010a900) with
//! the top-left rule, colours with 0x80 as 1.0, texels, and Z larger nearer.
use piney_data::archive::FileKey;
use piney_data::field::ee;
use piney_data::keyed::{Disc, Keyed, Source};
use std::collections::BTreeMap;

use crate::letters::Text;
use crate::near::Edge;

/// One frame for the GS.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Frame {
    /// The frame buffer the coordinates refer to: [`SCREEN_WIDTH`] x
    /// [`SCREEN_HEIGHT`].
    pub width: u16,
    pub height: u16,
    /// What the frame buffer is cleared to before the first command
    /// (`ccSystem.bgColor`); alpha is ignored.
    pub clear: Rgba,
    /// Textures built this frame, uploaded before the first command.
    pub uploads: Vec<Upload>,
    /// In the order the GS draws them.
    pub cmds: Vec<Cmd>,
    /// Shown in field mode (`ccSystem` +0xbd6): the movies'
    /// `SetScreenMode(640, 448, 2)`. Otherwise frame mode, where the GS
    /// also shows the buffer a line lower through read circuit 1
    /// (`docs/engine/overview.md` "The screen").
    pub field_mode: bool,
}

/// How a primitive goes onto the frame buffer, by its blend.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Opaque,
    /// Any blend that is neither of the two below.
    Mixed,
    /// `Cs * C + Cd`.
    Added,
    /// `Cd - Cs * C`.
    Subtracted,
}

impl Drawn {
    pub fn of(blend: Option<Blend>) -> Drawn {
        use BlendColour::{Dest, Source, Zero};
        match blend.map(|b| (b.a, b.b, b.d)) {
            None => Drawn::Opaque,
            Some((Source, Zero, Dest)) => Drawn::Added,
            Some((Zero, Source, Dest)) => Drawn::Subtracted,
            Some(_) => Drawn::Mixed,
        }
    }
}

/// Not the game's: the rules' changes to how the GS draws
/// (docs/port/rules.md, the `Draw` hook). The default is the GS's own.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Looks {
    /// The fog colour of what is drawn in each way ([`Drawn`]) in place of
    /// FOGCOL.
    pub fog: [Option<[u8; 3]>; 4],
    /// The textures drawn otherwise.
    pub paints: crate::Paints,
    /// The models drawn as another: a figure's name ([`crate::Figures`]) by
    /// the file's, or by the file's and the model's (`cw1hsw00+MDL_cw1hsw00`).
    /// None: not drawn.
    pub models: BTreeMap<String, Option<String>>,
    /// The figures drawn beside a model, by the same names.
    pub beside: BTreeMap<String, Vec<String>>,
}

/// `ccSystem::SetScreenMode(512, 448, 0)` from `ccSystem::Init`.
pub const SCREEN_WIDTH: u16 = 512;
pub const SCREEN_HEIGHT: u16 = 448;

impl Frame {
    pub fn new() -> Self {
        Frame { width: SCREEN_WIDTH, height: SCREEN_HEIGHT, ..Default::default() }
    }

    /// Whether a command samples the frame before this one as it was left
    /// ([`TexRef::PreviousFrame`]).
    pub fn reads_previous(&self) -> bool {
        self.reads(&TexRef::PreviousFrame)
    }

    /// Whether a command draws `tex` over the screen.
    pub(crate) fn reads(&self, tex: &TexRef) -> bool {
        let reads = |p: &Prim| p.state.texture.as_ref().is_some_and(|t| t.tex == *tex);
        self.cmds.iter().any(|c| matches!(c, Cmd::Prim(p) if reads(p)))
    }
}

/// R, G, B, A; 0x80 = 1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Rgba(pub [u8; 4]);

impl Rgba {
    /// (0x80, 0x80, 0x80, 0x80): texture colours unchanged, opaque.
    pub const NEUTRAL: Rgba = Rgba([0x80; 4]);
    pub const BLACK: Rgba = Rgba([0, 0, 0, 0x80]);

    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Rgba([r, g, b, a])
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Cmd {
    Prim(Prim),
    Model(Box<ModelDraw>),
    Shadow(Box<ShadowPass>),
}

// State ----------------------------------------------------------------------

/// The GS state a command draws with: ALPHA_1 and PRIM.ABE, TEST_1, ZBUF_1,
/// and the texture registers.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DrawState {
    /// None: PRIM.ABE off, the source colour is written as it is.
    pub blend: Option<Blend>,
    pub alpha_test: AlphaTest,
    pub depth: Depth,
    /// None: untextured (PRIM.TME off).
    pub texture: Option<TexState>,
    /// SCISSOR_1: pixels outside are not drawn. Each layer's view sets it
    /// at the head of the layer's list (`ccLayer::AddAll`).
    pub scissor: Scissor,
    /// PRIM.FGE of a primitive: the one F every vertex's FOG carries and
    /// FOGCOL (a `ccEff` sprite's). A model's fog is [`ModelDraw`]'s own.
    pub fog: Option<Fog>,
}

impl DrawState {
    /// What `ccSprite::SetTag` (0x0015c0c0) sets for every 2D sprite: no
    /// alpha test, depth test ALWAYS with no depth write; the whole frame.
    pub fn sprite(blend: Blend, texture: Option<TexState>) -> Self {
        DrawState {
            blend: Some(blend),
            alpha_test: AlphaTest::Off,
            depth: Depth::NONE,
            texture,
            scissor: Scissor::FULL,
            fog: None,
        }
    }
}

/// SCISSOR_1: inclusive frame-buffer pixel bounds (SCAX0..=SCAX1,
/// SCAY0..=SCAY1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Scissor {
    pub x0: u16,
    pub x1: u16,
    pub y0: u16,
    pub y1: u16,
}

impl Scissor {
    /// The whole 512 x 448 frame, as the default view sets it.
    pub const FULL: Scissor = Scissor { x0: 0, x1: SCREEN_WIDTH - 1, y0: 0, y1: SCREEN_HEIGHT - 1 };
}

impl Default for Scissor {
    fn default() -> Self {
        Scissor::FULL
    }
}

/// The ALPHA register: `((A - B) * C >> 7) + D`, per colour channel, with
/// the result clamped (COLCLAMP) to 0..255. A, B and D pick the source
/// colour, the frame-buffer colour or 0; C picks the source alpha, the
/// frame-buffer alpha or [`Blend::fix`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Blend {
    pub a: BlendColour,
    pub b: BlendColour,
    pub c: BlendAlpha,
    pub d: BlendColour,
    pub fix: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BlendColour {
    /// Cs, the colour being drawn.
    Source = 0,
    /// Cd, the colour in the frame buffer.
    Dest = 1,
    Zero = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum BlendAlpha {
    /// As.
    Source = 0,
    /// Ad.
    Dest = 1,
    /// FIX.
    Fix = 2,
}

impl Blend {
    /// `(Cs - Cd) * As + Cd`: `alphaBlendTbl[0]`, ordinary transparency.
    pub const MIX: Blend = Blend::from_reg(0x44);
    /// `Cs * As + Cd`: `alphaBlendTbl[1]`, additive.
    pub const ADD: Blend = Blend::from_reg(0x48);
    /// `Cd - Cs * As`: `alphaBlendTbl[2]`, subtractive.
    pub const SUB: Blend = Blend::from_reg(0x42);
    /// `Cd * As + Cs`: `alphaBlendTbl[3]` and `[4]`.
    pub const DEST_MUL: Blend = Blend::from_reg(0x09);
    /// `(Cs - Cd) * 0x80 + Cd`, i.e. Cs: `alphaBlendTbl[5]` and `[8]`.
    pub const REPLACE: Blend = Blend::from_reg(0x80_0000_0064);
    /// `Cs + Cd`: `alphaBlendTbl[6]`.
    pub const ADD_FIX: Blend = Blend::from_reg(0x80_0000_0068);
    /// `Cd - Cs`: `alphaBlendTbl[7]`.
    pub const SUB_FIX: Blend = Blend::from_reg(0x80_0000_0062);

    /// `alphaBlendTbl` (`INF SLUS_202.67:0x00348580`), the ALPHA values
    /// `ccSprite.alphaBlendType` and the model blend types index.
    pub const TABLE: [Blend; 9] = [
        Blend::MIX,
        Blend::ADD,
        Blend::SUB,
        Blend::DEST_MUL,
        Blend::DEST_MUL,
        Blend::REPLACE,
        Blend::ADD_FIX,
        Blend::SUB_FIX,
        Blend::REPLACE,
    ];

    /// From the 64-bit ALPHA register value.
    pub const fn from_reg(reg: u64) -> Blend {
        const fn colour(v: u64) -> BlendColour {
            match v & 3 {
                0 => BlendColour::Source,
                1 => BlendColour::Dest,
                _ => BlendColour::Zero,
            }
        }
        let c = match reg >> 4 & 3 {
            0 => BlendAlpha::Source,
            1 => BlendAlpha::Dest,
            _ => BlendAlpha::Fix,
        };
        Blend { a: colour(reg), b: colour(reg >> 2), c, d: colour(reg >> 6), fix: (reg >> 32) as u8 }
    }

    pub const fn to_reg(self) -> u64 {
        (self.a as u64) | (self.b as u64) << 2 | (self.c as u64) << 4 | (self.d as u64) << 6 | (self.fix as u64) << 32
    }
}

/// TEST_1's alpha test.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AlphaTest {
    #[default]
    Off,
    /// Draw only where the source alpha passes `method` against `reference`;
    /// a failing pixel does what `fail` says.
    On { method: Compare, reference: u8, fail: AlphaFail },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Compare {
    Never = 0,
    Always = 1,
    Less = 2,
    LEqual = 3,
    Equal = 4,
    GEqual = 5,
    Greater = 6,
    NotEqual = 7,
}

/// TEST.AFAIL.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum AlphaFail {
    /// Nothing is written.
    Keep = 0,
    /// Only the colour is written.
    FbOnly = 1,
    /// Only depth is written.
    ZbOnly = 2,
    /// Colour without its alpha.
    RgbOnly = 3,
}

/// TEST_1's depth test and ZBUF_1's write mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Depth {
    /// ZTST: [`ZTest::Always`] for every 2D command.
    pub test: ZTest,
    /// Not ZBUF.ZMSK.
    pub write: bool,
}

impl Depth {
    /// Always passes, never writes: all 2D drawing.
    pub const NONE: Depth = Depth { test: ZTest::Always, write: false };
}

/// TEST.ZTST. Larger Z is nearer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ZTest {
    Never = 0,
    Always = 1,
    GEqual = 2,
    Greater = 3,
}

/// TEX0 / TEX1 / CLAMP for a textured command.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct TexState {
    pub tex: TexRef,
    /// TEX0.TFX.
    pub func: TexFunc,
    /// TEX0.TCC: the texture's alpha is used (true), or the vertex alpha
    /// alone (false).
    pub use_alpha: bool,
    /// TEX1.MMAG / MMIN.
    pub filter: Filter,
    /// CLAMP_1.
    pub wrap: Wrap,
}

impl TexState {
    /// MODULATE, texture alpha on, nearest, repeat: what `ccSprite` and
    /// `ccKanji` draw with.
    pub fn modulate(tex: TexRef) -> Self {
        TexState { tex, func: TexFunc::Modulate, use_alpha: true, filter: Filter::Nearest, wrap: Wrap::Repeat }
    }
}

/// Where the texels come from.
///
/// Rows are in stored order, as `piney_data::texture::Texture::rgba` returns
/// them (the art is bottom-up `.bmp`, so v = 0 is the image's bottom row):
/// the game's texel coordinates index that order directly.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TexRef {
    /// A Texture chunk of a CCSF file in `DATA/DATA.BIN`, drawn through a
    /// palette: `file` is the member's stem (`xddesk01`), `texture` the TEX_
    /// object and `clut` the CLT_ object, both indices into that file's
    /// object table. The palette is normally the texture's own, but the game
    /// can draw a texture through another one (`ccAnm::ChangeClut`).
    Ccs { file: String, texture: u32, clut: u32 },
    /// A texture from [`Frame::uploads`], by [`Upload::id`].
    Upload(u32),
    /// The frame buffer as it is when this command starts drawing: the `width`
    /// x `height` rectangle at pixel (`x`, `y`), after every earlier command,
    /// copied once per command to a texture of that size (texel (0, 0) is
    /// pixel (`x`, `y`); texels outside the buffer read 0), as the game copies
    /// the draw buffer into spare VRAM (`ccMakePacketDrawBuffTrans` 0x00108a10).
    /// With [`Wrap::Repeat`] it repeats at `width` and `height`.
    FrameBuffer { x: i16, y: i16, width: u16, height: u16 },
    /// The previous frame's finished picture, [`Frame::width`] x
    /// [`Frame::height`]: the buffer the display shows while this frame is
    /// drawn (`fbuffAdrs[page]`, which `ccBufferSampling` page 1 textures
    /// from for its feedback). Black before the first frame. The GS
    /// declares it 512 x 512 and reads past row 447 into the next VRAM; here
    /// it ends at the frame buffer's last row.
    PreviousFrame,
    /// Not the GS's: a picture of a mod's own, by its name among
    /// [`Packs`](crate::Packs), counted as `width` x `height` texels whatever
    /// size it has. Nothing is drawn until it is read, or where there is none.
    Picture { name: String, width: u16, height: u16 },
    /// Not the GS's: the picture [`Renderer::keep`](crate::Renderer::keep)
    /// put aside, [`Frame::width`] x [`Frame::height`] whatever size it is
    /// drawn at. Nothing is drawn when there is none.
    Kept,
    /// The whole frame buffer as it is when this command starts drawing,
    /// resampled into a `width` x `height` texture as a context-2 GS strip
    /// draws it (`ccBufferSampling::MakePacket` with a texture of its own,
    /// `texuse` 1): texel (i, j) is the frame read with bilinear filtering
    /// at ((i + 0.5) W / `width`, (j + 0.5) H / `height`) pixels, W x H the
    /// frame, clamped at its edges.
    ScaledFrame { width: u16, height: u16 },
    /// The whole frame buffer as it is when this command starts drawing,
    /// copied into a `width` x `height` texture by one point-sampled
    /// sprite (`ccLayer::MakePacketDrawBuffTrans`, TEX1 nearest): texel
    /// (i, j) is the frame's pixel at ((i + 0.5) W / `width`, (j + 0.5) H /
    /// `height`). The draw then reads that texture with its own filter.
    SampledFrame { width: u16, height: u16 },
}

/// TEX0.TFX.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum TexFunc {
    /// Colour = texture * vertex / 0x80, alpha likewise (with TCC).
    Modulate = 0,
    /// The texture as it is.
    Decal = 1,
    Highlight = 2,
    Highlight2 = 3,
}

/// TEX1.MMAG / MMIN (no mip levels in 2D).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Filter {
    Nearest,
    Linear,
}

/// CLAMP_1.WMS / WMT.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum Wrap {
    Repeat,
    Clamp,
    /// REGION_REPEAT (3) both ways: each texel coordinate ANDed with
    /// `mask` (MINU / MINV) and ORed with `fix` (MAXU / MAXV), so the
    /// texture is read in blocks (`ccBufferSampling::SetShade`'s shades).
    Region {
        mask: u16,
        fix: u16,
    },
}

// Uploads --------------------------------------------------------------------

/// A texture the EE builds and uploads itself, e.g. a line of text that
/// `ccKanji::Extract` rasterised.
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Upload {
    /// What [`TexRef::Upload`] names; unique within the frame.
    pub id: u32,
    pub width: u16,
    pub height: u16,
    pub format: UploadFormat,
    /// Row-major from v = 0, in the format's packing: PSMT4 is two texels a
    /// byte, low nibble first.
    pub pixels: Vec<u8>,
    /// The palette, 16 or 256 entries: a disc texture's, shared.
    pub clut: Option<Keyed<Colours>>,
    /// Not the game's: which letters it is a picture of.
    pub text: Text,
}

impl Upload {
    /// The palette's colours (none for PSMCT32).
    pub fn colours(&self) -> &[Rgba] {
        self.clut.as_deref().map_or(&[], |c| &c.0)
    }
}

/// A palette as a scene file holds it (`CLT_` object `clut` of `file`):
/// disc data, so a state writes where it is, not its colours.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Colours(pub Vec<Rgba>);

/// Where a [`Colours`] is: the scene file and the palette's object.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ClutKey {
    pub file: FileKey,
    pub clut: u32,
}

impl Disc for Colours {
    type Key = ClutKey;

    fn build(k: &ClutKey, from: &Source<'_>) -> piney_data::Result<Colours> {
        from.with_archive(&k.file.from, |a| {
            let ccs = piney_data::ccs::Ccs::parse(a.inflate_named(&k.file.stem)?)?;
            let (_, cluts) = piney_data::texture::read(&ccs)?;
            Ok(Colours::of(cluts.get(&k.clut)))
        })
    }
}

impl Colours {
    /// A palette `texture::read` found, or none (no colours).
    pub fn of(clut: Option<&piney_data::texture::Clut>) -> Colours {
        Colours(clut.map(|c| c.colours.iter().map(|&c| Rgba(c)).collect()).unwrap_or_default())
    }

    /// `clut` of `file`, as [`Disc::build`] reads it, from what the caller
    /// read already.
    pub fn keyed(
        file: FileKey,
        clut: u32,
        cluts: &std::collections::HashMap<u32, piney_data::texture::Clut>,
    ) -> Keyed<Colours> {
        Keyed::with(ClutKey { file, clut }, Colours::of(cluts.get(&clut)))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum UploadFormat {
    Psmt4,
    Psmt8,
    /// PSMCT32: true colour, four bytes a texel - R, G, B, A with A in GS
    /// units (0x80 = 1.0) - and no palette (the IPU's output, which the
    /// movie player uploads).
    Psmct32,
}

// Primitives -----------------------------------------------------------------

/// One GS primitive as the EE sends it.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Prim {
    pub kind: PrimKind,
    /// PRIM.IIP: colours interpolate across the primitive (false: the last
    /// vertex's colour fills it, as the GS does for flat shading).
    pub gouraud: bool,
    pub state: DrawState,
    pub verts: Vec<Vertex>,
}

/// PRIM.PRIM.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum PrimKind {
    /// Pairs of vertices, each an axis-aligned rectangle from the first to
    /// the second; UV interpolates linearly, colour is the second vertex's.
    Sprite,
    Triangles,
    Strip,
    Fan,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Vertex {
    /// Frame-buffer pixels, in the GS's 1/16 steps.
    pub x: f32,
    pub y: f32,
    /// GS Z; unused by 2D.
    pub z: u32,
    /// Texels, in the GS's 1/16 steps.
    pub u: f32,
    pub v: f32,
    pub rgba: Rgba,
}

// Shadows --------------------------------------------------------------------

/// One `ccShadowPacket`'s frame (`ccShadowPacket::SetShadowPacket`, main
/// 0x00142b20; `docs/engine/shadow.md`), as the GS runs it where the command
/// stands: the Z buffer so far sampled over [`ShadowPass::rect`]; each group,
/// the last first, counting its triangles ([`ShadowTri::add`]) where their Z
/// beats the buffer's, the pixels above 0 taking the group's alpha (the first
/// group in the list wins); then the buffer laid over the rectangle once per
/// [`ShadowPass::taps`], filtered, darkening by `alpha * darkness / 0x80`.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShadowPass {
    /// The buffer: `1 << tw` by `1 << th`.
    pub width: u16,
    pub height: u16,
    /// The frame-buffer pixels it covers: x0, y0, x1, y1
    /// (`ccView::GetScreenClip` with the XYOFFSET taken off).
    pub rect: [f32; 4],
    /// `ccShadowPacket` +0x15d, 0x80 = black.
    pub darkness: u8,
    /// Where the buffer is laid, in pixels off the rectangle, once each
    /// (`TransShadowTex`'s `zureTbl`): a blur of a few copies.
    pub taps: Vec<[f32; 2]>,
    /// By `ccDrawEnv`'s shadow alpha, in `ccShadowPacket`'s list order.
    pub groups: Vec<ShadowGroup>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ShadowGroup {
    pub alpha: u8,
    /// In the order the GS draws them.
    pub tris: Vec<ShadowTri>,
}

/// A triangle the GS draws into the buffer, as VU1 sent it: x and y in
/// sixteenths of the buffer's pixels (XYZ2 less the buffer's XYOFFSET),
/// Z the XYZ2's 32 bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ShadowTri {
    pub xy: [[i32; 2]; 3],
    pub z: [u32; 3],
    /// Counts up (the add blend) or down (the subtract).
    pub add: bool,
}

impl ShadowTri {
    /// The buffer pixels the GS draws of it, each with its Z: as the repo
    /// models the GS, a pixel whose top-left corner lies inside, or on a
    /// top or a left edge (so two triangles sharing an edge never both take
    /// a pixel on it), Z the plane through the three vertices there,
    /// truncated. Exact, in integers; none for a triangle with no area.
    pub fn pixels(&self, width: usize, height: usize, mut f: impl FnMut(usize, usize, u32)) {
        let [a, mut b, mut c] = self.xy.map(|p| p.map(i64::from));
        let [za, mut zb, mut zc] = self.z.map(i128::from);
        let edge = |p: [i64; 2], q: [i64; 2], x: i64, y: i64| (q[0] - p[0]) * (y - p[1]) - (q[1] - p[1]) * (x - p[0]);
        let mut area = edge(a, b, c[0], c[1]);
        if area < 0 {
            (b, c, zb, zc) = (c, b, zc, zb);
            area = -area;
        }
        if area == 0 || width == 0 || height == 0 {
            return;
        }
        // Inclusive on an edge only when it is a top or a left one.
        let takes = |p: [i64; 2], q: [i64; 2]| {
            let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
            dy < 0 || (dy == 0 && dx > 0)
        };
        let edges = [(b, c, takes(b, c)), (c, a, takes(c, a)), (a, b, takes(a, b))];
        let lo = |k: usize| a[k].min(b[k]).min(c[k]);
        let hi = |k: usize| a[k].max(b[k]).max(c[k]);
        let first = |v: i64| -((-v).div_euclid(16));
        let (x0, y0) = (first(lo(0)).max(0), first(lo(1)).max(0));
        let x1 = hi(0).div_euclid(16).min(width as i64 - 1);
        let y1 = hi(1).div_euclid(16).min(height as i64 - 1);
        for py in y0..=y1 {
            for px in x0..=x1 {
                let (x, y) = (16 * px, 16 * py);
                let w = edges.map(|(p, q, top_left)| (edge(p, q, x, y), top_left));
                if w.iter().all(|&(e, top_left)| e > 0 || (e == 0 && top_left)) {
                    let sum = i128::from(w[0].0) * za + i128::from(w[1].0) * zb + i128::from(w[2].0) * zc;
                    f(px as usize, py as usize, (sum / i128::from(area)) as u32);
                }
            }
        }
    }
}

#[cfg(test)]
mod shadow_tests {
    use super::*;

    /// Two triangles sharing an edge cover each pixel once; a corner on
    /// the shared diagonal goes to one of them only.
    #[test]
    fn shared_edges_cover_once() {
        let t = |xy: [[i32; 2]; 3]| ShadowTri { xy, z: [100, 100, 100], add: true };
        let mut count = [0u8; 64];
        for tri in [t([[0, 0], [128, 0], [0, 128]]), t([[128, 0], [128, 128], [0, 128]])] {
            tri.pixels(8, 8, |x, y, z| {
                assert_eq!(z, 100);
                count[y * 8 + x] += 1;
            });
        }
        assert!(count.iter().all(|&n| n == 1), "{count:?}");
        // The top and left edges are in, the right and bottom out.
        let mut n = 0;
        t([[16, 16], [48, 16], [16, 48]]).pixels(8, 8, |x, y, _| {
            assert!((1..3).contains(&x) && (1..3).contains(&y));
            n += 1;
        });
        assert_eq!(n, 3);
    }

    /// Z is the plane's, truncated.
    #[test]
    fn z_is_the_plane_truncated() {
        let tri = ShadowTri { xy: [[0, 0], [160, 0], [0, 160]], z: [0, 1000, 0], add: false };
        let mut at = std::collections::HashMap::new();
        tri.pixels(10, 10, |x, y, z| {
            at.insert((x, y), z);
        });
        assert_eq!(at[&(0, 0)], 0);
        assert_eq!(at[&(1, 0)], 100);
        assert_eq!(at[&(3, 2)], 300);
    }
}

// Models ---------------------------------------------------------------------

/// A 4x4 matrix, column-major (`m[column][row]`), applied to column vectors:
/// the layout of the EE's `sceVu0FMATRIX` and of `glam::Mat4::from_cols_array_2d`.
pub type Mat4 = [[f32; 4]; 4];

/// `view.divZ` as `ccLayer::Init` sets it (`ccSetStreamDemoThread` sets it
/// again): see [`ModelDraw::div_z`].
pub const DIV_Z: f32 = 1000.0;
/// Not the game's: a [`ModelDraw::div_z`] with which every triangle is cut.
pub const CUT_ALL: f32 = f32::MAX;

/// VU1 writes a model vertex's XYZ with `ftoi4` after the divide by w
/// (`docs/engine/render.md`): its GS Z is 16 times `z / w`, on the same
/// scale as the Z the EE's own packets give their sprites and strips.
pub const MODEL_Z_SCALE: f32 = 16.0;

/// One CCSF model drawn through VU1, as `ccModel::Draw` (0x0013eab0) sends
/// it (`docs/engine/render.md`): a matrix packet, then a (material, model)
/// packet pair per mmat, in [`ModelDraw::mmats`] order.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ModelDraw {
    /// The `DATA.BIN` member (stem) holding the model and its textures; empty
    /// where nothing of the disc's is drawn ([`ModelDraw::alone`]).
    pub file: String,
    /// The MDL_ object in that file.
    pub model: u32,
    /// Model space to the frame buffer: for a vertex position `p` as
    /// `piney_data::model::Model::position` gives it (vertex scale applied),
    /// `q = to_screen * (p, 1)` and the vertex lands at pixel
    /// `(q.x / q.w, q.y / q.w)` with GS Z `16 q.z / q.w` ([`MODEL_Z_SCALE`]:
    /// VU1 divides by w and converts the whole vector with `ftoi4`). This
    /// is VU1's `world_screen * local_world` with XYOFFSET taken off.
    pub to_screen: Mat4,
    /// For bone and skin mmats: clump node `i`'s matrix to the frame buffer,
    /// used in place of `to_screen` the same way. Empty for rigid models.
    pub nodes: Vec<Mat4>,
    /// The mmats drawn, in the order the GS gets them; mmats not listed are
    /// not drawn by this command.
    pub mmats: Vec<MmatDraw>,
    /// Blend, tests, depth and scissor for every mmat. `texture` is None:
    /// each mmat's material names its texture in the file. When
    /// `alpha_test` is on, its reference is each mmat's
    /// [`MmatDraw::alpha_ref`], not the one given here.
    pub state: DrawState,
    /// How every material's texture is sampled (wrap is per mmat).
    pub tex: TexParams,
    /// Palette replacements, each a `ccMaterial`'s clut changed in turn
    /// (main 0x0013aad0, 0x0013d610): (CLT_, CLT_ used instead) changes
    /// every material whose palette is now the first (`ccAnm::ChangeClut`,
    /// `ccClump::ChangeClut(clut, clut)`); (MAT_, CLT_) that material's
    /// (`ccClump::ChangeClut(clut, material)`). See [`clut_of`].
    pub clut_swaps: Vec<(u32, u32)>,
    /// Texture replacements: (MAT_ whose texture is replaced, TEX_ used
    /// instead, with its own palette), for `ccClump::ChangeTex` (the
    /// walking PCs' `changeTEX`).
    pub tex_swaps: Vec<(u32, u32)>,
    /// PRIM.FGE with a constant fog coefficient; None: no fog (F = 0xff).
    pub fog: Option<Fog>,
    /// PRIM.FGE with VU1's fog by depth (each vertex's own F, interpolated
    /// across the triangle), when `fog` is None.
    pub depth_fog: Option<DepthFog>,
    /// None: the unlit programs, vertex colours as stored.
    pub lights: Option<Lights>,
    /// `ccMorpher` (the object's `MPH_` modifier): target models of the same
    /// file and their weights, blended into the rigid positions
    /// (`piney_data::model::Model::morph`). Empty: none.
    pub morph: Vec<(u32, f32)>,
    /// VU1's lit, bone and skin programs draw it: they drop a triangle that
    /// is not wholly in view ([`ModelDraw::edge`]).
    pub reject_outside: bool,
    /// The view's `divZ` (+0x25c, [`DIV_Z`] unless a stream's task set
    /// another), by which the unlit rigid program cuts such a triangle or
    /// drops it ([`near::Edge::Nearer`](crate::near::Edge::Nearer)).
    pub div_z: f32,
    /// Vertex data the EE rewrote in the model's own packets before this
    /// draw; None: the model as the file has it.
    pub edits: Option<piney_data::keyed::SharedSync<VertexEdits>>,
    /// Not the game's: the MDL_ object of the same file this one is the light
    /// copy of, for being seen from afar: the same meshes in the same order,
    /// finer ([`ModelDraw::finest`]). Left out of what the no-cheese walk's
    /// fixtures hash, as any new field of a frame's must be.
    pub finer: Option<u32>,
    /// Not the game's: the figure ([`crate::Figures`]) this one is drawn as,
    /// whatever others of its file are: someone of a mod's own.
    pub shape: Option<String>,
    /// Not the game's: what a mod may call it by beside its file, the place
    /// in the game's tables of what a character holds (`weapon1.82`).
    pub item: Option<String>,
    /// Not the game's: the armour whoever has this body wears, each piece by
    /// its place in the tables (`arm.30`), the body's first.
    pub wears: Wears,
}

/// The pieces of [`ModelDraw::wears`]; None: none, or nobody's.
pub type Wears = Option<piney_data::keyed::SharedSync<Vec<String>>>;

impl ModelDraw {
    /// What becomes of a triangle of it that is not wholly in view.
    pub fn edge(&self) -> Edge {
        match self.div_z {
            _ if self.reject_outside => Edge::Drop,
            CUT_ALL => Edge::Cut,
            div_z => Edge::Nearer(div_z),
        }
    }

    /// The figure that is drawn by itself, and for no model of the game's:
    /// what stands about of a mod's own.
    pub fn alone(&self) -> Option<&str> {
        self.shape.as_deref().filter(|_| self.file.is_empty())
    }

    /// The model for a renderer that need not save triangles: the full one
    /// where the game drew its light copy. A copy the EE wrote over stays, as
    /// what it wrote is that one's.
    pub fn finest(&self) -> u32 {
        self.finer.filter(|_| self.edits.is_none() && self.morph.is_empty()).unwrap_or(self.model)
    }
}

/// The palette an mmat of material `material`, whose texture's own
/// palette is `own`, draws with after `swaps` ([`ModelDraw::clut_swaps`]),
/// applied in order as the game changes the `ccMaterial`.
pub fn clut_of(swaps: &[(u32, u32)], material: Option<u32>, own: u32) -> u32 {
    swaps.iter().fold(own, |c, &(from, to)| if from == c || Some(from) == material { to } else { c })
}

/// What the EE wrote into a model's vertex data in memory, which every
/// later draw of it sends: a field's ground tiles and ground cover
/// (`FIELD_MESH::SetMESH2`, `FIELD::SetSmallMESH`: a height and a colour
/// per vertex), its objects' lit colours (`WORLD::Init`'s
/// `CalcObjectVertexColor`), and a town's water: the texture coordinates
/// `waterUVModifi2` writes and the texture `ccModel::ChangeTex` put in
/// place of its material's.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct VertexEdits {
    /// (mmat, vertex, the stored s16 z that replaces the vertex's own).
    pub z: Vec<(u32, u32, i16)>,
    /// (mmat, vertex, RGB that replaces the vertex's colour; alpha kept).
    pub rgb: Vec<(u32, u32, [u8; 3])>,
    /// (mmat, vertex, the stored ST, 256 a texture's width or height, that
    /// replaces the vertex's own).
    pub st: Vec<(u32, u32, [u16; 2])>,
    /// The texture every mmat is drawn with instead of its material's:
    /// the frame buffer as [`TexRef::FrameBuffer`] says, copied when the
    /// model's command starts drawing (the game's
    /// `ccLayer::MakePacketDrawBuffTrans` copy into the texture the water
    /// was given). A mod's own picture is laid whole over the part of its
    /// texture the mesh has; until it is read, or where there is none, the
    /// model is drawn as it is.
    pub tex: Option<TexRef>,
}

/// One mmat's material packet (`ccSetMaterialPacket` 0x0013e6c0) and the
/// per-mmat values the model packet carries.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MmatDraw {
    /// Index into `piney_data::model::Model::mmats`.
    pub index: u32,
    /// The transparency `t` VU1 draws with: the unlit programs write vertex
    /// alpha `trunc(A_vertex * t)`, the lit ones `trunc(0x80 * t)`.
    pub alpha: f32,
    /// TEST_1.AREF for this mmat.
    pub alpha_ref: u8,
    /// CLAMP_1 for this mmat's texture.
    pub wrap: Wrap,
    /// STROW: added to each vertex's stored S and T (texture coordinate =
    /// `(S + row) / 256` of the texture), the animated `ccMaterial::u/v`
    /// (`(u >> 4) & 0xff`).
    pub uv_row: [u8; 2],
    /// Half units for a presentation-only modern water sample. Never saved.
    #[serde(skip)]
    pub uv_half: [bool; 2],
}

/// Fog with a constant coefficient: `C = (Cs * f + colour * (0xff - f)) >> 8`
/// per channel (the GS fog blend), before alpha blending.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct Fog {
    pub f: u8,
    /// FOGCOL.
    pub colour: [u8; 3],
}

/// The fog VU1 writes per vertex (`docs/engine/render.md`): F =
/// `clamp(fogB + fogA * w, fMin, fMax)` at the vertex's w, from
/// `ccDrawEnv::SetFog` (main 0x00105820), which the matrix packet carries
/// in vf15. The GS interpolates F across the triangle as it does colour.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DepthFog {
    pub a: f32,
    pub b: f32,
    pub min: f32,
    pub max: f32,
    /// FOGCOL.
    pub colour: [u8; 3],
}

impl DepthFog {
    /// `SetFog(near, far, nearRate, farRate, colour)` (main 0x00105820):
    /// fMax = 2.55 (100 - nearRate) at `near` and nearer, fMin = 2.55 (100 -
    /// farRate) at `far` and beyond, linear between. The EE's multiply cuts
    /// 2.55 x 100 to 254.99998, so F is 254 where there is no fog.
    pub fn set_fog(near: f32, far: f32, near_rate: f32, far_rate: f32, colour: [u8; 3]) -> DepthFog {
        let at = |rate: f32| ee::mul(2.55f32.to_bits(), ee::sub(100f32.to_bits(), rate.to_bits()));
        DepthFog::between(near, far, at(near_rate), at(far_rate), colour)
    }

    /// `SetFog(near, far, colour)` (main 0x00105890): F from 255 at `near`
    /// to 0 at `far`.
    pub fn whole(near: f32, far: f32, colour: [u8; 3]) -> DepthFog {
        DepthFog::between(near, far, 255f32.to_bits(), 0, colour)
    }

    /// F from `max` at `near` to `min` at `far`, in the EE's arithmetic; one F
    /// at every depth where they are the same.
    fn between(near: f32, far: f32, max: u32, min: u32, colour: [u8; 3]) -> DepthFog {
        let d = ee::sub(min, max);
        let (a, b) = if d == 0 {
            (0, max)
        } else {
            let span = ee::sub(far.to_bits(), near.to_bits());
            (ee::div(d, span), ee::sub(max, ee::div(ee::mul(near.to_bits(), d), span)))
        };
        let [a, b, min, max] = [a, b, min, max].map(f32::from_bits);
        DepthFog { a, b, min, max, colour }
    }

    /// F at depth `w`, truncated to the GS's eight bits.
    pub fn at(&self, w: f32) -> f32 {
        (self.b + self.a * w).clamp(self.min, self.max).clamp(0.0, 255.0).trunc()
    }
}

/// The texture sampling for every material of a model.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct TexParams {
    pub func: TexFunc,
    pub use_alpha: bool,
    pub filter: Filter,
}

/// What the lit programs light with (`mc_SetMatrix`, VU memory 12-19).
/// VU1 computes `min(0x80, sum colour_i * max(0, dir_i . N) + 0x80 * ambient)`
/// with `N` the raw s8 normal, whose length is 64; against the unit normal
/// `n` that is `min(0x80, 0x80 * (sum colour_i / 2 * max(0, dir_i . n) + ambient))`.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Lights {
    /// Unit directions toward each light, in model space.
    pub dirs: [[f32; 3]; 3],
    /// Already doubled as `mc_SetMatrix` doubles them.
    pub colours: [[f32; 3]; 3],
    pub ambient: [f32; 3],
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A material's swap leaves another material on the same palette alone;
    /// a palette's swap follows the palette as earlier swaps left it.
    #[test]
    fn palettes_change_by_material_and_by_palette() {
        let (mat_a, mat_b, own, red, blue) = (10, 11, 20, 21, 22);
        let by_material = [(mat_a, red)];
        assert_eq!(clut_of(&by_material, Some(mat_a), own), red);
        assert_eq!(clut_of(&by_material, Some(mat_b), own), own);
        let chained = [(mat_a, red), (red, blue)];
        assert_eq!(clut_of(&chained, Some(mat_a), own), blue);
        assert_eq!(clut_of(&chained, Some(mat_b), own), own);
        assert_eq!(clut_of(&[(own, blue)], Some(mat_b), own), blue);
    }

    /// `SetFog(200, 7000, colour)` clears to 200 and fogs fully from 7,000;
    /// `SetFog(1000, 7500, 0, 85, colour)` (Mac Anu's) starts at 254 and holds
    /// at 2.55 x 15 past 7,500; no rates at all is 254 everywhere.
    #[test]
    fn fog_by_depth() {
        let f = DepthFog::whole(200.0, 7000.0, [0; 3]);
        assert_eq!([0.0, 200.0, 3600.0, 7000.0, 9000.0].map(|w| f.at(w)), [255.0, 255.0, 127.0, 0.0, 0.0]);
        let g = DepthFog::set_fog(1000.0, 7500.0, 0.0, 85.0, [0; 3]);
        assert_eq!([500.0, 7500.0, 20000.0].map(|w| g.at(w)), [254.0, 38.0, 38.0]);
        let none = DepthFog::set_fog(0.0, 0.0, 0.0, 0.0, [0; 3]);
        assert_eq!([0.0, 1.0, 1e6].map(|w| none.at(w)), [254.0; 3]);
    }

    #[test]
    fn blend_register_round_trips() {
        for b in Blend::TABLE {
            assert_eq!(Blend::from_reg(b.to_reg()), b);
        }
        assert_eq!(Blend::MIX.to_reg(), 0x44);
        assert_eq!(Blend::REPLACE.fix, 0x80);
    }
}
