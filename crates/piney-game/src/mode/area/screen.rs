//! Not the game's: the rules' `ScreenDrawn` hook (docs/port/rules.md), asked
//! just before the menu task draws the display.

use piney_battle::param::ty;
use piney_data::save::offset;
use piney_data::tables::sjis;
use piney_fieldui::disp::life_bar;
use piney_fieldui::spr::Packet;
use piney_fieldui::{CharInfo, World};
use piney_rules::hook::{Protect, ScreenDrawn, Seen, Stage, Target};
use piney_rules::screen::{Piece, Screen};
use piney_rules::{Action, Hook, HookKind};

use super::AreaMode;

impl AreaMode {
    /// What a rule is told of `c`, a foe of the game's or anyone else.
    fn seen(&self, who: Target, c: &CharInfo) -> Seen {
        let ctrl = &self.ui.ctrl;
        // As `enemy_bars` has it: a scene or the eye view may have none.
        let bars = ctrl.target_forbid == 0 && !(ctrl.volume.early() && self.world.eye_view());
        let over = match who {
            Target::Foe { .. } => bars.then(|| life_bar(ctrl.volume, ctrl.margin.into(), c.bar)),
            _ => Some(c.bar),
        };
        Seen {
            who,
            name: sjis::decode(&c.name),
            hp: c.hp.into(),
            max_hp: c.max_hp.into(),
            over: over.filter(|_| c.bar_res == 1).map(Into::into),
            distance: c.cmnd_dist as i32,
            protect: self.protect(c.handle),
        }
    }

    /// The gauge `rules::damage` fills, told as what is left; none while
    /// nothing fills it, which is until Kite has the bracelet (`plcol`).
    fn protect(&self, handle: u32) -> Option<Protect> {
        let c = self.world.combat();
        let i = super::handle_index(&self.world, handle)?;
        let row = &c.scene.chars.get(i)?.foe_state()?.row;
        let p = c.scene.param(i)?;
        let most = i32::from(row.max_pp);
        let drained = row.base.ty & ty::ENEMY != 0 && c.data.t.check_drain_enemy(row.base.id.into());
        let broken = i32::from(p.pp_count);
        let left = if broken > 0 { 0 } else { (most - i32::from(p.pp)).max(0) };
        let wears = self.world.state().save.u8(offset::PLCOL) != 0;
        (wears && most > 0 && p.pp >= 0 && !drained).then_some(Protect { left, most, broken })
    }

    /// What the rules draw on this frame's screen and leave out of it, the
    /// display being drawn from `w`.
    pub(super) fn rules_screen(&mut self, w: &World) {
        self.ui.ctrl.screen = Screen::default();
        if self.world_hidden || !self.world.state().rules.listening(HookKind::ScreenDrawn) {
            return;
        }
        let hook = Hook::ScreenDrawn(self.screen_drawn(w));
        for a in self.told(&hook) {
            let screen = &mut self.ui.ctrl.screen;
            match a {
                Action::Show(d) => {
                    if !screen.draw(d) {
                        tracing::warn!("more is drawn than fits a frame: the rest is left out");
                        break;
                    }
                }
                Action::HidePiece(piece) => screen.hide(piece),
                Action::MovePiece { piece, by } => screen.shift(piece, by),
                Action::SizePiece { piece, percent } => screen.resize(piece, percent),
                a => tracing::warn!("{a:?} is not taken at ScreenDrawn"),
            }
        }
    }

    fn screen_drawn(&self, w: &World) -> ScreenDrawn {
        let party = w.party.iter().zip(w.party_id).filter_map(|(c, id)| Some((c.as_ref()?, id)));
        let party: Vec<(u32, Seen)> = party.map(|(c, id)| (c.handle, self.seen(Target::Member(id), c))).collect();
        let who = |c: &CharInfo| {
            let id = self.world.command_sorted().iter().find(|x| x.0.handle() == c.handle)?.0;
            Some(self.seen(self.world.rules_target(id), c))
        };
        let others = w.sorted.iter().filter(|c| party.iter().all(|p| p.0 != c.handle)).filter_map(who);
        let others: Vec<Seen> = others.collect();
        ScreenDrawn {
            stage: Stage::Area,
            page: self.ui.ctrl.page(),
            on: self.ui.ctrl.under_cursor(),
            whose: self.ui.ctrl.whose(w),
            at: self.world.rules_place(),
            margin: self.ui.ctrl.margin.into(),
            scale: (self.ui.hud_scale * 100.0).round() as i32,
            menu: self.ui.menu_type() != -1 || self.ui.ctrl.msg.window_status != 0,
            event: w.event_status != 0,
            in_battle: w.game.in_battle != 0,
            party: self.world.party_members(),
            target: w.target.as_ref().and_then(who),
            seen: party.into_iter().map(|p| p.1).chain(others).collect(),
        }
    }

    /// The numbers that fly up, where the rules have them.
    pub(super) fn placed_numbers(&self, mut packets: Vec<Packet>) -> Vec<Packet> {
        let Some([x, y]) = self.ui.ctrl.screen.piece(Piece::Numbers) else { return Vec::new() };
        for p in &mut packets {
            (p.dx, p.dy) = (p.dx + x, p.dy + y);
        }
        packets
    }
}
