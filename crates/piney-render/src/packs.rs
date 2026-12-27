//! Not the game's: pictures of a player's own in place of its textures
//! (docs/port/textures.md): what one is called, and which there are.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use piney_data::ccs::Ccs;
use piney_data::texture;

/// What a picture for a texture drawn through a palette is called:
/// `TEX_eud1body` through its own `CLT_eud1body`, `TEX_eud1bodyc1` through
/// `CLT_eud1bodyc1`, a colour variant of it. Every palette on the discs is
/// named so; another's would be named beside the texture. A byte that is no
/// plain letter, as three names on the discs have, is `%82`.
pub fn picture_name(texture: &str, palette: &str) -> String {
    let name = match (texture.strip_prefix("TEX_"), palette.strip_prefix("CLT_")) {
        (Some(t), Some(p)) if p.starts_with(t) => format!("TEX_{p}"),
        _ => format!("{texture}+{palette}"),
    };
    let plain = |c: char| c.is_ascii_alphanumeric() || "_-+".contains(c);
    name.chars().map(|c| if plain(c) { c.to_string() } else { format!("%{:02x}", u32::from(c)) }).collect()
}

/// A texture as the game shows it: through its own palette, or as a colour
/// variant.
pub struct Shown {
    /// [`picture_name`].
    pub name: String,
    pub width: u32,
    pub height: u32,
    /// RGBA8 rows as they are stored, bottom-up.
    pub rgba: Vec<u8>,
    pub crc: u32,
}

impl Shown {
    /// The file of a picture for it alone.
    pub fn file_name(&self) -> String {
        format!("{}.{:08x}.png", self.name, self.crc)
    }

    /// The right way up.
    pub fn png(&self) -> Vec<u8> {
        let mut rgba = self.rgba.clone();
        texture::flip_rows(&mut rgba, self.width);
        piney_data::png::encode(self.width, self.height, &rgba)
    }
}

/// The textures of the file `c`, each through its own palette and those of
/// its colour variants (`CLT_eud1bodyc1` is `TEX_eud1body`'s first).
pub fn pictures_of(c: &Ccs) -> piney_data::Result<Vec<Shown>> {
    let (textures, palettes) = texture::read(c)?;
    let name = |object: u32| c.objects.get(object as usize).map_or("", |o| o.name.as_str());
    let mut all = Vec::new();
    for t in &textures {
        let texture = name(t.object);
        let body = texture.strip_prefix("TEX_").unwrap_or(texture);
        let variant = |palette: &str| {
            let rest = palette.strip_prefix("CLT_").and_then(|p| p.strip_prefix(body));
            rest.and_then(|r| r.strip_prefix('c')).is_some_and(|n| n.parse::<u8>().is_ok())
        };
        let mut shown: Vec<_> = palettes.iter().filter(|(k, _)| **k == t.clut || variant(name(**k))).collect();
        shown.sort_by_key(|(k, _)| **k);
        for (k, palette) in shown {
            let (rgba, width) = (t.rgba(palette, 0)?, t.width(0));
            let crc = texture::crc(&rgba, width);
            let name = picture_name(texture, name(*k));
            all.push(Shown { name, width, height: t.height(0), rgba, crc });
        }
    }
    Ok(all)
}

/// What is drawn in place of the game's textures. By default nothing is.
#[derive(Clone, Debug, Default)]
pub struct Pictures {
    pub packs: Arc<Packs>,
    /// A texture without a picture is drawn larger by so many doublings
    /// ([`crate::enlarged`]).
    pub doublings: u32,
    /// A frame waits for what it draws, for a shot; or draws the game's own
    /// until it is made.
    pub waits: bool,
}

/// The mods' pictures, each mod its own, the last to be asked first.
#[derive(Debug, Default)]
pub struct Packs {
    mods: Vec<HashMap<String, Arc<Path>>>,
}

