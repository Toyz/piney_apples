//! Optional Deck presentation cadence. The simulation retains its own clock.
//! A target is measured from the previous slot, never from the end of a draw.
pub(crate) mod anchor;
pub(crate) mod glow;
pub(crate) mod journal;
mod pose;
mod prism;
pub(crate) mod snow;

// Reuse the renderer's own scissor/position adjustment. Capture occurs
// before the Session applies wide margins to the finished command list.
fn widen_sprites<'a>(width: u16, sprites: impl Iterator<Item = &'a mut piney_render::Prim>) {
    let margin = width.saturating_sub(piney_render::SCREEN_WIDTH) / 2;
    if margin == 0 {
        return;
    }
    let mut batch = Frame::new();
    for p in sprites {
        batch.width = piney_render::SCREEN_WIDTH;
        batch.cmds.push(piney_render::Cmd::Prim(p.clone()));
        batch.widen(margin);
        if let Some(piney_render::Cmd::Prim(v)) = batch.cmds.pop() {
            *p = v;
        }
    }
}

use piney_desktop::draw::shadow::sample;
use piney_render::Frame;
use std::time::{Duration, Instant};

pub(crate) type Scene = [i32; 6];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub(crate) enum Output {
    #[default]
    Repeat,
    Original,
    Intermediate(usize, usize, usize),
    Other,
}

impl Output {
    pub fn fields(self) -> (&'static str, usize) {
        match self {
            Self::Repeat => ("repeat", 0),
            Self::Original => ("original", 0),
            Self::Intermediate(n, _, _) => ("intermediate", n),
            Self::Other => ("other", 0),
        }
    }
}

