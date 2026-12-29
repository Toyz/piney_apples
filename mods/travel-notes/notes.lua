-- The areas, the last one first, each { area, visits }: kept with the save.
local notes = this.saved or {}

local SERVERS = { [0] = "Delta", "Theta", "Lambda", "Sigma", "Omega" }

local function same(a, b)
    for i, word in a.words do
        if b.words[i] ~= word then
            return false
        end
    end
    return a.server == b.server
end

local function name(area)
    local words = {}
    for i, n in area.words do
        words[i] = word_text(n) or "..."
    end
    return table.concat(words, " ")
end

function arrived(e)
    -- Out of its dungeon again is no new visit.
    if e.at.what ~= "Field" or (e.from and e.from.what == "Floor") then
        return
    end
    local visits = 1
    for i, note in notes do
        if same(note.area, e.at.area) then
            visits = note.visits + 1
            table.remove(notes, i)
            break
        end
    end
    table.insert(notes, 1, { area = e.at.area, visits = visits })
    while #notes > this.settings.keep do
        table.remove(notes)
    end
    this.saved = notes
end

local function times(n)
    if n == 1 then
        return "once"
    end
    return n .. " times"
end

-- The list, with the cursor on the row `on`.
local function list(on)
    local rows = {}
    for i, note in notes do
        rows[i] = {
            text = name(note.area),
            right = SERVERS[note.area.server],
            help = `You have been there {times(note.visits)}.`,
            value = i,
        }
    end
    menu({ name = "notes", title = "Travel notes", rows = rows, select = on })
end

-- "System" is the START button's menu, on the desktop and on the title page of
-- The World.
function menu_opened(e)
    if e.menu == "System" and #notes > 0 then
        add_row({ text = "Travel notes", help = "The areas you have been to." })
    end
end

function menu_answered(e)
    if e.menu == "System" then
        list(1)
    elseif e.menu == "notes" and e.value then
        local on = e.value
        menu({
            name = "forget",
            text = `{name(notes[on].area)}\nCross it out?`,
            rows = { { text = "No", value = { on = on } }, { text = "Yes", value = { on = on, out = true } } },
        })
    elseif e.menu == "forget" then
        -- Nothing is remembered from one call to the next but this.saved, so
        -- the answer says which it was about.
        local on = e.value and e.value.on or 1
        if e.value and e.value.out then
            table.remove(notes, on)
            this.saved = notes
        end
        if #notes > 0 then
            list(math.min(on, #notes))
        end
    end
end
