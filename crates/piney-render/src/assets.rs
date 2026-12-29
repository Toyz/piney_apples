//! What frames refer to by name: `DATA.BIN` members, read once and kept.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use piney_data::archive::Archive;
use piney_data::ccs::Ccs;
use piney_data::model::{self, Model};
use piney_data::scene::Scene;
use piney_data::texture::{self, Clut, Texture};

use crate::packs::{Given, Pictures, picture_name};
use crate::paint::{Paint, Paints};
use crate::{Rgba, Upload, UploadFormat};

/// One CCSF file, read.
pub struct File {
    pub ccs: Ccs,
    pub scene: Scene,
    /// MDL_ object -> model.
    pub models: HashMap<u32, Model>,
    pub textures: Vec<Texture>,
    pub cluts: HashMap<u32, Clut>,
    /// A figure's: which picture of the game's each of its own stands for.
    pub(crate) like: BTreeMap<String, String>,
    /// A figure's: the textures that are pictures of a mod's own, which have
    /// no palette and no levels.
    pub(crate) own: HashMap<u32, Image>,
}

impl File {
    /// A member's bytes read as one.
    pub fn read(bytes: Vec<u8>) -> piney_data::Result<File> {
        let ccs = Ccs::parse(bytes)?;
        let scene = Scene::read(&ccs)?;
        let models = model::models(&ccs)?.into_iter().map(|m| (m.object, m)).collect();
        let (textures, cluts) = texture::read(&ccs)?;
        Ok(File { ccs, scene, models, textures, cluts, like: BTreeMap::new(), own: HashMap::new() })
    }

    pub fn texture(&self, object: u32) -> Option<&Texture> {
        self.textures.iter().find(|t| t.object == object)
    }

    /// What the picture of texture `texture` through palette `clut` is
    /// called.
    pub(crate) fn picture(&self, texture: u32, clut: u32) -> Option<String> {
        let name = |object: u32| self.ccs.objects.get(object as usize).map(|o| o.name.as_str());
        Some(picture_name(name(texture)?, name(clut)?))
    }

    /// How large texture `t` is.
    fn size(&self, t: &Texture) -> (u32, u32) {
        self.own.get(&t.object).map_or((t.width(0), t.height(0)), |i| (i.width, i.height))
    }

    /// The texture and the palette of the picture called `name`, if it has
    /// the size of `texture`.
    fn beside(&self, texture: u32, name: &str) -> Option<(u32, u32)> {
        let of = self.texture(texture)?;
        let like = |t: &&Texture| self.size(t) == self.size(of);
        let pairs = self.textures.iter().filter(like).flat_map(|t| self.cluts.keys().map(|&c| (t.object, c)));
        // Several may have one name, a texture through another's palette too:
        // the one through its own, then the lowest, whatever the map's order.
        let own = |t: u32, c: u32| self.texture(t).is_some_and(|t| t.clut == c);
        let named = pairs.filter(|&(t, c)| self.picture(t, c).is_some_and(|n| n == name));
        let found = named.min_by_key(|&(t, c)| (!own(t, c), t, c));
        if found.is_none() {
            tracing::warn!("no picture {name} of that size beside {:?}", self.picture(texture, of.clut));
        }
        found
    }

