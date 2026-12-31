---
title: A mod's own display
status: solid
volumes: all
covers: piney_rules::screen (Drawing, Figure, Align, Picture, Part, Piece, Screen), piney_rules::hook (ScreenDrawn, Seen, Protect, Page, Row), the actions Show, HidePiece and MovePiece, piney_mods::drawing (draw_text, draw_box, draw_window, draw_icon, draw_picture), piney_fieldui::overlay, AreaMode::rules_screen, Session::rules_screen, piney_fieldui::menus::under, piney_render::TexRef::Picture, piney_world::map::MapState::moved, mods/appraiser, mods/foe-health, mods/desk-card
worklog: 808, 846, 850, 866, 889
---

# A mod's own display

Not the game's. A [mod](mods.md) can draw on the screen, in The World, on the desktop
and on the title, and it can move or leave out the parts of the display the game draws
in The World: a foe's HP in numbers, a clock of a quest, a map further down, no panels
at all for a picture. A page of the game's says what its cursor is on, so that a script
can write beside it.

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

`screen_drawn` comes for every frame: 30 a second in The World, 60 on the desktop and the
title. **What a script draws is there for that one frame**, so it is drawn again at the
next, and what is no longer drawn is gone. Nothing has to be taken away.

[mods/foe-health](../../mods/foe-health) is a whole one: a bar with a picture of its
own and numbers over every foe, in the place of the game's bars.

## On the desktop and the title

`screen_drawn` is told there too, and `stage` says where the game is. `menu` is always true
there, so a script that returns at `e.menu`, as the one above does, has nothing to do with
them. One that is meant for them asks for the stage:

```lua
-- A crest of the mod's own in a corner of the title.
function screen_drawn(e)
    if e.stage == "Title" and not e.event then
        draw_picture({ picture = "my_crest", x = 16, y = 16, w = 64, h = 64 })
    end
end
```

What is drawn there lies over the whole picture, a page and its windows too; only a fade
goes over it. There is no display to move or hide, and `behind` puts a thing under the rest
of the scripts' drawings only.

