//! The look: the game's desktop recreated by hand, nothing taken from the
//! discs. A deep blue field shading to sea blue, faint rings for the
//! desktop's tunnel, pale glassy panels with a blue rim, a column of
//! entries on the left with the chosen one lit, the page's title over a
//! thin bar, and a back bar along the bottom. The text is Fira Sans (SIL
//! Open Font License 1.1, `assets/fonts/OFL.txt`), built into the program.

use std::borrow::Cow;

use gpui::{App, Rgba, rgb, rgba};

/// The font's family name, and its two weights' files.
pub const FONT: &str = "Fira Sans";
const REGULAR: &[u8] = include_bytes!("../assets/fonts/FiraSans-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/FiraSans-SemiBold.ttf");

/// The font made known to the window's text system.
pub fn load_fonts(cx: &mut App) -> Result<(), String> {
    cx.text_system().add_fonts(vec![Cow::Borrowed(REGULAR), Cow::Borrowed(SEMIBOLD)]).map_err(|e| e.to_string())
}

/// The field, top and bottom.
pub fn field_top() -> Rgba {
    rgb(0x07_14_2c)
}
pub fn field_bottom() -> Rgba {
    rgb(0x17_4f_7e)
}
/// The tunnel's rings.
pub fn ring() -> Rgba {
    rgba(0x9f_d3_ff_1c)
}
/// A panel's glass, its rim and its rim when lit.
pub fn glass() -> Rgba {
    rgba(0xe6_f0_fa_ec)
}
pub fn glass_dim() -> Rgba {
    rgba(0xc4_d4_e6_d0)
}
pub fn rim() -> Rgba {
    rgb(0x7f_b2_e5)
}
pub fn rim_lit() -> Rgba {
    rgb(0xc8_ec_ff)
}
/// The chosen entry's light, and a button's.
pub fn accent() -> Rgba {
    rgb(0x2b_7d_e9)
}
pub fn accent_hover() -> Rgba {
    rgb(0x4a_97_f5)
}
/// Text on glass, on the field, and quieter.
pub fn ink() -> Rgba {
    rgb(0x12_24_3e)
}
pub fn ink_light() -> Rgba {
    rgb(0xe8_f3_ff)
}
pub fn muted() -> Rgba {
    rgb(0x5f_77_96)
}
pub fn muted_light() -> Rgba {
    rgb(0x9c_b8_d6)
}
/// The states' marks.
pub fn good() -> Rgba {
    rgb(0x2f_a8_6c)
}
pub fn warn() -> Rgba {
    rgb(0xd9_8e_24)
}
pub fn bad() -> Rgba {
    rgb(0xd0_45_4c)
}
/// The back bar.
pub fn bar() -> Rgba {
    rgba(0x04_0c_1c_c8)
}
