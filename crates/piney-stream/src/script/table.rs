//! The effect tasks' rows, in the order of their scenes. An address is the
//! function's in the first volume that has it: INF `SLUS_202.67`, MUT
//! `SLUS_205.62`, OUT `SLUS_205.63`, QUA `SLUS_205.64`.

use piney_data::names;

use super::Do::*;
use super::{Do, FeedbackLayer, Fog, NO_FOG, On, PLAIN, Ramp, Script};
use crate::effect::shade;
use piney_desktop::draw::view::Frame;

const TO_BLACK: Ramp = black(0, 0x80);
const FROM_BLACK: Ramp = black(0x80, 0);
const TO_WHITE: Ramp = white(0, 0x80);
const FROM_WHITE: Ramp = white(0x80, 0);

/// Black at one alpha, then at another.
const fn black(from: u32, to: u32) -> Ramp {
    (from << 24, to << 24)
}

/// White at one alpha, then at another.
const fn white(from: u32, to: u32) -> Ramp {
    (from << 24 | 0x00ff_ffff, to << 24 | 0x00ff_ffff)
}

/// The feedback on, a fade out over so many frames ready.
const fn timed(scale: f32, alpha: u8, fade: i32) -> Do {
    held(scale, alpha, 0, fade)
}

/// The feedback on for `on` frames, then fading out.
const fn held(scale: f32, alpha: u8, on: i32, fade: i32) -> Do {
    Timed { scale, alpha, on, to: 0, fade }
}

/// The noise's and the inversion's cues, and the one-frame flash to white
/// and back, as most tasks number them.
const NOISE: &[On] = &[(&[1], &[Noise(true)]), (&[2], &[Noise(false)])];
const INVERT: &[On] = &[(&[3], &[Invert(true)]), (&[4], &[Invert(false)])];
const FLASH: &[On] = &[(&[7], &[Fade(1, TO_WHITE)]), (&[8], &[Fade(1, FROM_WHITE)])];
/// The scene fading to black by its end.
const END_BLACK: &[On] = &[(&[899], &[FadeToEnd(TO_BLACK)])];
const END_BLACK_OR_WHOLE: &[On] = &[(&[899], &[FadeToEndOrWhole(TO_BLACK)])];

/// `SetFrame(0, 30, 512, 324, 256, 162, 1, 0.84375)`, the drain movies'
/// letterbox: 324 lines high, the picture squeezed to 27/32 of its height.
pub(super) const DRAIN_FRAME: Frame =
    Frame { x: 0.0, y: 30.0, w: 512.0, h: 324.0, cx: 256.0, cy: 162.0, ax: 1.0, ay: 0.843_75 };
/// `SetFrame(0, 48, 512, 288, 256, 192, 0.75, 0.75)`: 288 lines high, the
/// picture at 3/4 size, centred 48 lines below the frame's middle.
const FRAME_0130: Frame = Frame { x: 0.0, y: 48.0, w: 512.0, h: 288.0, cx: 256.0, cy: 192.0, ax: 0.75, ay: 0.75 };

const FOG_0090: Fog = Fog::whole(200.0, 7000.0, 0x0014_1e00);
const FOG_0150: Fog = Fog::new(1000.0, 7500.0, 85.0, 0x0014_4870);
const FOG_0770: Fog = Fog::new(0.0, 4000.0, 50.0, 0x008c_5000);
const FOG_1200: Fog = Fog::new(3000.0, 15000.0, 85.0, 0x0014_140c);
const FOG_1270: Fog = Fog::new(200.0, 4000.0, 80.0, 0x001e_0a00);
const FOG_3001: Fog = Fog::new(0.0, 3000.0, 75.0, 0x000a_232d);
const FOG_3110: Fog = Fog::new(0.0, 2000.0, 60.0, 0x0014_3c28);
const FOG_3420: Fog = Fog::new(0.0, 3000.0, 75.0, 0x0028_1423);
/// The drain movies' and the bosses' scenes'.
const FOG_GREY: Fog = Fog::new(1500.0, 12000.0, 70.0, 0x001e_1e1e);

const FOG_OFF_0150: &[&str] = &[names::OBJ_SFP7BAC2];
const FOG_OFF_1200: &[&str] = &[
    names::OBJ_SR3BAC1,
    names::OBJ_SR3BAC2,
    names::OBJ_SR3MOU1,
    names::OBJ_SR3MOU2,
    names::OBJ_SR3DAT1_1,
    names::OBJ_SR3DAT1_2,
    names::OBJ_SR3DAT1_3,
    names::OBJ_SR3WAT00,
];
const FOG_OFF_1460: &[&str] = &[
    names::OBJ_SR4BAC1,
    names::OBJ_SR4CLO1_1,
    names::OBJ_SR4CLO1_2,
    names::OBJ_SR4CLO2,
    names::OBJ_SR4DAT1_1,
    names::OBJ_SR4DAT1_2,
    names::OBJ_SR4DAT1_3,
];

