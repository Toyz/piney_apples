-- Keywords, one by one or all at once.
local page = {}

local words = require("words")

local LISTS = { "First words", "Second words", "Third words" }

function page.title(about)
    return about[1] and LISTS[tonumber(about[1]) + 1] or "Keywords"
end

function page.rows(path, about)
    local rows = {}
    if not about[1] then
        for i, name in LISTS do
            table.insert(rows, { text = name, value = path .. "/" .. i - 1 })
        end
        table.insert(rows, { text = "All of them", value = { all = true }, help = "Kite has every keyword there is." })
        return rows
    end
    for _, w in words.of(tonumber(about[1])) do
        local has = has_word(w.id)
        table.insert(rows, { text = w.text, right = has and "Kite has it" or "", grey = has, value = { word = w.id } })
    end
    return rows
end

function page.done(what)
    if what.all then
        for _, w in game_table("area.words") do
            give_word(w.id)
        end
    else
        give_word(what.word)
    end
end

return page
