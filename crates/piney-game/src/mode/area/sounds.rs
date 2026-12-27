//! Not the game's: what the rules want heard in a place (docs/port/music.md).

use piney_rules::sound::{Cry, Origin, Sound, Source};
use piney_sound::brought::{Order, Sides};
use piney_sound::se3d::{Listener, V4, calc_pan};

use super::AreaMode;
use crate::mode::Event;

/// Nearer than this a sound comes from both sides more and more, as one walks
/// through where it is.
const CLOSE: f32 = 300.0;

/// What the sound has been told last.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub(super) struct Asked {
    music: Option<Order>,
    lasting: Option<Order>,
}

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
        let music = Order::Music([tune.place, tune.battle]);
        let lasting = lasting.iter().filter_map(|(by, sound)| match &sound.what {
            Source::Own(name) => Some((name.clone(), self.sides(by, sound))),
            Source::Game(_) => None,
        });
        let lasting = Order::Lasting(lasting.collect());
        for (told, now) in [(&mut self.asked.music, music), (&mut self.asked.lasting, lasting)] {
            if told.as_ref() != Some(&now) {
                self.events.push(Event::Brought(now.clone()));
                *told = Some(now);
            }
        }
    }

    fn cry(&mut self, by: &str, sound: &Sound) {
        let event = match &sound.what {
            Source::Own(name) => Event::Brought(Order::Once(name.clone(), self.sides(by, sound))),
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
        let full = sound.volume as f32 * 2.56;
        if sound.from.is_none() {
            return [full.round() as u16; 2];
        }
        let Some(at) = self.origin(by, sound) else { return [0; 2] };
        let far = f32::from_bits(at[0]).hypot(f32::from_bits(at[1]));
        let near = (1.0 - far / sound.reach as f32).max(0.0);
        let (pan, _) = calc_pan(self.world.volume(), Some(&self.ear()), &at);
        let right = (pan as f32 / 63.0 - 1.0) * (far / CLOSE).min(1.0);
        [1.0 - right, 1.0 + right].map(|side| (full * near * side.min(1.0)).round() as u16)
    }
}