    /// What `paints` say of its picture `name`: of it by its own name, or of
    /// the one of the game's it stands for, whose others are then its own.
    fn paint_of<'a>(&self, paints: &'a Paints, name: &str) -> Option<Cow<'a, Paint>> {
        if let Some(p) = paints.get(name) {
            return Some(Cow::Borrowed(p));
        }
        let paint = paints.get(self.like.get(name)?)?;
        let own = |game: &String| {
            let mine = self.like.iter().find(|(_, of)| *of == game);
            mine.map_or_else(|| game.clone(), |(mine, _)| mine.clone())
        };
        let (instead, unlike) = (paint.instead.as_ref().map(own), paint.unlike.as_ref().map(own));
        Some(Cow::Owned(Paint { instead, unlike, ..paint.clone() }))
    }

    /// The levels of `texture` painted as `p` says; left as they are when
    /// what they are to be unlike is not there.
    fn paint(&self, p: &Paint, texture: u32, levels: &mut [Vec<u8>]) {
        let Some(name) = &p.unlike else {
            levels.iter_mut().for_each(|l| p.over(l, None));
            return;
        };
        let other = self.beside(texture, name).and_then(|(t, c)| self.levels(t, c, levels.len() > 1));
        for (l, o) in levels.iter_mut().zip(other.iter().flat_map(|(.., o)| o)) {
            p.over(l, Some(o));
        }
    }

    /// Its levels: the first alone, or all the file has.
    pub(crate) fn levels(&self, texture: u32, clut: u32, all: bool) -> Option<(u32, u32, Vec<Vec<u8>>)> {
        if let Some(own) = self.own.get(&texture) {
            return Some((own.width, own.height, vec![own.rgba.clone()]));
        }
        let t = self.texture(texture)?;
        let c = self.cluts.get(&clut).or_else(|| self.cluts.get(&t.clut))?;
        let many = if all { t.levels.len() } else { 1 };
        let levels: Vec<_> = (0..many).map_while(|l| t.rgba(c, l).ok()).collect();
        (!levels.is_empty()).then(|| (t.width(0), t.height(0), levels))
    }
}

/// An image ready to upload: RGBA8, rows in stored order, alpha as
/// `piney_data::texture` scales it (0x80 -> 255).
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// How many sizes `rgba` holds, each half the one before; 1 or more.
    pub levels: u32,
    pub rgba: Vec<u8>,
}

/// What is drawn in a texture's place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) enum Stand {
    /// A mod's picture.
    Picture(Arc<Path>),
    /// One the program brings.
    Given(Given),
    /// The texture itself, larger: the hash of its texels, for the same one
    /// in another file.
    Larger { texels: u64, doublings: u32 },
}

/// The longest side a texture is enlarged to.
const LARGEST: u32 = 4096;

/// `DATA.BIN`'s members by stem, read on first use.
pub struct Assets {
    archive: Arc<Archive>,
    /// Files looked up before the archive's: a stream's own, while it
    /// plays.
    overlay: Option<Arc<Archive>>,
    files: HashMap<String, Option<Arc<File>>>,
    /// Not the game's: the files of figures ([`crate::Figure`]), by names no
    /// member has.
    figures: HashMap<String, Arc<File>>,
    /// The overlay's files, read on a thread since it was set: a stream's
    /// models are first drawn well into it (Skeith's in stream 5 at frame
    /// 1834), and reading their file then held that frame 135 ms.
    warm: Option<Receiver<(String, Arc<File>)>>,
    /// Not the game's: what to draw in its textures' place.
    pictures: Pictures,
    /// Not the game's: its textures in other colours.
    paints: Paints,
}

/// Every member of `archive` read in order on a thread, sent as it is
/// read; the thread stops when the receiver is gone. Members that do not
/// read are left to [`Assets::file`], which says so.
fn warm(archive: Arc<Archive>) -> Receiver<(String, Arc<File>)> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        for m in archive.members() {
            let stem = m.stem();
            let Ok(f) = archive.inflate_named(&stem).and_then(File::read) else { continue };
            if tx.send((stem, Arc::new(f))).is_err() {
                break;
            }
        }
    });
    rx
}

impl Assets {
    pub fn new(archive: Arc<Archive>) -> Self {
        Assets {
            archive,
            overlay: None,
            files: HashMap::new(),
            figures: HashMap::new(),
            warm: None,
            pictures: Pictures::default(),
            paints: Paints::default(),
        }
    }

    pub fn archive(&self) -> &Arc<Archive> {
        &self.archive
    }

