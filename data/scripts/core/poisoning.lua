-- The poisoning of a player by raw food (specification/FOOD-AND-HUNGER.md, Food;
-- game-mechanics/FOOD.md, Food: values, Poisoning). Which foods can poison is in
-- items.lua. Times are in ticks, 20 to a second, and hurts in health points.

local ONE_MEAL_IN = 4 -- so many poison
local LASTS = 100
local EVERY = 25 -- from one hurt to the next, the last at the end
local HURTS = 1
local LEAST_HEALTH = 1 -- it never takes health below this

-- For how long a player is poisoned from now on who ate a food that can poison.
--
-- left: how much longer the player is poisoned already; 0 for one who is not
-- one_in(n): true once in n times on average
function ate(left, one_in)
  if one_in(ONE_MEAL_IN) then
    return LASTS
  end
  return left
end

-- Asked in each tick for a player who is poisoned: how much does it hurt now, and
-- how much longer does it last?
function tick(left, health)
  left = left - 1
  if left % EVERY ~= 0 then
    return 0, left
  end
  return math.clamp(health - LEAST_HEALTH, 0, HURTS), left
end
