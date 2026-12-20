//! The per-frame records of an Anime chunk that `piney_data::anim` does not
//! evaluate: `F_Camera` (0x0502).
//!
//! An Anime chunk is u32 object, u32 frames, u32 words, then sub-chunks:
//! `Top` (0xff01, u32 frame) opens a frame and the records after it apply
//! from that frame on (`ccStream::DecodeFrameChunk` 0x0014e1b0).

use crate::assets::SceneFile;
use piney_data::le::Le;

const TOP: u16 = 0xff01;
const F_CAMERA: u16 = 0x0502;

/// Every sub-chunk of animation `anim`: (frame, kind, payload offset, words).
fn walk(file: &SceneFile, anim: usize) -> Vec<(u32, u16, usize, usize)> {
    let d = &file.ccs.data;
    let a = &file.anims[anim];
    let words = d.get_le::<u32>(a.offset + 16).unwrap_or(0) as usize;
    let mut p = a.offset + 20;
    let end = p + 4 * words;
    let mut frame = 0u32;
    let mut out = Vec::new();
    while p + 8 <= end.min(d.len()) {
        let kind = d.get_le::<u32>(p).unwrap_or(0) as u16;
        let n = d.get_le::<u32>(p + 4).unwrap_or(0) as usize;
        if kind == TOP {
            frame = d.get_le::<u32>(p + 8).unwrap_or(0);
        } else {
            out.push((frame, kind, p + 8, n));
        }
        p += 8 + 4 * n;
    }
    out
}

/// The F_Camera records: (frame, camera object, flag, the eight values as
/// float bits). A set flag bit 1-8 leaves its value out (0 here).
pub fn camera_records(file: &SceneFile, anim: usize) -> Vec<(u32, u32, u32, [u32; 8])> {
    let d = &file.ccs.data;
    let mut out = Vec::new();
    for (frame, kind, q, n) in walk(file, anim) {
        if kind != F_CAMERA || n < 2 {
            continue;
        }
        let obj = d.get_le::<u32>(q).unwrap_or(0);
        let flag = d.get_le::<u32>(q + 4).unwrap_or(0);
        let mut vals = [0u32; 8];
        let mut at = q + 8;
        for (bit, v) in vals.iter_mut().enumerate() {
            if flag & (2 << bit) == 0 && at + 4 <= q + 4 * n {
                *v = d.get_le::<u32>(at).unwrap_or(0);
                at += 4;
            }
        }
        out.push((frame, obj, flag, vals));
    }
    out
}
