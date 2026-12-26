//! Not the game's: a texture drawn in other colours, or as another of its
//! file (docs/port/rules.md, the `Draw` hook's `Picture`).

use std::collections::BTreeMap;
use std::sync::Arc;

/// The textures drawn otherwise, by what their pictures are called
/// ([`crate::picture_name`]).
pub type Paints = Arc<BTreeMap<String, Paint>>;

/// How a texture is drawn otherwise. The default is as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paint {
    /// As this other one of its file, if that has its size.
    pub instead: Option<String>,
    /// Its colours' hue turned by so many degrees: red by 120 is green.
    pub hue: i32,
    /// Their saturation and lightness, in per cent of what they are.
    pub saturation: u32,
    pub light: u32,
    /// Only where it plainly differs from this other one of its file: a
    /// coat, where that has the same person in another.
    pub unlike: Option<String>,
    /// Only colours whose hue lies from the first of these to the second,
    /// up the wheel and round it: 330 to 30 are the reds. Greys have none.
    pub hues: Option<[i32; 2]>,
}

impl Default for Paint {
    fn default() -> Paint {
        Paint { instead: None, hue: 0, saturation: 100, light: 100, unlike: None, hues: None }
    }
}

/// From how much of the brighter's strongest channel two texels differ, and
/// where they are wholly unlike. Kite's two faces, each drawn by hand, differ
/// by less all over but for the cap.
const UNLIKE: [f32; 2] = [0.3, 0.45];
/// The least a channel counts as in that, so that near black is alike.
const DARK: u8 = 48;

/// 0 for texels that are alike to 1 for those that are not.
fn unlike(a: &[u8; 4], b: &[u8; 4]) -> f32 {
    let far = (0..3).map(|k| a[k].abs_diff(b[k])).max().unwrap_or(0);
    let most = a[..3].iter().chain(&b[..3]).copied().max().unwrap_or(0).max(DARK);
    ((f32::from(far) / f32::from(most) - UNLIKE[0]) / (UNLIKE[1] - UNLIKE[0])).clamp(0.0, 1.0)
}

impl Paint {
    /// Whether it changes the colours at all.
    pub fn recolours(&self) -> bool {
        self.hue.rem_euclid(360) != 0 || self.saturation != 100 || self.light != 100
    }

    /// The RGBA8 texels `rgba` painted, those of [`Paint::hues`], all of them
    /// or where they are unlike `other`'s. Their alpha stays.
    pub fn over(&self, rgba: &mut [u8], other: Option<&[u8]>) {
        if !self.recolours() {
            return;
        }
        let others = other.map(|o| o.as_chunks::<4>().0);
        for (i, t) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let much = others.map_or(1.0, |o| o.get(i).map_or(0.0, |o| unlike(t, o)));
            let own = Hsl::of([t[0], t[1], t[2]]);
            if much > 0.0 && self.hues.is_none_or(|hues| own.is_within(hues)) {
                let new = self.colour(own);
                for (c, n) in t.iter_mut().zip(new) {
                    *c = (f32::from(*c) + (n - f32::from(*c)) * much).round() as u8;
                }
            }
        }
    }

    /// One colour painted, its channels 0 to 255.
    fn colour(&self, own: Hsl) -> [f32; 3] {
        let hue = (own.hue + self.hue as f32 / 60.0).rem_euclid(6.0);
        let saturation = (own.saturation * self.saturation as f32 / 100.0).min(1.0);
        let light = (own.light * self.light as f32 / 100.0).min(1.0);
        let spread = saturation * (1.0 - (2.0 * light - 1.0).abs());
        // Each channel's own place on the wheel: red 0, green 2, blue 4.
        [0.0, 2.0, 4.0].map(|at| {
            let far = (hue - at + 3.0).rem_euclid(6.0) - 3.0;
            let part = (2.0 - far.abs()).clamp(0.0, 1.0);
            ((light + spread * (part - 0.5)) * 255.0).clamp(0.0, 255.0)
        })
    }
}

