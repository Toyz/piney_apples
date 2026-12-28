---
title: People of a mod's own
status: solid
volumes: all
covers: piney_rules::put (Person, Errand, Met), piney_rules::menu (Speech), the actions Put of a person and Send, piney_rules::Book (take_puts, take_sent, people), piney_mods::placing (person, walk, run, send_away), piney_mods::menus (say), piney_world::world::people, World::put_person, World::rules_people, AreaMode::meet, mods/scout
worklog: 813, 819, 831, 851
---

# People of a mod's own

Not the game's. A [mod](mods.md) can put someone in a town, a field or a dungeon: with
the looks of one of the people of the Root Towns or of the story, or with a model made in
Blender that nobody else has, and a name of their own.
The player speaks to them as to anyone, and they say what the mod has them say, ask
something, sell or trade, walk off or leave.

## Someone to meet

```lua
function arrived(e)
    if e.at.what == "Town" and e.at.town == 0 then
        put_person({
            who = "scout",
            name = "Fenn",
            look = 41,
            says = { "Nice day for it.", "The gate is behind you." },
        }, { ahead = 300, aside = 150 })
    end
end
```

`put_person(person, place)` may be called at any hook. They appear on the next frame of
play, looking at Kite. A place is `{ x, y }`, `{ x, y, z }` or `{ ahead, aside }`, as for a chest
([encounters.md](encounters.md#putting-something-there)).

| field | when left out |
| --- | --- |
| `who` | what the mod calls them. Another person of the same `who` takes the place of the one who is there |
| `name` | none. What the player sees over them |
| `look` | whose looks they have: a row of the game's table of the people in the towns, or one of the party's, below |
| `model` | none. A shape of the mod's own that they have on the bones of that look, [below](#a-model-of-their-own) |
| `says` | nothing. What they say when they are spoken to: a text, or a list of them |
| `radius` | `0`, none. The mod is told as Kite comes within so much of them, wherever they go, and as he leaves: `spot_entered` and `spot_left` ([spots.md](spots.md)) |
| `arrives` | `false`: they are there at once. `true`: they come as through the Chaos Gate, fading in, from Mutation on in its rings of light |

They are gone when the player leaves the town, the field or the dungeon's room: put them
there again at `arrived`. They go through the Chaos Gate's light by themselves when their
rule is switched off.

**Looks.** Rows 30 to 99 of `battle.npcs` are the player characters who walk about in the
towns, with what they carry on them. 0 to 29 are those who stand there: shopkeepers,
breeders, Elf's Haven, the recorder. These rows are the same on every disc.

`{ member = 15 }` is one of the party's looks, with the weapon they have by now: 0 Kite, 1 Mia,
2 Orca, 3 Marlo, 4 Sanjuro, 5 Nuke Usagimaru, 6 Balmung, 7 Moonstone, 8 Piros, 9 Wiseman,
10 Elk, 11 Natsume, 12 Rachel, 13 Gardenia, 14 Terajima Ryoko, 15 BlackRose, 16 Mistral,
17 Helba, and from America's Mutation and Japan's Vol. 4 on 18 Tsukasa, 19 Subaru and 20 Sora.
These are the numbers the party goes by everywhere. They need not have joined. The real one
may stand beside them: that is for the mod to see to.

Aura is rows 136 and 137, and on every disc but Japan's Vol. 1 the cast of .hack//SIGN is
rows 159 to 167.

`game_table("battle.npcs.*.param.base.name")` lists their names.

## A model of their own

```lua
put_person({ who = "straw", name = "Old Straw", look = 35, model = "scarecrow" }, { ahead = 500 })
```

`model` is a shape out of a mod's folder `models` by its name, here `models/scarecrow.glb`:
[models.md](models.md#one-made-in-blender) says how one is made. It is on them alone. The
others who have the look of row 35 keep it, and so does the one of the party whose looks
they borrow.

How they stand and walk is the look's, and so is what they carry. So choose a look
that moves as they should, and put the shape on its bones: the file of a look is
`game_table("battle.npcs.35.entry.file_list.name")`, here `CTWIT.CCS`, and `--export-models`
has written it out as `ctwit.glb`. Rows 35, 75 and 89, who are of that file, go about with
empty hands, and so do those who stand in the towns.

Until the shape is read, a moment after they come, and with **Models of mods** off in the
settings, they have the look.

[mods/scarecrow](../../mods/scarecrow) is one: a scarecrow in the fields who asks riddles.

## When they are spoken to

With nothing else in the mod they say what is in `says`, a window after the other. They
stop and turn to Kite for it, and the world goes on, as with the game's own.

For more, `operate` is told of the action button on them: `e.target` is
`{ what = "Person", rule, who }`, with the rule they are of and its name for them. What
the script asks for there comes in the place of `says`:

- `say(speaker, says)` has them say something else.
- `menu{ }` with `speaker` and `says` has them speak first and then ask
  ([menus.md](menus.md#menu)). The answer comes to `menu_answered`.
- `shop{ }` and `trade{ }` have them sell and trade ([counters.md](counters.md)).

```lua
function operate(e)
    if e.target.what == "Person" and e.target.who == "scout" then
        menu({ name = "way", speaker = "Fenn", says = "Lost?", rows = { "Yes", "No" } })
    end
end
```

`say` is for any hook and needs nobody there: a voice in a dungeon, a line after a fight.
It comes up as a menu does, as soon as the player could open PERSONAL, and nothing is
told once it has been read.

`taken()` at `operate` keeps the game's own menu shut, on whoever the button is: a
merchant or a townsman can say something of the mod's instead.

**What is said** is broken into lines between words and, three lines each, into windows.
`\n` begins a new line, `#Y` to `#W` colour a word and `#0` is the character's name, as in
[a mail](mods.md#a-mail). At most 64 texts at once.

## Sending them about

| function | |
| --- | --- |
| `walk_to(who, place)` | they walk there in a straight line. Nothing is in their way: choose a way that is free |
| `run_to(who, place)` | the same, running |
| `send_away(who)` | they leave, as through the Chaos Gate, and are gone |

`position("scout")` is where they are, `{ x, y, z }`, and nothing where they are not; for the
party it takes a number ([mods.md](mods.md#what-a-script-can-ask)). So a script can see
that they have come somewhere. Spoken to on their way they
stop, and go on only when they are sent again.

[mods/scout](../../mods/scout) is a whole one: someone who asks for company in Mac Anu,
shows the way to a chest in the next field, and goes.

## For the port

A person is a `ccRtownPC` as an event places one (`Origin::Event`), in a wrapper that
knows its rule (`piney_world::world::people::Person`), and does what an event has its
people do: `evActNum` -2 walks, -1 runs, 2 stands, 3 arrives, 5 leaves. They are on the
place's list of NPCs, in a dungeon too, with ids from 0x4000 on, past every row of
`npcTbl`, and are not counted among the ten townspeople the game shows at most. A
merchant's body has no steps and slides along in its clip at rest. The game's own rows of
the story's characters (128 to 135, 168 to 174) have one clip for all three too, since no
event has them walk; their files hold the steps, and the port plays those. A member's looks
are a row made for them: `charTbl`'s file and size, `nut2`, `wal0` and `run0`, and the weapon
of `spcParam`.

They are in save states, with all that is on that list. In a save of the game they are
not: to load one is to arrive, and `arrived` puts them there again.

A rule of the port's own does the same with `Action::Put` of a `What::Person`,
`Action::Send` and `Action::Menu` with a `Speech` ([rules.md](rules.md)).
