//! The desktop's applications, one an icon of the ring but The World:
//! the mailer ([`mail`]), the news ([`news`]), the wallpapers
//! ([`acces`]), the audio ([`audio`]) and the save data ([`data`]).

pub mod acces;
pub mod audio;
pub mod data;
pub mod mail;
pub mod news;

use piney_input::Pad;

use crate::app::mail::MailCtx;
use crate::app::{acces::Accessory, audio::Audio, data::Data, mail::Mailer, news::News};
use crate::{Request, Se};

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
