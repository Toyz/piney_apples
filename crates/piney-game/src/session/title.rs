//! The title stage, and `ccThMother`'s pause for an unplugged pad.

use super::*;

/// The title, with the save and event task it will hand on.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Title {
    pub(super) demo: Demo,
    pub(super) state: SaveState,
    pub(super) vm: Option<Vm>,
    /// A movie the title waits on.
    pub(super) movie: Option<Playing>,
    /// The intro stream it waits on (`PlayOpeningStream`).
    pub(super) stream: Option<StreamPlayer>,
}

impl Session {
    /// The boot and the title: a fresh save, or after a soft reset the one
    /// `held` with its options kept; the event task started; and
    /// `ccSetupDemo`'s title, with its logos on the first boot only.
    pub(super) fn boot_title(&self, held: Option<&SaveState>) -> Result<Stage, String> {
        let mut disc = crate::open_disc(&self.env.iso).map_err(|e| format!("{}: {e}", self.env.iso.display()))?;
        let text = InitText::from_disc(&mut disc).map_err(|e| format!("ccSaveData::Init: {e}"))?;
        let mut state = SaveState::fresh_with(&text);
        if let Some(h) = held {
            state.save = h.save.clone();
            state.save.soft_reset(&text);
        }
        // The options kept across the parts, over the new save's.
        if let Some(s) = self.settings_path.as_deref().and_then(crate::settings::Settings::load) {
            s.apply(&mut state.save, self.env.volume);
        }
        // ccThMother's ccStartEvent writes the save with or without the
        // event task kept (`--no-events`).
        let vm = desktop::boot(&mut disc, &mut state)?;
        let vm = self.env.scripts.then_some(vm);
        // The card the desktop's Data screen saves to, for the boot's check
        // and the title's Load.
        let card: Box<dyn MemoryCard> = match &self.env.card {
            Some(dir) => Box::new(FilesCard::slot1(disc.volume().map_err(|e| e.to_string())?, dir.clone())),
            None => Box::new(NoCard),
        };
        let first_boot = held.is_none();
        let logos_played = if first_boot { self.logos_played } else { 0 };
        let config = Config { save: state.save.clone(), first_boot, card, logos_played, ..Config::default() };
        let demo = Demo::new(&mut disc, &self.env.archive.clone(), config).map_err(|e| format!("title: {e}"))?;
        Ok(Stage::Title(Box::new(Title { demo, state, vm, movie: None, stream: None })))
    }

    /// `ccSetupDemo`'s sound: everything off, then the title's bank.
    pub(super) fn title_sound(&mut self) {
        self.events.push(Event::AllSoundOff);
        self.events.push(Event::SqLoad(piney_sound::SqContext::Title));
    }

    /// `ccThMother`'s pause (main INF 0x00167d28; [`piney_demo::pause`]):
    /// on a frame it holds, the screen as last shown, `ccGame.fade` and the
    /// texts over it; None when the mode runs this frame.
    pub(super) fn mother_pause(&mut self, pad: &Pad) -> Option<Frame> {
        use piney_demo::pause::{self, Pause};
        let plugged = !pad.unplugged;
        let push = pad.push.bits();
        let starts = pause::starts(self.env.volume, self.stage_playing(), self.pause_flag, plugged);
        let f = match self.pause.as_mut() {
            Some(p) => p.frame(plugged, push),
            None if starts => {
                let texts = self.pause_font()?.1.clone();
                let (p, f) = Pause::begin(texts, std::mem::take(&mut self.game_fade), plugged, push);
                self.pause = Some(p);
                f
            }
            None => return None,
        };
        if self.pause.as_ref().is_some_and(Pause::over) {
            self.game_fade = self.pause.take().map(|p| p.fade).unwrap_or_default();
        }
        if f.tasks {
            return None;
        }
        // Set by every frame of a playing mode, so there before a pause.
        let mut frame = match &self.last_shown {
            Some(f) => f.clone(),
            None => Frame::new(),
        };
        let mut ctx = piney_desktop::draw::anm::Ctx::new(piney_desktop::draw::view::View::default());
        for (c0, c1, cnt, tcnt) in f.fades {
            let (cnt, tcnt) = (cnt.max(0) as u32, tcnt.max(0) as u32);
            piney_desktop::draw::fade::draw_older(&mut ctx, piney_world::draw::FADE_LAYER, c0, c1, cnt, tcnt);
        }
        frame.cmds.extend(ctx.finish().cmds);
        if let Some((font, _)) = self.pause_font.as_mut() {
            let mut ctx = piney_desktop::draw::anm::Ctx::new(piney_desktop::draw::view::View::default());
            pause::draw_texts(&mut ctx, font, &f.texts);
            frame.cmds.extend(ctx.finish().cmds);
        }
        Some(frame)
    }

    /// `fontSys` and the pause's texts, read once.
    pub(super) fn pause_font(&mut self) -> Option<&(piney_desktop::draw::sprite::Sprite, [Vec<u8>; 2])> {
        if self.pause_font.is_none() {
            let volume = match crate::open_disc(&self.env.iso).and_then(|mut d| d.volume()) {
                Ok(v) => v,
                Err(e) => {
                    tracing::warn!("the pause: {e}");
                    return None;
                }
            };
            let font = match piney_demo::pause::font_sprite(&self.env.archive) {
                Ok(f) => f,
                Err(e) => {
                    tracing::warn!("the pause's font: {e}");
                    return None;
                }
            };
            let t = piney_data::tables::game::of(volume).pause_texts;
            self.pause_font = Some((font, [t[0].as_bytes().to_vec(), t[1].as_bytes().to_vec()]));
        }
        self.pause_font.as_ref()
    }
}
