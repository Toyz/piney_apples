-- The field the riddle is about: Quiet Silent Fertile Land, by the numbers of
-- its keywords, which are the same on every disc.
local FIELD = { 5, 23, 37 }

-- Items, by category and number.
local DRINK = { 10, 0 } -- a Health Drink
local BLADES = { 0, 0 } -- what Kite starts out with
local BOOK = { 12, 0 } -- a book that adds to his physical attack

local FEE = 300

local function there(at)
    if not at or at.what ~= "Field" then return false end
    for i, word in FIELD do
        if at.area.words[i] ~= word then return false end
    end
    return true
end

local function wears(who, item)
    for _, worn in character(who).worn do
        if worn.cat == item[1] and worn.id == item[2] then return true end
    end
    return false
end

-- The riddle comes once Kite has been to a few areas, with its keywords.
function desktop_entered(e)
    if this.saved or e.areas < 3 then return end
    this.saved = { step = "asked" }
    local names = {}
    for i, word in FIELD do
        give_word(word)
        names[i] = word_text(word)
    end
    deliver("riddle", {
        title = "For a quiet traveller",
        from = "???",
        text = "There is a field called\n#Y" .. table.concat(names, " ") .. "#W.\n\n"
            .. "Bring " .. FEE .. " GP and drink to its health there. "
            .. "It gives more to those who have not forgotten what they set out with.",
    })
end

-- Kite, or one of the party, has used an item.
function item_used(e)
    if not this.saved or this.saved.step ~= "asked" then return end
    if e.member ~= 0 or e.item.cat ~= DRINK[1] or e.item.id ~= DRINK[2] then return end
    if not there(e.at) then return end
    if gold() < FEE then
        note("The field waits. " .. FEE .. " GP, it said.")
        return
    end
    give_gold(-FEE)
    give_item(0, BOOK[1], BOOK[2], 1)
    note_item(BOOK[1], BOOK[2], 1)
    if wears(0, BLADES) then
        raise(0, "max_hp", 20)
        note("Kite feels sturdier.")
    end
    this.saved = { step = "solved" }
end

-- Back at the desktop, or at the next mail read: a word of thanks.
function mail_read(e)
    if this.saved and this.saved.step == "solved" then
        this.saved = { step = "thanked" }
        deliver("thanks", { title = "Thank you", from = "???", text = "It is less quiet there now." })
    end
end
