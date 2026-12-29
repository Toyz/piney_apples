---
title: A mod's own menus
status: solid
volumes: all
covers: piney_rules::menu (Menu, Row, Asked, Added, List), piney_rules::hook (MenuOpened, MenuAnswered), the actions Menu and AddRow, piney_rules::Book (take_menu, take_list, rows, answer), piney_mods::menus (menu, add_row), piney_fieldui::menus::own, piney_fieldui::desk, piney_desktop::event::dtmenu::own, AreaMode::rules_menu, HostState::rules_menus, mods/supplies, mods/travel-notes
worklog: 809, 819, 847
---

# A mod's own menus

Not the game's. A [mod](mods.md) can ask the player something: a list opens in the
game's window with the game's cursor and sounds, the world stands still under it,
and the answer comes back to the script. It can put rows of its own in PERSONAL, in
OPTION and in the START button's menu on the desktop, so that the player finds what it
does.

## A question

```lua
-- Each time a spring is opened: is it worth a coin?
function operate(e)
    if e.target.kind == "Spring" then
        menu({ name = "coin", text = "Throw a coin into the water?", rows = { "Yes", "No" } })
    end
end

function menu_answered(e)
    if e.menu == "coin" and e.value == "Yes" then
        give_gold(-1)
        note("The water glitters.")
    end
end
```

`menu{ }` may be called at any hook. The menu comes up as soon as the player could
open PERSONAL, or on the desktop and the title page of The World the START button's menu:
not in a scene of the story and not over another menu. Until then it waits, and up to
eight can wait. One of the same `name` takes the place of the one that waits.

## `menu{ }`

One table:

| field | when left out |
| --- | --- |
| `name` | what the answer calls it |
| `title` | none. On the window's frame, in capital letters: letters, digits and spaces are all it has |
| `speaker` | none. The name over what is said first |
| `says` | nothing. What someone says before the list comes: a text, or a list of them ([people.md](people.md#when-they-are-spoken-to)) |
| `text` | nothing. In the window at the foot of the screen, three lines of about 38 letters, 19 on a Japanese disc, broken between words or where there is a `\n` |
| `rows` | none: what is said and the text alone, until the player pushes OK |
| `select` | the first row. The `value` of the row the cursor begins on |

For goods and prices in place of rows there are `shop{ }` and `trade{ }`, the game's own
pages for it: [counters.md](counters.md). These two wait for The World, wherever they are
asked for.

A row is a text, or a table where it is more:

| field | when left out |
| --- | --- |
| `text` | |
| `right` | nothing. What stands at the window's right edge: a price, a count |
| `help` | the menu's `text`. What the window at the foot of the screen says while the cursor is on the row |
| `icon` | none. The picture the menus have beside an item of this category, by its number, or one of the mod's own by its name ([icons.md](icons.md)) |
| `grey` | `false`. Drawn grey, and OK on it only buzzes |
| `value` | its `text`. What the answer has: any plain value, a number, a text or a table |

Ten rows are in the window at once and longer lists scroll, up to 256 rows. The
window is as wide as its widest row, and at most as wide as the one at the foot of the
screen; a longer text is cut. That is some 50 letters, and 29 on a Japanese disc, whose
letters are all of one width.

## The answer

`menu_answered` is told **to the mod that asked** and to no other: `menu`, the name;
`value`, the chosen row's, or nothing when the player went back; and `at`, the place, or
nothing outside The World.

A `menu{ }` called there opens in place of the one that was up, so a list can lead to
another, or come back after something was bought with the cursor where it was
(`select = e.value`). With none called the menu closes.

## Rows of the moment

What an answer gives, takes or switches is done once `menu_answered` is over, so a list
made there still says what was. `menu_opened` is told of a mod's own menus too, by name,
as each comes up: by then it is done. Ask for the menu without its rows, and add them
there.

```lua
function menu_answered(e)
    if e.menu == "drinks" and e.value then
        give_item(0, 10, e.value, 1)
        menu({ name = "drinks", title = "Drinks", select = e.value })
    end
end

function menu_opened(e)
    if e.menu == "drinks" then
        for id = 0, 4 do
            local name = game_table("battle.item_r." .. id .. ".name")
            add_row({ text = name, right = tostring(item_count(0, 10, id)), value = id })
        end
    end
end
```

## A row in PERSONAL

```lua
function menu_opened(e)
    if e.menu == "Personal" and e.at.what ~= "Town" then
        add_row({ text = "Supplies", help = "Buy from afar, for half as much again." })
    end
end

function menu_answered(e)
    if e.menu == "Personal" then
        menu({ name = "shelf", title = "Supplies", rows = shelf() })
    end
end
```

`menu_opened` comes each time PERSONAL or OPTION does, also on the way back from one
of its pages: `menu`, `"Personal"` or `"Options"`, and `at`, the place. `add_row{ }` puts
a row below the game's. It takes a row's table, all of it. The answer comes to
`menu_answered` with the list's name as `menu`. A menu it opens goes back to the list
when the player does, as the game's pages do; with none opened, the list closes.

[mods/supplies](../../mods/supplies) is a whole one.

## On the desktop

The same goes for the menu of the START button, on the desktop and on the title page of
The World: its name is `"System"`, and `at` is nothing there.

```lua
function menu_opened(e)
    if e.menu == "System" then
        add_row({ text = "Travel notes", help = "The areas you have been to." })
    end
end
```

The game's list has no more rows than fit, so with the mods' it shows ten and scrolls,
and it is as wide as the widest. The help stands in a window at the foot of the screen;
the game's own rows have none there. A menu that a row opens goes back to the list when the
player does, and one asked for at `desktop_entered` comes up as soon as the desktop has
begun.

[mods/travel-notes](../../mods/travel-notes) keeps the areas the player has been to
and has them listed there.

## For the port

A menu of a mod's own is menu 100 or 101 of `ccMenuCtrl`, past the game's 92:
`piney_fieldui::menus::own` handles and draws both. One that follows another has the
other number, so that the first fades out before it comes. No list of the game's is
touched by it. The rows in PERSONAL and OPTION lengthen that list until it next comes up.
What waits, what is up and where its cursor is are in the save states.

The desktop's program and the title page's have no such menus, only `ccDtMenu`. There
these are drawn and handled by the same code, on a `ccMenuCtrl` of the port's own
(`piney_fieldui::desk::Desk`) that runs beside the page at The World's 30 a second, and
is made when it is first needed. `ccDtMenu` is in a menu 14 meanwhile, one past its own,
in which the page rests as it does under the START button's list.

A rule of the port's own does the same with `Action::Menu` and `Action::AddRow`
([rules.md](rules.md)).
