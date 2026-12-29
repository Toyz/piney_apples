//! Not the game's: the rules' `ScreenDrawn` hook (docs/port/screen.md) where
//! there is no display of The World's: on the title, the desktop and The
//! World's title page. What they draw goes over the finished picture, and under
//! the fade that takes it away.

use piney_fieldui::overlay::Paper;
use piney_render::{Cmd, Frame, SCREEN_HEIGHT, SCREEN_WIDTH};
use piney_rules::hook::{ScreenDrawn, Stage as Shown};
use piney_rules::screen::Screen;
use piney_rules::{Action, Hook, HookKind};

use super::*;

/// Whether `c` is one colour over the whole picture. A fade of the game's ends
/// within a pixel of the last line, as the EE's truncated product has it.
fn covers(c: &Cmd) -> bool {
    let Cmd::Prim(p) = c else { return false };
    let whole = |v: fn(&piney_render::Vertex) -> f32, most: u16| {
        let (from, to) = p.verts.iter().map(v).fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(v), b.max(v)));
        from <= 0.0 && to > f32::from(most) - 1.0
    };
    p.state.texture.is_none() && whole(|v| v.x, SCREEN_WIDTH) && whole(|v| v.y, SCREEN_HEIGHT)
}

/// How many of the commands of `f` come before its last fades.
fn before_fades(f: &Frame) -> usize {
    f.cmds.iter().rposition(|c| !covers(c)).map_or(0, |i| i + 1)
}

impl Session {
    /// What the rules draw over `frame`.
    pub(super) fn rules_screen(&mut self, frame: &mut Frame) {
        let (stage, (page, event)) = match &self.stage {
            Stage::Title(t) => {
                let plays = t.movie.is_none() && t.stream.is_none() && t.demo.phase() == piney_demo::Phase::Title;
                (Shown::Title, (None, !plays))
            }
            Stage::Desktop(d) => (Shown::Desktop, d.screen()),
            Stage::TopPage(t) => (Shown::TopPage, t.screen()),
            // Its display asks them itself.
            Stage::Area(_) | Stage::Gone => return,
        };
        let state = match &mut self.stage {
            Stage::Title(t) => Some(&mut t.state),
            Stage::Desktop(d) => d.save_state_mut(),
            Stage::TopPage(t) => t.state_mut(),
            Stage::Area(_) | Stage::Gone => None,
        };
        let Some(state) = state.filter(|s| s.rules.listening(HookKind::ScreenDrawn)) else { return };
        let hook = Hook::ScreenDrawn(ScreenDrawn {
            stage,
            page,
            on: None,
            whose: None,
            at: None,
            margin: 0,
            scale: 100,
            menu: true,
            event,
            in_battle: false,
            party: Vec::new(),
            target: None,
            seen: Vec::new(),
        });
        let mut screen = Screen::default();
        for a in state.rules.hook(self.env.volume, &hook, &mut state.save) {
            match a {
                Action::Show(d) => {
                    if !screen.draw(d) {
                        tracing::warn!("more is drawn than fits a frame: the rest is left out");
                        break;
                    }
                }
                // The World's display, which is not here.
                Action::HidePiece(_) | Action::MovePiece { .. } | Action::SizePiece { .. } => {}
                a => tracing::warn!("{a:?} is not taken at ScreenDrawn"),
            }
        }
        if screen.over.is_empty() && screen.under.is_empty() {
            return;
        }
        let names = state.names();
        let under = before_fades(frame);
        // What is to be behind the display is behind the rest of theirs.
        let all: Vec<_> = screen.under.into_iter().chain(screen.over).collect();
        if let Some(paper) = self.paper() {
            paper.draw(&all, &names, frame, under);
        }
    }

    /// What anything is written on a finished picture with, read once.
    pub(super) fn paper(&mut self) -> Option<&Paper> {
        if self.paper.is_none() {
            match Paper::read(self.env.volume, &self.env.archive) {
                Ok(p) => self.paper = Some(p),
                Err(e) => tracing::warn!("nothing can be written on the picture: {e}"),
            }
        }
        self.paper.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use piney_desktop::draw::anm::Ctx;
    use piney_desktop::draw::fade;
    use piney_desktop::draw::view::View;

    use super::*;

    #[test]
    fn a_fade_stays_over_what_is_drawn() {
        let mut f = Frame::new();
        assert_eq!(before_fades(&f), 0);
        let mut ctx = Ctx::new(View::default());
        fade::draw_rect(&mut ctx, 240, [10.0, 10.0, 60.0, 20.0], 0, 0x8000_0000, 1, 1);
        f.cmds.extend(ctx.finish().cmds);
        assert_eq!(before_fades(&f), 1, "a box is none");
        let mut ctx = Ctx::new(View::default());
        fade::draw(&mut ctx, 5, 20);
        f.cmds.extend(ctx.finish().cmds);
        assert_eq!((f.cmds.len(), before_fades(&f)), (2, 1));
    }
}
