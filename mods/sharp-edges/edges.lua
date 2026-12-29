-- How much harm is done and how fast, in per cent of what the game says. What is told here
-- stands until it is told otherwise, so it is said where Kite arrives, and
-- again as a fight begins, for the settings may have been changed by then.
function arrived()
    local set = this.settings
    scale_harm({ by = "Party", on = "Foes", percent = set.party })
    scale_harm({ by = "Foes", on = "Party", percent = set.foes })
    scale_harm({ by = "Poison", on = "Party", percent = set.poison and 100 or 0 })
    scale_pace({ who = "Party", percent = set.pace })
end

fight_began = arrived
