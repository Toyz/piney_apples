//! Not the game's: what the rules draw on the screen
//! ([`piney_rules::screen`], docs/port/rules.md), made of what the menu's
//! layer is made of, and the parts of the display they move or leave out.

use piney_data::archive::Archive;
use piney_data::names::TEX_XICON00;
use piney_data::volume::Volume;
use piney_desktop::draw::anm::Ctx;
use piney_desktop::draw::kanji::written::own_line;
use piney_desktop::draw::kanji::{Fonts, Kt, Names, str_width};
use piney_desktop::draw::view::View;
use piney_desktop::event::message::WindowTexture;
use piney_render::Frame;
use piney_rules::menu::Icon;
use piney_rules::screen::{Align, Drawing, Figure, Piece, Screen};

use crate::ctrl::Draw;
use crate::icon;
use crate::items::ItemTables;
use crate::render::{self, Fit, Textures};
use crate::spr::{Obj, Packet, Spr};
use crate::window::{BOTTOM, MIDDLE, TOP, set_type};

/// What a rule's places and sizes are kept within: past any screen, and well
/// within the GS's coordinates.
const FAR: i32 = 1800;

/// What the texts and the icons are made with.
#[derive(Clone, Copy)]
pub struct Set<'a> {
    pub volume: Volume,
    pub items: &'a ItemTables,
    pub fonts: &'a Fonts,
    pub names: &'a Names,
}

/// What the rules' drawings are made with where there is no display of The
/// World's: on the title, the desktop and The World's title page.
pub struct Paper {
    volume: Volume,
    items: ItemTables,
    fonts: Fonts,
    textures: Textures,
}

impl Paper {
    pub fn read(volume: Volume, archive: &Archive) -> piney_data::Result<Paper> {
        let textures = Textures {
            window: WindowTexture::read(archive),
            icon: WindowTexture::read_named(archive, "xwindow", TEX_XICON00),
            ..Textures::default()
        };
        let items = ItemTables::of(volume, &piney_battle::Tables::of(volume));
        Ok(Paper { volume, items, fonts: piney_desktop::assets::read_fonts(volume, archive)?, textures })
    }

    /// `all` over `frame`, the first `under` of its commands: what comes after
    /// them stays on top.
    pub fn draw(&self, all: &[Drawing], names: &Names, frame: &mut Frame, under: usize) {
        let set = Set { volume: self.volume, items: &self.items, fonts: &self.fonts, names };
        let mut ctx = Ctx::new(View::default());
        // Its texts are numbered after those there are.
        ctx.uploads = std::mem::take(&mut frame.uploads);
        let fit = Fit { scale: 1.0, margin: 0 };
        render::draw(&drawn(all, set), &self.textures, &self.fonts, names, &[-1; 4], &mut ctx, fit);
        let own = ctx.finish();
        frame.uploads = own.uploads;
        frame.cmds.splice(under..under, own.cmds);
    }
}

/// `all` as draws, the first of them on top: the last of `all`.
pub fn drawn(all: &[Drawing], set: Set) -> Vec<Draw> {
    let mut out = Vec::new();
    for d in all.iter().rev() {
        let at = d.at.map(|v| v.clamp(-FAR, FAR));
        let [r, g, b] = d.colour;
        let rgba = [r, g, b, d.alpha.min(128)];
        match &d.what {
            Figure::Text { text, align, large } => lines(&mut out, set, text, (*align, *large), (at, rgba)),
            Figure::Box(size) => out.push(Draw::Flat { at: at.map(|v| v as f32), size: kept(*size), rgba }),
            Figure::Window(size) => out.push(window(set.volume, at, kept(*size), rgba)),
            Figure::Icon(category) => {
                let icon = Icon::Item(*category);
                out.push(icon::beside((set.volume, set.items), &icon, at, d.colour, rgba[3].into()));
            }
            Figure::Picture(p) => {
                let size = kept(p.size);
                out.push(Draw::Picture { at: at.map(|v| v as f32), size, rgba, picture: p.clone() });
            }
        }
    }
    out
}

fn kept(size: [i32; 2]) -> [f32; 2] {
    size.map(|v| v.clamp(0, FAR) as f32)
}

/// A text's lines, each from its own place.
fn lines(out: &mut Vec<Draw>, set: Set, text: &str, (align, large): (Align, bool), (at, rgba): ([i32; 2], [u8; 4])) {
    let (kt, step) = if large { (Kt::LargeProportional, 20) } else { (Kt::SmallProportional, 16) };
    for (y, line) in (at[1]..=FAR).step_by(step).zip(text.lines()) {
        let text = own_line(set.volume, line);
        let wide = str_width(set.fonts, &text, kt, set.names);
        let x = match align {
            Align::Left => at[0],
            Align::Centre => at[0] - wide / 2,
            Align::Right => at[0] - wide,
        };
        let obj = Obj::ChatKanji(0);
        out.push(Draw::Text { obj, text, dx: x as f32, dy: y as f32, rgba, count: -1, kt });
    }
}

