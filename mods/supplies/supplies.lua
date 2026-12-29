-- What there is, by category and number: four drinks, a Resurrect, a wire for
-- traps and the Sprite Ocarina, the way out of a dungeon.
local SHELF = { { 10, 0 }, { 10, 1 }, { 10, 3 }, { 10, 4 }, { 10, 5 }, { 13, 0 }, { 13, 1 } }
-- Where the game's tables have a category's items.
local TABLES = { [10] = "battle.item_r.", [13] = "battle.item_x." }

local function item(cat, id)
    local it = game_table(TABLES[cat] .. id)
    it.price = math.ceil(it.price * (100 + this.settings.dearer) / 100)
    return it
end

-- The list, with so much gold to spend and the cursor on the row `on`.
local function shelf(money, on)
    local rows = {}
    for i, what in SHELF do
        local cat, id = what[1], what[2]
        local it = item(cat, id)
        rows[i] = {
            value = i,
            icon = cat,
            text = it.name,
            right = it.price .. " GP",
            grey = it.price > money,
            help = table.concat(it.str, "\n"),
        }
    end
    menu({ name = "shelf", title = "Supplies", rows = rows, select = on })
end

-- PERSONAL opens: a row below the game's own.
function menu_opened(e)
    if e.menu == "Personal" and e.at and e.at.what ~= "Town" then
        add_row({ text = "Supplies", help = "Buy from afar, at a price." })
    end
end

-- The player chose a row, or went back: then e.value is nil.
function menu_answered(e)
    if e.menu == "Personal" then
        shelf(gold())
    elseif e.value then
        local cat, id = SHELF[e.value][1], SHELF[e.value][2]
        local price = item(cat, id).price
        give_gold(-price)
        give_item(0, cat, id, 1)
        note_item(cat, id, 1)
        shelf(gold() - price, e.value)
    end
end
