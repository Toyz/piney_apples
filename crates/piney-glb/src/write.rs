//! A shape as a `.glb`.

use std::collections::BTreeMap;

use glam::{Mat4, Quat, Vec3};
use serde_json::{Value, json};

use crate::json::{CLAMP, TRIANGLES};
use crate::moves::RATE;
use crate::{Alpha, Bone, Kind, Material, Mesh, Move, Shape, Vertex};

const FLOATS: u32 = 5126;
const WHOLE: u32 = 5125;
const HALVES: u32 = 5123;

/// What a material no light falls on says so by.
const UNLIT: &str = "KHR_materials_unlit";

/// `shape` as a file. A mesh's vertices are on four bones each at most, the
/// ones that move them most: more is not read by everyone.
pub fn write(shape: &Shape) -> Vec<u8> {
    write_moving(shape, &[])
}

/// `shape` and what its bones do in `moves` as a file.
pub fn write_moving(shape: &Shape, moves: &[Move]) -> Vec<u8> {
    let mut data = Data::default();
    let Shape { bones, meshes, materials, pictures } = shape;
    // The scene's nodes: the bones, then the meshes, then the skeleton.
    let children = |of: usize| (0..bones.len()).filter(|&b| bones[b].on == Some(of)).collect::<Vec<_>>();
    let mut nodes: Vec<Value> = Vec::new();
    let rest: Vec<Mat4> = bones.iter().map(|b| b.rest).collect();
    for (i, b) in bones.iter().enumerate() {
        let (scale, turn, place) = local(bones, &rest, i);
        let mut node = json!({ "name": b.name, "translation": place.to_array(), "rotation": turn.to_array() });
        if !scale.abs_diff_eq(Vec3::ONE, 1e-4) {
            node["scale"] = json!(scale.to_array());
        }
        nodes.push(with(node, "children", &children(i)));
    }
    let mut objects: Vec<(&str, Vec<Value>)> = Vec::new();
    for m in meshes {
        let made = data.mesh(m, !bones.is_empty());
        match objects.iter_mut().find(|(name, _)| *name == m.name) {
            Some((_, all)) => all.push(made),
            None => objects.push((&m.name, vec![made])),
        }
    }
    let first = nodes.len();
    for (i, (name, _)) in objects.iter().enumerate() {
        let mut node = json!({ "name": name, "mesh": i });
        if !bones.is_empty() {
            node["skin"] = json!(0);
        }
        nodes.push(node);
    }
    let mut roots: Vec<usize> = (first..nodes.len()).collect();
    let mut gltf = json!({
        "asset": { "version": "2.0", "generator": "piney apples" },
        "scene": 0,
        "meshes": objects.iter().map(|(name, all)| json!({ "name": name, "primitives": all })).collect::<Vec<_>>(),
    });
    if !bones.is_empty() {
        let bound: Vec<f32> = bones.iter().flat_map(|b| from(b.rest).to_cols_array()).collect();
        let bound = data.floats(&bound, "MAT4", None);
        let joints: Vec<usize> = (0..bones.len()).collect();
        gltf["skins"] = json!([{ "joints": joints, "inverseBindMatrices": bound }]);
        let held = (0..bones.len()).filter(|&b| bones[b].on.is_none()).collect::<Vec<_>>();
        // The meshes beside it: a skinned one goes by its bones alone.
        roots.push(nodes.len());
        nodes.push(json!({ "name": "Skeleton", "children": held }));
    }
    gltf["scenes"] = json!([{ "nodes": roots }]);
    gltf["nodes"] = nodes.into();
    if materials.iter().any(|m| m.unlit) {
        gltf["extensionsUsed"] = json!([UNLIT]);
    }
    if !materials.is_empty() {
        let (materials, textures, samplers) = surfaces(materials);
        gltf["materials"] = materials.into();
        if !textures.is_empty() {
            (gltf["textures"], gltf["samplers"]) = (textures.into(), samplers.into());
        }
    }
    if !pictures.is_empty() {
        let images = pictures.iter().map(|p| {
            let mime = match p.kind {
                Kind::Png => "image/png",
                Kind::Jpeg => "image/jpeg",
            };
            json!({ "name": p.name, "mimeType": mime, "bufferView": data.view(&p.data, None) })
        });
        gltf["images"] = images.collect::<Vec<_>>().into();
    }
    if !moves.is_empty() {
        gltf["animations"] = moves.iter().map(|m| data.moved(bones, &rest, m)).collect::<Vec<_>>().into();
    }
    (gltf["accessors"], gltf["bufferViews"]) = (data.accessors.into(), data.views.into());
    gltf["buffers"] = json!([{ "byteLength": data.bytes.len() }]);
    file(&gltf, &data.bytes)
}

/// The size, turn and place of bone `i` on the one it is on, all of them being
/// at `world`.
fn local(bones: &[Bone], world: &[Mat4], i: usize) -> (Vec3, Quat, Vec3) {
    let on = bones[i].on.map_or(Mat4::IDENTITY, |on| world[on]);
    (on.inverse() * world[i]).to_scale_rotation_translation()
}

