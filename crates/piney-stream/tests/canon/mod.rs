//! What an effect task draws as the harnesses write it, one line a primitive:
//! `tools/test_stream_rs.py`'s fixtures, and `tools/test_stream_tasks_rs.py`
//! through `examples/task_probe.rs`.
#![allow(dead_code)]

use std::collections::BTreeMap;

use piney_render::{AlphaTest, Cmd, Filter, PrimKind, TexRef, Wrap};
use piney_stream::ending::PartDraw;

/// FNV-1a 64 of no lines.
pub const FNV_EMPTY: u64 = 0xcbf2_9ce4_8422_2325;

/// FNV-1a 64 of the lines, each ended by a newline.
pub fn fnv(lines: &[String]) -> u64 {
    let mut h = FNV_EMPTY;
    for l in lines {
        for b in l.bytes().chain(std::iter::once(b'\n')) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    h
}

/// A primitive as `tools/test_stream_rs.py`'s `GsModel` writes it: GS units,
/// 1/16 pixel off the frame buffer's corner, 1/16 texel in the UV register's
/// 14 bits; page 0's frame-buffer copy is `cur`, REGION_REPEAT
/// `region:MASK,FIX`.
fn canon(layer: i16, cmd: &Cmd) -> String {
    let Cmd::Prim(p) = cmd else { return format!("L{layer} model") };
    let kind = match p.kind {
        PrimKind::Sprite => "sprite",
        PrimKind::Strip => "strip",
        PrimKind::Triangles => "tri",
        PrimKind::Fan => "fan",
    };
    let st = &p.state;
    let tex = st.texture.as_ref().map_or("none".to_string(), |t| {
        let src = match &t.tex {
            TexRef::PreviousFrame => "prev".to_string(),
            &TexRef::FrameBuffer { x: 0, y: 0, width: 512, height: 448 } => "cur".to_string(),
            TexRef::FrameBuffer { x, y, width, height } => format!("frame:{x},{y},{width}x{height}"),
            TexRef::ScaledFrame { width, height } => format!("scaled:{width}x{height}"),
            TexRef::Ccs { .. } => "ccs".to_string(),
            _ => "other".to_string(),
        };
        let wrap = match t.wrap {
            Wrap::Clamp => "clamp".to_string(),
            Wrap::Repeat => "repeat".to_string(),
            Wrap::Region { mask, fix } => format!("region:{mask},{fix}"),
        };
        let filter = if t.filter == Filter::Linear { "linear" } else { "nearest" };
        format!("{src}/{filter}/{wrap}/{wrap}/{}/{}", t.func as u8, u8::from(t.use_alpha))
    });
    let blend = st.blend.map_or("none".to_string(), |b| format!("{:#x}", b.to_reg()));
    let atest = match st.alpha_test {
        AlphaTest::Off => "off".to_string(),
        AlphaTest::On { method, reference, fail } => format!("{}/{reference}/{}", method as u8, fail as u8),
    };
    let fixed = |v: f32| {
        let n = v * 16.0;
        assert_eq!(n, n.round(), "not on the GS's 1/16 grid: {v}");
        n as i32
    };
    let verts: Vec<String> = p
        .verts
        .iter()
        .map(|v| {
            let (u, t) = if st.texture.is_some() {
                (fixed(v.u).rem_euclid(0x4000).to_string(), fixed(v.v).rem_euclid(0x4000).to_string())
            } else {
                ("-".to_string(), "-".to_string())
            };
            format!("{},{},{},{u},{t},{:08x}", fixed(v.x), fixed(v.y), v.z, u32::from_le_bytes(v.rgba.0))
        })
        .collect();
    let sc = st.scissor;
    format!(
        "L{layer} {kind} {} tex={tex} blend={blend} atest={atest} ztest={} zwrite={} scissor={},{},{},{} v={}",
        if p.gouraud { "gouraud" } else { "flat" },
        st.depth.test as u8,
        u8::from(st.depth.write),
        sc.x0,
        sc.x1,
        sc.y0,
        sc.y1,
        verts.join(" ")
    )
}

/// The pass's packets in GS order: layers ascending, each layer's groups
/// last sent first.
pub fn lines(draws: &[(i16, Vec<Cmd>)]) -> Vec<String> {
    let mut by_layer: BTreeMap<i16, Vec<&Vec<Cmd>>> = BTreeMap::new();
    for (layer, cmds) in draws {
        by_layer.entry(*layer).or_default().push(cmds);
    }
    let mut out = Vec::new();
    for (layer, groups) in by_layer {
        for g in groups.iter().rev() {
            out.extend(g.iter().map(|c| canon(layer, c)));
        }
    }
    out
}

/// A part's draw as the fixture writes it.
pub fn part_line(d: &PartDraw) -> String {
    let hex = |v: &[u32]| v.iter().map(|x| format!("{x:08x}")).collect::<Vec<_>>().join(" ");
    match d {
        PartDraw::Puff { pos, pattern, scale, tp, colour } => {
            format!("eff {} {pattern} {} {tp:08x} {colour:08x}", hex(pos), hex(scale))
        }
        PartDraw::Rock { model, matrix } => {
            format!("rock {model} {} 3f800000", hex(&matrix.iter().flatten().copied().collect::<Vec<_>>()))
        }
        PartDraw::Xpart { chunk, matrix } => {
            format!("xpart {chunk} {} 3f800000", hex(&matrix.iter().flatten().copied().collect::<Vec<_>>()))
        }
    }
}
