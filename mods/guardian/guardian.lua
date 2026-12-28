-- How far before the statue it stands, and how far to each side the chests lie.
local BEFORE, BESIDE = 900, 500

-- The foe of the highest level up to `most`: its row in the game's table, and
-- the row itself.
local function strongest(most)
    local row, best = nil, 0
    for i, foe in game_table("battle.enemies.*.param.base") do
        if foe.level > best and foe.level <= most then
            row, best = i - 1, foe.level
        end
    end
    return row, row and game_table("battle.enemies." .. row .. ".param")
end

-- The place so far before a statue and so far to its left. With a turn of 0 it
-- looks along -y, with one of 90 along x.
local function by(it, before, left)
    local turn = math.rad(it.turn)
    local x, y = math.sin(turn), -math.cos(turn)
    return { x = math.round(it.at.x + before * x - left * y), y = math.round(it.at.y + before * y + left * x) }
end

-- this.run is kept while the game runs, and nothing of it is saved.
function foes_chosen(e)
    this.run = this.run or {}
    this.run.level = e.level
end

-- A room is being set up. e.fresh is there on coming in from outside, and says
-- what kind of dungeon it is: the story's own stay as they are.
function dungeon_entered(e)
    local run = this.run or {}
    this.run = run
    if e.fresh then
        run.guarded = not e.fresh.story and e.fresh.statue == "Gott"
    end
    -- What a mod has put in a room is gone when it is left, so this is done
    -- again when the player comes back without having won.
    local it = statue()
    if not run.guarded or not it or it.opened or it.floor ~= e.floor or it.block ~= e.block then
        return
    end
    local row, foe = strongest((run.level or 1) + this.settings.stronger)
    if row then
        put_foe({
            row = row,
            who = "stone",
            name = "Stone " .. foe.base.name,
            size = 160,
            colour = { 120, 120, 130 },
            hp = foe.max_hp * 3,
        }, by(it, BEFORE, 0))
    end
end

-- The action button on something, before its menu opens.
function operate(e)
    if this.run and this.run.guarded and e.target.what == "Object" and e.target.kind == "Statue" then
        note("It is guarded.")
        taken()
    end
end

-- Two chests with what the game has in this dungeon's, one at each side.
function foe_felled(e)
    if e.foe.rule == "guardian" and e.foe.who == "stone" then
        this.run.guarded = false
        local it = statue()
        put_chest({}, by(it, 0, BESIDE))
        put_chest({}, by(it, 0, -BESIDE))
        note("The statue can be opened.")
    end
end