#[derive(Default)]
pub(crate) struct History(
    Option<Scene>,
    Option<glam::Mat4>,
    snow::Frames,
    pub Motion,
    Option<glam::Vec3>,
    pub sample::History,
    glow::Frames,
    anchor::Frames,
);

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Pivot {
    #[default]
    Off,
    Observe,
    Show,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Retry {
    pub mode: Pivot,
    pub partial_mode: Pivot,
    pub partial: bool,
    pub target_travel: Option<f32>,
    pub status: &'static str,
    pub strict: Option<usize>,
    pub candidate: Option<usize>,
    pub locked: Option<usize>,
    pub micros: Option<u64>,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Stride {
    pub mode: Pivot,
    pub root: usize,
    pub joints: usize,
    pub model: Option<u32>,
    pub node: Option<usize>,
    pub reason: &'static str,
    pub eligible: usize,
    pub applied: usize,
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Motion {
    pub gate_sample: [usize; 4],
    pub materials: [usize; 4],
    pub lamps: glow::Counts,
    pub anchors: anchor::Counts,
    pub anchor_mode: Pivot,
    pub ripple: bool,
    pub prism: prism::Options,
    pub glow_mode: Pivot,
    pub stride: Stride,
    pub enabled: bool,
    pub models: bool,
    pub rescued: usize,
    pub skin_missing: usize,
    pub skin_ambiguous: usize,
    pub skin_invalid: usize,
    pub shadow: sample::Stats,
    pub shadow_us: u64,
    pub retry: Retry,
    pub unmatched: usize,
    pub ambiguous: usize,
    pub invalid: usize,
    pub skinned: usize,
    pub skinned_matched: usize,
    pub matched: usize,
    pub locked: usize,
    pub curved: usize,
    pub turn_mdeg: u32,
    pub travel: u32,
}

impl History {
    pub fn visible_snow(&self) -> usize {
        self.2.visible()
    }

    pub fn capture(&mut self, snow: bool, shadows: bool, step: impl FnOnce() -> Frame) -> Frame {
        let step = || if self.3.anchor_mode != Pivot::Off { self.7.capture(step) } else { step() };
        let step = || if self.3.glow_mode != Pivot::Off { self.6.capture(step) } else { step() };
        let step = || if shadows { self.5.capture(step) } else { step() };
        if snow { self.2.capture(step) } else { step() }
    }

    /// Only successive single, unbroken simulation ticks may be joined.
    /// When there was a missed presentation slot, use the latest state.
    pub fn advance(
        &mut self,
        scene: Option<Scene>,
        continuous: bool,
        pair: Option<(&Frame, &Frame)>,
        camera: Option<glam::Mat4>,
        target: Option<glam::Vec3>,
    ) -> Result<(Frame, usize, usize, usize), &'static str> {
        let Retry { mode, partial_mode, .. } = self.3.retry;
        let last = std::mem::replace(&mut self.4, target);
        self.3 = Motion {
            glow_mode: self.3.glow_mode,
            anchor_mode: self.3.anchor_mode,
            ripple: self.3.ripple,
            prism: self.3.prism,
            anchors: self.7.counts(),
            stride: Stride { mode: self.3.stride.mode, ..Default::default() },
            enabled: self.3.enabled,
            models: self.3.models,
            retry: Retry { mode, partial_mode, ..Default::default() },
            ..Default::default()
        };
        let old_camera = std::mem::replace(&mut self.1, camera);
        let previous = std::mem::replace(&mut self.0, scene);
        if !continuous {
            return Err("discontinuity");
        }
        if scene.is_none() {
            return Err("ineligible");
        }
        if previous != scene {
            return Err("new_scene");
        }
        let (old, new) = pair.ok_or("no_pair")?;
        if scene.is_some_and(|s| s[0] < 0) {
            return pose::gate(old, new, &mut self.3.gate_sample);
        }
        self.3.retry.target_travel = last.zip(target).map(|(a, b)| a.distance(b)).filter(|d| d.is_finite());
        let mut result = pose::midpoint_with_snow(old, new, old_camera.zip(camera), &self.2, &mut self.3);
        if self.3.glow_mode != Pivot::Off && scene.is_some_and(|s| s[0] == 2) {
            let show = self.3.glow_mode == Pivot::Show;
            match &mut result {
                Ok((mid, ..)) => self.3.lamps = self.6.apply(mid, show),
                // A static view may still contain flickering lights. This
                // path only follows a successful scene and model match.
                Err("unchanged") if !self.6.empty() => {
                    let mut mid = new.clone();
                    self.3.lamps = self.6.apply(&mut mid, show);
                    if self.3.lamps.applied > 0 {
                        result = Ok((mid, 0, self.3.locked, 0));
                    }
                }
                _ => {}
            }
        }
        if self.3.anchor_mode != Pivot::Off && self.7.has_samples() {
            let mode = self.3.anchor_mode;
            match &mut result {
                Ok((mid, ..)) => self.3.anchors = self.7.beacon(mid, mode, self.3.ripple, self.3.prism),
                Err("unchanged") => {
                    let mut mid = new.clone();
                    let c = self.7.beacon(&mut mid, mode, self.3.ripple, self.3.prism);
                    self.3.anchors = c;
                    if c.paw[2]
                        + c.status[2]
                        + c.cursor[2]
                        + c.ring[2]
                        + c.pickup[2]
                        + c.bubble[2]
                        + c.smoke[2]
                        + c.cloud[2]
                        + c.mist[2]
                        + c.flares[2]
                        > 0
                    {
                        result = Ok((mid, 0, self.3.locked, 0));
                    }
                }
                _ => {}
            }
        }
        if self.3.anchor_mode != Pivot::Off {
            match &mut result {
                Ok((mid, ..)) => self.3.anchors.water = pose::water(old, mid, self.3.ripple),
                Err("unchanged") if new.cmds.iter().any(pose::is_water) => {
                    let mut mid = new.clone();
                    self.3.anchors.water = pose::water(old, &mut mid, self.3.ripple);
                    if self.3.anchors.water[2] > 0 {
                        result = Ok((mid, 0, self.3.locked, 0));
                    }
                }
                _ => {}
            }
        }
        if let Ok((mid, ..)) = &mut result
            && self.3.anchor_mode != Pivot::Off
        {
            self.3.anchors.reflect = prism::water(old, mid, self.3.prism.reflection);
        }
        result
    }
}

// One 59.94 Hz vertical blank rounded up to a nanosecond. Using the same
// period for both rates prevents a 30 -> 60 change from shifting phase.
pub(crate) const SLOT: Duration = Duration::from_nanos(16_683_351);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rate {
    Native,
    Smooth,
}

#[derive(Default)]
pub(crate) struct Clock {
    pub rate: Option<Rate>,
    pub original_detail: bool,
    pub fifo: bool,
    pub direct: bool,
    pub paced: bool,
    pub steady: bool,
    pub motion: bool,
    pub pivot: Pivot,
    pub town: bool,
    pub anchor_mode: Pivot,
    pub ripple: bool,
    pub prism: prism::Options,
    pub glow_mode: Pivot,
    pub return_mode: Pivot,
    pub previous_follow: Option<piney_world::deck_probe::Follow>,
    pub display_screen: Option<glam::Mat4>,
    pub stride_mode: Pivot,
    pub partial_mode: Pivot,
    pub shadows: bool,
    pub models: bool,
    pub camera: bool,
    pub snow: bool,
    pub exact: bool,
    pub wait_for_field: bool,
    pub next: Option<Instant>,
    pub missed: u32,
    pub history: History,
    pub output: Output,
    stride: u32,
}

impl Clock {
    pub fn bypass_wait(&self, speed: Option<crate::extra::fast::Speed>) -> bool {
        use crate::extra::fast::Speed;
        match speed {
            Some(Speed::Times(_)) => !self.steady,
            Some(Speed::Max) => true,
            None => false,
        }
    }

    /// Canvas and presentation commands are already on the GPU queue.
    /// Hold only the request to present. Leave about 2.2 ms for OS wakeup
    /// and presentation before the next 59.94 Hz deadline. Do not move
    /// the simulation's clock if the work or a wakeup ran long.
    pub fn handoff_delay(&self, slot: Instant, ready: Instant, fast: bool) -> Duration {
        // Fixed fast-forward still has a display deadline. Skip old slots
        // on a hitch, but use any slack left in the current slot. An
        // uncapped fast-forward session always keeps its old behaviour.
        if self.paced && !fast && self.rate == Some(Rate::Smooth) && (self.steady || self.missed == 0) {
            (slot + Duration::from_micros(14_500)).saturating_duration_since(ready)
        } else {
            Duration::ZERO
        }
    }

    /// Skip obsolete presentation slots on a stall. The existing game
    /// scheduler receives the elapsed slot time, including skipped slots.
    pub fn start(&mut self, now: Instant) -> Option<Instant> {
        self.missed = 0;
        let Some(next) = self.next else { return Some(now) };
        let late = now.checked_duration_since(next)?;
        if late >= Duration::from_secs(1) {
            self.missed = (late.as_secs_f64() / (SLOT * self.stride).as_secs_f64()) as u32;
            return Some(now);
        }
        let period = SLOT * self.stride;
        self.missed = (late.as_nanos() / period.as_nanos()) as u32;
        Some(next + period * self.missed)
    }

    pub fn schedule(&mut self, slot: Instant, blanks: u32, fast: bool) {
        if let Some(rate) = self.rate {
            self.stride = if rate == Rate::Native && !fast && blanks == 2 { 2 } else { 1 };
            self.next = Some(slot + SLOT * self.stride);
        }
    }

    pub fn detail(&self, frame: &mut piney_render::Frame) {
        if self.prism.fine {
            prism::resolution(frame);
        }
        if self.original_detail {
            for cmd in &mut frame.cmds {
                if let piney_render::Cmd::Model(m) = cmd {
                    m.finer = None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::extra::fast::{Due, Pace};

    #[test]
    fn paced_handoff_uses_slack_and_never_drifts() {
        let mut c = Clock { rate: Some(Rate::Smooth), ..Default::default() };
        let t = Instant::now();
        assert!(c.handoff_delay(t, t, false).is_zero());
        c.paced = true;
        for i in 0..600 {
            let slot = t + SLOT * i;
            let ready = slot + Duration::from_micros(if i % 2 == 0 { 13300 } else { 4300 });
            let delay = c.handoff_delay(slot, ready, false);
            assert_eq!(ready + delay, slot + Duration::from_micros(14500));
            assert!(c.handoff_delay(slot, slot + SLOT, false).is_zero());
        }
        assert!(c.handoff_delay(t, t, true).is_zero());
        c.missed = 1;
        assert!(c.handoff_delay(t, t, false).is_zero());
    }

    #[test]
    fn steady_keeps_fixed_speed_slots_and_recovery_on_time() {
        use crate::extra::fast::Speed;
        let mut c = Clock { rate: Some(Rate::Smooth), paced: true, ..Default::default() };
        let triple = Some(Speed::Times(3));
        assert!(c.bypass_wait(triple));
        c.steady = true;
        assert!(!c.bypass_wait(triple));
        assert!(c.bypass_wait(Some(Speed::Max)));
        let t = Instant::now();
        c.schedule(t, 2, false);
        let s = c.start(t + SLOT * 11).unwrap();
        assert_eq!(c.missed, 10);
        assert_eq!(c.handoff_delay(s, s + Duration::from_micros(4000), false), Duration::from_micros(10500));
        assert_eq!(c.handoff_delay(s, s + SLOT, false), Duration::ZERO);
        let mut game = Pace::default();
        let mut ticks = 0;
        for i in 0..600 {
            let start = s + SLOT * i;
            let Due::Ticks(n) = game.due(SLOT, 2.0, triple, start) else { unreachable!() };
            ticks += n;
            let ready = start + Duration::from_micros(if n == 2 { 12000 } else { 6800 });
            assert_eq!(
                ready + c.handoff_delay(start, ready, c.bypass_wait(triple)),
                start + Duration::from_micros(14500)
            );
        }
        assert_eq!(ticks, 900);
    }

    #[test]
    fn fifo_overrides_either_saved_setting_only_when_requested() {
        use crate::present_mode;
        use wgpu::PresentMode::{AutoNoVsync, AutoVsync, Fifo};
        assert_eq!(present_mode(false, false), AutoNoVsync);
        assert_eq!(present_mode(true, false), AutoVsync);
        for vsync in [false, true] {
            assert_eq!(present_mode(vsync, true), Fifo);
        }
    }

    #[test]
    fn both_clocks_keep_real_time_with_render_cost_and_wake_jitter() {
        for rate in [Rate::Native, Rate::Smooth] {
            let mut clock = Clock { rate: Some(rate), ..Default::default() };
            let mut game = Pace::default();
            let first = Instant::now();
            let mut last = first;
            let mut advances = 0;
            for i in 0..=if rate == Rate::Smooth { 3600 } else { 1800 } {
                let wake = clock.next.unwrap_or(first) + Duration::from_micros((i * 127) % 1500);
                let at = clock.start(wake).unwrap();
                let Due::Ticks(n) = game.due(at - last, 2.0, None, at) else { unreachable!() };
                assert!(n <= 1);
                advances += n;
                clock.schedule(at, 2, false);
                assert_eq!(clock.start(wake + Duration::from_millis(12)), None);
                last = at;
            }
            assert_eq!(advances, 1800);
            assert_eq!(last - first, SLOT * 3600);
        }
    }

    #[test]
    fn stall_drops_old_slots_and_menu_is_full_rate() {
        let mut c = Clock { rate: Some(Rate::Native), ..Default::default() };
        let start = Instant::now();
        c.schedule(start, 2, false);
        assert_eq!(c.next, Some(start + SLOT * 2));
        let slot = c.start(start + SLOT * 7).unwrap();
        assert_eq!(slot, start + SLOT * 6);
        assert_eq!(c.missed, 2);
        c.schedule(slot, 1, false);
        assert_eq!(c.next, Some(slot + SLOT));
        c.schedule(slot, 2, true);
        assert_eq!(c.next, Some(slot + SLOT));
        let wake = slot + Duration::from_secs(4);
        assert_eq!(c.start(wake), Some(wake));
        assert!(c.missed > 0);
    }

    #[test]
    fn no_option_leaves_redraws_to_the_original_window() {
        let mut c = Clock::default();
        let t = Instant::now();
        c.schedule(t, 2, false);
        assert_eq!(c.next, None);
        assert_eq!(c.start(t), Some(t));
    }
}