/// `node` with a list, which may not be an empty one.
fn with(mut node: Value, name: &str, list: &[usize]) -> Value {
    if !list.is_empty() {
        node[name] = json!(list);
    }
    node
}

/// The materials, the textures they name and how those repeat.
fn surfaces(materials: &[Material]) -> (Vec<Value>, Vec<Value>, Vec<Value>) {
    let mut textures: BTreeMap<(usize, [bool; 2]), usize> = BTreeMap::new();
    let mut made = Vec::new();
    for m in materials {
        let mut surface =
            json!({ "baseColorFactor": m.colour.to_array(), "metallicFactor": 0.0, "roughnessFactor": 1.0 });
        if let Some(picture) = m.picture {
            let next = textures.len();
            surface["baseColorTexture"] = json!({ "index": *textures.entry((picture, m.clamps)).or_insert(next) });
        }
        let mut material = json!({ "name": m.name, "pbrMetallicRoughness": surface, "doubleSided": true });
        match m.alpha {
            Alpha::Unused => {}
            Alpha::Cut(at) => (material["alphaMode"], material["alphaCutoff"]) = (json!("MASK"), json!(at)),
            Alpha::Blends => material["alphaMode"] = json!("BLEND"),
        }
        if m.unlit {
            material["extensions"] = json!({ UNLIT: {} });
        }
        made.push(material);
    }
    let mut all: Vec<_> = textures.into_iter().collect();
    all.sort_by_key(|&(_, i)| i);
    let texture = |&((picture, _), i): &((usize, [bool; 2]), usize)| json!({ "source": picture, "sampler": i });
    let sampler = |&((_, clamps), _): &((usize, [bool; 2]), usize)| {
        let [s, t] = clamps.map(|c| if c { CLAMP } else { 10497 });
        json!({ "wrapS": s, "wrapT": t })
    };
    (made, all.iter().map(texture).collect(), all.iter().map(sampler).collect())
}

/// The binary part as it grows, and what is in it.
#[derive(Default)]
struct Data {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}

impl Data {
    /// `bytes` put in, at a multiple of 4; `target` says that a card reads
    /// them.
    fn view(&mut self, bytes: &[u8], target: Option<u32>) -> usize {
        let mut view = json!({ "buffer": 0, "byteOffset": self.bytes.len(), "byteLength": bytes.len() });
        if let Some(t) = target {
            view["target"] = json!(t);
        }
        self.bytes.extend_from_slice(bytes);
        self.bytes.resize(self.bytes.len().next_multiple_of(4), 0);
        self.views.push(view);
        self.views.len() - 1
    }

    fn accessor(&mut self, view: usize, kind: u32, shape: &str, count: usize) -> usize {
        self.accessors.push(json!({ "bufferView": view, "componentType": kind, "type": shape, "count": count }));
        self.accessors.len() - 1
    }

    fn floats(&mut self, numbers: &[f32], shape: &str, target: Option<u32>) -> usize {
        let bytes: Vec<u8> = numbers.iter().flat_map(|n| n.to_le_bytes()).collect();
        let view = self.view(&bytes, target);
        let each = match shape {
            "SCALAR" => 1,
            "VEC2" => 2,
            "VEC3" => 3,
            "VEC4" => 4,
            _ => 16,
        };
        self.accessor(view, FLOATS, shape, numbers.len() / each)
    }

    /// `m`, of bones at `rest`, as an animation: of each bone what is not as it
    /// is at rest, one key where it is the same throughout.
    fn moved(&mut self, bones: &[Bone], rest: &[Mat4], m: &Move) -> Value {
        let (mut channels, mut samplers) = (Vec::new(), Vec::new());
        let times: Vec<f32> = (0..m.frames.len()).map(|i| i as f32 / RATE).collect();
        let (all, first) = (self.times(&times), self.times(&times[..1.min(times.len())]));
        for i in 0..bones.len() {
            let (size, turn, place) = local(bones, rest, i);
            let mut keys = [Vec::new(), Vec::new(), Vec::new()];
            let mut last = turn;
            for world in &m.frames {
                let (size, turn, place) = local(bones, world, i);
                // The same turn the way the last was said.
                last = if last.dot(turn) < 0.0 { -turn } else { turn };
                keys[0].extend(place.to_array());
                keys[1].extend(last.to_array());
                keys[2].extend(size.to_array());
            }
            let still = [&place.to_array()[..], &turn.to_array(), &size.to_array()];
            let what = [("translation", "VEC3"), ("rotation", "VEC4"), ("scale", "VEC3")];
            for ((keys, still), (path, shape)) in keys.iter().zip(still).zip(what) {
                let like = |k: &[f32], as_: &[f32]| k.iter().zip(as_).all(|(a, b)| (a - b).abs() < 1e-6);
                let same = |as_: &[f32]| keys.chunks_exact(as_.len()).all(|k| like(k, as_));
                if same(still) {
                    continue;
                }
                let one = same(&keys[..still.len()]);
                let (input, keys) = if one { (first, &keys[..still.len()]) } else { (all, &keys[..]) };
                let output = self.floats(keys, shape, None);
                channels.push(json!({ "sampler": samplers.len(), "target": { "node": i, "path": path } }));
                samplers.push(json!({ "input": input, "output": output, "interpolation": "LINEAR" }));
            }
        }
        json!({ "name": m.name, "channels": channels, "samplers": samplers })
    }

