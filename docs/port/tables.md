---
title: The game's numbers and lists in your own version
status: solid
volumes: all
covers: piney_data::edits (Edit, Said, Node, Names, names, name_of, numbered, use_edits, made_like), piney_data::save (Rows, Moved), the question row of piney_mods, mods/lantern-word, piney_data::store (seen, Reader::under, Reader::part, Reader::variant, Reader::kind, Reader::fixed), the store mark fixed of piney-derive, piney_gen::shown (fixed), piney_mods::tables (Tables, use_tables), piney_mods::Mod::tables, piney_battle::Tables (skill_like, enemy_like, heals), piney_effect Spell::look, the question game_table of piney_mods, piney_game::extra::tables (--export-tables), mods/tougher-foes
worklog: 807, 822, 837, 848, 857, 867, 869, 878
---

# The game's numbers and lists in your own version

Not the game's. What an item costs, how much HP a foe has, what a level brings, what a
shop sells, which foes an area has, which keywords there are: the game reads all of
it from tables on its disc, and a [mod](mods.md) can say otherwise. It says only
what differs, in text files; the disc is not touched, and with the mod off the game
is the game.

## A first one

1. Get the game's own to look at:

   ```
   piney-apples --start 1 -- --export-tables my-tables
   ```

   writes those of every part you have built, a folder for each disc
   (`infection`, `mutation`, `outbreak`, `quarantine`, and `infection-jp` and so on for
   Japan's) with 31 files in it, and ends;
   `piney-game --iso infection.iso --export-tables my-tables` does one disc's. A file
   that is there already is left as it is.
2. Make a folder in the mods folder, `cheap-drinks`, with a `mod.toml`:

   ```toml
   api = 1
   name = "Cheap drinks"
   version = "1.0"
   author = "you"
   ```

3. Make a folder `tables` in it and in that a file with any name that ends in
   `.toml`:

   ```toml
   [battle.item_r.0] # Health Drink
   price = 10
   ```

4. Start the game again. Every shop of every part asks 10 GP.

**What you hand on is what you changed, and no more.** The export is the game's: it is
there to look things up in and to copy a heading and a line from. A mod that carries
the whole of it hands on what is not yours, and puts one disc's numbers on
the others too.

## How a value is named

By its **place**: the table's name, then the fields and rows down to it, with dots
between them. The heading says as much of the place as you like and the line the rest;
these three are the same:

```toml
[battle.item_r.0]
price = 10
```

```toml
[battle]
item_r.0.price = 10
```

```toml
battle.item_r.0.price = 10
```

A list's rows are counted from 0. What a line may say:

| in the export | yours |
| --- | --- |
| `price = 100` | a whole number, as large as its place holds (the log says from where to where); or `"150%"` of what the game has, or `"+20"` or `"-20"` on it, which stop at that |
| `trigger_range = 500.0` | a number with a fraction or without, or the same three |
| `boss = true` | `true` or `false` |
| `name = "Goblin"` | a text, in letters the game can write; for a translation see [text.md](text.md) |
| `rotate = "HalfPi"` | one of a few names. The log lists them when yours is none of them |
| `words = [1, 2, 3]` | the whole list, which then has the rows you give it and no more |
| `# mate: nothing here` | nothing: where the game has no value none can be put |

**Every row** of a list is `all`, and a row's own line goes before it:

```toml
[battle.enemies.all.param]
max_hp = "150%"

[battle.enemies.12.param]
max_hp = 40
```

**A longer list.** A row past the last is added, if the numbers go on without a
gap. It is like the last row in all it does not say, or like the one it names with
`like`:

```toml
[battle.item_r.24] # the list ends at 23
like = 0
name = "Cold Drink"
price = 150
```

A few lists the port takes as so many rows and no other number, `exp_calc` say or the
colours of a flashing panel: their rows can be changed and the log says that the list
keeps its length.

An item or a piece of equipment added so goes into the bag, is sold, used and worn like
any other, once something gives it: a shop's list, a foe's `item`, a script's `give_item`.
The Item List of the later parts, which gathers what one has seen, is of the game's own and does not
have it.

The game finds things by their row, so what is added at the end leaves the others
where they are; a list given whole, or shorter, moves them.

### A row by a name

The list may end at 23 on one disc and at 22 on another, and another mod may want row 24
as well. So a new row can have **a name** in the place of the number:

```toml
[battle.item_r.cold-drink]
like = 0
name = "Cold Drink"
price = 150

[battle.skills.gan-ember]
like = 193
name = "Gan Ember"
```

Letters, digits, `-` and `_`, no digits alone and not `all`. Such rows follow on the game's own
and on those added by a number, one after the other in the order of their names, those of
every mod in use together. Two mods with the same name in the same list speak of the same row: a
mod can change what another has added, and a name like `cold-drink` is better as
`mymod-cold-drink` if it is to be nobody else's.

Where the game wants a row's number, **its place in quotes stands for it**, with `item ` before it
where an item has its category with it, on a shop's shelf and in a foe's `item`:

```toml
[battle.enemies.130]
skill.mag0 = "battle.skills.gan-ember"
param.item.0 = "item battle.item_r.cold-drink"
```

That goes for the game's own rows too, `"battle.skills.193"`. A script asks
`row("battle.item_r.cold-drink")`, each time it wants it: with another mod beside it the
number is another. `game_table("battle.item_r.cold-drink.price")` works as it is.

**A save remembers the names.** Whatever has moved is put right as the save is loaded: in the
bags, in Elf's Haven, worn and learned, in trades, the keywords and the key items, the areas
gone to last. With the mod gone the item stays where it is without a name and does nothing;
with it back it is what it was.

**A keyword of your own** is a row of `area.words`:

```toml
[area.words.lantern]
text = "Lantern-Lit"
slot = 1  # 0, 1, 2: the first, the second or the third word of an address
group = 1 # 1 to 4: which of the lists of its place it is in
pri = 910 # where two of the three words say the same thing, the higher has it
attrs = { field_type = 255, dungeon_size = 0, weather = 255, ground = 255, object = 255, area_level = 255, enemy_ofs = 255, item_ofs = 6, circle_ofs = 2 }
```

`attrs` is what it makes of an area, 255 for what it leaves alone and 0 for the size
([area-words.md](../engine/area-words.md)). Its `id` needs no line: it is given its own, as a new row
is in any list where every row has one. `give_word(row("area.words.lantern"))` puts it on Kite's list;
[`area_made`](areas.md) can make the area another altogether. What an address with it leads to is the
same area for everybody, whatever other mods they have.

A save has room for 480 keywords and 320 kinds of key item, those of the game with them; the log says
so when there are more. The example **A word of its own**
([mods/lantern-word](../../mods/lantern-word)) is a keyword and the mail that brings it.

**A foe, a skill, a weapon of your own** are rows too:

```toml
[battle.skills.304] # the list ends at 303
like = 193          # Gan Don
name = "Gan Ember"
atk = 90
cost = 12
kind = 49426        # as the export has it for a fire spell, Vak Don say
attribute = { soil = 0, fire = 10 }

[battle.enemies.303] # the list ends at 302
like = 130           # a Goblin
param.base.name = "Elder Goblin"
param.max_hp = 400
skill.mag0 = 304

[battle.weapon1.82]  # Infection's list ends at 81
like = 0             # Amateur Blades
name = "Ember Blades"
skill_id = [304, 150, -1]
```

The game knows many foes and skills by their number: how a spell looks, what a potion
does, which goblin runs for Goblin Tag. For an added row it goes by the one the row is
`like`, so choose that one for what it does and say the rest:

| | its own | from the row it is like |
| --- | --- | --- |
| a foe | name, level, numbers, spoils, sight and pace, blows and spells | its kind, how it moves and fights, what a Data Drain makes of it; felled, it counts as one of those |
| a skill | name, help, cost, range, power, the element of its blow | what it does (a heal, a cure, a condition), how it looks and sounds, what is said of it |
| equipment | name, help, numbers, price, its three skills, its model: one of the disc's (`ccsname`) or [one of your own](models.md#a-weapon-with-a-look-of-its-own); armour is [seen](models.md#armour-that-is-seen) if you give it a model | nothing |

What equipment brings is in tenths: `p_atk = 30` is the 3 that Status shows for it. In
`elm.battle_ability` it is the blows and spells (`p_hit` is the accuracy of a blow, `m_eva`
the evasion of a spell), in `elm.attribute` the elements, `soil` being Earth and `wind` Wood.

A heal like 150 to 155 gives back its `atk` in HP if that is more than 0; the game's own
have 0 there and give what their help says. The party uses such skills as it would use
those they are like.

Many rows have spells and no gesture to cast them with, and never do. A foe added with a
spell casts it with its blow then.

A foe comes by itself once an area's list has its row, `battle.enemy_lists`; or a script
puts it ([foes.md](foes.md)).

**For one disc alone** put the file in a folder of its name, `tables/quarantine/foes.toml`.
It goes before what the mod says for all of them. The Japanese discs are discs of their
own, `quarantine-jp`. For **all of one region** the folder is `tables/america` or
`tables/japan`, as in the example **Town names** ([mods/town-names](../../mods/town-names)),
nothing but tables: the Chaos Gate lists the Root Towns by their names. Rows are not the same everywhere: row 30 of a list may be another
thing on another disc, or not there, and a list may end sooner (`item_r` ends at 23, on
Japan's Infection at 22). Look it up in each export you mean it for.

Where two mods name the same place the later one holds
([the order](mods.md#order-and-what-cannot-be-loaded)).

## What is where

Every file of the export is one table. The ones a mod is likely to want:

| table | what it has |
| --- | --- |
| `battle` | skills, items, equipment, foes, bosses, levels; below |
| `area` | the keywords (`words`) and what each does to an area, what they make together |
| `dungeon`, `field` | how a dungeon's rooms and a field's ground are put together |
| `world` | the towns, what stands in the fields, the story's places |
| `combat` | how fights move: ranges, times, the bosses' patterns, the Grunties |
| `effect` | the spells' and the hits' effects |
| `newgame` | everyone's level, numbers, equipment and skills as a game begins |
| `book`, `race` | the Ryu Books and what they give, the Flag Race |
| `party_chat`, `talk`, `mail`, `toppage`, `desktop` | what people say and write, the board, the news, the wallpapers |
| `fieldui` | the shops, by server (`item_shop`, `equip_shop`, `magic_shop`); the menus and their words |
| `dtmenu`, `title`, `nameentry`, `loaddisp`, `game` | the other menus and their words |
| `sound`, `setbl`, `voice`, `stream` | which sound, music and voice goes with what |
| `fonts`, `kanji`, `staffroll`, `stfroll`, `statics`, `registry` | the letters, the credits, things standing about, the registry |

In `battle`:

| list | what | category |
| --- | --- | ---: |
| `weapon1` to `weapon6` | the weapons: Twin Blade, Blademaster, Heavy Blade, Heavy Axe, Long Arm, Wavemaster | 0 to 5 |
| `head`, `body`, `arm`, `leg` | armour | 6 to 9 |
| `item_r`, `item_d`, `item_u` | drinks and potions, scrolls, books | 10, 11, 12 |
| `item_x`, `item_t`, `item_e` | tools, things to trade, key items | 13, 14, 15 |
| `skills`, `boss_skills` | the skills, by the numbers `use_skill` and `learned` have | |
| `enemies`, `bosses` | the foes, by the row `foe_met` tells | |
| `enemy_lists` | which foes an area has, by server and kind of area | |
| `level_up` | what a level brings, by character | |
| `exp_calc` | experience for a foe, by its level less the character's, from -10 on | |
| `npcs` | the people of the towns | |

A script's `cat` is the category and its `id` the row. In a foe's `item`
and on a shop's shelf an item is one number: the category times 65,536, and the row.

**A script reads them too**: `game_table("battle.enemies.12.param.max_hp")` answers with what
stands there in play, the mods' changes in it. The example **Tougher foes**
([mods/tougher-foes](../../mods/tougher-foes)) does both.

The launcher's **Database** shows the tables as the mods that are on have made them,
and its save editor knows the items they added, from its next start on.

## What goes wrong, and what is told

A line that does not fit, a price of `"cheap"` or a foe of a row that is not there, is
left out and the rest holds; the log (`piney-apples-data/logs`) names the mod, the file,
the place and what it wants. A file that is not TOML, or names a table there is not,
is a fault of the mod, told on the Mods page.

**A number that leads somewhere has to lead somewhere.** A foe that uses skill 9000, an
area whose foe is row 5000, a model that is not on the disc: the port takes it as the
game would, and a game can end by it. Keep to rows and names that are there, on every
disc the mod is for. Change a few things at a time and look.

**What is in a save is there by its number.** An item added as row 24 goes into the bag as
row 24; with the mod gone the save loads and the item has no name and does nothing
(`items_no_table_has_do_no_harm`), and with another mod that adds a row 24 it is that one's.
[A row by a name](#a-row-by-a-name) is kept apart from the others.

## For the port

A group of tables is read once in a run, from the port data that
`piney-gen` makes of the disc, through `Load`. The reader knows where it is, a field or a row at
a time (`Reader::under`), for the texts already; `piney_data::edits` keeps the changes
as a tree with the same steps and goes down beside it. Without a change for a group
nothing is looked up. So a new table, or a field of one, can be changed with nothing
more to do, and so can an enum made by the derive.

A list whose rows are changed is gone through once to find where each begins, for a
row that is like another is read from the other's bytes (`Reader::changed_rows`).
Changes that make a table one that cannot be, a row named that a typed list does not
have, are all left out, and the log says so.

Rows with a name get their numbers when the first table with changes is read
(`edits::Edit::number`): each group with changes is gone through as the disc has it, and
what names a row becomes its number, so that the rest knows numbers alone. `edits::names` has
which is which. An area with such a word is drawn from the word's name and not from its
number (`AreaTables::seed`); kept, in the gate's records and as the area one is in, it is by
the numbers. The save's [sidecar](rules.md#the-sidecar) has the names of those the save has with the
numbers they had (`save::Rows`), and `Rows::put_right` moves everything in the save that has one. A row that is
in no table then gets a number from 0x7000 on, where no list reaches, so that no other mod's is
taken for it; what a save has a bit or a byte for by the number, the keywords and the key
items, is kept beside.

Which row each was made like is kept (`edits::made_like`), for the skills and the foes:
code that asks for one by its number asks `Tables::skill_like` or `Tables::enemy_like`
of it, code that wants its numbers takes the row. A spell in the air has both, `id` that
its pictures go by and `sid` that its blow is of.

`store::seen` gives a group by its places (`Node`), with the changes or without:
the export writes that, and a script's question is answered from it. Whole numbers of
four bytes that are a fraction's bits are exported as the fraction
and taken as one. That the export is a mod's `tables` folder and as one changes nothing
is tested on all eight discs (`an_export_is_a_mods_tables_and_changes_nothing`).

What the port has in its code and not in a table cannot be changed here: that is what
the [hooks](rules.md) are for.
