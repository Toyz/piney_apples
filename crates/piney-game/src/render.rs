//! Which renderer draws the game's frames: the only place that names one.
//! The rest of the port knows the trait ([`Renderer`]).

use piney_render::{Assets, Gpu, Renderer};
use piney_render_classic::Gs;

/// The renderer on `gpu`: a window's, or [`Gpu::headless`].
pub(crate) fn on(gpu: Gpu, assets: Assets) -> Box<dyn Renderer> {
    Box::new(Gs::new(gpu, assets))
}

/// The renderer with no window, over `archive`, for the tests' pictures.
#[cfg(test)]
pub(crate) fn headless(
    archive: std::sync::Arc<piney_data::archive::Archive>,
) -> Result<Box<dyn Renderer>, piney_render::GpuError> {
    Ok(on(Gpu::headless()?, Assets::new(archive)))
}
