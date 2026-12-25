-- How long the player and every creature can do without what they breathe
-- (specification/FLUIDS.md, Air under water; specification/MOBS.md, Air;
-- game-mechanics/PLAYER.md, Player: falls, air and drowning; game-mechanics/
-- CREATURES.md, Health and air). Times are in ticks, 20 to a second, and hurts in
-- health points.

-- A full supply of air, in units: a whole number of them for each tick of both
-- times below.
local FULL = 1200
local LASTS = 300 -- a full supply under water
local REFILLS = 80 -- an empty supply out of it
local HURTS = 2 -- one hit of drowning
local EVERY = 20 -- the least time from one hit of drowning to the next
local OUT_OF_WATER = 160 -- so long a creature of the water lives out of it

-- Asked in each tick for the player and the creatures of the land that are under
-- water or have not all their air: how much air is left, how long is the last hit
-- ago, and how much does drowning hurt now?
--
-- units: the air that is left
-- since: how long the last hit of drowning is ago; EVERY for longer
-- under_water: whether the eyes, or a creature's head, are under water
function breathe(units, since, under_water)
  since = math.min(since + 1, EVERY)
  if not under_water then
    return math.min(units + FULL / REFILLS, FULL), since, 0
  end
  units = math.max(units - FULL / LASTS, 0)
  -- The first hit comes in the tick the air runs out.
  if units > 0 or since < EVERY then
    return units, since, 0
  end
  return units, 0, HURTS
end

-- Whether a creature of the water dies that has been out of it for so many ticks.
function dies_out_of_water(ticks)
  return ticks >= OUT_OF_WATER
end
