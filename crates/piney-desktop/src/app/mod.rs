//! The desktop's applications, one an icon of the ring but The World:
//! the mailer ([`mail`]), the news ([`news`]), the wallpapers
//! ([`acces`]), the audio ([`audio`]) and the save data ([`data`]).

pub mod acces;
pub mod audio;
pub mod data;
pub mod mail;
pub mod news;
pub mod refusal;

use piney_input::Pad;

use crate::app::mail::MailCtx;
use crate::app::{acces::Accessory, audio::Audio, data::Data, mail::Mailer, news::News};
use crate::draw::layers::Layers;
use crate::draw::sprite::Sprite;
use crate::draw::view::LayerView;
use crate::{Request, Se};

/// The cells of `TEX_xddcurs1`, the atlas every application draws its
/// cursors, bar, marks and windows from (wu, wv in 1/16 texels; w, h).
pub mod cell {
    pub const CURSOR: (i32, i32, i32, i32) = (208, 0, 14, 11);
    pub const CURSOR_SMALL: (i32, i32, i32, i32) = (0, 0, 13, 10);
    pub const SCROLL: (i32, i32, i32, i32) = (0, 368, 7, 7);
    pub const UNREAD: (i32, i32, i32, i32) = (0, 208, 13, 10);
    pub const READ: (i32, i32, i32, i32) = (192, 208, 13, 10);
    pub const NEW: (i32, i32, i32, i32) = (0, 880, 25, 9);
    pub const BUTTON: (i32, i32, i32, i32) = (448, 0, 16, 16);
    /// Window tiles: wv of the top, middle and bottom rows; wu of the
    /// left, middle and right columns.
    pub const WIN_ROWS: [i32; 3] = [496, 624, 752];
    pub const WIN_COLS: [i32; 3] = [0, 128, 256];
}

/// `TimeAlphaCurDraw`'s blink: 48 up to 112 and back, over 128 frames at
/// 30 fps or 160 / 5 at 60.
pub fn cursor_alpha(count: u32, frame_rate: u32) -> u8 {
    let (t, half) =
        if frame_rate == 2 { ((count & 0x7f) as i32, 64) } else { ((count.wrapping_mul(5) % 160) as i32, 80) };
    let t = if t < half { t } else { 2 * half - t };
    (48.0 + t as f32) as u8
}

/// `TimeAlphaCurDraw`'s draw: cell `c` of `m` at `alpha` and (`px`, `py`),
/// sent with whatever the sprite has queued, then back to 128.
pub fn blink_cursor(
    m: &mut Sprite,
    alpha: u8,
    c: (i32, i32, i32, i32),
    (px, py): (i32, i32),
    view: &LayerView,
    layers: &mut Layers,
) {
    m.colour[3] = alpha;
    m.cell(c.0, c.1, c.2, c.3);
    m.dx = px as f32;
    m.dy = py as f32;
    m.make_packet(0, view);
    m.send(layers);
    m.colour[3] = 0x80;
}

/// `SetLength`'s bar packet: the scroll cell stretched to (`sx`, `sy`) at
/// (`dx`, `dy`).
pub fn scroll_bar(m: &mut Sprite, [dx, dy, sx, sy]: [f32; 4], view: &LayerView) {
    let (wu, wv, su, sv) = cell::SCROLL;
    m.wu = wu;
    m.wv = wv;
    m.wi = 1;
    m.su = su;
    m.sv = sv;
    m.sx = sx;
    m.sy = sy;
    m.dx = dx;
    m.dy = dy;
    m.make_packet(0, view);
}

/// `SetLength`'s bar over `travel` for `rows` of `count` shown from `pos`
/// (`at_end` on the last): its length and top, below `top`.
pub fn bar_extent(travel: f32, rows: i32, count: i32, top: f32, pos: i32, at_end: bool) -> (f32, f32) {
    use crate::eef::{add, div, from_int, le, mul, sub};
    let mut len = mul(travel, div(from_int(rows << 4), from_int(count << 4)));
    if !le(len, travel) {
        len = travel;
    }
    let rest = sub(travel, len);
    let step = div(rest, from_int(count - rows));
    (len, if at_end { add(top, rest) } else { add(top, mul(step, from_int(pos))) })
}

