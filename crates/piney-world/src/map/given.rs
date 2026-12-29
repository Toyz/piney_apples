//! Not the game's: the map a rule has for a Root Town
//! (docs/port/town-maps.md), in the look of the towns' own ([`super::town`]):
//! a mod's picture under the arrow, the shades and the signs of the disc.

use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::names;
use piney_data::volume::Volume;
use piney_desktop::draw::view::LayerView;
use piney_desktop::event::message::WindowTexture;
use piney_render::TexRef;
use piney_rules::town_map::{Known, Shows, Side, TownMap};

use super::sprite::{FLIP, MIRROR, Out, Place, Send, Spr};
use super::town::{ARROW, ICONS, Input, MAP, MARKS};
use super::{FONT_LAYER, MAP_LAYER, pulse};
use crate::ee::{self, F, k};

/// The shades' sprite; the signs' own pictures follow, a sprite each.
const SHADE: u8 = 4;
const OWN: u8 = 5;

/// Where the towns' own maps are on the screen, 36 down but on Japan's first
/// disc, and how many of their rows are seen.
const LEFT: f32 = 340.0;
const VIEW: f32 = TownMap::VIEW as f32;
/// A balloon and what is in it, as large as on the disc's sheet.
const BALLOON: [f32; 2] = [54.0, 59.0];
const ICON: [i32; 2] = [25, 24];
/// How far one may hang out under the map.
const OVER: f32 = 20.0;

/// A map as it is drawn, frame by frame.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct GivenMap {
    /// What the rule has asked for.
    pub plan: TownMap,
    top: f32,
    pulse: F,
    signs: Vec<Hung>,
    /// Where each sprite draws; None for one the disc has no texture of.
    places: Vec<Option<Place>>,
}

/// A sign as it was last drawn.
#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
struct Hung {
    /// How much of it is seen, 0 to 128.
    alpha: i32,
    /// Where its balloon stood on the screen.
    at: Option<[f32; 2]>,
}

/// The rows of the disc's sheet a sign's picture has.
fn row(known: Known) -> i32 {
    match known {
        Known::Weapons => 0,
        Known::Haven => 24,
        Known::Items => 48,
        Known::Magic => 72,
        Known::Recorder => 96,
        Known::Gate => 120,
    }
}

impl GivenMap {
    /// `plan` with what the disc has for it: Mac Anu's sheet, which every
    /// volume has, and the arrow of all the maps.
    pub fn open(archive: &Arc<Archive>, volume: Volume, plan: TownMap) -> GivenMap {
        let of_the_disc = |file: &str, name: &str| {
            let found = WindowTexture::read_named(archive, file, name);
            if found.is_none() {
                tracing::warn!("a rule's map: no {file}::{name}");
            }
            found
        };
        let sheet = of_the_disc("town01", names::TEX_SR1MAP1);
        let arrow = of_the_disc("xallow0", names::TEX_XALLOW0);
        let top = if volume.first() { 48.0 } else { 36.0 };
        let on_map = LayerView::frame(LEFT, top, VIEW, VIEW, 1.0, 1.0);
        let place = |layer, view, t: &WindowTexture| Place { layer, view, tex: t.tex.clone(), tex_h: t.tex_h };
        let over = |t: &Option<WindowTexture>| t.as_ref().map(|t| place(FONT_LAYER, LayerView::default_layer(), t));
        let on_it = |t: &Option<WindowTexture>| t.as_ref().map(|t| place(MAP_LAYER, on_map, t));
        let own = |layer, view, name: &str, [w, h]: [i32; 2]| {
            Some(Place {
                layer,
                view,
                tex: TexRef::Picture { name: name.into(), width: w as u16, height: h as u16 },
                tex_h: h,
            })
        };
        // In the order of the sprites' numbers.
        let mut places = vec![
            own(MAP_LAYER, on_map, &plan.picture, [TownMap::WIDE, plan.height]),
            over(&sheet),
            on_it(&arrow),
            over(&sheet),
            on_it(&sheet),
        ];
        places.extend(plan.signs.iter().map(|s| match &s.shows {
            Shows::Games(_) => over(&sheet),
            Shows::Own(name) => own(FONT_LAYER, LayerView::default_layer(), name, ICON),
        }));
        let signs = vec![Hung { alpha: 128, at: None }; plan.signs.len()];
        GivenMap { plan, top, pulse: 0, signs, places }
    }

