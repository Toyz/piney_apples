//! A pair of query slots per measured draw. Resolve once after the run.
//! A device without encoder timestamps still gives CPU and wall times.
use piney_render::Gpu;
use std::sync::mpsc;
use std::time::Duration;

pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub(super) fn device(pairs: usize) -> Result<(Gpu, String, Option<wgpu::QuerySet>)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    }))?;
    let info = adapter.get_info();
    let name =
        format!("{} ({:?}, {:?}, {} {})", info.name, info.backend, info.device_type, info.driver, info.driver_info);
    let timing = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
    let timed = adapter.features().contains(timing) && std::env::var_os("PINEY_NO_TIMESTAMPS").is_none();
    let desc = wgpu::DeviceDescriptor {
        label: Some("renderer comparison"),
        required_features: if timed { timing } else { wgpu::Features::empty() },
        ..Default::default()
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&desc))?;
    let queries = (timed && queue.get_timestamp_period() > 0.0).then(|| {
        device.create_query_set(&wgpu::QuerySetDescriptor {
            label: Some("canvas times"),
            ty: wgpu::QueryType::Timestamp,
            count: (pairs * 2) as u32,
        })
    });
    Ok((Gpu::new(device, queue), name, queries))
}

pub(super) fn finish(gpu: &Gpu) -> Result<()> {
    gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(30)) })?;
    if gpu.lost() {
        return Err("graphics device lost during the comparison".into());
    }
    Ok(())
}

fn ms(start: u64, end: u64, period_ns: f32) -> Option<f64> {
    let delta = end.checked_sub(start)?;
    (delta > 0).then_some(delta as f64 * f64::from(period_ns) / 1e6)
}

pub(super) fn resolve(gpu: &Gpu, queries: &wgpu::QuerySet, count: usize) -> Result<Vec<Option<f64>>> {
    let size = (count * 16) as u64;
    let buffer = |usage| {
        gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("canvas timestamps"),
            size,
            usage,
            mapped_at_creation: false,
        })
    };
    let raw = buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC);
    let cpu = buffer(wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ);
    let mut enc = gpu.device.create_command_encoder(&Default::default());
    enc.resolve_query_set(queries, 0..(count * 2) as u32, &raw, 0);
    enc.copy_buffer_to_buffer(&raw, 0, &cpu, 0, size);
    gpu.queue.submit([enc.finish()]);
    let (sender, receiver) = mpsc::channel();
    cpu.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = sender.send(r);
    });
    finish(gpu)?;
    receiver.recv_timeout(Duration::from_secs(2))??;
    let bytes = cpu.slice(..).get_mapped_range()?;
    let period = gpu.queue.get_timestamp_period();
    let values = bytes
        .as_chunks::<16>()
        .0
        .iter()
        .map(|b| {
            let a = u64::from_le_bytes(b[..8].try_into().unwrap());
            let z = u64::from_le_bytes(b[8..].try_into().unwrap());
            ms(a, z, period)
        })
        .collect();
    drop(bytes);
    cpu.unmap();
    Ok(values)
}

#[cfg(test)]
mod tests {
    #[test]
    fn device_ticks_to_milliseconds() {
        assert_eq!(super::ms(123, 2_000_123, 0.5), Some(1.0));
        assert_eq!(super::ms(6, 5, 1.0), None);
        assert_eq!(super::ms(5, 5, 1.0), None);
    }
}
