-- What is counted, by the category and the number of the game's own tables.
local KINDS = {
    { set = "drinks", cat = 10, id = 0 },
    { set = "potions", cat = 10, id = 1 },
    { set = "recoveries", cat = 10, id = 23 },
    { set = "scrolls", cat = 11 },
    { set = "gear", cats = { 0, 1, 2, 3, 4, 5, 6, 7, 8, 9 }, together = true },
}

-- One without a `member` is for everybody; one without a `most` is taken back.
local function limit(kind, member, most)
    carry_limit({
        member = member,
        cat = kind.cat,
        id = kind.id,
        cats = kind.cats,
        together = kind.together,
        most = most,
    })
end

-- The rule has come on, or one of its settings is another now.
function settings_changed()
    for _, kind in KINDS do
        local most = this.settings[kind.set]
        limit(kind, 0, most)
        limit(kind, nil, if this.settings.party then most else nil)
    end
end
