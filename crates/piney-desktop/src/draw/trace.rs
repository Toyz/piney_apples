//! A record of the texts and packets the screens draw, as JSON arrays in
//! call order, places and sizes as float bits before any view, for the
//! harnesses that run the game's screens beside ours
//! (`tools/test_desktop_apps_rs.py`).

use super::kanji::Kanji;
use super::sprite::Sprite;
use crate::trace::Recorder;

thread_local! {
    static LOG: Recorder<String> = const { Recorder::new() };
}

pub fn start() {
    LOG.with(Recorder::start);
}

pub fn stop() -> Vec<String> {
    LOG.with(Recorder::stop)
}

/// `ccKanji::Disp(str, count)`.
pub(super) fn text(k: &Kanji, s: &[u8], count: i32) {
    LOG.with(|l| {
        l.record(|| {
            let hex: String = s.iter().take_while(|&&b| b != 0).map(|b| format!("{b:02x}")).collect();
            format!(
                "[\"text\",\"{hex}\",{count},{},{},{:?},{}]",
                k.dx.to_bits(),
                k.dy.to_bits(),
                k.colour,
                u8::from(k.shadow)
            )
        });
    });
}

/// `ccSprite::MakePacket(code)`.
pub(super) fn packet(s: &Sprite, code: u8) {
    LOG.with(|l| {
        l.record(|| {
            let f = [s.dx, s.dy, s.sx, s.sy, s.cx, s.cy].map(f32::to_bits);
            format!("[\"pkt\",{code},{f:?},{:?},{}]", [s.wu, s.wv, s.wi, s.su, s.sv], s.colour[3])
        });
    });
}
