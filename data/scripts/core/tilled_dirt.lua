-- How tilled dirt turns wet and dry (specification/BLOCKS.md, Tilled dirt; game-mechanics/CROPS.md,
-- Crops). Times are in ticks, 20 to a second. That it turns back into dirt under a player's feet is
-- in using.lua, `tread`.

local WITHIN = 4 -- how many blocks away water wets it
local PACE = 8 * 20 -- how long wetness and dryness take for each block of distance

-- Asked once: how many blocks away, to the sides and at its own level, is water looked for? At
-- most 4, as a saved world holds the times for no more.
function water_within()
  return WITHIN
end

-- Asked for new tilled dirt, and again when the water near it or its own wetness changes: how many
-- ticks until it turns? Nothing if it stays as it is.
--
-- water.wet: whether it is wet now
-- water.lain: for each distance, from 1 block on, how long water has lain that far away; false
--   where there is none. Counted only while it is dry.
-- water.gone: how long no water has been near; nil while there is some
-- water.last: how far away the nearest water was then; nil if that is not known
-- water.beside: how long tilled dirt beside it has been wet; nil where none is, and for tilled dirt
--   that was there before the water, which only the water itself wets
function wait(_, water)
  if water.wet then
    if not water.gone then
      return nil
    end
    return math.max((water.last or WITHIN) * PACE - water.gone, 1)
  end
  local soonest = water.beside and PACE - water.beside or math.huge
  for blocks, lain in ipairs(water.lain) do
    if lain then
      soonest = math.min(soonest, blocks * PACE - lain)
    end
  end
  if soonest == math.huge then
    return nil
  end
  return math.max(soonest, 1)
end

-- Asked when that time is over: what becomes of it? It gets these states.
function becomes(_, water)
  return { set = { wet = water.wet and "no" or "yes" } }
end
