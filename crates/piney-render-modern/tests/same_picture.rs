//! The EE's own primitives drawn by both renderers: one picture. The models
//! are the game's own test's (`a_town_is_the_same_picture`), which has a
//! disc to read them from.

use std::sync::Arc;

use piney_data::archive::Archive;
use piney_render::{
    AlphaFail, AlphaTest, Assets, Blend, Cmd, Compare, Depth, DrawState, Filter, Fog, Frame, Packs, Pictures, Prim,
    PrimKind, Renderer, Rgba, Scissor, TexFunc, TexRef, TexState, Upload, UploadFormat, Vertex, Wrap, ZTest,
};
use piney_render_classic::Gs;
use piney_render_modern::Modern;

/// Both renderers over an empty archive; None with no GPU.
fn both() -> Option<[Box<dyn Renderer>; 2]> {
    let assets = || Assets::new(Arc::new(Archive::of_members(&[]).unwrap()));
    match (Gs::headless(assets()), Modern::headless(assets())) {
        (Ok(classic), Ok(modern)) => Some([Box::new(classic), Box::new(modern)]),
        (Err(e), _) | (_, Err(e)) => {
            eprintln!("no GPU ({e}); skipped");
            None
        }
    }
}

/// A mod's own picture ([`TexRef::Picture`]): red over blue, 8 x 16 and
/// counted as 4 x 4, whole and its lower half alone. Nothing is drawn for a
/// name there is none of, nor before it is read.
#[test]
fn a_mods_own_picture() {
    let Some(both) = both() else { return };
    let dir = std::env::temp_dir().join(format!("piney-own-picture-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let rows = [[255, 0, 0, 255], [0, 0, 255, 255]].map(|c| c.repeat(8 * 8));
    std::fs::write(dir.join("Own_Frame.png"), piney_data::png::encode(8, 16, &rows.concat())).unwrap();
    let pictures = |waits| Pictures { packs: Arc::new(Packs::of([&dir])), doublings: 0, waits };
    // As a sprite reads it: its first row is the picture's last.
    let sprite = |name: &str, x: f32, top: f32| {
        let tex = TexRef::Picture { name: name.into(), width: 4, height: 4 };
        let state = DrawState::sprite(Blend::MIX, Some(TexState::modulate(tex)));
        let v = |x, y, u, v| Vertex { x, y, z: 0, u, v, rgba: Rgba::NEUTRAL };
        let verts = vec![v(x, 10.0, 0.0, 4.0 - top), v(x + 40.0, 50.0, 4.0, 0.0)];
        Cmd::Prim(Prim { kind: PrimKind::Sprite, gouraud: false, state, verts })
    };
    let mut frame = Frame::new();
    frame.cmds = vec![sprite("own_frame", 10.0, 0.0), sprite("own_frame", 110.0, 2.0), sprite("other", 210.0, 0.0)];
    for mut gs in both {
        let mut colours = |waits| {
            gs.set_pictures(pictures(waits));
            gs.render(&Frame::new());
            gs.render(&frame);
            let (w, rgba) = (gs.target_size().0 as usize, gs.read_back());
            let at = |x: usize, y: usize| <[u8; 3]>::try_from(&rgba[(y * w + x) * 4..][..3]).unwrap();
            [at(30, 15), at(30, 45), at(130, 15), at(130, 45), at(230, 30)]
        };
        let (red, blue, none) = ([255, 0, 0], [0, 0, 255], [0; 3]);
        assert_eq!(colours(false), [none; 5]);
        assert_eq!(colours(true), [red, blue, blue, blue, none]);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

const COLOURS: [Rgba; 5] = [
    Rgba([0xc8, 0x10, 0x20, 0x80]),
    Rgba([0x20, 0xb0, 0x30, 0x60]),
    Rgba([0x30, 0x40, 0xf0, 0x40]),
    Rgba([0xe0, 0xd0, 0x10, 0x20]),
    Rgba([0x80, 0x80, 0x80, 0x80]),
];

/// Five points of a shape around (`x`, `y`), off the pixels' corners, their
/// UVs past a 16-texel picture's edge.
fn points(x: f32, y: f32) -> Vec<Vertex> {
    let at = [(0.0, 0.0), (30.0625, 2.5), (3.75, 25.125), (33.4375, 28.0), (1.5, 40.9375)];
    let colours = COLOURS.iter().copied();
    let vertex = |((dx, dy), rgba)| Vertex { x: x + dx, y: y + dy, z: 1000, u: dx, v: dy, rgba };
    at.into_iter().zip(colours).map(vertex).collect()
}

fn prim(kind: PrimKind, gouraud: bool, state: &DrawState, verts: Vec<Vertex>) -> Cmd {
    Cmd::Prim(Prim { kind, gouraud, state: state.clone(), verts })
}

/// Every kind of primitive, flat and shaded, a row for each state: plain,
/// blended, textured with each filter and wrap, fogged, scissored, an
/// FB_ONLY test, the frame buffer read back.
fn everything() -> Frame {
    let mut frame = Frame::new();
    frame.clear = Rgba::new(0x20, 0x30, 0x40, 0);
    let pixels = (0..16u8).flat_map(|v| (0..16u8).flat_map(move |u| [u * 16, v * 16, (u ^ v) * 16, 0x40 + u * 4]));
    frame.uploads.push(Upload {
        id: 7,
        width: 16,
        height: 16,
        format: UploadFormat::Psmct32,
        pixels: pixels.collect(),
        clut: None,
        text: Default::default(),
    });
    let texture = |tex, filter, wrap| Some(TexState { tex, func: TexFunc::Modulate, use_alpha: true, filter, wrap });
    let plain = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, None) };
    let mixed = DrawState::sprite(Blend::MIX, None);
    let near = DrawState { texture: texture(TexRef::Upload(7), Filter::Nearest, Wrap::Repeat), ..plain };
    let smooth = DrawState { texture: texture(TexRef::Upload(7), Filter::Linear, Wrap::Clamp), ..mixed };
    let fogged = DrawState { fog: Some(Fog { f: 0x60, colour: [0xf0, 0x80, 0x10] }), ..near.clone() };
    let clipped = DrawState { scissor: Scissor { x0: 20, x1: 300, y0: 0, y1: 447 }, ..mixed.clone() };
    let test = AlphaTest::On { method: Compare::GEqual, reference: 0x50, fail: AlphaFail::FbOnly };
    let depth = Depth { test: ZTest::GEqual, write: true };
    let fb_only = DrawState { alpha_test: test, depth, ..mixed.clone() };
    let screen = TexRef::FrameBuffer { x: 0, y: 0, width: 64, height: 64 };
    let copied = DrawState { texture: texture(screen, Filter::Linear, Wrap::Repeat), ..plain };
    for (row, state) in [plain, mixed, near, smooth, fogged, clipped, fb_only, copied].iter().enumerate() {
        let y = 4.0 + row as f32 * 48.0;
        let shapes = [
            (PrimKind::Sprite, 4),
            (PrimKind::Triangles, 3),
            (PrimKind::Strip, 5),
            (PrimKind::Fan, 5),
            // One vertex left over, which draws nothing.
            (PrimKind::Triangles, 4),
            (PrimKind::Sprite, 3),
        ];
        for (n, (kind, count)) in shapes.into_iter().enumerate() {
            for gouraud in [false, true] {
                let x = 6.0 + (n * 2 + usize::from(gouraud)) as f32 * 41.0;
                let mut verts = points(x, y);
                verts.truncate(count);
                frame.cmds.push(prim(kind, gouraud, state, verts));
            }
        }
    }
    frame
}

/// The most two pictures' channels are apart.
fn apart(a: &[u8], b: &[u8]) -> u8 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0)
}