    /// Another disc's `DATA.BIN` (the launcher's choice): every file read
    /// so far is dropped, and the overlay with them.
    pub fn set_archive(&mut self, archive: Arc<Archive>) {
        self.archive = archive;
        self.overlay = None;
        self.warm = None;
        self.files.clear();
        self.figures.clear();
    }

    /// `file` under `name`, or none under any name from here on.
    pub(crate) fn set_figure(&mut self, name: String, file: Arc<File>) {
        self.figures.insert(name, file);
    }

    pub(crate) fn forget_figures(&mut self) {
        self.figures.clear();
    }

    /// Look members up in `overlay` first; true when that changed what is
    /// looked up (and every file read so far is dropped). The overlay's
    /// files start reading on a thread.
    pub fn set_overlay(&mut self, overlay: Option<Arc<Archive>>) -> bool {
        let same = match (&self.overlay, &overlay) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if !same {
            self.warm = overlay.clone().map(warm);
            self.overlay = overlay;
            self.files.clear();
        }
        !same
    }

    pub(crate) fn set_pictures(&mut self, pictures: Pictures) {
        self.pictures = pictures;
    }

    pub(crate) fn set_paints(&mut self, paints: Paints) {
        self.paints = paints;
    }

    /// The texture and the palette of `f` drawn for `texture` and `clut`,
    /// and how: the rules' word on that picture.
    fn painted(&self, f: &File, texture: u32, clut: u32) -> (u32, u32, Option<Cow<'_, Paint>>) {
        let paint = (!self.paints.is_empty()).then(|| f.paint_of(&self.paints, &f.picture(texture, clut)?)).flatten();
        let instead = paint.as_ref().and_then(|p| f.beside(texture, p.instead.as_ref()?));
        let (texture, clut) = instead.unwrap_or((texture, clut));
        (texture, clut, paint)
    }

    /// Whether a frame waits for the pictures it draws.
    pub(crate) fn waits_for_pictures(&self) -> bool {
        self.pictures.waits
    }

    /// How often a texture without a picture is doubled.
    pub(crate) fn doublings(&self) -> u32 {
        self.pictures.doublings
    }

    /// Whether anything may be drawn in place of the game's.
    pub(crate) fn has_pictures(&self) -> bool {
        self.pictures.doublings > 0 || !self.pictures.packs.is_empty()
    }

    /// The mods' own picture of this name.
    pub(crate) fn picture(&self, name: &str) -> Option<Stand> {
        let packs = &self.pictures.packs;
        packs.find(name, 0).cloned().map(Stand::Picture).or_else(|| packs.given(name).map(Stand::Given))
    }

    /// What is drawn in place of `image`, texture `texture` of `stem`
    /// through palette `clut`, if not itself.
    pub(crate) fn stand(&mut self, stem: &str, texture: u32, clut: u32, image: &Image) -> Option<Stand> {
        let Pictures { packs, doublings, .. } = self.pictures.clone();
        let texels = image.rgba.get(..image.width as usize * image.height as usize * 4)?;
        if !packs.is_empty() {
            let f = self.file(stem)?;
            let (texture, clut, paint) = self.painted(&f, texture, clut);
            // The checksum is of the disc's own colours.
            let own = paint.is_some_and(|p| p.recolours()).then(|| f.levels(texture, clut, false)).flatten();
            let crc = texture::crc(own.as_ref().map_or(texels, |(.., own)| &own[0]), image.width);
            if let Some(path) = packs.find(&f.picture(texture, clut)?, crc) {
                return Some(Stand::Picture(path.clone()));
            }
        }
        // The largest are left at a size every device takes.
        let fits = |n: &u32| image.width.max(image.height) << n <= LARGEST;
        let doublings = (1..=doublings).rev().find(fits)?;
        let mut hasher = DefaultHasher::new();
        (image.width, texels).hash(&mut hasher);
        Some(Stand::Larger { texels: hasher.finish(), doublings })
    }

