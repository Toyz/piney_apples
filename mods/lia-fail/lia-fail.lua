-- Quarantine's disc has a sixth Root Town: Lia Fail as it was before Net Slum
-- came in its place. The disc has all of it drawn and what its one scene did
-- not need left out: a ground under its hill, music, a place in the gates'
-- lists, anybody who lives there. The parts in `city` make a town of it.
local letter = require("letter")
local shops = require("city/shops")
local town = require("city/town")
local words = require("city/words")

-- The towns by their numbers, as the gates have them.
local TOWNS = { mac_anu = 0, dun_loireag = 1, carmina_gadelica = 2, fort_ouph = 3, net_slum = 4 }
local LIA_FAIL = 5

-- Whether the town is open, by a hook that knows if the story is over.
local function open(e)
    return e.ended or this.settings.when == "always"
end

-- The story's scene is on a server of its own, and stays as it is.
local function is_there(at)
    return at ~= nil and at.what == "Town" and at.town == LIA_FAIL and at.server ~= LIA_FAIL
end

-- this.saved is `town`, which of the two was built when the party last came, as
-- the setting may be another since, and `stone`, once it has cried out.
local function remember(what, value)
    local saved = this.saved or {}
    saved[what] = value
    this.saved = saved
end

-- CC Corporation says so, once.
function desktop_entered(e)
    if this.game == 4 and open(e) then
        deliver("open", letter[this.region])
    end
end

function towns_listed(e)
    if open(e) and e.on_disc > LIA_FAIL and e.here ~= LIA_FAIL and not table.find(e.towns, LIA_FAIL) then
        table.insert(e.towns, LIA_FAIL)
        towns(e.towns)
    end
end

function music_chosen(e)
    local whose, borrowed = e.music, TOWNS[this.settings.music]
    if e.silent and borrowed and whose.what == "Town" and whose.town == LIA_FAIL then
        music({ what = "Town", town = borrowed, crisis = whose.crisis })
    end
end

function place_made(e)
    if not is_there(e.at) then
        return
    end
    remember("town", this.settings.town)
    if this.settings.town == "city" then
        town.build()
    else
        -- models/lia-fail.toml: the town's own plaza and hill, exactly where they
        -- are drawn (in_place), for one to walk on.
        put_spot(
            { who = "ground", model = "lia-fail", solid = "Shape", unseen = true, turn = 0 },
            { x = 0, y = 0, z = 0 }
        )
    end
end

function draw(e)
    if is_there(e.at) and this.saved and this.saved.town == "city" then
        town.draw()
    end
end

function operate(e)
    if e.target.what == "Person" and e.target.rule == "lia_fail" then
        town.spoken_to(e.target.who)
    end
end

function menu_answered(e)
    shops.answered(e)
end

function area_made(e)
    if words.is_fal(e.area) then
        words.make_fal()
    end
end

function area_named(e)
    if words.is_fal(e.area) then
        colour({ 128, 112, 48 })
    end
end

function arrived(e)
    local cried = this.saved and this.saved.stone
    if e.at.what == "Field" and words.is_fal(e.at.area) and not cried then
        words.stand_the_stone()
    end
end

function foe_felled(e)
    if e.foe.rule == "lia_fail" and e.foe.who == "stone" then
        words.stone_felled(e.foe.pos)
        remember("stone", true)
    end
end
