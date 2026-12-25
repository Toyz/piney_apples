//! A Root Town's map. Mac Anu's is `ROOTTOWN01::DrawMap` (gcmn 0x00422d00,
//! through the vtable at 0x00375f90 +0x1c from `ROOTTOWN01::Draw`), with the
//! three sprites the constructor (0x00421470) makes: the map scrolled under
//! the arrow, the arrow turned by the player's heading, and the signs fading
//! in and out. Dun Loireag's `DrawMap` (0x00425760) puts the arrow in screen
//! pixels and dims a sign under it. From Mutation on, every town but Mac
//! Anu draws on two layers of its own and shows the flag race's racers;
//! Fort Ouph's and Net Slum's (`ROOTTOWN04`, `05`) differ in their offsets,
//! arrow, racers and dimming (docs/engine/map.md).

use std::sync::Arc;

use piney_data::archive::Archive;
use piney_data::names;
use piney_data::volume::Volume;
use piney_desktop::draw::view::LayerView;
use piney_desktop::event::message::WindowTexture;
use piney_desktop::{Signs, TownSigns};

use super::sprite::{FLIP, MIRROR, Out, Place, Spr};
use super::{FONT_LAYER, MAP_LAYER, pulse};
use crate::ee::{self, F, V4, k};

/// The map sprites' ids.
pub const MAP: u8 = 0;
pub const ICONS: u8 = 1;
pub const ARROW: u8 = 2;
/// From Mutation on: the flag race's racers.
pub const MARKS: u8 = 3;

/// The layers of a later volume's Dun Loireag and Carmina Gade (`+0x1b4`,
/// `+0x1b8`).
pub const OWN_MAP_LAYER: i16 = 40;
pub const MARK_LAYER: i16 = 45;

/// A flag race's racer as the town map reads it: its `pos` (+0x40) and
/// its fade (+0x1ec, 0 to 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Racer {
    pub pos: V4,
    pub fade: F,
}

/// gcmn.prg's sign tables, one a town class, each `ICONPOS[6]` (a sign's
/// place, its label's cell, where its balloon and label were last drawn,
/// -1 never, and its fade). Only the class's `DrawMap` reads or writes
/// one; the five are alike on every volume (INF gcmn 0x005d4ad0,
/// 0x005d4e90, 0x005d52c0, 0x005d5570, 0x005d57c0). Their slots in
/// `GcmnData::town_signs` are in this order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SignTable {
    Rt01,
    Rt02,
    Rt03,
    Rt04,
    Rt05,
}

impl SignTable {
    /// Its symbol, as the build's `town_icons` names it.
    pub const fn name(self) -> &'static str {
        match self {
            SignTable::Rt01 => "RT01ICONPOS",
            SignTable::Rt02 => "RT02ICONPOS",
            SignTable::Rt03 => "RT03ICONPOS",
            SignTable::Rt04 => "RT04ICONPOS",
            SignTable::Rt05 => "RT05ICONPOS",
        }
    }

    /// Its slot in `GcmnData::town_signs`.
    pub const fn slot(self) -> usize {
        self as usize
    }
}

/// What `DrawMap` reads of the world.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Input {
    /// `WORLD_MAN.townMapMode` (+0x128): 0 on, 1 off.
    pub mode: i32,
    /// `WORLD_MAN.mapAlpha` (+0x148).
    pub alpha: F,
    /// The player's `pos` (+0x40) and `dirc` (+0x60).
    pub pos: V4,
    pub dirc: V4,
    /// From Mutation on, while the flag race runs in the town: its three
    /// racers (`0x00774a90`), each while there is one.
    pub race: Option<[Option<Racer>; 3]>,
}

/// Where a town's arrow draws: Mac Anu's at (68, 84) on the map's view;
/// Dun Loireag's, off its own layers (Infection's), in screen pixels; the
/// others' at their base, 14 up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum ArrowPlace {
    Map,
    ScreenOffOwnLayers,
    Base,
}

/// Where a racer's mark draws beside its place on the map: 12 up (Dun
/// Loireag, Carmina Gade), 12 down (Fort Ouph), level (Net Slum).
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MarkY {
    Up,
    Down,
    Level,
}

/// Whether the balloon sprite centres on (-27, -29) and its sign turns:
/// always (Carmina Gade), outside the flag race (Fort Ouph, Net Slum), or
/// never.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Balloons {
    Always,
    OutsideRace,
    Never,
}

