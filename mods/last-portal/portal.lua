-- The foe of the highest level up to `most`: its row in the game's table.
local function strongest(most)
    local found, best, row = nil, 0, 0
    local foe = game_table("battle.enemies.0.param.base")
    while foe do
        if foe.level > best and foe.level <= most then
            found, best = row, foe.level
        end
        row += 1
        foe = game_table("battle.enemies." .. row .. ".param.base")
    end
    return found
end

-- A field is being set up. this.run is kept while the game runs, and nothing
-- of it is saved.
function foes_chosen(e)
    this.run = { level = e.level }
end

-- A portal begins to open. e.left counts the closed ones, this one too, and
-- e.holds is "Chance" where the story has nothing in it.
function portal_opened(e)
    if e.left > 1 or e.holds ~= "Chance" or not e.at or e.at.what ~= "Field" then
        return
    end
    local foe = strongest(this.run.level + this.settings.stronger)
    if foe then
        bring({ foe })
        this.run = { level = this.run.level, foe = foe, pos = e.pos }
        note("Something else is in this one.")
    end
end

-- One of the books, by the field's three words, which are numbers here.
function foe_felled(e)
    if this.run and this.run.foe == e.foe.row and e.at and e.at.what == "Field" then
        local words = e.at.area.words
        put_chest({ item = { 12, (words[1] + words[2] + words[3]) % 8 } }, this.run.pos)
        this.run = { level = this.run.level }
    end
end
