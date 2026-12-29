//! The textures a frame's commands name, on the GPU: a file's through a
//! palette and the EE's own uploads, kept from frame to frame, and the
//! frame buffer's copies.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use wgpu::util::DeviceExt;

use super::pictures::{self, MAKERS, Makers, OF_TEXT};
use super::pixel::TARGET_FORMAT;
use crate::assets::{Image, Stand};
use crate::letters::{Letters, Line, Sheet, Text, sheet_name};
use crate::{Assets, Filter, Gpu, Upload, Wrap};

/// What a texture is known by: a file's texture through a palette, or a
/// run-time upload by its contents (the same line of text uploaded every
/// frame is one texture); or the frame buffer: this frame's `n`-th copy of
/// it ([`crate::TexRef::FrameBuffer`]), the last frame's picture, or the one
/// put aside ([`crate::TexRef::Kept`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum TexKey {
    Ccs {
        file: String,
        texture: u32,
        clut: u32,
    },
    Upload(u64),
    Copy(usize),
    Previous,
    Kept,
    /// A mod's own picture ([`crate::TexRef::Picture`]), by its name.
    Picture(String),
    /// Not the game's: the lines of text in an upload, larger.
    Letters(u64),
}

/// The part of a line's picture its letters are in, larger.
struct Lines {
    doublings: u32,
    /// Its rows in the game's picture.
    rows: Range<u32>,
    /// Whether some of it is a mod's.
    drawn: bool,
    texture: GpuTex,
}

struct GpuTex {
    texture: wgpu::Texture,
    /// One bind group per sampler (see [`sampler_index`]).
    groups: Vec<wgpu::BindGroup>,
    /// The last frame a run-time upload, or a picture, was in.
    last_used: u64,
    /// Not the game's: what to read in its place, once there is one among
    /// [`Textures::pictures`]. The draws' coordinates stay in this one's
    /// size.
    stand: Option<Stand>,
    /// Not the game's: a picture of a mod's model, with all its levels.
    smooth: bool,
    uses: u8,
}

impl GpuTex {
    fn size(&self) -> (u32, u32) {
        (self.texture.width(), self.texture.height())
    }

    fn texels(&self) -> u64 {
        let level = |n| u64::from(self.texture.width() >> n) * u64::from(self.texture.height() >> n);
        (0..self.texture.mip_level_count()).map(level).sum()
    }
}

/// Run-time uploads of at least this many texels (a movie's picture, a new
/// one every frame) go as soon as a frame does not upload them.
const BIG_UPLOAD: u64 = 256 * 256;
/// Smaller uploads (lines of text, a cursor's icon) are kept this many
/// frames after their last use, for when they come back.
const UPLOAD_KEEP: u64 = 300;

/// One canvas draw. Bytes count RGBA8 texels, not allocator overhead.
#[derive(Clone, Copy, Default)]
pub struct UploadStats {
    pub hits: u32,
    pub restored: u32,
    pub restored_bytes: u64,
    pub created: u32,
    pub created_bytes: u64,
    pub files_created: u32,
    pub file_bytes: u64,
    pub expired: u32,
    pub bypassed: u32,
    pub evicted: u32,
    pub budget: u64,
    pub charged: u64,
    pub payload: u64,
    pub entries: usize,
    pub upload_us: u64,
    pub file_us: u64,
}

// A second tier only for textures the original policy would release.
// Keep its index separate: take_uploads mustn't scan this every frame.
// A minimum charge bounds even tiny textures and their six bind groups.
const MIN_CHARGE: u64 = 64 * 1024;
struct Reserve<T> {
    limit: u64,
    charged: u64,
    payload: u64,
    held: HashMap<u64, (u64, u64, T)>,
    order: BTreeSet<(u64, u64)>,
}

impl<T> Reserve<T> {
    fn new(limit: u64) -> Self {
        Self { limit, charged: 0, payload: 0, held: HashMap::new(), order: BTreeSet::new() }
    }