/// What a town's `DrawMap` and its constructor's map part are made of
/// (`crate::town::TownDef::minimap`): each class's own numbers.
#[derive(Clone, Copy, Debug)]
pub struct MinimapDef {
    /// The class's signs and the map's texture in the town's file.
    pub signs: SignTable,
    pub tex: piney_data::keyed::Name,
    /// stepw, steph: the constructor's (+0x88, +0x8c).
    pub step: (F, F),
    /// From Mutation on its own layers and the flag race's racers (all
    /// but Mac Anu); `later_only`, a class the port takes from the later
    /// volumes, on its own layers on any disc (2-4).
    pub race: bool,
    pub later_only: bool,
    /// Where the map lies in its texture (texels), for the player and for
    /// the racers.
    pub offset: (i32, i32),
    pub racer_offset: (i32, i32),
    /// The racers' marks' `ccMask` and their place: x beside the map's,
    /// and up or down.
    pub mark_mask: (usize, usize),
    pub mark_x: F,
    pub mark_y: MarkY,
    /// The arrow's base and where it draws.
    pub arrow_base: (F, F),
    pub arrow: ArrowPlace,
    /// The sign drawn turned (Carmina Gade's 3), whether a sign shows only
    /// within the map's 160 rows (Net Slum), and the balloons.
    pub odd_sign: Option<usize>,
    pub sign_window: bool,
    pub balloons: Balloons,
    /// The box about a sign within which the arrow's point dims it: x
    /// from, x to, y from, y to.
    pub dim: Option<[i32; 4]>,
    /// The signs hold their fade while the race runs (Fort Ouph).
    pub hold_fade: bool,
    /// The class's arrow pulse (`r$1560`, `r$1488`, ..): its town's in
    /// the executable's statics ([`piney_desktop::Pulses::towns`]).
    pub pulse: usize,
}

/// A town's map as its `ROOTTOWN` class keeps it.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TownMap {
    /// The class's `DrawMap`.
    #[serde(with = "piney_data::keyed::fixed")]
    pub def: &'static MinimapDef,
    /// Mutation's and the later volumes' `DrawMap` (Infection's otherwise).
    pub later: bool,
    /// map[0] - map[3]; map[3] only from Mutation on, outside Mac Anu.
    pub spr: [Spr; 4],
    /// Its sign table as GCMN.PRG's file holds it: the signs until the
    /// first draw after a load. The draws write the live table, kept from
    /// visit to visit in `GcmnData::town_signs` ([`TownMap::draw`]).
    pub image: Signs,
    pub mapw: i32,
    pub maph: i32,
    pub stepw: F,
    pub steph: F,
    /// The map view's top on the screen: 36, on Japan's first disc 48.
    view_top: F,
    places: Vec<Place>,
}

impl TownMap {
    /// The constructor's map part of `def` in the file `stem` (the crisis
    /// one in crisis), its sign table as the volume holds it.
    pub fn open(
        archive: &Arc<Archive>,
        volume: Volume,
        def: &'static MinimapDef,
        stem: &str,
    ) -> piney_data::Result<TownMap> {
        let later = volume.after_inf();
        let (signs, tex_name, (stepw, steph)) = (def.signs.name(), def.tex, def.step);
        // Infection's Dun Loireag puts its arrow on the font layer; a later
        // volume's puts its map and racers on layers of the class's own, as
        // do the towns the port takes from the later volumes (2-4) on any
        // disc.
        let own = (later && def.race) || def.later_only;
        let (map_layer, arrow_layer) = match (own, def.arrow) {
            (true, _) => (OWN_MAP_LAYER, MAP_LAYER),
            (false, ArrowPlace::ScreenOffOwnLayers) => (MAP_LAYER, FONT_LAYER),
            _ => (MAP_LAYER, MAP_LAYER),
        };
        let image = piney_data::tables::world::of(volume)
            .town_icons
            .iter()
            .find(|b| b.name == signs)
            .and_then(|b| Signs::try_from(b.rows).ok())
            .ok_or_else(|| piney_data::Error::NotFound(signs.into()))?;
        let tex = |file: &str, name: &str| {
            WindowTexture::read_named(archive, file, name)
                .ok_or_else(|| piney_data::Error::NotFound(format!("{file}::{name}")))
        };
        let map = tex(stem, tex_name)?;
        let arrow = tex("xallow0", names::TEX_XALLOW0)?;
        let view_top = if volume.first() { 48.0 } else { 36.0 };
        let view = LayerView::frame(340.0, view_top, 160.0, 160.0, 1.0, 1.0);
        let arrow_view = if arrow_layer == MAP_LAYER { view } else { LayerView::default_layer() };
        let mut places = vec![
            Place { layer: map_layer, view, tex: map.tex.clone(), tex_h: map.tex_h },
            Place { layer: FONT_LAYER, view: LayerView::default_layer(), tex: map.tex.clone(), tex_h: map.tex_h },
            Place { layer: arrow_layer, view: arrow_view, tex: arrow.tex, tex_h: arrow.tex_h },
        ];
        if own {
            places.push(Place { layer: MARK_LAYER, view: LayerView::default_layer(), tex: map.tex, tex_h: map.tex_h });
        }
        Ok(TownMap {
            def,
            later,
            spr: [
                Spr::mask(MAP, 128, 32),
                Spr::mask(ICONS, 128, 32),
                Spr::mask(ARROW, 6, 6),
                Spr::mask(MARKS, def.mark_mask.0, def.mark_mask.1),
            ],
            image,
            mapw: 140,
            maph: 256,
            stepw,
            steph,
            view_top: k(view_top),
            places,
        })
    }

