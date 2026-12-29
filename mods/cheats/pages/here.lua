-- In a field or a dungeon: foes felled, and things put before the player.
local page = {}

local say = require("say")

local BY = 10
local AHEAD = { ahead = 500 }

-- Every foe the disc has, the lowest level first.
local function foes_there_are()
    local list = {}
    for i, base in game_table("battle.enemies.*.param.base") do
        -- A row of level 0 is only what a family of them is made from.
        if base.name and base.level > 0 then
            table.insert(list, { row = i - 1, name = base.name, level = base.level })
        end
    end
    table.sort(list, function(a, b)
        return a.level < b.level or a.level == b.level and a.row < b.row
    end)
    return list
end

function page.title(about)
    return about[1] and "Foes" or "Before Kite"
end

function page.rows(path, about, at)
    if at and at.what == "Town" then
        return {}
    end
    local rows = {}
    if about[1] then
        local from = tonumber(about[1])
        for _, foe in foes_there_are() do
            if foe.level >= from and foe.level < from + BY then
                table.insert(rows, { text = foe.name, right = "Lv " .. foe.level, value = { foe = foe.row } })
            end
        end
        return rows
    end
    rows = {
        { text = "Fell every foe", value = { fell = true }, help = "For the experience and the drops of a fight." },
        { text = "Break every Protect", value = { protect = true }, help = "For a minute, so that Data Drain takes them." },
        { text = "A treasure box", value = { chest = false }, help = "Before Kite." },
        { text = "A trapped box", value = { chest = true }, help = "Before Kite." },
        { text = "A portal", value = { portal = true }, help = "Before Kite, with foes of this area." },
    }
    local last
    for _, foe in foes_there_are() do
        local from = foe.level - foe.level % BY
        if from ~= last then
            local levels = say("Lv %d to %d", from, from + BY - 1)
            table.insert(rows, { text = "A foe", right = levels, value = path .. "/" .. from, help = "Before Kite." })
            last = from
        end
    end
    return rows
end

-- What is seen in play leaves the menus.
function page.done(what)
    if what.fell then
        harm_foes(9999)
    elseif what.protect then
        break_protects()
    elseif what.chest ~= nil then
        put_chest({ trapped = what.chest }, AHEAD)
    elseif what.portal then
        put_portal({}, AHEAD)
    else
        put_foe(what.foe, AHEAD)
    end
    return true
end

return page
