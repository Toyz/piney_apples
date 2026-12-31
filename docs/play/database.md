---
title: The Database and the achievements
status: solid
volumes: all
covers: the launcher's Database page (items, keywords, skills, enemies, characters, trades, recent) and its Achievements page
---

# The Database and the achievements

Two pages of the launcher: one looks up what the games know, the other what you have done.

## Database

The launcher's **Database** page looks up what the game's own tables say,
read from your build, one part at a time. Its Items list has every item
and piece of equipment with the two numbers the console's `item` command
takes (`CAT ID`), its name and price; choose one for its description, what
it does (the skill it casts, its stats, who can wear it), where it comes
from (the towns' shops, the areas' treasure lists, trades, what a new game
carries, the story events that hand it over, the Spring of Myst, and a
table of the enemies a Data Drain takes it from) and what
takes it; a weapon or piece of armour also says what the Spring of Myst
gives back for it in each weather, and on which servers and area
levels it knows it. Names in it are links to the item or skill
they name. Pick a part and a category, or just type to search by name or
`CAT ID`; **Copy** puts the console line, such as `item 10 3`, on the
clipboard for the game's console.

Its Keywords tab builds a Chaos Gate address on one of the servers that
part's gate opens (each named by its root town, Δ Mac Anu to Ω Lia Fail),
word A, word B and word C,
each chosen from its list (or a story area's, or a random one), and shows
the area it makes on a server, worked out as the game works it out: the
battle level, element, weather, the dungeon's floors, a table of the
enemies of the field and each floor, a table of what each kind of
treasure box and statue can hold where, a map of the field generated
from the words, with its spring marked, and for an area with a lake, or a lake in its field, its
Spring of Myst: the weather, what that does to a weapon and to armour, and how far up each
equipment ladder it knows on that server at that level. The console's `gate A B C` warps there as the Chaos Gate
does.

The Skills, Enemies and Characters tabs list the rest: what a skill
does and what gives or casts it; an enemy's level, HP, resistances, its
protect (and the protect defences that decide how fast it breaks), guards,
added effects, what a Data Drain of it can give and where it appears (or
that the game never places it); each
character's class, stats, growth, equipment and what they carry, trade and
want, and after the party the PCs the story's events stand somewhere, with
where each event puts them. The Trades tab lists every PC that trades, where it stands, what it
offers and how it weighs your offer, and the equipment a town may add to a
PC's trade list.

The Recent tab follows your play as it happens: where you
are (or were last) and what you did there, newest first (areas entered,
foes fought and beaten, protects broken, Data Drains, items got and from
where, gifts, level ups, saves), each a link to its row: a foe opens
Enemies, an item Items, an area Keywords with the floor you were on marked
in its tables of enemies and treasure. The game writes this to
`recent.jsonl` in its folder (the newest 2000 entries).

## Achievements

The **Achievements** page lists the port's own achievements and which of them
you have: the story's bosses and endings, and what you do in The World in any
part (chests, statues, Data Drains, gifts, levels). The game keeps them as you
play, in `achievements.json` in its folder. It says nothing on the screen when
you earn one unless you turn on **Settings**, **Achievement notices** (or
`achievement_notices on` in the console).
