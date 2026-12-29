-- A foe has come into the fight: an enemy, a boss, or a boss in its next form.
-- scale_foe says how much of what the game gives it that foe has, in per cent.
function foe_met(e)
    local set = this.settings
    if e.foe.boss and not set.bosses then
        return
    end
    local power = { attack = set.attack }
    scale_foe({ hp = set.hp, protect = set.hp, physical = power, magical = power })
end
