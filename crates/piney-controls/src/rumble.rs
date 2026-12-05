//! The pad's motors on a gamepad, through gilrs's force feedback.

use gilrs::Gilrs;

/// The pad's two motors on the gamepad, through gilrs' force feedback:
/// the large motor as its strong rumble (at the power's share of full),
/// the small one as its weak rumble (on or off). Each is an effect that
/// plays until stopped.
pub struct Rumble {
    strong: gilrs::ff::Effect,
    weak: gilrs::ff::Effect,
}

impl Rumble {
    /// The first connected gamepad that takes force feedback; None without
    /// one.
    pub fn new(gilrs: &mut Gilrs) -> Option<Rumble> {
        use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
        let id = gilrs.gamepads().find(|(_, p)| p.is_connected() && p.is_ff_supported()).map(|(id, _)| id)?;
        let effect = |kind: BaseEffectType, gilrs: &mut Gilrs| {
            EffectBuilder::new()
                .add_effect(BaseEffect {
                    kind,
                    scheduling: Replay { play_for: Ticks::from_ms(1000), ..Default::default() },
                    ..Default::default()
                })
                .gamepads(&[id])
                .finish(gilrs)
                .map_err(|e| eprintln!("rumble: {e}"))
                .ok()
        };
        let strong = effect(BaseEffectType::Strong { magnitude: u16::MAX }, gilrs)?;
        let weak = effect(BaseEffectType::Weak { magnitude: u16::MAX }, gilrs)?;
        Some(Rumble { strong, weak })
    }

    /// What `scePadSetActDirect` sends: the motors as they are to run.
    pub fn set(&self, m: piney_input::actuator::Motors) {
        let r = if m.large > 0 {
            self.strong.set_gain(f32::from(m.large) / 255.0).and_then(|_| self.strong.play())
        } else {
            self.strong.stop()
        };
        let r = r.and_then(|_| if m.small { self.weak.play() } else { self.weak.stop() });
        if let Err(e) = r {
            eprintln!("rumble: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    /// By hand, with a pad connected: `cargo test -p piney-controls
    /// rumble_on_the_pad -- --ignored --nocapture` rumbles it (the large
    /// motor at 160, then both, then off) and prints what gilrs reports.
    #[test]
    #[ignore]
    fn rumble_on_the_pad() {
        let mut gilrs = gilrs::Gilrs::new().expect("gilrs");
        for (id, p) in gilrs.gamepads() {
            eprintln!("{id}: {} connected {} ff {}", p.name(), p.is_connected(), p.is_ff_supported());
        }
        let r = super::Rumble::new(&mut gilrs).expect("no pad with force feedback");
        let wait = |ms| std::thread::sleep(std::time::Duration::from_millis(ms));
        r.set(piney_input::actuator::Motors { small: false, large: 160 });
        wait(500);
        r.set(piney_input::actuator::Motors { small: true, large: 255 });
        wait(500);
        r.set(piney_input::actuator::Motors::default());
        wait(200);
    }
}
