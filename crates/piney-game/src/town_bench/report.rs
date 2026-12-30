//! No card or disc identifiers, paths, screenshots, or button logs.
use super::{NAMES, Row};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

fn spread(mut times: Vec<f64>) -> String {
    if times.is_empty() {
        return "n/a".to_string();
    }
    times.sort_by(f64::total_cmp);
    let at = |p: usize| times[(times.len() * p).div_ceil(100) - 1];
    format!("{:.3} / {:.3}", at(50), at(95))
}

pub(super) fn write(
    dir: &Path,
    adapter: &str,
    scale: u32,
    check: bool,
    rows: &[Row],
    comparisons: &[(&str, &str, usize, usize)],
) -> std::io::Result<()> {
    let mut csv = BufWriter::new(File::create_new(dir.join("frames.csv"))?);
    writeln!(
        csv,
        "phase,frame,renderer,order,step_ms,old_copy_ms,encode_ms,canvas_gpu_ms,draw_to_idle_ms,models,eligible_lod_swaps,reported_vertices"
    )?;
    for r in rows {
        let gpu = r.gpu.map(|x| format!("{x:.6}")).unwrap_or_default();
        writeln!(
            csv,
            "{},{},{},{},{:.6},{:.6},{:.6},{},{:.6},{},{},{}",
            r.phase,
            r.frame,
            NAMES[r.renderer],
            r.order + 1,
            r.step,
            r.old_copy,
            r.encode,
            gpu,
            r.done,
            r.models,
            r.finer,
            r.vertices
        )?;
    }
    csv.flush()?;
    let mut file = BufWriter::new(File::create_new(dir.join("summary.txt"))?);
    let title = if check { "Synthetic check only (no gameplay)" } else { "Mac Anu | Infection | Gate plaza" };
    writeln!(file, "{title}\nPiney Apples {}  /  offscreen comparison v1  /  {scale}x\n{adapter}", crate::BUILD)?;
    writeln!(
        file,
        "{} draws with valid GPU timestamps out of {}.",
        rows.iter().filter(|r| r.gpu.is_some()).count(),
        rows.len()
    )?;
    if !rows.iter().any(|r| r.gpu.is_some()) {
        writeln!(file, "GPU timestamps unavailable. Empty CSV values are missing measurements.")?;
    }
    let clock = if cfg!(unix) { "thread CPU" } else { "elapsed" };
    writeln!(file, "\nMedian / 95th percentile, in milliseconds. Step and encode use {clock} time.")?;
    writeln!(file, "The step runs once per frame for all three draws. Each draw waits for idle.")?;
    writeln!(
        file,
        "Old copy estimates CPU time to clone and drop the draw list once per step. Interactive runs skip it."
    )?;
    writeln!(file, "GPU spans bracket the canvas commands, excluding earlier uploads and presentation.")?;
    writeln!(file, "Draw to idle is elapsed time including submission and waiting. Do not add columns or infer FPS.")?;
    writeln!(file, "Matched uses the original model choices. Full uses the default Modern model choices.")?;
    for group in rows.chunk_by(|a, b| a.phase == b.phase) {
        let phase = group[0].phase;
        let n = group.len() / 3;
        let step = spread(group.iter().step_by(3).map(|r| r.step).collect());
        let old_copy = spread(group.iter().step_by(3).map(|r| r.old_copy).collect());
        let swaps = group.iter().step_by(3).filter(|r| r.finer > 0).count();
        writeln!(
            file,
            "\n{phase}  |  {n} frames  |  step {step} ms  |  old copy {old_copy} ms  |  {swaps} frames with finer models"
        )?;
        writeln!(file, "{:<18}{:<22}{:<22}Draw to idle", "Renderer", "Encode", "Canvas GPU")?;
        for (id, name) in NAMES.iter().enumerate() {
            let cases = || group.iter().filter(|r| r.renderer == id);
            let enc = spread(cases().map(|r| r.encode).collect());
            let gpu = spread(cases().filter_map(|r| r.gpu).collect());
            let done = spread(cases().map(|r| r.done).collect());
            writeln!(file, "{name:<18}{enc:<22}{gpu:<22}{done}")?;
        }
        for (_, name, off, total) in comparisons.iter().filter(|c| c.0 == phase) {
            writeln!(
                file,
                "{name} vs Classic, last frame only, {off} of {total} pixels differ by more than 2 in any RGB channel."
            )?;
        }
    }
    file.flush()
}

#[cfg(test)]
mod tests {
    #[test]
    fn nearest_rank_and_no_samples() {
        assert_eq!(super::spread(vec![]), "n/a");
        assert_eq!(super::spread((1..=100).rev().map(f64::from).collect()), "50.000 / 95.000");
    }
}
