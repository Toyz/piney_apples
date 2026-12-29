-- What is in the box: a Resurrect.
local FIND = { 10, 5 }

-- The scout, with the looks of row 41 of the people in the game's towns
-- (battle.npcs).
local function scout(place)
    put_person({ who = "scout", name = "Fenn", look = 41, radius = 260 }, place)
end

-- this.saved is how far it has gone: nothing, then "asked", "shown" and "done".
function arrived(e)
    if e.at.what == "Town" and e.at.town == 0 and this.saved == nil then
        scout({ ahead = 300, aside = 150 })
    elseif e.at.what == "Field" and (this.saved == "asked" or this.saved == "shown") then
        this.saved = "asked"
        scout({ ahead = 300 })
        note("Someone is waiting.")
    end
end

-- Kite comes near the scout, or the scout near him.
function spot_entered()
    if this.saved == nil then
        note("Someone is looking at you.")
    end
end

-- The action button on someone. Every rule hears of it, so a rule looks whether
-- they are its own.
function operate(e)
    if e.target.what ~= "Person" or e.target.rule ~= "scout" then
        return
    end
    if this.saved == nil then
        menu({
            name = "company",
            speaker = "Fenn",
            says = {
                "You go out a lot, don't you, #0? I have found something, but I would not go there alone.",
                "The next field you go to. Shall I come along?",
            },
            rows = { "Come along", "Not now" },
        })
    elseif this.saved == "asked" then
        say("Fenn", "There you are. This way!")
        run_to("scout", { ahead = 900, aside = 350 })
        put_chest({ item = FIND }, { ahead = 900, aside = 200 })
        this.saved = "shown"
    else
        say("Fenn", "Go on, open it.")
    end
end

function menu_answered(e)
    if e.menu == "company" and e.value == "Come along" then
        this.saved = "asked"
        say("Fenn", "I will be there before you.")
        send_away("scout")
    end
end

function item_got(e)
    if this.saved == "shown" and e.from == "Chest" and e.item.cat == FIND[1] and e.item.id == FIND[2] then
        this.saved = "done"
        say("Fenn", "I knew it! Keep it, #0. I only wanted to know.")
        send_away("scout")
    end
end
