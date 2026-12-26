//! `--convert-textures`: a texture pack made for an emulator, as a mod's
//! pictures (docs/port/textures.md). Such a pack names its files by sums
//! over the console's memory, which say nothing here. So a picture is known
//! by its looks: it goes to the texture it is most like.

mod dds;
mod look;

use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, BufWriter, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use piney_data::texture;
use piney_mods::TEXTURES;
use piney_render::Shown;

use look::Look;

/// How many files are read at a time.
const THREADS: usize = 4;

/// How far apart a picture and its texture may be, of 255. One only enlarged
/// is at 1 from it; half of a published pack's are within 4, and at 14 they
/// are still right. Further off are other people in clothes of the same cut.
const LIKE: f32 = 14.0;

/// How far their patterns have to agree: those of a pack's do by 0.7 and
/// more, two pictures only as dark or as clear by 0.5 at most.
const AGREE: f32 = 0.6;

/// Textures no further apart than this are one to the eye: a picture is for
/// all of them, but where another is nearer.
const TWINS: f32 = 1.0;

/// How a line that says how far it is begins.
const PROGRESS: &str = "pictures ";

/// What a conversion did.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Converted {
    pub pictures: usize,
    /// Those that are like no texture, or cannot be read, and why.
    pub left: Vec<(PathBuf, String)>,
    pub written: usize,
    pub kept: usize,
}

impl std::fmt::Display for Converted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} textures written, from {} pictures", self.written, self.pictures)?;
        if self.kept > 0 {
            write!(f, "; {} there already and left alone", self.kept)?;
        }
        if !self.left.is_empty() {
            write!(f, "; {} pictures without a texture, listed in {LEFT}", self.left.len())?;
        }
        Ok(())
    }
}

/// The list of the pictures left out, in the mod's folder.
const LEFT: &str = "left-out.txt";

/// A texture of the game's, and the files it goes by.
struct Known {
    look: Look,
    files: Vec<String>,
}

/// A picture of the pack for the texture `texture`.
#[derive(Clone, Copy)]
struct Offer {
    texture: usize,
    apart: f32,
}

/// What a picture of the pack is like.
struct Seen {
    texels: u64,
    /// The textures for it, were its rows stored as the game's are, the
    /// bottom one first; and were it the right way up.
    ways: [Like; 2],
}

/// The textures a picture is like, one way up.
struct Like {
    offers: Vec<Offer>,
    /// The nearest with its pattern, even one too far from it.
    nearest: Option<Offer>,
    /// Its alpha is the console's, 128 for opaque.
    half: bool,
}

impl Like {
    fn apart(&self) -> f32 {
        self.nearest.map_or(f32::INFINITY, |o| o.apart)
    }
}

/// The pictures in `pack` and the folders in it as a mod of its name in the
/// folder `mods`, each named as the texture of `discs` it is most like. The
/// mod's folder is given too.
pub fn pack(discs: &[PathBuf], pack: &Path, mods: &Path) -> Result<(PathBuf, Converted), String> {
    let fault = |path: &Path| {
        let path = path.display().to_string();
        move |e: std::io::Error| format!("{path}: {e}")
    };
    let whole = pack.canonicalize().map_err(fault(pack))?;
    if mods.canonicalize().is_ok_and(|mods| whole.starts_with(mods)) {
        return Err(format!("{}: a pack to convert has to be outside the mods folder", pack.display()));
    }
    let name = whole.file_name().and_then(|n| n.to_str()).unwrap_or("Textures");
    let files = pictures(pack)?;
    let known = Mutex::new(HashMap::new());
    super::export::each(discs, &|p: Shown| {
        note(&known, &p);
        Ok(())
    })?;
    let dir = piney_mods::for_textures(mods, name, "Textures converted from a pack made for an emulator.");
    let dir = dir.map_err(fault(mods))?;
    into(known, &files, &dir).map(|done| (dir, done))
}

