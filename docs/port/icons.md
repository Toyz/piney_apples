---
title: Icons of a mod's own
status: solid
volumes: all
covers: piney_rules::menu::Icon, the actions Icon and Note::Pictured, piney_rules::MailText::picture, piney_fieldui::icon, piney_fieldui::names::Shown, piney_desktop::draw::anm::draw_model_with, piney_render::Canvas::dress (a picture laid whole on a mesh), piney_mods::Mod::icon, mods/small-quest
worklog: 826
---

# Icons of a mod's own

Not the game's. A [mod](mods.md) can have its own pictures where the game shows a small
one: the sender's beside a mail, one before an item's name, one before a row of its menu
or a line at the side of the screen. They are pictures of its `textures` folder
([textures.md](textures.md)), PNG of any size, asked for by their names. And the mod
itself can have one on the launcher's Rules page.

| where | how | its shape |
| --- | --- | --- |
| the sender of a mail | `photo = "NAME"` in [`deliver`](mods.md#a-mail) | 60 x 64 |
| an item, on every page that shows an icon beside its name | `icon("NAME")` at `item_named` | 14 x 16 |
| a row of a menu of its own, or its row in PERSONAL or OPTION | `icon = "NAME"` in the row ([menus.md](menus.md#menu)) | 14 x 16 |
| a line at the side of the screen | `note_icon("NAME", text)` | 14 x 16 |
| the mod, beside its name on the Rules page | a file `icon.png` beside its `mod.toml` | square |

Draw them larger than that and keep the shape: four times the size, 240 x 256 for a
sender or 56 x 64 for an item, is sharp on a large screen. A name is good for all
mods together, so give yours one that nobody else will think of: `small-quest-stranger`,
not `man`.

## The sender of a mail

```lua
function desktop_entered(e)
    deliver("hello", {
        title = "Have we met?",
        from = "???",
        photo = "small-quest-stranger",
        text = "I have seen you at the gate.",
    })
end
```

The whole picture goes where the photo has its place in the mailer, and comes and goes
with it. The photo of an answer is always the player's, as in the game.

A mail stays in the save when its mod goes, and its picture does not: the game's photo
"NO PICTURE" is shown then, and while **Textures of mods** is off.

[mods/small-quest](../../mods/small-quest) has a sender of its own, and an icon.

## An item

```lua
-- Every rare blade has a mark of its own.
function item_named(e)
    if e.item.cat <= 5 and e.item.level >= 30 then
        icon("my-mod-rare-blade")
    end
end
```

`item_named` comes for each name a page lists, so what the picture stands for is the
script's to say: one item, a kind, whatever Kite carries two of. An item that the mod has
[added to a table](tables.md) has its own picture everywhere so: the bag, the shops, Elf's
Haven, a trade, Status and Equipment. Key items and the Spring of Myst list
names without icons, and stay so.

The picture keeps its colours when a rule gives the name another, and is darker where the
page greys the name.

## One of the game's

A number in place of a name is the game's icon for that category of item: `icon(12)`,
`icon = 12`, `note_icon(12, "...")`. 0 to 5 are the weapons, 6 to 9 what is worn, 10 to 14
the other items and 15 the key items.

## The mod's

`icon.png` is a PNG of at most 512 x 512 and 1 MB. The launcher shows it 40 across. One
it cannot take is left out and named in the log; the mod is loaded all the same.

## For the port

An icon is `piney_rules::menu::Icon`, `Item(category)` or `Picture(name)`. A page asks
`Names::shown` for the colour and the icon of each name, and `Shown::beside` puts the icon
where the page has its own. The sender's is drawn on the photo's own model
(`CMP_xddphot19`, a mail's `photo` where the name is one no mod has): the renderer lays
the picture whole on the mesh, whose texture has it in 60 of 64 columns, or draws the
model as it is.
