---@meta
-- What a script of a mod has, for the Lua language server: nothing here is run.
-- `piney-apples --start 1 -- --mod-names FOLDER` writes it anew. The page it
-- is made from: https://github.com/Toyz/piney_apples/blob/main/docs/port/mods.md

---@class This
---@field settings table<string, any> the rule's settings: true or false, a number, or a choice's name
---@field game integer 1 Infection, 2 Mutation, 3 Outbreak, 4 Quarantine
---@field region "America"|"Japan"
---@field saved any what the rule remembers with the player's save; nil until it is set
---@field run any the same for as long as the game runs: a load clears it
---@field on boolean false when the rule is switched off and still has something under way

---What is kept from one call to the next, and what the rule may know.
---@type This
this = nil

---Writes a line in the game's console and in the log, a table with what is in it.
---@param ... any
function print(...) end

---The same, marked as a warning.
---@param ... any
function warn(...) end

---What a file of the mod says: a table or a list for `.toml` and `.json`, else its text.
---@param file string
---@return any
function read(file) end

---A thing's place, `at`, as a number.
---@param bits number
---@return number
function coord(bits) end

-- What the game's Lua, which is Luau, has beside the usual libraries.

---@param s string
---@param apart string? "," if left out
---@return string[]
function string.split(s, apart) end

---The place of `value` in a list, nil where it is not there.
---@param list any[]
---@param value any
---@param from number?
---@return number?
function table.find(list, value, from) end

---@param t table
function table.clear(t) end

---@generic T: table
---@param t T
---@return T
function table.clone(t) end

---@param count number
---@param value any
---@return any[]
function table.create(count, value) end

---@param n number
---@param least number
---@param most number
---@return number
function math.clamp(n, least, most) end

---@param n number
---@return number
function math.round(n) end

---@param n number
---@return number -1, 0 or 1
function math.sign(n) end
