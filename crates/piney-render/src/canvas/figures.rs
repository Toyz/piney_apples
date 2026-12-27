//! The figures that stand for models of the game's ([`crate::Figure`]): made
//! on threads as they are first drawn, and put into the frames.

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
    /// What the rules want in a model's place, by the names of both.
    chosen: BTreeMap<String, String>,
    made: HashMap<String, Made>,
    /// A figure's bones on a model's, by the figure, the model's file and the
    /// model.
    fits: HashMap<(String, String, u32), Option<Arc<Fit>>>,
}

impl Wardrobe {
    /// Other figures from here on; those made are forgotten.
    pub fn set(&mut self, given: Figures) {
        *self = Wardrobe { given, chosen: std::mem::take(&mut self.chosen), ..Wardrobe::default() };
    }

    pub fn choose(&mut self, chosen: BTreeMap<String, String>) {
        self.chosen = chosen;
    }

    /// What the figures put in the place of `frame`'s models.
    pub fn dress(&mut self, assets: &mut Assets, frame: &Frame) -> Dressed {
        if self.given.names.is_empty() {
            return Dressed::new();
        }
        let models = frame.cmds.iter().enumerate().filter_map(|(i, c)| match c {
            Cmd::Model(m) => Some((i, m)),
            _ => None,
        });
        models.filter_map(|(i, m)| Some((i, self.instead(assets, m)?))).collect()
    }

    /// What stands for `m`; None: itself.
    fn instead(&mut self, assets: &mut Assets, m: &ModelDraw) -> Option<Vec<ModelDraw>> {
        let whole = self.named(&m.file).map(str::to_string);
        let all_of_it = whole.is_some();
        // One model alone goes by its own name, which takes its file to know.
        if whole.is_none() && !self.names_a_model_of(&m.file) {
            return None;
        }
        let file = assets.file(&m.file)?;
        let alone = || self.named(&format!("{}+{}", m.file, file.ccs.object_name(m.model)?)).map(str::to_string);
        let name = whole.or_else(alone)?;
        let figure = self.figure(assets, &name)?;
        let worn = figure.worn(&Shown::of(&file, m))?;
        // A file's figure stands for all of it, the parts beside a body too;
        // and it is drawn once, however many commands the meshes take.
        let first = whole_model(&file).filter(|_| all_of_it).unwrap_or(m.model);
        if m.model != first || m.mmats.iter().all(|d| d.index != 0) {
            return Some(Vec::new());
        }
        let key = (name, m.file.clone(), m.model);
        let fit = self.fits.entry(key).or_insert_with_key(|(name, stem, model)| {
            let fit = figure.fit(&file, *model).map(Arc::new);
            if fit.is_none() {
                tracing::warn!("the model {name} has none of the bones of {stem}");
            }
            fit
        });
        Some(figure.drawn(m, fit.as_ref()?, &worn))
    }

    /// What stands for the file or the model called `name`.
    fn named(&self, name: &str) -> Option<&str> {
        self.chosen.get(name).or_else(|| self.given.names.get(name)).map(String::as_str)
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

/// The model of `file` a figure takes the place of: the body, or in a file
/// of rigid ones the first.
fn whole_model(file: &File) -> Option<u32> {
    let drawn = || file.models.iter().filter(|(_, m)| m.mmats.iter().any(|mm| mm.kind != Kind::Shadow));
    let body = drawn().filter(|(_, m)| m.bends()).map(|(&o, _)| o).min();
    body.or_else(|| drawn().map(|(&o, _)| o).min())
}
