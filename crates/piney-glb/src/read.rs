//! A `.glb` read. What Blender's exporter writes is what is looked for; a
//! file of another program's is as good where it keeps to the standard.

use std::collections::HashMap;
use std::fmt;

use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};

use crate::json::{self, Accessor, Gltf, Node, Primitive};
use crate::{Alpha, Bone, Kind, Material, Mesh, Picture, Shape, Vertex};

/// Why a file is no shape, a line for whoever made it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fault(pub(crate) String);

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl std::error::Error for Fault {}

pub(crate) fn fault<T>(why: impl Into<String>) -> Result<T, Fault> {
    Err(Fault(why.into()))
}

/// The most vertices a shape may have: a cut scene's body has 9,000.
const MOST: usize = 1 << 20;

/// What a file may ask for that changes nothing of what is read here.
const HARMLESS: [&str; 2] = ["KHR_texture_transform", "KHR_materials_"];

/// The shape in the file `bytes`.
pub fn read(bytes: &[u8]) -> Result<Shape, Fault> {
    opened(bytes, |r| r.shape())
}

/// What `of` makes of the file `bytes`.
pub(crate) fn opened<T>(bytes: &[u8], of: impl FnOnce(Reader) -> Result<T, Fault>) -> Result<T, Fault> {
    let (text, bin) = chunks(bytes)?;
    let gltf: Gltf = serde_json::from_slice(text).map_err(|e| Fault(format!("its JSON: {e}")))?;
    let asks = gltf.extensions_required.iter().find(|e| !HARMLESS.iter().any(|h| e.starts_with(h)));
    if let Some(e) = asks {
        return fault(format!("it needs {e}: export it without compression"));
    }
    of(Reader { gltf: &gltf, bin, world: placed(&gltf)? })
}

/// The JSON and the binary part.
fn chunks(bytes: &[u8]) -> Result<(&[u8], &[u8]), Fault> {
    if !bytes.starts_with(b"glTF") {
        return fault("it is no .glb file");
    }
    if word(bytes, 4) != Some(2) {
        return fault("it is of another version than glTF 2.0");
    }
    let (mut at, mut text, mut bin) = (12, None, &[][..]);
    while let (Some(long), Some(kind)) = (word(bytes, at), bytes.get(at + 4..at + 8)) {
        let end = (at + 8).checked_add(long as usize).filter(|&end| end <= bytes.len());
        let Some(end) = end else { return fault("the file ends too early") };
        match kind {
            b"JSON" => text = Some(&bytes[at + 8..end]),
            b"BIN\0" => bin = &bytes[at + 8..end],
            _ => {}
        }
        at = end;
    }
    text.map(|t| (t, bin)).ok_or_else(|| Fault("the file has no JSON part".into()))
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?))
}

pub(crate) fn local(n: &Node) -> Mat4 {
    n.matrix.map_or_else(
        || {
            Mat4::from_scale_rotation_translation(
                n.scale.map_or(Vec3::ONE, Vec3::from),
                n.rotation.map_or(Quat::IDENTITY, |q| Quat::from_array(q).normalize()),
                n.translation.map_or(Vec3::ZERO, Vec3::from),
            )
        },
        |m| Mat4::from_cols_array(&m),
    )
}

/// A node of the scene: what it is on, and where it is.
#[derive(Clone, Copy)]
pub(crate) struct Placed {
    pub on: Option<usize>,
    pub world: Mat4,
}

/// The nodes of the file's scene; None for one that is not in it.
fn placed(gltf: &Gltf) -> Result<Vec<Option<Placed>>, Fault> {
    let mut all = vec![None; gltf.nodes.len()];
    let roots = gltf.scenes.get(gltf.scene).map(|s| s.nodes.clone()).unwrap_or_default();
    let mut next: Vec<(usize, Option<usize>)> = roots.into_iter().map(|n| (n, None)).collect();
    while let Some((n, on)) = next.pop() {
        let (Some(node), Some(None)) = (gltf.nodes.get(n), all.get(n)) else {
            return fault(format!("its node {n} is not there, or on two others"));
        };
        let above = on.and_then(|on| all[on]).map_or(Mat4::IDENTITY, |p: Placed| p.world);
        all[n] = Some(Placed { on, world: above * local(node) });
        next.extend(node.children.iter().map(|&c| (c, Some(n))));
    }
    Ok(all)
}

