-- The characters' names, as the disc has them.
local names = {}

function names.of(id)
    local c = game_table("newgame.chars." .. id .. ".base")
    return c and c.name
end

return names
