-- The game's bodies by their files, and who is in each: a shape in the folder
-- `models`, and the switch of the same name.
local WHO = {
    ctu1body = "kite",
    chb1body = "blackrose",
    cbu1body = "balmung",
    cbu3body = "mia",
    cwm1body = "elk",
    cwm2body = "helba",
}

function draw()
    for body, name in WHO do
        if this.settings[name] then
            model(body, name)
        end
    end
end
