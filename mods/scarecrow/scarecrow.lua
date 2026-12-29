-- What he asks, one after the other, and what he pays: Health Drinks, a
-- Resurrect, Fairy's Orbs.
local RIDDLES = {
    {
        says = "Three words open me, and please is not among them. What am I?",
        rows = { "The Chaos Gate", "A treasure chest", "A scarecrow's mouth" },
        right = "The Chaos Gate",
        gift = { 10, 0, 3 },
    },
    {
        says = "Come near and I open. You will wish that I had not. What am I?",
        rows = { "A shop", "A Magic Portal", "A mail" },
        right = "A Magic Portal",
        gift = { 10, 5, 1 },
    },
    {
        says = "Feed me until I am big, and I carry you for it. What am I?",
        rows = { "A bag", "A Goblin", "A Grunty" },
        right = "A Grunty",
        gift = { 13, 2, 2 },
    },
}
local NAME = "Old Straw"

-- One field of four is his, always the same ones: it goes by the keywords.
local function his(area)
    local sum = 0
    for _, word in area.words do
        sum += word
    end
    return sum % 4 == 0
end

-- `model` is the shape models/scarecrow.glb. Only he has it: whoever else has
-- the looks of row 35 of the game's townspeople keeps them. He stands and
-- walks as that one does, with empty hands.
function arrived(e)
    if e.at.what == "Field" and his(e.at.area) then
        put_person(
            { who = "straw", name = NAME, look = 35, model = "scarecrow" },
            { ahead = 500, aside = -200 }
        )
    end
end

-- this.saved is how many he has had the answer to.
local function riddle()
    return RIDDLES[(this.saved or 0) + 1]
end

function operate(e)
    if e.target.what ~= "Person" or e.target.rule ~= "scarecrow" then
        return
    end
    local r = riddle()
    if r then
        menu({ name = "riddle", speaker = NAME, says = r.says, rows = r.rows })
    else
        say(NAME, "That was the last one, #0. There is only so much straw in a head.")
    end
end

function menu_answered(e)
    local r = riddle()
    if e.menu ~= "riddle" or not e.value or not r then
        return
    end
    if e.value ~= r.right then
        say(NAME, "No, no. Think it over. I stand about in other fields, too.")
        send_away("straw")
        return
    end
    local cat, id, count = table.unpack(r.gift)
    give_item(0, cat, id, count)
    note_item(cat, id, count)
    this.saved = (this.saved or 0) + 1
    say(NAME, riddle() and "Ha! Here, I have no pockets for it. Ask me for another." or "Ha! You have them all.")
end
