-- The bar's size, and where it is in textures/foe_health_bar.png, which has
-- the frame in its upper half and the filling in its lower.
local WIDE, HIGH = 60, 10
local SHEET = { WIDE, 2 * HIGH }

-- Green, yellow under a half, red under a quarter. 128 is the brightest.
local function colour(share)
    if share > 0.5 then
        return { 48, 128, 64 }
    elseif share > 0.25 then
        return { 128, 112, 32 }
    end
    return { 128, 40, 40 }
end

-- Behind the party's panels and the messages, as the game's bars are.
local function bar(foe)
    local x, y = foe.over[1] - WIDE / 2 + 5, foe.over[2] - 3
    local share = foe.hp / math.max(foe.max_hp, 1)
    draw_picture({
        picture = "foe_health_bar", x = x, y = y, w = WIDE, h = HIGH, behind = true,
        part = { of = SHEET, x = 0, y = 0, w = WIDE, h = HIGH },
    })
    draw_picture({
        picture = "foe_health_bar", x = x, y = y, w = WIDE * share, h = HIGH, behind = true,
        part = { of = SHEET, x = 0, y = HIGH, w = WIDE * share, h = HIGH },
        colour = colour(share),
    })
    if this.settings.numbers then
        draw_text({
            x = x + WIDE / 2, y = y + HIGH, align = "Centre", behind = true,
            text = foe.hp .. "/" .. foe.max_hp,
        })
    end
end

-- Every frame. e.seen has everyone near, the nearest first, each with name,
-- hp, max_hp, who and over: the point over its head, or nil out of sight.
function screen_drawn(e)
    if e.menu or e.event then
        return
    end
    hide_piece("FoeBars")
    if not this.settings.far then
        e.seen = { e.target }
    end
    -- The nearest last, and so on top.
    for i = #e.seen, 1, -1 do
        local foe = e.seen[i]
        if foe.who.what == "Foe" and foe.over and foe.hp > 0 then
            bar(foe)
        end
    end
end