    fn take(&mut self, key: u64) -> Option<T> {
        let (age, bytes, item) = self.held.remove(&key)?;
        self.order.remove(&(age, key));
        self.charged -= bytes.max(MIN_CHARGE);
        self.payload -= bytes;
        Some(item)
    }

    fn park(&mut self, key: u64, last: u64, bytes: u64, item: T, stats: &mut UploadStats) {
        let charge = bytes.max(MIN_CHARGE);
        if charge > self.limit {
            stats.bypassed += 1;
            return;
        }
        self.take(key);
        self.held.insert(key, (last, bytes, item));
        self.order.insert((last, key));
        self.charged += charge;
        self.payload += bytes;
        while self.charged > self.limit {
            let &(_, oldest) = self.order.first().expect("charged entry");
            self.take(oldest);
            stats.evicted += 1;
        }
    }
}

fn reusable(texels: u64, uses: u8) -> bool {
    // Large one-off pictures (notably movies) still expire immediately.
    texels < BIG_UPLOAD || uses >= 8
}

/// The texels pictures may hold (1 GB) before those that were in
/// none of the last [`PICTURE_KEEP`] frames go, to be read again when they
/// are drawn again.
const PICTURES: u64 = 1 << 28;
const PICTURE_KEEP: u64 = 600;
/// How many texels of pictures are sent to the GPU in a frame, and one more.
const A_FRAME: u64 = 1 << 24;

/// The GS's own sampler for `filter` and `wrap`, its place among the six
/// ([`Textures::group`]). It reads level 0 alone.
pub fn sampler_index(filter: Filter, wrap: Wrap) -> usize {
    (filter == Filter::Linear) as usize * 2 + (wrap == Wrap::Clamp) as usize
}

/// The first of the two that read a texture's smaller levels too
/// ([`Textures::set_smooth_far`]), as a player's picture is always read.
const SMOOTH: usize = 4;
/// How many texels across a slanted surface's pixel those two may take.
const ANISOTROPY: u16 = 16;

/// The one of the two for `wrap`.
pub(super) fn smooth_sampler(wrap: Wrap) -> usize {
    SMOOTH + (wrap == Wrap::Clamp) as usize
}

pub struct Textures {
    /// Not the game's: whether models read the smaller levels.
    smooth_far: bool,
    layout: wgpu::BindGroupLayout,
    samplers: Vec<wgpu::Sampler>,
    held: HashMap<TexKey, GpuTex>,
    missing: HashSet<TexKey>,
    white: GpuTex,
    /// This frame's copies of the frame buffer, by [`TexKey::Copy`] index.
    copies: Vec<GpuTex>,
    /// The last frame's picture ([`TexKey::Previous`]), target-sized.
    previous: Option<GpuTex>,
    /// The picture put aside ([`TexKey::Kept`]), as large as it was.
    kept: Option<GpuTex>,
    /// Frames drawn, for the ages of what goes unused.
    frame_no: u64,
    /// What is drawn in textures' places; None while one is made, or cannot
    /// be. They outlast the game's files, which many of them serve.
    pictures: HashMap<Stand, Option<GpuTex>>,
    /// Those of them the mods draw themselves, by their names.
    own: HashMap<String, Stand>,
    /// The lines of text drawn larger, by their upload's hash, and what
    /// with.
    lines: HashMap<u64, Lines>,
    letters: Letters,
    /// The mods' sheets of letters that are being read.
    sheets: HashMap<Stand, Sheet>,
    /// What makes the pictures, from the first on, and what the letters.
    makers: Option<Makers>,
    writers: Option<Makers>,
    reserve: Reserve<GpuTex>,
    stats: UploadStats,
    tracing: bool,
}

