//! The session as a save state holds it, and its restore.

use super::*;

/// The session as a save state holds it ([`Session::view`]): every
/// part the game's frames read or write, owned, so a copy plays on as the
/// session would have. The disc, the card's folder, whoever listens and
/// the port's own settings (the HUD's size, `--dvd`, `settings.toml`'s
/// place) are not the game's and stay the running session's. It is
/// written as its [`SessionView`].
#[derive(Clone, serde::Deserialize)]
pub struct SessionState {
    pub(crate) volume: piney_data::volume::Volume,
    pub(super) scripts: bool,
    pub(super) name_entry: bool,
    pub(super) stage: Stage,
    pub(super) events: Vec<Event>,
    pub(super) loading: Option<(i32, u32)>,
    pub(super) desktop_run: bool,
    pub(super) area: Option<(i32, i32)>,
    pub(super) card_position: (i32, i32),
    pub(super) carry: Carry,
    pub(super) leaving: Option<u32>,
    pub(super) pending: Option<SceneTo>,
    pub(super) refused: Option<piney_data::area::Go>,
    pub(super) shown: Option<Frame>,
    pub(super) load_disp: Option<crate::host::loaddisp::LoadDisp>,
    pub(super) at_load: bool,
    pub(super) load_started: bool,
    pub(super) hold: u32,
    pub(super) god: bool,
    pub(super) sys_frames: u32,
    pub(super) logos_played: i32,
    pub(super) settings: Option<crate::settings::Settings>,
    pub(super) settings_stage: u8,
    pub(super) pause_flag: bool,
    pub(super) pause: Option<piney_demo::pause::Pause>,
    pub(super) game_fade: piney_desktop::draw::fade::ScFade,
    pub(super) last_shown: Option<Frame>,
}

/// A [`SessionState`] borrowed, from the running session or a state: how
/// either is written. The rewind writes the running session through it, so
/// a state kept costs no copy of the game (worklog 652).
#[derive(serde::Serialize)]
pub struct SessionView<'a> {
    pub(super) volume: piney_data::volume::Volume,
    pub(super) scripts: bool,
    pub(super) name_entry: bool,
    pub(super) stage: &'a Stage,
    pub(super) events: &'a Vec<Event>,
    pub(super) loading: Option<(i32, u32)>,
    pub(super) desktop_run: bool,
    pub(super) area: Option<(i32, i32)>,
    pub(super) card_position: (i32, i32),
    pub(super) carry: &'a Carry,
    pub(super) leaving: Option<u32>,
    pub(super) pending: &'a Option<SceneTo>,
    pub(super) refused: Option<piney_data::area::Go>,
    pub(super) shown: &'a Option<Frame>,
    pub(super) load_disp: &'a Option<crate::host::loaddisp::LoadDisp>,
    pub(super) at_load: bool,
    pub(super) load_started: bool,
    pub(super) hold: u32,
    pub(super) god: bool,
    pub(super) sys_frames: u32,
    pub(super) logos_played: i32,
    pub(super) settings: Option<crate::settings::Settings>,
    pub(super) settings_stage: u8,
    pub(super) pause_flag: bool,
    pub(super) pause: &'a Option<piney_demo::pause::Pause>,
    pub(super) game_fade: &'a piney_desktop::draw::fade::ScFade,
    pub(super) last_shown: &'a Option<Frame>,
}

impl SessionView<'_> {
    /// The state it borrows, owned.
    pub fn owned(&self) -> SessionState {
        SessionState {
            volume: self.volume,
            scripts: self.scripts,
            name_entry: self.name_entry,
            stage: self.stage.clone(),
            events: self.events.clone(),
            loading: self.loading,
            desktop_run: self.desktop_run,
            area: self.area,
            card_position: self.card_position,
            carry: self.carry.clone(),
            leaving: self.leaving,
            pending: self.pending.clone(),
            refused: self.refused,
            shown: self.shown.clone(),
            load_disp: self.load_disp.clone(),
            at_load: self.at_load,
            load_started: self.load_started,
            hold: self.hold,
            god: self.god,
            sys_frames: self.sys_frames,
            logos_played: self.logos_played,
            settings: self.settings,
            settings_stage: self.settings_stage,
            pause_flag: self.pause_flag,
            pause: self.pause.clone(),
            game_fade: *self.game_fade,
            last_shown: self.last_shown.clone(),
        }
    }
}

impl serde::Serialize for SessionState {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.view().serialize(s)
    }
}

impl SessionState {
    /// The state borrowed, as a session's is ([`Session::view`]).
    pub fn view(&self) -> SessionView<'_> {
        let SessionState {
            volume,
            scripts,
            name_entry,
            stage,
            events,
            loading,
            desktop_run,
            area,
            card_position,
            carry,
            leaving,
            pending,
            refused,
            shown,
            load_disp,
            at_load,
            load_started,
            hold,
            god,
            sys_frames,
            logos_played,
            settings,
            settings_stage,
            pause_flag,
            pause,
            game_fade,
            last_shown,
        } = self;
        SessionView {
            volume: *volume,
            scripts: *scripts,
            name_entry: *name_entry,
            stage,
            events,
            loading: *loading,
            desktop_run: *desktop_run,
            area: *area,
            card_position: *card_position,
            carry,
            leaving: *leaving,
            pending,
            refused: *refused,
            shown,
            load_disp,
            at_load: *at_load,
            load_started: *load_started,
            hold: *hold,
            god: *god,
            sys_frames: *sys_frames,
            logos_played: *logos_played,
            settings: *settings,
            settings_stage: *settings_stage,
            pause_flag: *pause_flag,
            pause,
            game_fade,
            last_shown,
        }
    }
}

