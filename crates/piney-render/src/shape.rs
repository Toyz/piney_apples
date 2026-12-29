//! A model as a shape other programs read ([`piney_glb::Shape`]), and such a
//! shape as a figure (docs/port/models.md). A shape is in metres with Y up, a
//! body 160 high, as Kite is, 1.6; its bones lie along their Y, as Blender
//! draws them, the game's along X.

use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::sync::Arc;

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use piney_data::ccs::Ccs;
use piney_data::model::{FINE, Kind, Mmat, Model, SkinEntry};
use piney_data::scene::{Material, Scene};
use piney_data::texture::{Clut, Texture, flip_rows};
use piney_glb as glb;

use crate::assets::{File, Image};
use crate::figure::{Bone, Piece, TEX_FLAG_CLAMP, Worn, take_texture};
use crate::rest::{rest, turn_of};
use crate::{Figure, Likeness};

/// The game's units in a metre.
const METRE: f32 = 100.0;

/// How often a mesh's picture may repeat across it, by what its STs hold.
const REPEATS: f32 = 65535.0 / FINE;

/// From the game's axes, Z up, to the shape's.
fn upright() -> Mat3 {
    Mat3::from_cols(Vec3::X, Vec3::NEG_Z, Vec3::Y)
}

/// A shape's bone in the space of the game's.
fn along() -> Mat3 {
    Mat3::from_cols(Vec3::NEG_Y, Vec3::X, Vec3::Z)
}

impl Figure {
    /// `shape`, called `name`, its pictures where the game's model changes its
    /// own: those named here, and each that is called as the game's is. The
    /// materials of `worn` are drawn with the disc's.
    pub fn of(name: &str, shape: &glb::Shape, pictures: &[Likeness], worn: &[Worn]) -> Result<Figure, String> {
        if shape.bones.len() > usize::from(u8::MAX) + 1 {
            return Err(format!("it has {} bones, and 256 are the most", shape.bones.len()));
        }
        let to_game = upright().transpose();
        // A bone's own space is what its vertices are kept in: turned and in
        // its place, and never drawn out.
        let own = |b: &glb::Bone| {
            let turn = Quat::from_mat3(&to_game) * turn_of(b.rest);
            Mat4::from_rotation_translation(turn.normalize(), to_game * b.rest.w_axis.truncate() * METRE)
        };
        let rest: Vec<Mat4> = shape.bones.iter().map(own).collect();
        let bones = shape.bones.iter().zip(&rest).map(|(b, r)| Bone {
            name: whole_name(&b.name).to_string(),
            on: b.on,
            place: b.on.map_or(*r, |on| rest[on].inverse() * *r),
        });
        let (mut file, looks) = with_pictures(shape, worn)?;
        let model = file.ccs.add_object(&format!("MDL_{name}"));
        let from: Vec<Mat4> = rest.iter().map(Mat4::inverse).collect();
        let meshes = shape.meshes.iter().map(|m| Placed::of(m, &from, to_game)).collect::<Result<Vec<_>, _>>()?;
        let far = meshes.iter().flat_map(|m| &m.places).flatten().map(|p| p.1.abs().max_element()).fold(1e-3, f32::max);
        // What a stored whole number stands for: the furthest is the largest.
        let scale = far * 4096.0 / 32767.0;
        let kind = if shape.bones.is_empty() { Kind::Rigid } else { Kind::Skin };
        // One in a colour alone may have a UV map with anything in it.
        let plain = |m: &glb::Mesh| {
            let material = m.material.and_then(|at| shape.materials.get(at));
            material.is_none_or(|of| of.picture.is_none() && !worn.iter().any(|w| w.material == of.name))
        };
        let mmats = shape.meshes.iter().zip(&meshes);
        let mmats = mmats.map(|(m, p)| p.mmat(m, Laid::of(m, plain(m))?, (kind, scale), &looks.materials));
        let mmats = mmats.collect::<Result<Vec<_>, _>>()?;
        let mtype = if kind == Kind::Skin { 4 } else { 0 };
        let whole = Model { offset: 0, end: 0, object: model, scale, mtype, flag: 0, zoffs: 0, mmats };
        file.models.insert(model, whole);
        let called = |name: &str| shape.pictures.iter().position(|p| p.name == name).map(|at| looks.pictures[at]);
        let mut alike = BTreeMap::new();
        for Likeness { of, picture, .. } in pictures {
            let texture = called(picture).ok_or_else(|| format!("no picture {picture}"))?;
            alike.insert(of.clone(), texture);
            file.like.insert(picture_of(&file, texture), of.clone());
        }
        for (p, &texture) in shape.pictures.iter().zip(&looks.pictures) {
            alike.entry(whole_name(&p.name).to_string()).or_insert(texture);
        }
        let (bones, nodes) = (bones.collect(), shape.bones.len());
        let of = |mesh: usize| shape.materials.get(shape.meshes[mesh].material?);
        let pieces = Piece::own(&file, model, |mesh| of(mesh).is_some_and(unlit));
        Ok(Figure::made(name, file, bones, nodes, pieces, alike, true))
    }
}

