---
title: Players walking a mod's own ways
status: solid
volumes: all
covers: piney_rules::walkers (Walkers, Stop, Does, Sells), piney_battle::rules::restock (put_town_pick, can_be_traded), the action Walkers, piney_rules::Book (take_walkers), piney_mods::walkers, piney_world::town::ways (Ways, laid), NaviMap::own_route, TownPcs (ways, gate_near), World::rules_walkers
worklog: 859
---

# Players walking a mod's own ways

Not the game's. The player characters who walk about a Root Town go from mark to mark
over a map of the town that is in the game's program. A [mod](mods.md) can lay ways of its
own in its place: through a town it has built onto, through one that has none, or by the
stall of someone it has put there. Those who walk them are the game's, with all they do:
they greet Kite, talk and trade when they are spoken to, go round what is in their way.

## Laying the ways

```lua
function arrived(e)
    if e.at.what == "Town" and e.at.town == 0 then
        walkers({
            count = 8,
            places = {
                gate = { x = 0, y = -1000, does = "gate" },
                corner = { x = 0, y = -2200, does = "pass" },
                bench = { x = -700, y = -2200 },
                stall = { x = 700, y = -2200, shop = "items", looks = { x = 900, y = -2200 } },
            },
            ways = { { "gate", "corner", "stall" }, { "corner", "bench" } },
        })
    end
end
```

`walkers(t)` may be called at any hook, in a town. On the next frame of play the game's own
walkers are gone and these are on their ways, until the town is left. Another call takes
the place of the one before, and `walkers({})` has nobody walk.

| field | when left out |
| --- | --- |
| `count` | `16`, the most. How many walk; the game has 16 too |
| `who` | the game draws, as it does for its own: rows of its table of the people in the towns, 30 to 79 and from Mutation on some more, as `look` of a person ([people.md](people.md)). No row twice |
| `places` | none. The places by names of the mod's own, up to 120 |
| `ways` | none. Lists of those names, each a way from place to place in straight lines, gone both ways |
| `offers` | the game's pick. Things they have to trade, below |

Of the walkers each has up to four places it goes between, drawn when they are asked for,
always by the shortest way there is. A place no way leads to is nobody's.

| of a place | when left out |
| --- | --- |
| `x`, `y`, `z` | where it is; `z` only where one floor is over another |
| `does` | `"turn"`: they come there and go on to somewhere else. `"pass"`: a corner, only gone through. `"gate"`: they leave the town there, fading out as through the Chaos Gate, and some time later they come in again. `"talk"`: three stand round it, some 200 from it, and talk; a town has one |
| `shop` | none. They look at it for a moment, and speak of such a shop when they are spoken to on the way from there: `"weapons"`, `"magic"`, `"items"`, `"storage"` or `"records"` |
| `looks` | which way the shop is from there, `{ x, y }`; goes with `shop` |

**What they trade.** Each offers up to 15 things of a list of their own, the same all game
long, and last on the page a piece of gear: each time the player comes to a town the game
draws anew for about half of them, near what Kite himself has on and within what that
server allows, on the last some Lv. 75 to 93. `offers` is a list of items as in a trade ([counters.md](counters.md)),
`{ cat, id }` or `{ cat, id, count }`, of which each of them has one there instead. So a
town far on in the game can be full of players who carry the best of it. They want for it
what they would for any other: things worth as much. It is theirs until it is traded or
the game draws again. What the disc does not have, and key items, are passed over. Rows 66
to 79, who have three fixed trades, keep those.

Nobody in a town has a level: the game's table has a field for it, and 0 in it.

Where a mod's ways have a gate, every second walker goes there, and those who are out of
Kite's sight come back into the town by a gate that is within 4,400 of him, one after the
other. Without one they are there again as the game's own are: at the first of their
places, when Kite comes within that distance of it. No more than ten are seen at once on
the game's ways, and about as many on these.

Lay the ways over ground that is free and has a floor. They keep to its height; a wall
holds up those who are near Kite, and the others go through it.

## For the port

The game's own walkers are `ccRtownPC` ([town02.md](../engine/town02.md)), 16 slots with
four marks each (`markPosTbl`) over a map of marks and main lines (`ccNavi`). A rule's ways
(`Action::Walkers`) are the same three tables made anew, `piney_world::town::ways::Ways`:
the marks by slot, the marks that are gates, the shops. `TownPcs::ways` holds them beside
the game's, and only a PC with a slot reads them: one an event has placed, or a SEARCH
PC, keeps to the game's map and stays when the walkers go.

`NaviMap::own_route` finds the way: the nearest mark to each end, and the shortest over
the links between. The game's `RouteSearch` cannot, as it knows only its own towns' main
lines. All else is the game's code on other numbers, down to `gateVisit`, the act in which
one leaves by the gate. It is on all eight discs and never seen there: it begins at mark 44
of Mac Anu, which no slot has among its four.

They are in save states with the town. In a save of the game they are not: to load one is
to arrive, and `arrived` lays the ways again.
