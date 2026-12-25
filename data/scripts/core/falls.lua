-- How falls hurt: that of the player and of every creature, and that of a block that
-- lands on the player (specification/TOOLS-AND-WEAPONS.md, The damage rule;
-- specification/FALLING-BLOCKS.md, The player and falling blocks; game-mechanics/
-- PLAYER.md, Player: falls, air and drowning; game-mechanics/FALLING-BLOCKS.md,
-- Landing damage; game-mechanics/FLUIDS.md, Lava). Heights are in blocks, times in
-- ticks, 20 to a second, and hurts in health points.

local SAFE = 3 -- the highest fall that does not hurt
local EACH_BLOCK = 1 -- the hurt of each whole block beyond it
local LAVA_LEAVES = 1 / 2 -- what a tick in lava leaves of a fall

local LANDING = 2 -- the hurt of a block, for each block it fell
local MOST_LANDING = 40
local BURIED = 1 -- the hurt of being inside a block that landed
local BURIED_EVERY = 10

-- How much a fall of so many blocks hurts the player or a creature that lands.
function fall(blocks)
  return math.max(math.floor(blocks - SAFE), 0) * EACH_BLOCK
end

-- Asked in each tick in lava: how much of a fall of so many blocks still counts?
function fall_in_lava(blocks)
  return blocks * LAVA_LEAVES
end

-- How much a block hurts the player on whom it lands after falling so many blocks.
function block_lands(blocks)
  return math.min(blocks * LANDING, MOST_LANDING)
end

-- Asked in each tick for a player inside a block that landed on them, or inside
-- blocks at the place they returned at: how much does it hurt now, and how long is the last hurt ago?
--
-- since: how long ago the last hurt was, or the player got inside
function buried(since)
  since = since + 1
  if since < BURIED_EVERY then
    return 0, since
  end
  return BURIED, 0
end
