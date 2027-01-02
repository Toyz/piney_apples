---
title: Mods, a player's own rules
status: solid
volumes: all
covers: crates/piney-mods (load, load_to_show, loaded, reload, Watch, begin, write_names, switch, switched_off, Mod, Fault, API, TEXTURES, SOUNDS, TEXT, TABLES, MODELS), mods/ (the example mods), piney_rules::Character, piney_rules::chance (Dice, of_text), piney_rules::register_all, piney_data::home::Places::mods
worklog: 658, 774, 775, 778, 779, 780, 781, 782, 791, 794, 795, 796, 797, 798, 799, 800, 801, 802, 805, 806, 807, 808, 827, 830, 840, 841, 842, 845, 846, 847, 848, 849, 850, 852, 853, 854, 857, 861, 862, 865, 866, 867, 868, 869, 880, 890, 892, 893
---

# Mods

Not the game's. A **mod** is a folder with a few text files in it that adds
**rules** to piney apples: small scripts that are told when something happens
in the game and answer with something to do. They stand beside the bundled
rules ([rules.md](rules.md)) on the launcher's Mods page, and work the same way in
every volume. A mod can also bring
**textures**, pictures drawn in place of the game's own ([textures.md](textures.md)),
**models**, made in Blender or taken from the cut scenes, in place of the game's own
([models.md](models.md)), **movements** for the game's bodies, made there too or somebody
else's ([moves.md](moves.md)),
**sounds**, recordings played in place of its music and voices
([sounds.md](sounds.md)), **texts**, the game's words in another language
([text.md](text.md)), changes to the game's **tables**, the numbers and lists it
is made of ([tables.md](tables.md)), and any scene file of the **disc** in a version of its
own, a map or an animation ([files.md](files.md)), with rules or without. And its rules can draw on
the **screen** and rearrange the game's display ([screen.md](screen.md)), and ask the
player something in **menus** of their own ([menus.md](menus.md)). The small pictures beside
mails, items and rows can be the mod's own too ([icons.md](icons.md)).