impl Textures {
    pub(super) fn new(gpu: &Gpu) -> Textures {
        let layout = texture_layout(&gpu.device);
        let samplers = [
            (Filter::Nearest, Wrap::Repeat, false),
            (Filter::Nearest, Wrap::Clamp, false),
            (Filter::Linear, Wrap::Repeat, false),
            (Filter::Linear, Wrap::Clamp, false),
            (Filter::Linear, Wrap::Repeat, true),
            (Filter::Linear, Wrap::Clamp, true),
        ]
        .map(|(f, w, smooth)| {
            let filter = if f == Filter::Linear { wgpu::FilterMode::Linear } else { wgpu::FilterMode::Nearest };
            let mode = if w == Wrap::Clamp { wgpu::AddressMode::ClampToEdge } else { wgpu::AddressMode::Repeat };
            gpu.device.create_sampler(&wgpu::SamplerDescriptor {
                label: None,
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: filter,
                min_filter: filter,
                mipmap_filter: if smooth { wgpu::MipmapFilterMode::Linear } else { wgpu::MipmapFilterMode::Nearest },
                lod_max_clamp: if smooth { 32.0 } else { 0.0 },
                anisotropy_clamp: if smooth { ANISOTROPY } else { 1 },
                ..Default::default()
            })
        })
        .to_vec();
        let one = Image { width: 1, height: 1, levels: 1, rgba: vec![255; 4] };
        let white = filled(gpu, &layout, &samplers, &one);
        Textures {
            smooth_far: false,
            layout,
            samplers,
            held: HashMap::new(),
            missing: HashSet::new(),
            white,
            copies: Vec::new(),
            previous: None,
            kept: None,
            frame_no: 0,
            reserve: Reserve::new(
                std::env::var("PINEY_DECK_CACHE_MIB").ok().and_then(|n| n.parse::<u64>().ok()).unwrap_or(0).min(1024)
                    << 20,
            ),
            stats: UploadStats::default(),
            tracing: std::env::var_os("PINEY_REDRAW_CSV").is_some(),
            pictures: HashMap::new(),
            own: HashMap::new(),
            lines: HashMap::new(),
            letters: Letters::default(),
            sheets: HashMap::new(),
            makers: None,
            writers: None,
        }
    }

    /// Not the game's: models read their textures' smaller levels where
    /// they are far or slanted. What was read without them goes.
    pub(super) fn set_smooth_far(&mut self, on: bool) {
        if std::mem::replace(&mut self.smooth_far, on) != on {
            self.forget_files();
        }
    }

    pub(super) fn smooth_far(&self) -> bool {
        self.smooth_far
    }

    /// The sampler a model reads `key` with.
    pub(super) fn model_sampler(&self, key: Option<&TexKey>, filter: Filter, wrap: Wrap) -> usize {
        match key {
            Some(TexKey::Ccs { .. }) if self.smooth_far && filter == Filter::Linear => smooth_sampler(wrap),
            Some(key) if self.doubled(key).is_some() || self.held.get(key).is_some_and(|t| t.smooth) => {
                smooth_sampler(wrap)
            }
            _ => sampler_index(filter, wrap),
        }
    }

    /// How often the picture in `key`'s place is `key` doubled, 0 for a
    /// mod's. It is read by a [`smooth_sampler`]. None without one.
    pub(super) fn doubled(&self, key: &TexKey) -> Option<u32> {
        match key {
            TexKey::Picture(_) => return Some(0),
            TexKey::Letters(line) => return self.lines.get(line).map(|l| if l.drawn { 0 } else { l.doublings }),
            _ => {}
        }
        let t = self.held.get(key)?;
        self.picture(t)?;
        Some(match t.stand.as_ref()? {
            Stand::Picture(_) | Stand::Given(_) => 0,
            Stand::Larger { doublings, .. } => *doublings,
        })
    }

    /// The picture read in `t`'s place.
    fn picture(&self, t: &GpuTex) -> Option<&GpuTex> {
        self.pictures.get(t.stand.as_ref()?)?.as_ref()
    }

