-- The buckler is a row at the end of the game's list of hand armour (the folder
-- tables), which is another number on one disc than on the rest. So it is found
-- by its name, which is the mod's own.
local NAMES = { ["Oak Buckler"] = true, ["オークバックラー"] = true }
local HAND = 8

local function own()
    for n, name in game_table("battle.arm.*.name") or {} do
        if NAMES[name] then return n - 1 end
    end
end

-- One is given on the way into the next place, once for each save. His bag has
-- room for 40 kinds of things: with none left, it is for another time.
function arrived(e)
    local n = own()
    if this.saved or not n or #bag(0) >= 40 then return end
    give_item(0, HAND, n, 1)
    note_item(HAND, n, 1)
    note(game_table("battle.arm." .. n .. ".str")[2])
    this.saved = true
end

-- The game shows no armour. A piece goes by its place in the tables, `arm.67`,
-- and what is asked for by that is drawn on whoever has it on, Kite or another.
function draw()
    local n = own()
    if n then wear("arm." .. n, "buckler") end
end
