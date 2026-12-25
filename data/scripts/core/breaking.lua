-- How long blocks take to break (game-mechanics/BREAKING-TIMES.md, Hardness and tool
-- speed). What each block says about breaking is in blocks.lua, and how fast each tool
-- material is in items.lua. The game asks this once for each case, when it has loaded the
-- scripts, and keeps the answers.

local TICKS = 20 -- to a second
local COLLECTING = 15 -- tenths of a second for each point of hardness
local NOT_COLLECTING = 50

-- How many ticks a block takes to break; 0 breaks at once.
--
-- hardness: in tenths, so that the time comes out exact
-- speed: how many times faster than the hand; 1 for the hand, and for a tool of a class
--   that is not faster on the block
-- collects: whether what breaks it can collect it
-- creative: whether the player is in creative mode
function break_time(hardness, speed, collects, creative)
  if creative then
    return 0
  end
  local tenths = collects and COLLECTING or NOT_COLLECTING
  return math.ceil(hardness * tenths * TICKS / (100 * speed))
end
