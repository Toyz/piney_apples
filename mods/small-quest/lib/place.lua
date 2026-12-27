-- Questions about where someone is and what they have on, for any script of
-- this mod: local place = require("lib/place")
local place = {}

-- Whether `at`, a place as the hooks give it, is the field of these keywords.
function place.is(at, words)
    if not at or at.what ~= "Field" then return false end
    for i, word in words do
        if at.area.words[i] ~= word then return false end
    end
    return true
end

-- The keywords as this disc writes them.
function place.name(words)
    local names = {}
    for i, word in words do names[i] = word_text(word) end
    return table.concat(names, " ")
end

function place.wears(who, item)
    for _, worn in character(who).worn do
        if worn.cat == item.cat and worn.id == item.id then return true end
    end
    return false
end

return place
