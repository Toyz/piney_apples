-- PERSONAL > Cheats. Every list has a path for its name, as "top/items/10": its
-- page is "items", and { "10" } is what of it. A row's value is the path of the
-- list it opens, or a table that the page's `done` is given.

local PAGES = {
    top = require("pages/top"),
    items = require("pages/items"),
    who = require("pages/who"),
    party = require("pages/party"),
    words = require("pages/words"),
    here = require("pages/here"),
    go = require("pages/go"),
    rules = require("pages/rules"),
}

local say = require("say")

local function find(path)
    local parts = string.split(path, "/")
    return PAGES[parts[2] or "top"], table.move(parts, 3, #parts, 1, {})
end

-- The list at `path`, the cursor on the row whose value is `on`. It is asked for
-- without its rows: they are for `menu_opened`, when all that was done is done.
local function open(path, on)
    local page, about = find(path)
    menu({ name = path, title = page.title(about), select = on })
end

-- The pages speak English: what they say as it is is put into the disc's language here.
local function add(row)
    for _, part in { "text", "right", "help" } do
        row[part] = row[part] and say(row[part])
    end
    add_row(row)
end

function menu_opened(e)
    if e.menu == "Personal" then
        add({ text = "Cheats", help = "God mode, items, levels, the party and more." })
        return
    end
    local page, about = find(e.menu)
    local rows = page.rows(e.menu, about, e.at)
    for _, row in rows do
        add(row)
    end
    if #rows == 0 then
        add({ text = "Nothing here", grey = true })
    end
end

function menu_answered(e)
    if e.menu == "Personal" then
        open("top")
    elseif e.value == nil then
        -- Back: to the list this one was opened from.
        local above = string.match(e.menu, "^(.+)/[^/]+$")
        if above then
            open(above, e.menu)
        end
    elseif type(e.value) == "string" then
        open(e.value)
    else
        local page, about = find(e.menu)
        -- A page that says so leaves the menus, for what is seen in play.
        if not page.done(e.value, about) then
            open(e.menu, e.value)
        end
    end
end

-- The player comes to a place: what was switched on in this save is on again, for
-- whoever has joined since too.
function arrived(e)
    if this.saved and this.saved.god then
        for _, id in party() do
            unharmed(id, true)
        end
    end
end
