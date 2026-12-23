//! The menus' cursor (`ccMenuWindow::DispSelectCursol`, main 0x001b7910).

use piney_data::volume::Volume;

/// What a bar the cursor has left loses in a frame: an eighth of its alpha,
/// at least 4. Japan's Vol. 1 lets it go down to 1, a longer tail.
pub fn bar_fade(volume: Volume, alpha: i16, frame_rate: u32) -> i16 {
    let least = if volume == Volume::InfJp { 1 } else { 4 };
    (alpha / 8 / (3 - frame_rate as i16)).max(least)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_volume_fades_longer() {
        assert_eq!([Volume::Inf, Volume::MutJp, Volume::InfJp].map(|v| bar_fade(v, 40, 1)), [4, 4, 2]);
        assert_eq!([Volume::Inf, Volume::InfJp].map(|v| bar_fade(v, 128, 2)), [16, 16]);
    }
}
