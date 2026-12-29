//! Drawing the field: `ccModel::Draw` (0x0013eab0) for a model at a world matrix
//! through the field view, into `WORLD_MAN::GO`'s layers, with the per-mmat rules
//! `piney_desktop::draw::anm::draw_model` applies, plus the screen matrix, lights,
//! nodes, morph weights and palette swaps. Near the camera the unlit pieces go
//! through `mc_DrawTriSFast`, which cuts a triangle crossing the near plane, and
//! the lit or skinned ones drop it (docs/engine/render.md).

use std::collections::HashMap;

use glam::{Mat4, Vec3, Vec4};
use piney_data::keyed::SharedSync;
use piney_desktop::assets::{SceneFile, TEX_FLAG_CLAMP, TEX_FLAG_SORTED};
use piney_desktop::draw::anm::{MIN_TRANSPARENCY, OPAQUE_TRANSPARENCY, model_state, sort_key};
use piney_desktop::draw::layers::Layers;
use piney_desktop::draw::shadow::Prelude;
use piney_desktop::draw::view::{XYOFFSET_X, XYOFFSET_Y};
use piney_render::{Cmd, Filter, Lights, MmatDraw, ModelDraw, TexFunc, TexParams, Wrap};

use crate::chara::body::BodyLook;
use crate::chara::kite::light_matrix;
use crate::ee::V4;

/// `WORLD_MAN::GO`'s layers (priorities): the sky and background below,
/// the town on `objLayer`, characters over it.
pub const BG_LAYER: i16 = -100;
pub const FLOOR_LAYER: i16 = -20;
pub const OBJ2_LAYER: i16 = -10;
pub const OBJ_LAYER: i16 = 0;
pub const CHAR_LAYER: i16 = 10;
pub const EFF_LAYER: i16 = 20;
/// `refLayer` (`WORLD_MAN` +0x4d0), where the heat haze and the frame
/// buffer's copy it samples go.
pub const REF_LAYER: i16 = 30;
/// `ccGame.layer`, where `ccGame.fade` (the field's entry fades) draws:
/// `ccThMother`'s (main 0x00167a2c), with a view of its own, older than a
/// boss's 254, so drawn with `fade::draw_older`.
pub const FADE_LAYER: i16 = 254;

/// `world_screen` with the XYOFFSET taken off: world to frame-buffer
/// pixels after the divide, as a [`ModelDraw::to_screen`] wants it (host
/// floats: the renderer's VU1 side, past every game value).
pub fn screen(world_screen: &[V4; 4]) -> Mat4 {
    let (ox, oy) = (XYOFFSET_X as f32 / 16.0, XYOFFSET_Y as f32 / 16.0);
    let off = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::Z, Vec4::new(-ox, -oy, 0.0, 1.0));
    off * piney_data::vu0::to_mat4(world_screen)
}

/// How a model is fogged (PRIM.FGE): not at all, with one coefficient
/// (`ccChar::Draw`'s blend), or with VU1's fog by each vertex's depth
/// (`ccDrawEnv::SetFog`'s).
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Fogging {
    #[default]
    None,
    Const(piney_render::Fog),
    Depth(piney_render::DepthFog),
    /// Not the game's: a rule's fog over the sky, with one coefficient. A
    /// layer that adds its light to what is behind it, or takes some away,
    /// goes out in it and has none of its colour.
    Sky(piney_render::Fog),
}

impl From<Option<piney_render::Fog>> for Fogging {
    fn from(f: Option<piney_render::Fog>) -> Fogging {
        f.map_or(Fogging::None, Fogging::Const)
    }
}

impl From<Option<piney_render::DepthFog>> for Fogging {
    fn from(d: Option<piney_render::DepthFog>) -> Fogging {
        d.map_or(Fogging::None, Fogging::Depth)
    }
}

impl From<piney_render::DepthFog> for Fogging {
    fn from(d: piney_render::DepthFog) -> Fogging {
        Fogging::Depth(d)
    }
}