/// The same for the textures of one archive.
#[cfg(test)]
pub fn archive(archive: &piney_data::archive::Archive, pack: &Path, dir: &Path) -> Result<Converted, String> {
    let known = Mutex::new(HashMap::new());
    super::export::each_of(archive, &Mutex::default(), &|p: Shown| {
        note(&known, &p);
        Ok(())
    })?;
    std::fs::create_dir_all(dir.join(TEXTURES)).unwrap();
    into(known, &pictures(pack)?, dir)
}

type Textures = HashMap<(u32, u32), Known>;

fn note(known: &Mutex<Textures>, p: &Shown) {
    let key = (p.crc, p.width);
    let named = |all: &mut Textures| all.get_mut(&key).map(|k| k.files.push(p.file_name())).is_some();
    if !named(&mut known.lock().unwrap_or_else(PoisonError::into_inner)) {
        let look = Look::of(&p.rgba, p.width, p.height, u8::MAX);
        let mut all = known.lock().unwrap_or_else(PoisonError::into_inner);
        all.entry(key).or_insert(Known { look, files: Vec::new() }).files.push(p.file_name());
    }
}

/// `files` into the textures folder of the mod in `dir`.
fn into(known: Mutex<Textures>, files: &[PathBuf], dir: &Path) -> Result<Converted, String> {
    let mut known: Vec<Known> = known.into_inner().unwrap_or_else(PoisonError::into_inner).into_values().collect();
    known.iter_mut().for_each(|k| k.files.sort());
    known.sort_by(|a, b| a.files.cmp(&b.files));

    let seen = spread("looked at", files, |path| see(path, &known));
    let mut done = Converted { pictures: files.len(), ..Converted::default() };
    // A pack is made one way up, which is not told by every picture alone.
    let stored = seen.iter().flatten().filter(|s| s.ways.iter().any(|w| !w.offers.is_empty()));
    let stored = stored.map(|s| s.ways[0].apart().total_cmp(&s.ways[1].apart()) as i32);
    let way = usize::from(stored.sum::<i32>() > 0);

    let mut best: HashMap<usize, Vec<(usize, f32)>> = HashMap::new();
    for (i, s) in seen.iter().enumerate() {
        match s {
            None => done.left.push((files[i].clone(), "cannot be read".into())),
            Some(s) if s.ways[way].offers.is_empty() => {
                // Twice as far off a name still helps whoever looks for it.
                let near = s.ways[way].nearest.filter(|o| o.apart <= 2.0 * LIKE);
                let near = near.map(|o| (&known[o.texture].files[0], o.apart));
                let why = near.map(|(name, apart)| format!("not like enough: {name} is nearest, {apart:.0} apart"));
                done.left.push((files[i].clone(), why.unwrap_or_else(|| "like no texture".into())));
            }
            Some(s) => s.ways[way].offers.iter().for_each(|o| best.entry(o.texture).or_default().push((i, o.apart))),
        }
    }
    // The nearest picture is a texture's; of those as near the largest, the
    // others being its smaller levels.
    let mut uses: Vec<Vec<usize>> = vec![Vec::new(); files.len()];
    for (texture, offers) in best {
        let least = offers.iter().map(|o| o.1).fold(f32::INFINITY, f32::min);
        let texels = |i: usize| seen[i].as_ref().map_or(0, |s| s.texels);
        let near = offers.iter().filter(|o| o.1 <= least + TWINS).map(|o| o.0);
        if let Some(i) = near.max_by_key(|&i| (texels(i), Reverse(i))) {
            uses[i].push(texture);
        }
    }

    let jobs: Vec<(usize, Vec<usize>)> = uses.into_iter().enumerate().filter(|(_, u)| !u.is_empty()).collect();
    let wrote = spread("written", &jobs, |(i, textures)| {
        let change = Change { flip: way == 0, double: seen[*i].as_ref().is_some_and(|s| s.ways[way].half) };
        let mut done = (0, 0);
        for &t in textures {
            for name in &known[t].files {
                let new = write(&files[*i], &dir.join(TEXTURES).join(name), change)?;
                *(if new { &mut done.0 } else { &mut done.1 }) += 1;
            }
        }
        Ok::<_, String>(done)
    });
    for one in wrote {
        let (new, old) = one?;
        done.written += new;
        done.kept += old;
    }
    if !done.left.is_empty() {
        let list: String = done.left.iter().map(|(p, why)| format!("{}: {why}\n", p.display())).collect();
        std::fs::write(dir.join(LEFT), list).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    Ok(done)
}

/// What the picture `path` is like; None for one that cannot be read.
fn see(path: &Path, known: &[Known]) -> Option<Seen> {
    let read = read(path).map_err(|e| tracing::warn!("{}: {e}", path.display()));
    let (width, height, rgba) = read.ok()?;
    // Packs have either for opaque, some both.
    let looks = [128, u8::MAX].map(|opaque| Look::of(&rgba, width, height, opaque));
    let way = |over: bool| {
        let likes = looks.each_ref().map(|l| if over { like(&l.upside_down(), known) } else { like(l, known) });
        let [half, whole] = likes;
        if half.apart() < whole.apart() { Like { half: true, ..half } } else { whole }
    };
    Some(Seen { texels: u64::from(width) * u64::from(height), ways: [way(false), way(true)] })
}

/// The textures `look` may be a picture of.
fn like(look: &Look, known: &[Known]) -> Like {
    /// So many of the roughly nearest are looked at closely.
    const CLOSELY: usize = 16;
    let shaped = known.iter().enumerate().filter(|(_, k)| k.look.shaped_as(look));
    let mut near: Vec<(f32, usize)> = shaped.map(|(i, k)| (k.look.roughly_apart(look), i)).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(CLOSELY);
    let apart = near.iter().map(|&(_, i)| Offer { texture: i, apart: known[i].look.apart(look) });
    let mut offers: Vec<Offer> = apart.filter(|o| known[o.texture].look.agrees(look) >= AGREE).collect();
    let nearest = offers.iter().copied().min_by(|a, b| a.apart.total_cmp(&b.apart));
    let most = nearest.map_or(0.0, |o| (o.apart + TWINS).min(LIKE));
    offers.retain(|o| o.apart <= most);
    Like { offers, nearest, half: false }
}

/// What has to be done to a picture before it is one of a mod's.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Change {
    flip: bool,
    /// Its alpha is the console's, 128 for opaque.
    double: bool,
}

