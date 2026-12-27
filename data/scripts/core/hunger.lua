-- The hunger bar, saturation and exhaustion of a player, and what they do to the
-- player's health: how hunger falls, starving, healing and eating (specification/
-- FOOD-AND-HUNGER.md; specification/DIFFICULTY.md, Hunger, Health regeneration;
-- game-mechanics/FOOD.md; game-mechanics/PLAYER.md, Player: health and healing).
-- Times are in ticks, 20 to a second; the bar, saturation and health are in points.
-- A difficulty is "peaceful", "easy", "medium" or "hard", or nil where there is no
-- world to have one.

-- Exhaustion is counted in units, so that every number below is a whole one: this
-- many are 1.0 of exhaustion.
local ONE = 3000

local FULL = 20 -- the points of a full hunger bar
local MOST_SATURATION = 10
local SATURATION_POINT = 2 * ONE -- the exhaustion that uses up a point of saturation
local HUNGER_POINT = 4 * ONE -- and a point of the bar, once saturation is empty
local EACH_TICK = 4 * ONE / 1200 -- time adds 4.0 in 60 seconds

-- The exhaustion of what a player does; of running and swimming, for each block.
local WORK = {
  run = ONE / 10,
  swim = ONE / 100,
  jump = ONE / 20,
  running_jump = ONE / 5, -- in place of the plain jump
  break_block = ONE / 200,
  hit = ONE / 10,
}

local STARVES_EVERY = 80
local STARVING_HURTS = 1
-- The health at which starving stops; none on peaceful, where it never hurts.
local STARVES_DOWN_TO = { easy = 10, medium = 0, hard = 0 }

local HEALS_FROM = 18 -- the bar from which a player heals
local FED_HEALS_EVERY = 80
local FAST_HEALS_EVERY = 10 -- with a full bar and saturation, and on peaceful
local HEALS = 1
local HEALING_COSTS = 6 * ONE -- the exhaustion of each time

local EATING_LASTS = 32

-- The exhaustion a player gets from doing this, one of the names in WORK.
function work(deed)
  return WORK[deed]
end

-- Asked in each tick for every player: what is left of the bar, of saturation and
-- of the exhaustion that is not spent yet?
--
-- worked: the exhaustion of what the player did since the last tick
-- creative: whether the player is in creative mode
function exhaust(points, saturation, exhaustion, worked, creative, difficulty)
  if creative or difficulty == "peaceful" then
    return points, saturation, exhaustion
  end
  exhaustion = exhaustion + EACH_TICK + worked
  local from_saturation = math.min(exhaustion // SATURATION_POINT, saturation)
  exhaustion = exhaustion - from_saturation * SATURATION_POINT
  local from_bar = exhaustion // HUNGER_POINT
  exhaustion = exhaustion - from_bar * HUNGER_POINT
  return math.max(points - from_bar, 0), saturation - from_saturation, exhaustion
end

-- Asked in each tick for a player whose bar is empty: how much does starving hurt
-- now, and for how long has the player starved without being hurt?
function starve(ticks, health, difficulty)
  ticks = ticks + 1
  if ticks < STARVES_EVERY then
    return 0, ticks
  end
  local floor = STARVES_DOWN_TO[difficulty or "peaceful"]
  if not floor then
    return 0, 0
  end
  return math.clamp(health - floor, 0, STARVING_HURTS), 0
end

-- Asked in each tick for a living player who has not all their health: how much
-- comes back now, for how long has the player been healing since, and how much
-- exhaustion does it cost?
--
-- no_air: whether the player is under water with no air left
function heal(ticks, points, saturation, no_air, difficulty)
  local every
  if no_air or not difficulty then
    return 0, 0, 0
  elseif difficulty == "peaceful" or (points == FULL and saturation > 0) then
    every = FAST_HEALS_EVERY
  elseif points >= HEALS_FROM then
    every = FED_HEALS_EVERY
  else
    return 0, 0, 0
  end
  ticks = ticks + 1
  if ticks < every then
    return 0, ticks, 0
  end
  return HEALS, 0, HEALING_COSTS
end

-- For how many ticks a player with this bar eats one item of food; nil for one who
-- cannot start to eat.
function eating_lasts(points)
  if points >= FULL then
    return nil
  end
  return EATING_LASTS
end

-- The bar and saturation after eating a food that gives so many points.
function eat(points, saturation, food)
  return math.min(points + food, FULL), math.min(saturation + food, MOST_SATURATION)
end

-- Asked for every player when somebody sets the world to this difficulty: the bar and saturation
-- after it.
function difficulty_set(points, saturation, difficulty)
  if difficulty == "peaceful" then
    return FULL, MOST_SATURATION
  end
  return points, saturation
end