/// One model to draw.
#[derive(Clone)]
pub struct Draw<'a> {
    pub file: &'a SceneFile,
    /// The MDL_ object.
    pub model: u32,
    /// Model space to world.
    pub world: Mat4,
    /// The object's transparency (times the anm's `localtp`).
    pub alpha: f32,
    /// Animated texture offsets by material (STROW values).
    pub rows: &'a HashMap<u32, [u8; 2]>,
    pub lights: Option<Lights>,
    /// Bone and skin models: each clump node's world matrix, by slot.
    pub nodes: &'a [Mat4],
    pub morph: Vec<(u32, f32)>,
    pub clut_swaps: Vec<(u32, u32)>,
}

/// Where a draw goes: the frame's layers, the layer in them
/// (`WORLD_MAN::SetActiveLayer`) and world to screen.
pub struct Target<'a> {
    pub layers: &'a mut Layers,
    pub layer: i16,
    pub to_screen: Mat4,
}

/// What a model draw changes from the model's own ([`model`]).
#[derive(Clone, Copy, Default)]
pub struct ModelOpts<'a> {
    /// The vertex data the EE rewrote in the model (a field's ground
    /// tiles, its objects' lit colours).
    pub edits: Option<&'a SharedSync<piney_render::VertexEdits>>,
    pub fog: Fogging,
    /// Materials drawn with other textures (`ccClump::ChangeTex`: (MAT_,
    /// TEX_)).
    pub tex_swaps: &'a [(u32, u32)],
    /// The model's blend replaced (`ccAnm::SetBlendType`:
    /// `alphaBlendTbl[t]`, as the model's own `blendType` t would draw).
    pub blend: Option<u8>,
    /// The model this one is a light copy of ([`ModelDraw::finer`]).
    pub finer: Option<u32>,
    /// [`ModelDraw::item`].
    pub item: Option<&'a str>,
    /// [`ModelDraw::wears`].
    pub wears: Option<&'a SharedSync<Vec<String>>>,
}

/// `ccObj::Draw` / `ccModel::Draw` into the target's layer: the opaque
/// mmats as one command at the front of the layer, the translucent ones in
/// its sorted group; each list in reverse mmat order.
pub fn model(t: &mut Target, d: &Draw, o: &ModelOpts) {
    let ModelOpts { edits, fog, tex_swaps, blend, finer, item, wears } = *o;
    let (layers, layer, to_screen) = (&mut *t.layers, t.layer, t.to_screen);
    if d.alpha < MIN_TRANSPARENCY {
        return;
    }
    let Some(info) = d.file.models.get(&d.model) else { return };
    let blend_type = blend.unwrap_or(info.blend_type);
    let (mut opaque, mut sorted) = (Vec::new(), Vec::new());
    for (i, mm) in info.mmats.iter().enumerate().rev() {
        let mut t = d.alpha * mm.transparency;
        if t < MIN_TRANSPARENCY {
            continue;
        }
        let translucent = t < OPAQUE_TRANSPARENCY || mm.tex_flag & TEX_FLAG_SORTED != 0 || blend_type != 0;
        if !translucent {
            t = 1.0;
        }
        let draw = MmatDraw {
            index: i as u32,
            alpha: t,
            alpha_ref: (f32::from(mm.aref) * t) as u8,
            wrap: if mm.tex_flag & TEX_FLAG_CLAMP != 0 { Wrap::Clamp } else { Wrap::Repeat },
            uv_half: [false; 2],
            uv_row: mm.material.and_then(|m| d.rows.get(&m).copied()).unwrap_or([0, 0]),
        };
        if translucent { sorted.push(draw) } else { opaque.push(draw) }
    }
    let m = to_screen * d.world;
    // `ccModel::Draw`'s programs for a model partly in view: the unlit rigid
    // one (`mc_DrawTriSFast`) clips triangles near the camera; the lit
    // (`mc_DrawTriLC`) and the bone and skin ones drop them.
    let reject_outside = d.lights.is_some() || !d.nodes.is_empty();
    let shape = layers.shape_of(&d.file.stem);
    let nodes: Vec<[[f32; 4]; 4]> = d.nodes.iter().map(|n| (to_screen * *n).to_cols_array_2d()).collect();
    let make = |mmats: Vec<MmatDraw>| {
        Cmd::Model(Box::new(ModelDraw {
            file: d.file.stem.clone(),
            model: d.model,
            to_screen: m.to_cols_array_2d(),
            nodes: nodes.clone(),
            mmats,
            state: {
                let mut st = model_state(blend_type);
                // SetBlendType's own entry of alphaBlendTbl (4 and on are
                // not a model's).
                if let Some(b) = blend {
                    st.blend = piney_render::Blend::TABLE.get(usize::from(b)).copied().or(st.blend);
                }
                st
            },
            tex: TexParams { func: TexFunc::Modulate, use_alpha: true, filter: Filter::Linear },
            clut_swaps: d.clut_swaps.clone(),
            tex_swaps: tex_swaps.to_vec(),
            fog: match fog {
                Fogging::Const(f) => Some(f),
                Fogging::Sky(f) if blend_type != 0 => Some(piney_render::Fog { colour: [0; 3], ..f }),
                Fogging::Sky(f) => Some(f),
                _ => None,
            },
            depth_fog: match fog {
                Fogging::Depth(d) => Some(d),
                _ => None,
            },
            lights: d.lights,
            morph: d.morph.clone(),
            reject_outside,
            div_z: piney_render::DIV_Z,
            edits: edits.cloned(),
            finer,
            shape: shape.clone(),
            item: item.map(String::from),
            wears: wears.cloned(),
        }))
    };
    if !opaque.is_empty() {
        layers.prepend(layer, vec![make(opaque)]);
    }
    if !sorted.is_empty() {
        layers.sorted(layer, sort_key(&m, info.centre()), make(sorted));
    }
}

