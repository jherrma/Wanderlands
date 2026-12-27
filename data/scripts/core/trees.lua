-- The trees: how each type is shaped, and where they grow in new land (specification/BIOMES.md, Tree
-- types; game-mechanics/BIOMES.md, Trees per biome, Tree shapes). A sapling grows into the same
-- shapes. As with `land.lua`, only the base game says this, the game asks for it once, and any change
-- changes the trees of every seed. The game draws where trees stand, makes the outline of each one
-- uneven and leaves no leaves without a log.

-- The four shapes of each type, from small to large.
--
-- trunk: how many logs one above the other
-- crown: how far the leaves reach out from the trunk, in blocks
-- thick: the trunk is two logs wide and two deep. Where there is no room for it, the largest shape
--   that is not thick grows
local SHAPES = {
  oak = {
    { trunk = 5, crown = 2 },
    { trunk = 6, crown = 3 },
    { trunk = 7, crown = 3 },
    { trunk = 9, crown = 4, thick = true },
  },
  birch = {
    { trunk = 6, crown = 2 },
    { trunk = 7, crown = 2 },
    { trunk = 8, crown = 3 },
    { trunk = 9, crown = 3 },
  },
  beech = {
    { trunk = 5, crown = 3 },
    { trunk = 6, crown = 3 },
    { trunk = 7, crown = 4 },
    { trunk = 8, crown = 4, thick = true },
  },
  pine = {
    { trunk = 7, crown = 2 },
    { trunk = 9, crown = 3 },
    { trunk = 11, crown = 3 },
    { trunk = 13, crown = 4, thick = true },
  },
}

-- A crown is a list of round layers of leaves. A layer has the leaves whose distance from the middle
-- of the trunk, squared and times four, is at most `within`. Times four, so that it is a whole number
-- around a thick trunk too, whose middle lies between four blocks.

-- `within` for a layer that reaches `radius` blocks out from the trunk.
local function round(radius, thick)
  local within = 4 * (radius * radius + radius)
  if thick then
    within += 4 * radius + 3
  end
  return within
end

local CROWNS = {}

-- A ball around the upper trunk, its lowest layer cut off.
function CROWNS.oak(trunk, crown, thick)
  local top = trunk - 1
  local middle = if crown <= 2 then top else top - 1
  local layers = {}
  for up = 1 - crown, crown do
    table.insert(layers, { level = middle + up, within = round(crown, thick) - 4 * up * up })
  end
  return layers
end

-- Narrow, taller than wide: two blocks more up and down than to the sides.
function CROWNS.birch(trunk, crown)
  local high = crown + 2
  local middle = trunk - 2
  local layers = {}
  for up = 3 - high, 2 do
    local within = 4 * (crown * crown * (high * high - up * up) + crown * high) / (high * high)
    table.insert(layers, { level = middle + up, within = math.floor(within) })
  end
  return layers
end

-- A wide, flat dome: two layers at full width, narrower below and above.
function CROWNS.beech(trunk, crown, thick)
  local top = trunk - 1
  local layers = {}
  for up = -2, 2 do
    local radius = crown
    if up == -2 or up == 1 then
      radius = crown - 1
    elseif up == 2 then
      radius = math.max(crown - 2, 1)
    end
    table.insert(layers, { level = top + up, within = round(radius, thick) })
  end
  return layers
end

-- Rings from a tip above the trunk down low on the trunk, wider downwards, every third one set back.
function CROWNS.pine(trunk, crown, thick)
  local lowest = math.max(trunk - 3 * crown, 2)
  local layers = {}
  for level = trunk + 1, lowest, -1 do
    local depth = trunk + 1 - level
    local radius = math.min(math.floor((depth + 1) / 2), crown)
    if depth >= 3 and depth % 3 == 0 then
      radius -= 1
    end
    table.insert(layers, { level = level, within = round(radius, thick) })
  end
  return layers
end

-- Asked for each shape and each height its trunk can have: the layers of the crown.
--
-- tree: "oak", "birch", "beech" or "pine"
-- trunk: how many logs one above the other this tree has. The lowest log has the level 0
-- crown, thick: as in SHAPES
function crown(tree, trunk, crown, thick)
  return CROWNS[tree](trunk, crown, thick)
end

function rules()
  return {
    shapes = SHAPES,

    -- How trees of one shape differ. Two numbers of `missing` and `extra` are for the thin side of
    -- a crown and for its full side.
    varies = {
      -- The logs a trunk is shorter or longer.
      trunk = { -1, 1 },
      -- One in so many outer leaves is missing.
      missing_one_in = { 3, 8 },
      -- One in so many places beside the crown has a leaf that stands out.
      extra_one_in = { 32, 6 },
    },
    -- How many logs longer than the largest shape a towering tree is.
    towering_logs = 3,

    -- The trees of each biome when the world is made. A biome that is not named has none.
    --
    -- grow: "wood" for a wood with dense parts, thin parts and clearings (WOOD), "open" for single
    --   trees and small groups (OPEN)
    -- per_chunk: how many trees grow in a chunk of open land, roughly
    -- mix: how many trees in eight are of each type
    -- towering_one_in: one tree in so many is towering
    -- thin_from, line: trees grow ever fewer from the first level up, and none from the second
    biomes = {
      plains = { grow = "open", per_chunk = 1, mix = { oak = 4, birch = 2, beech = 2 } },
      forest = { grow = "wood", mix = { oak = 3, birch = 2, beech = 3 }, towering_one_in = 32 },
      conifer_forest = { grow = "wood", mix = { pine = 8 }, towering_one_in = 32 },
      mountains = { grow = "open", per_chunk = 2, mix = { pine = 8 }, thin_from = 80, line = 112 },
    },

    -- The chance of a column to start a tree, from the thinnest part of a wood to the densest, by a
    -- noise value that takes `cycle` blocks from low to high and back; and the values of a second
    -- one from which the wood thins and at which nothing is left of it.
    wood = {
      chance = { 0.015, 0.28 },
      density = { -0.45, 0.75 },
      cycle = 80,
      clearing = { 0.25, 0.5 },
      clearing_cycle = 88,
    },
    -- The chance for one tree in a chunk: of a single tree, and how much more in the middle of a
    -- group; and the noise values from which a group begins and is at its densest.
    open = { single = 0.001, group = 0.02, groups = { 0.65, 0.9 }, cycle = 56 },

    -- How far away the biome may lie that says how many trees grow, in blocks, so that woods thin
    -- out or mix at a border.
    border = 24,
    -- Of two trees no farther apart than this only one grows: the square of the distance in blocks,
    -- for thin trunks and for when one of the two is thick.
    too_close = { 4, 9 },
    -- The blocks a tree of new land stands on.
    ground = { "wanderlands:block:grass_block", "wanderlands:block:dirt" },
  }
end
