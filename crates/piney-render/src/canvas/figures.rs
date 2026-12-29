//! The figures that stand for models of the game's ([`crate::Figure`]): made
//! on threads as they are first drawn, and put into the frames.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use piney_data::model::Kind;

use crate::assets::File;
use crate::figure::{Fit, Shown};
use crate::{Assets, Cmd, Figure, Figures, Frame, ModelDraw};

/// What is drawn in the places of a frame's commands, by their numbers.
pub type Dressed = BTreeMap<usize, Vec<ModelDraw>>;

/// A figure on its way, or here, or not to be had.
enum Made {
    Soon(Receiver<Option<Figure>>),
    Here(Arc<Figure>),
    Not,
}

#[derive(Default)]
pub(super) struct Wardrobe {
    given: Figures,
    /// What the rules want in a model's place, by the names of both; None:
    /// nothing.
    chosen: BTreeMap<String, Option<String>>,
    /// What they want beside one, by the name of that.
    worn: BTreeMap<String, Vec<String>>,
    made: HashMap<String, Made>,
    /// A figure's bones on a model's, by the figure, the model's file and the
    /// model.
    fits: HashMap<(String, String, u32), Option<Arc<Fit>>>,
}

impl Wardrobe {
    /// Other figures from here on; those made are forgotten.
    pub fn set(&mut self, given: Figures) {
        let (chosen, worn) = (std::mem::take(&mut self.chosen), std::mem::take(&mut self.worn));
        *self = Wardrobe { given, chosen, worn, ..Wardrobe::default() };
    }

    pub fn choose(&mut self, chosen: BTreeMap<String, Option<String>>, worn: BTreeMap<String, Vec<String>>) {
        (self.chosen, self.worn) = (chosen, worn);
    }

    /// What the figures put in the place of `frame`'s models.
    pub fn dress(&mut self, assets: &mut Assets, frame: &Frame) -> Dressed {
        let any = self.given.make.is_some();
        let mut of = |m: &ModelDraw| match m.alone() {
            Some(name) => Some(self.alone(assets, name, m)),
            None if any => self.instead(assets, m),
            None => None,
        };
        models_of(frame).filter_map(|(i, m)| Some((i, of(m)?))).collect()
    }

    /// The figure `name` by itself; nothing until it is made.
    fn alone(&mut self, assets: &mut Assets, name: &str, m: &ModelDraw) -> Vec<ModelDraw> {
        let Some(figure) = self.figure(assets, name) else { return Vec::new() };
        let key = (name.to_string(), String::new(), 0);
        let fit = self.fits.entry(key).or_insert_with(|| Some(Arc::new(figure.alone())));
        fit.as_ref().map(|fit| figure.drawn(m, fit, &[])).unwrap_or_default()
    }

    /// The figures beside `frame`'s models put into what is `dressed`: after
    /// what stands for the model, or after itself.
    pub fn add_beside(&mut self, assets: &mut Assets, frame: &Frame, dressed: &mut Dressed) {
        let any = !self.given.beside.is_empty() || !self.worn.is_empty();
        for (i, m) in models_of(frame).filter(|(_, m)| any || m.wears.is_some()) {
            let beside = self.beside(assets, m);
            if !beside.is_empty() {
                dressed.entry(i).or_insert_with(|| vec![m.clone()]).extend(beside);
            }
        }
    }

    /// What is drawn beside `m`.
    fn beside(&mut self, assets: &mut Assets, m: &ModelDraw) -> Vec<ModelDraw> {
        let asked = |name: &str| {
            let of = |on: &String| on.strip_prefix(name).is_some_and(|rest| rest.is_empty() || rest.starts_with('+'));
            self.given.beside.keys().chain(self.worn.keys()).any(of)
        };
        if !(pieces_of(m).any(|p| asked(p) || self.named(p).is_some()) || names_of(m).any(|name| asked(&name))) {
            return Vec::new();
        }
        let Some(file) = assets.file(&m.file) else { return Vec::new() };
        let model = file.ccs.object_name(m.model);
        let of = |name: &str| {
            let given = self.given.beside.get(name).into_iter().chain(self.worn.get(name));
            given.flatten().cloned().collect::<Vec<_>>()
        };
        let mut names = Vec::new();
        if begins(&file, m, true) {
            // What is called as a piece of armour alone is in no model's
            // place; what is for this body alone goes before it.
            let on_this = |piece: &&str| {
                let name = on_body(piece, m);
                self.named(&name).is_some() || !of(&name).is_empty()
            };
            let common = pieces_of(m).filter(|piece| !on_this(piece));
            names.extend(common.flat_map(|p| of(p).into_iter().chain(self.named(p).flatten().map(String::from))));
            names.extend(names_of(m).flat_map(|name| of(&name)));
        }
        if let Some(model) = model.filter(|_| begins(&file, m, false)) {
            names.extend(names_of(m).flat_map(|name| of(&format!("{name}+{model}"))));
        }
        let mut drawn = Vec::new();
        for name in names {
            let Some(figure) = self.figure(assets, &name) else { continue };
            // It is what it is, whatever the model beside it shows.
            let worn = figure.worn(&Shown::of(&file, m)).unwrap_or_default();
            if let Some(fit) = self.fit(&figure, &name, &file, m) {
                drawn.extend(figure.drawn(m, &fit, &worn));
            }
        }
        drawn
    }

