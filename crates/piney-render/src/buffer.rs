//! Buffers that grow and are kept from frame to frame.

use crate::Gpu;

/// Room each starts with: a small scene's.
const START: u64 = 64 << 10;

/// A buffer and how much of it is used. Made again, twice the size, when it
/// must hold more; what was recorded from the smaller one keeps that.
pub struct Growing {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: wgpu::Buffer,
    used: u64,
}

fn make(gpu: &Gpu, label: &'static str, usage: wgpu::BufferUsages, size: u64) -> wgpu::Buffer {
    use wgpu::BufferUsages as Use;
    gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: usage | Use::COPY_DST | Use::COPY_SRC,
        mapped_at_creation: false,
    })
}

impl Growing {
    pub fn new(gpu: &Gpu, label: &'static str, usage: wgpu::BufferUsages) -> Growing {
        Growing { label, usage, buffer: make(gpu, label, usage, START), used: 0 }
    }

    pub fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    pub fn size(&self) -> u64 {
        self.buffer.size()
    }

    pub fn used(&self) -> u64 {
        self.used
    }

    pub fn clear(&mut self) {
        self.used = 0;
    }

    /// `items` after what it holds; the first one's place among them.
    pub fn append<T: bytemuck::Pod>(&mut self, gpu: &Gpu, items: &[T]) -> u32 {
        let (at, unit) = (self.used, std::mem::size_of::<T>() as u64);
        let bytes: &[u8] = bytemuck::cast_slice(items);
        let needed = at + bytes.len() as u64;
        if needed > self.buffer.size() {
            let bigger = make(gpu, self.label, self.usage, needed.next_power_of_two());
            if at > 0 {
                let mut encoder = gpu.device.create_command_encoder(&Default::default());
                encoder.copy_buffer_to_buffer(&self.buffer, 0, &bigger, 0, at);
                gpu.queue.submit([encoder.finish()]);
            }
            self.buffer = bigger;
        }
        gpu.queue.write_buffer(&self.buffer, at, bytes);
        self.used = needed;
        (at / unit) as u32
    }

    /// `items` in place of what it held.
    pub fn fill<T: bytemuck::Pod>(&mut self, gpu: &Gpu, items: &[T]) {
        self.clear();
        self.append(gpu, items);
    }
}
