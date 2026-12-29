//! A shape in glTF 2.0's binary form, a `.glb` as Blender reads and writes it
//! (docs/port/models.md): its bones, its meshes on them, their materials and
//! pictures; and beside it the movements of its bones. Of the rest of glTF,
//! lights, cameras and shape keys, nothing is kept. All lengths are glTF's:
//! metres, Y up.
// A library reports through its caller, never on stdout.
#![deny(clippy::print_stdout)]
#![forbid(unsafe_code)]

mod json;
mod moves;
mod read;
mod write;

#[cfg(test)]
mod tests;

use glam::{Mat4, Vec3, Vec4};

pub use moves::{Move, Moves, read_moves};
pub use read::{Fault, read};
pub use write::{write, write_moving};

/// What a file holds, all of it at rest: as it is modelled, before anything
/// moves its bones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shape {
    pub bones: Vec<Bone>,
    pub meshes: Vec<Mesh>,
    pub materials: Vec<Material>,
    pub pictures: Vec<Picture>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bone {
    pub name: String,
    /// The bone it is on, by its number.
    pub on: Option<usize>,
    /// Its own space in the shape's.
    pub rest: Mat4,
}

/// Triangles of one material. Those that are one object in Blender have one
/// name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub name: String,
    pub material: Option<usize>,
    pub vertices: Vec<Vertex>,
    /// What its material is painted over with at each vertex, times its own
    /// colour; none where it is not.
    pub colours: Vec<Vec4>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vertex {
    /// In the shape's space, as its normal.
    pub place: Vec3,
    pub normal: Vec3,
    /// In its picture, from the top left corner: 1 is the whole of it.
    pub st: [f32; 2],
    /// The bones that move it and how much each does, 1 in all; none where the
    /// shape has no bones.
    pub on: Vec<(usize, f32)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    pub picture: Option<usize>,
    /// Times the picture, or by itself: red, green, blue and alpha.
    pub colour: Vec4,
    pub alpha: Alpha,
    /// The picture ends at its edges rather than begin again, across and down.
    pub clamps: [bool; 2],
    /// No light falls on it: it is seen as it is painted.
    pub unlit: bool,
}

/// What a picture's alpha does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Alpha {
    Unused,
    /// Below this nothing is drawn, from it on all of it.
    Cut(f32),
    Blends,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub name: String,
    pub kind: Kind,
    /// The file, whole.
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Png,
    Jpeg,
}
