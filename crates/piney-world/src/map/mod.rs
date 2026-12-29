//! The minimap at the top right of the field's screen, as `ccThFieldDisp`
//! (main 0x001a4430, priority 96) draws it and `ccThGameCtrl` (gcmn
//! 0x00517800) switches it: a town's `DrawMap` ([`town`]), a field's
//! `WORLD::DrawMiniMap` ([`field`]), a dungeon's `MakeMiniMap` and `DrawMap`
//! ([`dungeon`]), on `mapLayer` faded by `WORLD_MAN::SetMapAlpha`. The map
//! button ([`button`]) steps the area's map mode by `ChangeMapMode`;
//! [`show_map`] is the events' `show_map` (`WORLD_MAN::ShowMap`, main
//! 0x001a3ee0). The rules are in docs/engine/map.md.

pub mod dungeon;
pub mod field;
pub mod given;
pub mod sprite;
pub mod town;

use crate::ee::{self, F, wrap_hi};
use piney_data::volume::Volume;
use piney_desktop::SaveState;
use piney_desktop::draw::anm::Ctx;
use piney_desktop::draw::kanji::{Fonts, Kanji, Kt, Names};
use piney_desktop::draw::view::LayerView;

use crate::area::kind;
use piney_rules::hook;
use sprite::Out;

/// `mapLayer`'s priority (`ccLayer::Init(50, 0)`).
pub const MAP_LAYER: i16 = 50;
/// `fontLayer` (`fontInit`: `ccLayer::Init(240, 0)`).
pub const FONT_LAYER: i16 = 240;

/// `saveData.assignPADmap`.
pub const ASSIGN_PAD_MAP: usize = 0x840c;
/// `ccSaveData::Init`'s map button: select.
pub const DEFAULT_MAP_BUTTON: u16 = 0x100;
/// The operation `ccThGameCtrl` asks `ccEvent::CheckOperate` about.
pub const OPERATION: i32 = 13;

/// `WORLD_MAN.townMapMode`, `fieldMapMode`, `dungeonMapMode` (+0x128 ..
/// +0x130).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapModes {
    pub town: i32,
    pub field: i32,
    pub dungeon: i32,
}

impl MapModes {
    /// `ccThGameCtrl`'s set-up (gcmn 0x00517854): the three from
    /// `saveData.mapMode[]` (at `at`, [`piney_data::save::offset::option`]), signed bytes.
    pub fn from_save(save: &SaveState, at: usize) -> MapModes {
        let b = |k: usize| i32::from(save.save.u8(at + k) as i8);
        MapModes { town: b(0), field: b(1), dungeon: b(2) }
    }

    /// `WORLD_MAN::ChangeMapMode` by `WORLD_MAN.flag` (0 a town: two modes;
    /// 1 a field: three; 2 a dungeon: two).
    pub fn change(&mut self, flag: i32) {
        match flag {
            kind::TOWN => self.town = if self.town + 1 == 2 { 0 } else { self.town + 1 },
            kind::FIELD => self.field = if self.field + 1 == 3 { 0 } else { self.field + 1 },
            kind::DUNGEON => self.dungeon = if self.dungeon + 1 == 2 { 0 } else { self.dungeon + 1 },
            _ => {}
        }
    }

    /// Stores the mode of area `area` at `saveData.mapMode[area]`, the array
    /// at `at`.
    pub fn store(&self, area: i32, save: &mut SaveState, at: usize) {
        if (kind::TOWN..=kind::DUNGEON).contains(&area) {
            save.save.set_u8(at + area as usize, self.of(area) as u8);
        }
    }

    /// The mode of area `area`.
    pub fn of(&self, area: i32) -> i32 {
        match area {
            kind::TOWN => self.town,
            kind::FIELD => self.field,
            kind::DUNGEON => self.dungeon,
            _ => 0,
        }
    }
}

/// `ccThGameCtrl`'s map button (gcmn 0x00517d84): `push` the pad's pushed
/// buttons. With the button pushed and operation 13 allowed
/// (`SaveState::check_operate`, which also records the operation tried),
/// the area's mode (`WORLD_MAN.flag`, here `game.area`) steps. True when it
/// did ([`crate::World::map_button`] keeps it).
pub fn button(volume: Volume, save: &mut SaveState, modes: &mut MapModes, area: i32, push: u32) -> bool {
    let b = save.save.i16(ASSIGN_PAD_MAP) as u16;
    // A save with no assignment takes Init's (select), as the town's other
    // buttons do.
    let b = if b == 0 { DEFAULT_MAP_BUTTON } else { b };
    if push & u32::from(b) == 0 || !save.check_operate(volume, OPERATION) {
        return false;
    }
    modes.change(area);
    true
}

