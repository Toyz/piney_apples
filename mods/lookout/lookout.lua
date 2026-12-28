-- How high the deck of models/lookout.glb is: 2.4 m, and a metre is 100 here.
local DECK = 240

-- this.saved is the fields whose chest has been there: one a field, for good.
local seen = this.saved or {}

local function field(place)
    return place and place.what == "Field" and table.concat(place.area.words, " ")
end

function arrived(e)
    if not field(e.at) then
        return
    end
    put_spot({
        who = "lookout",
        model = "lookout",
        -- One walks on what it is made of: up its stair, onto its deck, and
        -- against its rails.
        solid = "Shape",
        radius = 700,
        -- Its stair is its front, and that looks to who comes. It stands on
        -- the ground there, whether that is higher or lower than Kite's.
    }, { ahead = 1200, aside = 400 })
end

function spot_entered(e)
    local here = field(e.at)
    if e.who ~= "lookout" or not here or seen[here] then
        return
    end
    seen[here] = true
    this.saved = seen
    -- Where it is says how high it is, too.
    local at = position("lookout")
    put_chest({}, { x = at.x, y = at.y, z = at.z + DECK })
end