/// The menu windows' frame: its corners as they are, its edges and its middle
/// drawn out between them.
fn window(volume: Volume, at: [i32; 2], [w, h]: [f32; 2], [r, g, b, a]: [u8; 4]) -> Draw {
    const CORNER: [f32; 2] = [14.0, 16.0];
    let mut s = Spr::new(volume, Obj::MenuWindow, 9);
    set_type(&mut s, 1);
    s.rgb = [r, g, b];
    s.set_alpha(a.into());
    // One too small for its corners has them meet.
    let [side, end] = [w.min(2.0 * CORNER[0]) / 2.0, h.min(2.0 * CORNER[1]) / 2.0];
    s.dy = at[1] as f32;
    for (row, high) in [(TOP, end), (MIDDLE, h - 2.0 * end), (BOTTOM, end)] {
        let [left, middle, _, right, _] = row;
        s.dx = at[0] as f32;
        s.sy = high;
        for (code, wide) in [(left, side), (middle, w - 2.0 * side), (right, side)] {
            s.sx = wide;
            s.make_packet(code.into());
        }
        s.dy += high;
    }
    Draw::Send(s.take())
}

/// `packets` where the rules have the pieces they are of.
pub(crate) fn placed(screen: &Screen, mut packets: Vec<Packet>) -> Vec<Packet> {
    if screen.as_the_game() {
        return packets;
    }
    packets.retain_mut(|p| {
        let Some(by) = p.piece.map_or(Some([0.0; 2]), |of| screen.piece(of)) else { return false };
        p.resize(p.piece.map_or(1.0, |of| screen.size(of)));
        (p.dx, p.dy) = (p.dx + by[0], p.dy + by[1]);
        true
    });
    packets
}

/// The draws of `piece`, those from the `from`th on, where the rules have it.
pub(crate) fn placed_since(screen: &Screen, piece: Piece, draws: &mut Vec<Draw>, from: usize) {
    let Some([x, y]) = screen.piece(piece) else { return draws.truncate(from) };
    if [x, y] == [0.0; 2] {
        return;
    }
    for d in &mut draws[from..] {
        match d {
            Draw::Send(packets) => packets.iter_mut().for_each(|p| (p.dx, p.dy) = (p.dx + x, p.dy + y)),
            Draw::Text { dx, dy, .. } => (*dx, *dy) = (*dx + x, *dy + y),
            Draw::Msg(parts) => parts.iter_mut().for_each(|p| p.shift([x, y])),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spr::Anchor;

    /// The frame's nine cells make one box of the size asked for, a small
    /// one's corners meeting.
    #[test]
    fn a_window_is_as_large_as_it_is_asked_to_be() {
        for (size, side) in [([100.0, 60.0], 14.0), ([20.0, 10.0], 10.0)] {
            let Draw::Send(cells) = window(Volume::Inf, [30, 40], size, [128, 128, 128, 64]) else { panic!() };
            assert_eq!(cells.len(), 9);
            assert_eq!((cells[0].dx, cells[0].dy, cells[0].sx), (30.0, 40.0, side));
            let last = &cells[8];
            assert_eq!([last.dx + last.sx, last.dy + last.sy], [30.0 + size[0], 40.0 + size[1]]);
            assert!(cells.iter().all(|c| c.rgba == [128, 128, 128, 64]));
        }
    }

    #[test]
    fn a_piece_goes_where_the_rules_have_it() {
        let mut s = Spr::new(Volume::Inf, Obj::EneLife, 4);
        for piece in [Some(Piece::FoeBars), Some(Piece::Map), None] {
            s.piece = piece;
            s.make_packet(1);
        }
        let packets = s.take();
        let mut screen = Screen::default();
        assert_eq!(placed(&screen, packets.clone()), packets);
        screen.hide(Piece::Map);
        screen.shift(Piece::FoeBars, [5, -7]);
        let put = placed(&screen, packets.clone());
        assert_eq!(
            put.iter().map(|p| (p.piece, p.dx, p.dy)).collect::<Vec<_>>(),
            [(Some(Piece::FoeBars), packets[0].dx + 5.0, packets[0].dy - 7.0), (None, packets[2].dx, packets[2].dy),]
        );
    }

    /// Half as large it is in its corner still, and what it is moved by is not
    /// halved with it.
    #[test]
    fn a_piece_is_as_large_as_the_rules_have_it() {
        let mut s = Spr::new(Volume::Inf, Obj::MenuWindow, 4);
        (s.piece, s.anchor) = (Some(Piece::Party), Anchor::BOTTOM_LEFT);
        (s.dx, s.dy, s.sx, s.sy) = (20.0, 408.0, 60.0, 40.0);
        s.make_packet(1);
        let mut screen = Screen::default();
        screen.resize(Piece::Party, 50);
        screen.shift(Piece::Party, [3, 0]);
        let [p] = &placed(&screen, s.take())[..] else { panic!("one packet") };
        assert_eq!([p.dx, p.dy, p.sx, p.sy], [13.0, 428.0, 30.0, 20.0]);
        assert!(p.resized);
    }
}
