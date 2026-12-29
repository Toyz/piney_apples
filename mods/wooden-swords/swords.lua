-- The pair is a row at the end of the game's list of twin blades (the folder
-- tables), which is another number on each disc. Its skill, Splinter Waltz, is
-- the same row on all of them, and nothing else has it: so the pair is found.
local SPLINTER = 304

local function own()
    for n, skills in game_table("battle.weapon1.*.skill_id") or {} do
        if skills[1] == SPLINTER then return n - 1 end
    end
end

-- One is given on the way into the next place, once for each save. His bag has
-- room for 40 kinds of things: with none left, it is for another time.
function arrived(e)
    local n = own()
    if this.saved or not n or #bag(0) >= 40 then return end
    give_item(0, 0, n, 1)
    note_item(0, n, 1)
    note(game_table("battle.weapon1." .. n .. ".str")[2])
    this.saved = true
end

-- A blade is one model of a file. Whoever holds it, it goes by its place in the
-- tables too, `weapon1.82`, and what is said of that is for this pair alone.
local function wooden(name, file, left, right)
    model(name .. "+MDL_" .. file .. "l", left)
    model(name .. "+MDL_" .. file .. "r", right)
end

function draw()
    local n = own()
    if n then
        local name = "weapon1." .. n
        wooden(name, game_table("battle." .. name .. ".ccsname"), "left", "right")
    end
    if not this.settings.every_pair then return end
    -- Twin blades are of two sorts, swords and knives that stand off the fist,
    -- nine kinds of each and some in seven looks: cwdhsw00 to cwdhsw08 and
    -- cwdhkn00 to cwdhkn08, cwdhsw00_1 and so on. One that is not on a disc is
    -- nothing to it.
    for kind = 0, 8 do
        for _, look in { "", "_1", "_2", "_3", "_4", "_5", "_6" } do
            local sword, knife = "cwdhsw0" .. kind .. look, "cwdhkn0" .. kind .. look
            wooden(sword, sword, "left", "right")
            wooden(knife, knife, "knife", "knife")
        end
    end
end
