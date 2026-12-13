---
number: 659
title: Save states and the rewind refused every state in a window with a settings file
date: 2026-12-12
area: save, test
files: crates/piney-game/src/settings/mod.rs, crates/piney-game/src/settings/tests.rs
---

# 659. Save states and the rewind refused every state in a window with a settings file

Found by the 0.1.14 smoke run in the real window (nested virtual KWin, lavapipe), not by any test: from frame 4 the log said `rewind: frame N's state not kept: The length of a sequence must be known` on every kept frame, 5764 times in one run, and the rewind ring stayed empty.

The cause is `impl Serialize for Settings` from [[650]]: it handed `collect_seq` a `filter_map` over the settings table. serde passes a length to `serialize_seq` only when the iterator's size hint is exact, and a filtered iterator's is not, so postcard (which writes the length first) refused it. `Session::settings` is `Option<Settings>`: None in every test session (no settings file), Some in the window as soon as `settings.toml` is read. So every save state, every state file and every rewind state in the window failed while all the state and rewind tests passed. 0.1.12 and 0.1.13 shipped with it.

The fix collects the lines into a Vec first. `settings::tests::settings_go_through_postcard` round-trips Settings through postcard with nothing given and with a setting given; it fails without the fix and passes with it.

Checked in the window afterwards (Infection): no `not kept` lines; F5 wrote `states/infection/slot0.state` (332199 bytes) and F8 brought the desktop back; holding R logged `Rewound to frame 4380` and wrote `rewind_to 4380` into the pad log. The same run checked [[658]] from the window: a new game's mailer lists CC Corporation's two, Helba's Old Worlds, then Yasuhiko's; a card save writes `dhdata01.rules` with her mail at slot 511; the same save without its `.rules` (as 0.1.13 leaves it) loads with her mail; the launcher's Gameplay section shows the Helba's mail row.

**Still unknown:** nothing
