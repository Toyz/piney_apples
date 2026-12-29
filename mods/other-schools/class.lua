-- The game's six classes, and the set of movements in this mod he fights by as each.
-- A Wavemaster's he has none of: as one he moves as himself.
local CLASSES = {
    { class = "twin_blade", name = "Twin Blade" },
    { class = "blademaster", name = "Blademaster", moves = "blademaster" },
    { class = "heavy_blade", name = "Heavy Blade", moves = "heavy_blade" },
    { class = "heavy_axeman", name = "Heavy Axeman", moves = "heavy_axeman" },
    { class = "long_arm", name = "Long Arm", moves = "long_arm" },
    { class = "wavemaster", name = "Wavemaster" },
}

-- The most that he takes off: a weapon and four pieces of armor. A bag has 40 places.
local ROOM = 40 - 5

-- What he is stays with the save, how he moves does not: it is said as a game is loaded.
function settings_changed(e)
    local now = character(0).class
    for _, of in CLASSES do
        if of.class == now then
            move_as(0, of.moves)
        end
    end
end

function menu_opened(e)
    if e.menu == "Personal" then
        add_row({ text = "Class", help = "Twin Blade, Heavy Blade: what Kite is." })
    end
end

function menu_answered(e)
    local kite = character(0)
    if e.menu == "Personal" then
        local rows = {}
        for i, of in CLASSES do
            rows[i] = { text = of.name, value = i, help = "What he takes off goes into his bag." }
            rows[i].grey = of.class == kite.class
        end
        menu({ name = "class", title = "Class", rows = rows })
    elseif e.menu == "class" and e.value then
        if #bag(0) > ROOM then
            note("There is no room in the bag for what he takes off.")
            return
        end
        -- As what he was he had this in his hands. He gets it back, if he has it still.
        local had = this.saved or {}
        had[kite.class] = kite.worn[1].id
        this.saved = had
        local to = CLASSES[e.value]
        local weapon = had[to.class]
        if weapon and item_count(0, e.value - 1, weapon) == 0 then
            weapon = nil
        end
        set_class(0, to.class, weapon)
        move_as(0, to.moves)
    end
end