/// A name without the `.001` Blender gives the second of it.
fn whole_name(name: &str) -> &str {
    let number = |n: &str| n.len() == 3 && n.bytes().all(|b| b.is_ascii_digit());
    name.rsplit_once('.').filter(|(_, n)| number(n)).map_or(name, |(name, _)| name)
}

/// The file and the picture of the disc's the material called `name` is drawn
/// with, if it says so: `town02+TEX_sr2obj_3`, and other words after it.
pub fn disc_picture(name: &str) -> Option<(&str, &str)> {
    let words = whole_name(name).split_whitespace();
    words
        .filter_map(|word| word.split_once('+'))
        .find(|(file, picture)| !file.is_empty() && picture.starts_with("TEX_"))
}

/// Whether no light falls on `m`: its file says so, or its name has the word
/// `Unlit`, since Blender writes no material as such a one with its picture.
fn unlit(m: &glb::Material) -> bool {
    m.unlit || m.name.split(|c: char| !c.is_alphanumeric()).any(|word| word.eq_ignore_ascii_case("unlit"))
}

fn picture_of(file: &File, texture: u32) -> String {
    file.texture(texture).and_then(|t| file.picture(texture, t.clut)).unwrap_or_default()
}

/// A mesh's vertices in the spaces of the bones they are on, or in the
/// model's own.
struct Placed {
    /// Each vertex's bones: which, where it is, how it faces, how much of it,
    /// 256 in all.
    places: Vec<Vec<(u8, Vec3, Vec3, u16)>>,
}

impl Placed {
    /// `from` is to each bone's space from the shape's in the game's axes.
    fn of(m: &glb::Mesh, from: &[Mat4], to_game: Mat3) -> Result<Placed, String> {
        let vertex = |v: &glb::Vertex| {
            let (place, normal) = (to_game * v.place * METRE, to_game * v.normal);
            if from.is_empty() {
                return vec![(0, place, normal, 256)];
            }
            let on = shares(&v.on).into_iter().map(|(b, share)| {
                let from = &from[b];
                (b as u8, from.transform_point3(place), from.transform_vector3(normal), share)
            });
            on.collect()
        };
        let places: Vec<Vec<_>> = m.vertices.iter().map(vertex).collect();
        if places.iter().any(Vec::is_empty) {
            return Err(format!("the mesh {} has a vertex on no bone", m.name));
        }
        Ok(Placed { places })
    }

    fn mmat(&self, m: &glb::Mesh, laid: Laid, (kind, scale): (Kind, f32), materials: &[u32]) -> Result<Mmat, String> {
        let mut mm = Mmat::new(kind);
        mm.material = m.material.and_then(|m| materials.get(m)).copied();
        (mm.fine, mm.uvs, mm.triangles) = (true, laid.sts, laid.triangles);
        let places = laid.vertices.iter().map(|&i| &self.places[i]);
        let place = |p: Vec3| (p * 4096.0 / scale).round().to_array().map(|c| c as i16);
        let normal = |n: Vec3| (n * 64.0).round().to_array().map(|c| c as i8);
        if kind == Kind::Skin {
            let entry = |&(slot, p, n, weight): &(u8, Vec3, Vec3, u16)| SkinEntry {
                slot,
                weight,
                position: place(p),
                normal: normal(n),
            };
            mm.skin = places.map(|on| on.iter().map(entry).collect()).collect();
        } else {
            (mm.positions, mm.normals) = places.flatten().map(|p| (place(p.1), normal(p.2))).unzip();
            mm.colours = laid.vertices.iter().filter_map(|&i| m.colours.get(i)).map(|&c| kept_colour(c)).collect();
        }
        Ok(mm)
    }
}

/// A mesh's triangles with where its vertices are in its picture, as the game
/// counts, from the bottom up, moved by whole repeats to where they can be
/// kept: a vertex is there once for each move its triangles need.
struct Laid {
    vertices: Vec<usize>,
    sts: Vec<[u16; 2]>,
    triangles: Vec<[u32; 3]>,
}

