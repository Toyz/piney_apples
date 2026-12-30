//! Optional window measurements for the Deck. No fences, per-frame I/O,
//! screen contents or general input log. Count fast-forward presses only. Resolve on exit, including when the capture window fills.
use std::fs::File;
use std::io::{BufWriter, Write};
use std::time::{Duration, Instant};

mod draw_timer;

/// CPU-side windows within the existing tick. No pad state, strings
/// from the game, or file paths are captured.
#[derive(Clone, Copy, Default)]
pub(crate) struct Stages {
    npc_moved: usize,
    npc_max: f32,
    chat_live: usize,
    chat_shift: usize,
    chat_max: f32,
    pub step: Duration,
    pub interpolate: Duration,
    pub render: Duration,
    pub feedback: Duration,
    pub speed: &'static str,
    pub context: &'static str,
    pub decision: &'static str,
    pub snow: usize,
    pub ff_presses: u32,
    pub ff_toggle: bool,
    pub motion: crate::deck::Motion,
    pub probe: piney_world::deck_probe::Probe,
    upload: piney_render::canvas::UploadStats,
    npcs: Option<usize>,
    distance: Option<u32>,
    movement: Option<u32>,
    shadow_count: usize,
    shadow_triangles: usize,
    shadow_size: (u16, u16),
    shadow_changed: Option<bool>,
    texture_bytes: Option<u64>,
    file_bytes: Option<u64>,
    pipelines: Option<usize>,
    vertices: Option<usize>,
    late: Duration,
    cpu: u64,
}

pub(crate) struct Trace {
    pub stages: Stages,
    movement: Option<Movement>,
    limit: Duration,
    last_position: Option<[f32; 2]>,
    last_shadow: Option<u64>,
    cpu_begin: f64,
    timer: Option<draw_timer::Timings>,
    wait: Duration,
    ready: Option<Duration>,
    models: Option<(usize, usize)>,
    #[cfg(target_os = "linux")]
    load: Option<load::Sampler>,
    file: File,
    rows: Vec<Row>,
    origin: Option<Instant>,
    begin: Instant,
    ticked: Instant,
    acquired: Option<Instant>,
    before: u64,
}

struct Row {
    stages: Stages,
    wait: Duration,
    ready: Option<Duration>,
    models: Option<(usize, usize)>,
    gpu_us: Option<u64>,
    at: Duration,
    steps: u64,
    tick: Duration,
    surface: Option<Duration>,
    present: Option<Duration>,
    total: Duration,
    output: crate::deck::Output,
    missed: u32,
}

#[cfg(target_os = "linux")]
mod load;

// Hard cap bounds memory even on unusual display refresh rates.
const MAX: usize = 60_000;
#[derive(Default)]
pub(crate) struct Movement {
    pub npcs: [Option<[f32; 2]>; 32],
    pub chat: [Option<(u32, i32, i32)>; 4],
}

impl Trace {
    pub(crate) fn requested() -> Option<Self> {
        let path = std::env::var_os("PINEY_REDRAW_CSV")?;
        match File::create_new(path) {
            Ok(file) => Some(Self::new(file)),
            Err(e) => {
                tracing::warn!("could not start redraw timings: {e}");
                None
            }
        }
    }

    fn new(file: File) -> Self {
        let now = Instant::now();
        Self {
            #[cfg(target_os = "linux")]
            load: load::Sampler::requested(),
            file,
            timer: None,
            stages: Stages::default(),
            movement: None,
            limit: Duration::from_secs(if std::env::var_os("PINEY_ORBIT_TRACE").is_some() { 900 } else { 360 }),
            last_position: None,
            last_shadow: None,
            cpu_begin: 0.0,
            wait: Duration::ZERO,
            ready: None,
            models: None,
            rows: Vec::with_capacity(MAX),
            origin: None,
            begin: now,
            ticked: now,
            acquired: None,
            before: 0,
        }
    }

    pub(crate) fn set_device(&mut self, gpu: &piney_render::Gpu) {
        self.timer = draw_timer::Timings::new(gpu);
    }