A script is written in **Lua** (a file ending in `.lua`) or in
**[Rhai](https://rhai.rs)** (`.rhai`). Both are told the same things and can
do the same things; take the one you know. The Lua is
[Luau](https://luau.org), which is Lua 5.1 with extras such as `+=`.

## A first mod

1. Open the launcher's **Mods** page and press **Open mods folder**. It is
   `piney-apples-data/mods`, beside the program.
2. Make a folder in it, `trap-saver`, with two files.

`mod.toml`:

```toml
api = 1
name = "Trap saver"
version = "1.0"
author = "you"

[[rule]]
id = "trap_saver"
name = "Trap saver"
about = "a Fortune Wire is used on a trapped chest before it is opened"
script = "traps.lua"
```

`traps.lua`:

```lua
-- The action button was pressed on something.
function operate(e)
    if e.target.what == "Object" and e.target.kind == "TrappedBox" then
        use_item(13, 0) -- a Fortune Wire, if the bag has one
    end
end
```

3. Start piney apples again. **Trap saver** is on the Mods page, and on: play.

**Begun for you.** **New mod** on the same page does the first two steps: a folder
`my-mod` with a manifest and a short script in Lua, every part of them explained, that
counts the places the player comes to. It opens the folder; change what is in it as
you like, the name and the rule's `id` first.
`piney-apples --start 1 -- --new-mod "Trap saver"` begins one with a name of its own,
`--new-rhai-mod` in its place one in Rhai.

Thirty-three more are in the repository's [mods/](../../mods) folder and, from 0.1.19 on, beside
each release as `piney-apples-mods-VERSION.zip`, to read or to copy: **Map portals** (a view gone through, a switch), **Orb keeper** (the same
in Rhai: a choice, a number, an item used), **Dungeon log** (a rule that
remembers, and writes mail), **Second wind** (what happens in a fight, and
the party healed after it) and **Small quest** (a riddle by mail, an item used in
the right place, and what is given for it: a mod of several files, whose quests are
a list in one of them), **Tougher foes** (the game's tables changed, and a rule that
reads them), **Desk card** (how far Kite has come, drawn on the desktop:
[screen.md](screen.md#on-the-desktop-and-the-title)), **Foe health** (a bar and numbers drawn over every foe), **Appraiser** (what a weapon or a
piece of armor would change, beside every list that has some:
[screen.md](screen.md#beside-a-page-of-the-games)), **How hard** (every foe and
boss stronger or weaker: [foes.md](foes.md#how-strong-it-is)), **Sharp edges** (more harm done on
both sides, and a foe hurt by its own blow: [blows.md](blows.md)), **Weary healing** (healing spells that
each leave the next one weaker, and nothing of a healing lost: [healing.md](healing.md)), **Light bags** (a limit
on the drinks, the scrolls and the equipment one carries: [carrying.md](carrying.md)), **Standing orders** (the party
told what to do as a fight begins, and to heal: [orders.md](orders.md)), **Supplies**
(a shop in PERSONAL: a mod's own menus), **Travel notes** (the areas one has been to, out of
the START button's menu on the desktop: [menus.md](menus.md#on-the-desktop)), **Last portal** (a stronger foe out of a
field's last portal, and a book where it falls), **Guardian** (a foe of its own before a dungeon's
statue, which stays shut until it falls:
[encounters.md](encounters.md#what-waits-at-the-statue)), **Randomizer** (other items in the
chests and other foes in the areas, by a seed: [below](#chance)), **Scout** (someone in Mac Anu who asks for
company and shows the way: [people.md](people.md)), **Scarecrow** (someone in the fields with a
model of their own, who asks riddles: the same page), **Pocket Haven** (Elf's Haven and the
Recorder's Save in PERSONAL: [counters.md](counters.md#the-games-own-counters)), **Peddler** (a shop and trades of a
mod's own: [counters.md](counters.md)), **Signposts** (a thing that stands in every field and
points to the dungeon: [spots.md](spots.md#something-that-stands-there)), **Lookouts** (a wooden
lookout in every field, whose stair one goes up to a chest: [the same page](spots.md#solid-by-its-shape)), **Woodcutter** (trees and rocks of a
field cut down with two buttons, for good if one likes, in Rhai:
[the same page](spots.md#what-the-game-has-standing-in-a-field)), **The White Devil** (three keywords that lead to
a place of its own, and the mail that tells of it: [areas.md](areas.md)), **Wooden
swords** (a weapon of a mod's own, with its numbers, its skill and its look:
[models.md](models.md#a-weapon-with-a-look-of-its-own)), **A word of its own** (a keyword that is on no
disc: [tables.md](tables.md#a-row-by-a-name)), **Buckler** (a round shield, a piece of armour that
is seen on whoever wears it: [the same page](models.md#armour-that-is-seen)), **Straw hats** (a model made in
Blender beside the game's: [the same page](models.md#a-hat-a-pair-of-wings)), **Good manners** (Kite
bows, by a movement made in Blender: [moves.md](moves.md)), **Other schools** (Kite moves as one of another
class, by a setting: [the same page](moves.md#sets-chosen-while-the-game-runs); or is made one, from
PERSONAL: [classes.md](classes.md)), **Backwards gate** (a file of the disc, by a patch:
[files.md](files.md)), **Town names** (the Chaos Gate's rows with the towns' own names: the game's
words changed and no script, [tables.md](tables.md)). Three the port brings itself: **Cut scene models**, which draws
six people as the cut scenes have them, **Back to Lia Fail**, a sixth town at Quarantine's
gates, built by a mod from its ground to its shops ([lia-fail.md](lia-fail.md)), and **Cheats**
([cheats.md](cheats.md)), the largest, in two languages.

## The manifest

`mod.toml` says what the mod is. A name it does not know is a fault, so a slip
of the pen is told.

| at the top | |
| --- | --- |
| `api` | `1`: what this page describes. A mod for a later one is refused |
| `name` | the mod's |
| `id` | what other mods call it: letters, digits, `-` and `_`. Its folder's name if left out |
| `needs` | the ids of the mods it does not work without, `["words-library"]`, or with the version it wants at the least, `["words-library >= 1.2"]`. It is loaded after them, and not at all without them ([mods-together.md](mods-together.md#needing-another)) |
| `after` | the ids of those it is loaded after where they are there |
| `version`, `author`, `about` | shown with its name; may be left out |

A folder `textures` beside it holds the mod's pictures
([textures.md](textures.md)), a folder `sounds` its recordings
([sounds.md](sounds.md)), a folder `text` its translations
([text.md](text.md)), a folder `tables` what it changes in the game's tables
([tables.md](tables.md)), a folder `models` models ([models.md](models.md)), a folder
`moves` movements ([moves.md](moves.md)), a folder `disc` files of the disc in the mod's
own version ([files.md](files.md)). A file `icon.png` is shown beside its name on the Mods page
([icons.md](icons.md#the-mods)). A mod has one `[[rule]]` or more, or none if it has
one of those folders, or scripts for other mods to use:

| in a `[[rule]]` | |
| --- | --- |
| `id` | its name in `settings.toml`, at the console and in saves: one word, no other rule's. Do not change it later |
| `name`, `about` | its row in the mod's own view, where the mod has several rules; a mod of one rule has the line under its own `about` |
| `script` | its file, in the mod's folder. Two rules may share one |
| `on` | `false` for a rule that is off until the player switches it on. A mod put into the mods folder is on otherwise |
| `cheat` | `true` for a rule that makes the game easier than it was made to be: the mod's own view says that it is a cheat. `false` if left out |
| `carries` | `true` if what it remembers goes on when a save is carried into the next volume |
| `offers` | the functions of its script that other mods' rules may call, `["price_of"]` ([mods-together.md](mods-together.md#calling-another)) |

A rule may have settings, each a `[[rule.setting]]` under it, with a `name` (one
word), a `label` and a line of `help` for the page, and one of these:

```toml
switch = false
number = { default = 10, from = 0, to = 100, step = 5 }
choice = [ { name = "both", label = "Both" }, { name = "fields", label = "Fields" } ]
```

A choice begins as its first. A way to play the rule differently is a setting,
not a second rule.

## The script

A script has a function for each hook its rule wants to hear, named as in the
table below. Each is called with one value, what happened (`e` here). Other
functions are its own.

**`this`** is there too:

| | |
| --- | --- |
| `this.settings.NAME` | the rule's settings: true or false, a number, or a choice's name |
| `this.game` | 1 Infection, 2 Mutation, 3 Outbreak, 4 Quarantine |
| `this.region` | `"America"` or `"Japan"` |
| `this.saved` | what the rule remembers with the player's save: anything of words, numbers, true and false, lists and tables. Nothing (`nil`, `()`) until it is set |
| `this.run` | the same for as long as the game runs: a load clears it. While it is set the rule is told of its hooks even when it has been switched off, to finish what it began |
| `this.on` | false then, else true |

**Only `this.saved` and `this.run` are kept from one call to the next.** Each call
starts the script afresh, so a variable outside a function is as the script
first sets it. That is what makes save states, the rewind and replays work with
a mod: they take what the rule remembers with them.

A script can do nothing but what is on this page. It cannot open a file, run
another program, use the network or read the computer's clock. One that never
ends, or fills the memory, is stopped. A call that fails does nothing at all, and
what the rule remembers stays as it was; why is said once, with the file and the
line, in the game's console (the key above Tab) and in the log
(`piney-apples-data/logs`).

**`print(...)`** writes a line there too, and **`warn(...)`** one that is marked as a
warning. Either takes anything: a table is written with what is in it, so
`print(e)` shows all that a hook tells. Lua takes several things at once, Rhai one.
A line ends after 2000 letters, and after 2000 lines no more are shown.

### Lua and Rhai

| | Lua | Rhai |
| --- | --- | --- |
| a hook | `function arrived(e)` ... `end` | `fn arrived(e) { ... }` |
| nothing | `nil` | `()` |
| a table | `{ n = 1 }` | `#{ n: 1 }` |
| a list | `{ 1, 2 }`, from 1 | `[1, 2]`, from 0 |
| through a list | `for i, mark in e.hidden do` | `for (mark, i) in e.hidden {` |
| a constant for all functions | `local ORB = 2` at the top | `const ORB = 2;` at the top, then `global::ORB` |
| a name a table does not have | `nil` | a fault |

In Lua `io`, `os`, `load`, `coroutine` and the like are not there; `string`,
`table`, `math`, `bit32` and `utf8` are, but for `math.random`: the port's own
`random` stands for it in both languages ([Chance](#chance)). In Rhai `eval` is not
there.

## A mod of several files

A script can be in **parts**. `lib/place.lua` in the mod's folder:

```lua
local place = {}
function place.is_field(at) return at ~= nil and at.what == "Field" end
return place
```

and in the rule's script, or in another part:

```lua
local place = require("lib/place")

function item_used(e)
    if place.is_field(e.at) then note("Outside, then.") end
end
```

A file is named from the mod's folder on, its ending left out if you like. In Rhai it
is `import "lib/place" as place;` at the top and `place::is_field(e.at)` in a
function; what a part shares are its functions and its `export const`.

**Data** goes in files of its own, `.toml`, `.json` or `.txt`: `read("foes.toml")` is
what one says as a table or a list, a `.txt` as text. It cannot be changed: what is
to be remembered goes in `this.saved`.

```toml
# foes.toml
[[foe]]
row = 12
line = "It has seen you."
```

```lua
local FOES = read("foes.toml").foe

function foe_met(e)
    for _, foe in FOES do
        if e.foe.row == foe.row and not e.foe.boss then note(foe.line) end
    end
end
```

**Another mod's** files are there too, for a mod that has it among its `needs`:
`require("@words-library/more")`, `read("@words-library/list.toml")`, by the other's
`id`. So a mod can be nothing but parts for others. To ask something of another's rule
while the game runs, see [mods-together.md](mods-together.md).

All of these files are read as the game starts (and see [Trying one out](#trying-one-out)), at most 1 MB each, 16 MB and 1000
files to a mod. A file or a folder whose name begins with a dot is left alone.

**To hand a mod to others**, pack its folder as a `.zip`. It goes into the mods folder
as it is, without being unpacked by hand; the port does that itself, into
`.unpacked` beside it, and again when the zip is replaced.

## The hooks

What `e` has at each. From `fight_began` to `story_ended` they tell of what is done
already: only what can be done anywhere does anything there, and `this.saved`
remembers it for another hook. [rules.md](rules.md) says of each hook exactly when it comes.

| hook | when | `e` |
| --- | --- | --- |
| `game_started` | a new game, or a save carried in from the volume before | `carried` |
| `settings_changed` | the rule has come on, a game has been begun or loaded with it on, or one of its settings is another than it was last told of: the place for what holds until it is taken back | `first`, false where only a setting has changed |
| `desktop_entered` | the desktop | `first`: from the title; `areas`, how many times the player has gone to an area by a Chaos Gate; `ended`, whether this volume's story is over |
| `mail_sent` | the game sent a mail | `mail`, its number; `play`, false when it comes already read |
| `mail_read` | a mail was read | `mail`; `port`, for a rule's mail `{ rule, key }` |
| `mail_replied` | a mail was answered | `mail`, `port`; `answer`, 0 or 1 |
| `place_made` | another town, field or dungeon floor is there and nothing of it has been seen yet, so what a rule puts there now has been there all along. `arrived` comes later, when the party can act | `at` (a place) |
| `arrived` | the party has come to another town, field or dungeon floor and can act | `at`, `from` (places; `from` is nothing after logging in); `hidden`, the marks the map there leaves out; `bag`, a list of `{ cat, id, count }` |
| `operate` | the action button on something, before its menu | `target`, `menu` |
| `dungeon_entered` | a room of a dungeon is set up | `key`, `field`, `floor`, `block`; `breakables`, how many; `fresh`, only on coming in from outside: `story`, `lake`, `statue`, `placed`, a list of `{ handle, thing }` |
| `statue_opened` | a room is left in which a statue was used | `key`, `statue` (`"Gott"`, `"Zeit"`, `"Spring"`), `row` |
| `room_left` | a room of a dungeon is left | `key`, `floor`, `block`; `breakables`, a list, nothing where one was broken |
| `dungeon_left` | the dungeon is left | `key`; `standing`, the things not touched |
| `field_left` | a field is left | `area`; `standing`, the things not touched |
| `fight_began` | the battle mode comes on: a foe is near | `party`, as `chord` has it; `at`, the place |
| `fight_ended` | it goes off, the foes felled or left behind; not when the party leaves the place in the middle of a fight | `party`, `at` |
| `blow_landed` | a blow has landed on somebody or missed them, or a poison has taken HP | `by`, whose it was, and `on`, whom it met, as `operate` has its target; `poison`; `amount`, nothing for a miss; `hp`, `max_hp`; `at` ([blows.md](blows.md#a-blow-that-has-landed)) |
| `skill_used` | someone in a fight begins a skill of their own, an art or a spell: not a plain blow, an item's nor a Data Drain | `by`, whose it is, and `on`, whom it is aimed at, as `operate` has its target; `skill`; `page`, as `skills_listed` has it; `heals`, whether it gives HP back; `cost`, its SP; `at` ([healing.md](healing.md#a-skill-that-is-used)) |
| `healed` | someone has been given HP or SP, by a spell, an item or a blow of their own | `by`, whose doing it was, and `on`, who got it, as `operate` has its target; `from`, `"Spell"`, `"Item"`, `"Regeneration"`, `"Drain"` or `"Element"`; `skill`, the one it was by; `pool`, `"Hp"` or `"Sp"`; `amount`; `had`, `most`; `at` ([healing.md](healing.md#somebody-has-been-healed)) |
| `member_fell` | one of the party is down | `member`, 0 for Kite; `by`, the foe whose blow it was, nothing for a poison's or an event's; `party`, `at` |
| `member_revived` | one of the party who was down is brought back | `member`, `party`, `at` |
| `foe_met` | a foe has come into a fight: an enemy, a boss, a boss's next form | `foe`, `{ boss, row, rule, who, pos }` ([foes.md](foes.md#how-it-is-told)); `at` |
| `protect_broken` | a foe's Protect has been broken | `foe`, `at` |
| `foe_drained` | a foe has been Data Drained | `foe`, `at`; `got`, the items, each `{ cat, id, count }` |
| `foe_felled` | a foe has fallen: an enemy, or a boss for good | `foe`, `at` |
| `item_got` | Kite has got an item | `item`, `{ cat, id, count }`; `from` (`"Chest"`, `"TrappedChest"`, `"Idol"`, a Gott statue, `"TimeStatue"`, `"Spring"`, `"Shop"`, `"Drop"`, `"Trade"`, `"Gift"`, `"Drain"`, `"Event"`); `at` |
| `item_used` | an item has been used, by Kite or by a party member | `member`, 0 for Kite; `item`, `{ cat, id, count }`; `on`, the target it was used on, `{ what = "Member", value }` or `{ what = "Foe", boss, row }`, nothing on a thing; `at` |
| `item_sold` | Kite has sold a shop some of an item | `item`, `{ cat, id, count }`; `price`, what a shop asks for one; `gold`, what he got; `at` |
| `item_given` | Kite has given a party member an item | `member`, `item`, `at` |
| `skill_learned` | a character has learned a skill | `member`, 0 for Kite; `skill`; `at` |
| `level_gained` | a character has gained a level | `member`, 0 for Kite; `level`, the one reached; `at` |
| `story_ended` | an event of the story is over | `event`, its number; `at` |
| `infection_moved` | Kite's infection went up or down | `from`, `to`, in per cent; `by`, `{ what = "Drain", skill }` or `"Felled"` |
| `experience_gained` | a character is about to be given experience, for one foe | `member`, 0 for Kite; `in_party`; `level`; `experience`, what they have of the 1000 to the next level; `gained`, what the game gives; `full`, what it gives one of their level who is in the party (out of it they get 60 % of that); `by`, `{ what = "Felled", level }`, the foe's level |
| `action_button` | the game reads the action button, every frame on which Kite is free to act | `pushed`, on this frame; `held`; `target`, nothing or `{ at, in_reach }`, `at` as `operate` has its `target`, or `{ what = "Foe", boss, row }`; `busy`, a blow of his still runs; `in_battle` |
| `wall_met` | a wall is in Kite's way, every frame it is | `on` (`"Town"`, `"Field"`, `"Dungeon"`); `from`, where he is, `to`, where his step would end, and `instead`, where the wall makes it end, each a list of x and y; `in_battle` |
| `item_named` | a menu is about to draw an item's name, every frame | `menu`; `item`; `greyed`; `member`, on one member's page; `worn`; `wearers`, a list of `{ member, weapon, weight, worn }`; `bag`, a list of items |
| `area_named` | a page of the Chaos Gate is about to write an area's words, every frame | `menu`, `area` |
| `reply_named` | the mailer asks for a reply and is about to write one of the two, every frame | `mail`, its number; `port`, whose it is when it is a mod's; `answer`, 0 for the upper reply and 1 for the lower; `answers`, for each of the two what the story does for it, `{ mails, friendship, ends }`: the mails that come of it, how much more the character likes Kite, whether that character's mails are over with it or with the one it brings. Nothing in them for a mod's mail |
| `skills_listed` | a page of a character's skills is up, every frame: Kite's Skills menu, or the one that asks a party member for a skill | `member`, 0 for Kite; `page` (`"Attack"`, `"Magic"`, `"Recovery"`, `"Strengthen"`, `"Weaken"`, `"Drain"`); `skills`, what it lists; `learned`, all they have; `drained`, how many Data Drains Kite has done |
| `storage_listed` | a page is up that tells what Elf's Haven keeps, or how many kinds of it, every frame | `kept`, all of it, each `{ cat, id, count }`; `room`, how many kinds the game has room for |
| `shop_listed` | a shop's Buy page is up, every frame | `shop`, `"Items"`, `"Arms"`, `"Magic"` or, for a mod's, `"Own"`; `server`, whose town it stands in; `sells`, from the top, each `{ cat, id, price }` |
| `towns_listed` | a Chaos Gate's list of the other Root Towns is up, or the gate looks whether it has any, every frame | `here`, the town it stands in; `towns`, those it goes to, from the top; `on_disc`, how many the disc has, by number: 0 Mac Anu, 1 Dun Loireag, 2 Carmina Gadelica, 3 Fort Ouph, 4 Net Slum and, on Quarantine alone, 5 Lia Fail; `ended`, whether this volume's story is over |
| `music_chosen` | Kite comes to a place, and its music is about to load | `music`, whose it is: `{ what = "Town", town, crisis }`, `{ what = "Field", kind, weather, piros }`, `{ what = "Dungeon", kind, piros }` or `{ what = "Story", value }`, a story area; `silent`, whether the disc has none |
| `grunty_fed` | a young Grunty has eaten, on a ranch of the game's or of a mod's own | `food`, 26 to 41 among the key items, and `count`; what it is by it: `level`, 0 to 3 young and 4 grown up, `grew`, whether that is more than before, and `size`, `smell`, `crooked`, `cruel`, `iq`, `pure`; grown up, its `kind`, 0 to 8, and `runs`, whether the ranch has one of them and it runs away; `ranch`, the mod's own (`rule`, `who`), or nothing; `at` (a place) |
| `flute_blown` | Kite blows the Grunty Flute where a Grunty can come | `grunties`, the kinds that can, 0 to 8; `asks`, whether this game asks the player which |
| `saddle_button` | Triangle is pushed while riding a Grunty in a field, and it is not looking for anything | `kind`, 0 to 8; `nose`, what its kind finds in the later games: `"Food"`, `"Dungeon"` or `"Portal"`; `searches`, whether this game sends it by itself |
| `item_shown` | the game is about to stop and show an item Kite gets in a window: from a chest, a statue, something broken, a food, a Data Drain or the story | `item`, `{ cat, id, count }`; `from`, as `item_got` has it; `room`, whether the bag takes it |
| `chord` | a face button is pushed while a shoulder button is held: in play, or over a row of the Items, the Skills or the CHAT menu, a member's own orders and their skills | `hold`, `"L1"`, `"R1"`, `"L2"` or `"R2"`; `press`, `"Triangle"`, `"Circle"`, `"Cross"` or `"Square"`; `on`, the row, none in play: `{ what = "Item", item, usable }`, where `item` is `{ cat, id, count }`, `{ what = "Skill", value }` or `{ what = "Order", to, order }` ([orders.md](orders.md)); `party`, Kite and those with him, each `{ id, name, leads, can_lead, hp, max_hp, sp, max_sp }`: whether the pad drives them, whether it could now, and `hp` 0 for one who is down |
| `button_held` | a shoulder button is held for more than a tap, where a chord could be made, every frame | `button`; `on` and `party`, as `chord` has them |
| `screen_drawn` | the picture is about to be shown, every frame: in The World with its display, on the desktop, on the title | `stage`, `page`, `on`, `whose`, `at`, `margin`, `scale`, `menu`, `event`, `in_battle`, `party`, `target` and `seen`: [screen.md](screen.md#what-e-has) |
| `menu_opened` | PERSONAL or OPTION comes up, also back from one of its pages, the START button's menu on the desktop or the title page, or a menu of this mod's own | `menu`, `"Personal"`, `"Options"`, `"System"` or the name of the menu, of which no other mod is told; `at`, the place, nothing outside The World |
| `menu_answered` | the player answered a menu of this mod's, or chose a row of its. No other mod is told | `menu`, its name; `value`, the row's, or nothing when they went back; `at`: [menus.md](menus.md#the-answer) |
| `area_made` | three keywords are made into an area: as the Chaos Gate shows it, and again as the party goes there | `area`, `{ server, words, field }`; `plan`, what they make: [areas.md](areas.md) |
| `foes_chosen` | a field or a floor is set up, and the foes its portals draw from are chosen | `at`, the place; `level`, the area's; `foes`, their rows of the game's table: [encounters.md](encounters.md) |
| `portal_opened` | the player comes near a portal and it begins to open, once for each | `at`; `pos`, `{ x, y, z }`; `holds`, what is in it; `left`, how many there are with it: [encounters.md](encounters.md#what-a-portal-brings-out) |
| `area_cleared` | the last portal of a field, or of a dungeon with all its floors, has opened. What came out of it is still to be fought | `at`: [encounters.md](encounters.md#what-a-portal-brings-out) |
| `spot_entered` | the player has come into the circle round a spot or a person of this mod's own. No other mod is told | `who`, its name for them; `at`: [spots.md](spots.md) |
| `spot_left` | they have left it again | `who`, `at` |
| `line_said` | someone begins to say something: a window of speech opens or goes on, or a balloon opens over a head. Not a help text, nor a window that tells of something | `speaker`, by name; `text`; `line`, what a recording of it is named after; `voiced`, whether the game has a voice for it; `balloon`: [voices.md](voices.md) |
| `signal_sent` | another rule has sent word with `signal`, at a hook that is over now. The sender itself is not told | `from`, the rule's id; `name`, `value`, as it gave them: [mods-together.md](mods-together.md#sending-word) |
| `map_drawn` | the map is about to be drawn, every frame | `map` (`"Town"`, `"Field"`, `"Dungeon"`); `hidden`, the marks it leaves out |
| `draw` | the game asks how to draw: at each new screen and in each new place, when a switch or a setting changes, and when `this.saved` or `this.run` of a rule with this hook has | `stage` (`"Title"`, `"Desktop"`, `"TopPage"`, `"Area"`); `at`, in `"Area"` the place, as `arrived` has it |

A value that may be of several kinds has its kind at `what`, unless it is only a
word:

- **A place**: `{ what = "Town", server, town }`, `{ what = "Field", area }` or
  `{ what = "Floor", area, dungeon, floor }`. An `area` is
  `{ server, words, field }`: the three keywords' numbers, and 0 for `field`
  unless it is one of the story's.
- **A mark**: `{ what = "Thing", object, row, floor, block, at }`, `"StairsUp"` or
  `"StairsDown"`. A mark's `what` is only there for a thing: ask
  `mark.what == "Thing"` in Lua, `type_of(mark) == "map"` in Rhai.
- **A thing**: `object` is `"Portal"` or `"Gimmick"`, which is all else the game puts there;
  `row` tells which; `at` is where, x and y, each read with `coord`: `coord(thing.at[1])`.
  A gimmick's row is 0 for a chest, 1 a chest with a trap, 2 to 5 and 7 to 14 something to
  break, 6 a Virus Crystal, 17 a symbol in a dungeon of the story, 18 one in a field or in the
  dungeon of a lake, 19 the warning before a boss's room, 20 a spring, 21 the swirl at a
  dungeon's entrance, 22 to 37 a food, 38 to 43 a Gott statue and 44 a Zeit statue. It is the
  same on every disc, and the names are in the game's tables ([tables.md](tables.md)):
  `game_table("battle.gimmicks.18.param.base.name")` is `"Symbol"`. One that has been used is no
  longer among those `standing`, and the things to break in a room are in `breakables` instead.
- **A target**: `{ what = "Object", kind, row, trap }`, `{ what = "Member", value }`,
  `{ what = "Npc", value }`, `{ what = "Person", rule, who }` for someone a mod has put
  there ([people.md](people.md)), `{ what = "Spot", rule, who }` for a spot, `{ what = "Foe", boss, row }` or
  `{ what = "Other", value }`. A `kind` is `"Box"`,
  `"TrappedBox"`, `"Breakable"`, `"TrappedBreakable"`, `"Symbol"`, `"VirusCrystal"`,
  `"Statue"`, `"TimeStatue"`, `"Spring"` or `"Food"`.
- **An item**: `cat` (0 to 5 weapons, 6 to 9 head, body, hands and legs, 13 tools),
  `id`, `level`, `weight`, `price`, and `adds`, what it adds: `physical` and
  `magical`, each `{ attack, defence, accuracy, evasion }`, the six `elements`
  (earth, water, fire, wood, thunder, darkness), `mind` and `body`.
- **A dungeon's key**: `{ server, words, dungeon, seed }`; another `seed` is another
  layout.

## The actions

What a script can do, and where. One done at another hook is left undone, and
the log says so.

| function | at | what it does |
| --- | --- | --- |
| `use_item(cat, id)` | `operate`, `arrived`, `chord` in play | the item used from the bag: on the target instead of opening its menu, or on Kite. Nothing happens when the bag has none or the Items menu would not use it there. At a chord as `use_skill` |
| `use_skill(n)` | `chord` in play | Kite uses this skill as from the Skills menu, which does not open: the game asks for the target. Why it cannot be used is told at the side |
| `order_party{ }` | anywhere | those with Kite, or one of them, are told what to do, as from the CHAT menu ([orders.md](orders.md)). At `chord` in play it is a use as the two above |
| `unasked()` | `chord`, beside a use | nobody is asked for the target: the one the action button is on, or the first there is |
| `taken()` | `chord`, `operate` | at `chord` the game hears nothing of the two buttons; a use does this too, and with neither both do what they do in the game. At `operate` the menu it would open stays shut: a chest or a statue that is not to be opened yet |
| the same | `operate` | the game's menu for it stays shut |
| `offer(button, text)` | `button_held` | a line that says what this face button does, up while the shoulder button is held |
| `offer_item(button, cat, id)` | `button_held` | the same with an item's icon and name, and how many the bag has; grey when it has none |
| `offer_skill(button, n)` | `button_held` | the same with a skill's name and its SP; grey when Kite could not use it now |
| `offer_order(button, order)` | `button_held` | the same with an order to the party in Kite's words; grey when it could not be given now |
| `reveal(i)` | `map_drawn` | the mark at place `i` of `e.hidden` is on the map this frame |
| `colour({ r, g, b })` | `item_named`, `area_named`, `reply_named` | the name, or the reply, in this colour; 128 is full |
| `icon(picture)` | `item_named` | this picture beside the name, one of the mod's own by its name or the game's for a category of items by its number ([icons.md](icons.md)) |
| `infection(n)` | anywhere | the infection is `n`, 0 to 100; at `infection_moved` in the place of what it was going to be |
| `experience(n)` | `experience_gained` | they are given `n` instead, 0 for none |
| `push(on)` | `action_button` | the button counts as pushed on this frame (`true`) or as not (`false`) |
| `pass()` | `wall_met` | the wall does not stop him on this frame |
| `skills(list)` | `skills_listed` | the page lists these skills instead, at most 20. Kite can use what is listed, if he has the SP; a party member says no to a skill they have not learned |
| `room(kinds)` | `storage_listed` | Elf's Haven has room for so many kinds of item, not 99. What is past 99 is kept beside the save, and can be taken out with the mod gone too |
| `sells(list)` | `shop_listed` | the shop sells these instead, each `{ cat, id, price }`, a price below 0 being the game's: to add to what it has, add to `e.sells` and hand it over. A shop still gives half the game's price for an item |
| `towns(list)` | `towns_listed` | the gate goes to these towns instead, by their numbers: to add to what it has, add to `e.towns` and hand it over. One the disc does not have is left out |
| `music(whose)` | `music_chosen` | this plays there instead, given as `e.music` is: `music({ what = "Town", town = 0, crisis = false })` is Mac Anu's. For a recording of your own, see [sounds.md](sounds.md) |
| `ask_grunty()` | `flute_blown` | the player is asked which Grunty comes, by the list the later games open |
| `call_grunty(kind)` | `flute_blown` | the Grunty of this kind comes, if it can, and nobody is asked |
| `search(what)` | `saddle_button` | the Grunty takes Kite to the nearest `"Food"`, `"Dungeon"` or `"Portal"`, or says that there is none |
| `no_window()` | `item_shown` | the item goes in without the window and play goes on. Nothing happens when `room` is false: the game asks what to throw away, or says that he has enough |
| `instead(cat, id)` | `item_shown` | this item in its place, shown and taken |
| `foes(rows)` | `foes_chosen` | the area's foes are drawn from these rows instead ([encounters.md](encounters.md)) |
| `bring(foes)` | `portal_opened` | the portal brings out these foes, eight at most, or none. Each is a row or a table with what is its own ([foes.md](foes.md)) |
| `make_foe({ .. })` | `foe_met` | the foe that has come gets another name, size, colour, HP and more ([foes.md](foes.md#a-foe-the-game-brings)) |
| `scale_foe({ .. })` | `foe_met` | the foe that has come, a boss too, has so many per cent of its HP, Protect, attack and more ([foes.md](foes.md#how-strong-it-is)) |
| `make_area({ .. })` | `area_made` | the area has this field, sky, level, dungeon and more ([areas.md](areas.md#what-can-be-made)) |
| `remove(handle)` | `dungeon_entered` | an object of `e.fresh.placed` taken away |
| `breakables(list)` | `dungeon_entered` | the room's jars and boxes, one by one: `"game"` as the game has it, `"broken"` for none, or a row |
| `draw_text{ }` | `screen_drawn` | a text in the game's letters ([what the five take](screen.md#what-can-be-drawn)) |
| `draw_box{ }` | `screen_drawn` | a box of one colour |
| `draw_window{ }` | `screen_drawn` | the frame of the game's own windows |
| `draw_icon{ }` | `screen_drawn` | the picture the menus have beside an item |
| `draw_picture{ }` | `screen_drawn` | a picture of the mod's own |
| `hide_piece(name)` | `screen_drawn` | this part of the game's display, or the page that is up, is not drawn on this frame ([their names](screen.md#the-games-own-parts)) |
| `move_piece(name, dx, dy)` | `screen_drawn` | it is drawn so much further right and down |
| `size_piece(name, percent)` | `screen_drawn` | it is drawn so much smaller or larger, in its own corner ([screen.md](screen.md#the-games-own-parts)) |
| `fade(drawn, { r, g, b })` | `draw` | what is `drawn` so (`"Opaque"`, `"Mixed"`, `"Added"`, `"Subtracted"`) fades far off into this colour, not into the fog's |
| `picture(name, how)` | `draw` | the picture `name` ([its name](textures.md#what-a-picture-is-called), as `"TEX_ctu1body"`) drawn otherwise, everywhere. `how` is a table of any of: `instead`, another picture of the same file to draw; `hue`, by how many degrees its colours turn; `saturation` and `light`, in per cent, 100 as they are; `unlike`, another picture of the same file, to change only what plainly differs from it; `hues`, a list of two degrees, to change only the colours from the first up to the second: 330 to 30 are the reds, 90 to 150 the greens |
| `model(name, instead)` | `draw` | what the game draws from its file `name` (`"ctu1body"`), as one model of a file (`"cw1hsw00+MDL_cw1hsw00"`) or as a weapon by its row (`"weapon2.77"`), or a body with a piece of armour on (`"body.12+ctu1body"`), is drawn as the shape `instead` of the mod's folder `models`, or with `false` not at all ([models.md](models.md)) |
| `wear(name, shape)` | `draw` | the shape `shape` of the mod's folder `models` is drawn beside what the game draws so called, on its bones: a hat, a pair of wings; or on whoever wears a piece of armour, by its row (`"arm.67"`, [models.md](models.md#armour-that-is-seen)). All that are asked for are ([models.md](models.md#a-hat-a-pair-of-wings)) |
| `add_row{ }` | `menu_opened` | a row below the game's own ([menus.md](menus.md#a-row-in-personal)), or below those a menu of the mod's own was asked for with |
| `menu{ }` | anywhere | a menu of the mod's own, a list or a question, whose answer comes to `menu_answered` ([menus.md](menus.md#menu)) |
| `put_foe(foe, place)` | anywhere | a foe, a row or a table with what is its own ([foes.md](foes.md)), in the field or the room the player is in. `place` is `{ x, y }`, `{ x, y, z }` or `{ ahead, aside }` ([encounters.md](encounters.md#putting-something-there)) |
| `put_chest({ item, trapped }, place)` | anywhere | a treasure box there, with this item in it |
| `put_portal({ foes }, place)` | anywhere | a closed portal there, with these foes in it |
| `put_person({ who, name, look, model, says, radius, arrives }, place)` | anywhere | someone to meet, in a town too ([people.md](people.md)) |
| `put_spot({ who, radius, name, says, model, turn, size, unseen, far, solid, shines }, place)` | anywhere | a place to come to, something to examine or a thing of the mod's own that stands there, in a town too; `solid = "Shape"` makes ground, stairs and walls of it, `shines` a lamp ([spots.md](spots.md)) |
| `walk_to(who, place)` | anywhere | someone of the mod's own goes there on foot |
| `run_to(who, place)` | anywhere | the same, running |
| `send_away(who)` | anywhere | they leave, as through the Chaos Gate; a spot is gone |
| `walkers{ }` | anywhere | the player characters who walk about this town go over ways of the mod's own, in and out by a gate of its own too, with what it gives them to trade ([walkers.md](walkers.md)); `walkers({})`: nobody does |
| `ranch{ }` | anywhere | in this town, which has none of the game's, a young Grunty walks about and can be fed until it has grown up ([ranches.md](ranches.md)) |
| `say(speaker, says)` | anywhere | someone says this, a text or a list of them, in the game's window for it |
| `shop{ }` | anywhere | the page the game's shops sell on, with goods and prices of the mod's own; what is bought comes to `menu_answered` ([counters.md](counters.md)) |
| `trade{ }` | anywhere | the game's Trade pages, each offer for up to three other items; the trade made comes to `menu_answered` ([counters.md](counters.md#trades)) |
| `open_page{ }` | anywhere | one of the pages behind the game's own counters: to sell, to keep things at Elf's Haven and take them out, to save ([counters.md](counters.md#the-games-own-counters)) |
| `deliver(key, mail)` | anywhere | a mail to the player, below |
| `list_area(n)` | anywhere | story area `n` on the Word List of its server's Chaos Gate, its three words held. Nothing happens when it is on it already or has no words on this disc |
| `mark_read(key)` | anywhere | that mail read |
| `give_item(member, cat, id, count)` | anywhere | so many of an item into a character's bag, 0 Kite's: 99 of a kind at most, nothing where the bag is full or the disc has no such item. Show it with `note_item`, if the player should see it |
| `take_item(member, cat, id, count)` | anywhere | so many out of it, or none at all where there are fewer |
| `give_gold(n)` | anywhere | Kite's gold up by `n`, or down for a number below 0 |
| `raise(member, stat, n)` | anywhere | a character's own number up by `n` for good, or down: `"max_hp"`, `"max_sp"`, `"physical_attack"`, `"physical_defence"`, `"physical_accuracy"`, `"physical_evasion"`, the same four with `magical_`, `"earth"`, `"water"`, `"fire"`, `"wood"`, `"thunder"`, `"darkness"`, `"mind"` or `"body"` |
| `give_word(n)` | anywhere | Kite has this keyword, by its number |
| `give_experience(member, n)` | anywhere | so much more experience for a character. Each thousand is a level, taken on their next frame in a field or a dungeon with all a level brings |
| `give_address(member)` | anywhere | Kite has their member address, and they can be called by the Party menu |
| `join(member)` | anywhere | they join the party, whatever the story says: in a town at once, elsewhere with the next place. Nothing happens where three are in it already. Kite has their address then |
| `part(member)` | anywhere | they leave the party |
| `unharmed(member, on)` | anywhere | this one of the party is kept at their most HP and SP, and gets up at once where a blow took more than that, until `unharmed(member, false)`. It is not in the save: ask again at `arrived` |
| `scale_harm({ by, on, percent })` | anywhere | what these do to those is so much of what the game says, until told otherwise: `by` and `on` are `"Party"`, `"Foes"`, a character's number or left out for anybody, and `by` can be `"Poison"` ([blows.md](blows.md#how-much-harm-is-done)) |
| `set_class(member, class, weapon)` | anywhere | this character is of this class from now on, in the save: `"twin_blade"`, `"blademaster"`, `"heavy_blade"`, `"heavy_axeman"`, `"long_arm"` or `"wavemaster"`, with the weapon of this row of its list, or with `nil` the best of it they carry ([classes.md](classes.md)) |
| `move_as(member, set)` | anywhere | this character moves by a set of movements of a mod's, a folder in its `moves`, until `move_as(member, nil)` or the rule is off ([moves.md](moves.md#sets-chosen-while-the-game-runs)). It is not in the save: say it at `settings_changed` |
| `scale_pace({ who, percent })` | anywhere | plain attacks of `"Party"`, `"Foes"`, a character by number or everybody are swung so much faster or slower, from 25 to 400 ([blows.md](blows.md#how-fast-it-is-swung)) |
| `harm(whom, hp)` | `blow_landed` | the one whose blow it was, `"by"`, or the one it met, `"on"`, loses so much HP, as by a blow of the other's |
| `scale_healing({ by, on, from, pool, percent })` | anywhere | healing gives so much of what the game says, until told otherwise: `by` and `on` as above, `from` and `pool` as `healed` has them, or `"Time"`, the SP that comes back by itself; each left out for any ([healing.md](healing.md#how-much-is-healed)) |
| `carry_limit({ member, cat, id, cats, together, most })` | anywhere | nobody, or this one, is given more than `most` of an item, of each item of a category or of several together, until told otherwise; what they have stays ([carrying.md](carrying.md)) |
| `harm_foes(hp)` | anywhere | every foe here loses so much HP, as by a blow of Kite's: those it fells give what they give |
| `break_protects()` | anywhere | every foe's Protect is broken for a minute, so that Data Drain takes them |
| `go_town(n)` | anywhere | the party goes to this Root Town, 0 to 4, as soon as the player could open PERSONAL |
| `go_area(a, b, c)` | anywhere | likewise to the area these three keywords, by their numbers, make on the server they are on |
| `switch_rule(id, on)` | anywhere | a rule switched on or off, the port's or a mod's, from the next frame on and as the launcher's Mods page would keep it |
| `set_rule(id, name, value)` | anywhere | a setting of a rule, likewise: `true` or `false`, a whole number, or a choice's name |
| `signal(name, value)` | anywhere | every other rule that listens is told this word at `signal_sent`, once the hook is over ([mods-together.md](mods-together.md#sending-word)) |
| `lead(id)` | anywhere | the pad drives this character of the party, 0 Kite, and Kite follows and fights on his own. Nothing happens in a town, in an event, or for one who is down or not there |
| `heal(id, hp, sp)` | anywhere | this one of the party, 0 Kite, gets so much HP and SP back, up to the most they can have, with the numbers a healing shows. Nothing happens in a town or for one who is down |
| `revive(id)` | anywhere | this one of the party, who is down, gets up as from a Resurrect. Nothing happens in a town |
| `air({ .. })` | anywhere | the fog, the sky and the light of the place are these until it is left, `air({})` the game's own ([air.md](air.md)) |
| `town_map({ .. })` | anywhere | the map of the town they are in is this picture of the mod's own with these signs, until it is left, `town_map({})` the town's own again ([town-maps.md](town-maps.md)) |
| `play_music({ place, battle })` | anywhere | recordings of the mod's own are the music of the place and of its battles until it is left, `play_music("cave")` one of them all through, `play_music({})` the game's own ([music.md](music.md)) |
| `play_sound(sound)` | anywhere | a recording of the mod's own by its name, or a sound effect of the game's by its number, is heard; as a table also how loud, where from and whether it goes on and on ([music.md](music.md#sounds)) |
| `clear_scenery(which, gone)` | anywhere | these of the game's things standing in a field, one number of `scenery` or a list of them, are gone with their walls, or with `false` back; until the field is left ([spots.md](spots.md#what-the-game-has-standing-in-a-field)) |
| `stop_sound(name)` | anywhere | the recording of this name is not heard any more |
| `show_button(button, how)` | anywhere | wherever the game shows this button of the pad, `"Cross"`, `"Circle"`, `"Square"`, `"Triangle"`, `"L1"`, `"R1"`, `"L2"` or `"R2"`, it is shown so from here on: `{ key = true }` as the key the player has for it, `{ text = "Act" }`, a picture, or `{}` for the game's own ([buttons.md](buttons.md)) |
| `note(text)` | anywhere | a line at the right of the screen, below the map, for four seconds; a long text goes on in the next, five at most. It shows in The World, on the desktop and on the title page; under a menu and in a scene of the story it waits, and the last five are kept |
| `note_icon(picture, text)` | anywhere | the same, with a picture before it, named as `icon`'s |
| `note_item(cat, id, count)` | anywhere | the same, with an item's icon and name, and how many when there is more than one |
| `note_skill(n)` | anywhere | the same, with a skill's name and its SP |
| `note_order(order)` | anywhere | the same, with an order to the party in Kite's words ([orders.md](orders.md)) |

## What a script can ask

At any hook a script can ask about the player's save, beside what `e` tells. The
answer is of the moment the function began: what this call gives or takes is done
once it is over. A menu that shows such things has its rows added at `menu_opened`,
which comes after that ([menus.md](menus.md#rows-of-the-moment)).

| function | the answer |
| --- | --- |
| `bag(member)` | what a character carries, a list of `{ cat, id, count }`, without the key items |
| `item_count(member, cat, id)` | how many of an item they carry; `cat` 15 for a key item |
| `room_for(member, cat, id)` | how many more of an item they can be given: what is left of the game's 99, or of a `carry_limit` ([carrying.md](carrying.md#whether-there-is-room)) |
| `character(member)` | `{ id, address, class, level, experience, gold, friendship, stats, worn }`: `address`, whether Kite has their member address; `class`, by the names `set_class` takes; `stats`, by the names `raise` takes; `worn`, a list of `{ cat, id }`, the weapon first. Nothing for one the disc does not have |
| `gold()` | Kite's gold |
| `play_time()` | how long the player has played, in seconds with their fractions, as the save counts it: on in every menu and scene, up to 999 hours, 59 minutes and 59 seconds. For what is to last a while, keep what it said and take that from what it says now |
| `party()` | who is in the party, by their numbers, 0 for Kite first; one who comes with the next place too |
| `rules()` | every rule there is, the port's first, a list of `{ id, name, about, cheat, on, settings, offers }`. A setting is `{ name, label, help, kind, value }`, and by its `kind`, `"Switch"`, `"Number"` with `from`, `to` and `step`, or `"Choice"` with `choices`, a list of `{ name, label }` |
| `mods()` | the mods in use by their ids, the port's own too: `{ name, version, rules }` each, `rules` a list of ids ([mods-together.md](mods-together.md#which-there-are)) |
| `offers(rule, name)` | whether that rule, by its id, is on and has a function of this name for others |
| `call_rule(rule, name, given)` | what that function answers to `given`. What it does is done with this call's own actions ([mods-together.md](mods-together.md#calling-another)) |
| `position(member)` | where one of the party stands, `{ x, y, z }`, 0 for Kite, or by their `who` a person of the mod's own; nothing for one who is not there, or before play has begun in a place |
| `place()` | where the party is, as `at` of `arrived` has it: `{ what = "Town", server, town }`, `{ what = "Field", area }` or `{ what = "Floor", area, dungeon, floor }`; nothing on the desktop, or before play has begun there |
| `entrance()` | where the dungeon of the field is that the party is in, `{ x, y, z }`; nothing elsewhere, or where there is none |
| `statue()` | the statue of the dungeon the party is in, from any of its rooms: `{ kind, floor, block, at, turn, opened }`; nothing elsewhere, or where there is none ([encounters.md](encounters.md#what-waits-at-the-statue)) |
| `scenery(at, within)` | the trees, rocks, huts and the like that the game has in the field, no further than `within` from `at`, an `{ x, y }`: a list of `{ id, kind, model, at, away }`, the nearest first; an empty one anywhere else ([spots.md](spots.md#what-the-game-has-standing-in-a-field)) |
| `has_word(n)` | whether Kite has a keyword |
| `word(text)` | a keyword's number by its words on this disc, as `word("Quiet")`; nothing when it has none such |
| `word_text(n)` | the other way round |
| `row(place)` | the number of a row that a mod's tables have added by a name, as `row("area.words.lantern")`; nothing when no mod in use has added it. It is another with other mods in use, so ask each time and keep the name ([tables.md](tables.md#a-row-by-a-name)) |
| `event_over(n)` | whether an event of the story is over, by its number ([below](#the-storys-events)) |
| `random(from, to)` | a whole number from `from` to `to`, both among them, each as likely as the others and another at each call ([below](#chance)) |
| `random_for(key, from, to)` | the one that goes with `key`, a text or a whole number: always the same for the same three ([below](#chance)) |
| `game_table(place)` | what stands at a place of the game's tables, the mods' changes in it: `game_table("battle.enemies.12.param.max_hp")` a number, `game_table("battle.item_r.0")` a table, nothing for a place there is not. `*` is every row: `game_table("battle.enemies.*.param.base")` is a list of that part of each. [tables.md](tables.md) has the places, and a row with a name is there by it; 10,000 values at once are the most |

### The story's events

They go by numbers, here and in `story_ended`:

| volume | the story | the side stories |
| --- | --- | --- |
| Infection | 1 to 31 | 50 to 62 |
| Mutation | 101 to 116 | 150 to 168 |
| Outbreak | 201 to 219 | 250 to 271 |
| Quarantine | 301 to 315 | 350 to 360 |

401 to 455 are the members' mails. Some numbers are not in use, as 5 to 9. To learn which is which,
have a rule say so as each ends, `function story_ended(e) print(e.event) end`, or begin the
game at one: `story 11` at the console, and `story` alone lists those it can begin at.

With `event_over(n)` something of a mod's can wait for its time: a row of a menu that is
grey until then, as in [classes.md](classes.md#a-class-that-has-to-be-earned).

### Chance

A script has two functions for it.

**`random(from, to)`** throws: another number at each call.

```lua
-- One fight in four begins with a blessing.
function fight_began(e)
    if random(1, 4) == 1 then
        heal(0, 50, 0)
    end
end
```

Each rule has dice of its own, and the game has others: a rule that throws changes
nothing of what the game draws, nor what another rule does. A new game, and each load,
begins with other throws. A replay, a save state and the rewind repeat them, so winding
back and doing the same again brings the same.

**`random_for(key, from, to)`** looks up: the same number for the same key each time, in
any game, on any computer and in any later version. That is what a **randomizer** wants.
With a seed in the key, all that is changed follows from the seed: nothing of it has to
be kept, and two players with one seed have the same changes.

```lua
-- A drink or a potion from a chest is another one, always the same in this game. The
-- recovery items are 0 to 23.
function item_shown(e)
    this.saved = this.saved or { seed = random(1, 9999) }
    if e.from == "Chest" and e.item.cat == 10 then
        local key = this.saved.seed .. " drink " .. e.item.id
        instead(10, random_for(key, 0, 23))
    end
end
```

Say in the key what it is for, as `drink` here: two questions with the same key and the
same range have the same answer, in two mods as well.

To put a list in another order, go through it from its end and swap each with one before
it or with itself:

```lua
for i = #list, 2, -1 do
    local j = random_for(seed .. " order " .. i, 1, i)
    list[i], list[j] = list[j], list[i]
end
```

[mods/randomizer](../../mods/randomizer) changes what is found in chests and who is met in
an area, by a seed that can be set or is thrown for each game. What else can be changed
the same way: what a shop sells (`shop_listed`), what three keywords make (`area_made`),
what a foe is (`foe_met`), which music plays (`music_chosen`).

The tables have rows the game never uses, some without a name. So the mod draws from the
game's own lists and not from all there is: `battle.enemy_lists` for the foes of its areas,
and `fieldui.item_box_list` and those like it for what its chests and statues hold, each
item there as its category times 65536 and its number.

A throw outside of a hook's function is a fault, as is a range with nothing in it.

## A mail

**A mail** is `{ title, from, text }`, and may have `photo`, the sender's
(a number below, or the name of a picture of the mod's own: [icons.md](icons.md)), `read = true` to come already read, `order` (`"last"`, `"first"`,
`{ before = n }` or `{ after = n }`, by the game's mail numbers) and up to two
`replies`, each `{ title, from, text }`. `key` is the rule's own name for it; a
mail with a key delivered before does not come twice. The text is broken into
lines for you, 34 characters each (20 on a Japanese disc, whose letters are all as
wide as a kanji); `#Y` begins yellow, `#R` red, `#G` green, `#B`
blue, `#W` ends it, and `#0` is the character's name. All rules together have
room for 137 mails in a save.

| photo | | photo | | photo | |
| ---: | --- | ---: | --- | ---: | --- |
| 0 | the player | 9 | Wiseman | 18 | nobody (as if left out) |
| 1 | Mia | 11 | Natsume | 19, 20 | Aura |
| 2 | Yasuhiko | 12 | Rachel | 22 | Lios |
| 3 | Marlo | 13 | Gardenia | 23 | CC Corporation |
| 4 | Sanjuro | 14 | Terajima Ryoko | 24 | Bandai |
| 5 | Nuke Usagimaru | 15 | BlackRose | 25 | Linda |
| 6 | Balmung | 16 | Mistral | 26 | Tartarga |
| 7 | Moonstone | 17 | Helba | | |
| 8 | Piros | | | | |

## Order, and what cannot be loaded

Mods are read in the order of their folders' names, each after those it `needs`
or goes `after`, and a mod's rules in its manifest's. At a hook the bundled rules come first, then the mods' in that
order; where two rules answer with the same action (a name's colour), the later
one holds. To change the order, rename the folder: `10-colours`, `20-more-colours`.

A mod with anything wrong in it is not loaded at all, none of its rules. The
Mods page says which and why, and so does the log: a line of the manifest, a line of
the script, a rule whose id another has already.

Each mod has one **switch** on the Mods page. Off, nothing of it is loaded,
its textures, sounds, texts, tables and files of the disc neither, from the next start of a game on; those that
need it are not loaded then either, and say so. Which are off is in the file `.off` in
the mods folder. A mod with several rules has a switch for each in its own view as well:
with all of them off the mod's shows off too, and switching it on switches them all on.

The settings of a mod that is taken away or switched off stay in `settings.toml`, and
what it remembered stays with the save, for when it comes back. Its mails stay too.

## Trying one out

`piney-game --mods DIR` reads another folder, and
`piney-apples --start 1 -- --mods DIR` does so for one start. In the game the
console (the key above Tab) lists the rules with `rules`, and `rule ID on` or
`rule ID SETTING VALUE` sets one at once, for this run; what scripts print and the
calls that fail are shown there.

**Where something is** need not be found out by standing on it: `fly` at the console opens
an eye that flies through the place by the pad and tells the numbers of whatever it looks
at, and `solids` shows its floors and walls ([eye.md](eye.md)). `piney-apples --toolset`
does both in a window with the mouse ([toolset.md](toolset.md)).

A script can be changed **while the game runs**. `mods reload` at the console reads
the mods' scripts and their data files again; `mods watch` does so by itself from
then on, within a second of a file being saved, and says so at the side of the
screen (`mods watch off` ends it).

- Only a mod whose files have changed is read, and those that need it. Its
  `[[rule]]`s are read anew as well: a rule or a setting can be added or taken out.
- Where there is a fault it is said, and the mod stays as it was until it is mended.
  The rules of a mod that had one as the game started, or was not in the folder yet,
  are there from then on.
- What the rule remembers, `this.saved` and `this.run`, stays, and so does what it has
  put into the world: a script that does something in `arrived` does it at the next
  arrival.
- Pictures, sounds, texts, tables, models and files of the disc are read only as the
  game starts. A mod switched off or taken away stays until then.

A replay (`--replay`) has the scripts as they are when it begins. A bug report's pad
log holds the rules' switches and settings, not the mods: send the mod with it.

### In an editor

A mod begun as above in Lua has the port's **names** with it, in `.names/piney.lua`:
every hook with what its `e` has, every function with what it takes and does, and
`this`. Open the mod's folder in an editor with the
[Lua language server](https://luals.github.io) (in Visual Studio Code the extension
"Lua" by sumneko). It completes them as you type, shows what this page says of each, and
marks a name that is not there. `.luarc.json` beside it is what the server is told of the
port's Lua.

- For `e`, a line over the hook says which it is: `---@param e Arrived` over
  `function arrived(e)`, the hook's name written so.
- `piney-apples --start 1 -- --mod-names FOLDER` puts the names into the folder of a mod that has none,
  or those of a later version into one that has.
- The server knows Lua and not all of Luau: `x = if a then b else c` is marked as a
  fault there and is none in the game.
- They are for the editor alone. The game leaves the folder be, as it does every name
  that begins with a dot, and a mod can be handed round without it.

## For the port

`crates/piney-mods` is one more host behind `piney_rules::Rule`. `load` reads the
folder once, before anything asks which rules there are: `piney_game::run` for a
run with a window (`--mods` for any), and the launcher before it reads the
settings. A mod's rules are registered all or none (`register_all`).

- **`view.rs`** turns any hook's view into plain values by its serde shape, with
  an enum's variant at `what`. A new hook, or a field of one, is a script's with
  nothing more to do: the hooks are listed once, in `piney_rules::hook`.
- **`actions.rs`** has a function for each `Action`; a new action without one
  does not build its test.
- **`files.rs`** has the files of a mod its scripts may use, read once as it is loaded:
  a script never touches the disk, and an answer changes only when the player has the
  mods read again. **`packed.rs`** unpacks a zip, whole or not at all, nothing outside
  its folder.
- **`names.rs`** makes the names for an editor from this page's own tables, and asks each
  hook's view what is in it (`HookKind::fields`); **`begun.rs`** begins a mod.
- **`again.rs`** reads them again: a mod whose files differ from those in use is made
  whole before its rules take the place of the old in the registry
  (`piney_rules::replace`), so a fault changes nothing. The old scripts stay in memory
  until the game ends, as every rule does.
- **`questions.rs`** has a function for each thing a script can ask, answered from a
  copy of the save made for the call, and from the tables; and by another rule, for
  `call_rule`. `random` throws the rule's dice (`piney_rules::chance::Dice`), which are in
  its `State` beside `run` and begin, at the first throw, from the rule's id and the
  frames since power-on. `random_for` is the BLAKE3 hash of its key.
- **`tables.rs`** reads the `tables` folder and puts it in use (`piney_data::edits`).
- **`moves.rs`** reads the `moves` folder; `piney_game::moves` makes the clips of it.
- **`disc.rs`** has the files of the `disc` folder, each looked over as the game reads the
  one it stands for (`piney_data::archive::Versions`), and **`patch.rs`** the patches.
- **`script.rs`** is the `Rule`: `this` made from `Cx` and `State`, the state put
  back after a call that went well.
- **`lua.rs`**, **`rhai.rs`** are the two languages behind one trait (`Compiled`).
  Another, a WASM module say, would be a third.

**Luau and not LuaJIT or Lua 5.4** (read in their sources). LuaJIT's compiled
code does not look at the hook that would stop it (`LUAJIT_ENABLE_CHECKHOOK`, off
by default), so an endless loop could not be stopped but with its compiler off.
LuaJIT and Lua 5.4 seed their string hashes at random, so `pairs` goes through a
table in another order on each run and a replay may go another way; Luau's
hash has no seed. Luau's libraries can be made read-only, so nothing hides in
them from one call to the next.

A call is held to 200,000 steps (a loop's round or a call in Lua, an operation in
Rhai), and a Lua rule to 16 MB. What a call hands over, its actions and what `this`
keeps together, is 10,000 values and 1 MB of text at most, 32 lists or tables deep
(`room.rs`); a value of Rhai's is held to as much while the script runs. Counts and
not a clock, so a slow computer stops a script where a fast one does.

A Rhai script has a thread of its own, for its stack: Rhai follows a list in a list
by calling itself, and one 10,000 deep would end the program
(`a_deep_list_is_a_fault`).

What happened is copied for the script at each call, and that is most of what a
call costs: 0.15 ms in Lua and 0.13 ms in Rhai for a map of 60 hidden marks, 0.45
and 0.35 ms for an item's name with a bag of 40 behind it (`what_a_call_costs`; a
frame of the game is 33 ms). A hook no rule that is on listens to costs nothing.

The example mods are held to the bundled rules they copy (`piney-mods`
`tests`: `map_portals_is_portals_shown`, `orb_keeper_is_the_orb_on_arrival`),
and this page to the hooks and functions there are
(`the_page_has_every_hook_and_function`).