impl Laid {
    /// Of `m`, which is `plain` where it has no picture.
    fn of(m: &glb::Mesh, plain: bool) -> Result<Laid, String> {
        let up = |i: usize| if plain { Vec2::ZERO } else { Vec2::new(m.vertices[i].st[0], 1.0 - m.vertices[i].st[1]) };
        // What moves the middle of these to within half a repeat of 0.
        let middle = |all: &mut dyn Iterator<Item = usize>| {
            let of = all.map(up).map(|st| (st, st)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)));
            let (least, most) = of.unwrap_or_default();
            ((most - least).max_element() <= REPEATS - 1.0).then(|| ((least + most) / 2.0).round())
        };
        let kept = |i: usize, middle: Vec2| ((up(i) - middle) * FINE).round().to_array().map(|c| c as i16 as u16);
        if let Some(all) = middle(&mut (0..m.vertices.len())) {
            let vertices: Vec<usize> = (0..m.vertices.len()).collect();
            let sts = vertices.iter().map(|&i| kept(i, all)).collect();
            return Ok(Laid { vertices, sts, triangles: m.triangles.clone() });
        }
        let mut laid = Laid { vertices: Vec::new(), sts: Vec::new(), triangles: Vec::new() };
        let mut there: HashMap<(u32, [u16; 2]), u32> = HashMap::new();
        for t in &m.triangles {
            let by = middle(&mut t.iter().map(|&i| i as usize)).ok_or_else(|| {
                let most = REPEATS as u32 - 1;
                format!("a triangle of the mesh {} has its picture more than {most} times across", m.name)
            })?;
            laid.triangles.push(t.map(|i| {
                let st = kept(i as usize, by);
                *there.entry((i, st)).or_insert_with(|| {
                    laid.vertices.push(i as usize);
                    laid.sts.push(st);
                    laid.sts.len() as u32 - 1
                })
            }));
        }
        Ok(laid)
    }
}

/// How much of 256 each bone has of a vertex; what rounding leaves is the
/// largest's.
fn shares(on: &[(usize, f32)]) -> Vec<(usize, u16)> {
    let mut all: Vec<(usize, i32)> = on.iter().map(|&(b, w)| (b, (w * 256.0).round() as i32)).collect();
    let left = 256 - all.iter().map(|a| a.1).sum::<i32>();
    if let Some(most) = all.iter_mut().max_by_key(|a| a.1) {
        most.1 += left;
    }
    all.into_iter().filter(|a| a.1 > 0).map(|(b, w)| (b, w as u16)).collect()
}

/// A shape's materials and pictures as objects of a file.
struct Looks {
    materials: Vec<u32>,
    /// Each picture's texture: that of the first material that has it.
    pictures: Vec<u32>,
}

/// A file with the materials of `shape` and its pictures, those that are
/// `worn` with the disc's, and nothing else.
fn with_pictures(shape: &glb::Shape, worn: &[Worn]) -> Result<(File, Looks), String> {
    let mut file = File {
        ccs: Ccs::empty(),
        scene: Scene::default(),
        models: HashMap::new(),
        textures: Vec::new(),
        cluts: HashMap::new(),
        like: BTreeMap::new(),
        own: HashMap::new(),
    };
    // Object 0 is none at all.
    file.ccs.add_object("");
    let read = |p: &glb::Picture| read(p).map_err(|e| format!("the picture {}: {e}", p.name));
    let pictures = shape.pictures.iter().map(read).collect::<Result<Vec<_>, _>>()?;
    let mut looks = Looks { materials: Vec::new(), pictures: vec![0; pictures.len()] };
    let mut taken: HashMap<(&str, *const File), u32> = HashMap::new();
    for m in &shape.materials {
        if let Some(Worn { picture, file: from, .. }) = worn.iter().find(|w| w.material == m.name) {
            let key = (picture.as_str(), Arc::as_ptr(from));
            let there = taken.get(&key).copied();
            match there.map_or_else(|| take_texture(&mut file, Some(from), picture), Ok) {
                Ok(texture) => {
                    taken.insert(key, texture);
                    looks.materials.push(add_material(&mut file, m, texture));
                    continue;
                }
                // It is drawn as it looks without.
                Err(why) => tracing::warn!("the material {}: {why}", m.name),
            }
        }
        let name = m.picture.map_or(&m.name, |p| &shape.pictures[p].name);
        // The least the alpha may be, 128 all of it, as the game's are.
        let aref = match m.alpha {
            glb::Alpha::Unused => 0,
            glb::Alpha::Cut(at) => (at * 128.0).round().clamp(1.0, 128.0) as u8,
            glb::Alpha::Blends => 1,
        };
        let texture =
            add_texture(&mut file, name, painted(m, m.picture.map(|p| &pictures[p])), aref, m.clamps == [true; 2]);
        if let Some(first) = m.picture.map(|p| &mut looks.pictures[p]).filter(|t| **t == 0) {
            *first = texture;
        }
        looks.materials.push(add_material(&mut file, m, texture));
    }
    // One no material has may be changed to.
    for (i, p) in shape.pictures.iter().enumerate().filter(|(i, _)| looks.pictures[*i] == 0).collect::<Vec<_>>() {
        let (width, height, mut rgba) = pictures[i].clone();
        flip_rows(&mut rgba, width);
        looks.pictures[i] = add_texture(&mut file, &p.name, Image { width, height, levels: 1, rgba }, 1, false);
    }
    Ok((file, looks))
}

