//! A texture pack made for PCSX2 as a mod (docs/port/textures.md): given on
//! the Rules page, made by the game's own process. What there is to say of
//! it is said under that page's Mods heading.

use std::path::Path;

use super::rules_page::sentence_end;
use super::{Banner, Launcher, Page, Tone};
use crate::job::Converting;
use crate::report;

impl Launcher {
    /// With a game to take the textures from, and nothing else running.
    pub(super) fn pack_can_be_added(&self) -> bool {
        !self.busy() && self.library.any_built(self.region())
    }

    pub(super) fn add_pack(&mut self, dir: &Path) {
        if !self.pack_can_be_added() {
            let why = if self.busy() { "Wait until nothing else runs" } else { "Add your discs first" };
            return self.say_of_pack(Tone::Bad, format!("{why}, then add the texture pack."));
        }
        match Converting::start(&self.program, &self.places, self.region(), &self.card(), dir) {
            Ok(p) => {
                self.note(&format!("texture pack {} begun", p.name));
                self.pack_done = None;
                self.pack = Some(p);
            }
            Err(e) => self.say_of_pack(Tone::Bad, format!("The texture pack could not be read: {e}.")),
        }
    }

    /// The dialog failed: said plainly, with the other way in.
    pub(super) fn pack_dialog_failed(&mut self, why: &str) {
        self.note(&format!("the system's file dialog failed: {why}"));
        let why = sentence_end(why);
        let text = format!("The system's file dialog did not open: {why} Drop the pack's folder on this page instead.");
        self.say_of_pack(Tone::Bad, text);
    }

    /// `text` under the heading until the next pack, and in the banner of
    /// another page.
    pub(super) fn say_of_pack(&mut self, tone: Tone, text: String) {
        let said = Banner { tone, text };
        if self.page != Page::Rules {
            self.banner = Some(said.clone());
        }
        self.pack_done = Some(said);
    }

    /// What is being made and how far it is, in a sentence or two.
    pub(super) fn pack_running(&self) -> Option<String> {
        let p = self.pack.as_ref()?;
        let far = p.progress().map(|far| format!(": {far} pictures")).unwrap_or_default();
        Some(format!("Making a mod of the texture pack {}{far}.", p.name))
    }

    /// Whether the window changes: always while one is being made.
    pub(super) fn poll_pack(&mut self) -> bool {
        let Some(p) = &mut self.pack else { return false };
        if let Some(ended) = p.ended() {
            let name = p.name.clone();
            self.pack = None;
            self.note(&format!("texture pack {name}: {ended:?}"));
            match ended {
                Ok(done) => {
                    let text = format!("{name} is in the mods folder: {done}. The next game shows it.");
                    self.say_of_pack(Tone::Good, text);
                }
                Err(why) => {
                    let (home, user) = report::who();
                    let why = report::scrub(&why, home.as_deref(), user.as_deref());
                    self.say_of_pack(Tone::Bad, format!("No mod was made of {name}. {}", sentence_end(&why)));
                }
            }
            if std::mem::take(&mut self.build_again) {
                self.build_library();
            }
        }
        true
    }
}
