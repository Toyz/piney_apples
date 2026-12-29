-- Nearer than this to the dungeon nobody needs one.
local NEAR = 2000
-- The units of a pace of Kite's.
local PACE = 70
-- A field goes round: who walks over one edge of it is at the other.
local ROUND = 48000

-- The shorter of the two ways from a to b along one side of the field.
local function between(a, b)
    return (b - a + ROUND / 2) % ROUND - ROUND / 2
end

function arrived(e)
    local kite, dungeon = position(0), entrance()
    if e.at.what ~= "Field" or not kite or not dungeon then
        return
    end
    local x, y = between(kite.x, dungeon.x), between(kite.y, dungeon.y)
    local far = math.sqrt(x * x + y * y)
    if far < NEAR then
        return
    end
    put_spot({
        who = "post",
        name = "Signpost",
        says = `To the dungeon: {math.round(far / PACE)} paces.`,
        -- models/signpost.glb, whose arm points to its front. 0 degrees look
        -- along -y, and 90 along x.
        model = "signpost",
        turn = math.deg(math.atan2(x, -y)),
        -- Nobody walks through the post.
        solid = 20,
    }, { ahead = 350, aside = 130 })
end
