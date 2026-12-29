-- The address: Lonely, Distant, White Devil, on the first server. Keywords go
-- by their numbers, as their words are others on a Japanese disc.
local WORDS = { 10, 24, 31 }
local SERVER = 0
-- What it leaves: a book, Sealore.
local LEAVES = { 12, 19 }

local function here(area)
    return area.server == SERVER and table.concat(area.words, " ") == table.concat(WORDS, " ")
end

-- The words as this disc has them.
local function address()
    local words = {}
    for i, n in WORDS do
        words[i] = word_text(n)
    end
    return table.concat(words, " ")
end

-- The foe of the game that comes nearest to `level` from below: a table of its
-- numbers.
local function match(level)
    local found, row = nil, 0
    local foe = game_table("battle.enemies.0.param")
    while foe do
        if foe.base.level <= level and (not found or foe.base.level > found.base.level) then
            found = foe
        end
        row += 1
        foe = game_table("battle.enemies." .. row .. ".param")
    end
    return found
end

-- The Grand Cold's looks and spells, and the strength of a foe that suits Kite,
-- at three times its HP.
local function devil(level)
    local like = match(level)
    local able = like.elm.battle_ability
    return {
        row = 24,
        who = "devil",
        name = "White Devil",
        size = 170,
        level = level,
        hp = like.max_hp * 3,
        protect = like.max_pp,
        physical = { attack = able.p_atk, defence = able.p_def, accuracy = able.p_hit, evasion = able.p_eva },
        magical = { attack = able.m_atk, defence = able.m_def, accuracy = able.m_hit, evasion = able.m_eva },
    }
end

-- The address is made into an area: as the Chaos Gate shows it, and again as
-- the party goes there, so what is made here has to be the same both times.
function area_made(e)
    if here(e.area) then
        make_area({
            field = "Ice",
            weather = "HeavySnow",
            time = "Night",
            corrupted = true,
            level = math.min(5, math.ceil(character(0).level / 20)),
            hills = 0,
            scenery = 0,
            floors = 1,
            rooms = 3,
            seed = 31,
        })
    end
end

-- Its words on the gate's pages.
function area_named(e)
    if here(e.area) then
        colour({ 88, 108, 128 })
    end
end

-- this.saved is how far it has gone: nothing, "told", "done".
function arrived(e)
    if e.at.what == "Town" and this.saved == nil then
        for _, n in WORDS do
            give_word(n)
        end
        deliver("address", {
            title = "Always night there",
            from = "???",
            text = "I only went to see where it leads.\n\n#Y" .. address() .. "#W\n\n"
                .. "It is snowing and the sun does not come up. There is something in the snow.",
        })
        this.saved = "told"
    elseif e.at.what == "Field" and here(e.at.area) then
        -- Snow so thick that one does not see far.
        air({ near = 300, far = 3600, most = 100, colour = { 58, 78, 84 }, sky = 85 })
        if this.saved == "told" then
            put_foe(devil(character(0).level + 2), { ahead = 1600 })
            -- Heard before it is seen.
            play_sound({ sound = "white-devil-howl", at = "devil", reach = 4500, loops = true })
            note("There is something in the snow.")
        end
    end
end

function foe_felled(e)
    if e.foe.rule == "white_devil" and e.foe.who == "devil" then
        stop_sound("white-devil-howl")
        put_chest({ item = LEAVES }, e.foe.pos)
        this.saved = "done"
    end
end
