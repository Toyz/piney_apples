//! Not the game's: what the port draws of its own beside the game's sprites
//! and texts, and the pad's buttons as a rule has them (docs/port/buttons.md).

use piney_render::{Blend, Cmd, DrawState, Prim, PrimKind, Rgba, TexRef, Vertex};
use piney_rules::screen::{Part, Picture};

use super::anm::{Ctx, TextRun};
use super::kanji::{Fonts, Kanji, Kt, Names, str_width};
use super::signs::Sign;
use super::sprite::Sprite;
use super::view::LayerView;

/// Not the game's: a box of one colour.
pub fn flat([x, y]: [f32; 2], [w, h]: [f32; 2], rgba: [u8; 4], view: &LayerView) -> Cmd {
    let corner = |(x, y)| {
        let (x, y) = view.apply(x, y);
        let (x, y) = LayerView::pixel(x, y);
        Vertex { x, y, z: 0, u: 0.0, v: 0.0, rgba: Rgba(rgba) }
    };
    let mut state = DrawState::sprite(Blend::MIX, None);
    state.scissor = view.scissor;
    let verts = [(x, y), (x, y + h), (x + w, y), (x + w, y + h)].map(corner).to_vec();
    Cmd::Prim(Prim { kind: PrimKind::Strip, gouraud: false, state, verts })
}

/// Not the game's: a mod's own picture as a sprite of one cell, turned about
/// its middle.
pub fn picture(layer: i16, p: &Picture, [x, y]: [f32; 2], [w, h]: [f32; 2], rgba: [u8; 4]) -> Sprite {
    /// What a picture drawn whole is counted as, whatever it is.
    const WHOLE: Part = Part { of: [256; 2], at: [0; 2], size: [256; 2] };
    let sized = |v: i32| v.clamp(1, 1 << 14);
    let part = p.part.unwrap_or(WHOLE);
    let [across, down] = part.of.map(sized);
    let tex = TexRef::Picture { name: p.name.clone(), width: across as u16, height: down as u16 };
    let mut s = Sprite::mask(layer, tex, down, 1);
    s.colour = rgba;
    (s.dx, s.dy, s.sx, s.sy) = (x, y, w, h);
    let [left, top] = [part.at[0].clamp(0, across), part.at[1].clamp(0, down)];
    (s.wu, s.wv) = (left * 16, top * 16);
    (s.su, s.sv) = (part.size[0].clamp(0, across - left), part.size[1].clamp(0, down - top));
    if p.turn % 360 != 0 {
        (s.cx, s.cy) = (-w / 2.0, -h / 2.0);
        (s.dx, s.dy) = (x + w / 2.0, y + h / 2.0);
        s.rot = Some(-((p.turn % 360) as f32).to_radians());
    }
    s
}

/// Where a button's sign is drawn: its layer, the middle of the game's own
/// there and half the width of that, 8 or a shoulder button's 16.
#[derive(Clone, Copy)]
pub struct On<'a> {
    pub layer: i16,
    pub view: &'a LayerView,
    pub at: [f32; 2],
    pub half: f32,
}

const KT: Kt = Kt::SmallProportional;

/// How wide a button's sign is at rest: a cap has its words and 4 beside
/// them, and is no narrower than the game's round buttons.
pub fn wide(fonts: &Fonts, names: &Names, sign: &Sign) -> f32 {
    match &sign.picture {
        Some(face) => face.size[0].clamp(0, LARGEST) as f32,
        None => (str_width(fonts, &sign.text, KT, names) as f32 + 8.0).max(16.0),
    }
}

/// The largest a picture of a button is drawn.
const LARGEST: i32 = 256;

/// A button's sign: its words on the cap of a key, or a mod's picture.
/// `scale` is how large the game has its own as it pulses, 1 at rest; a
/// picture grows as that does, and the edge of a cap lights up. What a round
/// button's name follows on its right: a cap that is wider ends where the
/// button did.
pub fn button(
    ctx: &mut Ctx,
    fonts: &Fonts,
    names: &Names,
    sign: &Sign,
    On { layer, view, at: [x, y], half }: On,
    (scale, alpha): (f32, u8),
) {
    let w = wide(fonts, names, sign);
    let middle = if half > 8.0 || w <= 2.0 * half { x } else { x + half - w / 2.0 };
    if let Some(face) = &sign.picture {
        let [w, h] = [w * scale, face.size[1].clamp(0, LARGEST) as f32 * scale];
        let whole = Picture { name: face.name.clone(), size: face.size, part: None, turn: 0 };
        let mut s = picture(layer, &whole, [middle - w / 2.0, y - h / 2.0], [w, h], [128, 128, 128, alpha]);
        s.make_packet(0, view);
        s.send(&mut ctx.layers);
        return;
    }
    let left = (middle - w / 2.0).round();
    let mut k = Kanji::init(3, 24);
    k.kt = KT;
    k.colour = [128, 128, 128, alpha];
    let words = str_width(fonts, &sign.text, KT, names) as f32;
    (k.dx, k.dy) = ((left + (w - words) / 2.0).round(), y - 8.0);
    ctx.disp_count(fonts, &mut k, layer, view, TextRun { s: &sign.text, names, count: -1 });
    // Under it the cap, its corners cut: the edge, thicker below, and the
    // face on it.
    let lit = (120.0 + 270.0 * (scale - 1.0)).clamp(0.0, 230.0) as u8;
    let edge = [lit, lit, lit.saturating_add(16), alpha];
    let boxes = [
        ([left + 1.0, y - 9.0], [w - 2.0, 17.0], edge),
        ([left, y - 8.0], [w, 15.0], edge),
        ([left + 1.0, y - 8.0], [w - 2.0, 13.0], [28, 30, 44, alpha]),
    ];
    ctx.layers.prepend(layer, boxes.map(|(at, size, rgba)| flat(at, size, rgba, view)).to_vec());
}