    /// The texture's bind group: its view, then its sampler.
    pub fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// A new frame's run-time textures, by the ids its commands name them
    /// with. Those it did not upload go: big ones at once, the rest once
    /// unused for [`UPLOAD_KEEP`] frames.
    pub(super) fn take_uploads(&mut self, gpu: &Gpu, assets: &Assets, uploads: &[Upload]) -> HashMap<u32, TexKey> {
        let start = self.tracing.then(std::time::Instant::now);
        self.stats = UploadStats::default();
        self.frame_no += 1;
        self.take_pictures(gpu);
        self.take_letters();
        let now = self.frame_no;
        let mut named = HashMap::new();
        if assets.has_pictures() {
            uploads.iter().filter_map(|u| u.text.0.as_ref()).for_each(|text| self.ask_letters(assets, text));
        }
        for u in uploads {
            let mut hasher = DefaultHasher::new();
            u.hash(&mut hasher);
            let id = hasher.finish();
            self.write(gpu, assets, id, u);
            let stats = &mut self.stats;
            let key = TexKey::Upload(id);
            let held = match self.held.entry(key.clone()) {
                std::collections::hash_map::Entry::Occupied(e) => {
                    stats.hits += 1;
                    e.into_mut()
                }
                std::collections::hash_map::Entry::Vacant(e) => {
                    if let Some(t) = self.reserve.take(id) {
                        stats.restored += 1;
                        stats.restored_bytes += t.texels() * 4;
                        e.insert(t)
                    } else {
                        let img = crate::assets::upload_image(u);
                        stats.created += 1;
                        stats.created_bytes += img.rgba.len() as u64;
                        e.insert(filled(gpu, &self.layout, &self.samplers, &img))
                    }
                }
            };
            if held.last_used != now {
                held.uses = held.uses.saturating_add(1);
            }
            held.last_used = now;
            named.insert(u.id, key);
        }
        self.lines.retain(|_, l| now - l.texture.last_used < UPLOAD_KEEP);
        let stats = &mut self.stats;
        for (key, t) in self.held.extract_if(|k, t| {
            matches!(k, TexKey::Upload(_))
                && t.last_used != now
                && (t.texels() >= BIG_UPLOAD || now - t.last_used >= UPLOAD_KEEP)
        }) {
            stats.expired += 1;
            if let TexKey::Upload(id) = key
                && reusable(t.texels(), t.uses)
            {
                self.reserve.park(id, t.last_used, t.texels() * 4, t, stats);
            } else {
                stats.bypassed += 1;
            }
        }
        stats.budget = self.reserve.limit;
        stats.charged = self.reserve.charged;
        stats.payload = self.reserve.payload;
        stats.entries = self.reserve.held.len();
        if let Some(at) = start {
            stats.upload_us = at.elapsed().as_micros() as u64;
        }
        named
    }

    pub fn upload_stats(&self) -> UploadStats {
        self.stats
    }

    /// Active textures and copies plus the reserve. Excludes render targets.
    pub fn resident_bytes(&self) -> u64 {
        self.bytes()
    }

    /// The mods’ sheets with the letters of `text`, asked for the first time.
    /// One that is read has all lines written again, so that a frame that
    /// waits for them asks for all of its own before it writes any.
    fn ask_letters(&mut self, assets: &Assets, text: &Line) {
        for sheet in self.letters.new_sheets(text) {
            let Some(stand) = assets.picture(&sheet_name(sheet.0, sheet.1)) else { continue };
            // Read from its file alone, of no texture.
            let of = Image { width: 0, height: 0, levels: 1, rgba: Vec::new() };
            match for_text(&mut self.writers, assets, &stand, of) {
                Some(image) => self.take_sheet(&stand, sheet, image),
                None => drop(self.sheets.insert(stand, sheet)),
            }
        }
    }