    /// Where sprite `spr` draws.
    pub fn place(&self, spr: u8) -> Option<&Place> {
        self.places.get(usize::from(spr))?.as_ref()
    }

    /// One frame: what it sends, in the order the towns' do, what is over the
    /// others first.
    pub fn draw(&mut self, inp: &Input) -> Vec<Out> {
        if inp.mode == 1 {
            return Vec::new();
        }
        let alpha = pulse(&mut self.pulse);
        let rows = self.plan.height as f32;
        let [x, y] = self.plan.on_it([ee::f(inp.pos[0]), ee::f(inp.pos[1])]);
        // He is in the middle of what is seen, but at the map's ends.
        let above = (y - VIEW / 2.0).clamp(0.0, rows - VIEW);
        let down = y - above;
        let above = above as i32;

        let mut arrow = self.sprite(ARROW, inp);
        arrow.cell(0, 0, 16, 16, k(16.0), k(16.0));
        (arrow.dx, arrow.dy) = (k(x), k(down));
        (arrow.cx, arrow.cy, arrow.rot) = (k(-8.0), k(-10.0), inp.dirc[2]);
        arrow.set_alpha(alpha);
        arrow.make_packet_s(0, 1);

        // Darker at an edge past which the map goes on.
        let mut shade = self.sprite(SHADE, inp);
        let below = self.plan.height - TownMap::VIEW - above;
        for (at, turned, left) in [(12.0, -1.0, above), (148.0, 1.0, below)] {
            shade.cell(2240, 0, 24, 140, k(24.0), k(140.0));
            (shade.dx, shade.dy) = (k(71.0), k(at));
            (shade.cx, shade.cy) = (k(-12.0), k(-70.0));
            shade.rot = k(turned * std::f32::consts::FRAC_PI_2);
            shade.set_alpha((left * 128 / 10).min(128));
            shade.make_packet_s(0, 1);
        }

        let mut map = self.sprite(MAP, inp);
        map.cell(0, above << 4, TownMap::WIDE, TownMap::VIEW, k(TownMap::WIDE as f32), k(VIEW));
        map.make_packet(0, 1);

        let mut out = arrow.send();
        out.extend(shade.send());
        out.extend(map.send());
        match &inp.race {
            Some(racers) => out.extend(racers.iter().zip(0..).filter_map(|(r, i)| self.racer(inp, above, (*r)?, i))),
            None => {
                let him = [LEFT + x, self.top + down];
                let mut signs: Vec<Send> = Vec::new();
                for i in 0..self.signs.len() {
                    signs.extend(self.sign(inp, above, him, i));
                }
                out.extend(signs.into_iter().rev());
            }
        }
        out.into_iter().filter(|s| !s.packets.is_empty()).map(Out::Send).collect()
    }

    fn sprite(&self, id: u8, inp: &Input) -> Spr {
        let mut s = Spr::mask(id, 2, 2);
        s.transp = inp.alpha;
        s
    }