/// `m` into `file` with `texture`: which it is.
fn add_material(file: &mut File, m: &glb::Material, texture: u32) -> u32 {
    let material = file.ccs.add_object(&format!("MAT_{}", m.name));
    let transparency = if m.alpha == glb::Alpha::Unused { 1.0 } else { m.colour.w };
    file.scene.materials.insert(material, Material { texture, transparency, crop_u: 0, crop_v: 0 });
    material
}

/// `image` into `file` as a texture called `name`: which it is.
fn add_texture(file: &mut File, name: &str, image: Image, aref: u8, clamps: bool) -> u32 {
    let name = name.strip_prefix("TEX_").unwrap_or(name);
    let mut named = |kind: &str| file.ccs.add_object(&format!("{kind}_{name}"));
    let (object, clut) = (named("TEX"), named("CLT"));
    let flag = if clamps { TEX_FLAG_CLAMP } else { 0 };
    let none = Texture { object, clut, blt_group: None, flag, psm: 0, mipmap: 0, aref, tw: 0, th: 0, levels: vec![] };
    file.textures.push(none);
    file.cluts.insert(clut, Clut { object: clut, flag: 0, buf_x: 0, buf_y: 0, colours: Vec::new() });
    file.own.insert(object, image);
    object
}

/// The picture of `m` in its colour, its rows as the game keeps them; or the
/// colour alone.
fn painted(m: &glb::Material, image: Option<&(u32, u32, Vec<u8>)>) -> Image {
    let (width, height, mut rgba) = image.cloned().unwrap_or((1, 1, vec![255; 4]));
    let opaque = m.alpha == glb::Alpha::Unused;
    for t in rgba.as_chunks_mut::<4>().0 {
        for (c, by) in t.iter_mut().zip(shown(m.colour)) {
            *c = (f32::from(*c) * by).round() as u8;
        }
        t[3] = if opaque { 255 } else { t[3] };
    }
    flip_rows(&mut rgba, width);
    Image { width, height, levels: 1, rgba }
}

/// A material's colour as it is seen: glTF has it by the light it gives, its
/// pictures and the game's textures as a screen shows them.
fn shown(colour: Vec4) -> [f32; 3] {
    colour.truncate().clamp(Vec3::ZERO, Vec3::ONE).map(curve).to_array()
}

/// The light `c` as a screen shows it, 1 for 1, and back.
fn curve(c: f32) -> f32 {
    if c <= 0.003_130_8 { c.max(0.0) * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }
}

fn uncurved(c: f32) -> f32 {
    if c <= 0.040_45 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
}

/// A corner's colour as the game keeps one, 128 for 1.
fn kept_colour(c: Vec4) -> [u8; 4] {
    (c.truncate().map(curve).extend(c.w) * 128.0).round().to_array().map(|c| c as u8)
}

/// One of the game's as glTF has it.
fn given_colour(c: [u8; 4]) -> Vec4 {
    let [r, g, b, a] = c.map(|c| f32::from(c) / 128.0);
    Vec3::new(r, g, b).map(uncurved).extend(a)
}

/// A picture as its width, its height and RGBA8, top row first.
fn read(p: &glb::Picture) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    if p.kind == glb::Kind::Png {
        return crate::read_png(Cursor::new(&p.data));
    }
    let colours = zune_jpeg::zune_core::colorspace::ColorSpace::RGBA;
    let options = zune_jpeg::zune_core::options::DecoderOptions::default()
        .jpeg_set_out_colorspace(colours)
        .set_max_width(SIDE)
        .set_max_height(SIDE);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(Cursor::new(&p.data), options);
    let rgba = decoder.decode()?;
    let (width, height) = decoder.dimensions().ok_or("it has no size")?;
    Ok((width as u32, height as u32, rgba))
}

/// The largest side of a JPEG, as of a PNG.
const SIDE: usize = 8192;

/// The model `model` of `file` as a shape: a body at rest on its bones, with
/// the rigid parts it has on them; or a rigid one as it is. None where it draws
/// nothing.
pub fn shape_of(file: &File, model: u32) -> Option<glb::Shape> {
    let nodes = file.scene.model_owner.get(&model).and_then(|&o| file.scene.clump_of(o)).unwrap_or_default();
    let body = rest(file, model);
    let bones = body.as_deref().unwrap_or_default();
    let mut models = vec![model];
    if !bones.is_empty() {
        let on = |m: &u32| file.scene.model_owner.get(m).is_some_and(|o| nodes.contains(o));
        models = file.models.keys().copied().filter(on).collect();
        models.sort_unstable();
    }
    let mut shape = shaped(file, &models, nodes, bones, feet(bones));
    // What the game changes a body to, green for a Kite in red: none of its
    // meshes shows it.
    let others = if bones.is_empty() { Vec::new() } else { crate::pictures_of(&file.ccs).unwrap_or_default() };
    for p in others {
        if shape.pictures.iter().all(|there| there.name != p.name) {
            shape.pictures.push(glb::Picture { data: p.png(), name: p.name, kind: glb::Kind::Png });
        }
    }
    (!shape.meshes.is_empty()).then_some(shape)
}

