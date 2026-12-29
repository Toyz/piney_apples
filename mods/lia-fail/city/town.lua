-- The city built on the disc's plaza: its ground and houses, who lives and sells
-- there, the ranch, and the players who come and go by its gate.
local layout = require("city/layout")
local PEOPLE = require("city/people")
local shops = require("city/shops")
local tell = require("city/words").tell

local HERE = { x = 0, y = 0, z = 0 }

-- The breeder's own, in the south paddock.
local GRUNTIES = { { 151, 4250, -5850 }, { 148, 4640, -5760 }, { 150, 4130, -6130 } }

-- The young one to raise, in the north paddock, and the stalls that wait for it.
local RANCH = {
    like = 4,
    route = { { x = 4150, y = -4500 }, { x = 4560, y = -4640 }, { x = 4260, y = -4900 } },
    stalls = {
        { x = 5370, y = -4850, turn = 270 },
        { x = 5370, y = -5150, turn = 270 },
        { x = 5370, y = -5750, turn = 270 },
    },
    feeding = { x = 4400, y = -4560, turn = 0 },
}

-- Its map, in the look of the other towns': the picture is painted after the
-- city's own models, seen from above. What is sold in two places has its sign at
-- the one where the others leave room for it.
local MAP = {
    picture = "lia-map",
    scale = 1.12,
    middle = { 61, 125 },
    signs = {
        { x = 0, y = 0, shows = "Gate", side = "Right" },
        { x = -338, y = -382, shows = "Recorder", side = "Left" },
        { x = -722, y = -748, shows = "Haven", side = "Left", below = true },
        { x = 722, y = -748, shows = "Items", side = "Right", below = true },
        { x = -918, y = -5768, shows = "Magic", side = "Left", below = true },
        { x = 918, y = -5768, shows = "Weapons", side = "Right", below = true },
        { x = 4650, y = -5300, picture = "lia-grunty" },
    },
}

-- There is no server after this one: who walks here is as good as done, and has
-- the gear to trade. By category, the rows of level 90 and up; what there is one
-- of in the game is left out.
local BEST = {
    [0] = { 58, 59 }, { 58, 59 }, { 78, 79 }, { 58, 59 }, { 66 }, { 58, 59 },
    { 18, 19, 38, 39, 58, 59 }, { 18, 19, 38, 39, 58, 59 },
    { 18, 19, 38, 39, 58, 59 }, { 18, 19, 38, 39, 58, 59 },
}

local town = {}

local function best()
    local gear = {}
    for cat = 0, 9 do
        for _, n in BEST[cat] do
            table.insert(gear, { cat, n })
        end
    end
    return gear
end

-- The players of the games' towns but for those who trade three things of their
-- own, and who is there already.
local function players()
    local who = {}
    for n = 30, 65 do
        who[#who + 1] = n
    end
    for _, p in PEOPLE do
        local there = table.find(who, p.npc)
        if there then
            table.remove(who, there)
        end
    end
    return who
end

local function said_by(p)
    local says = {}
    for _, n in p.disc or {} do
        local lines = game_table("talk.records.9.records." .. n .. ".str")
        table.insert(says, table.concat(lines, "\n"))
    end
    for _, line in p[this.region] do
        table.insert(says, line)
    end
    return says
end

function town.build()
    put_spot({ who = "ground", model = "lia-ways", solid = "Shape", unseen = true, turn = 0 }, HERE)
    for _, part in { "lia-plaza", "lia-slopes", "lia-south", "lia-ranch", "lia-deep" } do
        put_spot({ who = part, model = part, turn = 0, far = true }, HERE)
    end
    put_spot({ who = "moon", model = "lia-moon", turn = 0, size = 125, far = true }, { x = 0, y = 9600, z = 3600 })

    for _, p in PEOPLE do
        local name = game_table("battle.npcs." .. p.npc .. ".param.base.name")
        put_person({ who = p.who, name = name, look = p.npc, says = said_by(p) }, { x = p.x, y = p.y, z = p.z or 0 })
    end
    shops.put(layout.stalls)
    for n, g in GRUNTIES do
        put_person({ who = "grunty" .. n, look = g[1], says = "..." }, { x = g[2], y = g[3], z = 0 })
    end
    ranch(RANCH)
    town_map(MAP)
    walkers({ count = 16, who = players(), places = layout.places, ways = layout.ways, offers = best() })

    -- The disc's own lamp lights the plaza and no further.
    put_spot({ who = "night", shines = { colour = { 190, 200, 230 } } }, { x = 0, y = 2000, z = 9000 })
    local lights = {}
    for _, l in layout.lamps do
        table.insert(lights, { colour = { 70, 170, 200 }, reach = 520, x = l[1], y = l[2], up = l[3] + 166 })
    end
    put_spot({ who = "lamps", shines = lights }, HERE)
end

-- The disc's stair, its trees and its moon make way.
function town.draw()
    for _, part in { "obj1", "obj2", "met1" } do
        model("town06+MDL_sr6" .. part, false)
    end
end

function town.spoken_to(who)
    for _, p in PEOPLE do
        if p.who == who then
            tell(p.word)
        end
    end
    shops.spoken_to(layout.stalls, who)
end

return town
