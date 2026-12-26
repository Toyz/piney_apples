//! Which renderer draws the game's frames: the only place that names one.
//! The rest of the port knows the trait ([`Renderer`]).

use std::sync::Arc;

use piney_render::{Assets, Gpu, Packs, Renderer};
use piney_render_classic::Gs;
use piney_render_modern::Modern;

/// The renderers there are (the `renderer` setting).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Vertices worked out on the CPU, a frame at a time.
    #[default]
    Classic,
    /// Meshes kept on the GPU, their vertices worked out there.
    Modern,
}

impl Kind {
    /// The renderer of this kind on `gpu`: a window's, or [`Gpu::headless`].
    pub(crate) fn on(self, gpu: Gpu, assets: Assets) -> Box<dyn Renderer> {
        match self {
            Kind::Classic => Box::new(Gs::new(gpu, assets)),
            Kind::Modern => Box::new(Modern::new(gpu, assets)),
        }
    }
}

/// The mods' pictures, or None for the game's own textures alone. A shot
/// `waits` for each, a window draws on.
pub(crate) fn packs(on: bool, waits: bool) -> Option<Arc<Packs>> {
    let packs = || Packs::of(piney_mods::loaded().iter().filter_map(|m| m.textures.as_ref()));
    on.then(|| Arc::new(if waits { packs().at_once() } else { packs() }))
}

/// The renderer with no window, over `archive`, for the tests' pictures:
/// classic, or modern with `PINEY_RENDERER=modern`.
#[cfg(test)]
pub(crate) fn headless(
    archive: Arc<piney_data::archive::Archive>,
) -> Result<Box<dyn Renderer>, piney_render::GpuError> {
    let kind = match std::env::var("PINEY_RENDERER").as_deref() {
        Ok("modern") => Kind::Modern,
        _ => Kind::Classic,
    };
    kind.headless(archive)
}

#[cfg(test)]
impl Kind {
    pub(crate) fn headless(
        self,
        archive: Arc<piney_data::archive::Archive>,
    ) -> Result<Box<dyn Renderer>, piney_render::GpuError> {
        Ok(self.on(Gpu::headless()?, Assets::new(archive)))
    }
}