impl Figure {
    /// A figure of the disc's models as a shape: as it stands by itself
    /// ([`crate::ModelDraw::alone`]).
    pub fn by_itself(&self) -> Option<glb::Shape> {
        let bones = self.moved(Mat4::IDENTITY, |_| None, &self.alone());
        let (objects, models) = self.hung()?;
        let shape = shaped(self.file(), &models, &objects, &bones, 0.0);
        (!shape.meshes.is_empty()).then_some(shape)
    }

    /// A figure of the disc's models as a shape: at rest as the body of
    /// `like`, a file of the game's, and so to be drawn in its place as this
    /// is; its pictures called as those of the game's they stand for.
    pub fn shape(&self, like: &File) -> Option<glb::Shape> {
        let body = like.models.iter().filter(|(_, m)| m.bends()).map(|(&o, _)| o).min()?;
        let (fit, rest) = (self.fit(like, body)?, rest(like, body)?);
        let bones = self.moved(Mat4::IDENTITY, |k| rest.get(k).copied(), &fit);
        let file = self.file();
        let (objects, models) = self.hung()?;
        let mut shape = shaped(file, &models, &objects, &bones, feet(&bones));
        for (name, texture) in self.others(&shape) {
            let (width, height, levels) = file.levels(texture, file.texture(texture)?.clut, false)?;
            let mut rgba = levels.into_iter().next()?;
            flip_rows(&mut rgba, width);
            let data = piney_data::png::encode(width, height, &rgba);
            shape.pictures.push(glb::Picture { name, kind: glb::Kind::Png, data });
        }
        (!shape.meshes.is_empty()).then_some(shape)
    }
}

/// The triangles of `shape` in the game's units and axes, each with its
/// material.
pub fn triangles(shape: &glb::Shape) -> impl Iterator<Item = ([Vec3; 3], Option<&glb::Material>)> {
    let to_game = upright().transpose() * METRE;
    shape.meshes.iter().flat_map(move |m| {
        let of = m.material.and_then(|of| shape.materials.get(of));
        let place = move |i: u32| Some(to_game * m.vertices.get(i as usize)?.place);
        m.triangles.iter().filter_map(move |&[a, b, c]| Some(([place(a)?, place(b)?, place(c)?], of)))
    })
}

/// Where the feet of a body with `bones` are: on the ground, where a program
/// shows it.
pub(crate) fn feet(bones: &[Mat4]) -> f32 {
    bones.iter().map(|m| m.w_axis.z).reduce(f32::min).unwrap_or(0.0)
}

/// `models` of `file` as a shape on the objects `nodes`, whose `bones` stand
/// so; or as they are, on none. What is `low` high is on its ground.
fn shaped(file: &File, models: &[u32], nodes: &[u32], bones: &[Mat4], low: f32) -> glb::Shape {
    let to_shape = to_shape(low);
    let shape = glb::Shape { bones: skeleton(file, nodes, bones, low), ..glb::Shape::default() };
    let mut look = Look { file, shape, materials: HashMap::new() };
    for &m in models {
        look.model(m, nodes, bones, to_shape);
    }
    look.shape
}

/// From the game's space to a shape's, what is `low` high there being on its
/// ground.
pub(crate) fn to_shape(low: f32) -> Mat4 {
    Mat4::from_mat3(upright() / METRE) * Mat4::from_translation(Vec3::NEG_Z * low)
}

/// The objects `nodes` of `file` as a shape's bones, where they are at `bones`.
pub(crate) fn skeleton(file: &File, nodes: &[u32], bones: &[Mat4], low: f32) -> Vec<glb::Bone> {
    let bone = |(&node, rest): (&u32, &Mat4)| {
        let turn = Quat::from_mat3(&upright()) * turn_of(*rest) * Quat::from_mat3(&along());
        glb::Bone {
            name: file.ccs.object_name(node).unwrap_or_default().to_string(),
            on: file.scene.parent.get(&node).and_then(|p| nodes.iter().position(|n| n == p)),
            rest: Mat4::from_rotation_translation(turn, to_shape(low).transform_point3(rest.w_axis.truncate())),
        }
    };
    nodes.iter().zip(bones).map(bone).collect()
}

/// A shape as it is put together from a file.
struct Look<'a> {
    file: &'a File,
    shape: glb::Shape,
    /// The shape's, by the file's and whether no light falls on it.
    materials: HashMap<(u32, bool), usize>,
}