/// A colour by its hue, 0 to 6 round the wheel, its saturation and its
/// lightness, 0 to 1.
#[derive(Clone, Copy)]
struct Hsl {
    hue: f32,
    saturation: f32,
    light: f32,
}

impl Hsl {
    fn of(rgb: [u8; 3]) -> Hsl {
        let [r, g, b] = rgb.map(|c| f32::from(c) / 255.0);
        let (most, least) = (r.max(g).max(b), r.min(g).min(b));
        let (light, spread) = ((most + least) / 2.0, most - least);
        if spread <= 0.0 {
            return Hsl { hue: 0.0, saturation: 0.0, light };
        }
        let hue = match most {
            m if m == r => (g - b) / spread,
            m if m == g => (b - r) / spread + 2.0,
            _ => (r - g) / spread + 4.0,
        };
        let saturation = spread / (1.0 - (2.0 * light - 1.0).abs()).max(spread);
        Hsl { hue: hue.rem_euclid(6.0), saturation, light }
    }

    /// Whether its hue lies in the degrees `from` up to `to`.
    fn is_within(self, [from, to]: [i32; 2]) -> bool {
        let up = |degrees: f32| (degrees - from as f32).rem_euclid(360.0);
        self.saturation > 0.0 && up(self.hue * 60.0) <= up(to as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [200, 40, 40, 255];
    const SKIN: [u8; 4] = [250, 200, 160, 255];

    fn painted(p: &Paint, texels: &[[u8; 4]], other: Option<&[[u8; 4]]>) -> Vec<[u8; 4]> {
        let mut rgba = texels.concat();
        p.over(&mut rgba, other.map(<[_]>::concat).as_deref());
        rgba.as_chunks().0.to_vec()
    }

    #[test]
    fn the_hue_goes_round_the_wheel() {
        let by = |hue| painted(&Paint { hue, ..Paint::default() }, &[RED], None)[0];
        assert_eq!([by(0), by(360)], [RED; 2]);
        assert_eq!([by(120), by(-240)], [[40, 200, 40, 255]; 2]);
        assert_eq!(by(240), [40, 40, 200, 255]);
        assert_eq!(by(60), [200, 200, 40, 255]);
    }

    #[test]
    fn saturation_and_light_are_shares_of_its_own() {
        let grey = Paint { saturation: 0, ..Paint::default() };
        assert_eq!(painted(&grey, &[RED], None), [[120, 120, 120, 255]]);
        let dark = Paint { light: 50, ..Paint::default() };
        assert_eq!(painted(&dark, &[RED, [0, 0, 0, 7]], None), [[100, 20, 20, 255], [0, 0, 0, 7]]);
    }

    /// The coat, which the other picture has in green, and not the face, nor
    /// a shade that is a little off.
    #[test]
    fn only_what_the_other_picture_has_otherwise() {
        let p = Paint { hue: 240, ..Paint::default() };
        let off = [SKIN[0] - 20, SKIN[1] - 12, SKIN[2] + 9, 255];
        let got = painted(&p, &[RED, SKIN, SKIN], Some(&[[60, 80, 50, 255], SKIN, off]));
        assert_eq!(got, [[40, 40, 200, 255], SKIN, SKIN]);
    }

    /// The reds, which lie on both sides of 0, and neither skin nor grey.
    #[test]
    fn only_the_hues_asked_for() {
        let p = Paint { hue: 240, hues: Some([330, 20]), ..Paint::default() };
        let (grey, pink) = ([90, 90, 90, 255], [200, 40, 60, 255]);
        let got = painted(&p, &[RED, pink, SKIN, grey], None);
        assert_eq!((got[0], &got[2..]), ([40, 40, 200, 255], &[SKIN, grey][..]));
        assert!(got[1][2] == 200 && got[1][0] < 70, "{:?}", got[1]);
        let others = Paint { hues: Some([20, 330]), ..p };
        assert_eq!(painted(&others, &[RED, pink], None), [RED, pink]);
    }
}
