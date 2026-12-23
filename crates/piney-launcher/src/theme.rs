//! The look: flat and plain, like a desktop shell. Each surface is one
//! solid colour (the page, the column of pages and the title bar, a row),
//! set apart by a 1px line or a small step in value. Colour means
//! something where it is used: a volume's own colour on its edge bar and
//! motif, the focus's rim, the main button. No gradients, glows or shadows.
//! The text is Fira Sans (SIL Open Font License 1.1, `assets/fonts/OFL.txt`),
//! built into the program.

use std::borrow::Cow;

use gpui::{App, Rgba, rgb, rgba};
use piney_data::volume::{Game, Volume};

/// The font's family name, and its two weights' files.
pub const FONT: &str = "Fira Sans";
const REGULAR: &[u8] = include_bytes!("../assets/fonts/FiraSans-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/FiraSans-SemiBold.ttf");

/// The font made known to the window's text system.
pub fn load_fonts(cx: &mut App) -> Result<(), String> {
    cx.text_system().add_fonts(vec![Cow::Borrowed(REGULAR), Cow::Borrowed(SEMIBOLD)]).map_err(|e| e.to_string())
}

/// The surfaces: the page, the column of pages, a row or panel, and a row
/// under the pointer.
pub fn page() -> Rgba {
    rgb(0x10_1b_2b)
}
pub fn column() -> Rgba {
    rgb(0x0b_14_21)
}
pub fn tile() -> Rgba {
    rgb(0x16_25_3a)
}
pub fn hover() -> Rgba {
    rgb(0x1e_30_4a)
}
/// The 1px lines between surfaces, and a stronger one.
pub fn line() -> Rgba {
    rgb(0x26_38_52)
}
pub fn line_strong() -> Rgba {
    rgb(0x5a_74_96)
}
/// The main button, and under the pointer.
pub fn accent() -> Rgba {
    rgb(0x2f_7b_e6)
}
pub fn accent_hover() -> Rgba {
    rgb(0x40_89_ee)
}
/// A disabled button's fill, and an empty progress bar's.
pub fn faint() -> Rgba {
    rgb(0x1f_2d_42)
}
/// Text, and quieter.
pub fn ink_light() -> Rgba {
    rgb(0xe6_ed_f5)
}
pub fn muted_light() -> Rgba {
    rgb(0x93_a4_ba)
}
/// The states' marks.
pub fn good() -> Rgba {
    rgb(0x3f_b9_7a)
}
pub fn warn() -> Rgba {
    rgb(0xe0_9a_36)
}
pub fn bad() -> Rgba {
    rgb(0xd8_51_58)
}
/// Parts of a whole side by side, the `k`th's: blues that tell one from
/// the next and leave `warn` its meaning.
pub fn share(k: usize) -> Rgba {
    const BLUES: [u32; 5] = [0x2f_7b_e6, 0x4f_b0_c6, 0x7d_9c_f0, 0x3c_8f_a8, 0x9a_c4_ea];
    rgb(BLUES[k % BLUES.len()])
}

/// The pad's focus: a solid rim.
pub fn focus() -> Rgba {
    rgb(0xff_e0_7a)
}
/// No colour: a rim kept for the focus, unlit.
pub fn clear() -> Rgba {
    rgba(0)
}
/// The shade over the window under the finder.
pub fn scrim() -> Rgba {
    rgba(0x05_0a_12_d0)
}

/// A volume's own colour: Infection cyan, Mutation violet, Outbreak amber,
/// Quarantine crimson. Chosen to tell the four apart, not taken from the
/// discs.
pub fn volume(v: Volume) -> Rgba {
    match v.game() {
        Game::Infection => rgb(0x3c_c8_dc),
        Game::Mutation => rgb(0xa8_8a_f5),
        Game::Outbreak => rgb(0xe8_a8_48),
        Game::Quarantine => rgb(0xe0_64_78),
    }
}