    /// Sign `i`, its balloon and what is in it: it comes and goes as its place
    /// does, and is faint while the arrow, `him`, is under it.
    fn sign(&mut self, inp: &Input, above: i32, him: [f32; 2], i: usize) -> Vec<Send> {
        let sign = &self.plan.signs[i];
        let [x, y] = self.plan.on_it(sign.at.map(|n| n as f32)).map(f32::trunc);
        let y = y - above as f32;
        // Its tail is at the left of its foot: one to the left is turned round,
        // and one below its place upside down.
        let left = sign.side.map_or(x <= TownMap::WIDE as f32 / 2.0, |side| side == Side::Left);
        let hung = &mut self.signs[i];
        let mut alpha = hung.alpha;
        // One below its place waits until most of it is on the map.
        let lowest = if sign.below { VIEW + OVER - BALLOON[1] } else { VIEW };
        if y > 0.0 && y < lowest {
            let dx = if left { x + 6.0 - BALLOON[0] } else { x };
            let dy = if sign.below { y } else { y - BALLOON[1] };
            let at = [LEFT + dx, self.top + dy];
            // As Fort Ouph's are.
            let under = |n: usize, [from, to]: [f32; 2]| (at[n] + from..=at[n] + to).contains(&him[n]);
            if under(0, [8.0, 46.0]) && under(1, [10.0, 45.0]) {
                alpha = 64;
            }
            *hung = Hung { alpha: (hung.alpha + 4).min(128), at: Some(at) };
        } else {
            // It goes where it last stood.
            hung.alpha = if hung.at.is_some() { (hung.alpha - 4).max(0) } else { 0 };
        }
        let (Some([dx, dy]), 1..) = (hung.at, alpha) else { return Vec::new() };

        let mut balloon = self.sprite(ICONS, inp);
        balloon.cell(2624, 0, 54, 59, k(BALLOON[0]), k(BALLOON[1]));
        (balloon.dx, balloon.dy) = (k(dx), k(dy));
        balloon.ctrl = if left { MIRROR } else { 0 } | if sign.below { FLIP } else { 0 };
        balloon.set_alpha(alpha);
        balloon.make_packet(0, 1);

        let mut icon = self.sprite(OWN + i as u8, inp);
        let [w, h] = ICON;
        let (u, v) = match sign.shows {
            Shows::Games(known) => (3696, row(known) << 4),
            Shows::Own(_) => (0, 0),
        };
        icon.cell(u, v, w, h, k(w as f32), k(h as f32));
        (icon.dx, icon.dy) = (k(dx + 15.0), k(dy + if sign.below { 20.0 } else { 14.0 }));
        icon.set_alpha(alpha);
        icon.make_packet(0, 1);
        vec![balloon.send_main(), icon.send_main()]
    }

    /// Rider `i` of the Flag Race: his flag, its foot where he is.
    fn racer(&self, inp: &Input, above: i32, r: super::town::Racer, i: i32) -> Option<Send> {
        let [x, y] = self.plan.on_it([ee::f(r.pos[0]), ee::f(r.pos[1])]);
        let y = y - above as f32;
        let mut flag = self.sprite(MARKS, inp);
        flag.cell(3712, (24 * i + 144) << 4, 24, 24, k(24.0), k(24.0));
        (flag.dx, flag.dy) = (k(LEFT + x - 4.0), k(self.top + y - 22.0));
        flag.set_alpha((128.0 * ee::f(r.fade)) as i32);
        flag.make_packet(0, 1);
        (y > 0.0 && y < VIEW).then(|| flag.send_main())
    }
}

#[cfg(test)]
mod tests {
    use piney_rules::town_map::Sign;

    use super::super::sprite::Packet;
    use super::super::town::Racer;
    use super::*;
    use crate::ee::ONE;

    /// A texel to a hundred units, the town's middle in the picture's.
    fn map(signs: &[(i32, i32, bool)]) -> GivenMap {
        let sign = |&(x, y, below)| Sign { at: [x, y], shows: Shows::Games(Known::Magic), below, side: None };
        let signs: Vec<_> = signs.iter().map(sign).collect();
        let hung = vec![Hung { alpha: 128, at: None }; signs.len()];
        let plan = TownMap { picture: "p".into(), height: 256, scale: 1000, middle: [70, 128], signs };
        GivenMap { plan, top: 36.0, pulse: 0, signs: hung, places: Vec::new() }
    }

    fn at(x: f32, y: f32) -> Input {
        Input { mode: 0, alpha: ONE, pos: [k(x), k(y), 0, ONE], dirc: [0; 4], race: None }
    }

    /// The cells sprite `spr` sends in a frame.
    fn sent(m: &mut GivenMap, inp: &Input, spr: u8) -> Vec<Packet> {
        let of = |o| match o {
            Out::Send(s) if s.spr == spr => s.packets,
            _ => Vec::new(),
        };
        m.draw(inp).into_iter().flat_map(of).collect()
    }