[mods/desk-card](../../mods/desk-card) draws how far Kite has come on the desktop.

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
| `stage` | where the game is: `"Area"` in The World, `"Desktop"`, `"TopPage"` for The World's title page, where one logs in, and `"Title"` |
| `page` | what is open on the desktop, `"Mailer"`, `"News"`, `"Accessory"`, `"Audio"` or `"Data"`, on the title page `"Board"`, and on both `"System"` for the menu of the START button and a mod's own menus; in The World [one of these](#beside-a-page-of-the-games). Nothing when none is |
| `on` | in The World, what that page has its cursor on, where it is an item, a skill or an order to the party: a row as `chord` has it ([mods.md](mods.md#the-hooks)). It stays while the page asks how many |
| `whose` | in The World, whose page it is, by the character's number, where it is one character's: Items, Skills, Equipment, Status, a member's orders |
| `at` | the place, as `arrived` has it. Nothing outside The World |
| `margin` | how far the picture goes on past each side, 0 on a 4:3 screen |
| `scale` | how large the player has the game's display (**HUD size**), in per cent |
| `menu` | a menu, a window or a question of the game's is up. Always true outside The World |
| `event` | a scene of the story has the screen, or a movie. On the desktop also what it begins with, and the window of someone who speaks; on the title all that comes before its menu |
| `in_battle` | |
| `party` | Kite and those with him, each `{ id, name, leads, can_lead, hp, max_hp, sp, max_sp }` |
| `target` | the one the action button is on, as those in `seen`, or nothing |
| `seen` | everyone and everything near: the party first, then the rest from the nearest. Each `{ who, name, hp, max_hp, over, distance, protect }`: `who`, [a target](mods.md#the-hooks); `over`, the point over its head where a foe's life bar stands, x and y, or nothing when it is out of sight or the game shows no life bars; `distance`, how far it is from Kite; `protect`, [a foe's Protect](#a-foes-protect), or nothing |

**A menu is drawn under what a script draws**, and so is a line someone says. Most
scripts want to return at once while `e.menu` or `e.event` holds, as above.

## A foe's Protect

Blows wear a foe's Protect down, and when nothing is left it breaks and the foe can be
Data Drained. The game shows the break alone. `protect` on one of `seen`, or on `target`, is
`{ left, most, broken }`: what is left of it and the most it has, and, once it is broken, how
many frames until it is back, from 300 down, ten seconds. `left` is 0 all that time. Then it
begins again at half of `most`, and a boss's from the second time on at a quarter.

A foe that cannot be broken, one that has been drained, a person and a box have none, and
neither has anybody until Kite has the bracelet: before that no blow wears it.

```lua
function screen_drawn(e)
    for _, foe in ipairs(e.seen) do
        if foe.protect and foe.over and foe.protect.broken > 0 then
            local seconds = math.ceil(foe.protect.broken / 30)
            draw_text({ x = foe.over[1], y = foe.over[2] - 24, text = seconds .. " s", align = "Centre" })
        end
    end
end
```

The bundled rule **Protect gauge** (`crates/piney-rules/src/bundled/protect_gauge.rs`) draws it
as a bar.

## Beside a page of the game's

```lua
-- What a potion in the bag costs in a shop, in the upper right corner.
function screen_drawn(e)
    if e.page == "Items" and e.on and e.on.what == "Item" and e.on.item.cat == 10 then
        local price = game_table("battle.item_r." .. e.on.item.id .. ".price")
        draw_text({ x = 500 + e.margin, y = 100, text = price .. " GP", align = "Right" })
    end
end
```

`page` is there from the moment the page is until it goes. In The World it is one of:

| | |
| --- | --- |
| PERSONAL and what it leads to | `"Personal"`, `"Items"`, `"KeyItems"`, `"Discard"` (the bag's page to throw things away), `"Skills"`, `"Equipment"`, `"Details"` (one piece by itself, from any page that lists it), `"Status"`, `"Party"`, `"Leave"` (Gate Out, Log Out), `"Options"` |
| CHAT | `"Chat"`, a member's orders and their skills too |
| a use | `"Target"` (whom it is for), `"DataDrain"` |
| people | `"Talk"` (someone's list, or a town's), `"Trade"`, `"Gift"` |
| the counters | `"Merchant"` (the list of any of them), `"Buy"`, `"Sell"`, `"Deposit"`, `"Withdraw"`, `"Save"`, `"Ranch"`, `"ItemList"` (the Event NPC's) |
| the Chaos Gate | `"Gate"` |
| what stands about | `"Found"` (a chest, a statue, and what comes out of them or of a Data Drain), `"Object"` (anything else opened, broken or read), `"Spring"`, `"Grunty"` |
| a mod's own | `"Own"` |

[mods/appraiser](../../mods/appraiser) draws what a weapon or a piece of armor would change
against the one worn, beside every list that has some.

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
| `size_piece(name, percent)` | it is drawn so large, from 25 to 300 per cent of what the player has set, and stays at its corner or its edge of the screen. For `"Party"`, `"Target"`, `"Battle"`, `"NewMail"`, `"Gauge"` and `"Map"`; the others are over what they are of, or a window written for its size |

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
| `"Page"` | the menu that is up: its list or its page, and the window of a target it asks for |
| `"Message"` | the window at the foot of the screen: a page's help, a question, what someone says |

A part that is hidden goes on all the same: the map still turns pages at its button,
a target is still chosen, a page that cannot be seen still hears the pad. The menus use the
panels of the party to choose one of them, so hide those only while `e.menu` is false.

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

What a page has its cursor on is noted where it writes the help for it: every list of items
or skills has the name and the three lines of the one under the cursor put into the window
at the foot, each frame, by `menus::under`, and that is the row (`MenuCtrl::pointed`). It
is told while the page neither comes nor goes. A chord hears of it on four pages only
(`MenuCtrl::row`).

Outside The World there is no field display to draw with. `Session::rules_screen` fires the
hook once the stage's frame is made, and `overlay::Paper` draws what the rules want with the
menu's window, its icons and the volume's fonts, which it reads at the first drawing. It
goes into the frame before the last commands that cover the whole picture with one colour:
those are the fades.

`TexRef::Picture` is the renderer's: `Packs::find` by the name, read by the `Makers`
beside the game, no draw until it is there. Its size is the one the draw tells
(`part.of`), never the file's.
