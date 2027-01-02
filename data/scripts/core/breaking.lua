-- How long blocks take to break (game-mechanics/BREAKING-TIMES.md, Hardness and tool
-- speed, Pause and slowdown). What each block says about breaking is in blocks.lua, and how fast each tool
-- material is in items.lua. The game asks this once for each case, when it has loaded the
-- scripts, and keeps the answers.

local TICKS = 20 -- to a second
local COLLECTING = 15 -- tenths of a second for each point of hardness
local NOT_COLLECTING = 50

-- How many times as long it takes with the feet off the ground, and with the head under
-- water; both count.
local OFF_THE_GROUND = 5
local UNDER_WATER = 5

-- How many ticks pass after a block breaks before the next begins to break, unless the
-- broken one took no more than `NO_PAUSE_UP_TO`, as every block does in creative mode.
local PAUSE = 6
local NO_PAUSE_UP_TO = 1

-- How many ticks a block takes to break; 0 breaks at once.
--
-- hardness: in tenths, so that the time comes out exact
-- speed: how many times faster than the hand; 1 for the hand, and for a tool of a class
--   that is not faster on the block
-- collects: whether what breaks it can collect it
-- creative: whether the player is in creative mode
-- off_ground, under_water: whether their feet are off the ground, and their head under water
function break_time(hardness, speed, collects, creative, off_ground, under_water)
  if creative then
    return 0
  end
  local tenths = collects and COLLECTING or NOT_COLLECTING
  local slower = (off_ground and OFF_THE_GROUND or 1) * (under_water and UNDER_WATER or 1)
  return math.ceil(hardness * tenths * slower * TICKS / (100 * speed))
end

-- How long is the pause after a block, and up to how many ticks of breaking is there none?
function pause()
  return PAUSE, NO_PAUSE_UP_TO
end