/// The picture `from` as the PNG `to`, unless there is one.
fn write(from: &Path, to: &Path, change: Change) -> Result<bool, String> {
    let fault = |e: std::io::Error| format!("{}: {e}", to.display());
    let mut file = match File::create_new(to) {
        Ok(f) => f,
        Err(e) if e.kind() == ErrorKind::AlreadyExists => return Ok(false),
        Err(e) => return Err(fault(e)),
    };
    if change == (Change { flip: false, double: false }) && ending(from).as_deref() == Some("png") {
        std::io::copy(&mut File::open(from).map_err(fault)?, &mut file).map_err(fault)?;
        return Ok(true);
    }
    let (width, height, mut rgba) = read(from).map_err(|e| format!("{}: {e}", from.display()))?;
    if change.flip {
        texture::flip_rows(&mut rgba, width);
    }
    if change.double {
        rgba.iter_mut().skip(3).step_by(4).for_each(|a| *a = a.saturating_mul(2));
    }
    let mut png = png::Encoder::new(BufWriter::new(file), width, height);
    png.set_color(png::ColorType::Rgba);
    png.set_compression(png::Compression::Fast);
    let done = png.write_header().and_then(|mut w| w.write_image_data(&rgba));
    done.map(|()| true).map_err(|e| format!("{}: {e}", to.display()))
}