/// Not the game's: the model `name` of a mod's by itself at `world`, whose
/// file the port reads only as it draws it.
pub fn alone(t: &mut Target, name: &str, world: Mat4, look: &BodyLook) {
    if look.alpha < MIN_TRANSPARENCY {
        return;
    }
    let translucent = look.alpha < OPAQUE_TRANSPARENCY;
    let to_screen = t.to_screen * world;
    let (fog, depth_fog) = match look.fog {
        Fogging::Const(f) | Fogging::Sky(f) => (Some(f), None),
        Fogging::Depth(d) => (None, Some(d)),
        Fogging::None => (None, look.lights.depth_fog()),
    };
    // Every mesh of the figure is drawn at the first of the game's model.
    let alpha = if translucent { look.alpha } else { 1.0 };
    let all = MmatDraw { index: 0, alpha, alpha_ref: 0, wrap: Wrap::Repeat, uv_row: [0, 0], uv_half: [false; 2] };
    // Light has a direction, and what it falls on no size.
    let turned = Mat4::from_quat(world.to_scale_rotation_translation().1);
    let cmd = Cmd::Model(Box::new(ModelDraw {
        file: String::new(),
        model: 0,
        to_screen: to_screen.to_cols_array_2d(),
        nodes: Vec::new(),
        mmats: vec![all],
        state: model_state(0),
        tex: TexParams { func: TexFunc::Modulate, use_alpha: true, filter: Filter::Linear },
        clut_swaps: Vec::new(),
        tex_swaps: Vec::new(),
        fog,
        depth_fog,
        lights: Some(light_matrix(look.lights, turned, look.shaded)),
        morph: Vec::new(),
        reject_outside: false,
        div_z: piney_render::DIV_Z,
        edits: None,
        finer: None,
        shape: Some(name.to_string()),
        item: None,
        wears: None,
    }));
    if translucent {
        t.layers.sorted(t.layer, sort_key(&to_screen, Some(Vec3::ZERO)), cmd);
    } else {
        t.layers.prepend(t.layer, vec![cmd]);
    }
}

/// A point's position on the frame buffer, for tests and shots.
pub fn project(to_screen: Mat4, p: Vec3) -> Option<(f32, f32)> {
    let q = to_screen * p.extend(1.0);
    (q.w > 0.0).then(|| (q.x / q.w, q.y / q.w))
}