    // The previous sample stays in RAM only. Export aggregate deltas,
    // never names, text, world coordinates or speaker handles.
    pub(crate) fn movement(&mut self, m: Option<Movement>) {
        let Some(now) = m else {
            self.movement = None;
            return;
        };
        self.stages.chat_live = now.chat.iter().flatten().count();
        if let Some(last) = self.movement.replace(now) {
            let current = self.movement.as_ref().unwrap();
            for (a, b) in current.npcs.iter().zip(last.npcs) {
                if let (Some([x, y]), Some([u, v])) = (a, b) {
                    let delta = (x - u).hypot(y - v);
                    if delta > 0.01 && delta <= 100. {
                        self.stages.npc_moved += 1;
                        self.stages.npc_max = self.stages.npc_max.max(delta);
                    }
                }
            }
            for (a, b) in current.chat.iter().zip(last.chat) {
                if let (Some((id, x, y)), Some((prev, u, v))) = (a, b)
                    && *id == prev
                    && (*x != u || *y != v)
                {
                    self.stages.chat_shift += 1;
                    self.stages.chat_max = self.stages.chat_max.max((*x as f32 - u as f32).hypot(*y as f32 - v as f32));
                }
            }
        }
    }

    pub(crate) fn nearby(&mut self, sample: Option<([f32; 2], usize, Option<u32>)>) {
        let Some((pos, count, distance)) = sample else {
            self.last_position = None;
            return;
        };
        self.stages.npcs = Some(count);
        self.stages.distance = distance;
        if let Some(old) = self.last_position.replace(pos) {
            self.stages.movement = Some((pos[0] - old[0]).hypot(pos[1] - old[1]).round() as u32);
        }
    }

    pub(crate) fn after_draw(&mut self, renderer: &dyn piney_render::Renderer) {
        if self.models.is_none() {
            return;
        }
        let canvas = renderer.canvas();
        self.stages.upload = canvas.textures().upload_stats();
        self.stages.vertices = Some(renderer.vertices());
        // Avoid allocator reports and GPU readback in the hot path.
        if self.rows.len().is_multiple_of(60) || self.stages.upload.files_created > 0 {
            self.stages.texture_bytes = Some(canvas.textures().resident_bytes());
            self.stages.file_bytes = Some(canvas.assets.held().1);
            self.stages.pipelines = Some(renderer.counts().1);
        }
    }

    pub(crate) fn mark_draw(&mut self, renderer: &mut dyn piney_render::Renderer, frame: &piney_render::Frame) {
        // Compare the shadow packets actually submitted, including rebuilt
        // volumes on intermediate poses. This cannot measure final scanout.
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut hash = DefaultHasher::new();
        let mut count = 0;
        let mut with_nodes = 0;
        for c in &frame.cmds {
            if let piney_render::Cmd::Model(m) = c {
                count += 1;
                with_nodes += usize::from(!m.nodes.is_empty());
            } else if let piney_render::Cmd::Shadow(sh) = c {
                let s = &mut self.stages;
                if s.shadow_count == 0 {
                    s.shadow_size = (sh.width, sh.height);
                }
                s.shadow_count += 1;
                (sh.width, sh.height, sh.darkness, sh.rect.map(f32::to_bits)).hash(&mut hash);
                for tap in &sh.taps {
                    tap.map(f32::to_bits).hash(&mut hash);
                }
                for g in &sh.groups {
                    s.shadow_triangles += g.tris.len();
                    (g.alpha, g.tris.len()).hash(&mut hash);
                    for t in &g.tris {
                        (t.xy, t.z, t.add).hash(&mut hash);
                    }
                }
            }
        }
        let signature = (self.stages.shadow_count > 0).then(|| hash.finish());
        self.stages.shadow_changed = self.last_shadow.zip(signature).map(|(a, b)| a != b);
        self.last_shadow = signature;
        self.models = Some((count, with_nodes));
        if let Some(timer) = &mut self.timer {
            timer.mark(renderer, self.rows.len());
        }
    }

