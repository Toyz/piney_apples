//! The GPU a renderer draws with: a device, its queue and whether it is
//! lost. A window's renderer is given one ([`Gpu::new`]); the headless ones
//! of a process share one ([`Gpu::headless`]).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A device and its queue. Clones are the same device.
#[derive(Clone)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    lost: Arc<AtomicBool>,
}

impl Gpu {
    /// `device`, its loss followed from here on.
    pub fn new(device: wgpu::Device, queue: wgpu::Queue) -> Gpu {
        let lost = watch_loss(&device);
        Gpu { device, queue, lost }
    }

    /// The process's headless device, made on first use and again once lost.
    /// A device costs about 600 MB of address space on the NVIDIA driver, so
    /// a device per renderer made tests run side by side under `ulimit -v`
    /// run out: the devices were lost, and frames read back black (worklog
    /// 467).
    pub fn headless() -> Result<Gpu, GpuError> {
        static SHARED: std::sync::Mutex<Option<Gpu>> = std::sync::Mutex::new(None);
        let mut shared = SHARED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(gpu) = shared.as_ref().filter(|g| !g.lost()) {
            return Ok(gpu.clone());
        }
        let gpu = Gpu::alone()?;
        *shared = Some(gpu.clone());
        Ok(gpu)
    }

    /// One with no window that nobody else draws on, for counting what is
    /// held on it.
    pub fn alone() -> Result<Gpu, GpuError> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
            apply_limit_buckets: false,
        }))
        .map_err(GpuError::NoAdapter)?;
        let asked = wgpu::DeviceDescriptor { label: Some("gs"), ..Default::default() };
        let (device, queue) = pollster::block_on(adapter.request_device(&asked)).map_err(GpuError::NoDevice)?;
        Ok(Gpu::new(device, queue))
    }

    /// The device is gone (a driver reset, the GPU removed, out of memory):
    /// nothing more is drawn on it.
    pub fn lost(&self) -> bool {
        self.lost.load(Ordering::Acquire)
    }
}

/// A flag the device sets when it is lost. Once it is, what it is still
/// asked to do fails with errors that are logged, not fatal (they would
/// panic by default); out of memory counts as lost. Any other error panics
/// as wgpu's own handler does.
fn watch_loss(device: &wgpu::Device) -> Arc<AtomicBool> {
    let lost = Arc::new(AtomicBool::new(false));
    let flag = lost.clone();
    device.set_device_lost_callback(move |reason, message| {
        if reason != wgpu::DeviceLostReason::Destroyed || !message.is_empty() {
            tracing::error!("gs: the device is lost ({reason:?}): {message}");
        }
        flag.store(true, Ordering::Release);
    });
    let flag = lost.clone();
    device.on_uncaptured_error(Arc::new(move |e: wgpu::Error| {
        if matches!(e, wgpu::Error::OutOfMemory { .. }) {
            flag.store(true, Ordering::Release);
        }
        if !flag.load(Ordering::Acquire) {
            panic!("wgpu error: {e}");
        }
        tracing::warn!("gs: on a lost device: {e}");
    }));
    lost
}

/// A buffer holding `contents`, written through the queue rather than
/// mapped at creation: on a lost device the write fails quietly, where a
/// mapping panics.
pub fn filled(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    label: &str,
    usage: wgpu::BufferUsages,
    contents: &[u8],
) -> wgpu::Buffer {
    let size = (contents.len() as u64).next_multiple_of(wgpu::COPY_BUFFER_ALIGNMENT).max(wgpu::COPY_BUFFER_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut padded = contents.to_vec();
    padded.resize(size as usize, 0);
    queue.write_buffer(&buffer, 0, &padded);
    buffer
}

/// Why there is no GPU to draw with.
#[derive(Debug)]
pub enum GpuError {
    /// No graphics adapter at all.
    NoAdapter(wgpu::RequestAdapterError),
    /// The adapter gives no device.
    NoDevice(wgpu::RequestDeviceError),
}

impl std::fmt::Display for GpuError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GpuError::NoAdapter(e) => write!(f, "no graphics adapter: {e}"),
            GpuError::NoDevice(e) => write!(f, "the graphics adapter gives no device: {e}"),
        }
    }
}

impl std::error::Error for GpuError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            GpuError::NoAdapter(e) => Some(e),
            GpuError::NoDevice(e) => Some(e),
        }
    }
}
