//! Which sides of a body's triangles `mesh.wgsl` may bend when characters are
//! drawn rounder (docs/port/renderers.md). A bent side follows the normals at
//! its two ends, so the triangles on both sides of it have to agree on them:
//! where they do not (a hard edge) or there is only one (a hem, a neck where
//! another model begins) the side stays straight, and no gap opens.

use std::collections::HashMap;

use piney_data::model::{Kind, Mmat, Model};

/// Where a vertex is in every pose: each node it follows, the weight and the
/// place in that node's space.
type At = Vec<(u32, u16, [i16; 3])>;
type Normal = Vec<[i8; 3]>;

/// The full weight, 1 (`SkinEntry::weight`).
const WHOLE: u16 = 256;

/// A side as its triangles know it: the normals at both ends, and whether
/// they agree.
struct Side {
    normals: [Normal; 2],
    triangles: u32,
    agreed: bool,
}

impl Side {
    fn bends(&self) -> bool {
        self.agreed && self.triangles > 1
    }
}

/// A triangle's corners by their places in [`Known::places`]; None where one
/// of them is not in the file.
type Places = Option<[u32; 3]>;

/// What the triangles of a model met so far have between them.
#[derive(Default)]
struct Known {
    places: HashMap<At, u32>,
    /// By the two places, the lower first.
    sides: HashMap<[u32; 2], Side>,
    lengths: Vec<f32>,
}

impl Known {
    fn meet(&mut self, model: &Model, mm: &Mmat, triangle: &[u32; 3]) -> Places {
        let [a, b, c] = triangle.map(|i| corner(mm, i));
        let corners = [a?, b?, c?];
        let places = corners.each_ref().map(|(at, _)| {
            let next = self.places.len() as u32;
            *self.places.entry(at.clone()).or_insert(next)
        });
        for (i, j) in [(0, 1), (1, 2), (2, 0)] {
            self.lengths.extend(length(model, &corners[i].0, &corners[j].0));
            let ends = if places[i] <= places[j] { [i, j] } else { [j, i] };
            let normals = ends.map(|k| either_way(&corners[k].1));
            let side = self.sides.entry(ends.map(|k| places[k]));
            let side = side.or_insert_with(|| Side { normals: normals.clone(), triangles: 0, agreed: true });
            side.triangles += 1;
            side.agreed &= side.normals == normals;
        }
        Some(places)
    }

    /// Whether each side of a triangle, from a corner to the next, may bend.
    fn bends(&self, places: Places) -> [bool; 3] {
        let bends = |a: u32, b: u32| a != b && self.sides.get(&[a.min(b), a.max(b)]).is_some_and(Side::bends);
        places.map_or([false; 3], |[a, b, c]| [bends(a, b), bends(b, c), bends(c, a)])
    }
}

/// Where a mesh's vertex is, and its normal there.
fn corner(mm: &Mmat, i: u32) -> Option<(At, Normal)> {
    let i = i as usize;
    match mm.kind {
        Kind::Bone => {
            let (p, n) = (mm.positions.get(i)?, mm.normals.get(i)?);
            Some((vec![(mm.slot?, WHOLE, *p)], vec![*n]))
        }
        Kind::Skin => {
            Some(mm.skin.get(i)?.iter().map(|e| ((u32::from(e.slot), e.weight, e.position), e.normal)).unzip())
        }
        Kind::Rigid | Kind::Shadow => None,
    }
}

/// `n` or its opposite, the same one for both: a side bends the same way
/// along either, as on a cloak drawn twice, once for each face.
fn either_way(n: &Normal) -> Normal {
    let first = n.iter().flatten().find(|&&c| c != 0);
    if first.is_some_and(|&c| c < 0) { n.iter().map(|n| n.map(i8::saturating_neg)).collect() } else { n.clone() }
}

/// How long a side is, where both its ends follow one node.
fn length(model: &Model, a: &At, b: &At) -> Option<f32> {
    let (&(node, _, p), &(other, _, q)) = (a.first()?, b.first()?);
    (node == other && p != q).then(|| model.body_position(p).distance(model.body_position(q)))
}

/// A model's sides.
#[derive(Default)]
pub struct Sides {
    /// By mmat, then by triangle: whether its side from each corner to the
    /// next may bend. None where the mmat is not a body's.
    pub bent: Vec<Option<Vec<[bool; 3]>>>,
    /// How long one is in the model's units, in the middle.
    pub length: f32,
}

impl Sides {
    pub fn of(model: &Model) -> Sides {
        let mut known = Known::default();
        let mut met = Vec::with_capacity(model.mmats.len());
        for mm in &model.mmats {
            let body = matches!(mm.kind, Kind::Bone | Kind::Skin);
            met.push(body.then(|| mm.triangles.iter().map(|t| known.meet(model, mm, t)).collect::<Vec<_>>()));
        }
        // Known only now: a side's other triangle may be in a later mesh.
        let bent = met.into_iter().map(|m| m.map(|m| m.into_iter().map(|t| known.bends(t)).collect())).collect();
        let lengths = &mut known.lengths;
        lengths.sort_by(f32::total_cmp);
        Sides { bent, length: lengths.get(lengths.len() / 2).copied().unwrap_or(0.0) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two triangles over the side 1-2, the second's corners its own copies.
    fn pair(normals: [[i8; 3]; 6]) -> Model {
        let mm = Mmat {
            kind: Kind::Bone,
            name: None,
            material: None,
            slot: Some(3),
            positions: vec![[0, 0, 0], [16, 0, 0], [0, 16, 0], [16, 0, 0], [16, 16, 4], [0, 16, 0]],
            normals: normals.to_vec(),
            flags: Vec::new(),
            colours: Vec::new(),
            uvs: Vec::new(),
            skin: Vec::new(),
            triangles: vec![[0, 1, 2], [3, 4, 5]],
        };
        let mmats = vec![mm];
        Model { offset: 0, end: 0, object: 0, scale: 4096.0, mtype: 2, flag: 0, zoffs: 0, mmats }
    }

    const UP: [i8; 3] = [0, 0, 64];
    const ASIDE: [i8; 3] = [45, 0, 45];

    #[test]
    fn a_side_two_triangles_agree_on_bends() {
        let sides = Sides::of(&pair([UP, ASIDE, UP, ASIDE, UP, UP]));
        assert_eq!(sides.bent, [Some(vec![[false, true, false], [false, false, true]])]);
        assert!(sides.length > 0.0);
    }

    #[test]
    fn the_back_of_a_cloak_bends_with_its_front() {
        let back = ASIDE.map(|c| -c);
        let sides = Sides::of(&pair([UP, ASIDE, UP, back, UP, UP]));
        assert_eq!(sides.bent, [Some(vec![[false, true, false], [false, false, true]])]);
    }

    #[test]
    fn a_hard_edge_stays_straight() {
        let sides = Sides::of(&pair([UP, UP, UP, ASIDE, ASIDE, ASIDE]));
        assert_eq!(sides.bent, [Some(vec![[false; 3]; 2])]);
    }

    #[test]
    fn scenery_is_left_alone() {
        let mut model = pair([UP; 6]);
        model.mmats[0].kind = Kind::Rigid;
        assert_eq!(Sides::of(&model).bent, [None]);
    }
}
