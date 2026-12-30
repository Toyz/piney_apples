//! Timestamp canvas commands using the same hooks as the offscreen benchmark.
//! Do not synchronize the CPU with the GPU while recording. Each draw uses a
//! new query pair. Only resolve pairs which were actually handed to the canvas.
use super::Row;
use piney_render::{Gpu, Renderer};

const PAIRS: usize = wgpu::QUERY_SET_MAX_QUERIES as usize / 2;
const FRAMES: usize = super::MAX;
pub(super) struct Timings {
    gpu: Gpu,
    sets: Vec<wgpu::QuerySet>,
    rows: Vec<usize>,
}

impl Timings {
    pub(super) fn new(gpu: &Gpu) -> Option<Self> {
        let features = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !gpu.device.features().contains(features) || gpu.queue.get_timestamp_period() <= 0.0 {
            return None;
        }
        let sets = (0..FRAMES.div_ceil(PAIRS))
            .map(|_| {
                gpu.device.create_query_set(&wgpu::QuerySetDescriptor {
                    label: Some("Deck window draw timestamps"),
                    ty: wgpu::QueryType::Timestamp,
                    count: (PAIRS * 2) as u32,
                })
            })
            .collect();
        Some(Self { gpu: gpu.clone(), sets, rows: Vec::with_capacity(FRAMES) })
    }

    pub(super) fn mark(&mut self, renderer: &mut dyn Renderer, index: usize) {
        if self.gpu.lost() || self.rows.last() == Some(&index) {
            return;
        }
        let n = self.rows.len();
        if let Some(set) = self.sets.get(n / PAIRS) {
            renderer.canvas_mut().timestamp_next_draw(set, (n % PAIRS * 2) as u32);
            self.rows.push(index);
        }
    }

    pub(super) fn resolve(&self, rows: &mut [Row]) {
        if self.gpu.lost() || std::thread::panicking() {
            return;
        }
        for (set, batch) in self.sets.iter().zip(self.rows.chunks(PAIRS)) {
            match super::super::timer::resolve(&self.gpu, set, batch.len()) {
                Ok(values) => {
                    for (&idx, ms) in batch.iter().zip(values) {
                        if let Some(r) = rows.get_mut(idx) {
                            r.gpu_us = ms.map(|v| (v * 1000.0).round() as u64);
                        }
                    }
                }
                Err(e) => {
                    tracing::warn!("GPU timestamp readback stopped: {e}");
                    break;
                }
            }
        }
    }
}
