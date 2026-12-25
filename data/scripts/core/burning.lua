-- How fire, lava and burning hurt the player and every creature (specification/
-- FIRE.md, Fire, the player and creatures; specification/FLUIDS.md, Lava;
-- game-mechanics/FIRE.md, Fire: damage; game-mechanics/FLUIDS.md, Lava). Times
-- are in ticks, 20 to a second, and hurts in health points.

local IN_FIRE = 1 -- the hurt of fire
local IN_LAVA = 4 -- the hurt of lava
local BURNING = 1 -- the hurt of burning
local EVERY = 20 -- from one hurt of burning to the next
local SETS_ALIGHT = 20 -- so long in fire without a break, and one burns
local AFTER_FIRE = 160 -- how long one burns on after fire
local AFTER_LAVA = 300 -- and after lava, which sets alight at once

-- Asked in each tick for everyone who touches fire or lava or burns: how much
-- does it hurt now, how long does the burning last from now on, and how long has
-- the body been in fire? A hurt right after another one does not count: the game
-- sees to that, so fire and lava may hurt in every tick.
--
-- left: how much longer it burns; 0 for one that does not
-- heated: how long it has been in fire without a break
-- fire, lava, water: whether any part of the body touches it
function tick(left, heated, fire, lava, water)
  if fire and not water then
    heated = math.min(heated + 1, SETS_ALIGHT)
  else
    heated = 0
  end

  local hurt = 0
  if water then
    left = 0
  elseif left > 0 then
    left = left - 1
    if left % EVERY == 0 then
      hurt = BURNING
    end
  end

  if fire then
    hurt = IN_FIRE
    if heated == SETS_ALIGHT then
      left = math.max(left, AFTER_FIRE)
    end
  end
  if lava then
    hurt = IN_LAVA
    if not water then
      left = AFTER_LAVA
    end
  end
  return hurt, left, heated
end