/// `ccRotate(r, 0.3134)` (main 0x00102190) and the arrow's alpha the three
/// maps pulse it with: `fptosi(64 cosf r) + 80`, at most 128.
pub fn pulse(r: &mut F) -> i32 {
    const STEP: F = 0x3ea0_d97c;
    *r = ee::add(*r, STEP);
    *r = wrap_hi(*r);
    (ee::to_int(ee::mul(ee::k(64.0), ee::cosf(*r))) + 80).min(128)
}

/// `ccSpriteColorTable[7]` (main 0x002fb468), the kanji's colour.
pub const LABEL_COLOUR: usize = 7;

/// A frame of a map drawn into the field's layers: each send's packets
/// at the front of its sprite's layer, each text through `fonts` (none:
/// not drawn).
pub fn render(
    outs: &[Out],
    place: &dyn Fn(u8) -> Option<sprite::Place>,
    text_place: &dyn Fn(u8) -> Option<(i16, LayerView)>,
    fonts: Option<&Fonts>,
    ctx: &mut Ctx,
) {
    for o in outs {
        match o {
            Out::Send(s) => {
                let Some(p) = place(s.spr) else { continue };
                ctx.layers.prepend(p.layer, sprite::prims(s, &p));
            }
            Out::Text(t) => {
                let (Some(fonts), Some((layer, view))) = (fonts, text_place(t.spr)) else { continue };
                // ccInitKanji(16, 0): Init(2, 16), kt 0; ctrl 0x10.
                let mut k = Kanji::init(2, 16);
                k.kt = Kt::SmallProportional;
                k.shadow = true;
                k.colour = t.rgba;
                k.transp = ee::f(t.transp);
                k.dx = ee::f(t.dx);
                k.dy = ee::f(t.dy);
                ctx.disp(fonts, &mut k, layer, &view, &t.text, &Names::default());
            }
        }
    }
}

/// `ccSpriteColorTable[i]`'s r, g, b with the alpha word `a`.
pub fn colour(i: usize, a: u8) -> [u8; 4] {
    let c = piney_data::tables::kanji::shared().sprite_color_table[i];
    [c[0], c[1], c[2], a]
}

/// What a runtime keeps of the map between frames: `WORLD_MAN`'s modes and
/// `mapAlpha`, and the frame last drawn (while every task sleeps the layers
/// keep it).
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct MapState {
    pub modes: MapModes,
    /// `WORLD_MAN.mapAlpha` (+0x148), as the field UI last set it.
    pub alpha: F,
    pub last: Vec<Out>,
    /// Not the game's: the HUD scale (the field UI's `hud_scale`), which
    /// shrinks the map toward the screen's top right.
    pub hud_scale: f32,
    /// Not the game's: columns the picture has past the 512, which the map
    /// moves right by to stay in its corner.
    #[serde(skip)]
    pub margin: u16,
    /// Not the game's: how far a rule has the map moved, across and down.
    #[serde(skip)]
    pub moved: [f32; 2],
}

impl MapState {
    /// `ccThGameCtrl`'s set-up with `modes` ([`crate::World::map_modes`]);
    /// the alpha 0 until the field UI sets it.
    pub fn new(modes: MapModes) -> MapState {
        MapState { modes, alpha: 0, last: Vec::new(), hud_scale: 1.0, margin: 0, moved: [0.0; 2] }
    }

    /// `WORLD_MAN::SetMapAlpha(a)` (main 0x001a3b70), the field UI's
    /// `Request::MapAlpha`.
    pub fn set_alpha(&mut self, a: f32) {
        self.alpha = a.to_bits();
    }
}

/// `ROOTTOWN01::DrawMap` for a frame of the town's `ccThFieldDisp`: drawn
/// with the player where he stands while awake, else the last frame again.
pub(crate) fn town_minimap(map: &mut town::TownMap, f: &mut crate::area::MapFrame) {
    if f.awake {
        let r = &mut f.statics.pulses.towns[map.def.pulse];
        f.st.last = map.draw(&town_input(f.st, f.ents, (f.pos, f.dirc)), r, f.signs);
    }
    let place = |spr: u8| map.place(spr).cloned();
    render(&f.st.last, &place, &|_| None, None, f.ctx);
}