fn ending(path: &Path) -> Option<String> {
    Some(path.extension()?.to_str()?.to_ascii_lowercase())
}

/// A picture's size, and its RGBA8 pixels in the file's order.
type Pixels = (u32, u32, Vec<u8>);

fn read(path: &Path) -> Result<Pixels, Box<dyn std::error::Error>> {
    match ending(path).as_deref() {
        Some("dds") => Ok(dds::read(&std::fs::read(path)?)?),
        _ => piney_render::read_png(BufReader::new(File::open(path)?)),
    }
}

/// The pictures of `pack`, one at least.
fn pictures(pack: &Path) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    find(pack, &mut files).map_err(|e| format!("{}: {e}", pack.display()))?;
    if files.is_empty() { Err(format!("{}: no PNG or DDS files", pack.display())) } else { Ok(files) }
}

/// Those in `dir` and the folders in it, in the order of their paths.
fn find(dir: &Path, files: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut paths = std::fs::read_dir(dir)?.map(|e| Ok(e?.path())).collect::<std::io::Result<Vec<_>>>()?;
    paths.sort();
    for path in paths {
        // A link to a folder may lead round in a circle.
        if path.is_dir() && !path.is_symlink() {
            find(&path, files)?;
        } else if matches!(ending(&path).as_deref(), Some("png" | "dds")) {
            files.push(path);
        }
    }
    Ok(())
}

