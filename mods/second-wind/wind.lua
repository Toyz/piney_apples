-- The fight is over. e.party has Kite and those with him, each with their
-- number (id), name, hp, max_hp, sp and max_sp; hp is 0 for one who is down.
function fight_ended(e)
    local share = this.settings.share / 100
    for _, who in e.party do
        if who.hp > 0 then
            heal(who.id, math.ceil(who.max_hp * share), math.ceil(who.max_sp * share))
        elseif this.settings.raise then
            revive(who.id)
        end
    end
end
