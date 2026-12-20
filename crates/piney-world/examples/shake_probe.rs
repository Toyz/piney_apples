//! Answers `tools/test_camera_shake_rs.py`: the screen shake
//! (`piney_world::camera::Shake`: `cameraShake`, `cameraShockAbsorber`). One
//! request a line, one JSON line back with the state after it: `seed S`
//! (newlib's `rand()` state, decimal), `shake POWER CYCLE TIME DIRC`, `absorb`,
//! and `set P0 P1 P2 V0 V1 V2` (`cameraSet`'s eye and target for camera 1),
//! on the volume its argument numbers (1-4: its code's square root).

use std::io::BufRead;

use piney_battle::rand::Rand;
use piney_probe::Command;
use piney_world::camera::Shake;

#[derive(Command)]
enum Req {
    Seed(u64),
    Shake {
        power: i32,
        cycle: i32,
        time: i32,
        dirc: i32,
    },
    Absorb,
    /// Camera 1's eye and target (x y z each).
    Set([u32; 3], [u32; 3]),
}

fn main() {
    let volume = std::env::args()
        .nth(1)
        .and_then(|n| piney_data::volume::Volume::from_number(n.parse().ok()?))
        .expect("the volume's number, 1-4");
    let mut shake = Shake::default();
    let mut rand = Rand::default();
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        match Req::parse(&line).unwrap_or_else(|e| panic!("bad request {line}: {e}")) {
            Req::Seed(s) => rand = Rand::new(s),
            Req::Shake { power, cycle, time, dirc } => shake.shake(power, cycle, time, dirc, &mut || rand.rand()),
            Req::Absorb => shake.absorb(),
            Req::Set(p, v) => {
                let w = |[x, y, z]: [u32; 3]| [x, y, z, 0x3f80_0000];
                let (e, t) = shake.apply(volume, w(p), w(v));
                let l = |a: [u32; 4]| a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
                println!("[[{}],[{}]]", l(e), l(t));
                continue;
            }
        }
        let sf: Vec<String> =
            shake.sf.iter().map(|s| format!("[{},{},{},{},{}]", s.power, s.cycle, s.rot, s.time, s.dirc)).collect();
        let m: Vec<String> = shake.matrix.iter().flatten().map(|x| x.to_string()).collect();
        println!(
            "{{\"sf\":[{}],\"force\":{},\"cycle\":{},\"rotate\":{},\"matrix\":[{}],\"z\":{},\"osc\":{},\"rand\":{}}}",
            sf.join(","),
            shake.force,
            shake.cycle,
            shake.rotate,
            m.join(","),
            shake.offset_z,
            shake.oscillator,
            rand.0
        );
    }
}
