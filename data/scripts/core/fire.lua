-- How a fire grows older and goes out (specification/FIRE.md, How fire goes out;
-- game-mechanics/FIRE.md, Fire). Times are in ticks, 20 to a second.

local SOONEST, LATEST = 30, 40 -- from one try to the next: 1.5 to 2 seconds
local OLDEST = 15 -- the age where it stops growing older
local GROWS_OLDER = 1 / 3 -- the chance of it at each try
local BURNS_ANYHOW = 3 -- up to this age it burns whatever is around it
local FARTHEST = 8 -- how many chunks away a player may be for it to go on

-- Asked for a new fire, and again at each of its tries: how many ticks until its
-- next try?
--
-- draw: a random number from 0 up to, but not including, 1
function wait(draw)
  return SOONEST + math.floor(draw * (LATEST - SOONEST + 1))
end

-- Asked at each try of a fire: how old is it from now on? Nothing where it goes out.
--
-- age: how old it is, from 0 to 15
-- fed: whether a block that burns shares a face with it
-- carried: whether the block beneath it is solid
-- apart: how many chunks away the nearest player is; nil where there is none
-- draw: a random number from 0 up to, but not including, 1
function try(age, fed, carried, apart, draw)
  if not apart or apart > FARTHEST then
    return age
  end
  if age > BURNS_ANYHOW and not (fed and carried) then
    return nil
  end
  if draw < GROWS_OLDER then
    return math.min(age + 1, OLDEST)
  end
  return age
end
