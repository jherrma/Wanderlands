-- Run in every script's state before the script. A text of a table, a function
-- or another thing that has no text of its own tells its type, not where it lies
-- in memory, which differs from one start of the game to the next.
local text_of, format, find = tostring, string.format, string.find
local type_of, choose, unpack_all = type, select, table.unpack
local with_address = { table = true, ["function"] = true, userdata = true, thread = true, buffer = true }

function tostring(...)
  if choose("#", ...) == 0 then
    return text_of()
  end
  local thing = ...
  local text = text_of(thing)
  if with_address[type_of(thing)] and find(text, "^.-: 0x%x+$") then
    return type_of(thing)
  end
  return text
end

local steady = tostring
-- Also what `...` in back quotes calls.
function string.format(form, ...)
  local count, things = choose("#", ...), { ... }
  for i = 1, count do
    if with_address[type_of(things[i])] then
      things[i] = steady(things[i])
    end
  end
  return format(form, unpack_all(things, 1, count))
end
