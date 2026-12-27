-- What the mod says, in the language of the disc: `text`, and in it the numbers
-- after it where it has room for them.
local JAPANESE = require("japanese")

return function(text, ...)
    local said = this.region == "Japan" and JAPANESE[text] or text
    if select("#", ...) > 0 then
        said = string.format(said, ...)
    end
    return said
end
