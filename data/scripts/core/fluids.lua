-- How water and lava spread, what they do to the blocks in their way and what comes of it when
-- they meet (specification/FLUIDS.md; game-mechanics/FLUIDS.md, Water, Lava). Times are in ticks,
-- 20 to a second. The game asks every function here once for each case there is, when it has
-- loaded the scripts, and keeps the answers: a flood changes so many places in a tick that asking
-- for each of them would hold the game up.
--
-- `fluid` is one of the names in SPREADS. The level of a fluid tells how far it is from the still
-- fluid that feeds it: 0 for still fluid, 1 to 7 for fluid that flows, 8 for fluid that falls
-- straight down. What the numbers mean is fixed, since saved worlds hold them and the game draws
-- fluids and moves bodies in them by it.

local STILL, FALLING = 0, 8

-- pace: ticks from one block to the next
-- reach: how many blocks to the side it comes on flat ground
-- step: how much its level grows with each of them
local SPREADS = {
  water = { pace = 5, reach = 7, step = 1 },
  lava = { pace = 30, reach = 3, step = 2 },
  -- Lava in the hot underworld, which is not in the game yet.
  hot_lava = { pace = 10, reach = 7, step = 1 },
}

-- How many ticks after a change beside it does the fluid move?
function pace(fluid)
  return SPREADS[fluid].pace
end

-- What happens when the fluid comes to the place of this block?
--
-- "stop"   the block keeps its place and stops it
-- "take"   it takes the place, and the block is gone and gives nothing
-- "sweep"  it takes the place, and the block gives what the hand gets of it
--
-- block.id: nil for a block that no script defines, as one of a mod that is gone. Air is asked
--   about too, a fluid never
-- block.replaceable, block.swept_away: what it says in blocks.lua
function enters(fluid, block)
  if fluid == "water" then
    return block.swept_away and "sweep" or "stop"
  end
  return block.replaceable and "take" or "stop"
end

-- Where does the fluid go from its place?
--
-- "down"     into the place below it, where it falls
-- "sides"    into the places beside it that it can enter
-- "nowhere"  it stays in its place
--
-- Only fluid that goes to the sides feeds what is beside it.
--
-- below: what is in the place below it: "open" for one it can enter, "blocked" for a block that
--   stops it, "still", "flowing" or "falling" for the same fluid, "other" for the other fluid,
--   "outside" where the world ends
function goes(fluid, below)
  if below == "open" or below == "flowing" then
    return "down"
  elseif below == "falling" then
    return "nowhere"
  end
  return "sides"
end

-- Which level, from 1 to 7, does the fluid have one block to the side of fluid of the level
-- `level`? nil where it does not come that far. A fall starts the count again.
function level_beside(fluid, level)
  local spreads = SPREADS[fluid]
  if level == FALLING then
    level = STILL
  end
  local beside = level + spreads.step
  if beside <= spreads.reach * spreads.step then
    return beside
  end
end

-- Asked for fluid that is not still and does not turn still: which level does it have from now
-- on? nil for none: it dries up and leaves air.
--
-- level: its level so far
-- above: whether the same fluid is above it. The game does not look beside it then
-- beside: the lowest level that the same fluid beside it gives it (level_beside); nil for none
function level_fed(fluid, level, above, beside)
  if above then
    return FALLING
  elseif fluid == "water" and level ~= FALLING and beside and beside > level then
    -- Fed only from farther away than before: what fed it is gone.
    return nil
  end
  return beside
end

-- Does flowing fluid turn into still fluid?
--
-- still_beside: how many of the four places beside it hold still fluid of its kind
-- below: as for `goes`
function turns_still(fluid, still_beside, below)
  return fluid == "water" and still_beside >= 2 and (below == "blocked" or below == "still")
end

-- Asked for lava that has water beside it or above it: which block does the lava become? nil
-- where it stays lava.
--
-- still: whether the lava is still lava
-- beside, above: whether there is water at one of its sides, and on its top
function lava_becomes(still, beside, above)
  if still then
    return "wanderlands:block:obsidian"
  elseif beside then
    return "wanderlands:block:cobblestone"
  end
end

-- Asked for water with lava above it: which block does the water become when the lava comes to
-- move? nil where it stays water.
--
-- still: whether the lava is still lava
function water_under_lava_becomes(still)
  if not still then
    return "wanderlands:block:stone"
  end
end