    /// Where sprite `spr` draws.
    pub fn place(&self, spr: u8) -> Option<&Place> {
        self.places.get(spr as usize)
    }

    /// The class's signs as `kept` (`GcmnData::town_signs`) holds them.
    pub fn signs(&self, kept: &TownSigns) -> Signs {
        kept[self.def.signs.slot()].unwrap_or(self.image)
    }

    /// `ROOTTOWN01::DrawMap` (or `ROOTTOWN02`'s, `ROOTTOWN03`'s) for one
    /// frame, its pulse `r` (the class's static, [`MinimapDef::pulse`])
    /// and its signs drawn in `kept`, where they last from GCMN.PRG's load
    /// to the next: what it sent, in order.
    pub fn draw(&mut self, inp: &Input, r: &mut F, kept: &mut TownSigns) -> Vec<Out> {
        let mut addy = 0;
        let mut cy = (self.maph - 160) / 2;
        if inp.mode == 1 {
            return Vec::new();
        }
        let alpha = pulse(r);
        if cy < 0 {
            cy = 0;
        }
        for s in &mut self.spr {
            s.transp = inp.alpha;
        }
        let def = self.def;
        let own = self.later && def.race;
        let view_top = self.view_top;
        // Carmina Gade's map lies (16, 46) texels into its texture, for the
        // player and the racers; Fort Ouph's 16 down, for the player.
        let (ox, oy) = def.racer_offset;
        let dirc = inp.dirc;
        let pos = inp.pos;
        let mut x = ee::mul(ee::div(pos[0], k(100.0)), self.stepw);
        let mut y = ee::mul(ee::div(ee::mul(k(-1.0), pos[1]), k(100.0)), self.steph);
        if def.offset.0 != 0 {
            x = ee::add(x, ee::from_int(def.offset.0));
        }
        if def.offset.1 != 0 {
            y = ee::add(y, ee::from_int(def.offset.1));
        }
        if cy != 0 {
            addy = ee::to_int(y);
            if cy < addy {
                addy = cy;
                y = ee::sub(y, ee::from_int(cy));
            } else if addy < -cy {
                addy = -cy;
                y = ee::add(y, ee::from_int(cy));
            } else {
                y = 0;
            }
        }
        let top = cy + addy;
        let (fcy, faddy) = (ee::from_int(cy), ee::from_int(addy));
        let [map, icons, arrow, marks] = &mut self.spr;
        // The map: 140 x 160 texels from row cy + addy.
        map.sx = k(140.0);
        map.sy = k(160.0);
        map.su = 140;
        map.sv = 160;
        map.wu = 0;
        map.wv = top << 4;
        map.wi = 1;
        map.dx = 0;
        map.dy = 0;
        map.cx = 0;
        map.cy = 0;
        map.set_alpha(128);
        map.make_packet(0, 1);
        // The flag race's racers, where they are inside the map's view.
        let race = own && inp.race.is_some();
        if own {
            marks.cx = 0;
            marks.cy = 0;
        }
        for (i, r) in inp.race.iter().flatten().enumerate().filter(|_| own) {
            let Some(r) = r else { continue };
            let px = ee::to_int(ee::mul(ee::from_int(ee::to_int(ee::div(r.pos[0], k(100.0)))), self.stepw)) + ox;
            let ry = ee::from_int(ee::to_int(ee::mul(k(-1.0), r.pos[1])));
            let py = ee::to_int(ee::mul(ee::from_int(ee::to_int(ee::div(ry, k(100.0)))), self.steph)) + oy;
            let at = ee::add(k(80.0), ee::add(k(36.0), ee::from_int(py)));
            let fy = ee::add(k(24.0), ee::sub(ee::sub(at, fcy), faddy));
            if ee::le(fy, k(36.0)) || !ee::lt(fy, k(196.0)) {
                continue;
            }
            marks.cell(3712, (24 * i as i32 + 144) << 4, 24, 24, k(24.0), k(24.0));
            let my = match def.mark_y {
                MarkY::Up => ee::sub(fy, k(12.0)),
                MarkY::Down => ee::add(k(12.0), fy),
                MarkY::Level => fy,
            };
            let mx = def.mark_x;
            marks.dx = ee::add(mx, ee::sub(ee::add(k(420.0), ee::from_int(px)), k(24.0)));
            marks.dy = my;
            marks.set_alpha(ee::to_int(ee::mul(k(128.0), r.fade)));
            // Faded within 11 pixels of the view's top and bottom.
            let near = ee::to_int(ee::sub(fy, k(36.0)));
            if near < 11 {
                marks.set_alpha(ee::to_int(ee::mul(ee::from_int(12 * near), r.fade)));
            }
            let near = ee::to_int(ee::sub(k(172.0), fy)).max(0);
            if near < 11 {
                marks.set_alpha(ee::to_int(ee::mul(ee::from_int(12 * near), r.fade)));
            }
            marks.make_packet(0, 1);
            marks.ctrl &= !MIRROR;
        }
        // The arrow: on the map's own view, except Infection's Dun
        // Loireag's in screen pixels; its point in screen pixels (Dun
        // Loireag's, Fort Ouph's and Net Slum's dim a sign under it).
        let (base_x, base_y) = def.arrow_base;
        arrow.cell(0, 0, 16, 16, k(16.0), k(16.0));
        match (def.arrow, own) {
            (ArrowPlace::ScreenOffOwnLayers, false) => {
                arrow.dx = ee::add(k(68.0), ee::add(k(340.0), x));
                arrow.dy = ee::sub(ee::add(ee::add(k(80.0), view_top), y), k(14.0));
            }
            (ArrowPlace::Map, _) => {
                arrow.dx = ee::add(k(68.0), x);
                arrow.dy = ee::add(k(4.0), ee::add(k(80.0), y));
            }
            _ => {
                arrow.dx = ee::add(base_x, x);
                arrow.dy = ee::sub(ee::add(base_y, y), k(14.0));
            }
        }
        let ax = ee::to_int(ee::add(base_x, ee::add(k(340.0), x)));
        let ay = ee::to_int(ee::sub(ee::add(ee::add(base_y, view_top), y), k(14.0)));
        arrow.rot = dirc[2];
        arrow.cx = k(-8.0);
        arrow.cy = k(-10.0);
        arrow.set_alpha(alpha);
        arrow.make_packet_s(0, 1);
        // The signs; none draws while the race runs.
        icons.cx = 0;
        icons.cy = 0;
        let half = self.mapw / 2;
        let signs = kept[def.signs.slot()].get_or_insert(self.image);
        for (i, row) in signs.iter_mut().enumerate() {
            let right = half < row.x;
            let odd = def.odd_sign == Some(i);
            if top < row.y && (!def.sign_window || row.y < top + 160) {
                icons.cell(2624, 0, 54, 59, k(54.0), k(59.0));
                let balloon = match def.balloons {
                    Balloons::Always => true,
                    Balloons::OutsideRace => !race,
                    Balloons::Never => false,
                };
                if balloon {
                    map.cx = k(-27.0);
                    map.cy = k(-29.0);
                    if !race {
                        if odd {
                            icons.ctrl |= MIRROR | FLIP;
                        } else {
                            icons.ctrl &= !(MIRROR | FLIP);
                        }
                    }
                }
                let fy = ee::sub(ee::sub(ee::sub(ee::add(view_top, ee::from_int(row.y)), fcy), faddy), k(59.0));
                let fx = ee::add(k(340.0), ee::from_int(row.x));
                // A sign right of the middle hangs its balloon to the
                // left; one left of it (or on it) mirrors the balloon.
                if right {
                    icons.dx = fx;
                    icons.dy = fy;
                    (row.tmpx, row.tmpy) = (ee::to_int(fx), ee::to_int(fy));
                } else {
                    let dx = ee::sub(ee::add(k(6.0), fx), k(54.0));
                    icons.dx = dx;
                    icons.dy = fy;
                    (row.tmpx, row.tmpy) = (ee::to_int(dx), ee::to_int(fy));
                    if !race {
                        icons.ctrl |= MIRROR;
                    }
                }
                // The arrow's point inside the balloon's box dims the sign.
                let (bx, by) = (row.tmpx, row.tmpy);
                let under = def
                    .dim
                    .is_some_and(|[x0, x1, y0, y1]| ax >= bx + x0 && bx + x1 >= ax && ay >= by + y0 && by + y1 >= ay);
                let alpha = if under { 64 } else { row.alpha };
                if !race {
                    icons.set_alpha(alpha);
                    icons.make_packet(0, 1);
                    icons.ctrl &= !MIRROR;
                }
                icons.cell(row.u << 4, row.v << 4, 25, 24, k(25.0), k(24.0));
                icons.ctrl &= !(MIRROR | FLIP);
                let ly = ee::add(k(14.0), fy);
                let lx = ee::add(k(15.0), fx);
                let lx = if right { lx } else { ee::add(k(6.0), ee::sub(lx, k(54.0))) };
                icons.dx = lx;
                icons.dy = if odd && !right { ee::add(k(6.0), ly) } else { ly };
                (row.tmpx2, row.tmpy2) = (ee::to_int(lx), ee::to_int(ly));
                if !race {
                    icons.set_alpha(alpha);
                    icons.make_packet(0, 1);
                }
                if row.alpha != 128 && !(race && def.hold_fade) {
                    row.alpha = (row.alpha + 4).min(128);
                }
            } else if row.alpha != 0 && row.tmpx != -1 {
                // Fading out where it last stood.
                icons.cell(2624, 0, 54, 59, k(54.0), k(59.0));
                icons.dx = ee::from_int(row.tmpx);
                icons.dy = ee::from_int(row.tmpy);
                icons.cx = 0;
                icons.cy = 0;
                if !race {
                    icons.set_alpha(row.alpha);
                    if right {
                        icons.ctrl &= !MIRROR;
                    } else {
                        icons.ctrl |= MIRROR;
                    }
                    icons.make_packet(0, 1);
                    icons.ctrl &= !MIRROR;
                }
                icons.cell(row.u << 4, row.v << 4, 25, 24, k(25.0), k(24.0));
                icons.dx = ee::from_int(row.tmpx2);
                icons.dy = ee::from_int(row.tmpy2);
                icons.cx = 0;
                icons.cy = 0;
                if !race {
                    icons.set_alpha(row.alpha);
                    icons.make_packet(0, 1);
                }
                row.alpha = (row.alpha - 4).max(0);
            } else {
                row.alpha = 0;
            }
        }
        // The shades at the map's top and bottom, turned a quarter.
        for (dy, rot, a) in [
            (k(12.0), 0xbfc9_0fdb, if top < 10 { (top << 7) / 10 } else { 128 }),
            (k(148.0), 0x3fc9_0fdb, if addy >= 39 { ((cy - addy) << 7) / 10 } else { 128 }),
        ] {
            map.cell(2240, 0, 24, 140, k(24.0), k(140.0));
            map.dx = k(71.0);
            map.dy = dy;
            map.rot = rot;
            map.cx = k(-12.0);
            map.cy = k(-70.0);
            map.set_alpha(a);
            map.make_packet_s(0, 1);
        }
        let order: &[u8] = if own { &[ARROW, MARKS, MAP, ICONS] } else { &[ARROW, MAP, ICONS] };
        let mut out = Vec::new();
        for &s in order {
            out.extend(self.spr[s as usize].send().into_iter().map(Out::Send));
        }
        out
    }
}

/// A town's minimap is written as its place among the towns'.
impl piney_data::keyed::Static for MinimapDef {
    fn all() -> Vec<&'static MinimapDef> {
        crate::town::TOWNS.iter().filter_map(|t| t.minimap).collect()
    }
}
