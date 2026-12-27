-- Twin blades are of two sorts, swords and knives that stand off the fist, nine
-- kinds of each and some in seven looks: the files cwdhsw00 to cwdhsw08 and
-- cwdhkn00 to cwdhkn08, cwdhsw00_1 and so on, with a model for each hand. One
-- that is not on a disc is nothing to it.
local function wooden(file, left, right)
    local own = "MDL_" .. file
    model(file .. "+" .. own .. "l", left)
    model(file .. "+" .. own .. "r", right)
end

function draw()
    for kind = 0, 8 do
        for _, look in { "", "_1", "_2", "_3", "_4", "_5", "_6" } do
            wooden("cwdhsw0" .. kind .. look, "left", "right")
            wooden("cwdhkn0" .. kind .. look, "knife", "knife")
        end
    end
end
