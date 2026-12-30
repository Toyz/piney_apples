//! Not the game's: a model of the game's drawn as another
//! (docs/port/models.md). A figure hangs on the bones the game moves its own
//! model by, found by their names; what it has beside them, a head apart or
//! fingers, stays where it is on the bone it is on.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use glam::{Mat3, Mat4, Quat, Vec3};
use piney_data::ccs::Ccs;
use piney_data::model::Kind;
use piney_data::scene::Transform;

use crate::assets::File;
use crate::rest::{Seam, met, rest, seams, turn_of};
use crate::{Lights, MmatDraw, ModelDraw, Wrap, clut_of};

/// Texture flag bit: CLAMP rather than REPEAT.
pub(crate) const TEX_FLAG_CLAMP: u8 = 0x10;

/// Makes the figure of a name; None logged what is wrong with it.
type Make = dyn Fn(&str) -> Option<Figure> + Send + Sync;

/// The shapes that may stand for the game's, and how one is made.
#[derive(Clone, Default)]
pub struct Figures {
    /// The names of those that stand for the file of the game's called so
    /// (`ctu1body`), or for a model of one (`cw1hsw00+MDL_cw1hsw00`). One that is
    /// neither waits for a rule to name it ([`crate::Looks::models`]).
    pub names: Arc<HashSet<String>>,
    /// The names of those that are drawn beside a file's body or a model, by
    /// that.
    pub beside: Arc<BTreeMap<String, Vec<String>>>,
    /// The figure of a name, read when it is first drawn, on a thread. What
    /// is wrong with one is its own to log.
    pub make: Option<Arc<Make>>,
    /// A frame waits for the figures it draws, for a shot; or draws the
    /// game's own until one is made.
    pub waits: bool,
}

/// Where objects stand on what they are on, by their names and the files they
/// were made in: a scene has several called `OBJ_t0 head`.
#[derive(Default)]
pub struct Places(HashMap<(String, String), Transform>);

impl Places {
    /// `places` of the objects of `c`.
    pub fn of(c: &Ccs, places: &HashMap<u32, Transform>) -> Places {
        Places(places.iter().filter_map(|(&o, &t)| Some((name_and_file(c, o)?, t))).collect())
    }

    /// Where `object` of `c` is on what it is on.
    fn at(&self, c: &Ccs, object: u32) -> Mat4 {
        name_and_file(c, object).and_then(|key| self.0.get(&key)).map_or(Mat4::IDENTITY, Transform::matrix)
    }
}

/// The names of the models of `file` one sees, by the letter.
fn drawn_ones(file: &File) -> Vec<&str> {
    let seen = file.models.iter().filter(|(_, m)| m.mmats.iter().any(|mm| mm.kind != Kind::Shadow));
    let mut names: Vec<_> = seen.filter_map(|(&o, _)| file.ccs.object_name(o)).collect();
    names.sort_unstable();
    names
}

fn name_and_file(c: &Ccs, object: u32) -> Option<(String, String)> {
    Some((c.object_name(object)?.to_string(), c.object_file(object)?.to_string()))
}

/// A picture of a figure's, and which of the game's it stands for: while the
/// game's model shows that one, and in what a rule says of it.
pub struct Likeness {
    /// The game's ([`crate::picture_name`]).
    pub of: String,
    /// The figure's own.
    pub picture: String,
    /// The file it is in, if not the figure's.
    pub file: Option<Arc<File>>,
}

/// A picture of the disc's a material of a mod's own model is drawn with.
pub struct Worn {
    /// The material, by its name.
    pub material: String,
    /// The picture's name in `file` ([`crate::picture_name`]).
    pub picture: String,
    pub file: Arc<File>,
}

/// A shape in a model's place.
pub struct Figure {
    /// What the frames call its file, which no file of the game's is called.
    name: String,
    file: Arc<File>,
    /// Its clump's nodes, as a body's meshes count them, then what else its
    /// pieces are on.
    bones: Vec<Bone>,
    /// How many of `bones` are the clump's.
    nodes: usize,
    /// The bones, each after the one it is on.
    order: Vec<usize>,
    /// What each shares with others in its body's skin.
    seams: Vec<Vec<Seam>>,
    pieces: Vec<Piece>,
    /// Its textures, by the pictures of the game's they stand for.
    pictures: BTreeMap<String, u32>,
    /// A mod's own ([`Figure::of`]): what it is drawn as is known by its bones
    /// and the body's, both at rest, and not by their spaces, which are its
    /// own.
    at_rest: bool,
    /// By itself it is where its own map has it ([`Figure::in_place`]).
    in_place: bool,
}

