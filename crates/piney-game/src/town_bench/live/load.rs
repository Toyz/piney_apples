//! Optional Linux counters. Measure CPU only four times a second. Sysfs
//! reads and file writes stay on a separate thread, outside the draw loop.
use rustix::time::{ClockId, clock_gettime};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::{Duration, Instant};

struct Reading {
    elapsed: Duration,
    wall_ms: f64,
    thread_ms: f64,
    process_ms: f64,
}

pub(super) struct Sampler {
    sender: SyncSender<Reading>,
    last: Option<(Instant, f64, f64)>,
    start: Option<Instant>,
}

fn gpu_counter() -> Option<PathBuf> {
    let mut cards = fs::read_dir("/sys/class/drm").ok()?.flatten().filter_map(|entry| {
        let name = entry.file_name();
        name.to_str()?.strip_prefix("card")?.parse::<u32>().ok()?;
        let d = entry.path().join("device");
        let p = d.join("gpu_busy_percent");
        (fs::read_to_string(d.join("vendor")).ok()?.trim() == "0x1002" && p.is_file()).then_some(p)
    });
    let p = cards.next()?;
    cards.next().is_none().then_some(p)
}

fn number(text: &str, label: &str) -> String {
    text.lines()
        .find_map(|s| s.strip_prefix(label))
        .and_then(|s| s.split_whitespace().next()?.parse::<u64>().ok())
        .map(|n| n.to_string())
        .unwrap_or_default()
}

impl Sampler {
    pub(super) fn requested() -> Option<Self> {
        let mut f = File::create_new(std::env::var_os("PINEY_LOAD_CSV")?).ok()?;
        writeln!(f, "elapsed_ms,interval_ms,main_cpu_pct,process_cpu_pct,amd_gpu_busy_pct,rss_kib,peak_rss_kib,available_kib,amd_vram_used_bytes,amd_gtt_used_bytes,read_bytes").ok()?;
        let (sender, receiver) = sync_channel::<Reading>(2);
        std::thread::Builder::new()
            .name("deck-counters".into())
            .spawn(move || {
                let gpu = gpu_counter();
                for r in receiver {
                    let busy = gpu
                        .as_ref()
                        .and_then(|p| fs::read_to_string(p).ok())
                        .and_then(|s| s.trim().parse::<u32>().ok())
                        .filter(|v| *v <= 100)
                        .map(|v| v.to_string())
                        .unwrap_or_default();
                    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
                    let mem = fs::read_to_string("/proc/meminfo").unwrap_or_default();
                    let io = fs::read_to_string("/proc/self/io").unwrap_or_default();
                    let device = |name: &str| {
                        gpu.as_ref()
                            .and_then(|p| fs::read_to_string(p.parent()?.join(name)).ok())
                            .and_then(|s| s.trim().parse::<u64>().ok())
                            .map(|n| n.to_string())
                            .unwrap_or_default()
                    };
                    let scale = 100.0 / r.wall_ms;
                    if writeln!(
                        f,
                        "{},{:.2},{:.2},{:.2},{},{},{},{},{},{},{}",
                        r.elapsed.as_millis(),
                        r.wall_ms,
                        scale * r.thread_ms,
                        scale * r.process_ms,
                        busy,
                        number(&status, "VmRSS:"),
                        number(&status, "VmHWM:"),
                        number(&mem, "MemAvailable:"),
                        device("mem_info_vram_used"),
                        device("mem_info_gtt_used"),
                        number(&io, "read_bytes:")
                    )
                    .is_err()
                    {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { sender, last: None, start: None })
    }

    pub(super) fn sample(&mut self, now: Instant) {
        if let Some((at, _, _)) = self.last
            && now - at < Duration::from_millis(250)
        {
            return;
        }
        let start = *self.start.get_or_insert(now);
        let thread = super::super::cpu_ms();
        let t = clock_gettime(ClockId::ProcessCPUTime);
        let process = t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6;
        if let Some((at, t0, p0)) = self.last.replace((now, thread, process)) {
            let _ = self.sender.try_send(Reading {
                elapsed: now - start,
                wall_ms: (now - at).as_secs_f64() * 1000.0,
                thread_ms: thread - t0,
                process_ms: process - p0,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cadence_and_cpu_units() {
        let (sender, rx) = sync_channel(2);
        let mut s = Sampler { sender, last: None, start: None };
        let now = Instant::now();
        s.sample(now);
        s.sample(now + Duration::from_millis(249));
        assert!(rx.try_recv().is_err());
        s.sample(now + Duration::from_millis(253));
        let r = rx.try_recv().unwrap();
        assert_eq!(r.elapsed.as_millis(), 253);
        assert!((r.wall_ms - 253.0).abs() < 0.001);
        assert!(r.thread_ms >= 0.0 && r.process_ms >= 0.0);
    }
}
