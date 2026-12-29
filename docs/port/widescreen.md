---
title: The picture's shape, 4:3, stretched or wide
status: solid
volumes: all
covers: piney_render::wide (margin_of, MAX_MARGIN, Frame::widen), piney_render::Shape, piney_render::Pcrtc::shape, the settings' picture_shape (piney_game::settings::PictureShape, Display::hud, Display::fit), piney_game::mode::Hud, AreaMode::set_hud, Session's wide, piney_world::camera::Sight, piney_desktop::draw::view::LayerView::with_margin and culls, Sprite::nudge, piney_fieldui::spr::Anchor::nudge, piney_world::map's hud_corner, session::tests::wide
worklog: 764
---

# The picture's shape

Not the game's. The PS2 draws 512 x 448 and a television shows it at 4:3.
**Settings**, **Picture shape** (`picture_shape`, `--picture-shape`, the
console's `picture_shape`) says what a window of another shape shows, and
can be changed in a running game:

| value | name | what it does |
| --- | --- | --- |
| 0 | 4:3 | the PS2's picture, black at its sides; the default |
| 1 | Stretched | the same picture pulled to the window's shape |
| 2 | Wide | The World drawn with more of it at both sides, nothing stretched, the HUD in the wider picture's corners |

Stretched is the presenter's alone (`Shape::Stretched`). The rest of this
page is Wide.

## How a wide picture is made

The game keeps its 512 columns in the middle of a wider buffer. Its
state, its matrices and its random numbers are those of the 4:3 picture:
the test `the_game_is_the_same_on_a_wider_picture` plays a field's fights
and a dungeon at both widths and finds the same sounds and the same World.

`margin_of(width, height)` is the number of columns added at each side, from
the window's shape: `512 * (shape / (4/3) - 1) / 2`, rounded, no more than
208.

| window | margin | picture |
| --- | --- | --- |
| 4:3, or narrower | 0 | 512 x 448 |
| 16:10 (the Steam Deck) | 51 | 614 x 448 |
| 16:9 | 85 | 682 x 448 |
| 21:9 (2560 x 1080) | 199 | 910 x 448 |
| wider than about 2.42:1 | 208 | 928 x 448, black at the sides |

`Frame::widen` turns the finished 512-column frame into the wide one. Both
renderers size their buffers from `Frame::width`, so neither knows of it.

- **A model** has the margin added to x / w in its matrices. The lens does
  not change: a thing in the middle is as large as at 4:3, and more is seen
  beside it. VU1 drops an unlit triangle with a corner outside its space,
  which would leave holes past the 512 columns; on a wide picture it is cut
  at the near plane instead (`CUT_ALL` for its `div_z`).
- **A sprite** moves right by the margin. One without a depth test that runs
  from column 0 to 512 covers the picture (a fade, a dim, the letterbox
  bars), and is stretched to the new width.
- **A sprite textured with the picture itself** (a blur, a ripple, the
  noise) covers it when its u runs over all of the picture, whatever its
  size on the screen. Another copies a part, and its u is moved to the
  wider picture's.
- **A scissor's** end on the picture's edge stays on the edge; another goes
  with what it cuts.

## What knows the margin before that

Some drawing is dropped or held at the 512 columns' edges before the frame is
finished. Those places are given the margin each frame by
`AreaMode::set_hud`, in fields a save state leaves out:

| place | what it does with it |
| --- | --- |
| `LayerView::culls` | a 2D layer's sprites are dropped past the margin, not past 512 |
| `Anchor::nudge` | the HUD's left parts (the party's panels, the target's plate, the mail notice) move left by it, the right ones (the bracelet's gauge) right |
| `hud_corner` | the minimap and its scissor move right by it |
| `MenuCtrl::margin` | the target's cursor, the enemies' bars and the "ENEMY" mark are held at the wide picture's edges; the menus' dim and the battle's band have more pieces |
| `Sight::margin` | tag points, life bars, sword trails, the shadows' clip and the water's reach use the wide picture's edges |
| `piney_effect::draw::Camera::margin` | damage numbers |
| `Race::draw` | the Flag Race's clock and flags stand at the left edge |

The target's plate is the head of an open menu's list, so with a menu open
it stays with the list in the middle, at its full size whatever the HUD size
is.

Menus, messages and balloons keep the places the game gives them, in the
middle 512 columns. The game's own test for what the camera sees
(`ccCheckCameraDeg`) is 67.5 degrees off its axis on each side and needs no
change: 21:9 sees less than that.

## What stays 4:3

The ALTIMIT desktop, the title, the movies and the streams (event scenes,
Data Drain, the gate) are made for 512 columns and have nothing at their
sides, so they are shown at 4:3 with black beside them. `Session` widens a
frame only when it is The World's own (`wide`); one held while a scene
fades keeps the shape it was drawn in.

danielfiring's pull request (GH 99) found that line: only The World's
camera can be widened, the desktop and the movies have to be left alone.
