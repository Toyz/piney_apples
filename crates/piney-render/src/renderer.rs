//! The contract between the game and whatever draws it. The game hands a
//! [`Renderer`] its [`Frame`]s; what is behind it is a setting. Nothing a
//! renderer does goes back into the game.

use std::sync::Arc;

use piney_data::archive::Archive;

use crate::canvas::Canvas;
use crate::{Figures, Frame, Gpu, Looks, Pictures};

/// A way of drawing the game's frames, over a [`Canvas`].
/// `piney-render-classic` works their vertices out as the GS was given them,
/// `piney-render-modern` on the GPU from meshes kept there.
pub trait Renderer {
    fn canvas(&self) -> &Canvas;

    fn canvas_mut(&mut self) -> &mut Canvas;

    /// Go on with another device, the last one lost ([`Gpu::lost`]): the
    /// files read and the settings are kept, what was on the GPU is made
    /// again as it is needed.
    fn renew(&mut self, gpu: Gpu);

    /// Draw `frame`. Does nothing on a lost device.
    fn render(&mut self, frame: &Frame);

    /// What it holds now, for the console's `memory`.
    fn memory(&self) -> Memory;

    /// How many textures and pipelines are made, for timing tools.
    fn counts(&self) -> (usize, usize);

    /// The last frame's vertices, for timing tools and tests.
    fn vertices(&self) -> usize;

    /// What it draws with.
    fn gpu(&self) -> &Gpu {
        self.canvas().gpu()
    }

    /// The last frame drawn, for [`Presenter`](crate::Presenter).
    fn picture(&self) -> Picture<'_> {
        self.canvas().picture()
    }

    /// The picture's size in pixels.
    fn target_size(&self) -> (u32, u32) {
        self.canvas().target_size()
    }

    /// The picture put aside, for the frames from here on to draw as
    /// [`TexRef::Kept`](crate::TexRef::Kept) until one does not.
    fn keep(&mut self) {
        self.canvas_mut().keep();
    }

    /// The picture as RGBA8 rows, top first; black on a lost device.
    fn read_back(&self) -> Vec<u8> {
        self.canvas().read_back()
    }

    /// Draw at `n` times the frame's size each way (1 to 8).
    fn set_scale(&mut self, n: u32) {
        self.canvas_mut().set_scale(n);
    }

    /// Not the game's: models far off or slanted read smaller copies of
    /// their textures, which the game does not reach (docs/port/renderers.md).
    fn set_smooth_far(&mut self, on: bool) {
        self.canvas_mut().set_smooth_far(on);
    }

    /// Not the game's: `pictures` in place of its textures
    /// (docs/port/textures.md).
    fn set_pictures(&mut self, pictures: Pictures) {
        self.canvas_mut().set_pictures(pictures);
    }

    /// Not the game's: `figures` in place of its models
    /// (docs/port/models.md).
    fn set_figures(&mut self, figures: Figures) {
        self.canvas_mut().set_figures(figures);
    }

    /// How the rules want the frames from here on drawn
    /// (docs/port/rules.md, the `Draw` hook); the default is the game's own.
    fn set_looks(&mut self, looks: Looks) {
        self.canvas_mut().set_looks(looks);
    }

    /// Another disc's `DATA.BIN`: what was read from the old one is dropped,
    /// the figures with it.
    fn set_archive(&mut self, archive: Arc<Archive>) {
        self.canvas_mut().set_archive(archive);
    }

    /// An archive the files a frame names are looked up in first: a
    /// stream's own, while it plays.
    fn set_overlay(&mut self, overlay: Option<Arc<Archive>>) {
        self.canvas_mut().set_overlay(overlay);
    }
}

/// A drawn frame, on the GPU, in the art's own gamma.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub view: &'a wgpu::TextureView,
    /// The frame's [`Frame::field_mode`].
    pub field_mode: bool,
    /// Its width over the PS2's 512: 1, or more for a widened frame
    /// ([`Frame::widen`]).
    pub wider: f32,
}

/// What a [`Renderer`] holds: its textures, frame buffer and vertex buffers on
/// the GPU (RGBA8, so four bytes a texel; the frame buffer with its Z),
/// the `DATA.BIN` files read for them, and the device's own heap as its
/// allocator reports it (None where the backend has none to report).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Memory {
    pub file_textures: usize,
    pub uploads: usize,
    /// Not the game's: what is drawn in its textures' place.
    pub pictures: usize,
    pub texture_bytes: u64,
    pub target_bytes: u64,
    pub vertex_bytes: u64,
    pub pipelines: usize,
    pub files: usize,
    pub file_bytes: u64,
    pub gpu: Option<GpuHeap>,
}

/// The device's memory blocks and what is allocated in them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GpuHeap {
    pub allocated: u64,
    pub reserved: u64,
    pub blocks: usize,
    /// Buffers and textures placed in the blocks.
    pub allocations: usize,
}

impl std::fmt::Display for Memory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
        write!(
            f,
            "gs: {} file textures, {} uploads, {} in their place ({:.1} MB), frame buffer {:.1} MB, vertices {:.1} MB, {} pipelines; {} files read ({:.1} MB)",
            self.file_textures,
            self.uploads,
            self.pictures,
            mb(self.texture_bytes),
            mb(self.target_bytes),
            mb(self.vertex_bytes),
            self.pipelines,
            self.files,
            mb(self.file_bytes)
        )?;
        match self.gpu {
            Some(h) => {
                let (n, used, blocks, held) = (h.allocations, mb(h.allocated), h.blocks, mb(h.reserved));
                write!(f, "; gpu heap {n} allocations, {used:.1} MB in {blocks} blocks of {held:.1} MB")
            }
            None => write!(f, "; gpu heap not reported"),
        }
    }
}