    /// `u`, a line of text by the hash `line`, larger, where it is to be.
    fn write(&mut self, gpu: &Gpu, assets: &Assets, line: u64, u: &Upload) {
        let Text(Some(text)) = &u.text else { return };
        if let Some(kept) = self.lines.get_mut(&line) {
            kept.texture.last_used = self.frame_no;
            return;
        }
        if self.letters.size(text, assets.doublings()).is_none() {
            return;
        }
        let small = crate::assets::upload_image(u);
        let make = |stand: &Stand, image| for_text(&mut self.writers, assets, stand, image);
        if let Some(large) = self.letters.written(&small, text, assets.doublings(), make) {
            let texture = self.pictured(gpu, &large.image);
            let rows = large.first..large.first + large.rows;
            self.lines.insert(line, Lines { doublings: large.doublings, rows, drawn: large.drawn, texture });
        }
    }

    /// A mod's sheet of letters read: every line is to be written again.
    fn take_sheet(&mut self, stand: &Stand, sheet: Sheet, image: Image) {
        match self.letters.take(sheet, image) {
            Ok(()) => self.lines.clear(),
            Err(e) => tracing::warn!("{stand:?}: {e}"),
        }
    }

    /// The letters made since the last frame, and the sheets read.
    fn take_letters(&mut self) {
        while let Some((stand, image)) = self.writers.as_ref().and_then(Makers::next) {
            match self.sheets.remove(&stand) {
                Some(sheet) => self.take_sheet(&stand, sheet, image),
                None => self.letters.take_own(stand, image),
            }
        }
    }

    /// The larger picture of `upload`'s rows, all those from `first` to
    /// `last`, and which it has, where there is one.
    pub(super) fn lines(&self, upload: &TexKey, first: f32, last: f32) -> Option<(TexKey, Range<u32>)> {
        let TexKey::Upload(line) = upload else { return None };
        let rows = self.lines.get(line)?.rows.clone();
        (first >= rows.start as f32 && last <= rows.end as f32).then_some((TexKey::Letters(*line), rows))
    }

    /// A kept texture's size, a file's uploaded on first use; None where
    /// the file has no such texture.
    pub(super) fn size(&mut self, gpu: &Gpu, assets: &mut Assets, key: &TexKey) -> Option<(u32, u32)> {
        if let Some(t) = self.held.get(key) {
            let (size, stand) = (t.size(), t.stand.clone());
            if let Some(stand) = stand {
                self.want(gpu, assets, key, stand);
            }
            return Some(size);
        }
        if self.missing.contains(key) {
            return None;
        }
        if let TexKey::Letters(line) = key {
            let l = self.lines.get(line)?;
            let (width, height) = l.texture.size();
            return Some((width >> l.doublings, height >> l.doublings));
        }
        if let TexKey::Picture(name) = key {
            return self.pictures.get(self.own.get(name)?)?.as_ref().map(GpuTex::size);
        }
        let TexKey::Ccs { file, texture, clut } = key else { return None };
        let start = self.tracing.then(std::time::Instant::now);
        let Some(img) = assets.image(file, *texture, *clut, self.smooth_far) else {
            tracing::warn!("gs: no texture {texture} / clut {clut} in {file}");
            self.missing.insert(key.clone());
            return None;
        };
        let stand = assets.stand(file, *texture, *clut, &img);
        let smooth = assets.is_own(file, *texture);
        let t = GpuTex { stand: stand.clone(), smooth, ..filled(gpu, &self.layout, &self.samplers, &img) };
        self.stats.files_created += 1;
        self.stats.file_bytes += t.texels() * 4;
        if let Some(at) = start {
            self.stats.file_us += at.elapsed().as_micros() as u64;
        }
        let size = t.size();
        self.held.insert(key.clone(), t);
        if let Some(stand) = stand {
            self.want(gpu, assets, key, stand);
        }
        Some(size)
    }