/// `work` on each of `all` the pictures, some at a time. How far it is goes
/// out in lines of [`PROGRESS`] and what is being `done`, for the launcher too.
fn spread<T: Sync, R: Send>(done: &str, all: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let (next, ready) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let one = |item: &T| {
        let result = work(item);
        let n = ready.fetch_add(1, Ordering::Relaxed) + 1;
        if n.is_multiple_of(100) {
            println!("{PROGRESS}{done} {n} of {}", all.len());
        }
        result
    };
    let some = || {
        let mine = std::iter::from_fn(|| {
            let i = next.fetch_add(1, Ordering::Relaxed);
            Some((i, one(all.get(i)?)))
        });
        mine.collect::<Vec<_>>()
    };
    let mut done: Vec<(usize, R)> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..THREADS).map(|_| s.spawn(some)).collect();
        threads.into_iter().flat_map(|t| t.join().expect("a picture's thread")).collect()
    });
    done.sort_by_key(|(i, _)| *i);
    done.into_iter().map(|(_, r)| r).collect()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use piney_data::archive::Archive;

    use super::*;

    /// A folder of its own under the build's, gone at the end.
    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Refused before a disc is read: a folder without pictures, none at
    /// all, and one a second conversion would find its own pictures in.
    #[test]
    fn what_is_no_pack_is_refused() {
        let folder = Folder(std::env::temp_dir().join(format!("piney-convert-none-{}", std::process::id())));
        let mods = folder.0.join("mods");
        std::fs::create_dir_all(mods.join("mine")).unwrap();
        std::fs::write(folder.0.join("readme.txt"), "").unwrap();
        let refused = |dir: &Path| pack(&[], dir, &mods).unwrap_err();
        assert!(refused(&folder.0).ends_with(": no PNG or DDS files"));
        assert!(refused(&mods.join("mine")).ends_with("outside the mods folder"));
        assert!(refused(&folder.0.join("nothing")).contains("nothing: "));
        assert_eq!(std::fs::read_dir(&mods).unwrap().count(), 1);
    }

    /// What a pack for an emulator makes of the texture `from`: twice as
    /// large, a little lighter, its last row first, 128 for opaque, with a
    /// few specks past that as an enlarger leaves them.
    fn remake(from: &Path) -> Pixels {
        let (width, _, mut rgba) = read(from).unwrap();
        texture::flip_rows(&mut rgba, width);
        let mut large = piney_render::enlarged(&rgba, width as usize, 1);
        for [r, g, b, a] in large.as_chunks_mut::<4>().0 {
            [r, g, b].into_iter().for_each(|c| *c = c.saturating_add(4));
            *a = a.div_ceil(2);
        }
        large.iter_mut().skip(3).step_by(4 * 97).for_each(|a| *a += *a / 3);
        (2 * width, large.len() as u32 / (8 * width), large)
    }

    /// Of a disc's textures some remade as a pack for an emulator has them,
    /// under names that say nothing: each comes back as the texture it was,
    /// the right way up and as clear.
    #[test]
    fn a_pack_for_an_emulator_is_known_by_its_looks() {
        let iso = crate::check_image("infection");
        if !iso.exists() {
            eprintln!("infection.iso not present; skipped");
            return;
        }
        let archive = Archive::new(crate::open_disc(&iso).unwrap().read_path("DATA/DATA.BIN").unwrap()).unwrap();
        let folder = Folder(std::env::temp_dir().join(format!("piney-convert-{}", std::process::id())));
        let [own, theirs, back] = ["own", "theirs/deep", "back"].map(|n| folder.0.join(n));
        crate::extra::export::archive(&archive, &own).unwrap();
        std::fs::create_dir_all(&theirs).unwrap();
        let mut files = Vec::new();
        find(&own, &mut files).unwrap();
        let some: Vec<(usize, PathBuf)> = files.into_iter().step_by(15).enumerate().collect();
        spread("remade", &some, |(i, path)| {
            let (w, h, rgba) = remake(path);
            // Half of them as the one kind of file, half as the other.
            let (kind, file) = match i % 2 {
                0 => ("png", piney_data::png::encode(w, h, &rgba)),
                _ => ("DDS", dds::tests::bgra(w, h, &rgba)),
            };
            std::fs::write(theirs.join(format!("{i:04x}.{kind}")), file).unwrap();
        });
        // One like nothing, and one that is no picture.
        let noise: Vec<u8> = (0..64u32 * 64 * 4).map(|i| (i.wrapping_mul(2_654_435_761) >> 24) as u8 | 1).collect();
        std::fs::write(theirs.join("noise.png"), piney_data::png::encode(64, 64, &noise)).unwrap();
        std::fs::write(theirs.join("torn.png"), b"no picture").unwrap();

        let done = super::archive(&archive, &folder.0.join("theirs"), &back).unwrap();
        println!("{done}");
        assert_eq!((done.pictures, done.kept), (some.len() + 2, 0));
        let left: Vec<_> = done.left.iter().map(|(p, why)| (p.file_name().unwrap().to_str().unwrap(), why)).collect();
        let [("noise.png", like), ("torn.png", torn)] = left[..] else { panic!("{left:?}") };
        assert!(like.starts_with("like no texture") && torn == "cannot be read", "{left:?}");
        assert_eq!(std::fs::read_to_string(back.join(LEFT)).unwrap().lines().count(), 2);

        let missing: Vec<_> =
            some.iter().filter(|(_, p)| !back.join(TEXTURES).join(p.file_name().unwrap()).exists()).collect();
        println!("{} of {} not under their own names", missing.len(), some.len());
        assert!(missing.len() * 200 <= some.len(), "{missing:?}");
        for (_, path) in some.iter().filter(|s| !missing.contains(s)) {
            let ((w, h, was), (w2, h2, is)) =
                (read(path).unwrap(), read(&back.join(TEXTURES).join(path.file_name().unwrap())).unwrap());
            assert_eq!((2 * w, 2 * h), (w2, h2), "{}", path.display());
            let (was, is) = (Look::of(&was, w, h, u8::MAX), Look::of(&is, w2, h2, u8::MAX));
            assert!(was.apart(&is) < 6.0, "{}: {} apart", path.display(), was.apart(&is));
        }

        // Again: what is there is left alone.
        let again = super::archive(&archive, &folder.0.join("theirs"), &back).unwrap();
        assert_eq!((again.written, again.kept), (0, done.written));
    }
}
