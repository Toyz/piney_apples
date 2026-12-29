//! Not the game's: the console's `fly` and `solids` (docs/port/eye.md), for
//! whoever makes mods. While he flies the pad is the eye's
//! ([`piney_world::eye`]) and the game goes on without one.

use piney_input::{Buttons, Pad};
use piney_render::{SCREEN_HEIGHT, SCREEN_WIDTH};
use piney_rules::screen::{Align, Drawing, Figure};
use piney_world::eye::{Eye, Seen, Stands};
use piney_world::world::World;
use piney_world::world::stood::Stood;

use super::*;
use crate::extra::stage::{Here, Under};

/// How far it goes in a frame with the stick right over, and how far it turns,
/// in radians.
const PACE: f32 = 40.0;
const TURN: f32 = 0.04;

/// What `fly` answers.
const HOW: &str = "fly: the left stick or the arrows fly, the right stick turns, L1 and R1 go down and up, R2 is \
fast and L2 slow. Cross sets the one under the pad down where the mark is, square writes the place here, triangle \
shows what is solid, circle ends it (or fly again)";

/// The eye open over the area, and what the console has of it.
#[derive(Default)]
pub(super) struct Flight {
    eye: Option<Eye>,
    solids: bool,
    /// Another program flies it by its pointer, and wants no mark.
    unmarked: bool,
}

/// A stick over by `pow` of 255 in the game's direction, to the right and up.
fn over([dirc, pow]: [f32; 2]) -> [f32; 2] {
    let far = pow / 255.0;
    [-dirc.sin() * far, -dirc.cos() * far]
}

/// What it is called on the picture.
fn called(seen: &Seen) -> String {
    let what = match (seen.face.stands, seen.face.blinds) {
        (Stands::Floor, _) => "Floor",
        (Stands::Wall, true) => "Wall",
        (Stands::Wall, false) => "Wall the camera passes",
        (Stands::Ceiling, _) => "Ceiling",
    };
    if seen.face.whose.is_some() { format!("{what} of a mod") } else { what.into() }
}

/// Someone as another program is told of them.
fn told(world: &World, s: Stood) -> Here {
    let name = piney_data::tables::sjis::decode(&s.name);
    Here { what: s.target, name, at: world.on_the_map(s.at) }
}

impl Session {
    /// The console's `fly`: the eye opens where the camera is, or closes.
    pub(super) fn fly(&mut self) -> String {
        let Stage::Area(a) = &self.stage else { return "fly works in The World (a town, field or dungeon)".into() };
        self.flight.eye = match self.flight.eye {
            None => Some(a.world().eye()),
            Some(_) => None,
        };
        self.flight.unmarked = false;
        if self.flight.eye.is_some() { HOW.into() } else { "fly off".into() }
    }

    /// The eye turned to the left and up and flown ahead, to the right and up,
    /// for another program ([`crate::extra::stage`]); opened if it is not.
    pub(crate) fn fly_by(&mut self, turned: [f32; 2], flown: [f32; 3]) {
        let Stage::Area(a) = &self.stage else { return };
        let eye = self.flight.eye.unwrap_or_else(|| a.world().eye());
        (self.flight.eye, self.flight.unmarked) = (Some(eye.turned(turned).flown(flown)), true);
    }

    pub(crate) fn flies(&self) -> bool {
        self.flight.eye.is_some()
    }

    /// The eye before a place of the map, looking at it.
    pub(crate) fn look_at(&mut self, there: [i32; 3]) {
        let Stage::Area(a) = &self.stage else { return };
        let eye = self.flight.eye.unwrap_or_else(|| a.world().eye());
        (self.flight.eye, self.flight.unmarked) = (Some(a.world().eye_before(eye, there)), true);
    }

    /// Everybody and everything that is there.
    pub(crate) fn here(&self) -> Vec<Here> {
        let Stage::Area(a) = &self.stage else { return Vec::new() };
        a.world().stood().into_iter().map(|s| told(a.world(), s)).collect()
    }

    /// What is at a place of `frame`, 0 to 1 across and down, which is the last
    /// one made: who stands there, else the point of what is solid.
    pub(crate) fn under(&self, [x, y]: [f32; 2], frame: &Frame) -> Option<Under> {
        let Stage::Area(a) = &self.stage else { return None };
        let [wide, high] = [frame.width, frame.height].map(f32::from);
        let margin = (wide - f32::from(SCREEN_WIDTH)) / 2.0;
        let world = a.world();
        let there = world.pointed_at(glam::Vec2::new(x * wide - margin, y * high));
        let whom = there.whom.map(|w| told(world, w));
        match (whom, there.seen) {
            (Some(whom), _) if there.before => Some(Under { at: whom.at, what: String::new(), whom: Some(whom) }),
            (whom, Some(seen)) => Some(Under { at: world.on_the_map(seen.at), what: called(&seen), whom }),
            _ => None,
        }
    }

