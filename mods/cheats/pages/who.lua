-- Levels and the numbers behind them, for one of the party.
local page = {}

local names = require("names")
local say = require("say")

local LEVELS = { 1, 10, 99 }
-- What `raise` calls them, and by how much at a time.
local STATS = {
    { "Max HP", "max_hp", 100 },
    { "Max SP", "max_sp", 50 },
    { "Physical attack", "physical_attack", 10 },
    { "Physical defence", "physical_defence", 10 },
    { "Physical accuracy", "physical_accuracy", 10 },
    { "Physical evasion", "physical_evasion", 10 },
    { "Magical attack", "magical_attack", 10 },
    { "Magical defence", "magical_defence", 10 },
    { "Magical accuracy", "magical_accuracy", 10 },
    { "Magical evasion", "magical_evasion", 10 },
}

function page.title(about)
    local name = about[1] and names.of(tonumber(about[1]))
    -- A title has room for Latin letters and digits only.
    return name and string.match(name, "^[%w ]+$") or "Characters"
end

function page.rows(path, about)
    local rows = {}
    if not about[1] then
        for _, id in party() do
            table.insert(rows, { text = names.of(id), right = "Lv " .. character(id).level, value = path .. "/" .. id })
        end
        return rows
    end
    local c = character(tonumber(about[1]))
    for _, n in LEVELS do
        table.insert(rows, { text = "Levels", right = "+" .. n, value = { levels = n },
            help = say("Level %d now. They come in a field or a dungeon, one after the other.", c.level) })
    end
    for _, stat in STATS do
        table.insert(rows, { text = stat[1], right = "+" .. stat[3], value = { stat = stat[2], by = stat[3] },
            help = say("%d now.", c.stats[stat[2]]) })
    end
    return rows
end

function page.done(what, about)
    local id = tonumber(about[1])
    if what.levels then
        give_experience(id, 1000 * what.levels)
    else
        raise(id, what.stat, what.by)
    end
end

return page
