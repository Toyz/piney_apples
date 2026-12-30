//! Same-frame, offscreen comparison of the two renderers in Mac Anu.
//! Never used by a normal game. No presentation, sound, card, or input log.
pub(crate) mod live;
mod report;
mod timer;

use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use crate::{Mode, render::Kind};
use piney_data::archive::Archive;
use piney_input::{Pad, Raw};
use piney_render::{Assets, Cmd, Frame};
use timer::Result;

const NAMES: [&str; 3] = ["classic", "modern-matched", "modern-full"];
// Each renderer leads, follows, and finishes equally often.
const ORDERS: [[usize; 3]; 6] = [[0, 1, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0], [0, 2, 1], [1, 0, 2]];

struct Row {
    phase: &'static str,
    frame: usize,
    renderer: usize,
    order: usize,
    step: f64,
    old_copy: f64,
    encode: f64,
    done: f64,
    gpu: Option<f64>,
    models: usize,
    finer: usize,
    vertices: usize,
}

#[cfg(unix)]
fn cpu_ms() -> f64 {
    let t = rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    t.tv_sec as f64 * 1e3 + t.tv_nsec as f64 / 1e6
}
#[cfg(not(unix))]
fn cpu_ms() -> f64 {
    static START: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);
    START.elapsed().as_secs_f64() * 1e3
}

/// Change only the finer-mesh hint, outside the timed region. Only the two
/// districts with light copies can be different. No change to game state.
fn original_lod(frame: &Frame) -> Option<Frame> {
    if !frame.cmds.iter().any(|c| matches!(c, Cmd::Model(m) if m.finest() != m.model)) {
        return None;
    }
    let mut light = frame.clone();
    for cmd in &mut light.cmds {
        if let Cmd::Model(m) = cmd {
            m.finer = None;
        }
    }
    Some(light)
}

pub(super) fn measure(dir: &Path, mode: &mut dyn Mode, data: &Arc<Archive>, scale: u32, check: bool) -> ExitCode {
    match compare(dir, mode, data, scale, check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Renderer comparison stopped: {e}");
            ExitCode::FAILURE
        }
    }
}