impl Packs {
    /// The `.png` files in each of `folders` and the folders in it, known by
    /// their names alone.
    pub fn of<P: AsRef<Path>>(folders: impl IntoIterator<Item = P>) -> Packs {
        let mods = folders.into_iter().map(|dir| {
            let mut found = HashMap::new();
            pictures_in(dir.as_ref(), 8, &mut found);
            found
        });
        Packs { mods: mods.collect() }
    }

    /// How many pictures there are.
    pub fn len(&self) -> usize {
        self.mods.iter().map(HashMap::len).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The picture for the texture called `name` whose own picture sums to
    /// `crc`: one for this very texture (`NAME.1a2b3c4d.png`), or for all of
    /// the name.
    pub fn find(&self, name: &str, crc: u32) -> Option<&Arc<Path>> {
        let name = name.to_lowercase();
        let exact = format!("{name}.{crc:08x}");
        self.mods.iter().rev().find_map(|m| m.get(&exact).or_else(|| m.get(&name)))
    }
}

/// The `.png` files under `dir` into `found`, by their names in lower case
/// without the ending; of two alike the first in the order of their paths.
fn pictures_in(dir: &Path, deep: u32, found: &mut HashMap<String, Arc<Path>>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    let mut paths: Vec<PathBuf> = entries.filter_map(|e| Some(e.ok()?.path())).collect();
    paths.sort();
    for path in paths {
        if path.is_dir() {
            if deep > 0 {
                pictures_in(&path, deep - 1, found);
            }
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png"))
            && let Some(name) = path.file_stem().and_then(|s| s.to_str())
        {
            found.entry(name.to_lowercase()).or_insert_with(|| path.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of its own under the build's, gone at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let dir = std::env::temp_dir().join(format!("piney-packs-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            Folder(dir)
        }

        fn put(&self, file: &str, bytes: &[u8]) -> PathBuf {
            let path = self.0.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, bytes).unwrap();
            path
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_picture_is_named_after_its_palette() {
        for (texture, palette, name) in [
            ("TEX_eud1body", "CLT_eud1body", "TEX_eud1body"),
            ("TEX_eud1body", "CLT_eud1bodyc1", "TEX_eud1bodyc1"),
            ("TEX_eud1body", "CLT_eak1body", "TEX_eud1body+CLT_eak1body"),
            ("odd", "CLT_odd", "odd+CLT_odd"),
            ("TEX_xddwal\u{82}\u{8c}0", "CLT_xddwal\u{82}\u{8c}0", "TEX_xddwal%82%8c0"),
        ] {
            assert_eq!(picture_name(texture, palette), name);
        }
    }

    /// The exact picture goes before the name's, the later mod's before the
    /// earlier's, and folders and letters' case are nothing.
    #[test]
    fn the_last_mod_and_the_exact_picture_win() {
        let (a, b) = (Folder::new("a"), Folder::new("b"));
        a.put("TEX_wall.png", b"");
        a.put("towns/TEX_door.0000002a.PNG", b"");
        a.put("towns/deep/tex_DOOR.png", b"");
        a.put("TEX_wall.txt", b"");
        b.put("TEX_wall.0000002a.png", b"");
        let p = Packs::of([&a.0, &b.0]);
        let found = |name, crc| p.find(name, crc).map(|p| p.file_name().unwrap().to_str().unwrap().to_string());
        assert_eq!(p.len(), 4);
        assert_eq!(found("TEX_wall", 1).as_deref(), Some("TEX_wall.png"));
        assert_eq!(found("TEX_wall", 42).as_deref(), Some("TEX_wall.0000002a.png"));
        assert_eq!(found("TEX_door", 42).as_deref(), Some("TEX_door.0000002a.PNG"));
        assert_eq!(found("TEX_door", 43).as_deref(), Some("tex_DOOR.png"));
        assert_eq!(found("TEX_floor", 42), None);
        assert!(Packs::of([Path::new("/no/such/folder")]).is_empty());
    }
}
