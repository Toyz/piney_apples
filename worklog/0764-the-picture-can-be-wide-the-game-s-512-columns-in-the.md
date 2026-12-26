---
number: 764
title: The picture can be wide: the game's 512 columns in the middle of a wider frame
date: 2026-12-25
area: render, ui
files: crates/piney-render/src/wide.rs, crates/piney-render/src/present.rs, crates/piney-game/src/session.rs, crates/piney-game/src/settings/table.rs, crates/piney-game/src/session/tests/wide.rs, crates/piney-fieldui/src/spr.rs, crates/piney-fieldui/src/disp.rs, crates/piney-world/src/camera/mod.rs, crates/piney-world/src/map/mod.rs
started: 2026-12-25T11:56:33-07:00
took: 3h 13m
---

# 764. The picture can be wide: the game's 512 columns in the middle of a wider frame

The picture's shape is a setting now (`picture_shape`, off by default):
4:3, the same picture pulled to the window, or Wide, more of The World at
both sides with the HUD in the wider picture's corners. The reference is
docs/port/widescreen.md. danielfiring's pull request (GH 99) asked for it
with a wider camera, and found the line that holds: only The World's camera
can be widened, the desktop and the movies have to be left alone.

## The game does not know

The pull request tightened the projection's x and pulled the 512 columns
to 16:9. That stretches the HUD, and puts another matrix in front of
everything that asks what is on the screen. Here the game's 512 columns
stay as they are in the middle of a wider buffer, and
`Frame::widen` moves the finished frame's coordinates right by the margin (85
columns at 16:9). The renderers already sized everything from
`Frame::width`. `the_game_is_the_same_on_a_wider_picture` plays 600 frames
of a field's fights and 300 of a dungeon at margins 0 and 85: the same
events frame for frame, the same World at the end. A comparison of the
whole session by path found only the drawn frames, the marks' places on the
picture and one map's order (which differs between two runs at one width
too).

## What covers the picture

A sprite from edge to edge has to grow, and every other one has to move.
The pictures showed which is which:

- "from column 0 to 512" finds the fades, the dims and the letterbox bars,
  with no depth test. A listing over the measured scenes found nothing else
  of that size without one.
- It misses the blurs: they are drawn larger than the screen, with a depth
  test. A sprite textured with the picture is judged by its u instead: one
  that shows all of the picture covers it.
- A scissor's end moves unless it is on the edge. "At or past the edge" was
  wrong: the minimap, moved to its corner, has its scissor past 511 before
  the frame is widened, and leaked out of its frame.

## What the edges held

What the game drops or holds at the edges of 512 columns before the frame
is finished had to learn the margin: the 2D layers' cull, the tag points and
life bars, the target's cursor, the "ENEMY" mark, the damage numbers, the
shadows' clip, the battle's band and the menus' dim (both tiled across), the
water's reach. Each was found in a picture. The later ones, in pictures of
the menus, the Flag Race and the quit prompt:

- the race's clock and flags stood where column 0 had been;
- the quit prompt cut the held picture at column 512, a scissor;
- the target's plate went to the corner while an open menu's list stayed.
  The plate is the head of that list (the HP and SP lie inside its window),
  so with a menu open it stays. A smaller HUD size had been pulling them
  apart the same way, at 4:3 too, and does not any more.

VU1 drops an unlit triangle when a corner leaves its space. At 512 columns
that is out of sight; wider, it left holes along the sides. On a wide
picture those are cut at the near plane instead. The black wedges in the
first pictures were not that but Mesa's CPU driver ([[716]]).

`ccCheckCameraDeg`, the game's own test for what the camera sees, turned out
to need nothing: every call passes 67.5 degrees a side, more than 21:9
shows.

Checked in pictures (CPU driver, margins 51, 85 and 208): six towns,
fields, dungeons, six bosses, the menus, talk, trade, chat and shops, a
treasure, gate hacking, game over, the Flag Race, a scene change with its
loading card, a Japanese disc, a HUD at 0.6. The two renderers were held
against each other on 50 wide frames of five scenes: at most 347 of 305,536
pixels apart, where the same frames at 4:3 have at most 253 of 229,376.

The console takes a setting's words now (`picture_shape wide`), as its flag
does.

**Still unknown:** how it looks and what it costs on a real graphics card; every
picture here is Mesa's CPU driver's.
