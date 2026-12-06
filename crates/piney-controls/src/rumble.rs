//! The pad's motors on a gamepad: through gilrs's force feedback, or for a
//! pad read through XInput, `XInputSetState` on its slot. Which pad is
//! [`crate::Pads::rumble`]'s choice.

use std::sync::Arc;

use gilrs::{GamepadId, Gilrs};

use crate::pads::xinput::{self, reader::Api};

/// The pad's two motors on a gamepad.
pub struct Rumble(Motors);

enum Motors {
    /// gilrs's force feedback: the large motor as its strong rumble (at
    /// the power's share of full), the small one as its weak rumble (on or
    /// off). Each is an effect that plays until stopped.
    Gilrs { strong: gilrs::ff::Effect, weak: gilrs::ff::Effect },
    /// An XInput slot, at [`xinput::vibration`]'s speeds.
    XInput { api: Arc<dyn Api>, slot: u8 },
}

impl Rumble {
    /// gilrs's pad `id`; None if its effects cannot be made.
    pub(crate) fn gilrs(gilrs: &mut Gilrs, id: GamepadId) -> Option<Rumble> {
        use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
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
        Some(Rumble(Motors::Gilrs { strong, weak }))
    }

    /// Whatever pad is in XInput's `slot`.
    pub(crate) fn xinput(api: Arc<dyn Api>, slot: u8) -> Rumble {
        Rumble(Motors::XInput { api, slot })
    }

    /// What `scePadSetActDirect` sends: the motors as they are to run.
    pub fn set(&self, m: piney_input::actuator::Motors) {
        let r = match &self.0 {
            Motors::Gilrs { strong, weak } => {
                let r = if m.large > 0 {
                    strong.set_gain(f32::from(m.large) / 255.0).and_then(|_| strong.play())
                } else {
                    strong.stop()
                };
                r.and_then(|_| if m.small { weak.play() } else { weak.stop() }).map_err(|e| e.to_string())
            }
            Motors::XInput { api, slot } => {
                api.vibrate(*slot, xinput::vibration(m)).map_err(|code| format!("XInput slot {slot}: error {code}"))
            }
        };
        if let Err(e) = r {
            eprintln!("rumble: {e}");
        }
    }
}

/// An XInput pad's motors run until told otherwise: stopped with the
/// rumble. (gilrs stops its effects when they are dropped.)
impl Drop for Rumble {
    fn drop(&mut self) {
        if let Motors::XInput { api, slot } = &self.0 {
            // Nothing to do about a pad gone meanwhile.
            let _ = api.vibrate(*slot, [0, 0]);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    /// By hand, with a pad connected: `cargo test -p piney-controls
    /// rumble_on_the_pad -- --ignored --nocapture` rumbles the pad the game
    /// would (the large motor at 160, then both, then off).
    #[test]
    #[ignore]
    fn rumble_on_the_pad() {
        let mut pads = crate::Pads::new();
        let end = Instant::now() + Duration::from_millis(500);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
            pads.poll(Instant::now());
        }
        eprintln!("{}", pads.describe());
        let r = pads.rumble().expect("no pad with force feedback");
        let wait = |ms| std::thread::sleep(Duration::from_millis(ms));
        r.set(piney_input::actuator::Motors { small: false, large: 160 });
        wait(500);
        r.set(piney_input::actuator::Motors { small: true, large: 255 });
        wait(500);
        r.set(piney_input::actuator::Motors::default());
        wait(200);
    }
}
