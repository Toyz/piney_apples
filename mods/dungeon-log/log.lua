-- this.saved is kept with the player's save, and with `carries` into the
-- next volume. It is nil until the rule first keeps something.
local log = this.saved or { left = 0, told = 0 }

function dungeon_left(e)
    log.left += 1
    this.saved = log
end

function desktop_entered(e)
    if log.left - log.told < this.settings.every then
        return
    end
    log.told = log.left
    this.saved = log
    -- A mail has a key of its own; the same key again is the same mail.
    deliver("dungeons " .. log.left, {
        title = "Dungeon log",
        from = "Dungeon log",
        text = `You have come out of #Y{log.left} dungeons#W so far.\n\nThe next mail comes in {this.settings.every} more.`,
    })
end