impl SessionState {
    /// The picture of the movie the title is playing, if it plays one.
    pub fn movie_frame(&self) -> Option<&Frame> {
        match &self.stage {
            Stage::Title(t) => t.movie.as_ref().map(Playing::frame),
            _ => None,
        }
    }

    /// For the save states' tests: the title's movie a frame nearer its
    /// next picture, or a frame further from it.
    #[cfg(test)]
    pub(crate) fn perturb_movie(&mut self) {
        if let Stage::Title(t) = &mut self.stage
            && let Some(m) = t.movie.as_mut()
        {
            m.at_mut().perturb();
        }
    }

    /// `ccSys.count`: the frames since power-on.
    #[cfg(test)]
    pub fn sys_frames(&self) -> u32 {
        self.sys_frames
    }

    /// For the save states' tests: the game's one `rand()` moved on a
    /// draw, where the scene holds it (The World's carry) or the session.
    #[cfg(test)]
    pub(crate) fn perturb_rand(&mut self) {
        let carry = match &mut self.stage {
            Stage::Area(a) => a.world_mut().carry_mut(),
            _ => &mut self.carry,
        };
        carry.state.main.gens.rand.rand();
    }

    /// For the save states' tests: `ccSys.count` a frame on.
    #[cfg(test)]
    pub(crate) fn perturb_count(&mut self) {
        self.sys_frames += 1;
    }

    /// For the save states' tests: one byte of the save the stage plays
    /// on changed.
    #[cfg(test)]
    pub(crate) fn perturb_save(&mut self) {
        let save = match &mut self.stage {
            Stage::Title(t) => Some(t.demo.save_mut()),
            Stage::Desktop(d) => d.save_mut(),
            Stage::TopPage(t) => t.save_mut(),
            Stage::Area(a) => Some(a.save_mut()),
            Stage::Gone => None,
        };
        if let Some(s) = save {
            let at = 0x100;
            s.set_u8(at, s.record()[at] ^ 1);
        }
    }

    /// For the save states' tests: Kite a step east, in a scene.
    #[cfg(test)]
    pub(crate) fn perturb_kite(&mut self) {
        let Stage::Area(a) = &mut self.stage else { return };
        let c = a.world_mut().combat_mut();
        if let Some(k) = c.kite {
            let x = &mut c.scene.chars[k].pos[0];
            *x = (f32::from_bits(*x) + 40.0).to_bits();
        }
    }
}

impl Session {
    /// A save state of the session as it stands between two frames,
    /// borrowed ([`SessionView::owned`] copies it). Every field is named
    /// here, so a new one is a choice: the game's state, or the port's
    /// (left out, as the listeners are).
    pub fn view(&self) -> SessionView<'_> {
        let Session {
            env: ModeEnv { iso: _, archive: _, volume, scripts, card: _, name_entry },
            stage,
            events,
            loading,
            desktop_run,
            area,
            card_position,
            carry,
            leaving,
            pending,
            refused,
            shown,
            load_disp,
            at_load,
            load_started,
            options: _,
            hold,
            god,
            codex: _,
            hud: _,
            wide: _,
            rules: _,
            camera_turn: _,
            hands: _,
            rule_lines: _,
            looks: _,
            looks_asked: _,
            replaced: _,
            sys_frames,
            logos_played,
            settings_path: _,
            settings,
            settings_stage,
            pause_flag,
            pause,
            game_fade,
            last_shown,
            pause_font: _,
            paper: _,
            flight: _,
            listeners: _,
        } = self;
        SessionView {
            volume: *volume,
            scripts: *scripts,
            name_entry: *name_entry,
            stage,
            events,
            loading: *loading,
            desktop_run: *desktop_run,
            area: *area,
            card_position: *card_position,
            carry,
            leaving: *leaving,
            pending,
            refused: *refused,
            shown,
            load_disp,
            at_load: *at_load,
            load_started: *load_started,
            hold: *hold,
            god: *god,
            sys_frames: *sys_frames,
            logos_played: *logos_played,
            settings: *settings,
            settings_stage: *settings_stage,
            pause_flag: *pause_flag,
            pause,
            game_fade,
            last_shown,
        }
    }

    /// The session put back as `state` holds it: the next frame is the one
    /// that followed the snapshot. Refused (nothing changed) for another
    /// volume's state.
    pub fn restore(&mut self, state: SessionState) -> Result<(), String> {
        if state.volume != self.env.volume {
            return Err(format!("a save state of {}, not {}", state.volume.title(), self.env.volume.title()));
        }
        let SessionState {
            volume: _,
            scripts,
            name_entry,
            stage,
            events,
            loading,
            desktop_run,
            area,
            card_position,
            carry,
            leaving,
            pending,
            refused,
            shown,
            load_disp,
            at_load,
            load_started,
            hold,
            god,
            sys_frames,
            logos_played,
            settings,
            settings_stage,
            pause_flag,
            pause,
            game_fade,
            last_shown,
        } = state;
        self.env.scripts = scripts;
        self.env.name_entry = name_entry;
        self.stage = stage;
        self.events = events;
        self.loading = loading;
        self.desktop_run = desktop_run;
        self.area = area;
        self.card_position = card_position;
        self.carry = carry;
        self.leaving = leaving;
        self.pending = pending;
        self.refused = refused;
        self.shown = shown;
        self.load_disp = load_disp;
        self.at_load = at_load;
        self.load_started = load_started;
        self.hold = hold;
        self.god = god;
        self.sys_frames = sys_frames;
        self.logos_played = logos_played;
        self.settings = settings;
        self.settings_stage = settings_stage;
        self.pause_flag = pause_flag;
        self.pause = pause;
        self.game_fade = game_fade;
        self.last_shown = last_shown;
        Ok(())
    }
}