#[test]
fn primitives_are_the_same_picture() {
    for scale in [1, 2, 3] {
        let Some([mut classic, mut modern]) = both() else { return };
        let frame = everything();
        for g in [&mut classic, &mut modern] {
            g.set_scale(scale);
            g.render(&frame);
        }
        let picture = classic.read_back();
        let colours: std::collections::HashSet<_> = picture.as_chunks::<4>().0.iter().collect();
        assert!(colours.len() > 500, "something is drawn: {} colours", colours.len());
        assert!(apart(&picture, &modern.read_back()) <= 1, "at scale {scale}");
        assert_eq!(classic.vertices(), modern.vertices());
    }
}

/// The last frame's picture read by the next, on both.
#[test]
fn the_previous_frame_is_the_same_picture() {
    let Some(mut both) = both() else { return };
    let mut next = Frame::new();
    let before = TexState {
        tex: TexRef::PreviousFrame,
        func: TexFunc::Modulate,
        use_alpha: false,
        filter: Filter::Linear,
        wrap: Wrap::Clamp,
    };
    let v = |x, y| Vertex { x, y, u: x, v: y, rgba: Rgba::NEUTRAL, ..Default::default() };
    let state = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, Some(before)) };
    next.cmds.push(prim(PrimKind::Sprite, false, &state, vec![v(3.0, 5.0), v(400.0, 300.0)]));
    let [classic, modern] = both.each_mut().map(|g| {
        g.render(&everything());
        g.render(&next);
        g.read_back()
    });
    assert!(apart(&classic, &modern) <= 1);
}