/// `ccChar::Draw`'s shadow around its `ccAnm::Draw` (`f`): the draw
/// environment's shadow alpha `(fptosi(256 t) + 1) >> 1` of the
/// transparency `t` (`setTransparency` when the camera fade is off), the
/// length three times the height, the alpha put back to 128 after (the
/// length is left).
pub fn char_shadow<R>(
    layers: &mut Layers,
    t: crate::ee::F,
    height: crate::ee::F,
    f: impl FnOnce(&mut Layers) -> R,
) -> R {
    let (alpha, length) = char_shadow_env(t, height);
    shadow_env(layers, alpha, length, f)
}

/// [`char_shadow`]'s draw environment: the shadow's alpha and length.
pub fn char_shadow_env(t: crate::ee::F, height: crate::ee::F) -> (u8, crate::ee::F) {
    use crate::ee;
    let alpha = ((ee::to_int(ee::mul(0x4380_0000, t)).wrapping_add(1)) >> 1) as u8;
    (alpha, ee::add(height, ee::mul(0x4000_0000, height)))
}

/// The same with the alpha and length decided ([`crate::chara::foe::CharDraw`]).
pub fn shadow_env<R>(layers: &mut Layers, alpha: u8, length: crate::ee::F, f: impl FnOnce(&mut Layers) -> R) -> R {
    layers.shadows.alpha = alpha;
    layers.shadows.length = length;
    let r = f(layers);
    layers.shadows.alpha = 128;
    r
}

/// `ccObj::Draw`'s shadow half for each (object, world matrix,
/// transparency) whose Obj has a shadow model in `file` (`ccObj` +0x9c,
/// its switch on: `ccObj::Init` sets it with the model): [`piney_desktop::
/// shadow::Shadows::cast`] into the draw environment's packet, drawn
/// whatever the object's transparency. Before it the object's
/// `_SetLWMatrix` (every anm entry hangs from its parent slot's object or
/// the anm) and, its model seen, `ccModel::Draw`'s box check leave vf21.
pub fn cast_shadows(layers: &mut Layers, file: &SceneFile, objects: impl IntoIterator<Item = (u32, Mat4, f32)>) {
    for (obj, world, tp) in objects {
        let Some(model) = file.scene.shadow_of.get(&obj) else { continue };
        let Some((scale, Some(mesh))) = file.shadows.get(model) else { continue };
        let own = file.scene.model_of.get(&obj).and_then(|m| file.models.get(m));
        let prelude = Prelude { parent: true, checked: own.and_then(|m| m.checked_max(tp.to_bits())) };
        layers.shadows.cast(mesh, scale.to_bits(), piney_data::vu0::of_mat4(world), prelude);
    }
}

/// `WORLD_MAN::GO`'s shadow packets ([`piney_desktop::draw::shadow::Shadows::
/// field`]) for a frame: the light the area's distant light (`WORLD_MAN::
/// SetLightDirection`: `ccDistantLight::GetDirc`, the way it travels), the
/// view sysLayer's (`world_screen` as the camera left it, near 8, far
/// 2^20, the whole frame, a wider picture's margin with it).
pub fn go_shadows(
    lights: &crate::town::TownLights,
    sight: crate::camera::Sight,
) -> piney_desktop::draw::shadow::Shadows {
    let dir = lights
        .lights
        .iter()
        .find_map(|l| match l.kind {
            piney_data::light::Kind::Distant { dir } => Some([dir[0], dir[1], dir[2], 0]),
            _ => None,
        })
        .unwrap_or([0, 0, 0xbf80_0000, 0]);
    let (ox, oy) = (XYOFFSET_X as f32 / 16.0, XYOFFSET_Y as f32 / 16.0);
    let (w, h) = (f32::from(piney_render::SCREEN_WIDTH), f32::from(piney_render::SCREEN_HEIGHT));
    let m = f32::from(sight.margin);
    let view = piney_desktop::draw::shadow::ShadowView {
        world_screen: *sight.world_screen,
        view_screen: crate::camera::VIEW_SCREEN,
        near: 8.0f32.to_bits(),
        far: 1_048_576.0f32.to_bits(),
        clip: [ox - m, oy, ox + w + m, oy + h].map(f32::to_bits),
        offset: [ox, oy],
    };
    piney_desktop::draw::shadow::Shadows::field(dir, view)
}