impl Look<'_> {
    /// The meshes of `model`, on `bones`, those of `nodes`: one a material,
    /// whichever number the game has it in.
    fn model(&mut self, model: u32, nodes: &[u32], bones: &[Mat4], to_shape: Mat4) {
        let m = &self.file.models[&model];
        let owner = self.file.scene.model_owner.get(&model).and_then(|o| nodes.iter().position(|n| n == o));
        let own = owner.filter(|_| !bones.is_empty());
        let first = self.shape.meshes.len();
        for mm in m.mmats.iter().filter(|mm| mm.kind != Kind::Shadow) {
            let on_one = |bone: Option<usize>, i: usize, place: Vec3| {
                let space = bone.map_or(Mat4::IDENTITY, |b| bones[b]);
                let normal = mm.normals.get(i).map_or(Vec3::ZERO, |&n| piney_data::model::normal(n));
                let on = bone.map(|b| (b, 1.0)).into_iter().collect();
                (space.transform_point3(place), space.transform_vector3(normal), on)
            };
            let vertex = |i: usize| -> (Vec3, Vec3, Vec<(usize, f32)>) {
                match mm.kind {
                    Kind::Skin => {
                        let (mut place, mut normal, mut on) = (Vec3::ZERO, Vec3::ZERO, Vec::new());
                        for e in &mm.skin[i] {
                            let (w, b) = (f32::from(e.weight) / 256.0, usize::from(e.slot));
                            let Some(space) = bones.get(b) else { continue };
                            place += w * space.transform_point3(m.body_position(e.position));
                            normal += w * space.transform_vector3(piney_data::model::normal(e.normal));
                            on.push((b, w));
                        }
                        (place, normal, on)
                    }
                    Kind::Bone => {
                        let bone = mm.slot.map(|s| s as usize).filter(|&s| s < bones.len());
                        on_one(bone, i, m.body_position(mm.positions[i]))
                    }
                    _ => on_one(own, i, m.position(mm.positions[i])),
                }
            };
            let vertices: Vec<glb::Vertex> = (0..mm.vertex_count())
                .map(|i| {
                    let (place, normal, on) = vertex(i);
                    let [s, t] = mm.uvs.get(i).map_or([0.0; 2], |&st| mm.uv(st));
                    let normal = to_shape.transform_vector3(normal).normalize_or_zero();
                    glb::Vertex { place: to_shape.transform_point3(place), normal, st: [s, 1.0 - t], on }
                })
                .collect();
            // The game draws both sides; a strip's triangles face in turns.
            let faces = |t: &[u32; 3]| -> Option<[u32; 3]> {
                let [a, b, c] = t.map(|i| vertices.get(i as usize));
                let (a, b, c) = (a?, b?, c?);
                let out = (b.place - a.place).cross(c.place - a.place);
                if out == Vec3::ZERO {
                    return None;
                }
                Some(if out.dot(a.normal + b.normal + c.normal) < 0.0 { [t[0], t[2], t[1]] } else { *t })
            };
            let triangles: Vec<_> = mm.triangles.iter().filter_map(faces).collect();
            if triangles.is_empty() {
                continue;
            }
            // The game lights none whose corners have colours.
            let colours: Vec<Vec4> = mm.colours.iter().map(|&c| given_colour(c)).collect();
            let material = mm.material.and_then(|m| self.material(m, !colours.is_empty()));
            let of_it = self.shape.meshes[first..].iter_mut().find(|mesh| mesh.material == material);
            if let Some(mesh) = of_it {
                let there = mesh.vertices.len() as u32;
                mesh.vertices.extend(vertices);
                mesh.colours.extend(colours);
                mesh.triangles.extend(triangles.into_iter().map(|t| t.map(|i| i + there)));
                continue;
            }
            let name = self.file.ccs.object_name(model).unwrap_or_default().to_string();
            self.shape.meshes.push(glb::Mesh { name, material, vertices, colours, triangles });
        }
    }

    /// The material `m` of the file, its picture with it.
    fn material(&mut self, m: u32, unlit: bool) -> Option<usize> {
        if let Some(&there) = self.materials.get(&(m, unlit)) {
            return Some(there);
        }
        let of = self.file.scene.materials.get(&m)?;
        let texture = self.file.texture(of.texture)?;
        let name = self.file.picture(texture.object, texture.clut)?;
        // One that stands for a picture of the game's is called as that is.
        let name = self.file.like.get(&name).cloned().unwrap_or(name);
        let (width, height, levels) = self.file.levels(texture.object, texture.clut, false)?;
        let mut rgba = levels.into_iter().next()?;
        flip_rows(&mut rgba, width);
        let alphas = || rgba.as_chunks::<4>().0.iter().map(|t| t[3]);
        let alpha = match texture.aref {
            _ if of.transparency < 1.0 => glb::Alpha::Blends,
            _ if alphas().all(|a| a == 255) => glb::Alpha::Unused,
            aref if aref > 0 || alphas().all(|a| a == 0 || a == 255) => {
                glb::Alpha::Cut(f32::from(aref.clamp(1, 128)) / 128.0)
            }
            _ => glb::Alpha::Blends,
        };
        let there = self.shape.pictures.iter().position(|p| p.name == name);
        let picture = there.unwrap_or_else(|| {
            let data = piney_data::png::encode(width, height, &rgba);
            self.shape.pictures.push(glb::Picture { name, kind: glb::Kind::Png, data });
            self.shape.pictures.len() - 1
        });
        self.shape.materials.push(glb::Material {
            name: self.file.ccs.object_name(m).unwrap_or_default().to_string(),
            picture: Some(picture),
            colour: Vec4::new(1.0, 1.0, 1.0, of.transparency),
            alpha,
            clamps: [texture.flag & TEX_FLAG_CLAMP != 0; 2],
            unlit,
        });
        self.materials.insert((m, unlit), self.shape.materials.len() - 1);
        Some(self.shape.materials.len() - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mesh(sts: &[[f32; 2]], triangles: &[[u32; 3]]) -> glb::Mesh {
        let vertex = |&st: &[f32; 2]| glb::Vertex { place: Vec3::ZERO, normal: Vec3::Z, st, on: Vec::new() };
        let vertices = sts.iter().map(vertex).collect();
        glb::Mesh { name: "floor".into(), vertices, triangles: triangles.to_vec(), ..glb::Mesh::default() }
    }

    /// Each triangle has the piece of its picture it had, whole repeats off.
    #[test]
    fn a_picture_repeats_as_often_as_it_did() {
        let across = |n: f32| [[n, 0.25], [n + 1.5, 0.25], [n, 0.75]];
        let few = mesh(&across(3.0), &[[0, 1, 2]]);
        let many =
            mesh(&[across(3.0), across(40.0), across(-9.0)].concat(), &[[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 2, 1]]);
        for m in [few, many] {
            let laid = Laid::of(&m, false).unwrap();
            assert_eq!((laid.vertices.len(), laid.triangles.len()), (m.vertices.len(), m.triangles.len()));
            for (t, was) in laid.triangles.iter().zip(&m.triangles) {
                let at = |i: u32| Vec2::from(laid.sts[i as usize].map(|c| f32::from(c as i16) / FINE));
                let by = t.iter().zip(was).map(|(&i, &w)| {
                    assert_eq!(laid.vertices[i as usize], w as usize);
                    let st = m.vertices[w as usize].st;
                    Vec2::new(st[0], 1.0 - st[1]) - at(i)
                });
                let by: Vec<Vec2> = by.collect();
                assert!(by.iter().all(|b| *b == by[0] && *b == b.round()), "{by:?}");
            }
        }
        let far = mesh(&[[0.0, 0.0], [20.0, 0.0], [0.0, 1.0]], &[[0, 1, 2]]);
        assert!(Laid::of(&far, true).is_ok_and(|l| l.sts[0] == l.sts[1]), "no picture, and nowhere in it");
        let why = Laid::of(&far, false).err().unwrap();
        assert_eq!(why, "a triangle of the mesh floor has its picture more than 6 times across");
    }

    #[test]
    fn a_name_says_that_no_light_falls_on_it() {
        let of = |name: &str, unlit| {
            let (name, colour, alpha) = (name.to_string(), Vec4::ONE, glb::Alpha::Unused);
            glb::Material { name, picture: None, colour, alpha, clamps: [false; 2], unlit }
        };
        assert!(["Unlit", "town01+TEX_sr1roa1 unlit.001", "wall_UNLIT"].iter().all(|name| unlit(&of(name, false))));
        assert!(unlit(&of("wall", true)));
        assert!(["", "Sunlit wall", "unlit2"].iter().all(|name| !unlit(&of(name, false))));
    }

    /// The game's colours come back as they were, 128 being 1 in both.
    #[test]
    fn a_corners_colour_is_what_it_was() {
        assert_eq!(given_colour([128; 4]), Vec4::ONE);
        for c in 0..=255 {
            assert_eq!(kept_colour(given_colour([c, 255 - c, 128, c])), [c, 255 - c, 128, c]);
        }
    }

    /// Blender keeps a photograph what it was: a JPEG.
    #[test]
    fn a_jpeg_is_read_as_a_png_is() {
        let jpeg = include_bytes!("../testdata/two-colours.jpg").to_vec();
        let (w, h, rgba) = read(&glb::Picture { name: String::new(), kind: glb::Kind::Jpeg, data: jpeg }).unwrap();
        assert_eq!((w, h, rgba.len()), (16, 8, 16 * 8 * 4));
        let near = |x: usize, to: [u8; 4]| rgba[(3 * 16 + x) * 4..][..4].iter().zip(to).all(|(a, b)| a.abs_diff(b) < 8);
        assert!(near(2, [230, 120, 20, 255]) && near(13, [20, 60, 200, 255]), "{:?}", &rgba[3 * 64..4 * 64]);
        assert!(read(&glb::Picture { name: String::new(), kind: glb::Kind::Jpeg, data: vec![0xff, 0xd8, 3] }).is_err());
    }

    #[test]
    fn the_shares_of_a_vertex_are_256() {
        assert_eq!(shares(&[(4, 1.0)]), [(4, 256)]);
        assert_eq!(shares(&[(1, 0.333), (2, 0.333), (3, 0.334)]).iter().map(|s| s.1).sum::<u16>(), 256);
        assert_eq!(shares(&[(1, 0.999), (2, 0.001)]), [(1, 256)]);
    }

    #[test]
    fn blender_s_numbers_are_no_part_of_a_name() {
        assert_eq!(whole_name("OBJ_t0 l thigh.001"), "OBJ_t0 l thigh");
        assert_eq!(whole_name("OBJ_t0 l thigh"), "OBJ_t0 l thigh");
        assert_eq!(whole_name("v1.25"), "v1.25");
    }

    #[test]
    fn a_material_names_a_picture_of_the_discs() {
        let cloth = Some(("town02", "TEX_sr2obj_3"));
        assert_eq!(disc_picture("town02+TEX_sr2obj_3"), cloth);
        assert_eq!(disc_picture("Awning town02+TEX_sr2obj_3 Wood.002"), cloth);
        for name in ["", "Wood", "TEX_sr2obj_3", "+TEX_sr2obj_3", "red+white"] {
            assert_eq!(disc_picture(name), None, "{name}");
        }
    }

    /// Every body of the disc `PINEY_ISO` written out and read back, in the
    /// first pose of each of its animations: how far each vertex is from where
    /// the game has it, in the game's units (Kite is 160 high).
    #[test]
    #[ignore = "reads the disc PINEY_ISO"]
    fn every_body_stands_as_it_did() {
        let mut disc = piney_data::iso::Iso::open(std::env::var("PINEY_ISO").unwrap()).unwrap();
        let archive = piney_data::archive::Archive::read(&mut disc, &piney_data::archive::Origin::Data).unwrap();
        let (mut all, mut far) = (Vec::new(), Vec::new());
        for m in archive.members() {
            let Ok(file) = archive.inflate(m).and_then(File::read) else { continue };
            let Some(body) = file.models.iter().filter(|(_, m)| m.bends()).map(|(&o, _)| o).min() else { continue };
            let shape = piney_glb::read(&piney_glb::write(&shape_of(&file, body).unwrap())).unwrap();
            let figure = Figure::of(&m.stem(), &shape, &[], &[]).unwrap();
            let fit = figure.fit(&file, body).unwrap();
            let nodes = file.scene.clump_of(file.scene.model_owner[&body]).unwrap();
            let on: Vec<_> =
                nodes.iter().map(|o| nodes.iter().position(|n| Some(n) == file.scene.parent.get(o))).collect();
            let own = figure.file().models.values().next().unwrap();
            let on_it = |m: &u32| file.scene.model_owner.get(m).is_some_and(|o| nodes.contains(o));
            let mut parts: Vec<u32> = file.models.keys().copied().filter(on_it).collect();
            parts.sort_unstable();
            let mut apart = Vec::new();
            for first in file.scene.animes.iter().filter_map(|a| file.scene.anime_frame0(&file.ccs, a).ok()) {
                let mut posed = vec![Mat4::IDENTITY; nodes.len()];
                for i in crate::figure::in_order(&on) {
                    let place = first.get(&nodes[i]).map_or(Mat4::IDENTITY, piney_data::scene::Transform::matrix);
                    posed[i] = on[i].map_or(Mat4::IDENTITY, |p| posed[p]) * place;
                }
                let mut look = Look { file: &file, shape: glb::Shape::default(), materials: HashMap::new() };
                parts.iter().for_each(|&m| look.model(m, nodes, &posed, Mat4::IDENTITY));
                let game = look.shape;
                let bones = figure.moved(Mat4::IDENTITY, |k| posed.get(k).copied(), &fit);
                for (mesh, mm) in game.meshes.iter().zip(&own.mmats) {
                    assert_eq!(mesh.vertices.len(), mm.skin.len());
                    for (v, on) in mesh.vertices.iter().zip(&mm.skin) {
                        let part = |e: &SkinEntry| {
                            let at = bones[usize::from(e.slot)].transform_point3(own.body_position(e.position));
                            at * f32::from(e.weight) / 256.0
                        };
                        apart.push((on.iter().map(part).sum::<Vec3>() - v.place).length());
                    }
                }
            }
            apart.sort_by(f32::total_cmp);
            let of = |share: f32| apart.get((apart.len() as f32 * share) as usize).copied().unwrap_or(0.0);
            far.push((of(0.99), of(0.5), apart.last().copied().unwrap_or(0.0), m.stem()));
            all.append(&mut apart);
        }
        all.sort_by(f32::total_cmp);
        far.sort_by(|a, b| b.0.total_cmp(&a.0));
        let of = |share: f32| all[((all.len() - 1) as f32 * share) as usize];
        println!(
            "{} bodies, {} vertices: half within {}, 99 % {}, all {}",
            far.len(),
            all.len(),
            of(0.5),
            of(0.99),
            of(1.0)
        );
        for (most, half, last, name) in far.iter().take(25) {
            println!("{name}: half within {half}, 99 % {most}, all {last}");
        }
    }
}
