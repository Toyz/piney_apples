-- The rows, by the page each opens, and where the game's own name of it is, so
-- that it is in the disc's language. Japan's discs have them two rows higher up.
local ROWS = { { "Deposit", 54 }, { "Withdraw", 55 }, { "Save", 53 } }

function menu_opened(e)
    if e.menu ~= "Personal" then
        return
    end
    for _, row in ROWS do
        local page, number = row[1], row[2]
        if this.region == "Japan" then
            number -= 2
        end
        if page ~= "Save" or this.settings.save then
            add_row({ text = game_table("fieldui.elements." .. number .. ".name"), value = page })
        end
    end
end

-- Left again, a page goes back to PERSONAL.
function menu_answered(e)
    if e.menu == "Personal" then
        open_page({ page = e.value })
    end
end