    fn times(&mut self, times: &[f32]) -> usize {
        let made = self.floats(times, "SCALAR", None);
        (self.accessors[made]["min"], self.accessors[made]["max"]) =
            (json!([times.first().unwrap_or(&0.0)]), json!([times.last().unwrap_or(&0.0)]));
        made
    }

    fn mesh(&mut self, m: &Mesh, on_bones: bool) -> Value {
        /// `target` of what a vertex is made of, and of which vertices.
        const ARRAY: Option<u32> = Some(34962);
        const ELEMENTS: Option<u32> = Some(34963);
        fn all<const N: usize>(m: &Mesh, of: impl Fn(&Vertex) -> [f32; N]) -> Vec<f32> {
            m.vertices.iter().flat_map(of).collect()
        }
        let place = self.floats(&all(m, |v| v.place.to_array()), "VEC3", ARRAY);
        let place_of = |v: &Vertex| v.place;
        let least = m.vertices.iter().map(place_of).reduce(Vec3::min).unwrap_or_default();
        let most = m.vertices.iter().map(place_of).reduce(Vec3::max).unwrap_or_default();
        (self.accessors[place]["min"], self.accessors[place]["max"]) =
            (json!(least.to_array()), json!(most.to_array()));
        let mut attributes = json!({
            "POSITION": place,
            "NORMAL": self.floats(&all(m, |v| v.normal.to_array()), "VEC3", ARRAY),
            "TEXCOORD_0": self.floats(&all(m, |v| v.st), "VEC2", ARRAY),
        });
        if !m.colours.is_empty() {
            let colours: Vec<f32> = m.colours.iter().flat_map(|c| c.to_array()).collect();
            attributes["COLOR_0"] = json!(self.floats(&colours, "VEC4", ARRAY));
        }
        if on_bones {
            let four: Vec<[(usize, f32); 4]> = m.vertices.iter().map(four).collect();
            let joints: Vec<u8> = four.iter().flatten().flat_map(|&(b, _)| (b as u16).to_le_bytes()).collect();
            let view = self.view(&joints, ARRAY);
            attributes["JOINTS_0"] = json!(self.accessor(view, HALVES, "VEC4", four.len()));
            let weights: Vec<f32> = four.iter().flatten().map(|&(_, w)| w).collect();
            attributes["WEIGHTS_0"] = json!(self.floats(&weights, "VEC4", ARRAY));
        }
        let indices: Vec<u8> = m.triangles.iter().flatten().flat_map(|i| i.to_le_bytes()).collect();
        let view = self.view(&indices, ELEMENTS);
        let mut made = json!({
            "attributes": attributes,
            "indices": self.accessor(view, WHOLE, "SCALAR", m.triangles.len() * 3),
            "mode": TRIANGLES,
        });
        if let Some(material) = m.material {
            made["material"] = json!(material);
        }
        made
    }
}

/// The four bones that move `v` most, 1 in all.
fn four(v: &Vertex) -> [(usize, f32); 4] {
    // Each once, and none that has no part in it.
    let mut each: BTreeMap<usize, f32> = BTreeMap::new();
    for &(b, w) in v.on.iter().filter(|(_, w)| *w > 0.0) {
        *each.entry(b).or_default() += w;
    }
    let mut on: Vec<(usize, f32)> = each.into_iter().collect();
    on.sort_by(|a, b| b.1.total_cmp(&a.1));
    on.resize(4, (0, 0.0));
    let sum: f32 = on.iter().map(|(_, w)| w).sum();
    let share = |(b, w): (usize, f32)| if sum > 0.0 { (b, w / sum) } else { (b, w) };
    [on[0], on[1], on[2], on[3]].map(share)
}

/// From where a bone at `rest` is to its own space, its last row as exact as
/// readers want it.
fn from(rest: Mat4) -> Mat4 {
    let mut from = rest.inverse();
    for (axis, last) in
        [&mut from.x_axis, &mut from.y_axis, &mut from.z_axis, &mut from.w_axis].into_iter().zip([0.0, 0.0, 0.0, 1.0])
    {
        axis.w = last;
    }
    from
}

fn file(gltf: &Value, bytes: &[u8]) -> Vec<u8> {
    let mut text = gltf.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    let long = 12 + 8 + text.len() + 8 + bytes.len();
    let mut out = Vec::with_capacity(long);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(long as u32).to_le_bytes());
    for (kind, part) in [(b"JSON", &text[..]), (b"BIN\0", bytes)] {
        out.extend_from_slice(&(part.len() as u32).to_le_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(part);
    }
    out
}