    pub(crate) fn handoff(&mut self, ready: Instant, waited: bool) {
        self.ready = Some(ready - self.begin);
        if waited {
            self.wait = ready.elapsed();
        }
    }

    pub(crate) fn start(&mut self, frame: u64, slot: Instant) {
        self.models = None;
        self.wait = Duration::ZERO;
        self.ready = None;
        self.begin = Instant::now();
        self.cpu_begin = super::cpu_ms();
        self.stages = Stages { late: self.begin.saturating_duration_since(slot), ..Default::default() };
        self.origin.get_or_insert(self.begin);
        #[cfg(target_os = "linux")]
        if let Some(load) = &mut self.load {
            load.sample(self.begin);
        }
        self.before = frame;
        self.acquired = None;
    }

    pub(crate) fn ticked(&mut self) {
        self.ticked = Instant::now();
        self.stages.cpu = ((super::cpu_ms() - self.cpu_begin) * 1000.0).round() as u64;
    }

    pub(crate) fn acquired(&mut self) {
        self.acquired = Some(Instant::now());
    }

    /// True at the recording limit. Dropping this trace then writes once.
    pub(crate) fn end(&mut self, end: Instant, frame: u64, output: crate::deck::Output, missed: u32) -> bool {
        let at = self.begin - self.origin.unwrap_or(self.begin);
        self.rows.push(Row {
            stages: self.stages,
            at,
            steps: frame.saturating_sub(self.before),
            tick: self.ticked - self.begin,
            surface: self.acquired.map(|s| s - self.ticked),
            present: self.acquired.map(|s| (end - s).saturating_sub(self.wait)),
            wait: self.wait,
            ready: self.ready,
            models: self.models,
            gpu_us: None,
            total: end - self.begin,
            output,
            missed,
        });
        self.rows.len() >= MAX || at >= self.limit
    }
}

impl Drop for Trace {
    fn drop(&mut self) {
        if let Some(t) = self.timer.take() {
            t.resolve(&mut self.rows);
        }
        let mut out = BufWriter::new(&self.file);
        if let Err(e) = write(&mut out, &self.rows).and_then(|()| out.flush()) {
            tracing::warn!("could not save redraw timings: {e}");
        }
    }
}

