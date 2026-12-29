-- The counters of the city: who stands there, and which of the game's pages
-- they open. A keeper has the looks and the name of Fort Ouph's (`npc`, a row of
-- battle.npcs) and sells what the last server's do (`sells`, a table of fieldui).
local tell = require("city/words").tell

local KEEPERS = {
    items = {
        npc = 19, sells = "item_shop", pages = { "Buy", "Sell" },
        America = "Everything the hill needs, #0, and it needs a lot of potions. Those stairs.",
        Japan = "丘でいるものは何でもありますよ、#0さん。とくに回復薬。あの階段ですから。",
    },
    weapons = {
        npc = 17, sells = "equip_shop", pages = { "Buy", "Sell" },
        America = "They forge them up on the hill. Mind the edge.",
        Japan = "丘の上の鍛冶場で打ったばかりだ。刃に気をつけな。",
    },
    magic = {
        npc = 20, sells = "magic_shop", pages = { "Buy", "Sell" }, word = "lia-weathered",
        America = "The moon does wonders for a scroll. Or so it says on the label.",
        Japan = "月の光は巻物によく効くんですよ。ラベルにはそう書いてあります。",
    },
    storage = {
        npc = 18, pages = { "Deposit", "Withdraw" },
        America = "The line to the vaults is through at last. Nine days, and it has not lost a thing.",
        Japan = "やっと倉庫への回線がつながったよ。九日たったけど、なくしたものはひとつもない。",
    },
    records = {
        npc = 21, pages = { "Save" },
        America = "The ground holds, #0. All the same, I would write it down.",
        Japan = "地面はもうくずれませんよ、#0さん。それでも、記録はしておいたほうがいい。",
    },
}

-- The game's own names of the pages: rows of fieldui.elements, on Japan's discs
-- two further up.
local NAMED = { Sell = 51, Buy = 52, Save = 53, Deposit = 54, Withdraw = 55 }

local shops = {}

local function name_of(keeper)
    return game_table("battle.npcs." .. keeper.npc .. ".param.base.name")
end

function shops.put(stalls)
    for _, s in stalls do
        local keeper = KEEPERS[s.sells]
        put_person({ who = s.who, name = name_of(keeper), look = keeper.npc }, { x = s.x, y = s.y, z = s.z })
    end
end

local function stock(shop)
    local goods = {}
    for _, code in game_table("fieldui." .. shop .. ".4.*") do
        if code >= 0 then
            table.insert(goods, { math.floor(code / 65536), code % 65536 })
        end
    end
    return goods
end

local function open(sort, page, speaker, says)
    local own = { name = "page " .. sort, speaker = speaker, says = says }
    if page == "Buy" then
        own.sells = stock(KEEPERS[sort].sells)
        shop(own)
    else
        own.page = page
        open_page(own)
    end
end

-- The keeper's pages to choose from; the one there is, where they have no more.
local function counter(sort, says)
    local keeper = KEEPERS[sort]
    local rows = {}
    for _, page in keeper.pages do
        local row = NAMED[page]
        if this.region == "Japan" then
            row -= 2
        end
        table.insert(rows, { text = game_table("fieldui.elements." .. row .. ".name"), value = page })
    end
    if #rows == 1 then
        open(sort, rows[1].value, name_of(keeper), says)
    else
        menu({ name = "counter " .. sort, speaker = name_of(keeper), says = says, rows = rows })
    end
end

-- Kite has spoken to `who`, a keeper or not.
function shops.spoken_to(stalls, who)
    for _, s in stalls do
        if s.who == who then
            local keeper = KEEPERS[s.sells]
            tell(keeper.word)
            counter(s.sells, keeper[this.region])
        end
    end
end

-- A page chosen, or left again: back to the counter then.
function shops.answered(e)
    local what, sort = string.match(e.menu, "^(%a+) (%a+)$")
    if what == "counter" and e.value then
        open(sort, e.value)
    elseif what == "page" and not e.value and #KEEPERS[sort].pages > 1 then
        counter(sort)
    end
end

return shops