    /// Whether the mods' own picture `name` can be drawn: asked for the first
    /// time it is drawn, and there once it is read.
    pub(super) fn own_picture(&mut self, gpu: &Gpu, assets: &Assets, name: &str) -> bool {
        let key = TexKey::Picture(name.to_string());
        if self.missing.contains(&key) {
            return false;
        }
        let Some(stand) = assets.picture(name) else {
            tracing::warn!("no picture {name} among the mods' textures");
            self.missing.insert(key);
            return false;
        };
        if let Some(kept) = self.pictures.get_mut(&stand) {
            kept.iter_mut().for_each(|t| t.last_used = self.frame_no);
        } else {
            // Read from its file alone, of no texture.
            let of = Image { width: 0, height: 0, levels: 1, rgba: Vec::new() };
            let made = self.make(gpu, assets, &stand, of);
            self.pictures.insert(stand.clone(), made);
        }
        let ready = self.pictures.get(&stand).is_some_and(Option::is_some);
        self.own.insert(name.to_string(), stand);
        ready
    }

    /// `stand` made of the texture `image`, now where a frame waits for it.
    fn make(&mut self, gpu: &Gpu, assets: &Assets, stand: &Stand, image: Image) -> Option<GpuTex> {
        if assets.waits_for_pictures() {
            return pictures::made(stand, &image).map(|image| self.pictured(gpu, &image));
        }
        self.makers.get_or_insert_with(|| Makers::new(MAKERS)).ask(stand.clone(), image);
        None
    }

    /// `stand` is drawn in the place of `key` this frame: asked for the first
    /// time, and the game's own texture drawn until it is made, or waited
    /// for.
    fn want(&mut self, gpu: &Gpu, assets: &mut Assets, key: &TexKey, stand: Stand) {
        if let Some(kept) = self.pictures.get_mut(&stand) {
            if let Some(t) = kept {
                t.last_used = self.frame_no;
            }
            return;
        }
        let TexKey::Ccs { file, texture, clut } = key else { return };
        let Some(image) = assets.image(file, *texture, *clut, false) else { return };
        let made = self.make(gpu, assets, &stand, image);
        self.pictures.insert(stand, made);
    }

    fn pictured(&self, gpu: &Gpu, image: &Image) -> GpuTex {
        GpuTex { last_used: self.frame_no, ..filled(gpu, &self.layout, &self.samplers, image) }
    }

    /// The pictures made since the last frame, as many as a frame has time
    /// for; and of too many, those not drawn of late gone.
    fn take_pictures(&mut self, gpu: &Gpu) {
        let mut sent = 0;
        while sent < A_FRAME
            && let Some((stand, image)) = self.makers.as_ref().and_then(Makers::next)
        {
            sent += image.rgba.len() as u64 / 4;
            let t = self.pictured(gpu, &image);
            self.pictures.insert(stand, Some(t));
        }
        if self.pictures.values().flatten().map(GpuTex::texels).sum::<u64>() > PICTURES {
            let now = self.frame_no;
            self.pictures.retain(|_, t| t.as_ref().is_none_or(|t| now - t.last_used < PICTURE_KEEP));
        }
    }

    /// Other pictures from here on, or none.
    pub(super) fn forget_pictures(&mut self) {
        self.pictures.clear();
        self.own.clear();
        self.lines.clear();
        self.letters = Letters::default();
        self.sheets.clear();
        (self.makers, self.writers) = (None, None);
        self.forget_files();
    }

    /// What a draw binds: the texture through sampler `sampler`
    /// ([`sampler_index`]), or white for none.
    pub(super) fn group(&self, key: Option<&TexKey>, sampler: usize) -> &wgpu::BindGroup {
        let tex = key.and_then(|key| match key {
            TexKey::Copy(n) => self.copies.get(*n),
            TexKey::Previous => self.previous.as_ref(),
            TexKey::Kept => self.kept.as_ref(),
            TexKey::Picture(name) => self.pictures.get(self.own.get(name)?)?.as_ref(),
            TexKey::Letters(line) => self.lines.get(line).map(|l| &l.texture),
            _ => self.held.get(key).map(|t| self.picture(t).filter(|_| sampler >= SMOOTH).unwrap_or(t)),
        });
        &tex.unwrap_or(&self.white).groups[sampler]
    }

