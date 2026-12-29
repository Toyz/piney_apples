-- The number of the keyword tables/words.toml adds. It is another with other
-- mods in use, so it is asked for each time and never kept.
local function lantern()
    return row("area.words.lantern")
end

function arrived(e)
    if e.at.what == "Town" and not has_word(lantern()) then
        give_word(lantern())
        deliver("lantern", {
            title = "A word for you",
            from = "???",
            text = "Here is a keyword nobody has on their list.\n\n#Y" .. word_text(lantern()) .. "#W\n\n"
                .. "It is the second of the three. Put any two around it. Wherever you end up, "
                .. "the sun is down, and somebody has left the lights on.",
        })
    end
end

function area_made(e)
    if e.area.words[2] == lantern() then
        make_area({ time = "Night" })
    end
end
