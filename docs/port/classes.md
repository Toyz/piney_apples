---
title: Another class
status: solid
volumes: all
covers: piney_rules Action::SetClass, piney_rules Character::class, piney_data::save::Class, piney_rules::Book (take_classes), piney_fieldui::class (change, Refused), AreaMode::rules_classes, piney_world Weapon::models, mods/other-schools class.lua
worklog: 882
---

# Another class

Not the game's, where everybody is for good what they were made. A [mod](mods.md) can make Kite, or
anyone else, one of another class while the game runs:

```lua
function menu_answered(e)
    if e.menu == "class" then
        set_class(0, "heavy_blade", nil)
    end
end
```

`set_class(member, class, weapon)` is for a character by their number, 0 for Kite, whether they are in
the party or not. The classes are `"twin_blade"`, `"blademaster"`, `"heavy_blade"`, `"heavy_axeman"`,
`"long_arm"` and `"wavemaster"`, and `character(member).class` says which one somebody is.

## What goes with it

| | |
| --- | --- |
| the weapon | theirs goes into their bag. In their hands is `weapon`, a row of the class's list (`weapon1` to `weapon6` in [tables.md](tables.md#what-is-where)): the one in the bag, or a new one where they have none. With `nil` it is the best of the class they carry, else the first of the list, a plain one |
| armor | what is too heavy for the class goes into the bag, for the best they carry that is not, or the plainest there is. A Heavy Blade, a Blademaster and a Heavy Axeman wear all, a Twin Blade and a Long Arm nothing of the heaviest, a Wavemaster the lightest alone |
| skills and arts | those of what they have on, as with any change of equipment |
| their numbers | their own stay, and what a level brings: that is each character's and not the class's |
| the pages | Status has the class's name, Equipment lists its weapons, and a merchant shows what they can wear |

**It is in the save**, as what they wear is. With the mod gone they stay what they are, and so they do
in the next volume. A mod that changes somebody should be able to change them back.

It is done as soon as the player could open PERSONAL, where the game has equipment changed: not in a
scene of the story nor under a menu. A class they are of already changes nothing, but for a `weapon`
that is named. **Where the bag has no room** for all they would take off, nothing at all is changed,
and the log says so: look first, a weapon and four pieces of armor take five places at most.

## How they move, and how they look

Neither goes by the class. Kite with a sword swings it as he swings his blades, unless a rule has him
move otherwise ([moves.md](moves.md#sets-chosen-while-the-game-runs)), and he is dressed as ever unless
one gives him another body ([models.md](models.md#a-look-for-every-class)). These two are not in the
save: say them at `settings_changed`.

`mods/other-schools` does it with a row in PERSONAL, **Class**: he is made one of any, moves as they do,
and has the weapon back that he had as one before.

## A class that has to be earned

A part of the story can open a class: `event_over(n)` says whether it is over
([mods.md](mods.md#the-storys-events)), and a row that is `grey` cannot be chosen.

```lua
-- The event each waits for. A class that is not here is open from the start.
local WAITS = { heavy_blade = 11, long_arm = 14 }
local NAMES = { heavy_blade = "Heavy Blade", blademaster = "Blademaster", long_arm = "Long Arm" }
local ORDER = { "blademaster", "heavy_blade", "long_arm" }

function menu_opened(e)
    if e.menu == "Personal" then
        add_row({ text = "Class", help = "What Kite has learned to be." })
    end
end

function menu_answered(e)
    if e.menu == "Personal" then
        local rows = {}
        for i, class in ORDER do
            local shut = WAITS[class] ~= nil and not event_over(WAITS[class])
            rows[i] = { text = NAMES[class], value = class, grey = shut }
        end
        menu({ name = "class", title = "Class", rows = rows })
    elseif e.value then
        set_class(0, e.value, nil)
    end
end

-- Told once, as it opens.
function story_ended(e)
    for _, class in ORDER do
        if WAITS[class] == e.event then
            note("Kite can be a " .. NAMES[class] .. " now.")
        end
    end
end
```

These are Infection's events: in the next volume the numbers are others. Give each class one
of every volume's, or keep in `this.saved` what has been opened, with `carries = true` in the
rule's manifest so that it goes on with a save carried over.

## For the port

- The class is `ccSpcParam.job`, a short at +0xd8 of a character's record. The game writes it once, with
  the record, and reads it for the weapon's table, the weight of armour (`job_weapon`), the hands a
  weapon hangs on, its trails, how often an art is counted to hit in the AI's guess and what the AI
  makes of a Wavemaster. Which movement an art has is the skill's own type.
- `piney_fieldui::class::change` does the save's side on a copy, which is taken when all of it has
  found a place: `drop_skills` for the old weapon by the old class, then `ccChangeEquipment` as the
  Equipment page has it. A slot is never left empty, for of an empty one the game reads the row before
  the table. The dearest piece is the best: no dearer one of a kind names a lower level
  (`every_piece_of_equipment_names_its_level`).
- `World::change_equip` hangs the weapon as after the Equipment page. Two things the game had no need
  of: what the weapon before had in the other hand goes (`Body::equip_weapon`), and the trails are made
  anew, whose columns go by the class (`Arms::equip`).
- `Book::take_classes` has the last word of a character alone, taken by `AreaMode::rules_classes`.

`he_is_of_each_class_and_himself_again` goes through all six on every disc and holds the skills to be
those of what he has on; `with_a_full_bag_he_stays_what_he_is` has nothing changed by halves.
`he_fights_as_one_of_each_class` plays it: on every disc his swings reach the foe as each, an art of the
weapon's is done and reaches it too, by the game's own dice whether it lands, and he is what he was made in
the next place too. `the_examples_row_makes_him_one` does it by the row in PERSONAL, and looks which run he
goes by.
