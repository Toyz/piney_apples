-- The first list.
local page = {}

local say = require("say")

local GOLD = { 1000, 10000, 100000, 1000000 }
local INFECTION = { 0, 50, 99 }

function page.title()
    return "Cheats"
end

function page.rows(path)
    local god = this.saved ~= nil and this.saved.god == true
    local rows = {
        { text = "God mode", right = god and "On" or "Off", value = { god = true },
            help = "The party is kept at full HP and SP." },
        { text = "Heal the party", value = { heal = true }, help = "Whoever is down gets up, and all are well." },
        { text = "Items", value = path .. "/items", help = "Any item there is, for anyone in the party." },
        { text = "Characters", value = path .. "/who", help = "Levels, and the numbers behind them." },
        { text = "Party", value = path .. "/party", help = "Who is in it, whatever the story says." },
        { text = "Keywords", value = path .. "/words", help = "The words of the Chaos Gate." },
        { text = "Foes, boxes, portals", value = path .. "/here", help = "Foes felled, or put before Kite." },
        { text = "Go somewhere", value = path .. "/go", help = "To a town, or to any three keywords." },
        { text = "Other cheats", value = path .. "/rules", help = "Those that are rules of their own." },
    }
    for _, n in GOLD do
        table.insert(rows, { text = "Gold", right = "+" .. n, value = { gold = n }, help = say("Kite has %d GP.", gold()) })
    end
    for _, n in INFECTION do
        table.insert(rows, { text = "Infection", right = n .. " %", value = { infection = n }, help = "What it is from now on." })
    end
    return rows
end

function page.done(what)
    if what.god then
        this.saved = this.saved or {}
        this.saved.god = not this.saved.god
        for _, id in party() do
            unharmed(id, this.saved.god)
        end
    elseif what.heal then
        for _, id in party() do
            revive(id)
            heal(id, 9999, 9999)
        end
    elseif what.gold then
        give_gold(what.gold)
    elseif what.infection then
        infection(what.infection)
    end
end

return page
