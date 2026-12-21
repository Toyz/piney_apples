//! Setting a session up: power-on, a launcher's start in the world or
//! from a save, and the World's and the desktop's stages entered.

use super::*;

impl Session {
    /// Power on: the boot, then the title with its logos.
    #[cfg(test)]
    pub fn new(
        iso: PathBuf,
        archive: Arc<Archive>,
        scripts: bool,
        card: Option<PathBuf>,
        name_entry: bool,
    ) -> Result<Self, String> {
        Session::after_logos(iso, archive, scripts, card, name_entry, 0, None)
    }

    /// Power on after a launcher that played the first `played` of the
    /// logo movies (`piney_demo::names::LOGO_MOVIES`): the title's logos
    /// start at the next.
    pub fn after_logos(
        iso: PathBuf,
        archive: Arc<Archive>,
        scripts: bool,
        card: Option<PathBuf>,
        name_entry: bool,
        played: i32,
        settings: Option<PathBuf>,
    ) -> Result<Self, String> {
        let mut session = Session::bare(iso, archive, scripts, card, name_entry);
        session.logos_played = played;
        session.settings_path = settings;
        session.stage = session.boot_title(true)?;
        session.title_sound();
        if let Stage::Title(t) = &session.stage {
            session.events.push(crate::mode::display_offset(&t.state.save));
        }
        Ok(session)
    }

    /// Straight into The World on `state` (a new game's save) with the event
    /// task `vm`, in `scene`: the town (area 0) or a field of `world_man`'s
    /// area.
    pub fn in_world(
        iso: PathBuf,
        archive: Arc<Archive>,
        card: Option<PathBuf>,
        state: SaveState,
        vm: Option<Vm>,
        scene: piney_world::area::Scene,
        world_man: Option<piney_world::area::WorldMan>,
    ) -> Result<Self, String> {
        let mut session = Session::bare(iso, archive, false, card, false);
        session.resume_in(state, vm, Resume::World(Box::new(InWorld { scene, world_man, spcs: None })))?;
        Ok(session)
    }

    /// A game resumed on `state` with the event task `vm` (the story's start
    /// points, `crate::mode::start`): the desktop, the board or The World, the
    /// desktop counted as run since power-on.
    pub fn resume(
        iso: PathBuf,
        archive: Arc<Archive>,
        card: Option<PathBuf>,
        state: SaveState,
        vm: Vm,
        at: Resume,
    ) -> Result<Self, String> {
        let mut session = Session::bare(iso, archive, true, card, false);
        session.resume_in(state, Some(vm), at)?;
        Ok(session)
    }

    pub(super) fn resume_in(&mut self, state: SaveState, vm: Option<Vm>, at: Resume) -> Result<(), String> {
        self.desktop_run = true;
        self.stage = match at {
            Resume::Desktop => self.enter_desktop(state, vm, piney_desktop::FRAME_RATE)?,
            Resume::Board => Stage::TopPage(Box::new(self.env.top_page(state, vm)?)),
            Resume::World(w) => {
                let InWorld { scene, world_man, spcs } = *w;
                self.carry.state = state;
                log_in(&self.env.iso, &mut self.carry, self.sys_frames);
                let state = self.carry.lend_state();
                self.area = Some((scene.area, scene.town));
                self.carry.scene = scene;
                if let Some(wm) = world_man {
                    self.carry.world_man = wm;
                }
                if let Some(spcs) = spcs {
                    self.carry.gcmn.spcs = spcs;
                }
                self.carry.gcmn.spcs.store_as_built(&state.save);
                self.world_stage(state, vm, false)?
            }
        };
        Ok(())
    }