/// What a pass of an application's loop left: keep it open, or close it
/// (its main's -1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    Open,
    Close,
}

impl Pass {
    fn of(r: i32) -> Pass {
        if r == -1 { Pass::Close } else { Pass::Open }
    }
}

/// How the desktop draws its page under an application: the mailer's own
/// back (`DrawMailerBack`), or the icon's title page, closing or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Mailer,
    Titled { closing: bool },
}

/// An application as `ChooseMode` runs it: entered from the icon ring, a
/// pass a frame, drawn before the desktop's page (or after it), closed.
/// Each one's quirks live in its own impl, in the game's order.
pub trait App {
    /// Entering the loop: what the mode sets up, and the open sound where
    /// the game asks for it.
    fn enter(&mut self, x: &mut MailCtx<'_>);
    /// One pass of the mode's main.
    fn main(&mut self, x: &mut MailCtx<'_>, pad: &Pad) -> Pass;
    /// The mode's `DrawBack`, before the desktop's page.
    fn draw_back(&mut self, _: &mut MailCtx<'_>) {}
    /// The mode's `DrawBack` drawn over the desktop's page instead.
    fn draw_over(&mut self, _: &mut MailCtx<'_>) {}
    /// The desktop's page under it.
    fn page(&self) -> Page {
        Page::Titled { closing: false }
    }
    /// Leaving the loop, after the close sound.
    fn close(&mut self, _: &mut MailCtx<'_>) {}
}

impl App for Mailer {
    fn enter(&mut self, x: &mut MailCtx<'_>) {
        Mailer::set_back(self, x.views);
        x.req.push(Request::Se(Se::OPEN));
    }
    fn main(&mut self, x: &mut MailCtx<'_>, pad: &Pad) -> Pass {
        Pass::of(Mailer::main(self, x, pad))
    }
    fn draw_back(&mut self, x: &mut MailCtx<'_>) {
        Mailer::draw_back(self, x);
    }
    fn page(&self) -> Page {
        Page::Mailer
    }
}

impl App for News {
    fn enter(&mut self, x: &mut MailCtx<'_>) {
        News::set_data(self, x);
        x.req.push(Request::Se(Se::OPEN));
    }
    fn main(&mut self, x: &mut MailCtx<'_>, pad: &Pad) -> Pass {
        Pass::of(News::main(self, x, pad))
    }
    fn draw_back(&mut self, x: &mut MailCtx<'_>) {
        News::draw_back(self, x);
    }
    fn page(&self) -> Page {
        Page::Titled { closing: self.closing() }
    }
}

/// The wallpapers draw over the page, not under it.
impl App for Accessory {
    fn enter(&mut self, x: &mut MailCtx<'_>) {
        Accessory::control_data_set(self, x);
        x.req.push(Request::Se(Se::OPEN));
    }
    fn main(&mut self, x: &mut MailCtx<'_>, pad: &Pad) -> Pass {
        Pass::of(Accessory::main(self, x, pad))
    }
    fn draw_over(&mut self, x: &mut MailCtx<'_>) {
        Accessory::draw_back(self, x);
    }
}

impl App for Audio {
    fn enter(&mut self, x: &mut MailCtx<'_>) {
        Audio::control_data_set(self, x);
        x.req.push(Request::Se(Se::OPEN));
    }
    fn main(&mut self, x: &mut MailCtx<'_>, pad: &Pad) -> Pass {
        Pass::of(Audio::main(self, x, pad))
    }
    fn draw_back(&mut self, x: &mut MailCtx<'_>) {
        Audio::draw_back(self, x);
    }
}

/// Saving holds the reset off while the screen is up, and the open sound
/// comes before its set-up.
impl App for Data {
    fn enter(&mut self, x: &mut MailCtx<'_>) {
        x.req.push(Request::EnableReset(false));
        x.req.push(Request::Se(Se::OPEN));
        Data::enter(self, x);
    }
    fn main(&mut self, x: &mut MailCtx<'_>, pad: &Pad) -> Pass {
        Pass::of(Data::main(self, x, pad))
    }
    fn draw_back(&mut self, x: &mut MailCtx<'_>) {
        Data::draw_back(self, x);
    }
    fn close(&mut self, x: &mut MailCtx<'_>) {
        x.req.push(Request::EnableReset(true));
        self.end_req();
    }
}