/// Not the game's: the same of the map a rule has for the town.
pub(crate) fn given_minimap(map: &mut given::GivenMap, f: &mut crate::area::MapFrame) {
    if f.awake {
        f.st.last = map.draw(&town_input(f.st, f.ents, (f.pos, f.dirc)));
    }
    let place = |spr: u8| map.place(spr).cloned();
    render(&f.st.last, &place, &|_| None, None, f.ctx);
}

/// What a town's map reads of the world this frame.
fn town_input(st: &MapState, ents: &Entries, (pos, dirc): (ee::V4, ee::V4)) -> town::Input {
    town::Input { mode: st.modes.town, alpha: st.alpha, pos, dirc, race: ents.racers }
}

/// Not the game's: everything drawn since `mark` shrunk by the HUD scale
/// `k` toward the screen's top right, where the map stands, and moved to
/// that corner of a picture `margin` columns wider, and by `moved`.
fn hud_corner(ctx: &mut Ctx, mark: &[(i16, usize)], k: f32, margin: u16, moved: [f32; 2]) {
    if k != 1.0 {
        ctx.layers.map_since(mark, |c| shrink_toward(c, k, [512.0, 0.0]));
    }
    if margin != 0 {
        ctx.layers.map_since(mark, |c| {
            let piney_render::Cmd::Prim(p) = c else { return };
            p.verts.iter_mut().for_each(|v| v.x += f32::from(margin));
            p.state.scissor.x0 += margin;
            p.state.scissor.x1 += margin;
        });
    }
    if moved != [0.0; 2] {
        ctx.layers.map_since(mark, |c| shift(c, moved));
    }
}

/// Not the game's: a drawn primitive moved by so many of the frame's pixels,
/// what it is cut to with it.
fn shift(c: &mut piney_render::Cmd, [dx, dy]: [f32; 2]) {
    let piney_render::Cmd::Prim(p) = c else { return };
    p.verts.iter_mut().for_each(|v| (v.x, v.y) = (v.x + dx, v.y + dy));
    let along = |v: u16, d: f32| (f32::from(v) + d).clamp(0.0, 4095.0) as u16;
    let s = &mut p.state.scissor;
    (s.x0, s.x1) = (along(s.x0, dx), along(s.x1, dx));
    (s.y0, s.y1) = (along(s.y0, dy), along(s.y1, dy));
}

/// Not the game's: a drawn primitive shrunk by `k` toward `at` (frame
/// pixels), its scissor with it.
fn shrink_toward(c: &mut piney_render::Cmd, k: f32, at: [f32; 2]) {
    let piney_render::Cmd::Prim(p) = c else { return };
    let sprite = p.kind == piney_render::PrimKind::Sprite && p.verts.len() == 2;
    if sprite && p.state.texture.is_some() {
        piney_desktop::draw::sprite::inset_uv(p, [0.5; 2]);
    }
    // A sprite's far edges stop 1/16 pixel short of the next tile's start
    // (the map's terrain, in four): scaled from there, side by side tiles
    // keep one edge, where the gap could open across a pixel's centre.
    if sprite {
        let (a, b) = p.verts.split_at_mut(1);
        let (a, b) = (&mut a[0], &mut b[0]);
        for (p0, p1) in [(&mut a.x, &mut b.x), (&mut a.y, &mut b.y)] {
            if *p1 >= *p0 {
                *p1 += 1.0 / 16.0;
            } else {
                *p0 += 1.0 / 16.0;
            }
        }
    }
    for v in &mut p.verts {
        v.x = at[0] + k * (v.x - at[0]);
        v.y = at[1] + k * (v.y - at[1]);
    }
    // The scissor's inclusive ends, widened to whole pixels: rounded each
    // on its own, two clips side by side could leave a row between them.
    let s = &mut p.state.scissor;
    let at_k = |v: f32, a: f32| a + k * (v - a);
    let lo = |v: u16, a: f32| at_k(f32::from(v), a).floor().clamp(0.0, 4095.0) as u16;
    let hi = |v: u16, a: f32| (at_k(f32::from(v) + 1.0, a).ceil() - 1.0).clamp(0.0, 4095.0) as u16;
    (s.x0, s.x1, s.y0, s.y1) = (lo(s.x0, at[0]), hi(s.x1, at[0]), lo(s.y0, at[1]), hi(s.y1, at[1]));
}

