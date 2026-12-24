-- Where the lighter starts a fire, when lava does, and how a fire spreads, burns blocks
-- down, grows older and goes out (specification/FIRE.md; game-mechanics/FIRE.md). Times are
-- in ticks, 20 to a second. A `draw` is a random number from 0 up to, but not including, 1.

local SOONEST, LATEST = 30, 40 -- from one try to the next: 1.5 to 2 seconds
local OLDEST = 15 -- the age where it stops growing older
local GROWS_OLDER = 1 / 3 -- the chance of it at each try
local BURNS_ANYHOW = 3 -- up to this age it burns whatever is around it
local FARTHEST = 8 -- how many chunks away a player may be for it to go on
local ASIDE, BELOW, ABOVE = 1, 1, 4 -- how many blocks away it spreads
local LAVA_SOONEST, LAVA_LATEST = 30, 40 -- from one try of lava to the next: 1.5 to 2 seconds
local LAVA_LIGHTS = 1 / 10 -- the chance of a place near it at each try

-- Asked when the lighter is used on a block: does a fire start in the empty place
-- beside it? Used on a fire it starts no other, so a button held on lights one.
--
-- on_fire: whether it was used on a fire
-- carried: whether the block beneath the place is solid
-- fed: whether a block that burns shares a face with the place
function lights(on_fire, carried, fed)
  return not on_fire and (carried or fed)
end

-- Asked when a world is entered, and again at each try of lava to start fires: how many
-- ticks until its next try?
function lava_wait(draw)
  return LAVA_SOONEST + math.floor(draw * (LAVA_LATEST - LAVA_SOONEST + 1))
end

-- Asked at each try, for each lava block and each empty place just above it or one block to
-- the side of that, next to a block that burns: does the place catch fire?
function lava_lights(draw)
  return draw < LAVA_LIGHTS
end

-- Asked for a new fire, and again at each of its tries: how many ticks until its
-- next try?
function wait(draw)
  return SOONEST + math.floor(draw * (LATEST - SOONEST + 1))
end

-- Asked first at each try of a fire: does it burn at all? If not, the try does nothing.
--
-- apart: how many chunks away the nearest player is; nil where there is none
function burns(apart)
  return apart ~= nil and apart <= FARTHEST
end

-- Asked next: how old is it from now on? Nothing where it goes out.
--
-- age: how old it is, from 0 to 15
-- fed: whether a block that burns shares a face with it
-- carried: whether the block beneath it is solid
function try(age, fed, carried, draw)
  if age > BURNS_ANYHOW and not (fed and carried) then
    return nil
  end
  if draw < GROWS_OLDER then
    return math.min(age + 1, OLDEST)
  end
  return age
end

-- Asked next: how many blocks to the side, down and up does it reach?
function reaches()
  return ASIDE, BELOW, ABOVE
end

-- Asked for each empty place it reaches that is next to a block that burns: does the
-- place catch fire?
--
-- age: how old the fire is, from 0 to 15
-- spread: the highest `spread` of the blocks next to the place
-- above: how many blocks above the fire the place is; below 0 for one beneath it
function catches(age, spread, above, draw)
  local chance = (spread + 40) / (age + 30)
  local base = 100 * math.max(above, 1)
  return math.floor(draw * (base + 1)) <= chance
end

-- Asked last, for each block that burns and shares a face with it: is the block burnt
-- down now?
--
-- burn: the `burn` of the block
function burns_down(burn, draw)
  return draw < burn / 200
end
