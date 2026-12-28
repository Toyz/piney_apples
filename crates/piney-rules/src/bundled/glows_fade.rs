//! "Glows fade in fog" (issue #107): far off, a glow (an additive sprite
//! whose texture is a bright centre on an opaque black border, Net Slum's
//! lamps) fades into the fog instead of showing as a pale square. The PS2
//! fogs these sprites before the blend, so the border takes the fog's
//! colour and is added too; the rule makes their fog colour black. Off,
//! the frames are the GS's own.

use crate::action::{Action, Drawn, Look};
use crate::book::State;
use crate::hook::{Hook, HookKind};
use crate::{Cx, Manifest, Rule};

pub const ID: &str = "glows_fade";

pub static MANIFEST: Manifest = Manifest {
    id: ID,
    name: "Glows fade in fog",
    about: "far-off glows, such as Net Slum's lamps, fade into the fog instead of showing as pale squares as they did on the PS2",
    on_by_default: false,
    cheat: false,
    carries: false,
    hooks: &[HookKind::Draw],
    settings: &[],
};

/// What is added fades into black, which adds nothing.
const FADE: Look = Look::Fog { drawn: Drawn::Added, colour: [0; 3] };

pub struct GlowsFade;

impl Rule for GlowsFade {
    fn manifest(&self) -> &'static Manifest {
        &MANIFEST
    }

    fn hook(&self, cx: &Cx<'_>, hook: &Hook, _state: &mut State) -> Vec<Action> {
        match hook {
            Hook::Draw(_) if cx.on => vec![Action::Look(FADE)],
            _ => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hook::{Draw, Stage};
    use crate::{Book, Config, Volume};

    #[test]
    fn the_draw_hook_asks_for_fading_glows_only_with_the_rule_on() {
        let mut book = Book::default();
        let draw = Hook::Draw(Draw { stage: Stage::Area, at: None });
        let mut save = piney_data::save::SaveData::new();
        assert!(!book.listening(HookKind::Draw), "off by default");
        assert!(book.hook(Volume::Qua, &draw, &mut save).is_empty());
        let mut c = Config::default();
        c.apply_line("rule glows_fade on").unwrap();
        book.configure(&c);
        assert_eq!(book.hook(Volume::Qua, &draw, &mut save), vec![Action::Look(FADE)]);
    }
}
