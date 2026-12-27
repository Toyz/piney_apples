---
title: A mod's own display
status: solid
volumes: all
covers: piney_rules::screen (Drawing, Figure, Align, Picture, Part, Piece, Screen), piney_rules::hook (ScreenDrawn, Seen), the actions Show, HidePiece and MovePiece, piney_mods::drawing (draw_text, draw_box, draw_window, draw_icon, draw_picture), piney_fieldui::overlay, AreaMode::rules_screen, piney_render::TexRef::Picture, piney_world::map::MapState::moved, mods/foe-health
worklog: 808
---

# A mod's own display

Not the game's. A [mod](mods.md) can draw on the screen in The World, and it can move
or leave out the parts of the display the game draws there: a foe's HP in numbers,
a clock of a quest, a map further down, no panels at all for a picture.

## A first one

```lua
-- Kite's gold in the lower right corner.
function screen_drawn(e)
    if e.menu or e.event then
        return
    end
    draw_text({ x = 500 + e.margin, y = 420, text = gold() .. " GP", align = "Right" })
end
```

`screen_drawn` comes for every frame the display is drawn in, 30 a second. **What a
script draws is there for that one frame**, so it is drawn again at the next, and
what is no longer drawn is gone. Nothing has to be taken away.

[mods/foe-health](../../mods/foe-health) is a whole one: a bar with a picture of its
own and numbers over every foe, in the place of the game's bars.

## Where things are

The display is **512 across and 448 down**, from its top left corner, whatever the
size of the window and the render scale. On a wider screen the picture goes on
past both sides: from `-e.margin` to `512 + e.margin`. So what belongs in the left
corner is drawn at `x = 10 - e.margin`, in the right one at `502 + e.margin`. A box or
a picture as wide as the 512, from 0 to 512, is drawn to both edges.

Places and sizes may be fractions; they are taken to the nearest whole.

## What `e` has

| | |
| --- | --- |
| `at` | the place, as `arrived` has it |
| `margin` | how far the picture goes on past each side, 0 on a 4:3 screen |
| `scale` | how large the player has the game's display (**HUD size**), in per cent |
| `menu` | a menu, a window or a question of the game's is up |
| `event` | a scene of the story has the screen |
| `in_battle` | |
| `party` | Kite and those with him, each `{ id, name, leads, can_lead, hp, max_hp, sp, max_sp }` |
| `target` | the one the action button is on, as those in `seen`, or nothing |
| `seen` | everyone and everything near: the party first, then the rest from the nearest. Each `{ who, name, hp, max_hp, over }`: `who`, [a target](mods.md#the-hooks); `over`, the point over its head where a foe's life bar stands, x and y, or nothing when it is out of sight |

**A menu is drawn under what a script draws**, and so is a line someone says. Most
scripts want to return at once while `e.menu` or `e.event` holds, as above.

## What can be drawn

Each function takes one table. What is drawn later is on top.

| function | its own fields |
| --- | --- |
| `draw_text{ }` | `text`, in the game's letters, a `\n` for a new line; `align`, `"Left"` (as it is when left out), `"Centre"` or `"Right"`: where the text stands to `x`; `large = true` for the letters of the dialogue, 20 high and not 16. A `#Y` in it changes the colour from there on, as in a mail |
| `draw_box{ }` | `w`, `h`: a box of one colour |
| `draw_window{ }` | `w`, `h`: the frame the game's menus have |
| `draw_icon{ }` | `cat`: the picture the menus have beside an item of this category, 14 x 16 |
| `draw_picture{ }` | `picture`, `w`, `h`: a picture of a mod's own, drawn so large; and `part` and `turn`, below |

All of them take these too:

| field | when left out |
| --- | --- |
| `x`, `y` | they have to be there: the top left corner |
| `colour = { r, g, b }` | `{ 128, 128, 128 }`: white for a text, a picture as it is. For a picture and a window it is what their colours are multiplied by, 128 for as they are |
| `alpha` | 128, which hides what is behind; 0 is not to be seen |
| `behind` | `false`; with `true` it is drawn under the game's display and not over it |

A frame takes 1,024 of them. A line of text has at most 128 letters, or 60 large ones.

### A picture

It is a PNG in the mod's `textures` folder, known by its name without the ending, as
those drawn in the place of the game's are ([textures.md](textures.md#what-a-picture-is-called)):
`textures/quest_frame.png` is `"quest_frame"`. **Give it a name nobody else has.** Where
two mods have a picture of one name the later mod's is drawn, which is also how one
mod can give another's display a new look. A picture is drawn from the moment it is
read, a few frames after the first time it is asked for. With **Textures of mods**
off none is drawn.

`w` and `h` are how large it is on the display, whatever size it has: make it two to
four times as large, for a large window.

- `part = { of = { 60, 20 }, x = 0, y = 10, w = 30, h = 10 }` draws only a part of it.
  `of` is how many across and down the picture is counted as, and the rest is told in
  those: this one is the left half of the lower half. A sheet of many small pictures
  is one file so, and one of twice the size does as well without a change to the script.
- `turn` turns it about its middle by so many degrees, clockwise.

## The game's own parts

| | |
| --- | --- |
| `hide_piece(name)` | this part is not drawn on this frame |
| `move_piece(name, dx, dy)` | it is drawn so much further right and down; what two scripts say adds up |

| name | what it is |
| --- | --- |
| `"Party"` | the panels of the party: faces, HP and SP, and what ails them |
| `"Target"` | the window of the one the action button is on, unless a menu is open over it |
| `"Cursor"` | the cursor over them, and the arrow to one out of sight |
| `"Names"` | the names over people and things |
| `"FoeBars"` | the foes' life bars |
| `"Protect"` | the marks of a Protect Break |
| `"Battle"` | the band a fight begins with |
| `"NewMail"` | the word of new mail |
| `"Gauge"` | the bracelet's gauge, below the map |
| `"Map"` | the map in the corner |
| `"Numbers"` | the numbers that fly up from a blow or a cure |
| `"Chat"` | the balloons of what the party says |
| `"Notes"` | the lines at the side, of the port and of rules |

A part that is hidden goes on all the same: the map still turns pages at its button,
a target is still chosen. The menus use the panels of the party to choose one of them,
so hide those only while `e.menu` is false.

## For the port

`AreaMode::rules_screen` fires the hook in the menu task's place, just before
`FieldUi::step_into`, with the facts the display itself is about to be drawn from
(`piney_fieldui::World`), so a point over a head is this frame's. With no rule
listening it does nothing, and the frame is the game's to the byte.

What the rules answer is a `Screen`: what is drawn over the display and under it, and
which pieces are moved or hidden. `overlay::drawn` makes it the menu layer's own
`Draw`s: a text is a `ccKanji` line, a window nine cells of `TEX_xwindo00`, an icon a
cell of `TEX_xicon00`; only a box (`Draw::Flat`) and a picture (`Draw::Picture`) are
new. They go before the frame's first send and after its last, for each send goes to
the front of the layer.

A sprite knows the piece it draws (`Spr::piece`, set in `disp` beside the HUD scale's
anchor) and gives it to each packet. `overlay::placed` moves or drops them as they are
sent, so every sprite's state goes on as in the game. The map and the flying numbers
have layers of their own: the map is moved after it is drawn (`MapState::moved`), or
drawn into a frame nobody sees.

`TexRef::Picture` is the renderer's: `Packs::find` by the name, read by the `Makers`
beside the game, no draw until it is there. Its size is the one the draw tells
(`part.of`), never the file's.
