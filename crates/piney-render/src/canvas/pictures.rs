//! Players' pictures ([`crate::Packs`]) off the disk: PNGs read as textures,
//! on threads of their own, so that no frame waits for one.

use std::fs::File;
use std::io::{BufRead, BufReader, Seek};
use std::path::Path;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use piney_data::texture;

use crate::assets::Image;

/// The largest side a picture may have, which every device takes.
const SIDE: u32 = 8192;

/// A PNG as a texture: its rows as the game stores them, and its smaller
/// levels.
fn read(png: impl BufRead + Seek) -> Result<Image, Box<dyn std::error::Error>> {
    let (width, height, mut rgba) = pixels(png)?;
    texture::flip_rows(&mut rgba, width);
    let levels = texture::mip_chain(width, height, vec![rgba]);
    Ok(Image { width, height, levels: levels.len() as u32, rgba: levels.concat() })
}

/// A PNG of any kind as RGBA8, top row first.
fn pixels(png: impl BufRead + Seek) -> Result<(u32, u32, Vec<u8>), Box<dyn std::error::Error>> {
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

/// How many threads read pictures.
const READERS: usize = 3;

type Done = (Arc<Path>, Image);

/// The threads that read pictures, and what they have read. They end with
/// it.
pub(super) struct Reader {
    ask: Sender<Arc<Path>>,
    done: Receiver<Done>,
}

impl Reader {
    pub fn new() -> Reader {
        let ((ask, asked), (back, done)) = (channel::<Arc<Path>>(), channel());
        let asked = Arc::new(Mutex::new(asked));
        for _ in 0..READERS {
            let (asked, back) = (Arc::clone(&asked), back.clone());
            std::thread::spawn(move || {
                loop {
                    let next = asked.lock().unwrap_or_else(PoisonError::into_inner).recv();
                    let Ok(path) = next else { break };
                    if let Some(image) = read_or_say(&path)
                        && back.send((path, image)).is_err()
                    {
                        break;
                    }
                }
            });
        }
        Reader { ask, done }
    }

    pub fn ask(&self, path: Arc<Path>) {
        let _ = self.ask.send(path);
    }

    /// The next picture read, if one is.
    pub fn next(&self) -> Option<Done> {
        self.done.try_recv().ok()
    }
}

/// The picture at `path`, or why not in the log.
pub(super) fn read_or_say(path: &Path) -> Option<Image> {
    let read = File::open(path).map_err(Into::into).and_then(|f| read(BufReader::new(f)));
    read.map_err(|e| tracing::warn!("{}: {e}", path.display())).ok()
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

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