pub(crate) struct Bone {
    pub name: String,
    pub on: Option<usize>,
    /// Where it is on that one, when nothing moves it.
    pub place: Mat4,
}

/// One of its models: a body, moved by the bones, or a rigid one on a bone.
pub(crate) struct Piece {
    pub model: u32,
    pub on: Option<usize>,
    pub meshes: Vec<Mesh>,
    /// No light falls on it: a piece of the disc's whose vertices have colours
    /// of their own, or what a mod's author has it so.
    painted: bool,
}

impl Piece {
    pub fn of(file: &File, model: u32, on: Option<usize>) -> Piece {
        let painted = file.models[&model].mmats.iter().any(|mm| !mm.colours.is_empty());
        Piece { model, on, meshes: Mesh::all(file, model), painted }
    }

    /// `model`, the whole of a mod's own shape: what light falls on, then what
    /// it does not, as `unlit` says of each of its meshes.
    pub fn own(file: &File, model: u32, unlit: impl Fn(usize) -> bool) -> Vec<Piece> {
        let (painted, lit): (Vec<_>, Vec<_>) =
            Mesh::all(file, model).into_iter().partition(|m| unlit(m.index as usize));
        let there = [(lit, false), (painted, true)].into_iter().filter(|(meshes, _)| !meshes.is_empty());
        there.map(|(meshes, painted)| Piece { model, on: None, meshes, painted }).collect()
    }
}

/// What the packets of a mesh carry of its material.
pub(crate) struct Mesh {
    index: u32,
    transparency: f32,
    alpha_ref: u8,
    wrap: Wrap,
}

impl Mesh {
    /// Those of a model of `file`, the last first, as the game sends them.
    pub fn all(file: &File, model: u32) -> Vec<Mesh> {
        let of = |(index, mm): (usize, &piney_data::model::Mmat)| {
            let material = mm.material.and_then(|o| file.scene.materials.get(&o));
            let texture = material.and_then(|m| file.texture(m.texture));
            let clamp = texture.is_some_and(|t| t.flag & TEX_FLAG_CLAMP != 0);
            Mesh {
                index: index as u32,
                transparency: material.map_or(1.0, |m| m.transparency),
                alpha_ref: texture.map_or(0, |t| t.aref),
                wrap: if clamp { Wrap::Clamp } else { Wrap::Repeat },
            }
        };
        file.models[&model].mmats.iter().enumerate().rev().map(of).collect()
    }
}

/// Which of the drawn model's nodes moves each bone of a figure.
pub(crate) struct Fit(Vec<Option<Moved>>);

#[derive(Clone, Copy)]
enum Moved {
    /// By this node, in whose space its own is so.
    Node(usize, Mat4),
    /// As by this node, but its joint is where the figure has it on the bone
    /// it is on.
    Turned(usize, Mat4),
    /// By the model itself, in whose space it stands so.
    Still(Mat4),
}