    /// He stays in the middle of what is seen, but at the picture's ends.
    #[test]
    fn it_goes_up_and_down_under_the_arrow() {
        let mut m = map(&[]);
        for (y, row, stands) in [(0.0, 48, 80.0), (3000.0, 18, 80.0), (9000.0, 0, 38.0), (-9000.0, 96, 122.0)] {
            assert_eq!(sent(&mut m, &at(500.0, y), MAP)[0].wv, row << 4, "{y}");
            let arrow = sent(&mut m, &at(500.0, y), ARROW)[0];
            assert_eq!((arrow.dx, arrow.dy), (k(75.0), k(stands)), "{y}");
        }
        let shades = |m: &mut GivenMap, y| sent(m, &at(0.0, y), SHADE).iter().map(|p| p.rgba[3]).collect::<Vec<_>>();
        assert_eq!(shades(&mut m, 0.0), [128, 128]);
        assert_eq!(shades(&mut m, 9000.0), [0, 128], "nothing above");
        assert_eq!(shades(&mut m, -4300.0), [128, 64], "five rows more below");
        assert_eq!(m.draw(&Input { mode: 1, ..at(0.0, 0.0) }), [], "the map button");
    }

    /// A sign hangs to its side of the place, over or under it, and goes where
    /// it last stood once the place is off the map.
    #[test]
    fn signs_come_and_go_with_their_places() {
        let mut m = map(&[(-2000, 0, false), (2000, 0, true)]);
        let place = |p: &Packet| [p.dx, p.dy].map(f32::from_bits);
        let hung = |m: &mut GivenMap, y| sent(m, &at(0.0, y), ICONS);
        let near = hung(&mut m, 0.0);
        // The last is sent first, to lie over the others.
        assert_eq!(near.iter().map(place).collect::<Vec<_>>(), [[430.0, 116.0], [342.0, 57.0]]);
        assert_eq!(near.iter().map(|p| p.ctrl).collect::<Vec<_>>(), [FLIP, MIRROR]);
        let inside = sent(&mut m, &at(0.0, 0.0), OWN + 1)[0];
        assert_eq!((place(&inside), inside.wu, inside.wv), ([445.0, 136.0], 231 << 4, 72 << 4));

        // North, where the place is still seen and the lower sign would hang out.
        let north = hung(&mut m, 4800.0);
        assert_eq!(north.iter().map(|p| (place(p)[1], p.rgba[3])).collect::<Vec<_>>(), [(116.0, 128), (105.0, 128)]);
        assert_eq!(hung(&mut m, 4800.0)[0].rgba[3], 124);
        (0..31).for_each(|_| drop(hung(&mut m, 4800.0)));
        assert_eq!(hung(&mut m, 4800.0).len(), 1, "it has gone");
        assert_eq!(hung(&mut m, 0.0).len(), 1);
        assert_eq!(hung(&mut m, 0.0)[0].rgba[3], 4, "and comes again");

        // The arrow under one.
        assert_eq!(hung(&mut map(&[(-2000, 0, false)]), 3000.0)[0].rgba[3], 128);
        let under = sent(&mut map(&[(-2000, 0, false)]), &at(-4000.0, 3000.0), ICONS)[0];
        assert_eq!(under.rgba[3], 64);
    }

    /// While the Flag Race runs, its riders in the place of the signs.
    #[test]
    fn a_race_has_its_flags() {
        let mut m = map(&[(0, 0, false)]);
        let rider = |y: f32| Some(Racer { pos: [k(1000.0), k(y), 0, ONE], fade: k(0.5) });
        let race = Some([rider(1000.0), None, rider(9900.0)]);
        let inp = Input { race, ..at(0.0, 0.0) };
        assert_eq!(sent(&mut m, &inp, ICONS), []);
        let flags = sent(&mut m, &inp, MARKS);
        assert_eq!(flags.len(), 1, "the third is off the map");
        assert_eq!([flags[0].dx, flags[0].dy, 64], [k(416.0), k(84.0), flags[0].rgba[3].into()]);
    }
}
