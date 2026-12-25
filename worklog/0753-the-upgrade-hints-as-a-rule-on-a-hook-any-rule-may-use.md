---
number: 753
title: The upgrade hints as a rule, on a hook any rule may use
date: 2026-12-25
area: ui, engine
files: crates/piney-rules/src/hook.rs, crates/piney-rules/src/action.rs, crates/piney-rules/src/bundled/upgrade_hints.rs, crates/piney-fieldui/src/names.rs, crates/piney-render/src/frame.rs
supersedes: 752
started: 2026-12-25T00:09:57-07:00
took: 42m
---

# 753. The upgrade hints as a rule, on a hook any rule may use

The upgrade indicator of [[752]] is a rule now, `upgrade_hints`, on the launcher's Rules page beside the other four and off by default. The setting it was, with its flag through the menus' context, is gone. What the engine keeps is a hook any rule may use, `ItemNamed`: a list of the field's menus says which item's name it is about to draw, and a rule may answer with a colour.

## What the hook says, and what it does not

Its first two shapes were wrong in the same way. One was a switch, `Look::UpgradeHints`, with the comparison left in the menus; the other answered `Better` or `Worse` and let the menus pick the colours. Either serves one rule and no other. The hook that stayed gives plain facts: the menu's number, the item with its level, weight and price, whether the list greys it, whose page it is, what each member who might wear it may wear and has on, and the bag. The answer is a colour, `Colour([r, g, b])`. Which piece is better, and that better is green, is said in the rule alone ([[crates/piney-rules/src/bundled/upgrade_hints.rs]]).

It is asked in every list that names an item, not only where the first rule needs it: Items, Key Items, Discard, the full bag, a member's items, Status, Equipment, Buy, Sell, Elf's Haven, Trade, the Spring of Myst and the Item List. With no rule listening nothing is gathered and the names are the game's.

The `Draw` hook's one action had the same fault. `Look::GlowsFade` named the rule it was made for; it is `Look::Fog { drawn, colour }` now, the fog's colour for what goes onto the picture opaque, mixed, added or subtracted, and the rule `glows_fade` answers black for what is added.

## Equipment does have a level

[[752]] looked for one in the rows' numbers and found the weight at +0x38, which is right: no number of `ccEquipParam` holds a level. The text does. Every description opens with it, "Lv. 7: Weapon for Twin Blade.", in full-width digits on the Japanese discs, so the guides' level 23 bracelet is the game's own. All 4,469 pieces on the six discs the port plays name one, and in about 166,000 pairs of one category the dearer piece never has the lower level: the price order of [[752]] was a good guess at it. The rule goes by the level, then the price, then the row, since pieces of one level still differ in price.

## Green over grey

Equipment is always grey on the Items page, where it cannot be used, and the list wrote its grey after the indicator's green, so the green never showed there. A colour given for a greyed name is now brought down to the grey's brightness with its hue kept: the menus' green (72, 128, 72) becomes (49, 88, 49) over (72, 72, 72). That is the port's doing for any rule, not this one's. Colour 23, the lesser's, is orange (128, 80, 16).

## Held by

`the_upgrade_hints_colour_names_alone` draws the pages with the rule off and on and finds only names' colours changed; `every_piece_of_equipment_names_its_level` reads the levels of every disc built; `a_colour_over_grey_is_as_dark_as_the_grey`; the rule's own four tests; `a_fogged_glow_adds_the_fog_it_is_given` in the renderer. With no rule on, the menus' harnesses against the game's own code pass on all six discs.

**Still unknown:** nothing.
