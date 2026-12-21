-- A script that asks for more and more memory while it is loaded.
local pile = {}
while true do
  pile[#pile + 1] = string.rep("x", 1000000) .. #pile  -- each string differs, so none is shared
end
