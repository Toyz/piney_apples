-- Every frame the map is about to be drawn. e.map is "Town", "Field" or
-- "Dungeon"; e.hidden lists the marks the map leaves out.
function map_drawn(e)
    if e.map == "Dungeon" and not this.settings.dungeons then
        return
    end
    for i, mark in e.hidden do
        if mark.what == "Thing" and mark.object == "Portal" then
            reveal(i)
        end
    end
end
