//! `ccFont`: fixed cells of ASCII out of `xasc00`'s `TEX_xasc00`
//! (`docs/engine/font.md`), the menus' numbers and the pause's words.

use piney_data::archive::Archive;

use crate::assets::FONT_FILE;
use crate::draw::sprite::Sprite;
use crate::draw::view::LayerView;
use crate::eef::add;
use crate::event::message::WindowTexture;

/// `TEX_xasc00` with its own palette.
pub fn texture(archive: &Archive) -> Option<WindowTexture> {
    WindowTexture::read_named(archive, FONT_FILE, piney_data::names::TEX_XASC00)
}

/// `ccFont::SetType(t)`'s grid (main 0x0015cc20): its first cell in 1/16
/// texels (`wu`, `wv`), a cell's texels (`su`, `sv`) and the cells a row.
/// Types 0 (8 x 12) and 1 (12 x 16) hold ASCII, 2 (10 x 12) the capitals, 3
/// (14 x 16) the large digits.
pub fn grid(t: i32) -> Option<(i32, i32, i32, i32, i32)> {
    match t {
        0 => Some((2048, 2688, 8, 12, 16)),
        1 => Some((0, 0, 12, 16, 16)),
        2 => Some((2048, 1536, 10, 12, 12)),
        3 => Some((3072, 0, 14, 16, 4)),
        _ => None,
    }
}

/// `ccFont::SetType(t)`: cells of that grid drawn at their own size; an
/// unknown type changes nothing.
pub fn set_type(s: &mut Sprite, t: i32) {
    if let Some((wu, wv, su, sv, wi)) = grid(t) {
        (s.wu, s.wv, s.su, s.sv, s.wi) = (wu, wv, su, sv, wi);
        (s.sx, s.sy) = (su as f32, sv as f32);
    }
}

/// `ccSprite::MakePacketStr(text, 0)`: a cell for each byte in 0x21-0x7f
/// (code `c - 0x20`), every byte a cell's width on.
pub fn put_str(s: &mut Sprite, text: &[u8], view: &LayerView) {
    for &c in text.iter().take_while(|&&c| c != 0) {
        if (0x21..0x80).contains(&c) {
            s.make_packet(c - 0x20, view);
        } else {
            s.dx = add(s.dx, s.sx);
        }
    }
}