    /// Whether `texture` of `stem` is a mod's own picture, read smoothly.
    pub(crate) fn is_own(&mut self, stem: &str, texture: u32) -> bool {
        self.file(stem).is_some_and(|f| f.own.contains_key(&texture))
    }

    /// The member `stem`, or None when it is missing or does not read.
    pub fn file(&mut self, stem: &str) -> Option<Arc<File>> {
        if let Some(f) = self.figures.get(stem) {
            return Some(f.clone());
        }
        if let Some(rx) = &self.warm {
            while let Ok((name, f)) = rx.try_recv() {
                self.files.entry(name).or_insert(Some(f));
            }
        }
        if let Some(f) = self.files.get(stem) {
            return f.clone();
        }
        let file = (|| -> piney_data::Result<File> {
            let bytes = match self.overlay.as_ref().map(|o| o.inflate_named(stem)) {
                Some(Ok(b)) => b,
                _ => self.archive.inflate_named(stem)?,
            };
            File::read(bytes)
        })();
        let file = match file {
            Ok(f) => Some(Arc::new(f)),
            Err(e) => {
                tracing::warn!("{stem}: {e}");
                None
            }
        };
        self.files.insert(stem.to_string(), file.clone());
        file
    }

    /// The files read and kept: how many, and their members' bytes.
    pub fn held(&self) -> (usize, u64) {
        let read = self.files.values().flatten();
        (read.clone().count(), read.map(|f| f.ccs.data.len() as u64).sum())
    }

    /// Texture `texture` of `stem` through palette `clut`: level 0, and with
    /// `smaller` the levels after it, the file's own, which the game does
    /// not reach (docs/engine/render.md, "Texture filtering"), then made
    /// ones down to 1x1.
    pub fn image(&mut self, stem: &str, texture: u32, clut: u32, smaller: bool) -> Option<Image> {
        let f = self.file(stem)?;
        let (texture, clut, paint) = self.painted(&f, texture, clut);
        let smaller = smaller || f.own.contains_key(&texture);
        let (width, height, mut levels) = f.levels(texture, clut, smaller)?;
        if let Some(p) = &paint {
            f.paint(p, texture, &mut levels);
        }
        if smaller {
            levels = texture::mip_chain(width, height, levels);
        }
        Some(Image { width, height, levels: levels.len() as u32, rgba: levels.concat() })
    }
}

/// A run-time texture to RGBA, its palette's alpha scaled as the file
/// textures' are.
pub fn upload_image(u: &Upload) -> Image {
    let palette: Vec<[u8; 4]> =
        u.colours().iter().map(|&Rgba([r, g, b, a])| [r, g, b, (u16::from(a) * 2).min(255) as u8]).collect();
    let (w, h) = (u32::from(u.width), u32::from(u.height));
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    if u.format == UploadFormat::Psmct32 {
        for i in 0..(w * h) as usize {
            let t: [u8; 4] = u.pixels.get(4 * i..4 * i + 4).and_then(|t| t.try_into().ok()).unwrap_or([0; 4]);
            rgba.extend_from_slice(&[t[0], t[1], t[2], (u16::from(t[3]) * 2).min(255) as u8]);
        }
        return Image { width: w, height: h, levels: 1, rgba };
    }
    for i in 0..(w * h) as usize {
        let index = match u.format {
            UploadFormat::Psmt8 => u.pixels.get(i).copied().unwrap_or(0),
            UploadFormat::Psmt4 => u.pixels.get(i / 2).map_or(0, |b| if i % 2 == 0 { b & 0xf } else { b >> 4 }),
            UploadFormat::Psmct32 => unreachable!(),
        };
        rgba.extend_from_slice(&palette.get(index as usize).copied().unwrap_or([0; 4]));
    }
    Image { width: w, height: h, levels: 1, rgba }
}