pub static SCRIPTS: &[Script] = &[
    // Func_str0001 (INF 0x001885d0), stream 2.
    Script {
        scenes: &["str0001"],
        fog: Some(Fog::whole(7500.0, 20000.0, 0)),
        fog_off: &[names::OBJ_SE1_6BAC1, names::OBJ_SE1_6CLO1_1, names::OBJ_SE1_6CLO1_2, names::OBJ_SE1_6MOO1],
        no_z_write: &[names::OBJ_SE1_6FLO1],
        // The epitaph's text's layer.
        feedback: FeedbackLayer::Named("LYR_jm"),
        start: &[Reflex(1.015, 0x58), Fade(30, FROM_BLACK)],
        cues: &[&[
            (&[999], &[FadeToEnd(TO_WHITE)]),
            (&[11], &[Noise(true)]),
            (&[12], &[Noise(false)]),
            (&[5], &[Reflex(1.015, 0x58)]),
            (&[15], &[Reflex(1.015, 0x60)]),
            (&[6], &[Reflex(1.015, 0x50)]),
        ]],
        ..PLAIN
    },
    // Func_str0090 (INF 0x001919f0), stream 3. No fade is ever ready: its
    // cue 6 leaves the feedback at alpha 0.
    Script {
        scenes: &["str0090"],
        fog: Some(FOG_0090),
        cues: &[&[(&[5, 15], &[Reflex(1.001, 0x6c)]), (&[6, 16], &[Fading])]],
        ..PLAIN
    },
    // Func_str0110 (INF 0x00194410), stream 4.
    Script {
        scenes: &["str0110"],
        fog: Some(FOG_0090),
        cues: &[&[
            (&[25], &[Reflex(1.02, 0x40)]),
            (&[15], &[held(1.04, 0x66, 44, 32)]),
            (&[5], &[held(1.015, 0x40, 10, 15)]),
        ]],
        digits: &[NOISE, &[(&[3], &[SetFog(NO_FOG), Invert(true)]), (&[4], &[Invert(false)]), (&[6], &[Fading])]],
        ..PLAIN
    },
    // Func_str0120 (INF 0x001950b0), stream 5, Skeith and Orca.
    Script {
        scenes: &["str0120"],
        cues: &[&[
            (&[12], &[DivZ(500.0), Noise(false)]),
            (&[5], &[held(1.04, 0x66, 24, 32)]),
            (&[610, 611, 612, 613, 614], &[Mark(1), held(1.02, 0x60, 2, 10)]),
            (&[601, 602, 603], &[Mark(0)]),
            (&[800], &[Fade(10, FROM_WHITE)]),
            (&[899], &[Fade(1, black(0x80, 0x80))]),
            (&[999], &[Fade(9, TO_WHITE)]),
        ]],
        digits: &[NOISE, INVERT, &[(&[5], &[Reflex(1.03, 0x30)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // Func_str0130 (INF 0x001961c0), stream 6.
    Script { scenes: &["str0130"], frame: FRAME_0130, cues: &[END_BLACK_OR_WHOLE], ..PLAIN },
    // Func_str0150 (INF 0x00189320), stream 7.
    Script {
        scenes: &["str0150"],
        fog: Some(FOG_0150),
        fog_off: FOG_OFF_0150,
        cues: &[END_BLACK_OR_WHOLE, &[(&[500], &[Transfer(0)])]],
        ..PLAIN
    },
    // Func_str0240 (INF 0x0018abb0), stream 8.
    Script {
        scenes: &["str0240"],
        cues: &[END_BLACK_OR_WHOLE, &[(&[600, 601, 602, 603, 604, 605, 610, 611], &[Mark(0)])]],
        ..PLAIN
    },
    // Func_str0250 (INF 0x0018b700), stream 9.
    Script {
        scenes: &["str0250"],
        cues: &[&[
            (&[601], &[MarkFirst]),
            (&[989], &[FadeToEndOrWhole(TO_WHITE)]),
            (&[940], &[ReflexOff, Fade(10, FROM_WHITE)]),
            // Turned 0.4 degrees.
            (&[910, 920, 930], &[Turned(1.0, 0.006_981_317_4, 0x50), Fade(10, FROM_WHITE)]),
            (&[900], &[Fade(10, FROM_WHITE)]),
            (&[25], &[Reflex(1.015, 0x40)]),
            (&[15], &[timed(1.03, 0x40, 15)]),
            (&[5], &[timed(1.015, 0x50, 15)]),
        ]],
        digits: &[NOISE, INVERT, &[(&[6], &[Fading])]],
        ..PLAIN
    },
    // Func_str0300 (INF 0x00189e10), stream 10, the first Data Drain.
    Script {
        scenes: &["str0300"],
        cues: &[&[(&[999], &[FadeToEnd(TO_WHITE)]), (&[75], &[Reflex(1.015, 0x40)]), (&[55], &[Reflex(1.125, 0x48)])]],
        digits: &[NOISE, INVERT, FLASH, &[(&[5], &[Reflex(1.015, 0x50)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // Func_str0301 (INF 0x001923b0), stream 11.
    Script { scenes: &["str0301"], cues: &[END_BLACK_OR_WHOLE, &[(&[601], &[MarkFirst])]], ..PLAIN },
    // Func_str0305 (INF 0x001938d0), stream 12.
    Script {
        scenes: &["str0305"],
        cues: &[END_BLACK_OR_WHOLE, &[(&[500], &[Transfer(0)]), (&[5], &[timed(1.001, 0x40, 20)]), (&[6], &[Fading])]],
        ..PLAIN
    },
    // Func_str0350 (INF 0x00192e80), stream 13.
    Script { scenes: &["str0350"], fog: Some(FOG_0150), fog_off: FOG_OFF_0150, cues: &[END_BLACK_OR_WHOLE], ..PLAIN },
    // Func_str0570 (INF 0x0018c780), stream 14.
    Script {
        scenes: &["str0570"],
        frames: &[(1455, &[Fade(10, FROM_WHITE)]), (1470, &[FadeOff])],
        cues: &[&[
            (&[500], &[Transfer(0)]),
            (&[999], &[FadeToEndOrWhole(TO_WHITE)]),
            (&[55], &[timed(1.015, 0x40, 32)]),
            (&[45], &[Reflex(1.015, 0x40)]),
            (&[25], &[timed(1.001, 0x61, 64)]),
            (&[15], &[Reflex(1.001, 0x61)]),
        ]],
        digits: &[NOISE, INVERT, FLASH, &[(&[5], &[Reflex(1.015, 0x50)]), (&[6], &[Fading])]],
        ..PLAIN
    },
    // Func_str0610 (INF 0x00196c00), stream 16.
    Script {
        scenes: &["str0610"],
        fog: Some(FOG_0150),
        fog_off: FOG_OFF_0150,
        cues: &[&[
            (&[889], &[FadeToEndOrWhole(TO_BLACK)]),
            (&[800], &[Fade(20, FROM_BLACK)]),
            (&[899], &[Fade(30, TO_BLACK)]),
            (&[6], &[Fading]),
            (&[5], &[timed(1.01, 0x40, 10)]),
            (&[510], &[Transfer(17)]),
            (&[500], &[Transfer(0)]),
        ]],
        ..PLAIN
    },
    // Func_str0770 (MUT 0x0019df80), stream 25.
    Script {
        scenes: &["str0770"],
        fog: Some(FOG_0770),
        start: &[Shades(shade(310.0, 2.0, 2))],
        cues: &[END_BLACK],
        ..PLAIN
    },
    // Func_str0780 (MUT 0x0019e9e0), stream 26.
    Script {
        scenes: &["str0780"],
        fog: Some(FOG_0770),
        start: &[Shades(shade(1000.0, 3.0, 2))],
        frames: &[
            (287, &[Shades(shade(310.0, 2.0, 2))]),
            (2469, &[Shades(shade(800.0, 2.0, 2))]),
            (2540, &[Shades(shade(310.0, 2.0, 2))]),
        ],
        cues: &[END_BLACK],
        ..PLAIN
    },
    // Func_str0820 (MUT 0x0019f5d0), stream 27's first scene.
    Script {
        scenes: &["str0820"],
        start: &[Fade(1, white(0x80, 0x80))],
        cues: &[&[
            (&[500], &[Transfer(0)]),
            (&[510], &[Transfer(15)]),
            (&[900], &[Fade(20, FROM_WHITE)]),
            (&[999], &[FadeToEnd(TO_WHITE)]),
            // A light grey.
            (&[5], &[Fade(10, (0x80c0_c0c0, 0x00c0_c0c0)), Reflex(1.01, 0x34)]),
            (&[15, 25], &[timed(1.01, 0x50, 20)]),
            (&[6, 16, 26], &[Fading]),
        ]],
        ..PLAIN
    },
    // Func_str0821 (MUT 0x001a03a0), stream 27's second scene.
    Script {
        scenes: &["str0821"],
        start: &[Fade(1, white(0x80, 0x80))],
        frames: &[(2, &[Fade(20, FROM_WHITE)])],
        cues: &[END_BLACK, &[(&[501], &[Transfer(17)]), (&[502], &[Transfer(15)]), (&[900], &[Fade(20, FROM_WHITE)])]],
        ..PLAIN
    },
    // Func_str0880 (MUT 0x001a1050).
    Script {
        scenes: &["str0880", "str0885"],
        fog: Some(Fog::new(0.0, 4000.0, 60.0, 0x0078_145a)),
        cues: &[&[(&[601, 602, 603, 604], &[Mark(0)])]],
        digits: &[NOISE, INVERT, &[(&[5], &[Reflex(1.015, 0x50)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // Func_str0932 (MUT 0x001a1cb0).
    Script {
        scenes: &["str0932"],
        fog: Some(Fog::new(200.0, 4000.0, 60.0, 0x0019_140a)),
        frames: &[(1700, &[SetFog(NO_FOG)])],
        cues: &[END_BLACK],
        digits: &[NOISE, &[(&[5], &[Reflex(1.02, 0x48)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // Func_str1040 (MUT 0x001a2880), stream 31.
    Script {
        scenes: &["str1040"],
        frames: &[
            (340, &[Shades(shade(310.0, 2.0, 2).alpha(0)), ShadesFade { frames: 20, from: 0, to: 96 }]),
            (621, &[ShadesOff]),
            (1331, &[Shades(shade(1000.0, 1.6, 2))]),
            (1586, &[ShadesOff]),
            (1676, &[Shades(shade(150.0, 2.0, 2).alpha(0x50))]),
            (1752, &[Shades(shade(1000.0, 1.6, 2))]),
            (2106, &[ShadesOff]),
            (2400, &[Shades(shade(335.0, 2.0, 2).alpha(0x50))]),
            (2566, &[Shades(shade(750.0, 2.0, 2).alpha(0x50))]),
            (2961, &[ShadesOff]),
            (3170, &[Shades(shade(1500.0, 2.0, 2))]),
            (3411, &[ShadesOff]),
            (4146, &[Shades(shade(1500.0, 1.0, 2).alpha(0x50))]),
            (4306, &[Shades(shade(1500.0, 1.0, 2).alpha(0x50))]),
            (4416, &[ShadesOff]),
            (4725, &[Shades(shade(1500.0, 1.0, 2).alpha(0x50))]),
        ],
        cues: &[&[
            (&[700], &[Text(0)]),
            (&[710], &[Text(1)]),
            (&[720], &[Text(2)]),
            (&[730], &[Text(3)]),
            (&[709, 719, 729, 739], &[TextOut]),
            (&[809], &[Fade(20, TO_BLACK)]),
            (&[800], &[Fade(20, FROM_BLACK)]),
            (&[819], &[Fade(20, black(0, 0x40))]),
            (&[801], &[Fade(20, black(0x40, 0))]),
            (&[829], &[FadeToEnd(TO_BLACK)]),
        ]],
        ..PLAIN
    },
    // Func_str1041 (MUT 0x001a4930), stream 32.
    Script {
        scenes: &["str1041"],
        start: &[Fade(1, black(0x80, 0x80))],
        frames: &[(2, &[Fade(30, FROM_BLACK)])],
        cues: &[END_BLACK, &[(&[800], &[])]],
        digits: &[
            &[(&[1], &[Noise(true), Reflex(1.02, 0x40)]), (&[2], &[Noise(false)])],
            INVERT,
            &[(&[5], &[Reflex(1.015, 0x48)]), (&[6], &[ReflexOff])],
        ],
        ..PLAIN
    },
    // Func_str1050 (MUT 0x001a5640), stream 33.
    Script {
        scenes: &["str1050"],
        cues: &[END_BLACK, &[(&[7], &[Transfer(6)]), (&[9], &[Transfer(17)])]],
        digits: &[NOISE, INVERT, &[(&[5], &[Reflex(1.01, 0x48)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // Func_str1090 (MUT 0x001a8570), stream 35.
    Script {
        scenes: &["str1090"],
        cues: &[&[
            (&[869], &[Fade(1, TO_BLACK)]),
            (&[809, 819, 829, 839, 849, 859], &[Fade(40, black(0, 0x60))]),
            (&[900, 910, 920, 930, 940, 950], &[Fade(6, FROM_WHITE)]),
            (&[500], &[Transfer(0)]),
            (&[501], &[Transfer(15)]),
        ]],
        digits: &[&[(&[5], &[Reflex(1.01, 0x30)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // OUT 0x0019a770.
    Script { scenes: &["str1195", "str1795"], cues: &[&[(&[5], &[timed(1.0, 0x30, 50)]), (&[6], &[Fading])]], ..PLAIN },
    // OUT 0x0019aa00.
    Script {
        scenes: &["str1200"],
        fog: Some(FOG_1200),
        fog_off: FOG_OFF_1200,
        start: &[Fade(1, black(0, 0x40))],
        cues: &[&[
            (&[700, 710, 720], &[TextNext]),
            (&[709, 719, 729], &[TextOut]),
            (&[900, 910, 920, 930, 940, 950], &[Fade(6, (0x80ff_ffff, 0x4000_0000))]),
            (&[809, 819, 829, 839, 849, 859, 869], &[Fade(40, black(0x40, 0x80))]),
        ]],
        ..PLAIN
    },
    // OUT 0x0019b160.
    Script {
        scenes: &["str1210"],
        fog: Some(FOG_1200),
        fog_off: FOG_OFF_1200,
        cues: &[
            END_BLACK,
            &[(&[5], &[Reflex(1.01, 0x60)]), (&[6], &[Fading]), (&[500], &[Transfer(0)]), (&[501], &[Transfer(1)])],
        ],
        ..PLAIN
    },
    // OUT 0x0019b6d0.
    Script {
        scenes: &["str1250"],
        fog: Some(FOG_1200),
        fog_off: FOG_OFF_1200,
        cues: &[END_BLACK, &[(&[500, 501], &[Transfer(15)])]],
        ..PLAIN
    },
    // OUT 0x0019bbd0.
    Script {
        scenes: &["str1270"],
        fog: Some(FOG_1270),
        start: &[Shades(shade(1000.0, 2.0, 2))],
        cues: &[&[
            (&[600, 601, 602, 610], &[Mark(0)]),
            (&[5, 15, 25], &[Reflex(1.0, 0x40)]),
            (&[26], &[FadeAway(20)]),
            (&[6, 16], &[Fading]),
            (&[999], &[FadeToEnd(TO_WHITE)]),
        ]],
        ..PLAIN
    },
    // OUT 0x0019c1a0.
    Script { scenes: &["str1280"], fog: Some(FOG_1270), start: &[Shades(shade(730.0, 2.5, 2))], ..PLAIN },
    // OUT 0x0019c420.
    Script {
        scenes: &["str1310"],
        start: &[Shades(shade(400.0, 1.0, 1))],
        frames: &[
            (91, &[Shades(shade(800.0, 1.0, 2))]),
            (987, &[Shades(shade(1200.0, 1.0, 2))]),
            (1320, &[Shades(shade(800.0, 1.0, 2))]),
            (3269, &[ShadesOff]),
            (3494, &[Shades(shade(800.0, 1.0, 1))]),
            (3825, &[Shades(shade(800.0, 1.0, 2))]),
            (4726, &[Shades(shade(800.0, 1.0, 1))]),
            (4820, &[Shades(shade(800.0, 1.0, 2))]),
        ],
        cues: &[END_BLACK],
        ..PLAIN
    },
    // OUT 0x0019c9e0.
    Script {
        scenes: &["str1420"],
        fog: Some(FOG_GREY),
        start: &[Shades(shade(2000.0, 1.0, 1))],
        cues: &[NOISE, END_BLACK, &[(&[909], &[FadeToEnd(TO_WHITE)])]],
        ..PLAIN
    },
    // OUT 0x0019cf30.
    Script {
        scenes: &["str1430"],
        fog: Some(FOG_GREY),
        cues: &[&[
            (&[700, 710, 720, 730], &[TextNext]),
            (&[709, 719, 729, 739], &[TextOut]),
            (&[909, 919], &[Fade(10, FROM_WHITE)]),
            (&[809], &[Fade(20, black(0, 0x40))]),
            (&[801], &[Fade(20, black(0x40, 0))]),
            (&[5, 15], &[Reflex(1.01, 0x40)]),
            (&[6, 16], &[Fading]),
        ]],
        ..PLAIN
    },
    // OUT 0x0019d6d0.
    Script {
        scenes: &["str1460"],
        fog: Some(Fog::new(1500.0, 10000.0, 30.0, 0x00c8_f0fb)),
        fog_off: FOG_OFF_1460,
        cues: &[
            END_BLACK,
            &[
                (&[500], &[Transfer(0)]),
                (&[510], &[Transfer(1)]),
                (&[520], &[Transfer(10)]),
                (&[900], &[Fade(15, FROM_WHITE)]),
            ],
        ],
        ..PLAIN
    },
    // OUT 0x0019dd20.
    Script {
        scenes: &["str1492"],
        start: &[Shades(shade(700.0, 2.6, 2))],
        frames: &[(1545, &[ShadesOff])],
        cues: &[
            END_BLACK,
            &[
                // The fade's length is given a colour, 0x808080: alpha 0 at
                // once when it starts.
                (&[5], &[timed(1.001, 0x50, 0x0080_8080)]),
                (&[15], &[Reflex(1.015, 0x3c)]),
                (&[6, 16], &[Fading]),
            ],
        ],
        ..PLAIN
    },
    // OUT 0x0019e1c0.
    Script {
        scenes: &["str1500"],
        fog: Some(Fog::new(150.0, 4000.0, 80.0, 0x001e_1e1e)),
        fog_off: &[names::OBJ_SE1_1BG1],
        start: &[Shades(shade(400.0, 1.0, 2).alpha(0x50))],
        frames: &[
            (200, &[Shades(shade(750.0, 1.5, 2).alpha(0x50))]),
            (900, &[Shades(shade(800.0, 1.1, 2).alpha(0x50))]),
            (1240, &[Shades(shade(600.0, 1.0, 2))]),
            (2125, &[Shades(shade(750.0, 1.0, 2))]),
            (3140, &[Shades(shade(300.0, 1.0, 2))]),
            (3500, &[Shades(shade(500.0, 1.0, 2))]),
            (3620, &[Shades(shade(500.0, 1.6, 2))]),
            (3950, &[Shades(shade(200.0, 1.0, 2))]),
            (3965, &[Shades(shade(500.0, 1.0, 2))]),
            (4125, &[ShadesOff]),
            (4375, &[Shades(shade(880.0, 1.0, 2))]),
            (4865, &[Shades(shade(500.0, 1.5, 2))]),
        ],
        cues: &[END_BLACK, &[(&[500, 510], &[Transfer(17)])]],
        ..PLAIN
    },
    // OUT 0x0019eeb0: the rest of its cues are Func_str9001sub's.
    Script {
        scenes: &["str1610"],
        fog: Some(FOG_GREY),
        cues: &[&[
            (&[800], &[Fade(10, FROM_BLACK)]),
            (&[900], &[Fade(10, FROM_WHITE)]),
            (&[999], &[Fade(15, TO_WHITE)]),
            (&[910], &[SetFog(FOG_GREY), Fade(15, FROM_WHITE)]),
            (&[819], &[Fade(20, TO_BLACK)]),
            (&[32], &[SetFog(NO_FOG), Noise(false)]),
        ]],
        digits: &[NOISE, INVERT, FLASH, &[(&[5], &[timed(1.0, 0x48, 60)]), (&[6], &[Fading])]],
        ..PLAIN
    },
    // OUT 0x0019f400.
    Script {
        scenes: &["str1620"],
        fog: Some(FOG_GREY),
        cues: &[END_BLACK, &[(&[500], &[Transfer(17)]), (&[5], &[timed(1.015, 0x70, 60)]), (&[6], &[Fading])]],
        ..PLAIN
    },
    // QUA 0x0019fe60.
    Script { scenes: &["str1800"], cues: &[END_BLACK, &[(&[700], &[TextNext]), (&[709], &[TextOut])]], ..PLAIN },
    // QUA 0x001a03a0.
    Script {
        scenes: &["str1930"],
        frames: &[
            (151, &[Shades(shade(600.0, 1.6, 3))]),
            (1274, &[Reflex(1.0, 0x40)]),
            (1291, &[ReflexOff]),
            (1347, &[Reflex(1.01, 0x50)]),
            (1400, &[Shades(shade(1000.0, 1.0, 2))]),
            (1420, &[FadeAway(40)]),
            (1553, &[ShadesOff, Reflex(1.005, 0x50)]),
            (1925, &[FadeAway(40)]),
        ],
        cues: &[NOISE, END_BLACK, &[(&[5], &[Reflex(1.02, 0x50)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // QUA 0x001a0ba0.
    Script {
        scenes: &["str1931"],
        frames: &[
            (37, &[Shades(shade(750.0, 1.0, 1).small())]),
            (
                92,
                &[
                    Shades(shade(1000.0, 1.0, 1).small()),
                    Timed { scale: 1.01, alpha: 0x60, on: 0, to: 56, fade: 30 },
                    Fading,
                ],
            ),
            (231, &[FadeAway(30)]),
            (339, &[Shades(shade(550.0, 1.5, 1).small()), Reflex(1.0, 0x38)]),
            (414, &[Shades(shade(1000.0, 1.0, 1).small())]),
            (548, &[Shades(shade(1000.0, 1.0, 2).small()), Fading]),
            (722, &[Shades(shade(700.0, 1.3, 2).small()), Fading]),
            (800, &[ShadesFade { frames: 30, from: 64, to: 0 }]),
        ],
        cues: &[END_BLACK, &[(&[11], &[Noise(true)]), (&[12], &[Noise(false)]), (&[15], &[Reflex(1.015, 0x50)])]],
        ..PLAIN
    },
    // QUA 0x001a15f0.
    Script { scenes: &["str1940"], cues: &[END_BLACK, &[(&[500, 501], &[Transfer(10)])]], ..PLAIN },
    // QUA 0x001a1980. At 465 it also makes a fade ready, for a feedback it
    // has just turned off.
    Script {
        scenes: &["str1980"],
        frames: &[
            (60, &[held(1.01, 0x70, 15, 80)]),
            (120, &[Shades(shade(900.0, 1.0, 1).small()), ReflexOff]),
            (156, &[Reflex(1.01, 0x40), Shades(shade(400.0, 2.7, 2).small())]),
            (465, &[ReflexOff]),
            (725, &[Shades(shade(1000.0, 2.7, 1).small())]),
            (890, &[Shades(shade(600.0, 2.7, 1).small())]),
            (935, &[Shades(shade(1000.0, 1.0, 2))]),
            (955, &[ShadesFade { frames: 30, from: 64, to: 0 }]),
            (1120, &[Shades(shade(25000.0, 1.0, 2).small().alpha(0x50))]),
            (1240, &[Shades(shade(1800.0, 1.0, 2).alpha(0x50))]),
        ],
        cues: &[NOISE, END_BLACK, &[(&[5], &[Reflex(1.015, 0x50)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // QUA 0x001a24c0: eleven texts, the picture flickering under each.
    Script {
        scenes: &["str2020"],
        text_step: 0.1,
        frames: &[(5200, &[Screen(1, TO_WHITE)])],
        cues: &[&[
            (
                &[700, 710, 720, 730, 740, 750, 760, 770, 780, 790, 800],
                &[Fade(30, white(0, 0x40)), TextNext, Flicker(true)],
            ),
            (&[709, 719, 729, 739, 749, 759, 769, 779, 789, 799, 809], &[TextOut, Flicker(false)]),
            (&[1, 11, 21], &[Noise(true)]),
            (&[2, 12, 22], &[Noise(false)]),
            (&[3, 13], &[Invert(true)]),
            (&[4, 14], &[Invert(false)]),
            (&[5, 15], &[Reflex(1.015, 0x50)]),
            (&[6, 16], &[ReflexOff]),
        ]],
        ..PLAIN
    },
    // QUA 0x001a2ec0.
    Script { scenes: &["str2021"], start: &[ScreenInit, Screen(10, FROM_WHITE)], ..PLAIN },
    // QUA 0x001a30c0.
    Script {
        scenes: &["str2030"],
        cues: &[
            NOISE,
            INVERT,
            &[
                (&[5, 15], &[Reflex(1.0, 0x40)]),
                (&[6, 16], &[ReflexOff]),
                (&[910, 920], &[Fade(12, FROM_WHITE)]),
                (&[999], &[Fade(4, TO_WHITE)]),
            ],
        ],
        ..PLAIN
    },
    // QUA 0x001a35f0.
    Script {
        scenes: &["str2031"],
        outlives: true,
        frames: &[
            (1438, &[Timed { scale: 1.015, alpha: 0x70, on: 4, to: 88, fade: 15 }]),
            (1521, &[Reflex(1.0, 0x50)]),
            (1627, &[held(1.02, 0x50, 5, 15)]),
            (1753, &[held(1.02, 0x50, 5, 15)]),
        ],
        cues: &[&[
            (&[3, 13, 23], &[Invert(true), Reflex(1.01, 0x60)]),
            (&[4, 14, 24], &[Invert(false), ReflexOff]),
            (&[5], &[Reflex(1.0, 0x30)]),
            (&[6], &[ReflexOff]),
            (&[999], &[FadeToEnd(TO_WHITE)]),
        ]],
        ..PLAIN
    },
    // QUA 0x001a3c00.
    Script {
        scenes: &["str2032"],
        frames: &[
            (259, &[held(1.015, 0x68, 5, 15)]),
            (361, &[Reflex(1.0, 0x30)]),
            (635, &[held(1.015, 0x68, 5, 15)]),
            (666, &[held(1.015, 0x68, 5, 15)]),
            (716, &[Reflex(1.0, 0x40)]),
        ],
        ..PLAIN
    },
    // QUA 0x001a3f00.
    Script {
        scenes: &["str2060"],
        frames: &[
            (190, &[Reflex(0.99, 0x30)]),
            (255, &[Reflex(1.0, 0x40)]),
            (359, &[ReflexOff]),
            (395, &[Reflex(1.0, 0x32)]),
            (716, &[Reflex(1.0, 0x40)]),
        ],
        ..PLAIN
    },
    // QUA 0x001a4200.
    Script {
        scenes: &["str2061"],
        cues: &[
            NOISE,
            END_BLACK,
            &[
                (&[3], &[Invert(true), Reflex(1.0, 0x32)]),
                (&[4], &[Invert(false), ReflexOff]),
                (&[999], &[Fade(20, TO_WHITE)]),
                (&[900], &[Fade(30, FROM_WHITE)]),
            ],
        ],
        ..PLAIN
    },
    // QUA 0x001a4790.
    Script {
        scenes: &["str2062"],
        start: &[ScreenInit, Fade(20, FROM_WHITE)],
        frames: &[(638, &[ScreenInit, Screen(1, TO_WHITE)])],
        ..PLAIN
    },
    // QUA 0x001a4a10.
    Script {
        scenes: &["str2063"],
        start: &[ScreenInit, Screen(20, FROM_WHITE)],
        cues: &[&[
            (&[899], &[ScreenInit, ScreenToEnd(TO_WHITE)]),
            (&[999], &[Fade(20, TO_WHITE)]),
            (&[900, 910, 920, 930, 940], &[Fade(30, FROM_WHITE)]),
        ]],
        ..PLAIN
    },
    // QUA 0x001a4e20.
    Script {
        scenes: &["str2064"],
        start: &[ScreenInit, Screen(10, FROM_WHITE)],
        frames: &[(990, &[ScreenInit, Screen(1, TO_WHITE)])],
        ..PLAIN
    },
    // QUA 0x001a50a0.
    Script {
        scenes: &["str2065"],
        start: &[ScreenInit, Screen(10, FROM_WHITE)],
        frames: &[(2600, &[ScreenInit, Screen(1, TO_WHITE)])],
        cues: &[&[(&[5, 15, 25], &[Reflex(1.015, 0x50)]), (&[6, 16, 26], &[ReflexOff])]],
        ..PLAIN
    },
    // QUA 0x001a5400.
    Script {
        scenes: &["str2070"],
        start: &[ScreenInit, Screen(60, FROM_WHITE)],
        cues: &[&[
            (&[909], &[Fade(20, TO_WHITE)]),
            (&[900], &[Fade(30, FROM_WHITE)]),
            (&[809], &[FadeToEnd(TO_BLACK)]),
        ]],
        ..PLAIN
    },
    // OUT 0x001a0b10.
    Script { scenes: &["str3001"], fog: Some(FOG_3001), start: &[Shades(shade(650.0, 2.6, 2).alpha(0x34))], ..PLAIN },
    // MUT 0x001a9e70: the feedback breathes between its cues 5 and 6.
    Script {
        scenes: &["str3010", "str3020", "str3030", "str3040"],
        cues: &[&[
            (&[600, 601], &[Mark(0)]),
            (&[809], &[FadeToEnd(TO_BLACK)]),
            (&[5], &[Pulse(true)]),
            (&[6], &[Pulse(false), FadeAway(60)]),
        ]],
        ..PLAIN
    },
    // OUT 0x001a0db0.
    Script {
        scenes: &["str3110"],
        fog: Some(FOG_3110),
        start: &[Shades(shade(800.0, 2.7, 2).alpha(0x34))],
        cues: &[&[(&[24], &[FadeToEnd(TO_BLACK)])]],
        ..PLAIN
    },
    // OUT 0x001a1160.
    Script {
        scenes: &["str3111"],
        fog: Some(FOG_3110),
        start: &[Shades(shade(800.0, 2.7, 2).alpha(0x34))],
        cues: &[&[(&[51, 52], &[Transfer(0)]), (&[53], &[FadeToEnd(TO_BLACK)])]],
        ..PLAIN
    },
    // OUT 0x001a16a0.
    Script {
        scenes: &["str3200"],
        fog: Some(FOG_3001),
        frames: &[
            (261, &[Shades(shade(500.0, 1.0, 2))]),
            (331, &[Shades(shade(500.0, 2.0, 2))]),
            (516, &[Shades(shade(700.0, 1.8, 2))]),
            (776, &[Shades(shade(210.0, 1.0, 2))]),
            (816, &[Shades(shade(700.0, 2.3, 2))]),
            (1078, &[held(1.02, 0x70, 5, 30)]),
            (1521, &[Shades(shade(600.0, 2.0, 2))]),
            (1646, &[Shades(shade(500.0, 2.0, 2))]),
            (1731, &[ShadesOff]),
            (1790, &[Shades(shade(800.0, 2.6, 2))]),
            (2300, &[Shades(shade(700.0, 1.5, 2))]),
            (3701, &[Shades(shade(970.0, 2.3, 2))]),
        ],
        cues: &[
            END_BLACK,
            &[
                (&[600, 601], &[Mark(0)]),
                (&[5], &[Reflex(1.0, 0x44)]),
                (&[15], &[Reflex(1.0, 0x38)]),
                (&[25, 35], &[Reflex(1.002, 0x48)]),
                (&[6, 16, 36], &[ReflexOff]),
                (&[26], &[FadeAway(40)]),
            ],
        ],
        ..PLAIN
    },
    // QUA 0x001a8380.
    Script {
        scenes: &["str3340"],
        fog: Some(Fog::new(300.0, 3000.0, 80.0, 0x001e_1414)),
        frames: &[
            (261, &[Shades(shade(590.0, 1.0, 2).alpha(0x30))]),
            (331, &[Shades(shade(420.0, 1.0, 2))]),
            (516, &[Shades(shade(1500.0, 1.0, 1).alpha(0x50))]),
        ],
        cues: &[END_BLACK],
        ..PLAIN
    },
    // QUA 0x001a88a0.
    Script {
        scenes: &["str3420"],
        fog: Some(FOG_3420),
        start: &[Shades(shade(500.0, 1.6, 2).alpha(0x60))],
        cues: &[&[(&[24], &[FadeToEnd(TO_BLACK)])]],
        ..PLAIN
    },
    // QUA 0x001a8c50.
    Script {
        scenes: &["str3430"],
        fog: Some(FOG_3420),
        start: &[Shades(shade(600.0, 1.0, 2).alpha(0x50))],
        cues: &[&[(&[24], &[FadeToEnd(TO_BLACK)])]],
        ..PLAIN
    },
    // QUA 0x001a8ff0.
    Script {
        scenes: &["str3440"],
        fog: Some(FOG_3420),
        start: &[Shades(shade(900.0, 2.0, 2))],
        cues: &[&[
            (&[11], &[Noise(true)]),
            (&[12], &[Noise(false)]),
            (&[13], &[Invert(true)]),
            (&[14], &[Invert(false)]),
            (&[15], &[Reflex(1.01, 0x40)]),
            (&[16], &[ReflexOff]),
        ]],
        ..PLAIN
    },
    // QUA 0x001a94c0.
    Script {
        scenes: &["str3450"],
        fog: Some(FOG_3420),
        frames: &[
            (400, &[Shades(shade(800.0, 1.0, 2).alpha(0x58))]),
            (537, &[Shades(shade(300.0, 1.2, 2).alpha(0x58))]),
            (805, &[ShadesOff]),
            (945, &[Shades(shade(820.0, 1.6, 2))]),
        ],
        cues: &[&[
            (&[501], &[Transfer(1)]),
            (&[502], &[Transfer(10)]),
            (&[13], &[Noise(true)]),
            (&[14], &[Noise(false)]),
            (&[15], &[Reflex(0.985, 0x4c)]),
            (&[16], &[ReflexOff]),
        ]],
        ..PLAIN
    },
    // Func_str7100 (INF 0x00187ad0), the gate hack's town gate.
    Script {
        scenes: &["str7100"],
        digits: &[NOISE, INVERT, &[(&[5], &[Reflex(1.015, 0x50)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // Func_str8000 (INF 0x00184460), the drain movies (streams 108-111) and
    // the bosses'.
    Script {
        scenes: &["str8000", "str9102", "str9202", "str9302", "str9402", "str9502", "str9602", "str9702"],
        cues: &[&[(&[999], &[FadeToEndOrWhole(TO_WHITE)]), (&[55], &[Reflex(1.125, 0x48)])]],
        digits: &[NOISE, INVERT, FLASH, &[(&[5], &[Reflex(1.015, 0x50)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // Func_str8800 (INF 0x00185170), the Ryu Books' covers (112-119).
    Script {
        scenes: &["str8800"],
        cues: &[&[(&[999], &[FadeToEndOrWhole(TO_WHITE)])]],
        digits: &[NOISE, INVERT, FLASH, &[(&[5], &[Reflex(1.005, 0x60)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
    // Func_str9001 (INF 0x00186210).
    Script {
        scenes: &["str9101", "str9201", "str9301", "str9401", "str9501", "str9601", "str9701", "str9801"],
        cues: &[&[(&[999], &[FadeToEndOrWhole(TO_WHITE)])]],
        digits: &[NOISE, INVERT, FLASH, &[(&[5], &[TimedOrGone(1.0, 0x48, 60)]), (&[6], &[Fading])]],
        ..PLAIN
    },
    // Func_str9000 (INF 0x00186af0), a member drained.
    Script {
        scenes: &["str9104", "str9207", "str9304", "str9408", "str9505", "str9604", "str9706", "str9824"],
        frame: DRAIN_FRAME,
        fog: Some(FOG_GREY),
        banner: Some(0),
        cues: &[&[
            (&[999], &[FadeToEndOrWhole(TO_WHITE)]),
            (&[910], &[Fade(12, FROM_WHITE)]),
            (&[989], &[Fade(4, TO_WHITE)]),
        ]],
        digits: &[NOISE, INVERT, FLASH, &[(&[5], &[timed(1.01, 0x50, 15)]), (&[6], &[Fading])]],
        ..PLAIN
    },
    // MUT 0x0018b790.
    Script {
        scenes: &["str9203", "str9303", "str9403", "str9503", "str9603", "str9703"],
        fog: Some(FOG_GREY),
        cues: &[&[
            (&[5], &[timed(1.01, 0x60, 15)]),
            (&[6], &[Fading]),
            (&[900], &[Fade(15, FROM_WHITE)]),
            (&[899], &[FadeToEnd(TO_WHITE)]),
        ]],
        ..PLAIN
    },
    // MUT 0x001a92a0.
    Script {
        scenes: &["str9204", "str9205", "str9206"],
        frame: DRAIN_FRAME,
        fog: Some(FOG_GREY),
        cues: &[NOISE, INVERT, &[(&[5], &[timed(1.01, 0x58, 60)]), (&[6], &[Fading])]],
        ..PLAIN
    },
    // OUT 0x0019f880.
    Script {
        scenes: &["str9504"],
        frame: DRAIN_FRAME,
        fog: Some(FOG_GREY),
        banner: Some(5),
        cues: &[&[(&[5], &[Reflex(1.01, 0x48)]), (&[6], &[ReflexOff]), (&[999], &[FadeToEnd(TO_WHITE)])]],
        ..PLAIN
    },
    // QUA 0x001a5800.
    Script {
        scenes: &["str9705"],
        frame: DRAIN_FRAME,
        fog: Some(FOG_GREY),
        banner: Some(6),
        start: &[Reflex(1.0, 0x38)],
        frames: &[(453, &[Reflex(1.001, 0x58), FadeAway(40)])],
        ..PLAIN
    },
    // MUT 0x001aaa90 for str9902; its successors differ in the banner.
    Script { scenes: &["str9902"], banner: Some(1), ..PLAIN_9902 },
    Script { scenes: &["str9912"], banner: Some(2), ..PLAIN_9902 },
    Script { scenes: &["str9922"], banner: Some(3), ..PLAIN_9902 },
    Script { scenes: &["str9932"], banner: Some(4), ..PLAIN_9902 },
    // MUT 0x001ab660.
    Script {
        scenes: &["str9903"],
        frames: &[
            (1, &[Reflex(1.001, 0x60)]),
            (127, &[Reflex(1.002, 0x58)]),
            (187, &[Reflex(1.001, 0x58)]),
            (341, &[Reflex(1.002, 0x58)]),
            (397, &[ReflexOff]),
            (498, &[Reflex(1.002, 0x58)]),
            (521, &[Reflex(1.001, 0x58)]),
            (609, &[ReflexOff]),
            (670, &[Reflex(1.01, 0x70), FadeAway(40)]),
        ],
        ..PLAIN
    },
    // OUT 0x001a0640.
    Script {
        scenes: &["str9913", "str9923"],
        frames: &[(498, &[Reflex(1.002, 0x58)]), (517, &[Reflex(1.01, 0x70), FadeAway(40)])],
        cues: &[NOISE, &[(&[5], &[Reflex(1.015, 0x58)]), (&[6], &[ReflexOff])]],
        ..PLAIN
    },
];

/// The four drains by a friend's bracelet: str9902 and the like.
const PLAIN_9902: Script = Script {
    frame: DRAIN_FRAME,
    frames: &[
        (13, &[Reflex(1.001, 0x60)]),
        (23, &[FadeAway(40)]),
        (45, &[ReflexOff]),
        (194, &[Reflex(1.001, 0x58), FadeAway(40)]),
    ],
    ..PLAIN
};
