-- While a page of the game's is up, screen_drawn has its name (e.page), what its
-- cursor is on (e.on) and whose page it is (e.whose). The numbers of a piece are
-- in the game's tables, one table for each kind.
local KINDS = { "weapon1", "weapon2", "weapon3", "weapon4", "weapon5", "weapon6", "head", "body", "arm", "leg" }
local NUMBERS = {
    { "p_atk", "Attack" }, { "p_def", "Defense" }, { "p_hit", "Accuracy" }, { "p_eva", "Evade" },
    { "m_atk", "Magic attack" }, { "m_def", "Magic defense" }, { "m_hit", "Magic accuracy" }, { "m_eva", "Magic evade" },
}
-- These show it themselves.
local SHOWN = { Equipment = true, Details = true }
local BETTER, WORSE = { 64, 128, 72 }, { 128, 56, 48 }
local RIGHT, TOP, WIDE = 502, 112, 158

local function numbers(cat, id)
    return game_table("battle." .. KINDS[cat + 1] .. "." .. id .. ".elm.battle_ability")
end

-- The piece of this kind worn, or nil.
local function worn(who, cat)
    for _, piece in character(who).worn do
        if piece.cat == cat then
            return piece
        end
    end
end

function screen_drawn(e)
    if not e.on or e.on.what ~= "Item" or SHOWN[e.page] then
        return
    end
    local item, who = e.on.item, e.whose or 0
    local now = item.cat < 10 and worn(who, item.cat)
    -- A weapon of a kind that is not theirs, or the very one.
    if not now or now.id == item.id then
        return
    end
    local new, old = numbers(item.cat, item.id), numbers(now.cat, now.id)
    local lines = {}
    for _, number in NUMBERS do
        local more = new[number[1]] - (old and old[number[1]] or 0)
        if more ~= 0 then
            table.insert(lines, { text = number[2], more = more })
        end
    end
    local x = RIGHT + e.margin - WIDE
    draw_window({ x = x, y = TOP, w = WIDE, h = 16 * math.max(#lines, 1) + 24, alpha = 112 })
    if #lines == 0 then
        draw_text({ x = x + WIDE / 2, y = TOP + 12, text = "No change", align = "Centre" })
    end
    for i, line in lines do
        local y, up = TOP + 16 * i - 4, line.more > 0
        draw_text({ x = x + 14, y = y, text = line.text })
        draw_text({
            x = x + WIDE - 14, y = y, align = "Right",
            text = (up and "+" or "") .. line.more, colour = up and BETTER or WORSE,
        })
    end
end
