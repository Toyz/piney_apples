-- The keywords, by the place they have in an address: 0 the first.
local words = {}

function words.of(slot)
    local list = {}
    for _, w in game_table("area.words") do
        if w.slot == slot then
            table.insert(list, w)
        end
    end
    return list
end

return words
