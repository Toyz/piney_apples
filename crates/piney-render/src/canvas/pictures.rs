//! What is drawn in the textures' place ([`crate::Pictures`]) made: players'
//! PNGs read, and textures enlarged, on threads of their own, so that no
//! frame waits for one.

use std::fs::File;
use std::io::{BufRead, BufReader, Cursor, Seek};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use piney_data::keyed::SharedSync;
use piney_data::model::Model;
use piney_data::texture;

use crate::assets::{Image, Stand};
use crate::{MmatDraw, ModelDraw, VertexEdits, Wrap};

/// The largest side a picture may have, which every device takes.
const SIDE: u32 = 8192;

/// A PNG as a texture: its rows as the game stores them, and its smaller
/// levels.
fn read(png: impl BufRead + Seek) -> Result<Image, Box<dyn std::error::Error>> {
    let (width, height, mut rgba) = read_png(png)?;
    texture::flip_rows(&mut rgba, width);
    let levels = texture::mip_chain(width, height, vec![rgba]);
    Ok(Image { width, height, levels: levels.len() as u32, rgba: levels.concat() })
}

/// A PNG of any kind as its width, its height and RGBA8, top row first.
pub fn read_png(png: impl BufRead + Seek) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
    let limits = png::Limits { bytes: SIDE as usize * SIDE as usize * 4 };
    let mut decoder = png::Decoder::new_with_limits(png, limits);
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info()?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w > SIDE || h > SIDE {
        return Err(format!("{w} x {h}, past {SIDE} a side").into());
    }
    let mut buf = vec![0; reader.output_buffer_size().ok_or("too large")?];
    let info = reader.next_frame(&mut buf)?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::GrayscaleAlpha => buf.as_chunks().0.iter().flat_map(|&[l, a]| [l, l, l, a]).collect(),
        other => return Err(format!("its colours are {other:?}").into()),
    };
    Ok((w, h, rgba))
}

/// `image` larger by `doublings`, with its smaller levels.
fn larger(image: &Image, doublings: u32) -> Image {
    let (width, height) = (image.width << doublings, image.height << doublings);
    let rgba = crate::enlarged(&image.rgba, image.width as usize, doublings);
    let levels = texture::mip_chain(width, height, vec![rgba]);
    Image { width, height, levels: levels.len() as u32, rgba: levels.concat() }
}

/// `stand` made, for the texture `image`; None for a picture that cannot be
/// read, which the log says.
pub(super) fn made(stand: &Stand, image: &Image) -> Option<Image> {
    match stand {
        Stand::Larger { doublings, .. } => Some(larger(image, *doublings)),
        Stand::Picture(path) => {
            let read = File::open(path).map_err(Into::into).and_then(|f| read(BufReader::new(f)));
            read.map_err(|e| tracing::warn!("{}: {e}", path.display())).ok()
        }
        Stand::Given(g) => read(Cursor::new(g.png)).map_err(|e| tracing::warn!("{g:?}: {e}")).ok(),
    }
}

/// `m`, a draw of `model`, with a picture of a mod's own whole on each of its
/// meshes, where a texture has the mesh in a part of it.
pub(super) fn laid(m: &ModelDraw, model: &Model) -> Option<ModelDraw> {
    let edits = m.edits.as_ref()?;
    let mut st = Vec::new();
    for (n, mesh) in (0..).zip(&model.mmats) {
        let ends = |k: usize| {
            let along = || mesh.uvs.iter().map(move |uv| uv[k]);
            Some((along().min()?, along().max()?))
        };
        let (Some(u), Some(v)) = (ends(0), ends(1)) else { continue };
        // 256 is all of a texture's width or height.
        let whole = |at: u16, (from, to): (u16, u16)| (u32::from(at - from) * 256 / u32::from(to - from).max(1)) as u16;
        st.extend((0..).zip(&mesh.uvs).map(|(k, uv)| (n, k, [whole(uv[0], u), whole(uv[1], v)])));
    }
    let edits = Some(SharedSync::new(VertexEdits { st, ..VertexEdits::clone(edits) }));
    let mmats =
        m.mmats.iter().map(|d| MmatDraw { wrap: Wrap::Clamp, uv_row: [0; 2], uv_half: [false; 2], ..*d }).collect();
    Some(ModelDraw { edits, mmats, ..m.clone() })
}

/// How many threads make them, and how many the letters of its text, which
/// are not to wait behind an area's hundreds of textures.
pub(super) const MAKERS: usize = 3;
pub(super) const OF_TEXT: usize = 2;

type Made = (Stand, Image);

/// The threads that make what stands for a texture, and what they have
/// made. They end with it.
pub(super) struct Makers {
    ask: Sender<Made>,
    done: Receiver<Made>,
}

impl Makers {
    pub fn new(threads: usize) -> Makers {
        let ((ask, asked), (back, done)) = (channel::<Made>(), channel());
        let asked = Arc::new(Mutex::new(asked));
        for _ in 0..threads {
            let (asked, back) = (Arc::clone(&asked), back.clone());
            std::thread::spawn(move || {
                loop {
                    let next = asked.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok((stand, image)) = next else { break };
                    if let Some(image) = made(&stand, &image)
                        && back.send((stand, image)).is_err()
                    {
                        break;
                    }
                }
            });
        }
        Makers { ask, done }
    }

    /// `stand` for the texture `image`, please.
    pub fn ask(&self, stand: Stand, image: Image) {
        let _ = self.ask.send((stand, image));
    }

    /// The next one made, if one is.
    pub fn next(&self) -> Option<Made> {
        self.done.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture comes with its bottom row first and all its levels.
    #[test]
    fn a_picture_is_read_as_the_game_stores_one() {
        let (top, bottom) = ([255, 0, 0, 255], [0, 0, 255, 128]);
        let rgba = [top, top, bottom, bottom].concat();
        let image = read(Cursor::new(piney_data::png::encode(2, 2, &rgba))).unwrap();
        assert_eq!((image.width, image.height, image.levels), (2, 2, 2));
        assert_eq!(image.rgba, [bottom, bottom, top, top, [128, 0, 128, 192]].concat());
        assert!(read(Cursor::new(b"not a picture")).is_err());
    }
}
