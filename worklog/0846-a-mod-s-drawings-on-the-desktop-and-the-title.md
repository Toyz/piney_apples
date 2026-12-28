---
number: 846
title: A mod's drawings on the desktop and the title
date: 2026-12-28
area: script, ui
files: crates/piney-game/src/session/screen.rs, crates/piney-fieldui/src/overlay.rs, crates/piney-rules/src/hook.rs, crates/piney-desktop/src/lib.rs, crates/piney-game/src/session/tests/screen_drawn.rs, mods/desk-card
started: 2026-12-28T04:39:03-07:00
took: 36m
---

# 846. A mod's drawings on the desktop and the title

A mod could draw on the screen in The World only ([screen.md](../docs/port/screen.md)). Now the
same hook, `screen_drawn`, is told on the title, on the desktop and on The World's title page as
well, and what a script draws there is shown. `stage` says where the game is, `page` what is open.

## No display to draw with

In The World the menu task draws what the rules want along with its own display. The other three
stages have no menu task of that kind, and each makes its frame in its own crate. So the hook is
told in one place for all three, [[crates/piney-game/src/session/screen.rs#rules_screen]], once the
stage's frame is made, and [[crates/piney-fieldui/src/overlay.rs#Paper]] draws with the textures of
the menu's window and icons and the volume's fonts. It reads them when something is drawn there for
the first time. With no rule listening the frame is not touched, and with one that draws nothing it
is the same command for command.

`menu` is always true outside The World. Every script written until now returns at `e.menu`, or
draws beside a menu on purpose, so none of them begins to draw a fight's numbers on the title.

## The fade

What is drawn goes over the finished picture, but a fade must go over it too, or a card would hang
in the black on the way into The World. A fade is a flat strip without a texture over the whole
picture, sent last. The drawings go in before the last such commands
([[crates/piney-game/src/session/screen.rs#before_fades]]). My first test for "the whole picture"
asked for all 448 lines and found no fade at all: the EE's product is truncated, and the game's own
fade ends at 447.94. A line less is enough now, and `a_fade_stays_over_what_is_drawn` holds it.

## Played

`a_rule_draws_on_the_title_and_the_desktop` runs two sessions side by side on Infection, Outbreak
and Japan's Quarantine, from the title over the desktop, its mailer and the START button's menu to
The World's title page and its board. The one with a silent rule has the same frames; what the rule
draws is there and nothing else has gone; on the way out the fade is the last command.

The example is `mods/desk-card`: Kite's level, his way to the next and his gold in a corner of the
bare desktop. On a Japanese disc, whose letters are all of one width, the number ran into its name,
so the card is wider there. `desk_card_keeps_to_the_bare_desktop` holds where it is and is not.

**Still unknown:** whether scripts want to move or hide parts of the desktop's own pages, as they can those of The World's display.