    /// Room for this frame's copies of the frame buffer. The last frame's
    /// serve again where the size is the same: the copy fills them, or
    /// (`fills` false, part of it past the frame buffer) what it leaves must
    /// be zeros, so those are made anew.
    pub(super) fn make_copies(&mut self, gpu: &Gpu, copies: impl Iterator<Item = ((u32, u32), bool)>) {
        let mut last = std::mem::take(&mut self.copies).into_iter();
        let again = |(size, fills): ((u32, u32), bool)| {
            let kept = last.next().filter(|t| fills && t.size() == size);
            kept.unwrap_or_else(|| copy_texture(gpu, &self.layout, &self.samplers, size))
        };
        self.copies = copies.map(again).collect();
    }

    pub(super) fn copy(&self, n: usize) -> &wgpu::Texture {
        &self.copies[n].texture
    }

    /// Where the last frame's picture goes, of the frame buffer's size.
    pub(super) fn previous(&mut self, gpu: &Gpu, size: (u32, u32)) -> &wgpu::Texture {
        let kept = self.previous.take().filter(|p| p.size() == size);
        let kept = kept.unwrap_or_else(|| copy_texture(gpu, &self.layout, &self.samplers, size));
        &self.previous.insert(kept).texture
    }

    /// Where a picture of `size` is put aside.
    pub(super) fn keep(&mut self, gpu: &Gpu, size: (u32, u32)) -> &wgpu::Texture {
        &self.kept.insert(copy_texture(gpu, &self.layout, &self.samplers, size)).texture
    }

    pub(super) fn keeps(&self) -> bool {
        self.kept.is_some()
    }

    /// The picture put aside gone.
    pub(super) fn forget_kept(&mut self) {
        self.kept = None;
    }

    /// Drop what came from the files, another disc's or stream's being read
    /// from here on.
    pub(super) fn forget_files(&mut self) {
        self.held.retain(|k, _| matches!(k, TexKey::Upload(_)));
        self.reserve = Reserve::new(self.reserve.limit);
        self.missing.clear();
    }

    /// How many files' textures are kept, and how many run-time ones.
    pub fn held(&self) -> (usize, usize) {
        let uploads = self.held.keys().filter(|k| matches!(k, TexKey::Upload(_))).count();
        (self.held.len() - uploads, uploads + self.reserve.held.len())
    }

    /// How many pictures are kept.
    pub(super) fn pictures(&self) -> usize {
        self.pictures.values().flatten().count()
    }

    /// Everything's bytes, the copies with it.
    pub(super) fn bytes(&self) -> u64 {
        let pictures = self.pictures.values().flatten();
        self.reserve.payload
            + 4 * self
                .held
                .values()
                .chain(&self.copies)
                .chain(&self.previous)
                .chain(pictures)
                .chain(self.lines.values().map(|l| &l.texture))
                .map(GpuTex::texels)
                .sum::<u64>()
    }
}

/// `stand`, a letter or a sheet of them, made of `image`: now where a frame
/// waits for it, else by `writers`.
fn for_text(writers: &mut Option<Makers>, assets: &Assets, stand: &Stand, image: Image) -> Option<Image> {
    if assets.waits_for_pictures() {
        return pictures::made(stand, &image);
    }
    writers.get_or_insert_with(|| Makers::new(OF_TEXT)).ask(stand.clone(), image);
    None
}

fn texture_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("texture"),
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

/// A texture of `image`, all its levels.
fn filled(gpu: &Gpu, layout: &wgpu::BindGroupLayout, samplers: &[wgpu::Sampler], image: &Image) -> GpuTex {
    let texture = gpu.device.create_texture_with_data(
        &gpu.queue,
        &wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: image.width, height: image.height, depth_or_array_layers: 1 },
            mip_level_count: image.levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // The art's own values: the GS does not linearise texels.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &image.rgba,
    );
    bound(&gpu.device, layout, samplers, texture)
}