/// What the map reads of the entry control's lists (the battle's): a
/// field's magic portals (their `alpha` is the map's to fade, and goes
/// back into the portals) and `ccCheckFountain()`; a dungeon's portals and
/// gimmicks, and whether an event holds the map (`eventMng` +0x78c).
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Entries {
    pub circles: Vec<field::Circle>,
    pub fountain: bool,
    pub dungeon_circles: Vec<dungeon::Ent>,
    pub gims: Vec<dungeon::Ent>,
    pub event_hold: bool,
    /// The Flag Race's riders on a town's map (`DrawMap`'s race marks).
    pub racers: Option<[Option<town::Racer>; 3]>,
    /// Not the game's: marks the map leaves out that a rule has it draw
    /// this frame (`MapDrawn`, docs/port/rules.md).
    pub shown: Vec<Mark>,
}

impl Entries {
    /// `mark` as a rule is told of it.
    pub fn told(&self, mark: Mark) -> hook::Mark {
        let thing = |object, e: &dungeon::Ent| {
            hook::Mark::Thing(hook::Thing { object, row: e.id, floor: e.floor, block: e.block, at: e.pos })
        };
        match mark {
            Mark::Portal(i) => thing(hook::Object::Portal, &self.dungeon_circles[i]),
            Mark::Gimmick(i) => thing(hook::Object::Gimmick, &self.gims[i]),
            Mark::StairsUp => hook::Mark::StairsUp,
            Mark::StairsDown => hook::Mark::StairsDown,
        }
    }
}

/// Not the game's: a mark a map can leave out, a portal or a gimmick by its
/// place on the [`Entries`]' lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Mark {
    Portal(usize),
    Gimmick(usize),
    StairsUp,
    StairsDown,
}

/// `WORLD_MAN::ShowMap`'s field case: `WORLD::ShowMap` (gcmn 0x005ad990,
/// `mapFlag = 1`) unless the story area's map is its own.
pub fn show_field_map(map: &mut field::FieldMap, field_model: i32) -> bool {
    if field_model != 1 {
        map.map_flag = true;
    }
    true
}

/// The minimap's frame of the area (`ccThFieldDisp`'s `DrawMiniMap`,
/// `MakeMiniMap` and `DrawMap`), the HUD's scale on it.
pub fn area_frame(area: &mut dyn crate::area::AreaMap, f: &mut crate::area::MapFrame) -> bool {
    let mark = f.ctx.layers.mark();
    let status = area.minimap(f);
    hud_corner(f.ctx, &mark, f.st.hud_scale, f.st.margin, f.st.moved);
    status
}

/// `WORLD::DrawMiniMap`: out of battle the portals and fountain on the
/// field's map, in battle none.
pub(crate) fn field_minimap(fa: &mut crate::field::area::FieldArea, f: &mut crate::area::MapFrame) -> bool {
    let Some(map) = fa.map.as_mut() else { return false };
    let st = &mut *f.st;
    if f.awake && f.in_battle {
        st.last.clear();
    } else if f.awake {
        // The entry control's portals and fountain.
        let mut inp = field::Input {
            mode: st.modes.field,
            alpha: st.alpha,
            pos: f.pos,
            dirc: f.dirc,
            event_area: f.scene.field.max(0),
            fountain: f.ents.fountain,
            circles: &mut f.ents.circles,
            shown: &f.ents.shown,
            cleared: &fa.cleared,
        };
        st.last = map.draw(&mut inp, &mut f.statics.pulses.world);
    }
    map.render(&st.last, f.fonts, f.ctx);
    false
}

