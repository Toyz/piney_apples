-- The other cheats, the port's and other mods': rules with a switch and settings,
-- as the launcher's Rules page has them, and kept as it keeps them.
local page = {}

-- A number's list has about so many rows.
local STEPS = 100

-- The cheat of this id, and its setting of this name.
local function find(id, name)
    for _, r in rules() do
        if r.id == id then
            for _, s in r.settings do
                if s.name == name then
                    return r, s
                end
            end
            return r
        end
    end
end

local function on_off(on)
    return on and "On" or "Off"
end

local function label(s)
    if s.kind == "Switch" then
        return on_off(s.value)
    elseif s.kind == "Choice" then
        for _, c in s.choices do
            if c.name == s.value then
                return c.label
            end
        end
    end
    return tostring(s.value)
end

function page.title(about)
    return about[1] and "Cheat" or "Other cheats"
end

function page.rows(path, about)
    local rows = {}
    if not about[1] then
        for _, r in rules() do
            if r.cheat and r.id ~= "cheats" then
                table.insert(rows, { text = r.name, right = on_off(r.on), help = r.about, value = path .. "/" .. r.id })
            end
        end
        return rows
    end
    local r, s = find(about[1], about[2])
    if s and s.kind == "Number" then
        for n = s.from, s.to, math.max(s.step, math.ceil((s.to - s.from) / STEPS / s.step) * s.step) do
            table.insert(rows, { text = tostring(n), help = s.help, value = { set = s.name, to = n } })
        end
    elseif s then
        for _, c in s.choices do
            table.insert(rows, { text = c.label, help = s.help, value = { set = s.name, to = c.name } })
        end
    elseif r then
        rows[1] = { text = r.name, right = on_off(r.on), help = r.about, value = { switch = true } }
        for _, s in r.settings do
            -- A switch is turned where it stands, the others have a list.
            local value = if s.kind == "Switch" then { turn = s.name } else path .. "/" .. s.name
            table.insert(rows, { text = s.label, right = label(s), help = s.help, value = value })
        end
    end
    return rows
end

function page.done(what, about)
    local r, s = find(about[1], what.turn)
    if what.switch then
        switch_rule(r.id, not r.on)
    elseif what.turn then
        set_rule(r.id, s.name, not s.value)
    else
        set_rule(r.id, what.set, what.to)
    end
end

return page
