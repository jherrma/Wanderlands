-- The shape of new land, its biomes and the blocks of its surface (specification/WORLD.md, Terrain;
-- specification/BIOMES.md; game-mechanics/WORLD.md, Terrain height, Noise scales;
-- game-mechanics/BIOMES.md, Terrain parameters). Only the base game says this. The game asks for it
-- once, when it has loaded the scripts, and makes the land with these numbers on many threads.
-- What the game does with them, such as drawing the noise and adding up a height, is in its code.
--
-- Any change here changes the land of every seed: chunks of a saved world that are made later no
-- longer fit the ones beside them.
--
-- Levels count up from 0, the lowest one. Noise values go from -1 to 1. Two numbers in braces are
-- where something begins and where it is whole, or the least and the most of it.

local GRASS = "wanderlands:block:grass_block"
local DIRT = "wanderlands:block:dirt"
local SAND = "wanderlands:block:sand"
local GRAVEL = "wanderlands:block:gravel"
local STONE = "wanderlands:block:stone"

-- Continentalness below which a place is sea, and from which it is inland. The coast lies between.
local SEA_BELOW = -0.19
local INLAND_FROM = -0.11

-- The biomes, tried from the top: a place gets the first one whose conditions all hold. The last
-- one has none, so that every place has a biome. A condition holds from `from` up to, but not at,
-- `below`; one of the two may be left out.
local BIOMES = {
  { biome = "ocean", continentalness = { below = SEA_BELOW } },
  { biome = "desert", temperature = { from = 0.55 } },
  {
    biome = "mountains",
    continentalness = { from = INLAND_FROM },
    erosion = { below = -0.375 },
    peaks = { from = 0.2 },
  },
  { biome = "plains", humidity = { below = -0.1 } },
  { biome = "forest", temperature = { from = -0.15 } },
  { biome = "conifer_forest" },
}

-- What lies on top of each biome's land and in the blocks under it.
--
-- high: it is bare from HIGH_GROUND.from up
-- sandy_lakes: its lakes have sand at the shore, in places
local SURFACES = {
  plains = { top = GRASS, under = DIRT, sandy_lakes = true },
  forest = { top = GRASS, under = DIRT, sandy_lakes = true },
  desert = { top = SAND, under = SAND, sandy_lakes = true },
  ocean = { top = GRASS, under = DIRT, sandy_lakes = true },
  mountains = { top = GRASS, under = DIRT, high = true },
  conifer_forest = { top = GRASS, under = DIRT, sandy_lakes = true },
}

-- from: the level from which it begins. It moves up and down by up to `ragged` levels from place to
--   place, so that its edge is not flat
-- patches: the other surface it has in places, where a noise value is above `above`
--
-- `cycle` is always how many blocks a noise value takes from low to high and back.
local HIGH_GROUND = {
  from = 112,
  ragged = 6,
  cycle = 64,
  top = STONE,
  under = STONE,
  patches = { cycle = 16, above = 0.45, top = GRAVEL, under = STONE },
}

-- The bed of the sea and of lakes: one block where a noise value is above `above`, another where it
-- is below `below`, and the third in between.
local SEA_FLOOR = {
  cycle = 32,
  above = 0.3,
  block_above = GRAVEL,
  below = -0.6,
  block_below = DIRT,
  block_between = SAND,
}

function rules()
  return {
    -- The level of the topmost water of the sea and the rivers.
    sea_level = 62,
    -- No cave opens in land that lies at most this many levels above it.
    beside_sea = 1,
    sea_below = SEA_BELOW,
    inland_from = INLAND_FROM,
    biomes = BIOMES,

    -- The height of the land: its base height, and on it the relief, as much of it as the place is
    -- inland and near a peak.
    height = {
      -- { continentalness, level }, in straight lines from row to row.
      base = {
        { -1, 24 },
        { -0.455, 40 },
        { -0.19, 60 },
        { -0.11, 64 },
        { 0.03, 66 },
        { 0.3, 70 },
        { 1, 72 },
      },
      -- { erosion, blocks }, in the same way.
      relief = {
        { -1, 120 },
        { -0.78, 64 },
        { -0.375, 44 },
        { -0.2225, 24 },
        { 0.05, 12 },
        { 0.45, 4 },
        { 1, 2 },
      },
      -- The continentalness from which there is relief, and from which there is all of it.
      relief_inland = { SEA_BELOW, 0.03 },
      -- The same for peaks and valleys.
      relief_peaks = { -0.2, 1 },
      -- The highest surface: of all land, and of biomes that stay lower.
      highest = 192,
      highest_of = { desert = 116 },
    },

    -- How many blocks each noise value takes from low to high and back.
    cycles = {
      continentalness = 2048,
      erosion = 1024,
      ridges = 1024,
      spurs = 224,
      ranges = 2048,
      range_gaps = 1536,
      temperature = 2048,
      humidity = 1024,
    },

    -- The mountain ranges follow the line where a noise value is 0.
    --
    -- reach: how far from 0 that value still raises the land
    -- whole, broken: a second noise value times `broken` on top of `whole` is the share of the
    --   range that stands, from 0 to 1, so that ranges end here and there
    ranges = { reach = 0.45, whole = 0.9, broken = 1.5 },

    -- Erosion is `share` of its noise value and `added`, less `in_range` in the middle of a range.
    erosion = { share = 0.6, added = 0.25, in_range = 1.15 },

    -- Weirdness, from which peaks and valleys follow.
    --
    -- lowest: its value on low land away from rivers; peak: its value on a peak
    -- narrow: how narrow the crests of the ridges are
    -- of_range, of_ridge, of_spur: what the crest of a mountain range is made of
    crests = {
      lowest = 0.15,
      peak = 2 / 3,
      narrow = 1.4,
      of_range = 0.45,
      of_ridge = 0.2,
      of_spur = 0.35,
    },

    -- How many blocks lie under the top block before the stone begins.
    under_depth = 3,
    surfaces = SURFACES,
    high_ground = HIGH_GROUND,
    sea_floor = SEA_FLOOR,
    -- The coast, as far as its surface lies at this level or lower.
    shore = { up_to = 64, top = SAND, under = SAND },
    -- Land under the water of a river.
    river_bed = { top = SAND, under = SAND },
    -- The shore of a lake, in places.
    lake_shore = { top = SAND, under = SAND },
    -- The green ring around the pool of an oasis.
    oasis = { top = GRASS, under = DIRT },
  }
end
