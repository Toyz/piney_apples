use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use glam::{Mat4, Quat, Vec3, Vec4};

use super::*;

fn bone(name: &str, on: Option<usize>, rest: Mat4) -> Bone {
    Bone { name: name.into(), on, rest }
}

fn vertex(place: [f32; 3], st: [f32; 2], on: &[(usize, f32)]) -> Vertex {
    Vertex { place: place.into(), normal: Vec3::Y, st, on: on.to_vec() }
}

/// An arm of two bones, a mesh over both and one on the second alone.
fn arm() -> Shape {
    let upper = Mat4::from_rotation_translation(Quat::from_rotation_z(FRAC_PI_4), Vec3::new(0.0, 1.0, 0.0));
    let lower = upper * Mat4::from_rotation_translation(Quat::from_rotation_x(0.3), Vec3::new(0.5, 0.0, 0.0));
    let sleeve = Mesh {
        name: "sleeve".into(),
        material: Some(0),
        vertices: vec![
            vertex([0.0, 1.0, 0.0], [0.0, 0.0], &[(0, 1.0)]),
            vertex([0.4, 1.3, 0.1], [1.0, 0.25], &[(0, 0.75), (1, 0.25)]),
            vertex([0.6, 1.5, 0.0], [0.5, 1.0], &[(1, 1.0)]),
        ],
        colours: vec![Vec4::ONE, Vec4::new(0.5, 0.25, 0.125, 1.0), Vec4::ZERO],
        triangles: vec![[0, 1, 2], [2, 1, 0]],
    };
    let mut hand = Mesh {
        name: "hand".into(),
        material: Some(1),
        vertices: [[0.7, 1.6, 0.0], [0.8, 1.6, 0.0], [0.7, 1.7, 0.0]]
            .map(|p| vertex(p, [0.0; 2], &[(1, 1.0)]))
            .to_vec(),
        ..Mesh::default()
    };
    hand.triangles.push([0, 1, 2]);
    let material = |name: &str, picture, alpha, clamps| Material {
        name: name.into(),
        picture,
        colour: Vec4::new(1.0, 0.5, 0.25, 1.0),
        alpha,
        clamps,
        unlit: picture.is_none(),
    };
    Shape {
        bones: vec![bone("upper", None, upper), bone("lower", Some(0), lower)],
        meshes: vec![sleeve, hand],
        materials: vec![
            material("cloth", Some(0), Alpha::Cut(0.5), [true, false]),
            material("skin", None, Alpha::Blends, [false; 2]),
        ],
        pictures: vec![Picture { name: "TEX_cloth".into(), kind: Kind::Png, data: b"not looked at".to_vec() }],
    }
}

/// `a` and `b` are the same but for what floats lose.
fn same(a: &Shape, b: &Shape) {
    assert_eq!((&a.materials, &a.pictures), (&b.materials, &b.pictures));
    assert_eq!((a.bones.len(), a.meshes.len()), (b.bones.len(), b.meshes.len()));
    for (a, b) in a.bones.iter().zip(&b.bones) {
        assert_eq!((&a.name, a.on), (&b.name, b.on));
        assert!(a.rest.abs_diff_eq(b.rest, 1e-5), "{}: {:?} {:?}", a.name, a.rest, b.rest);
    }
    for (a, b) in a.meshes.iter().zip(&b.meshes) {
        assert_eq!((&a.name, a.material, &a.triangles), (&b.name, b.material, &b.triangles));
        assert_eq!(a.colours, b.colours);
        assert_eq!(a.vertices.len(), b.vertices.len());
        for (a, b) in a.vertices.iter().zip(&b.vertices) {
            assert!(a.place.abs_diff_eq(b.place, 1e-5) && a.normal.abs_diff_eq(b.normal, 1e-5), "{a:?} {b:?}");
            assert_eq!((a.st, &a.on), (b.st, &b.on));
        }
    }
}

#[test]
fn a_shape_is_written_and_read() {
    let shape = arm();
    same(&shape, &read(&write(&shape)).unwrap());
    // One without bones, its vertices on none.
    let mut plain = Shape { bones: Vec::new(), ..shape };
    plain.meshes.iter_mut().flat_map(|m| &mut m.vertices).for_each(|v| v.on.clear());
    same(&plain, &read(&write(&plain)).unwrap());
}

/// `shape` written, and its JSON as `change` leaves it.
fn changed(shape: &Shape, change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    changed_file(&write(shape), change)
}

fn changed_file(bytes: &[u8], change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let long = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let mut gltf = serde_json::from_slice(&bytes[20..20 + long]).unwrap();
    change(&mut gltf);
    let mut text = gltf.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    [&bytes[..12], &(text.len() as u32).to_le_bytes(), b"JSON", &text, &bytes[20 + long..]].concat()
}

