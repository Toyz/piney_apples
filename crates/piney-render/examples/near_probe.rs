//! What becomes of triangles at the camera's edge, for `tools/test_near_rs.py`:
//! each line a program (`drop`, `nearer`, `cut`), its `divZ` and three
//! homogeneous vertices as float bits; each answer `whole`, `cut` or `gone`.

use glam::{Vec2, Vec4};
use piney_render::near::{Edge, Fate};

fn main() {
    for line in std::io::stdin().lines() {
        let line = line.expect("a line");
        let mut words = line.split_whitespace();
        let program = words.next().expect("a program");
        let v: Vec<f32> = words.map(|w| f32::from_bits(u32::from_str_radix(w, 16).expect("a float's bits"))).collect();
        let edge = match program {
            "drop" => Edge::Drop,
            "nearer" => Edge::Nearer(v[0]),
            _ => Edge::Cut,
        };
        let qs = [1, 5, 9].map(|k| Vec4::from_slice(&v[k..k + 4]));
        println!(
            "{}",
            match edge.fate(qs, Vec2::new(512.0, 448.0)) {
                Fate::Whole => "whole",
                Fate::Cut => "cut",
                Fate::Gone => "gone",
            }
        );
    }
}
