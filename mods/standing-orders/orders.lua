-- order_party gives an order as the CHAT menu does, Kite's line and all, as
-- soon as he could open it. Without a `to` it is for everyone with him.
local SAID = { skills = "Skills", attack = "Attack", magic = "Magic", none = "NoSkills" }

function fight_began(e)
    -- Kite alone has nobody to tell. this.run is kept while the game runs, and
    -- nothing of it is saved.
    this.run = { waits = #e.party > 1 }
    if this.run.waits then
        order_party({ order = SAID[this.settings.begin] })
    end
end

function blow_landed(e)
    if not (this.run and this.run.waits) or e.on.what ~= "Member" or not e.amount then
        return
    end
    -- e.hp is what the blow found.
    local left = e.hp - e.amount
    if left > 0 and left * 100 <= e.max_hp * this.settings.hurt then
        this.run.waits = false
        order_party({ order = "FirstAid" })
    end
end
