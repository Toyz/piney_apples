-- Quarantine's disc has a sixth Root Town: Lia Fail as it was before Net Slum
-- came in its place. The disc has all of it drawn and what its one scene did
-- not need left out: a ground under its hill, music, a place in the gates'
-- lists.
local letter = require("letter")

-- The towns by their numbers, as the gates have them.
local TOWNS = { mac_anu = 0, dun_loireag = 1, carmina_gadelica = 2, fort_ouph = 3, net_slum = 4 }
local LIA_FAIL = 5

-- Whether the town is open, by a hook that knows if the story is over.
local function open(e)
    return e.ended or this.settings.when == "always"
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

function arrived(e)
    -- The story's scene is on a server of its own, and stays as it is.
    if e.at.what ~= "Town" or e.at.town ~= LIA_FAIL or e.at.server == LIA_FAIL then
        return
    end
    -- models/lia-fail.toml: the town's own plaza and hill, exactly where they
    -- are drawn (in_place), for one to walk on.
    put_spot(
        { who = "ground", model = "lia-fail", solid = "Shape", unseen = true, turn = 0 },
        { x = 0, y = 0, z = 0 }
    )
end
