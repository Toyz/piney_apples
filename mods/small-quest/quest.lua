-- A riddle by mail, an item used in the right place, a gift. What the quests
-- are is in quests.toml; this is how they go.
local place = require("lib/place")
local QUESTS = read("quests.toml").quest
-- Who writes: a picture in the folder textures.
local STRANGER = "small-quest-stranger"

-- `this.saved` is { n = which quest, step = "asked" or "solved" }.
local function now()
    local at = this.saved or { n = 1 }
    return QUESTS[at.n], at
end

function desktop_entered(e)
    local quest, at = now()
    if not quest or at.step or e.areas < quest.areas then return end
    for _, word in quest.words do give_word(word) end
    deliver("quest " .. at.n, {
        title = quest.title,
        from = "???",
        photo = STRANGER,
        text = string.format(quest.text, place.name(quest.words)),
    })
    this.saved = { n = at.n, step = "asked" }
end

-- Kite, or one of the party, has used an item.
function item_used(e)
    local quest, at = now()
    if not quest or at.step ~= "asked" or e.member ~= 0 then return end
    if e.item.cat ~= quest.use.cat or e.item.id ~= quest.use.id then return end
    if not place.is(e.at, quest.words) then return end
    if gold() < quest.fee then
        note(quest.poor)
        return
    end
    local gift = quest.gift
    give_gold(-quest.fee)
    give_item(0, gift.cat, gift.id, gift.count)
    note_item(gift.cat, gift.id, gift.count)
    if place.wears(0, quest.wearing) then
        raise(0, quest.stat, quest.by)
        note(quest.more)
    end
    this.saved = { n = at.n, step = "solved" }
end

-- A word of thanks with the next mail that is read, and on to the next quest.
function mail_read(e)
    local quest, at = now()
    if not quest or at.step ~= "solved" then return end
    deliver("thanks " .. at.n, { title = "Thank you", from = "???", photo = STRANGER, text = quest.thanks })
    this.saved = { n = at.n + 1 }
end