/// An empty texture of the frame buffer's format that the target can be
/// copied into and drawn from; it starts as zeros.
fn copy_texture(
    gpu: &Gpu,
    layout: &wgpu::BindGroupLayout,
    samplers: &[wgpu::Sampler],
    (width, height): (u32, u32),
) -> GpuTex {
    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("frame buffer copy"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TARGET_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    bound(&gpu.device, layout, samplers, texture)
}

/// `texture` with a bind group per sampler.
fn bound(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    samplers: &[wgpu::Sampler],
    texture: wgpu::Texture,
) -> GpuTex {
    let view = texture.create_view(&Default::default());
    let groups = samplers
        .iter()
        .map(|s| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: None,
                layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(s) },
                ],
            })
        })
        .collect();
    GpuTex { texture, groups, last_used: 0, stand: None, smooth: false, uses: 0 }
}

#[cfg(test)]
mod reserve_tests {
    use super::*;
    #[test]
    #[ignore = "requires a headless adapter"]
    fn restore_real_upload_after_expiry() {
        let gpu = Gpu::headless().unwrap();
        let assets = Assets::new(std::sync::Arc::new(piney_data::archive::Archive::new(Vec::new()).unwrap()));
        let img = Upload {
            id: 1,
            width: 2,
            height: 2,
            format: crate::UploadFormat::Psmct32,
            pixels: vec![77; 16],
            clut: None,
            text: Default::default(),
        };
        for limit in [0, 1 << 30] {
            let mut tex = Textures::new(&gpu);
            tex.reserve = Reserve::new(limit);
            tex.take_uploads(&gpu, &assets, std::slice::from_ref(&img));
            assert_eq!(tex.stats.created, 1);
            for _ in 0..UPLOAD_KEEP {
                tex.take_uploads(&gpu, &assets, &[]);
            }
            assert_eq!(tex.stats.expired, 1);
            assert_eq!(tex.stats.payload, if limit > 0 { 16 } else { 0 });
            tex.take_uploads(&gpu, &assets, std::slice::from_ref(&img));
            assert_eq!(tex.stats.restored, u32::from(limit > 0));
            assert_eq!(tex.stats.created, u32::from(limit == 0));
            let mut other = img.clone();
            other.pixels[0] += 1;
            tex.take_uploads(&gpu, &assets, &[other]);
            assert_eq!(tex.stats.created, 1);
            for _ in 0..UPLOAD_KEEP {
                tex.take_uploads(&gpu, &assets, &[]);
            }
            assert_eq!(tex.reserve.payload, if limit > 0 { 32 } else { 0 });
            tex.forget_files();
            assert_eq!(tex.reserve.charged, 0);
            tex.take_uploads(&gpu, &assets, std::slice::from_ref(&img));
            assert_eq!(tex.stats.created, 1);
        }
    }

    #[test]
    fn budget_and_promotion() {
        let mut r = Reserve::new(2 * MIN_CHARGE);
        let mut s = UploadStats::default();
        r.park(1, 20, 4, "one", &mut s);
        r.park(2, 11, 8, "two", &mut s);
        r.park(3, 12, 32, "three", &mut s);
        assert_eq!(s.evicted, 1);
        assert_eq!(r.take(2), None);
        assert_eq!(r.payload, 36);
        assert_eq!(r.take(1), Some("one"));
        assert_eq!(r.charged, MIN_CHARGE);
        r.park(1, 30, MIN_CHARGE + 1, "new", &mut s);
        assert_eq!(r.take(3), None);
        assert_eq!(r.take(1), Some("new"));
        assert_eq!((r.charged, r.payload, r.order.len()), (0, 0, 0));
    }
    #[test]
    fn zero_oversize_and_movies() {
        let mut s = UploadStats::default();
        for n in [0, MIN_CHARGE] {
            let mut r = Reserve::new(n);
            r.park(1, 1, n + 1, (), &mut s);
            assert!(r.held.is_empty());
        }
        assert_eq!(s.bypassed, 2);
        assert!(!reusable(BIG_UPLOAD, 1));
        assert!(reusable(BIG_UPLOAD - 1, 1));
        assert!(reusable(BIG_UPLOAD, 8));
    }
}