/// The part of the body an object is, whichever body: `l thigh` for
/// `OBJ_t0 l thigh` and `OBJ_t2 l thigh`, nothing for the root `OBJ_t0`.
/// Another's is its whole name.
pub(crate) fn joint(name: &str) -> &str {
    let of_a_body = name.strip_prefix("OBJ_t").filter(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    of_a_body.map_or(name, |rest| rest.split_once(' ').map_or("", |(_, part)| part))
}

impl Figure {
    /// `name`, the models `parts` of `file` on its bones, which stand as
    /// `places` says, in `pictures` where the game's model changes its own.
    pub fn new(
        name: &str,
        mut file: File,
        places: &Places,
        parts: &[String],
        pictures: Vec<Likeness>,
    ) -> Result<Figure, String> {
        let model = |name: &String| -> Result<u32, String> {
            let found = file.ccs.find_object(name).filter(|m| file.models.contains_key(m));
            found.ok_or_else(|| format!("no model {name}; there are {}", drawn_ones(&file).join(", ")))
        };
        let models = parts.iter().map(model).collect::<Result<Vec<_>, _>>()?;
        let mut bodies = models.iter().copied().filter(|m| file.models[m].bends());
        let body = bodies.next();
        if bodies.next().is_some() {
            return Err("more than one body, a model that bends at its bones".into());
        }
        let first = body.or(models.first().copied()).ok_or("no models")?;
        let (objects, nodes) = hung_on(&file, first, &models);
        let at = |object: u32| objects.iter().position(|&o| o == object);
        let bones: Vec<Bone> = objects
            .iter()
            .map(|&o| Bone {
                name: file.ccs.object_name(o).unwrap_or_default().to_string(),
                on: file.scene.parent.get(&o).and_then(|&p| at(p)),
                place: places.at(&file.ccs, o),
            })
            .collect();
        let piece = |&model: &u32| {
            let on = file.scene.model_owner.get(&model).and_then(|&o| at(o));
            Piece::of(&file, model, on.filter(|_| Some(model) != body))
        };
        let pieces = models.iter().map(piece).collect();
        let mut textures = BTreeMap::new();
        for Likeness { of, picture, file: from } in pictures {
            textures.insert(of.clone(), take_texture(&mut file, from.as_deref(), &picture)?);
            file.like.insert(picture, of);
        }
        keep_only(&mut file, &models, &textures);
        Ok(Figure::made(name, file, bones, nodes, pieces, textures, false))
    }

    pub(crate) fn made(
        name: &str,
        file: File,
        bones: Vec<Bone>,
        nodes: usize,
        pieces: Vec<Piece>,
        pictures: BTreeMap<String, u32>,
        at_rest: bool,
    ) -> Figure {
        let order = in_order(&bones.iter().map(|b| b.on).collect::<Vec<_>>());
        let body = pieces.iter().find_map(|p| file.models.get(&p.model).filter(|m| m.bends()));
        let mut seams = body.map_or_else(Vec::new, |body| seams(body, nodes));
        seams.resize(bones.len(), Vec::new());
        let name = format!("{name} (a mod's)");
        let file = Arc::new(file);
        Figure { name, file, bones, nodes, order, seams, pieces, pictures, at_rest, in_place: false }
    }

    /// One of the disc's that is not put with its middle over a place, but as
    /// far from it as it is from the middle of its own map.
    pub fn in_place(self) -> Figure {
        Figure { in_place: true, ..self }
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn file(&self) -> &Arc<File> {
        &self.file
    }

    /// The objects of its file its bones are, for one of the disc's, and the
    /// models on them.
    pub(crate) fn hung(&self) -> Option<(Vec<u32>, Vec<u32>)> {
        let mut models: Vec<u32> = self.pieces.iter().map(|p| p.model).collect();
        models.dedup();
        let body = models.iter().copied().find(|m| self.file.models[m].bends());
        let (objects, _) = hung_on(&self.file, body.or(models.first().copied())?, &models);
        (objects.len() == self.bones.len()).then_some((objects, models))
    }

    /// Its textures none of the pictures of `shape` is, by the pictures of the
    /// game's they stand for.
    pub(crate) fn others(&self, shape: &piney_glb::Shape) -> Vec<(String, u32)> {
        let there = |name: &String| shape.pictures.iter().any(|p| p.name == *name);
        self.pictures.iter().filter(|(of, _)| !there(of)).map(|(of, &t)| (of.clone(), t)).collect()
    }

    /// Its bones on those of the model `model` of `file`; None where nothing
    /// of it would move.
    pub(crate) fn fit(&self, file: &File, model: u32) -> Option<Fit> {
        if !file.models.get(&model)?.bends() {
            let whole = self.pieces.first().map(|p| p.on);
            let of = |i| (whole == Some(Some(i))).then_some(Moved::Still(Mat4::IDENTITY));
            return Some(Fit((0..self.bones.len()).map(of).collect()));
        }
        let owner = file.scene.model_owner.get(&model)?;
        let nodes = file.scene.clump_of(*owner)?;
        let names: Vec<&str> = nodes.iter().map(|&o| file.ccs.object_name(o).unwrap_or_default()).collect();
        let node_of = |b: &Bone| {
            let same = names.iter().position(|n| *n == b.name);
            same.or_else(|| names.iter().position(|n| joint(n) == joint(&b.name)))
        };
        if self.at_rest {
            let on: Vec<_> = self.bones.iter().map(node_of).collect();
            return on.iter().any(Option::is_some).then(|| self.fit_at_rest(&on, &rest(file, model)?)).flatten();
        }
        let first = file.scene.animes.first().and_then(|a| file.scene.anime_frame0(&file.ccs, a).ok());
        let game = |o: u32| -> Option<(Mat4, u32)> {
            let place = first.as_ref()?.get(&o).map_or(Mat4::IDENTITY, Transform::matrix);
            Some((place, file.scene.parent.get(&o).copied().filter(|&p| p != 0)?))
        };
        let own = |i: usize| Some((self.bones[i].place, self.bones[i].on?));
        // What its hands, feet and head are on is where the body's is, for what
        // they hold, touch and wear. All else hangs on it as on its own
        // skeleton: the ears of the finer Mia are lower on her head.
        let mut reach = HashSet::new();
        for i in (0..self.bones.len()).filter(|&i| REACH.iter().any(|end| joint(&self.bones[i].name).ends_with(end))) {
            let mut at = Some(i);
            while let Some(i) = at.filter(|&i| reach.insert(i)) {
                at = self.bones[i].on;
            }
        }
        // Its toes are on the ground where the body's are, and its ankle as far
        // over them as its own shoe has it: the finer Kite's is lower.
        let ankle = |i: usize| -> Option<Vec3> {
            let toes = self.bones.iter().find(|b| b.on == Some(i) && joint(&b.name).ends_with("toe0"))?;
            let theirs = game(nodes[node_of(toes)?])?.0;
            Some((theirs.w_axis - toes.place.w_axis).truncate())
        };
        let node = |(i, b): (usize, &Bone)| {
            let k = node_of(b)?;
            // The game draws Balmung's wings short and stretches their bones.
            let size = Mat4::from_scale(size(i, own) / size(nodes[k], game));
            let loose = b.on.is_some_and(|on| node_of(&self.bones[on]).is_some()) && !reach.contains(&i);
            Some(if loose {
                Moved::Turned(k, size)
            } else {
                Moved::Node(k, Mat4::from_translation(ankle(i).unwrap_or_default()) * size)
            })
        };
        let fit: Vec<_> = self.bones.iter().enumerate().map(node).collect();
        fit.iter().any(Option::is_some).then_some(Fit(fit))
    }

    /// Its bones on those of a body that `body` has at rest, each on the one
    /// `on` says. The joints are the body's: so a bone's space is its own
    /// turned, by what is between the two at rest.
    fn fit_at_rest(&self, on: &[Option<usize>], body: &[Mat4]) -> Option<Fit> {
        let own = self.stands();
        let turn = |(i, k): (usize, &Option<usize>)| {
            Some((turn_of(*body.get((*k)?)?).inverse() * turn_of(own[i])).normalize())
        };
        let mut turns: Vec<Option<Quat>> = on.iter().enumerate().map(turn).collect();
        like_ours(&mut turns);
        let moved = |(k, turn): (&Option<usize>, Option<Quat>)| {
            let (k, turn) = (*k.as_ref()?, turn?);
            // What the body's bone does beside turning, undone.
            let size = Mat3::from_quat(turn_of(body[k]).inverse()) * Mat3::from_mat4(body[k]);
            Some(Moved::Node(k, Mat4::from_mat3(size.inverse() * Mat3::from_quat(turn))))
        };
        Some(Fit(on.iter().zip(turns).map(moved).collect()))
    }

    /// Its bones as nothing moves them.
    fn stands(&self) -> Vec<Mat4> {
        let mut own = vec![Mat4::IDENTITY; self.bones.len()];
        for &i in &self.order {
            own[i] = self.bones[i].on.map_or(Mat4::IDENTITY, |on| own[on]) * self.bones[i].place;
        }
        own
    }

    /// Its bones where it stands by itself: a mod's own as it was made, and
    /// one of the disc's, which stood somewhere on its map, with its middle
    /// over the place and its lowest point on the ground, unless it is to stay
    /// [in its own](Figure::in_place).
    pub(crate) fn alone(&self) -> Fit {
        let own = self.stands();
        let back = if self.at_rest || self.in_place { Vec3::ZERO } else { -self.foot(&own) };
        let there = Mat4::from_translation(back);
        Fit(own.into_iter().map(|at| Some(Moved::Still(there * at))).collect())
    }

    /// The middle of the lowest side of the box round it, its bones at `own`.
    fn foot(&self, own: &[Mat4]) -> Vec3 {
        let at = |bone: usize| own.get(bone).copied().unwrap_or(Mat4::IDENTITY);
        let (mut low, mut high) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        let mut has = |p: Vec3| (low, high) = (low.min(p), high.max(p));
        for piece in &self.pieces {
            let model = &self.file.models[&piece.model];
            for mm in model.mmats.iter().filter(|mm| mm.kind != Kind::Shadow) {
                for e in mm.skin.iter().filter_map(|on| on.iter().max_by_key(|e| e.weight)) {
                    has(at(usize::from(e.slot)).transform_point3(model.body_position(e.position)));
                }
                let bone = mm.slot.map(|slot| slot as usize).or(piece.on);
                let place = |&p| if mm.kind == Kind::Bone { model.body_position(p) } else { model.position(p) };
                mm.positions.iter().map(place).for_each(|p| has(bone.map_or(p, |b| at(b).transform_point3(p))));
            }
        }
        if low.is_finite() { ((low + high) / 2.0).with_z(low.z) } else { Vec3::ZERO }
    }

    /// The textures it is drawn with while the game draws its model as
    /// `shown`, by their materials. Where nothing is said of a picture, a
    /// mod's own model keeps its own, and so does one of the disc's of whose
    /// pictures nothing is said at all; any other is better left alone: None.
    pub(crate) fn worn(&self, shown: &Shown) -> Option<Vec<(u32, u32)>> {
        let Shown::Other { own, instead } = shown else { return Some(Vec::new()) };
        let (Some(from), Some(&to)) = (self.pictures.get(own), self.pictures.get(instead)) else {
            return (self.at_rest || self.pictures.is_empty()).then(Vec::new);
        };
        let materials = self.file.scene.materials.iter().filter(|(_, m)| m.texture == *from);
        Some(materials.map(|(&m, _)| (m, to)).collect())
    }

    /// Its bones where the model is at `whole` and the nodes of its body at
    /// `node`. One the body has not stays on the one it is on, but where it
    /// shares its skin with others: it goes with those, as the middle row of
    /// the finer Balmung's feathers does with the rows beside it.
    pub(crate) fn moved(&self, whole: Mat4, node: impl Fn(usize) -> Option<Mat4>, fit: &Fit) -> Vec<Mat4> {
        let known = |fit: &Option<Moved>| match fit {
            Some(Moved::Node(k, own) | Moved::Turned(k, own)) => node(*k).unwrap_or(whole) * *own,
            Some(Moved::Still(own)) => whole * *own,
            None => whole,
        };
        let mut bones: Vec<Mat4> = fit.0.iter().map(known).collect();
        for &i in self.order.iter().filter(|&&i| matches!(fit.0[i], Some(Moved::Turned(..)))) {
            if let Some(on) = self.bones[i].on {
                bones[i].w_axis = bones[on] * self.bones[i].place.w_axis;
            }
        }
        // `whole` may be a screen's, where nothing is as long as it is.
        let back = whole.as_dmat4().inverse();
        for &i in self.order.iter().filter(|&&i| fit.0[i].is_none()) {
            let start = self.bones[i].on.map_or(whole, |on| bones[on]) * self.bones[i].place;
            let others = self.seams[i].iter().filter(|s| fit.0[s.with].is_some());
            let mut others = others.map(|s| (s, back * bones[s.with].as_dmat4())).peekable();
            bones[i] = match others.peek() {
                Some(_) => (whole.as_dmat4() * met(back * start.as_dmat4(), others, 0.0)).as_mat4(),
                None => start,
            };
        }
        bones
    }

    /// What is drawn in the place of `m`.
    pub(crate) fn drawn(&self, m: &ModelDraw, fit: &Fit, worn: &[(u32, u32)]) -> Vec<ModelDraw> {
        let screen = Mat4::from_cols_array_2d(&m.to_screen);
        let bones = self.moved(screen, |k| m.nodes.get(k).map(Mat4::from_cols_array_2d), fit);
        let alpha = m.mmats.first().map_or(1.0, |d| d.alpha);
        let mmat = |mesh: &Mesh| {
            let alpha = alpha * mesh.transparency;
            let alpha_ref = (f32::from(mesh.alpha_ref) * alpha) as u8;
            MmatDraw { index: mesh.index, alpha, alpha_ref, wrap: mesh.wrap, uv_row: [0, 0], uv_half: [false; 2] }
        };
        let piece = |p: &Piece| {
            let to_screen = p.on.map_or(screen, |i| bones[i]);
            let nodes = if p.on.is_none() { &bones[..self.nodes] } else { &[] };
            ModelDraw {
                file: self.name.clone(),
                model: p.model,
                to_screen: to_screen.to_cols_array_2d(),
                nodes: nodes.iter().map(Mat4::to_cols_array_2d).collect(),
                mmats: p.meshes.iter().map(mmat).collect(),
                state: m.state.clone(),
                tex: m.tex,
                clut_swaps: Vec::new(),
                tex_swaps: worn.to_vec(),
                fog: m.fog,
                depth_fog: m.depth_fog,
                lights: m.lights.filter(|_| !p.painted).map(|l| turned(l, to_screen.inverse() * screen)),
                morph: Vec::new(),
                reject_outside: m.reject_outside,
                div_z: m.div_z,
                edits: None,
                finer: None,
                shape: None,
                item: None,
                wears: None,
            }
        };
        self.pieces.iter().map(piece).collect()
    }
}

/// The picture a model of the game's is drawn with.
#[derive(Debug, PartialEq)]
pub(crate) enum Shown {
    Own,
    Other { own: String, instead: String },
}

impl Shown {
    /// `m`'s, a model of `file`: by the first mesh it draws.
    pub(crate) fn of(file: &File, m: &ModelDraw) -> Shown {
        if m.clut_swaps.is_empty() && m.tex_swaps.is_empty() {
            return Shown::Own;
        }
        let picture = || -> Option<(String, String)> {
            let mm = file.models.get(&m.model)?.mmats.get(m.mmats.first()?.index as usize)?;
            let own = file.scene.materials.get(&mm.material?)?.texture;
            let texture = m.tex_swaps.iter().find(|(from, _)| Some(*from) == mm.material).map_or(own, |s| s.1);
            let clut = clut_of(&m.clut_swaps, mm.material, file.texture(texture)?.clut);
            Some((file.picture(own, file.texture(own)?.clut)?, file.picture(texture, clut)?))
        };
        match picture() {
            Some((own, instead)) if own != instead => Shown::Other { own, instead },
            _ => Shown::Own,
        }
    }
}

/// The objects `models` of `file` hang on: the clump `first` is in, which has
/// so many, then those of the rest that are not in it, with what they are on.
fn hung_on(file: &File, first: u32, models: &[u32]) -> (Vec<u32>, usize) {
    let owner = |m: &u32| file.scene.model_owner.get(m).copied();
    let clump = owner(&first).and_then(|o| file.scene.clump_of(o)).unwrap_or_default();
    let mut objects = clump.to_vec();
    for mut o in models.iter().filter_map(owner) {
        while o != 0 && !objects.contains(&o) {
            objects.push(o);
            o = file.scene.parent.get(&o).copied().unwrap_or(0);
        }
    }
    (objects, clump.len())
}

/// How long a unit along each axis of `bone` is, by `on`: where a bone is on
/// the next, and which that is; None at the root, whose own size is not asked.
fn size<B: Copy>(bone: B, on: impl Fn(B) -> Option<(Mat4, B)>) -> Vec3 {
    let (mut all, mut at) = (Mat4::IDENTITY, bone);
    // No skeleton is a tenth as deep; a ring in a file ends here.
    for _ in 0..256 {
        let Some((place, next)) = on(at) else { break };
        (all, at) = (place * all, next);
    }
    let long = |axis: glam::Vec4| Some(axis.truncate().length()).filter(|l| *l > 1e-3).unwrap_or(1.0);
    // What rounding leaves of one is one.
    Vec3::new(long(all.x_axis), long(all.y_axis), long(all.z_axis))
        .map(|l| if (l - 1.0).abs() < 0.01 { 1.0 } else { l })
}

/// `lights` of one space for another, `to` taking the first to it.
fn turned(lights: Lights, to: Mat4) -> Lights {
    let dirs = lights.dirs.map(|d| to.transform_vector3(Vec3::from(d)).normalize_or_zero().to_array());
    Lights { dirs, ..lights }
}

/// The turns of a skeleton that is the body's with its bones' axes named
/// another way (glTF has them along Y, the game along X) are all of right
/// angles, but for what a body of another volume differs by at rest: that is
/// taken out. Another skeleton's are left as they are.
fn like_ours(turns: &mut [Option<Quat>]) {
    let nearest = |t: Quat| right_turns().max_by(|a, b| a.dot(t).abs().total_cmp(&b.dot(t).abs())).unwrap_or(t);
    let mut far: Vec<f32> = turns.iter().flatten().map(|t| t.angle_between(nearest(*t))).collect();
    far.sort_by(f32::total_cmp);
    if far.get(far.len() / 2).is_some_and(|middle| *middle < OURS) {
        turns.iter_mut().flatten().for_each(|t| *t = nearest(*t));
    }
}

/// The ends of a body that hold, touch and wear something.
const REACH: [&str; 4] = ["hand", "foot", "toe0", "head"];

/// How far from right angles the bones of our skeleton may be, half of them.
const OURS: f32 = 3.0 * std::f32::consts::PI / 180.0;

/// The 24 turns that put axes on axes.
fn right_turns() -> impl Iterator<Item = Quat> {
    let axes = [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z];
    let pairs = axes.into_iter().flat_map(move |x| axes.into_iter().map(move |y| (x, y)));
    pairs.filter(|(x, y)| x.dot(*y) == 0.0).map(|(x, y)| Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
}

/// The bones that are `on` these, each after the one it is on.
pub(crate) fn in_order(bones: &[Option<usize>]) -> Vec<usize> {
    let deep = |mut i: usize| {
        let mut n = 0;
        while let Some(on) = bones[i].filter(|_| n < bones.len()) {
            (i, n) = (on, n + 1);
        }
        n
    };
    let mut order: Vec<usize> = (0..bones.len()).collect();
    order.sort_by_key(|&i| deep(i));
    order
}

/// The texture whose own picture is called `name`, of `file`, or of `from` and
/// put into it with its palette.
pub(crate) fn take_texture(file: &mut File, from: Option<&File>, name: &str) -> Result<u32, String> {
    let find = |f: &File| f.textures.iter().find(|t| f.picture(t.object, t.clut).is_some_and(|n| n == name)).cloned();
    let none = || format!("no picture {name}");
    let Some(from) = from else { return find(file).map(|t| t.object).ok_or_else(none) };
    let texture = find(from).ok_or_else(none)?;
    let palette = from.cluts.get(&texture.clut).ok_or_else(none)?.clone();
    let mut named = |o: u32| file.ccs.add_object(from.ccs.object_name(o).unwrap_or_default());
    let (object, clut) = (named(texture.object), named(texture.clut));
    file.textures.push(piney_data::texture::Texture { object, clut, ..texture });
    file.cluts.insert(clut, piney_data::texture::Clut { object: clut, ..palette });
    Ok(object)
}

/// `file` without what `models` do not draw: a scene's has everybody in it.
fn keep_only(file: &mut File, models: &[u32], pictures: &BTreeMap<String, u32>) {
    file.models.retain(|m, _| models.contains(m));
    let materials = file.models.values().flat_map(|m| &m.mmats).filter_map(|mm| mm.material);
    let drawn = materials.filter_map(|m| Some(file.scene.materials.get(&m)?.texture));
    let textures: HashSet<u32> = drawn.chain(pictures.values().copied()).collect();
    file.textures.retain(|t| textures.contains(&t.object));
    let palettes: HashSet<u32> = file.textures.iter().map(|t| t.clut).collect();
    file.cluts.retain(|c, _| palettes.contains(c));
    file.ccs.data = Vec::new();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_joint_is_the_same_on_every_body() {
        assert_eq!(joint("OBJ_t0 l thigh"), "l thigh");
        assert_eq!(joint("OBJ_t2 l thigh"), "l thigh");
        assert_eq!((joint("OBJ_t0"), joint("OBJ_t0hel")), ("", ""));
        // Not a body's: whole, and never another's.
        assert_eq!(joint("OBJ_tail 01"), "OBJ_tail 01");
        assert_eq!(joint("DMY_marker01"), "DMY_marker01");
    }

    #[test]
    fn a_bone_comes_after_the_one_it_is_on() {
        assert_eq!(in_order(&[Some(2), None, Some(1), Some(0)]), [1, 2, 0, 3]);
        // Two on each other end all the same.
        assert_eq!(in_order(&[Some(1), Some(0)]).len(), 2);
    }

    /// A strip 0.5 m high whose foot is 0.5 m over the ground, on three bones.
    fn strip() -> Figure {
        use piney_glb::{Bone, Mesh, Shape, Vertex};
        let rest = |x: f32| Mat4::from_translation(Vec3::new(x, 1.0, 0.0));
        let bone = |(name, x): (&str, f32)| Bone { name: name.into(), on: None, rest: rest(x) };
        let bones: Vec<Bone> = [("left", -0.2), ("right", 0.2), ("middle", 0.0)].map(bone).into();
        let vertex = |(i, side): (usize, usize)| {
            let place = Vec3::new([-0.1, 0.1][side], 1.0 - i as f32 * 0.1, (i % 2) as f32 * 0.02);
            Vertex { place, normal: Vec3::Z, st: [0.0; 2], on: vec![(side, 0.5), (2, 0.5)] }
        };
        let vertices: Vec<Vertex> = (0..6).flat_map(|i| [(i, 0), (i, 1)]).map(vertex).collect();
        let triangles = (0..10).map(|i| [i, i + 1, i + 2]).collect();
        let mesh = Mesh { name: "strip".into(), vertices, triangles, ..Mesh::default() };
        let shape = Shape { bones, meshes: vec![mesh], ..Shape::default() };
        Figure::of("strip", &shape, &[], &[]).unwrap()
    }

    /// By itself a mod's own stands as it was made, and one of the disc's with
    /// its middle over the place and on the ground, wherever its map had it.
    #[test]
    fn a_figure_stands_by_itself() {
        let place = Mat4::from_translation(Vec3::new(700.0, -300.0, 40.0)) * Mat4::from_rotation_z(0.8);
        let box_of = |figure: &Figure| {
            let bones = figure.moved(place, |_| None, &figure.alone());
            let model = &figure.file.models[&figure.pieces[0].model];
            let on_place = |e: &piney_data::model::SkinEntry| {
                let at = bones[usize::from(e.slot)].transform_point3(model.body_position(e.position));
                place.inverse().transform_point3(at)
            };
            let all = model.mmats.iter().flat_map(|mm| &mm.skin).map(|on| on_place(&on[0]));
            all.fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(low, high), p| (low.min(p), high.max(p)))
        };
        let mut figure = strip();
        let (low, high) = box_of(&figure);
        assert!((low.z - 50.0).abs() < 0.1 && (high.z - 100.0).abs() < 0.1, "{low} to {high}");
        figure.at_rest = false;
        let (low, high) = box_of(&figure);
        assert!(low.z.abs() < 0.1 && (high.z - 50.0).abs() < 0.1, "{low} to {high}");
        assert!((low + high).truncate().length() < 0.1, "{low} to {high}");
        let (stays, _) = box_of(&figure.in_place());
        assert!((stays.z - 50.0).abs() < 0.1, "{stays}: as its map has it");
    }

    /// Of the strip's bones the body has the outer two: the middle one goes
    /// where they do, on a screen too, and between them where they part.
    #[test]
    fn a_bone_the_body_has_not_goes_with_those_beside_it() {
        let figure = strip();
        let fit = Fit(vec![Some(Moved::Node(0, Mat4::IDENTITY)), Some(Moved::Node(1, Mat4::IDENTITY)), None]);
        let places: Vec<Mat4> = figure.bones.iter().map(|b| b.place).collect();
        let screen = glam::camera::rh::proj::directx::perspective(0.9, 1.3, 10.0, 9000.0)
            * Mat4::from_translation(Vec3::new(5.0, -80.0, -700.0));
        let turned = Mat4::from_rotation_translation(Quat::from_rotation_y(1.2), Vec3::new(30.0, 4.0, -9.0));
        let middle = |whole: Mat4, moves: [Mat4; 2]| {
            let bones = figure.moved(whole, |k| Some(whole * moves[k] * places[k]), &fit);
            whole.inverse() * bones[2]
        };
        let (is, should) = (middle(screen, [turned; 2]), turned * places[2]);
        assert!(is.abs_diff_eq(should, 0.05), "{is} is not {should}");
        let apart = [-6.0, 6.0].map(|y| Mat4::from_translation(Vec3::new(0.0, y, 0.0)));
        let is = middle(Mat4::IDENTITY, apart).w_axis - places[2].w_axis;
        assert!(is.length() < 1.0, "{is} from between them");
    }

    /// A skeleton that is the body's but for how its axes are named, and a
    /// little: by right angles. One that stands another way: as it is.
    #[test]
    fn our_skeleton_turns_by_right_angles() {
        assert_eq!(right_turns().count(), 24);
        let named = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Y, Vec3::X, Vec3::Z));
        let off = |angle: f32| named * Quat::from_axis_angle(Vec3::new(0.6, 0.0, 0.8), angle);
        let mut ours = [Some(off(0.01)), None, Some(off(0.0)), Some(off(0.3)), Some(off(-0.02))];
        like_ours(&mut ours);
        assert!(ours.iter().flatten().all(|t| t.abs_diff_eq(named, 1e-6) || t.abs_diff_eq(-named, 1e-6)), "{ours:?}");
        let mut others = [Some(off(0.3)), Some(off(0.01)), Some(off(0.5))];
        let before = others;
        like_ours(&mut others);
        assert_eq!(others, before);
    }

    /// Turned and moved it stays as large; a bone stretched and the next one
    /// drawn in again, as the game has Balmung's wings.
    #[test]
    fn a_bone_is_as_large_as_all_it_is_on_makes_it() {
        let turn = Mat4::from_rotation_x(0.7) * Mat4::from_translation(Vec3::new(3.0, 1.0, 0.0));
        let long = turn * Mat4::from_scale(Vec3::new(1.0, 5.5, 1.0));
        let places = [turn, long, Mat4::from_scale(Vec3::new(1.0, 1.0 / 5.5, 1.0)), turn];
        let on = |i: usize| (i > 0).then(|| (places[i], i - 1));
        assert_eq!(size(0, on), Vec3::ONE);
        assert!((size(1, on) - Vec3::new(1.0, 5.5, 1.0)).length() < 1e-4);
        assert_eq!((size(2, on), size(3, on)), (Vec3::ONE, Vec3::ONE));
    }

    #[test]
    fn lights_turn_with_the_part_they_fall_on() {
        let lights =
            Lights { dirs: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0; 3]], colours: [[1.0; 3]; 3], ambient: [0.0; 3] };
        let to = Mat4::from_scale(Vec3::splat(2.0)) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let near = |a: [f32; 3], b: [f32; 3]| (Vec3::from(a) - Vec3::from(b)).length() < 1e-6;
        let dirs = turned(lights, to).dirs;
        assert!(
            near(dirs[0], [0.0, 1.0, 0.0]) && near(dirs[1], [-1.0, 0.0, 0.0]) && near(dirs[2], [0.0; 3]),
            "{dirs:?}"
        );
    }
}
