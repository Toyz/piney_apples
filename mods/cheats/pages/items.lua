-- Any item: whose bag, how many at a time, a kind, and then the kind's own list.
local page = {}

local names = require("names")

-- The categories, and where the game's tables have each.
local KINDS = {
    { "Twin Blades", "weapon1" },
    { "Blademaster's swords", "weapon2" },
    { "Heavy Blades", "weapon3" },
    { "Heavy Axes", "weapon4" },
    { "Long Arms", "weapon5" },
    { "Wavemaster's staves", "weapon6" },
    { "Head armour", "head" },
    { "Body armour", "body" },
    { "Hand armour", "arm" },
    { "Leg armour", "leg" },
    { "Recovery", "item_r" },
    { "Scrolls", "item_d" },
    { "Books", "item_u" },
    { "Tools", "item_x" },
    { "Treasure", "item_t" },
    { "Key items", "item_e" },
}
local MANY = { 1, 10, 99 }
-- A menu has 256 rows at most.
local LONGEST = 256

-- The one after `now` in the list, the first after the last.
local function next_of(list, now)
    return list[(table.find(list, now) or 0) % #list + 1]
end

local function choice()
    local kept = this.saved or {}
    local who = kept.who or 0
    return table.find(party(), who) and who or 0, kept.many or 1
end

function page.title(about)
    return about[1] and KINDS[tonumber(about[1]) + 1][1] or "Items"
end

function page.rows(path, about)
    local who, many = choice()
    local rows = {}
    if not about[1] then
        rows[1] = { text = "For", right = names.of(who), value = { who = true }, help = "Whose bag they go into." }
        rows[2] = { text = "How many", right = tostring(many), value = { many = true },
            help = "At a time. A bag holds 99 of a kind." }
        for i, kind in KINDS do
            table.insert(rows, { text = kind[1], icon = i - 1, value = path .. "/" .. i - 1 })
        end
        return rows
    end
    local cat = tonumber(about[1])
    for i, it in game_table("battle." .. KINDS[cat + 1][2]) do
        if it.name and it.name ~= "" and #rows < LONGEST then
            table.insert(rows, {
                text = it.name,
                icon = cat,
                right = tostring(item_count(who, cat, i - 1)),
                help = it.str and table.concat(it.str, "\n") or "",
                value = { cat = cat, id = i - 1 },
            })
        end
    end
    return rows
end

function page.done(what)
    this.saved = this.saved or {}
    local who, many = choice()
    if what.who then
        this.saved.who = next_of(party(), who)
    elseif what.many then
        this.saved.many = next_of(MANY, many)
    else
        give_item(who, what.cat, what.id, many)
    end
end

return page
