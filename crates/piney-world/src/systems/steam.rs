//! `WORLD::DrawSteam(1)` (gcmn 0x005ad600), field type 0's steam vents:
//! asleep, or a burst of 2-6 `effSmoke` puffs at a place about the player
//! (chosen, with its hiss `ccSeOn3D(43)`, at the first of eight bursts
//! 3-6 frames apart), then asleep for 120-270 frames. Its counters are
//! the function's statics, which outlive every field (the carry's
//! `AmbientStatics::steam`).

use piney_data::Result;

use super::{BuildCx, Hook, MapEvent, MapSystem, Others, Smoke, StepCx};
use crate::ee::{self, F, ONE, V4};
use crate::field::ambient::{Env, uint_float};

const K100: F = 0x42c8_0000;

/// `DrawSteam`'s place (gcmn bss 0x00730580): only the burst's first
/// frame writes it, and nothing else reads or writes it, so the field's
/// own holds what the game's does.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Steam {
    pub pos: V4,
}

impl Steam {
    pub fn new(_: &'static (), _: &mut BuildCx) -> Result<Steam> {
        Ok(Steam::default())
    }
}

impl MapSystem for Steam {
    fn step(&mut self, hook: Hook, cx: &mut StepCx, _: &mut Others) {
        if hook != Hook::Draw {
            return;
        }
        let rng = &mut *cx.carried.field_rand;
        let st = &mut cx.carried.ambient.steam;
        let mut out = Vec::new();
        {
            let env = Env::of(cx.core, cx.view);
            if st.sleep != 0 {
                st.sleep -= 1;
                return;
            }
            if st.num == 0 {
                let x = rng.below(2000) as i32 - 1000;
                let y = rng.below(2000) as i32 - 1000;
                self.pos[0] = ee::from_int(x);
                self.pos[1] = ee::from_int(y);
                self.pos = env.p2w(self.pos);
                self.pos[2] = ee::add(0x41a0_0000, env.height(self.pos[0], self.pos[1]));
                self.pos[3] = ONE;
                out.push(MapEvent::Se3d { n: 43, pos: self.pos });
            }
            st.sleep = rng.below(4) as i32 + 3;
            let n = rng.below(5) as i32 + 2;
            for _ in 0..n {
                let vx = ee::div(uint_float(rng.below(50)), K100);
                let vy = ee::div(uint_float(rng.below(50)), K100);
                let vz = uint_float(rng.below(10) + 10);
                let s = rng.below(5) as i32 + 3;
                st.life = (rng.below(3) as i32 + 1) * 10;
                out.push(MapEvent::Smoke(Smoke {
                    pos: self.pos,
                    v: [vx, vy, vz, ONE],
                    s: ee::from_int(s),
                    life: st.life,
                    t: if env.volume.first() { 101 } else { 109 },
                    fade_in: 512,
                    fade_out: 32,
                }));
            }
            st.num += 1;
            if st.num == 8 {
                st.sleep = (rng.below(6) as i32 + 4) * 30;
                st.num = 0;
            }
            st.sleep -= 1;
        }
        cx.events.extend(out);
    }
}