fn compare(dir: &Path, mode: &mut dyn Mode, data: &Arc<Archive>, scale: u32, check: bool) -> Result<()> {
    if !check && !(1..=3).contains(&scale) {
        return Err("choose a render scale from 1 to 3 for this comparison".into());
    }
    std::fs::create_dir(dir).map_err(|e| format!("need a fresh results directory {}: {e}", dir.display()))?;
    let phases: &[(&str, u8)] =
        if check { &[("synthetic", 128)] } else { &[("gate", 128), ("zoom-out", 255), ("zoom-in", 0)] };
    let n = if check { 6 } else { 120 };
    let count = phases.len() * n * NAMES.len();
    let (gpu, name, queries) = timer::device(count)?;
    eprintln!("Device: {name}. Encoder timestamps: {}", queries.is_some());
    let mut renders = [Kind::Classic, Kind::Modern, Kind::Modern].map(|k| {
        let mut renderer = k.on(gpu.clone(), Assets::new(data.clone()));
        renderer.set_scale(scale);
        renderer
    });
    let mut pad = Pad::default();
    let mut rows = Vec::with_capacity(count);
    let mut comparisons = Vec::new();
    // Run through the entry fade. Mac Anu starts without story scripts.
    // Keep presenting the same game commands to all three renderers.
    if !check {
        for _ in 0..180 {
            pad.read(&Raw::default());
            mode.step(&pad);
            mode.take_events();
        }
    }
    for &(phase, ry) in phases {
        eprintln!("Testing {phase}...");
        // The default A-1 controls use the right stick vertically for zoom.
        // Hold during settling only. Camera collisions may limit its travel.
        let settle = if check { 1 } else { 36 };
        for i in 0..(settle + n) {
            let sample = i.checked_sub(settle);
            pad.read(&Raw { ry: if sample.is_none() { ry } else { 128 }, ..Raw::default() });
            let t0 = cpu_ms();
            let frame = mode.step(&pad);
            let step = cpu_ms() - t0;
            mode.take_events();
            // The stock window clones and drops the draw list every step
            // even with rewind disabled. Estimate that separately, outside
            // the game step and every timed draw. No state serialization.
            let t0 = cpu_ms();
            drop(std::hint::black_box(frame.clone()));
            let old_copy = cpu_ms() - t0;
            let light = original_lod(&frame);
            let models = frame.cmds.iter().filter(|c| matches!(c, Cmd::Model(_))).count();
            let finer = frame.cmds.iter().filter(|c| matches!(c, Cmd::Model(m) if m.finest() != m.model)).count();
            if !check && sample.is_some() && models == 0 {
                return Err("the scene has no models, refusing to report a blank frame".into());
            }
            for (order, &renderer) in ORDERS[i % ORDERS.len()].iter().enumerate() {
                let draw = if renderer == 1 { light.as_ref().unwrap_or(&frame) } else { &frame };
                let r = &mut renders[renderer];
                r.set_overlay(mode.archive());
                r.set_looks(mode.looks());
                if let (Some(q), Some(_)) = (&queries, sample) {
                    r.canvas_mut().timestamp_next_draw(q, (rows.len() * 2) as u32);
                }
                let start = Instant::now();
                let t = cpu_ms();
                r.render(draw);
                let encode = cpu_ms() - t;
                // Isolate draws. End-to-idle is diagnostic wall time, not FPS.
                timer::finish(&gpu)?;
                let done = start.elapsed().as_secs_f64() * 1e3;
                if let Some(f) = sample {
                    rows.push(Row {
                        phase,
                        frame: f,
                        renderer,
                        order,
                        step,
                        old_copy,
                        encode,
                        done,
                        gpu: None,
                        models,
                        finer,
                        vertices: r.vertices(),
                    });
                }
            }
        }
        // One sample per phase outside the timed loop. Keep counts, never pixels.
        let reference = renders[0].read_back();
        if reference.is_empty() || reference.as_chunks::<4>().0.iter().all(|p| p == &reference[..4]) {
            return Err("flat reference image, check the graphics driver".into());
        }
        for (index, renderer) in renders.iter().enumerate().skip(1) {
            let other = renderer.read_back();
            if reference.len() != other.len() {
                return Err("renderer size mismatch".into());
            }
            let off = reference
                .as_chunks::<4>()
                .0
                .iter()
                .zip(other.as_chunks::<4>().0.iter())
                .filter(|(a, b)| a[..3].iter().zip(&b[..3]).any(|(&x, &y)| x.abs_diff(y) > 2))
                .count();
            comparisons.push((phase, NAMES[index], off, reference.len() / 4));
            if check && off > 0 {
                return Err("primitive self-check differs".into());
            }
        }
    }
    if let Some(q) = queries {
        for (row, time) in rows.iter_mut().zip(timer::resolve(&gpu, &q, count)?) {
            row.gpu = time;
        }
    }
    report::write(dir, &name, scale, check, &rows, &comparisons)?;
    Ok(())
}

/// A disc-free test of the whole path, through both backends and the report.
/// A synthetic primitive is only a wiring check, never a performance result.
struct Sample;
impl Mode for Sample {
    fn title(&self) -> String {
        "Synthetic".into()
    }
    fn step(&mut self, _: &Pad) -> Frame {
        use piney_render::{AlphaTest, Depth, DrawState, Prim, PrimKind, Rgba, Scissor, Vertex};
        let mut f = Frame::new();
        let vertex = |x, y| Vertex { x, y, rgba: Rgba([75, 185, 221, 128]), ..Default::default() };
        let state = DrawState {
            blend: None,
            alpha_test: AlphaTest::Off,
            depth: Depth::NONE,
            texture: None,
            scissor: Scissor::FULL,
            fog: None,
        };
        f.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state,
            verts: vec![vertex(64.0, 80.0), vertex(240.0, 330.0)],
        }));
        f
    }
}

pub(super) fn check(dir: &Path, scale: u32) -> ExitCode {
    let Ok(a) = Archive::of_members(&[]) else { return ExitCode::FAILURE };
    measure(dir, &mut Sample, &Arc::new(a), scale.clamp(1, 3), true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_order_balances_each_renderer() {
        for pos in 0..3 {
            for id in 0..3 {
                assert_eq!(super::ORDERS.iter().filter(|a| a[pos] == id).count(), 2);
            }
        }
    }
}
