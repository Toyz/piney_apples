-- For gold: Healing Elixir, Resurrect and Fairy's Orb, the first below the
-- game's price, the others at it.
local GOODS = { { cat = 10, id = 2, price = 1200 }, { 10, 5 }, { 13, 2 } }

-- In return for something, each once. The value is what menu_answered is told.
local TRADES = {
    { value = "book", gives = { 12, 0 }, wants = { { 14, 0, 2 }, { 10, 6 } } },
    { value = "orbs", gives = { 13, 2, 5 }, wants = { { 14, 1 } } },
}

function arrived(e)
    if e.at.what == "Town" and e.at.town <= 1 then
        put_person({ who = "peddler", name = "Marl", look = 105 }, { ahead = 300, aside = -200 })
    end
end

function operate(e)
    if e.target.what == "Person" and e.target.rule == "peddler" then
        menu({
            name = "peddler",
            speaker = "Marl",
            says = "Nothing here fell off a cart, #0. Gold, or have you got something for me?",
            rows = { "Buy", "Trade", "Never mind" },
        })
    end
end

-- this.saved is which trades have been made.
local function open_trades()
    local left = {}
    for _, t in ipairs(TRADES) do
        if not (this.saved and this.saved[t.value]) then
            left[#left + 1] = t
        end
    end
    if #left == 0 then
        say("Marl", "You have had all I would part with.")
    else
        trade({ name = "barter", speaker = "Marl", offers = left })
    end
end

function menu_answered(e)
    if e.menu == "peddler" and e.value == "Buy" then
        shop({ name = "goods", sells = GOODS })
    elseif e.menu == "peddler" and e.value == "Trade" then
        open_trades()
    elseif e.menu == "barter" and e.value then
        local made = this.saved or {}
        made[e.value] = true
        this.saved = made
        say("Marl", "Always a pleasure.")
    end
end
