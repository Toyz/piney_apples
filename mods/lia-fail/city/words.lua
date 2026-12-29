-- The city's own keywords (tables/quarantine/words.toml), who tells of them, and
-- the one address that three of them were made for: Crownless Roaring Ring of
-- Fal, the hill the city's stone is from.
local FAL = { "lia-crownless", "lia-roaring", "lia-ring" }
local LAST_SERVER = 4

local TEXTS = {
    America = {
        word = "A keyword: ",
        stone = "Stone of Fal",
        silent = "The stone is silent. It has not seen a king.",
        cries = "It cries out.",
    },
    Japan = {
        word = "キーワード：",
        stone = "ファルの石",
        silent = "石は黙っている。まだ王を見ていない。",
        cries = "石が叫んだ。",
    },
}

local words = {}

-- A keyword for whoever has not got it.
function words.tell(word)
    local n = word and row("area.words." .. word)
    if n and not has_word(n) then
        give_word(n)
        note(TEXTS[this.region].word .. word_text(n))
    end
end

function words.is_fal(area)
    if not area or area.server ~= LAST_SERVER then
        return false
    end
    for k, word in FAL do
        if area.words[k] ~= row("area.words." .. word) then
            return false
        end
    end
    return true
end

function words.make_fal()
    make_area({
        field = "Ruins", weather = "Fine", time = "Night", level = 5, foes = 10, items = 10,
        hills = 2, scenery = 0, circles = 0, floors = 5, rooms = 6, seed = 99,
    })
end

-- A menhir of the game's (`battle.enemies.182`, the same row on both discs),
-- twice as high and as strong as the last ones of the game are.
function words.stand_the_stone()
    local text = TEXTS[this.region]
    put_foe({
        row = 182, who = "stone", name = text.stone, size = 220, colour = { 90, 96, 112 },
        level = 99, hp = 9900, protect = 2800,
        physical = { attack = 620, defence = 999, accuracy = 999 },
        magical = { attack = 500, defence = 800, accuracy = 770 },
    }, { ahead = 2200 })
    note(text.silent)
end

function words.stone_felled(at)
    put_chest({ item = { 0, row("battle.weapon1.lia-cry") } }, at)
    note(TEXTS[this.region].cries)
end

return words