/// A file saved in a pose has its rest in what its bones are bound by; what
/// the skeleton itself is on counts either way.
#[test]
fn a_pose_is_not_the_rest() {
    let shape = arm();
    let posed = changed(&shape, |g| g["nodes"][1]["rotation"] = serde_json::json!([0.0, 0.0, 1.0, 0.0]));
    same(&shape, &read(&posed).unwrap());
    let large = changed(&shape, |g| {
        let last = g["nodes"].as_array().unwrap().len() - 1;
        g["nodes"][last]["scale"] = serde_json::json!([2.0, 2.0, 2.0]);
    });
    let large = read(&large).unwrap();
    assert!(large.meshes[0].vertices[1].place.abs_diff_eq(Vec3::new(0.8, 2.6, 0.2), 1e-5));
    assert!(large.bones[1].rest.w_axis.abs_diff_eq((shape.bones[1].rest.w_axis * 2.0).with_w(1.0), 1e-5));
}

/// A mesh put on a bone, with no weights of its own, is moved by that one.
#[test]
fn a_mesh_on_a_bone_is_the_bones() {
    let shape = arm();
    let hat = changed(&shape, |g| {
        // The hand's node, off the scene and onto the lower bone.
        g["nodes"][3].as_object_mut().unwrap().remove("skin");
        g["nodes"][3]["translation"] = serde_json::json!([0.0, 0.1, 0.0]);
        g["nodes"][1]["children"] = serde_json::json!([3]);
        g["scenes"][0]["nodes"] = serde_json::json!([2, 4]);
    });
    let hat = read(&hat).unwrap();
    let hand = &hat.meshes[1];
    assert!(hand.vertices.iter().all(|v| v.on == [(1, 1.0)]));
    let at = shape.bones[1].rest.transform_point3(Vec3::new(0.7, 1.7, 0.0));
    assert!(hand.vertices[0].place.abs_diff_eq(at, 1e-5), "{:?} {at:?}", hand.vertices[0]);
}

#[test]
fn a_picture_may_be_moved_on_its_material() {
    let moved = changed(&arm(), |g| {
        let texture = &mut g["materials"][0]["pbrMetallicRoughness"]["baseColorTexture"];
        let by = serde_json::json!({ "offset": [0.5, 0.0], "rotation": FRAC_PI_2, "scale": [2.0, 1.0] });
        texture["extensions"] = serde_json::json!({ "KHR_texture_transform": by });
    });
    let st = read(&moved).unwrap().meshes[0].vertices[1].st;
    // (1, 0.25) scaled is (2, 0.25), turned (0.25, -2).
    assert!((st[0] - 0.75).abs() < 1e-5 && (st[1] + 2.0).abs() < 1e-5, "{st:?}");
}

#[test]
fn a_uv_map_is_there_without_a_picture() {
    let bare = changed(&arm(), |g| {
        g["materials"][0]["pbrMetallicRoughness"].as_object_mut().unwrap().remove("baseColorTexture");
    });
    let of = |bytes: &[u8]| read(bytes).unwrap().meshes[0].vertices.iter().map(|v| v.st).collect::<Vec<_>>();
    assert_eq!(of(&bare), of(&write(&arm())));
}

#[test]
fn what_is_wrong_is_said() {
    let shape = arm();
    let why = |bytes: &[u8]| read(bytes).unwrap_err().to_string();
    let of = |change: fn(&mut serde_json::Value)| why(&changed(&shape, change));
    assert_eq!(why(b"PK"), "it is no .glb file");
    let bytes = write(&shape);
    assert_eq!(why(&bytes[..bytes.len() - 8]), "the file ends too early");
    let compressed = of(|g| g["extensionsRequired"] = serde_json::json!(["KHR_draco_mesh_compression"]));
    assert_eq!(compressed, "it needs KHR_draco_mesh_compression: export it without compression");
    assert_eq!(
        of(|g| {
            let image = g["images"][0].as_object_mut().unwrap();
            image.remove("mimeType");
            image.insert("uri".into(), "cloth.png".into());
        }),
        "the picture TEX_cloth is a file of its own, not in the .glb"
    );
    assert_eq!(of(|g| g["meshes"] = serde_json::json!([])), "it has no mesh 0");
    assert_eq!(
        of(|g| {
            g["meshes"][0]["primitives"][0]["attributes"].as_object_mut().unwrap().remove("TEXCOORD_0");
        }),
        "the mesh sleeve: it has a picture and no UV map"
    );
    // A ring of nodes ends.
    assert!(of(|g| g["nodes"][1]["children"] = serde_json::json!([0])).contains("on two others"));
}

