//! Not the game's: what the rules want heard in a place (docs/port/music.md).

use piney_rules::sound::{Cry, Origin, REACH, Sound, Source, Told};
use piney_sound::brought::{Order, Sides, Voice};
use piney_sound::se3d::{Listener, V4, calc_pan};
use piney_world::world::CharId;

use super::AreaMode;
use crate::mode::Event;
use crate::mode::heard::{self, How};

/// Nearer than this a sound comes from both sides more and more, as one walks
/// through where it is.
const CLOSE: f32 = 300.0;

impl AreaMode {
    /// What the rules want heard, told where it is not what it was. The
    /// music of a floor goes on over the stairs until the next one's rules
    /// have had their say.
    pub(super) fn rules_sounds(&mut self) {
        let cries = self.world.state_mut().rules.take_cries();
        for cry in cries {
            match cry {
                Cry::Play(by, sound) => self.cry(&by, &sound),
                Cry::Stop(name) => self.events.push(Event::Brought(Order::Stop(name))),
            }
        }
        let rules = &self.world.state().rules;
        let (tune, lasting) = (rules.tune(), rules.lasting());
        if !(self.world.has_arrived() || tune.place.is_some() || tune.battle.is_some() || !lasting.is_empty()) {
            return;
        }
        let music = [tune.place, tune.battle];
        let lasting = lasting.iter().filter_map(|(by, sound)| match &sound.what {
            Source::Own(name) => Some((name.clone(), self.sides(by, sound))),
            Source::Game(_) => None,
        });
        let now = Told { music, lasting: lasting.collect() };
        let told = self.world.sounds_told();
        if now.music != told.music {
            self.events.push(Event::Brought(Order::Music(now.music.clone())));
        }
        if now.lasting != told.lasting {
            self.events.push(Event::Brought(Order::Lasting(now.lasting.clone())));
        }
        *told = now;
    }

    /// What is said in the window from here on, its voice, if it has one,
    /// asked for in the events from `asked` on.
    pub(super) fn window_said(&mut self, asked: usize) {
        let Some(said) = self.ui.take_said() else { return };
        let volume = self.world.volume();
        let voiced = heard::voiced(volume, self.world.state(), &self.events[asked..]);
        let sums = heard::told(self.world.state_mut(), volume, &said, How { voiced, balloon: false });
        if !voiced {
            self.events.push(heard::in_the_window(sums));
        }
    }

    /// The same of the balloons this frame has opened, each heard from who is
    /// under it. Of those only a Grunty's has a voice of the game's.
    pub(super) fn balloons_said(&mut self) {
        const WALKING_PC: u32 = 8;
        let volume = self.world.volume();
        for (who, mut said) in self.ui.take_balloons() {
            let Some(who) = CharId::from_handle(who) else { continue };
            let known = self.world.char_info(who);
            let grunty = matches!(who, CharId::Npc(_)) && known.as_ref().is_some_and(|c| c.flags & WALKING_PC == 0);
            let voiced = grunty && heard::voiced(volume, self.world.state(), &self.events);
            said.name = known.map(|c| c.name).filter(|name| !name.is_empty());
            let sums = heard::told(self.world.state_mut(), volume, &said, How { voiced, balloon: true });
            let place = self.world.char_place(who).filter(|_| !voiced);
            if let Some((pos, _)) = place {
                let sides = self.sides_from(self.world.way_to(pos), REACH, 256.0);
                self.events.push(Event::Brought(Order::Voice { what: Voice::Line(sums), sides, window: false }));
            }
        }
    }

    fn cry(&mut self, by: &str, sound: &Sound) {
        let event = match &sound.what {
            Source::Own(name) => heard::once(name, sound, self.sides(by, sound)),
            &Source::Game(n) => match (usize::try_from(n), self.origin(by, sound)) {
                (Ok(n), Some(pos)) => Event::Se3d { n, pos, note: None, ear: Some(self.ear()) },
                (Ok(_), None) if sound.from.is_none() => Event::Se(n),
                _ => return,
            },
        };
        self.events.push(event);
    }

    /// The camera, from the one under the pad.
    fn ear(&self) -> Listener {
        let cam = self.world.camera().list.active();
        Listener { pos: self.world.way_to(cam.pos), view: self.world.way_to(cam.view), kind: cam.kind }
    }

    /// Where `sound` of rule `by`'s comes from, likewise.
    fn origin(&self, by: &str, sound: &Sound) -> Option<V4> {
        let at = match sound.from.as_ref()? {
            Origin::At(p) => self.world.ground(*p),
            Origin::With(who) => self.world.whereabouts(by, who)?,
        };
        Some(self.world.way_to(at))
    }

    /// How loud `sound` of rule `by`'s is to the left and to the right of the
    /// one under the pad, seen as the camera sees it; silent where it comes
    /// from someone who is not there.
    fn sides(&self, by: &str, sound: &Sound) -> Sides {
        if sound.from.is_none() {
            return heard::everywhere(sound);
        }
        let at = self.origin(by, sound);
        at.map_or([0; 2], |at| self.sides_from(at, sound.reach, sound.volume as f32 * 2.56))
    }

    /// The same of what comes from `at`, as [`Self::origin`] has it, `full`
    /// where it is.
    fn sides_from(&self, at: V4, reach: i32, full: f32) -> Sides {
        let far = f32::from_bits(at[0]).hypot(f32::from_bits(at[1]));
        let near = (1.0 - far / reach as f32).max(0.0);
        let (pan, _) = calc_pan(self.world.volume(), Some(&self.ear()), &at);
        let right = (pan as f32 / 63.0 - 1.0) * (far / CLOSE).min(1.0);
        [1.0 - right, 1.0 + right].map(|side| (full * near * side.min(1.0)).round() as u16)
    }
}
