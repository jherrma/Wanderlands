-- How crops grow (specification/BLOCKS.md, Crops; game-mechanics/CROPS.md, Crops). Times are in
-- ticks, 20 to a second. What a `block` can be asked is explained in TOOLS.md, Scripting.

local LEAST_GROWTH, MOST_GROWTH = 10 * 60 * 20, 15 * 60 * 20 -- from planting to grown
local GROWN = 7 -- the last growth stage; a planted crop is at 0

-- Asked once: where does a crop grow? Its wait stands still everywhere else, and goes on from
-- there later.
--
-- light: the least light level
-- below: the block it stands on, and the states that one must have
function grows_where()
  return {
    light = 9,
    below = { block = "wanderlands:block:tilled_dirt", states = { wet = "yes" } },
  }
end

-- Asked for a crop where it grows, once and again when it is another block or at another stage:
-- how many ticks does it wait at this stage? Nothing for one that is grown. The ticks it has
-- waited already count. A field does not ripen all at once: each place has a time of its own.
function wait(block)
  if block:state("growth_stage") >= GROWN then
    return nil
  end
  local whole = LEAST_GROWTH + block:own_draw(MOST_GROWTH - LEAST_GROWTH + 1)
  return whole // GROWN
end

-- Asked when it has waited that long: what becomes of it? It gets these states.
function becomes(block)
  return { set = { growth_stage = block:state("growth_stage") + 1 } }
end
