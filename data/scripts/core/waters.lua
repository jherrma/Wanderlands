-- The rivers, lakes and oases of new land (specification/WORLD.md, Terrain; specification/BIOMES.md,
-- Desert; game-mechanics/WORLD.md, Rivers, Lakes; game-mechanics/BIOMES.md, Oases). As with
-- `land.lua`, only the base game says this, the game asks for it once, and any change changes the
-- land of every seed. The game finds the way of the water and the places that suit a lake.
--
-- Distances and depths are in blocks. Two numbers in braces are the least and the most.

-- One point lies in each square of the map, and water runs from point to point, always down, until
-- it reaches the sea or a place with no lower one around it, where it ends in a lake.
local RIVERS = {
  -- The side of the squares, and how far a point lies from the middle of its square at most, as a
  -- share of the side.
  square = 192,
  spread = 0.3,
  -- A point carries a river when this many points lie above it on its longest course, and the river
  -- is widest from the second number on.
  points_above = { 1, 4 },
  half_width = { 4.5, 8 },
  -- Where a river begins: half its width there, and over which share of the first stretch it widens.
  spring = { half_width = 2, widens_over = 0.4 },
  -- Half the width of the lake in which a river ends.
  end_lake = { 14, 40 },
  -- How far wide and small bends move a river to the side, and how many blocks a bend and the one
  -- back take.
  bends = { by = 40, cycle = 384 },
  small_bends = { by = 9, cycle = 128 },
  -- How deep its middle lies under the water.
  depth = 4,
  -- How far above the water the land begins beside it, as a share of a block.
  above_water = 0.4,
  -- Over how many blocks the land rises to the height it would have without the river.
  rise = 48,
  -- Weirdness at the edge of a river, and over how many blocks it goes from there to its own value,
  -- so that hills stand back.
  weirdness = 0.05,
  valley = 160,
  -- How much mountain ranges turn the water away.
  away_from_ranges = 0.3,
  -- No cave opens this near a river.
  beside = 4,
}

-- square: the side of the squares in each of which up to `places` places are tried. Many of them do
--   not suit: one lake or oasis is left in a square, more or less
-- radius: how far the water comes from its middle at most. The shore lies between half and all of it
-- stretch: how many times longer than wide it can be
-- depth: how deep the water is at most
local LAKES = {
  square = 128,
  places = 24,
  radius = { 13, 48 },
  stretch = 1.6,
  depth = { 3, 9 },
  -- A lake is one block deeper than the least for so many blocks of its radius.
  deeper_every = 9,
  -- How uneven the shore may be: `uneven` blocks, and for each block of the radius `slope` more, or
  -- `slope_high` in a place that lies above the level `high`.
  uneven = 3,
  slope = 0.25,
  slope_high = 0.8,
  high = 88,
}

local OASES = {
  square = 256,
  places = 3,
  radius = { 4, 8 },
  stretch = 1.3,
  depth = { 1, 3 },
  -- How uneven the ground may be.
  uneven = 4,
  -- How wide the green ring around the pool is, and how many blocks its ragged edge takes from
  -- narrow to wide and back.
  ring = { 3, 8 },
  ring_cycle = 10,
}

function rules()
  return {
    rivers = RIVERS,
    lakes = LAKES,
    oases = OASES,
    -- No lake lies, and no river ends, where the temperature is this high: a little less than in the
    -- desert, so that no lake reaches into it.
    lakes_below_temperature = 0.55 - 0.1,
    -- How far two lakes or oases stay apart, and how far from a river.
    apart = 12,
    from_river = 16,
    -- The land this near the water is never lower than it.
    shore = 4,
    -- Over how many blocks the land around rises or falls to its own height: `bend_least`, and
    -- `bend_each` more for each block that it lies higher or lower, but no more than `bend_most`.
    bend_least = 12,
    bend_each = 1.5,
    bend_most = 40,
    above_water = 0.4,
    -- The water gets a block deeper every so many blocks from the shore.
    deeper_every = 2.5,
    -- How much of the radius the outline moves in and out, how many blocks that takes, and above
    -- which value of the same noise the shore of a lake is sandy.
    outline = { share = 0.25, cycle = 48, sandy_above = 0 },
  }
end