/// Whatever is in a file, reading it ends in a shape or a fault.
#[test]
fn a_broken_file_is_a_fault() {
    let bytes = write(&arm());
    for at in 0..bytes.len() {
        for with in [0, 0xff, bytes[at] ^ 1] {
            let mut broken = bytes.clone();
            broken[at] = with;
            let _ = read(&broken);
        }
    }
}

/// The arm waved: the upper bone turns and moves, the lower stays on it, and
/// is another size in the second movement.
fn waved(shape: &Shape) -> Vec<Move> {
    let lower = shape.bones[0].rest.inverse() * shape.bones[1].rest;
    let at = |i: usize, size: f32| {
        let upper = shape.bones[0].rest
            * Mat4::from_rotation_translation(Quat::from_rotation_y(i as f32), Vec3::X * 0.01 * i as f32);
        vec![upper, upper * lower * Mat4::from_scale(Vec3::splat(size))]
    };
    let of = |name: &str, count, size| Move { name: name.into(), frames: (0..count).map(|i| at(i, size)).collect() };
    vec![of("wave", 9, 1.0), of("grown", 4, 1.5)]
}

fn as_moved(a: &[Move], b: &[Move]) {
    assert_eq!(a.len(), b.len());
    for (a, b) in a.iter().zip(b) {
        assert_eq!((&a.name, a.frames.len()), (&b.name, b.frames.len()));
        for (i, (a, b)) in a.frames.iter().zip(&b.frames).enumerate() {
            assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.abs_diff_eq(*b, 1e-5)), "{i}: {a:?} {b:?}");
        }
    }
}

#[test]
fn movements_are_written_and_read() {
    let shape = arm();
    let moves = waved(&shape);
    let bytes = write_moving(&shape, &moves);
    same(&shape, &read(&bytes).unwrap());
    let back = read_moves(&bytes).unwrap();
    assert_eq!(
        back.bones.iter().map(|b| (b.name.as_str(), b.on)).collect::<Vec<_>>(),
        [("upper", None), ("lower", Some(0))]
    );
    as_moved(&back.all, &moves);
    // What does not change is one key: the lower bone's size.
    let long = u32::from_le_bytes(bytes[12..16].try_into().unwrap()) as usize;
    let gltf: serde_json::Value = serde_json::from_slice(&bytes[20..20 + long]).unwrap();
    let channels = |i: usize| gltf["animations"][i]["channels"].as_array().unwrap().len();
    assert_eq!((channels(0), channels(1)), (2, 3));
}

/// `write_moving`'s file of the arm waved, its JSON as `change` leaves it.
fn waved_as(change: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let shape = arm();
    changed_file(&write_moving(&shape, &waved(&shape)), change)
}

/// A skeleton by itself, bound to no mesh, moves too, and one that begins later
/// begins with its first key.
#[test]
fn a_skeleton_alone_moves() {
    let bare = waved_as(|g| {
        let all = g.as_object_mut().unwrap();
        all.remove("skins");
        all.insert("meshes".into(), serde_json::json!([]));
        // What is left in the scene is the skeleton, over the two bones.
        g["scenes"][0]["nodes"] = serde_json::json!([4]);
    });
    let back = read_moves(&bare).unwrap();
    let names: Vec<_> = back.bones.iter().map(|b| b.name.as_str()).collect();
    assert_eq!(names, ["upper", "lower", "Skeleton"]);
    assert_eq!(back.bones[0].on, Some(2));
    let shape = arm();
    let mut moves = waved(&shape);
    moves.iter_mut().flat_map(|m| &mut m.frames).for_each(|f| f.push(Mat4::IDENTITY));
    as_moved(&back.all, &moves);
    assert_eq!(read(&bare).unwrap_err().to_string(), "it has no meshes");
}

#[test]
fn a_curve_goes_as_it_says() {
    let kind = |kind: &str| {
        let bytes = waved_as(|g| g["animations"][0]["samplers"][0]["interpolation"] = serde_json::json!(kind));
        read_moves(&bytes)
    };
    assert!(kind("STEP").is_ok());
    // A cubic one has three values to a key.
    assert_eq!(kind("CUBICSPLINE").unwrap_err().to_string(), "its animation wave: its keys are not in order");
    assert_eq!(kind("BY FOOT").unwrap_err().to_string(), "its animation wave: it goes from key to key by BY FOOT");
    let none = waved_as(|g| g["animations"][0]["channels"] = serde_json::json!([]));
    assert_eq!(read_moves(&none).unwrap_err().to_string(), "its animation wave: it moves nothing");
}

#[test]
fn a_broken_movement_is_a_fault() {
    let bytes = waved_as(|_| {});
    for at in 0..bytes.len() {
        for with in [0, 0xff, bytes[at] ^ 1] {
            let mut broken = bytes.clone();
            broken[at] = with;
            let _ = read_moves(&broken);
        }
    }
}
