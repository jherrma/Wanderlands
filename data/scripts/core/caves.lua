-- The caves and ravines of new land (specification/WORLD.md, Caves, Ravines; game-mechanics/WORLD.md,
-- Caves and ravines, Reference heights). As with `land.lua`, only the base game says this, the game
-- asks for it once, and any change changes the land of every seed. The game draws the paths, keeps a
-- roof over them and carves.
--
-- Distances are in blocks and levels count up from 0, the lowest one. Two numbers in braces are the
-- least and the most. `one_in` is one in how many, `one_in_chunks` one in how many chunks.

-- A path goes on by one block at each step.
--
-- A tunnel and a mouth go from one bend into the next, each the other way round than the one before.
-- A bend turns by so many sixteenths of a full turn as `turns` says, one in every `steps`. For each
-- block of half the width it has at least `turns_for_half_width` of these turns, so that nobody sees
-- past it, and at least `steps_for_half_width` steps to each, so that a wide tunnel does not turn
-- into itself. With more steps to a turn than this, for most tunnels or for the widest,
-- there would be straight stretches longer than 16 blocks.
local BENDS = {
  turns = { 5, 10 },
  turns_for_half_width = 0.6,
  steps = { 2, 4 },
  steps_for_half_width = 0.4,
}

local TUNNELS = {
  one_in_chunks = 256,
  length = { 85, 112 },
  -- The levels at which most tunnels start, and those of the others.
  levels = { 8, 47 },
  other_levels = { 48, 180 },
  other_one_in = 4,
  -- Half the width of most tunnels, and of the wide ones.
  half_width = { 1, 3 },
  wide_half_width = { 4, 19 },
  wide_one_in = 8,
  -- The height in quarters of the width, and half of the greatest height.
  height_quarters = { 2, 4 },
  most_half_height = 18,
  -- The share of its width and height that is left at both ends.
  ends = 0.4,
  -- A room at the start.
  room_one_in = 4,
  room_across = { 5, 15 },
  room_high = { 1, 14 },
  bends = BENDS,
  -- Every so many steps it changes from rising to falling or back, by 1 to `steepest` eighths of a
  -- block a step, and its width, and apart from that its height, turn from growing to shrinking
  -- or back, to between `least` and `most` times their size.
  changes_after = { 12, 28 },
  steepest = 2,
  swells = { least = 0.7, most = 1.4 },
}

-- A ravine turns by a sixteenth in one step in `turns_one_in` and climbs or falls otherwise in one in
-- `climbs_one_in`, by at most `steepest` eighths of a block a step.
local RAVINES = {
  one_in_chunks = 256,
  length = { 85, 127 },
  levels = { 10, 72 },
  half_width = { 2, 6 },
  half_depth = { 3, 31 },
  -- The share of its width and of its depth that is left at both ends.
  ends_width = 0.3,
  ends_depth = 0.5,
  turns_one_in = 8,
  climbs_one_in = 12,
  steepest = 1,
  -- A ravine is open to the sky where its top comes this near the surface, its middle lies this deep
  -- and it is this wide, over at least so many steps, with no water this near its sides.
  opens = { within = 6, least_depth = 8, least_half_width = 2, least_steps = 24, from_water = 6 },
}

-- Large open caverns: where a noise value is above `above`. Its boxes are `wide` and `high`.
local CAVERNS = {
  wide = 64,
  high = 24,
  levels = { 8, 56 },
  above = 0.42,
  -- How far they stay below the surface.
  roof = 8,
}

-- Long thin winding caves: where two noise values are both this near 0.
local THIN_CAVES = { wide = 48, high = 24, levels = { 8, 128 }, near = 0.035 }

-- A mouth is a tunnel from the surface down into a large cave.
local MOUTHS = {
  -- At most one in each square of this side, at the first of so many places that suits.
  square = 128,
  tries = 32,
  -- Half its width and height, and how far it falls with each step.
  radius = 2.3,
  falls = 0.5,
  bends = BENDS,
  -- The steps after which it lies under a roof, and its most steps.
  open_steps = 20,
  most_steps = 72,
  -- How many blocks lie over it at least where it is not open to the sky.
  roof = 2,
  -- How many places to stand the cave has at least.
  cave_size = 160,
}

function rules()
  return {
    tunnels = TUNNELS,
    ravines = RAVINES,
    -- The levels between which the middle of a tunnel or ravine stays.
    path_levels = { 1.5, 180 },
    caverns = CAVERNS,
    thin_caves = THIN_CAVES,
    mouths = MOUTHS,
    -- This many blocks under the surface are never carved, but where it is opened on purpose.
    roof = 4,
    -- What a cave leaves is lava up to this level, and air above.
    lava_up_to = 10,
  }
end
