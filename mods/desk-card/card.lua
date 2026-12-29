-- The card's size, and where the bar in it begins and ends. A letter of a
-- Japanese disc is wider.
local WIDE, HIGH = this.region == "Japan" and 200 or 156, 74
local FROM, TO = 14, WIDE - 14

local function row(x, y, name, value)
    draw_text({ x = x + FROM, y = y, text = name })
    draw_text({ x = x + TO, y = y, text = tostring(value), align = "Right" })
end

-- Every frame, wherever the game is: e.stage says where. There the bare
-- desktop is meant, with none of its pages open and nobody speaking.
function screen_drawn(e)
    if e.stage ~= "Desktop" or e.page or e.event then
        return
    end
    local kite = character(0)
    local x, y = 512 - WIDE - 16, this.settings.corner == "upper" and 24 or 448 - HIGH - 32
    draw_window({ x = x, y = y, w = WIDE, h = HIGH, alpha = 112 })
    row(x, y + 10, "Level", kite.level)
    -- Each thousand is a level.
    draw_box({ x = x + FROM, y = y + 30, w = TO - FROM, h = 6, colour = { 24, 32, 40 } })
    local share = kite.experience % 1000 / 1000
    draw_box({ x = x + FROM, y = y + 30, w = (TO - FROM) * share, h = 6, colour = { 64, 176, 208 } })
    row(x, y + 42, "Gold", gold())
end
