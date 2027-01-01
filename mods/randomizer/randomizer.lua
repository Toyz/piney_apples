-- Where the game's tables have the items of each category, 0 first. Key items,
-- the category after these, stay as they are: the story asks for them.
local KINDS = {
    "weapon1", "weapon2", "weapon3", "weapon4", "weapon5", "weapon6", "head", "body", "arm", "leg",
    "item_r", "item_d", "item_u", "item_x", "item_t",
}
-- And the lists of what its chests and statues hold, each item there as its
-- category times 65536 and its number.
local LISTS = {
    "item_box_list", "danger_item_box_list", "area_item_list", "idol_item_list", "suka_item_box_list",
    "idol_sub_item_list",
}
-- What is found. What is bought, traded, given or drained is left alone.
local FOUND = { Chest = true, TrappedChest = true, Idol = true, Drop = true }

-- The player's seed, or this game's own: random throws it once, and it is kept
-- with the save.
local function seed()
    if this.settings.seed > 0 then
        return this.settings.seed
    end
    this.saved = this.saved or { seed = random(1, 99) }
    return this.saved.seed
end

-- One of `list`. random_for answers the same for the same words each time, so
-- what stands for what need not be kept: it follows from the seed.
local function one_of(list, words)
    return list[random_for(seed() .. " " .. words, 1, #list)]
end

-- All that is in the `lists`, as the keys of a table.
local function in_any(lists, all)
    for _, list in lists do
        for _, n in list do
            all[n] = true
        end
    end
    return all
end

-- The desktop, after the title page: the seed is told, to be handed on.
function desktop_entered(e)
    if e.first then
        note("Randomizer: seed " .. seed())
    end
end

-- An item is about to be shown and taken.
function item_shown(e)
    local cat, id = e.item.cat, e.item.id
    local kind = KINDS[cat + 1]
    if not this.settings.items or not kind or not FOUND[e.from] then
        return
    end
    -- Only what the game's own chests and statues hold: the tables have rows
    -- that nobody finds, some with no name in this language.
    local usual = {}
    for _, name in LISTS do
        in_any(game_table("fieldui." .. name), usual)
    end
    local prices = game_table("battle." .. kind .. ".*.price")
    local worth, like = prices[id + 1], {}
    for i, price in prices do
        if usual[cat * 65536 + i - 1] and price <= worth * 2 and price * 2 >= worth then
            table.insert(like, i - 1)
        end
    end
    if #like > 0 then
        instead(cat, one_of(like, "item " .. cat .. " " .. id))
    end
end

-- A field or a floor is being set up: e.foes are the rows it draws from.
function foes_chosen(e)
    if not this.settings.foes then
        return
    end
    -- Only those the game's own areas have. The table has others too: the
    -- goblins of the hunts, the infected, and rows that were never finished.
    local usual = {}
    for _, server in game_table("battle.enemy_lists.*.*.list") do
        in_any(server, usual)
    end
    local plain = game_table("battle.enemies.*.param.base.kind")
    local levels = game_table("battle.enemies.*.param.base.level")
    local rows = {}
    for i, was in e.foes do
        local like = {}
        for n, level in levels do
            local near = math.abs(level - levels[was + 1]) <= this.settings.levels
            if near and usual[n - 1] and plain[n] == plain[was + 1] then
                table.insert(like, n - 1)
            end
        end
        rows[i] = #like > 0 and one_of(like, "foe " .. was) or was
    end
    foes(rows)
end