    /// Mode 6 for the session's scene: Mac Anu for area 0, else a field or
    /// dungeon. `faded`: the scene before has drawn the fade out.
    pub(super) fn world_stage(&mut self, state: SaveState, vm: Option<Vm>, faded: bool) -> Result<Stage, String> {
        self.put_up_load_disp();
        // What the set-up reads, timed as the disc would take (`--dvd`).
        piney_data::archive::record();
        let before = self.carry.resident.files.clone();
        let mut stage = self.enter_world(state, vm, faded);
        let files = piney_data::archive::recorded();
        // loadCheck: no card when the scene reads nothing the last did not,
        // as an event's `scene -2` setting the same town up again.
        if files.keys().all(|f| before.contains(f)) {
            self.load_disp = None;
        }
        if let Some(dvd) = self.options.dvd {
            self.hold = dvd.vblanks(&files, &before);
        }
        let resident = match &mut stage {
            Ok(Stage::Area(a)) => &mut a.world_mut().carry_mut().resident,
            _ => &mut self.carry.resident,
        };
        resident.files = files.into_keys().collect();
        stage
    }

    pub(super) fn enter_world(&mut self, mut state: SaveState, vm: Option<Vm>, faded: bool) -> Result<Stage, String> {
        self.restock(&mut state);
        let mut disc = crate::open_disc(&self.env.iso).map_err(|e| format!("{}: {e}", self.env.iso.display()))?;
        let scene = self.carry.scene;
        let at = Arrival { frames: self.sys_frames, faded };
        // The World holds the carry while the scene runs (Session::scene
        // and world_man read it there); a power-on one stands in.
        let mut carry = std::mem::replace(&mut self.carry, Carry::power_on(self.env.volume));
        carry.state = state;
        let world = World::enter(&mut disc, self.env.archive.clone(), carry, at).map_err(|(e, carry)| {
            self.carry = *carry;
            format!("area {} town {} field {} dungeon {}: {e}", scene.area, scene.town, scene.field, scene.dungeon)
        })?;
        let mut a = self.env.area(world, vm)?;
        a.set_card(self.env.card.as_deref(), self.card_position);
        self.tell_scene(a.save());
        Ok(Stage::Area(Box::new(a)))
    }

    /// `ccSetupGameCtrl`'s `SetSpcItemTown` and `SetTradeItemTown` for the
    /// scene being set up ([`piney_world::area::Scene::restock`]), drawing
    /// from the game's one `rand()` as the last mode left it.
    pub(super) fn restock(&mut self, state: &mut SaveState) {
        match crate::open_disc(&self.env.iso).and_then(|mut d| d.volume()) {
            Ok(v) => {
                let scene = &self.carry.scene;
                scene.restock().apply(&mut state.save, v, scene.server, &mut state.main.gens.rand);
            }
            Err(e) => tracing::warn!("the restock: {e}"),
        }
    }

    /// `ccFileListLoad`'s `ccLoadDispInit` for the scene being set up
    /// ([`crate::host::loaddisp::kind`]): the gate hack's stream (`setupMode`)
    /// plays instead of any card.
    pub(super) fn put_up_load_disp(&mut self) {
        use crate::host::loaddisp::{LoadDisp, kind};
        let no_field = self.carry.world_man.no_field();
        (self.at_load, self.load_started) = (false, false);
        self.load_disp = kind(&self.carry.scene, no_field, self.carry.setup_mode).map(|k| {
            let mut disc = crate::open_disc(&self.env.iso).ok();
            let v = disc.as_mut().and_then(|d| d.volume().ok()).unwrap_or(piney_data::volume::Volume::Inf);
            let tables = piney_data::area::AreaTables::of(v);
            let word = |id: i32| tables.word_by_id(id).map_or("", |w| w.text);
            let ids = self.carry.world_man.words;
            let words = ids.map(word);
            LoadDisp::new(k, &self.env.archive, v, &self.carry.scene, words)
        });
    }

    /// `ccSetupDesktop` on `state` and the event task, at `rate`, the frame
    /// rate the mode before left.
    pub(super) fn enter_desktop(&self, state: SaveState, vm: Option<Vm>, rate: u32) -> Result<Stage, String> {
        let mut d = self.env.desktop(state, vm)?;
        d.carry_frame_rate(rate);
        Ok(Stage::Desktop(Box::new(d)))
    }
}