fn write(out: &mut impl Write, rows: &[Row]) -> std::io::Result<()> {
    writeln!(
        out,
        "start_us,interval_us,outside_redraw_us,game_steps,tick_draw_us,acquire_us,present_us,total_us,pose,models_interpolated,missed_slots,rigid_matches,handoff_wait_us,ready_us,finish_interval_us,canvas_gpu_us,model_draws,draws_with_nodes,snow_interpolated,speed,context,decision,step_us,interpolate_us,render_us,feedback_us,tick_cpu_us,slot_late_us,snow_visible,models_matched,arc_models,camera_turn_mdeg,camera_travel,npc_count,nearest_npc_xy,player_travel,no_partner,nonmutual,invalid_matrix,node_candidates,node_matched,shadow_passes,shadow_tris,shadow_width,shadow_height,shadow_changed,upload_hits,reserve_hits,reserve_saved_bytes,upload_new,upload_bytes,file_new,file_bytes,upload_expired,bypassed,evicted,budget_bytes,reserve_charged,reserve_payload,reserve_entries,upload_us,file_us,texture_bytes,ccs_bytes,pipelines,vertices,follow_target_step,retry_status,strict_matched,retry_matched,retry_static,retry_us,ff_presses,ff_mode,skin_recovered,skin_no_partner,skin_nonmutual,skin_invalid,shadow_casts,shadow_rebuilt,shadow_static,shadow_missing_or_duplicate,shadow_rejected,shadow_changed_passes,shadow_unpaired,shadow_us,partial_retry,camera_calls,line_hit,sphere_push,correction_units,final_radius,room_lights,light_draw_calls,light_again_calls,first_pattern,first_alpha4096,root_rejected,joint_rejected_draws,first_joint_model,first_joint_index,first_joint_reason,stride_eligible,stride_applied,player_dust_requests,player_dust_spawned,other_dust_spawned,area_kind,chip_x,chip_y,ground_tiles,covers,fading,terrain_ids,terrain_opacity,radius_delta,display_radius,return_candidate,return_applied,desired_distance,cleared_contact,target_travel,view_dot,line_poly,sphere_poly,sphere_offset,smoke_requests,npc_slots_moved,npc_max_step,chat_live,chat_slots_moved,chat_max_shift,glows_visible,glows_matched,glows_alpha,glows_motion,glows_applied,paw_seen,paw_paired,paw_changed,status_seen,status_paired,status_changed,cursor_seen,cursor_paired,cursor_changed,other_sprites,spell_runs,skill_starts,anchor_ambiguous,anchor_us,mac_anu_object_mask,skill_updates,effect_draws,circles,ring_seen,ring_paired,ring_changed,water_seen,water_paired,water_changed,chest_casts,chest_paired,chest_rebuilt,bubble_seen,bubble_paired,bubble_changed,pickup_seen,pickup_paired,pickup_changed,reflection_seen,reflection_paired,reflection_changed,ambient_requests,flare_requests,spark_requests,ambient_pairs,ambient_patterns,ambient_alpha,smoke_seen,smoke_paired,smoke_changed,cloud_seen,cloud_paired,cloud_changed,mist_seen,mist_paired,mist_changed,smoke_enter,smoke_leave,smoke_motion,smoke_alpha,smoke_active,smoke_oldest,smoke_max_life,smoke_fading,other_row_plus_one_1,other_row_plus_one_2,other_row_plus_one_3,other_row_plus_one_4,cast_foe_seen,cast_foe_ambiguous,cast_foe_alpha,cast_foe_unsafe,cast_foe_static,cast_foe_rebuilt,cast_dying_seen,cast_dying_ambiguous,cast_dying_alpha,cast_dying_unsafe,cast_dying_static,cast_dying_rebuilt,cast_npc_seen,cast_npc_ambiguous,cast_npc_alpha,cast_npc_unsafe,cast_npc_static,cast_npc_rebuilt,cast_object_seen,cast_object_ambiguous,cast_object_alpha,cast_object_unsafe,cast_object_static,cast_object_rebuilt,cast_party_seen,cast_party_ambiguous,cast_party_alpha,cast_party_unsafe,cast_party_static,cast_party_rebuilt,cast_other_seen,cast_other_ambiguous,cast_other_alpha,cast_other_unsafe,cast_other_static,cast_other_rebuilt,aim_seen,aim_paired,aim_changed,attack_seen,attack_paired,attack_changed,health_seen,health_paired,health_changed,broken_seen,broken_paired,broken_changed,protect_seen,protect_paired,protect_changed,chat_expired,chat_unlisted,chat_no_point,chat_layout,chat_window,chat_label,lens_seen,lens_paired,lens_changed,gate_seen,gate_paired,gate_material,gate_changed,field_pairs,field_alpha,field_uv,field_changed"
    )?;
    let mut previous: Option<&Row> = None;
    for r in rows {
        write!(out, "{},", r.at.as_micros())?;
        if let Some(p) = previous {
            let dt = r.at - p.at;
            write!(out, "{},{},", dt.as_micros(), dt.saturating_sub(p.total).as_micros())?;
        } else {
            write!(out, ",,")?;
        }
        write!(out, "{},{},", r.steps, r.tick.as_micros())?;
        if let (Some(s), Some(p)) = (r.surface, r.present) {
            write!(out, "{},{},", s.as_micros(), p.as_micros())?;
        } else {
            write!(out, ",,")?;
        }
        let (pose, n) = r.output.fields();
        let (rigid, flakes) = match r.output {
            crate::deck::Output::Intermediate(_, rigid, flakes) => (rigid, flakes),
            _ => (0, 0),
        };
        write!(out, "{},{},{},{},{},{},", r.total.as_micros(), pose, n, r.missed, rigid, r.wait.as_micros())?;
        if let Some(ready) = r.ready {
            write!(out, "{}", ready.as_micros())?;
        }
        write!(out, ",")?;
        if let Some(p) = previous
            && r.surface.is_some()
            && p.surface.is_some()
        {
            write!(out, "{}", (r.at + r.total).saturating_sub(p.at + p.total).as_micros())?;
        }
        write!(out, ",")?;
        if let Some(g) = r.gpu_us {
            write!(out, "{g}")?;
        }
        if let Some((models, nodes)) = r.models {
            write!(out, ",{models},{nodes},{flakes}")?;
        } else {
            write!(out, ",,,{flakes}")?;
        }
        let s = &r.stages;
        write!(
            out,
            ",{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            s.speed,
            s.context,
            s.decision,
            s.step.as_micros(),
            s.interpolate.as_micros(),
            s.render.as_micros(),
            s.feedback.as_micros(),
            s.cpu,
            s.late.as_micros(),
            s.snow,
            s.motion.matched,
            s.motion.curved,
            s.motion.turn_mdeg,
            s.motion.travel
        )?;
        macro_rules! col {
            ($v:expr) => {{
                write!(out, ",")?;
                if let Some(n) = $v {
                    write!(out, "{n}")?;
                }
            }};
        }
        col!(s.npcs);
        col!(s.distance);
        col!(s.movement);
        let m = s.motion;
        write!(out, ",{},{},{},{},{}", m.unmatched, m.ambiguous, m.invalid, m.skinned, m.skinned_matched)?;
        let u = s.upload;
        if r.models.is_some() {
            write!(out, ",{},{},{},{}", s.shadow_count, s.shadow_triangles, s.shadow_size.0, s.shadow_size.1)?;
            col!(s.shadow_changed.map(u8::from));
            write!(
                out,
                ",{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
                u.hits,
                u.restored,
                u.restored_bytes,
                u.created,
                u.created_bytes,
                u.files_created,
                u.file_bytes,
                u.expired,
                u.bypassed,
                u.evicted,
                u.budget,
                u.charged,
                u.payload,
                u.entries,
                u.upload_us,
                u.file_us
            )?;
        } else {
            write!(out, "{}", ",".repeat(21))?;
        }
        col!(s.texture_bytes);
        col!(s.file_bytes);
        col!(s.pipelines);
        col!(s.vertices);
        let attempt = s.motion.retry;
        col!(attempt.target_travel.map(|d| d.round() as u32));
        write!(out, ",{}", attempt.status)?;
        col!(attempt.strict);
        col!(attempt.candidate);
        col!(attempt.locked);
        col!(attempt.micros);
        let h = m.shadow;
        let mode = if s.ff_presses == 0 {
            ""
        } else if s.ff_toggle {
            "toggle"
        } else {
            "hold"
        };
        write!(
            out,
            ",{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            s.ff_presses,
            mode,
            m.rescued,
            m.skin_missing,
            m.skin_ambiguous,
            m.skin_invalid,
            h.casts,
            h.rebuilt,
            h.unchanged,
            h.ambiguous,
            h.rejected,
            h.changed_passes,
            h.unpaired,
            m.shadow_us
        )?;
        let p = s.probe;
        write!(
            out,
            ",{},{},{},{},{:.2},{:.2},{},{},{}",
            u8::from(attempt.partial),
            p.camera,
            u8::from(p.line),
            u8::from(p.sphere),
            p.offset,
            p.radius,
            p.lights,
            p.draws,
            p.holds
        )?;
        col!(p.pattern);
        col!(p.alpha);
        let stride = m.stride;
        write!(out, ",{},{}", stride.root, stride.joints)?;
        col!(stride.model);
        col!(stride.node);
        write!(
            out,
            ",{},{},{},{},{},{}",
            stride.reason, stride.eligible, stride.applied, p.player_steps, p.player_dust, p.other_dust
        )?;
        col!(p.area);
        col!(p.centre.map(|c| c.0));
        col!(p.centre.map(|c| c.1));
        write!(
            out,
            ",{},{},{},s{:016x},a{:016x},{:.2}",
            p.ground, p.covers, p.fading, p.selection, p.opacity, p.raw_return
        )?;
        col!(p.shown_radius);
        col!(p.candidate);
        write!(out, ",{}", u8::from(p.screen.is_some()))?;
        col!(p.desired);
        write!(out, ",{}", u8::from(p.release))?;
        col!(p.target_delta);
        col!(p.axis_dot);
        col!(p.line_face);
        col!(p.sphere_face);
        let s = &r.stages;
        let l = m.lamps;
        write!(
            out,
            ",{:.2},{},{},{:.2},{},{},{:.2},{},{},{},{},{}",
            p.sphere_offset,
            p.smoke,
            s.npc_moved,
            s.npc_max,
            s.chat_live,
            s.chat_shift,
            s.chat_max,
            l.visible,
            l.paired,
            l.alpha,
            l.moved,
            l.applied
        )?;
        let a = m.anchors;
        for group in [a.paw, a.status, a.cursor] {
            write!(out, ",{},{},{}", group[0], group[1], group[2])?;
        }
        write!(out, ",{},{},{},{},{},", a.other, a.spell_steps, a.starts, a.ambiguous, a.micros)?;
        if let Some(mask) = p.ships {
            write!(out, "{mask}")?;
        }
        write!(out, ",{},{},{}", a.skill_updates, a.effect_draws, a.circles)?;
        for [seen, paired, changed] in
            [a.ring, a.water, m.shadow.boxes, a.bubble, a.pickup, a.reflect, a.field_fx, a.field_change]
        {
            write!(out, ",{seen},{paired},{changed}")?;
        }
        for value in a
            .smoke
            .into_iter()
            .chain(a.cloud)
            .chain(a.mist)
            .chain(a.trail)
            .chain(a.unknown)
            .chain(h.owners.into_iter().flatten())
            .chain(a.hud.into_iter().flatten())
            .chain(a.chat)
            .chain(a.flares)
            .chain(m.gate_sample)
            .chain(m.materials)
        {
            write!(out, ",{value}")?;
        }
        writeln!(out)?;
        previous = Some(r);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_repeat_from_no_surface() {
        let d = Duration::from_micros;
        let rows = [
            Row {
                stages: Stages { speed: "1x", context: "field", decision: "midpoint", snow: 8, ..Default::default() },
                at: d(0),
                wait: d(0),
                ready: Some(d(4320)),
                models: Some((8, 3)),
                gpu_us: Some(1324),
                steps: 1,
                tick: d(4000),
                surface: Some(d(300)),
                present: Some(d(40)),
                total: d(4340),
                output: crate::deck::Output::Intermediate(4, 2, 7),
                missed: 0,
            },
            Row {
                stages: Stages {
                    ff_presses: 1,
                    ff_toggle: true,
                    speed: "3x",
                    context: "field",
                    decision: "fast",
                    ..Default::default()
                },
                at: d(16680),
                wait: d(0),
                ready: None,
                models: None,
                gpu_us: None,
                steps: 0,
                tick: d(3),
                surface: None,
                present: None,
                total: d(9),
                output: crate::deck::Output::Repeat,
                missed: 2,
            },
        ];
        let mut csv = Vec::new();
        write(&mut csv, &rows).unwrap();
        let csv = String::from_utf8(csv).unwrap();
        assert!(csv.lines().last().unwrap().contains(",1,toggle,"));
        assert!(csv.lines().all(|row| row.split(',').count() == 268));
        let csv =
            csv.lines().map(|line| line.split(',').take(33).collect::<Vec<_>>().join(",") + "\n").collect::<String>();
        assert!(csv.ends_with("0,,,1,4000,300,40,4340,intermediate,4,0,2,0,4320,,1324,8,3,7,1x,field,midpoint,0,0,0,0,0,0,8,0,0,0,0\n16680,16680,12340,0,3,,,9,repeat,0,2,0,0,,,,,,0,3x,field,fast,0,0,0,0,0,0,0,0,0,0,0\n"));
    }
}