    /// What stands for `m`; None: itself.
    fn instead(&mut self, assets: &mut Assets, m: &ModelDraw) -> Option<Vec<ModelDraw>> {
        // One model alone goes by its own name, which takes its file to know.
        let asked = |name: Cow<str>| self.named(&name).is_some() || self.names_a_model_of(&name);
        if m.shape.is_none() && !names_of(m).any(asked) {
            return None;
        }
        let file = assets.file(&m.file)?;
        let (name, all_of_it) = self.asked_for(&file, m)?;
        let Some(name) = name else { return Some(Vec::new()) };
        let figure = self.figure(assets, &name)?;
        let worn = figure.worn(&Shown::of(&file, m));
        // One of its own is that whatever the model shows.
        let worn = if m.shape.is_some() { worn.unwrap_or_default() } else { worn? };
        // A file's figure stands for all of it, the parts beside a body too;
        // and it is drawn once, however many commands the meshes take.
        if !begins(&file, m, all_of_it) {
            return Some(Vec::new());
        }
        Some(figure.drawn(m, &*self.fit(&figure, &name, &file, m)?, &worn))
    }

    /// The bones of the figure `name` on those of `m`, a model of `file`.
    fn fit(&mut self, figure: &Figure, name: &str, file: &File, m: &ModelDraw) -> Option<Arc<Fit>> {
        let key = (name.to_string(), m.file.clone(), m.model);
        let fit = self.fits.entry(key).or_insert_with_key(|(name, stem, model)| {
            let fit = figure.fit(file, *model).map(Arc::new);
            if fit.is_none() {
                tracing::warn!("the model {name} has none of the bones of {stem}");
            }
            fit
        });
        fit.clone()
    }

    /// The figure asked for in the place of `m`, a model of `file` (None:
    /// nothing is to be there), and whether it is in that of the whole file:
    /// its own first, then what goes by its item, then by its file.
    fn asked_for(&self, file: &File, m: &ModelDraw) -> Option<(Option<String>, bool)> {
        let model = file.ccs.object_name(m.model);
        let by_name = |name: &str| {
            let one = || self.named(&format!("{name}+{}", model?)).map(|figure| (figure, false));
            self.named(name).map(|figure| (figure, true)).or_else(one)
        };
        let found = m.shape.as_deref().map(|shape| (Some(shape), true));
        let found = found.or_else(|| names_of(m).find_map(|name| by_name(&name)));
        found.map(|(figure, all_of_it)| (figure.map(String::from), all_of_it))
    }

    /// What stands for the file or the model called `name`, where something
    /// does or nothing is to.
    fn named(&self, name: &str) -> Option<Option<&str>> {
        let own = || self.given.names.get(name).map(|name| Some(name.as_str()));
        self.chosen.get(name).map(Option::as_deref).or_else(own)
    }

    fn names_a_model_of(&self, file: &str) -> bool {
        let of = |name: &String| name.strip_prefix(file).is_some_and(|rest| rest.starts_with('+'));
        self.chosen.keys().any(of) || self.given.names.iter().any(of)
    }

    /// The figure called `name`, once it is made.
    fn figure(&mut self, assets: &mut Assets, name: &str) -> Option<Arc<Figure>> {
        if !self.made.contains_key(name) {
            let (tx, rx) = channel();
            let (make, name) = (self.given.make.clone()?, name.to_string());
            self.made.insert(name.clone(), Made::Soon(rx));
            // Nobody waits any more where the canvas is gone.
            std::thread::spawn(move || drop(tx.send(make(&name))));
        }
        let made = self.made.get_mut(name)?;
        if let Made::Soon(rx) = made {
            let got = if self.given.waits { rx.recv().map_err(|_| TryRecvError::Disconnected) } else { rx.try_recv() };
            match got {
                Ok(Some(figure)) => {
                    assets.set_figure(figure.name().to_string(), figure.file().clone());
                    *made = Made::Here(Arc::new(figure));
                }
                Ok(None) | Err(TryRecvError::Disconnected) => *made = Made::Not,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Made::Here(figure) = made { Some(figure.clone()) } else { None }
    }
}

/// What a mod may call what `m` is of: the item it is, its file on whoever
/// wears a piece of armour (`body.12+ctu1body`), and its file.
fn names_of(m: &ModelDraw) -> impl Iterator<Item = Cow<'_, str>> {
    let on_wearer = pieces_of(m).map(|piece| on_body(piece, m).into());
    m.item.as_deref().map(Cow::Borrowed).into_iter().chain(on_wearer).chain([m.file.as_str().into()])
}

/// The name of `piece` as the one whose body `m` is wears it.
fn on_body(piece: &str, m: &ModelDraw) -> String {
    format!("{piece}+{}", m.file)
}

/// The pieces of armour whoever `m` is of has on.
fn pieces_of(m: &ModelDraw) -> impl Iterator<Item = &str> {
    m.wears.iter().flat_map(|pieces| pieces.iter()).map(String::as_str)
}

fn models_of(frame: &Frame) -> impl Iterator<Item = (usize, &ModelDraw)> {
    frame.cmds.iter().enumerate().filter_map(|(i, c)| match c {
        Cmd::Model(m) => Some((i, &**m)),
        _ => None,
    })
}

/// Whether what goes with a model of `file`, or with `all_of_it`, is drawn at
/// `m`: once, however many commands the meshes take.
fn begins(file: &File, m: &ModelDraw, all_of_it: bool) -> bool {
    let first = whole_model(file).filter(|_| all_of_it).unwrap_or(m.model);
    m.model == first && m.mmats.iter().any(|d| d.index == 0)
}

/// The model of `file` a figure takes the place of: the body, or in a file
/// of rigid ones the first.
fn whole_model(file: &File) -> Option<u32> {
    let drawn = || file.models.iter().filter(|(_, m)| m.mmats.iter().any(|mm| mm.kind != Kind::Shadow));
    let body = drawn().filter(|(_, m)| m.bends()).map(|(&o, _)| o).min();
    body.or_else(|| drawn().map(|(&o, _)| o).min())
}