    /// The console's `solids`: whether what is solid is laid over the picture.
    pub(super) fn solids(&mut self) -> String {
        self.flight.solids = !self.flight.solids;
        if self.flight.solids {
            "solids on: green is stood on, red stops one, yellow stops all but the camera, blue is overhead; a \
             mod's are paler"
                .into()
        } else {
            "solids off".into()
        }
    }

    /// The eye put somewhere else, by a test.
    #[cfg(test)]
    pub(super) fn flight_to(&mut self, eye: Eye) {
        self.flight.eye = Some(eye);
    }

    /// What the flight does of `pad` before the frame, and the pad the game
    /// has of it: none while the eye is open.
    pub(super) fn flown(&mut self, pad: &Pad) -> Pad {
        let Stage::Area(a) = &mut self.stage else {
            // Another place is another flight.
            self.flight.eye = None;
            return *pad;
        };
        let world = a.world_mut();
        let Some(eye) = self.flight.eye.filter(|_| self.leaving.is_none()) else {
            self.flight.eye = None;
            world.see_by(None);
            world.show_solids(self.flight.solids);
            return *pad;
        };
        let held = |b: Buttons| pad.direct.contains(b);
        let pushed = |b: Buttons| pad.push.contains(b);
        let pace = match (held(Buttons::R2), held(Buttons::L2)) {
            (true, false) => 4.0,
            (false, true) => 0.2,
            _ => 1.0,
        };
        let [right, ahead] = over([pad.dirc_l, f32::from(pad.pow_l)]).map(|v| v * PACE * pace);
        let up = f32::from(i8::from(held(Buttons::R1)) - i8::from(held(Buttons::L1))) * PACE * pace;
        let [turn, tilt] = over([pad.dirc_r, f32::from(pad.pow_r)]).map(|v| v * TURN);
        self.flight.eye = Some(eye.turned([-turn, tilt]).flown([ahead, right, up]));
        if let Some(seen) = world.looked_at() {
            if pushed(Buttons::CROSS) {
                world.set_down(seen.at);
            }
            if pushed(Buttons::SQUARE) {
                let [x, y, z] = world.on_the_map(seen.at);
                tracing::info!(target: piney_mods::SAYS, "{{ x = {x}, y = {y}, z = {z} }}");
            }
        }
        self.flight.solids ^= pushed(Buttons::TRIANGLE);
        if pushed(Buttons::CIRCLE) {
            self.flight.eye = None;
        }
        world.see_by(self.flight.eye);
        world.show_solids(self.flight.solids);
        // As the world has it: beside the party.
        self.flight.eye = self.flight.eye.map(|_| world.eye());
        Pad { unplugged: pad.unplugged, ..Pad::default() }
    }

    /// The mark in the middle of the picture and what it is on.
    pub(super) fn flight_written(&mut self, frame: &mut Frame) {
        let Stage::Area(a) = &self.stage else { return };
        if self.flight.eye.is_none() || self.flight.unmarked || self.leaving.is_some() {
            return;
        }
        let world = a.world();
        let text = match world.looked_at() {
            Some(seen) => {
                let [x, y, z] = world.on_the_map(seen.at);
                format!("{}\nx {x}  y {y}  z {z}", called(&seen))
            }
            None => "Nothing solid ahead".into(),
        };
        let names = world.state().names();
        let [across, down] = [SCREEN_WIDTH, SCREEN_HEIGHT].map(|n| i32::from(n) / 2);
        let white = |at, what| Drawing { at, colour: [255; 3], alpha: 0x80, behind: false, what };
        let line = |at, what| Drawing { colour: [128; 3], ..white(at, what) };
        let all = [
            white([across - 7, down], Figure::Box([15, 1])),
            white([across, down - 7], Figure::Box([1, 15])),
            line([across, down + 16], Figure::Text { text, align: Align::Centre, large: false }),
        ];
        let under = frame.cmds.len();
        if let Some(paper) = self.paper() {
            paper.draw(&all, &names, frame, under);
        }
    }
}