pub(crate) struct Reader<'a> {
    pub gltf: &'a Gltf,
    bin: &'a [u8],
    pub world: Vec<Option<Placed>>,
}

/// The bones, and what of the file each is.
#[derive(Default)]
pub(crate) struct Bones {
    pub all: Vec<Bone>,
    /// By the node.
    pub of: HashMap<usize, usize>,
    /// Each skin's: from its meshes' space to the shape's by each joint.
    skins: Vec<Vec<Mat4>>,
}

impl Reader<'_> {
    fn shape(&self) -> Result<Shape, Fault> {
        let bones = self.bones()?;
        let materials = self.gltf.materials.iter().map(|m| self.material(m)).collect::<Result<_, _>>()?;
        let pictures =
            self.gltf.images.iter().enumerate().map(|(i, m)| self.picture(i, m)).collect::<Result<_, _>>()?;
        let mut meshes = Vec::new();
        for (n, node) in self.gltf.nodes.iter().enumerate() {
            let (Some(at), Some(m)) = (self.world[n], node.mesh) else { continue };
            let Some(mesh) = self.gltf.meshes.get(m) else { return fault(format!("it has no mesh {m}")) };
            let name = if node.name.is_empty() { &mesh.name } else { &node.name };
            for p in mesh.primitives.iter().filter(|p| p.mode >= json::TRIANGLES) {
                let made = self.mesh(name, n, node.skin, at.world, p, &bones);
                meshes.push(made.map_err(|e| Fault(format!("the mesh {name}: {e}")))?);
            }
        }
        if meshes.iter().map(|m| m.vertices.len()).sum::<usize>() > MOST {
            return fault(format!("it has more than {MOST} vertices"));
        }
        meshes.retain(|m| !m.triangles.is_empty());
        if meshes.is_empty() {
            return fault("it has no meshes");
        }
        Ok(Shape { bones: bones.all, meshes, materials, pictures })
    }

    /// The joints of its skins. At rest is as they were bound, whatever pose
    /// the file's nodes are in.
    pub fn bones(&self) -> Result<Bones, Fault> {
        let mut bones = Bones::default();
        for skin in &self.gltf.skins {
            let bound = match skin.inverse_bind_matrices {
                Some(a) => self.floats::<16>(a)?.iter().map(Mat4::from_cols_array).collect(),
                None => vec![Mat4::IDENTITY; skin.joints.len()],
            };
            let world = |j: &usize| self.world.get(*j).copied().flatten().map(|p| p.world);
            let Some(worlds) = skin.joints.iter().map(world).collect::<Option<Vec<_>>>() else {
                return fault("one of its bones is not in the scene");
            };
            if bound.len() < worlds.len() || worlds.is_empty() {
                return fault("its bones are not all bound");
            }
            let space = self.space(&skin.joints, &worlds, &bound);
            let mut to_shape = Vec::new();
            for (&j, bound) in skin.joints.iter().zip(&bound) {
                let rest = space * bound.inverse();
                if !rest.is_finite() {
                    return fault(format!("its bone {} has no size", self.gltf.nodes[j].name));
                }
                let i = *bones.of.entry(j).or_insert_with(|| {
                    bones.all.push(Bone { name: self.gltf.nodes[j].name.clone(), on: None, rest });
                    bones.all.len() - 1
                });
                // Another skin's meshes may be in another space.
                to_shape.push(bones.all[i].rest * *bound);
            }
            bones.skins.push(to_shape);
        }
        for (&j, &i) in &bones.of {
            bones.all[i].on = self.over(j).find_map(|n| bones.of.get(&n).copied());
        }
        Ok(bones)
    }

    /// The nodes node `n` is on, from the next to the last.
    pub fn over(&self, n: usize) -> impl Iterator<Item = usize> {
        std::iter::successors(self.world[n].and_then(|p| p.on), |&n| self.world[n].and_then(|p| p.on))
    }

    /// Where the space `joints` are bound in is. In a file that is at rest every
    /// joint says the same; in one that is not, it is that of what the
    /// first of them is on, Blender's armature.
    fn space(&self, joints: &[usize], worlds: &[Mat4], bound: &[Mat4]) -> Mat4 {
        let said = |i: usize| worlds[i] * bound[i];
        let first = said(0);
        if (1..worlds.len()).all(|i| said(i).abs_diff_eq(first, 1e-3)) {
            return first;
        }
        let root = joints.iter().find(|&&j| !self.over(j).any(|n| joints.contains(&n)));
        let on = root.and_then(|&j| self.world[self.world[j]?.on?]);
        on.map_or(Mat4::IDENTITY, |p| p.world)
    }

    fn mesh(
        &self,
        name: &str,
        node: usize,
        skin: Option<usize>,
        world: Mat4,
        p: &Primitive,
        bones: &Bones,
    ) -> Result<Mesh, Fault> {
        if p.mode != json::TRIANGLES {
            return fault("it is not made of triangles");
        }
        let places = match p.attributes.get("POSITION") {
            Some(&a) => self.floats::<3>(a)?,
            None => return fault("its vertices have no places"),
        };
        let triangles: Vec<[u32; 3]> = match p.indices {
            Some(a) => self.whole(a)?.as_chunks().0.to_vec(),
            None => (0..places.len() as u32).collect::<Vec<_>>().as_chunks().0.to_vec(),
        };
        if triangles.iter().flatten().any(|&i| i as usize >= places.len()) {
            return fault("a triangle has a vertex that is not there");
        }
        let normals = p.attributes.get("NORMAL").map(|&a| self.floats::<3>(a)).transpose()?;
        let normals = normals.unwrap_or_else(|| facing(&places, &triangles));
        let sts = self.sts(p)?;
        let skinned = match skin {
            Some(s) => Some((self.weights(p)?, self.gltf.skins.get(s).zip(bones.skins.get(s)))),
            None => None,
        };
        // One that is on a bone, as a hat is on the head, moves with it.
        let held = || self.over(node).find_map(|n| bones.of.get(&n).copied()).or((!bones.all.is_empty()).then_some(0));
        let vertex = |i: usize| -> Result<Vertex, Fault> {
            let (to_shape, on) = match &skinned {
                None => (world, held().map(|b| (b, 1.0)).into_iter().collect()),
                Some((weights, skin)) => {
                    let Some((skin, to_shape)) = skin else { return fault("it has no such skeleton") };
                    let mut on = Vec::new();
                    for &(joint, w) in weights.get(i).map_or(&[][..], Vec::as_slice) {
                        let Some(j) = skin.joints.get(joint) else { return fault("it is on a bone that is not there") };
                        on.push((bones.of[j], w, to_shape[joint]));
                    }
                    let most = on.iter().max_by(|a, b| a.1.total_cmp(&b.1));
                    let Some(&(_, _, space)) = most else { return fault("a vertex of it is on no bone") };
                    (space, on.into_iter().map(|(b, w, _)| (b, w)).collect())
                }
            };
            let turn = Mat3::from_mat4(to_shape).inverse().transpose();
            Ok(Vertex {
                place: to_shape.transform_point3(places[i].into()),
                normal: (turn * Vec3::from(normals.get(i).copied().unwrap_or_default())).normalize_or_zero(),
                st: sts.get(i).copied().unwrap_or_default(),
                on,
            })
        };
        let vertices = (0..places.len()).map(vertex).collect::<Result<Vec<_>, _>>()?;
        if vertices.iter().any(|v| !v.place.is_finite() || !v.st.iter().all(|c| c.is_finite())) {
            return fault("a vertex of it is nowhere");
        }
        let colours = p.attributes.get("COLOR_0").map(|&a| self.colours(a)).transpose()?.unwrap_or_default();
        if !colours.is_empty() && colours.len() != vertices.len() {
            return fault("not every vertex of it has a colour");
        }
        Ok(Mesh { name: name.to_string(), material: p.material, vertices, colours, triangles })
    }

    /// Where its vertices are in its material's picture; by its first UV map
    /// where that has none, as it may be given one yet.
    fn sts(&self, p: &Primitive) -> Result<Vec<[f32; 2]>, Fault> {
        let material = p.material.and_then(|m| self.gltf.materials.get(m));
        let picture = material.and_then(|m| m.pbr_metallic_roughness.base_color_texture.as_ref());
        let Some(picture) = picture else {
            return p.attributes.get("TEXCOORD_0").map_or(Ok(Vec::new()), |&a| self.floats::<2>(a));
        };
        let moved = picture.extensions.transform.as_ref();
        let set = moved.and_then(|t| t.tex_coord).unwrap_or(picture.tex_coord);
        let Some(&a) = p.attributes.get(&format!("TEXCOORD_{set}")) else {
            return fault("it has a picture and no UV map");
        };
        let mut sts = self.floats::<2>(a)?;
        if let Some(t) = moved {
            let turn = Vec2::from_angle(-t.rotation);
            for st in &mut sts {
                *st = (turn.rotate(Vec2::from(*st) * Vec2::from(t.scale)) + Vec2::from(t.offset)).into();
            }
        }
        Ok(sts)
    }

    /// The colours in accessor `a`, with an alpha or without.
    fn colours(&self, a: usize) -> Result<Vec<Vec4>, Fault> {
        if self.accessor(a)?.shape == "VEC3" {
            return Ok(self.floats::<3>(a)?.into_iter().map(|c| Vec3::from(c).extend(1.0)).collect());
        }
        Ok(self.floats::<4>(a)?.into_iter().map(Vec4::from).collect())
    }

    /// The joints of each vertex that move it, 1 in all.
    fn weights(&self, p: &Primitive) -> Result<Vec<Vec<(usize, f32)>>, Fault> {
        let mut all: Vec<Vec<(usize, f32)>> = Vec::new();
        for set in 0.. {
            let of = |what: &str| p.attributes.get(&format!("{what}_{set}")).copied();
            let (Some(joints), Some(weights)) = (of("JOINTS"), of("WEIGHTS")) else { break };
            let (joints, weights) = (self.whole(joints)?, self.floats::<4>(weights)?);
            all.resize(weights.len().max(all.len()), Vec::new());
            for ((on, js), ws) in all.iter_mut().zip(joints.as_chunks::<4>().0).zip(&weights) {
                on.extend(js.iter().map(|&j| j as usize).zip(*ws).filter(|(_, w)| *w > 0.0));
            }
        }
        for on in &mut all {
            let sum: f32 = on.iter().map(|(_, w)| w).sum();
            on.iter_mut().for_each(|(_, w)| *w /= sum);
        }
        Ok(all)
    }

    fn material(&self, m: &json::Material) -> Result<Material, Fault> {
        let surface = &m.pbr_metallic_roughness;
        let texture = surface.base_color_texture.as_ref().and_then(|t| self.gltf.textures.get(t.index));
        let sampler = texture.and_then(|t| self.gltf.samplers.get(t.sampler?));
        Ok(Material {
            name: m.name.clone(),
            picture: texture.and_then(|t| t.source).filter(|&i| i < self.gltf.images.len()),
            colour: surface.base_color_factor.map_or(Vec4::ONE, Vec4::from),
            alpha: match m.alpha_mode.as_deref() {
                Some("MASK") => Alpha::Cut(m.alpha_cutoff.unwrap_or(0.5)),
                Some("BLEND") => Alpha::Blends,
                _ => Alpha::Unused,
            },
            clamps: sampler.map_or([false; 2], |s| [s.wrap_s, s.wrap_t].map(|w| w == json::CLAMP)),
            unlit: m.extensions.unlit.is_some(),
        })
    }

    fn picture(&self, i: usize, m: &json::Image) -> Result<Picture, Fault> {
        let of = self.gltf.textures.iter().find(|t| t.source == Some(i)).map(|t| t.name.as_str());
        let name = [m.name.as_str(), of.unwrap_or_default()].into_iter().find(|n| !n.is_empty());
        let name = name.map_or_else(|| format!("picture {i}"), str::to_string);
        let kind = match m.mime_type.as_str() {
            "image/png" => Kind::Png,
            "image/jpeg" => Kind::Jpeg,
            "" if m.uri.is_some() => return fault(format!("the picture {name} is a file of its own, not in the .glb")),
            other => return fault(format!("the picture {name} is {other}: a PNG or a JPEG is taken")),
        };
        let Some(view) = m.buffer_view else { return fault(format!("the picture {name} is not in the file")) };
        Ok(Picture { name, kind, data: self.view(view)?.0.to_vec() })
    }

    /// The bytes of view `v`, and how far apart its elements are, if it says.
    fn view(&self, v: usize) -> Result<(&[u8], Option<usize>), Fault> {
        let Some(view) = self.gltf.buffer_views.get(v) else { return fault(format!("it has no buffer view {v}")) };
        if view.buffer != 0 || self.gltf.buffers.first().is_some_and(|b| b.uri.is_some()) {
            return fault("its data is in a file of its own: export it as one .glb");
        }
        let end = view.byte_offset.checked_add(view.byte_length);
        let bytes = end.and_then(|end| self.bin.get(view.byte_offset..end));
        bytes.map(|b| (b, view.byte_stride)).ok_or_else(|| Fault("the file ends too early".into()))
    }

    /// The elements of accessor `a`, `each` numbers in one: the bytes of each
    /// number, `size` of them.
    fn elements(&self, a: &Accessor, each: usize) -> Result<impl Iterator<Item = &[u8]>, Fault> {
        let numbers = match a.shape.as_str() {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            "MAT4" => 16,
            other => return fault(format!("it has numbers as {other}")),
        };
        if numbers != each {
            return fault(format!("it has {} where {each} numbers belong", a.shape));
        }
        if a.sparse.is_some() {
            return fault("it has sparse data, which is not read");
        }
        let Some(view) = a.buffer_view else { return fault("it has data that is nowhere") };
        let (bytes, stride) = self.view(view)?;
        let size = match a.component_type {
            5120 | 5121 => 1,
            5122 | 5123 => 2,
            5125 | 5126 => 4,
            other => return fault(format!("it has numbers of the kind {other}")),
        };
        let (long, stride) = (size * each, stride.unwrap_or(size * each));
        let last =
            a.count.checked_sub(1).and_then(|n| n.checked_mul(stride)?.checked_add(a.byte_offset)?.checked_add(long));
        if a.count > MOST * 8 || a.count > 0 && last.is_none_or(|end| end > bytes.len()) {
            return fault("the file ends too early");
        }
        let at = move |i: usize| &bytes[a.byte_offset + i * stride..][..long];
        Ok((0..a.count).flat_map(move |i| at(i).chunks_exact(size)))
    }

    fn accessor(&self, a: usize) -> Result<&Accessor, Fault> {
        self.gltf.accessors.get(a).ok_or_else(|| Fault(format!("it has no accessor {a}")))
    }

    pub fn floats<const N: usize>(&self, a: usize) -> Result<Vec<[f32; N]>, Fault> {
        let a = self.accessor(a)?;
        // A whole number stands for a part of 1.
        let part = |n: f32, most: f32| if a.normalized { (n / most).max(-1.0) } else { n };
        let number = |b: &[u8]| match (a.component_type, b) {
            (5120, &[x]) => part(f32::from(x as i8), 127.0),
            (5121, &[x]) => part(f32::from(x), 255.0),
            (5122, &[x, y]) => part(f32::from(i16::from_le_bytes([x, y])), 32767.0),
            (5123, &[x, y]) => part(f32::from(u16::from_le_bytes([x, y])), 65535.0),
            (5126, &[x, y, z, w]) => f32::from_le_bytes([x, y, z, w]),
            _ => f32::NAN,
        };
        let numbers: Vec<f32> = self.elements(a, N)?.map(number).collect();
        Ok(numbers.as_chunks().0.to_vec())
    }

    /// Whole numbers, one after the other.
    fn whole(&self, a: usize) -> Result<Vec<u32>, Fault> {
        let a = self.accessor(a)?;
        let each = if a.shape == "VEC4" { 4 } else { 1 };
        let number = |b: &[u8]| match *b {
            [x] => u32::from(x),
            [x, y] => u32::from(u16::from_le_bytes([x, y])),
            [x, y, z, w] => u32::from_le_bytes([x, y, z, w]),
            _ => 0,
        };
        Ok(self.elements(a, each)?.map(number).collect())
    }
}

/// The way each vertex faces in a mesh that does not say: as its triangles do.
fn facing(places: &[[f32; 3]], triangles: &[[u32; 3]]) -> Vec<[f32; 3]> {
    let mut all = vec![Vec3::ZERO; places.len()];
    for t in triangles {
        let [a, b, c] = t.map(|i| Vec3::from(places[i as usize]));
        t.iter().for_each(|&i| all[i as usize] += (b - a).cross(c - a));
    }
    all.into_iter().map(|n| n.normalize_or_zero().to_array()).collect()
}