/// A picture put aside, drawn over the screen by later frames: the same to
/// the byte at any scale, as long as each frame draws it.
#[test]
fn a_kept_picture_comes_back() {
    let Some(mut both) = both() else { return };
    let kept = TexState {
        tex: TexRef::Kept,
        func: TexFunc::Decal,
        use_alpha: false,
        filter: Filter::Nearest,
        wrap: Wrap::Clamp,
    };
    let state = DrawState { blend: None, ..DrawState::sprite(Blend::MIX, Some(kept)) };
    for scale in [1, 2, 3] {
        let half = 0.5 / scale as f32;
        let v = |x, y| Vertex { x, y, u: x + half, v: y + half, rgba: Rgba::NEUTRAL, ..Default::default() };
        let mut over = Frame::new();
        over.cmds.push(prim(PrimKind::Sprite, false, &state, vec![v(0.0, 0.0), v(512.0, 448.0)]));
        for g in &mut both {
            g.set_scale(scale);
            g.render(&everything());
            let picture = g.read_back();
            g.keep();
            for _ in 0..3 {
                g.render(&over);
                assert!(g.read_back() == picture, "at scale {scale}");
            }
            // A frame without it, and it is gone: nothing is drawn.
            g.render(&Frame::new());
            let nothing = g.read_back();
            g.render(&over);
            assert!(g.read_back() == nothing);
        }
    }
}

/// Run once per PINEY_SHADOW_SCALE value. The same world locations should stay covered at each resolution.
#[test]
fn shadows_darken_where_a_volume_meets_the_floor() {
    use piney_render::{ShadowGroup, ShadowPass, ShadowTri};
    let Some(both) = both() else { return };
    let pixel = |rgba: &[u8], width: u32, x: u32, y: u32| -> [u8; 4] {
        let i = ((y * width + x) * 4) as usize;
        rgba[i..i + 4].try_into().unwrap()
    };
    for mut gs in both {
        let mut frame = Frame::new();
        let depth = piney_render::Depth { test: ZTest::Always, write: true };
        let opaque = DrawState { blend: None, depth, ..DrawState::sprite(Blend::MIX, None) };
        let v = |x, y| Vertex { x, y, z: 1000, rgba: Rgba::new(0x80, 0x80, 0x80, 0x80), ..Default::default() };
        frame.cmds.push(Cmd::Prim(Prim {
            kind: PrimKind::Sprite,
            gouraud: false,
            state: opaque,
            verts: vec![v(0.0, 0.0), v(512.0, 448.0)],
        }));
        // Buffer pixels are 2 x 1.75 frame pixels.
        let quad = |x0: f32, y0: f32, x1: f32, y1: f32, z: u32, add: bool| {
            let [x0, y0, x1, y1] = [x0, y0, x1, y1].map(|v| (v * 16.0) as i32);
            let tri = |xy| ShadowTri { xy, z: [z; 3], add };
            [tri([[x0, y0], [x1, y0], [x1, y1]]), tri([[x0, y0], [x1, y1], [x0, y1]])]
        };
        let volume = [
            quad(20.0, 20.0, 60.0, 60.0, 2000, true),
            quad(20.0, 20.0, 40.0, 60.0, 500, false),
            quad(40.0, 20.0, 60.0, 60.0, 1500, false),
        ]
        .concat();
        let other = quad(100.0, 100.0, 140.0, 140.0, 2000, true).to_vec();
        frame.cmds.push(Cmd::Shadow(Box::new(ShadowPass {
            width: 256,
            height: 256,
            rect: [0.0, 0.0, 512.0, 448.0],
            darkness: 0x30,
            taps: vec![[0.0, 0.0]],
            groups: vec![
                ShadowGroup { alpha: 0x80, tris: volume },
                ShadowGroup { alpha: 0x40, tris: other.clone() },
                ShadowGroup { alpha: 0x80, tris: other },
            ],
        })));
        gs.render(&frame);
        let (w, _) = gs.target_size();
        let rgba = gs.read_back();
        // Buffer (30, 40) is frame (60, 70); (50, 40) is (100, 70).
        let left = pixel(&rgba, w, 60, 70);
        assert!((0x4f..=0x51).contains(&left[0]), "{left:x?}");
        assert_eq!(pixel(&rgba, w, 100, 70)[0], 0x80);
        assert_eq!(pixel(&rgba, w, 400, 400)[0], 0x80);
        // Of the two groups over (120, 120), the earlier's 0x40:
        // 0x80 - 0x80 * (0x40 * 0x30 / 0x80) / 0x80.
        let both = pixel(&rgba, w, 240, 210);
        assert!((0x67..=0x69).contains(&both[0]), "{both:x?}");
    }
}
