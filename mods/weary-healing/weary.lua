-- this.saved has the field the party is in and how many healing spells they
-- have cast there.

-- The floors of its dungeon are of the same area as the field.
local function field_of(at)
    local area = at and at.area
    if not area then return "" end
    return table.concat({ area.server, area.words[1], area.words[2], area.words[3], area.field }, " ")
end

local function left(spells)
    return math.max(100 - spells * this.settings.step, this.settings.least)
end

function arrived(e)
    local here = field_of(e.at)
    if not this.saved or this.saved.field ~= here then
        this.saved = { field = here, spells = 0 }
    end
    scale_healing({ by = "Party", from = "Spell", percent = left(this.saved.spells) })
end

-- A spell is begun, and its healing comes with the end of it: it is as strong
-- as those before it have left it.
function skill_used(e)
    if not e.heals or e.by.what ~= "Member" then return end
    local kept = this.saved or { field = field_of(e.at), spells = 0 }
    scale_healing({ by = "Party", from = "Spell", percent = left(kept.spells) })
    if this.settings.tell and kept.spells > 0 then
        note("Healing spells: " .. left(kept.spells) .. " %")
    end
    kept.spells += 1
    this.saved = kept
end