/// `DUNGEON::MakeMiniMap` and `DrawMap` of the room under the player; the
/// map status it shows.
pub(crate) fn dungeon_minimap(d: &mut crate::dungeon::DungeonArea, f: &mut crate::area::MapFrame) -> bool {
    let Some(mut map) = d.map.take() else { return false };
    let st = &mut *f.st;
    let mut status = false;
    if f.awake {
        let here = d.here(f.pos);
        map.enter_room(&mut d.core.hits, d.level, here);
        if f.in_battle {
            st.last.clear();
            d.map = Some(map);
            return false;
        }
        let inp = dungeon::Input {
            mode: st.modes.dungeon,
            special_room: d.special_room,
            alpha: st.alpha,
            pos: f.pos,
            dirc: f.dirc,
            event_hold: f.ents.event_hold,
            circles: &f.ents.dungeon_circles,
            gims: &f.ents.gims,
            shown: &f.ents.shown,
        };
        let drawn = map.draw(d.level, &inp, &mut f.statics.pulses.dungeon);
        status = drawn.map_status;
        st.last = drawn.outs;
    }
    map.render(&st.last, f.fonts, f.ctx);
    d.map = Some(map);
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Not the game's: under the HUD scale the town's map is the one at
    /// full size shrunk toward the screen's top right, every corner and
    /// scissor with it (the town's map had been left at full size), and on a
    /// picture wider at each side it goes to that corner as it is.
    #[test]
    fn the_hud_scale_shrinks_the_town_map() {
        use crate::area::AreaMap as _;
        let Some(archive) = crate::town::tests::archive() else { return };
        let volume = piney_data::volume::Volume::Inf;
        let scene = crate::area::Scene::init(volume);
        let mut town = crate::town::Town::open(&archive, volume, 0, false).unwrap();
        town.setup_map(&archive, volume, &scene).unwrap();
        let mut draw = |k: f32, margin: u16| {
            let mut save = SaveState::fresh();
            let mut st = MapState::new(MapModes::default());
            st.set_alpha(1.0);
            (st.hud_scale, st.margin) = (k, margin);
            let mut ctx = Ctx::new(piney_desktop::draw::view::View::default());
            let mut ents = Entries::default();
            let mut f = crate::area::MapFrame {
                st: &mut st,
                statics: &mut save.main.statics,
                signs: &mut save.gcmn.town_signs,
                scene: &scene,
                pos: crate::START_POS,
                dirc: [0; 4],
                awake: true,
                in_battle: false,
                fonts: None,
                ents: &mut ents,
                ctx: &mut ctx,
            };
            area_frame(&mut town, &mut f);
            ctx.layers.flatten()
        };
        let (full, half) = (draw(1.0, 0), draw(0.5, 0));
        assert!(full.iter().any(|c| matches!(c, piney_render::Cmd::Prim(_))), "the map draws");
        let mut want = full.clone();
        for c in &mut want {
            shrink_toward(c, 0.5, [512.0, 0.0]);
        }
        assert_ne!(half, full);
        assert_eq!(half, want);
        for c in &mut want {
            let piney_render::Cmd::Prim(p) = c else { continue };
            p.verts.iter_mut().for_each(|v| v.x += 85.0);
            (p.state.scissor.x0, p.state.scissor.x1) = (p.state.scissor.x0 + 85, p.state.scissor.x1 + 85);
        }
        assert_eq!(draw(0.5, 85), want);
    }

    /// Worklog 592: Mac Anu's signs are gcmn's `RT01ICONPOS`, drawn in
    /// `GcmnData::town_signs`. A second visit draws on from them: the four
    /// northern signs, placed on the first visit's north end, fade out where
    /// they stood on the south end. The file's rows (alpha 128, never
    /// placed), which a log in brings back, drop them at once.
    #[test]
    fn a_revisited_towns_signs_fade_out_where_they_stood() {
        use crate::ee::{ONE, k};
        let Some(archive) = crate::town::tests::archive() else { return };
        let volume = piney_data::volume::Volume::Inf;
        let def = crate::town::mac_anu::MAC_ANU.minimap.unwrap();
        let at = |y: f32| town::Input { mode: 0, alpha: ONE, pos: [0, k(y), k(600.0), ONE], dirc: [0; 4], race: None };
        let visit = |kept: &mut piney_desktop::TownSigns, y: f32| {
            let mut map = town::TownMap::open(&archive, volume, def, "town01").unwrap();
            let out = map.draw(&at(y), &mut 0, kept);
            let icons: usize = out
                .iter()
                .map(|o| match o {
                    sprite::Out::Send(s) if s.spr == town::ICONS => s.packets.len(),
                    _ => 0,
                })
                .sum();
            (icons, kept[0].unwrap())
        };
        let mut save = SaveState::fresh();
        let (_, north) = visit(&mut save.gcmn.town_signs, 5000.0);
        assert!(north.iter().all(|r| r.tmpx != -1 && r.alpha == 128), "every sign drawn: {north:?}");
        let (fading, south) = visit(&mut save.gcmn.town_signs, -5000.0);
        assert_eq!(south.map(|r| r.alpha), [124, 124, 124, 124, 128, 128]);
        assert_eq!(fading, 12, "six signs' balloons and labels");
        save.load_gcmn();
        let (fresh, south) = visit(&mut save.gcmn.town_signs, -5000.0);
        assert_eq!(south.map(|r| r.alpha), [0, 0, 0, 0, 128, 128]);
        assert_eq!(fresh, 4, "only the two in view");
    }
}
