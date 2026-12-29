-- Who is in the party: anyone the disc has, whatever the story says.
local page = {}

local names = require("names")

local MOST = 3

function page.title()
    return "Party"
end

function page.rows()
    local rows, here = {}, party()
    local id = 1
    while character(id) and names.of(id) do
        local is_here = table.find(here, id) ~= nil
        table.insert(rows, {
            text = names.of(id),
            right = is_here and "In the party" or "Lv " .. character(id).level,
            grey = not is_here and #here == MOST,
            value = { id = id },
            help = is_here and "Leaves the party." or "Joins: in a town now, elsewhere with the next place.",
        })
        id += 1
    end
    return rows
end

function page.done(what)
    if table.find(party(), what.id) then
        part(what.id)
    else
        join(what.id)
        if this.saved and this.saved.god then
            unharmed(what.id, true)
        end
    end
end

return page
