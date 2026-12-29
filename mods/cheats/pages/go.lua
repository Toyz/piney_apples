-- To a town, or to the area three keywords make on this server.
local page = {}

local words = require("words")

local TOWNS = { "Mac Anu", "Dun Loireag", "Carmina Gadelica", "Fort Ouph", "Net Slum" }
local ORDER = { "First word", "Second word", "Third word" }

function page.title(about)
    return about[1] and ORDER[#about] or "Go somewhere"
end

function page.rows(path, about)
    local rows = {}
    if not about[1] then
        for i, name in TOWNS do
            rows[i] = { text = name, value = { town = i - 1 } }
        end
        table.insert(rows, { text = "Three keywords", value = path .. "/by", help = "An area of this server." })
        return rows
    end
    -- "by", then the words chosen so far.
    for _, w in words.of(#about - 1) do
        local value = path .. "/" .. w.id
        table.insert(rows, { text = w.text, value = if #about == 3 then { word = w.id } else value })
    end
    return rows
end

function page.done(what, about)
    if what.town then
        go_town(what.town)
    else
        go_area(tonumber(about[2]), tonumber(about[3]), what.word)
    end
    return true
end

return page
