-- The blocks of the block table: dirt, the grass block, tilled dirt, sand and
-- gravel (game-mechanics/BLOCKS.md). Hardness is in whole tenths from
-- game-mechanics/BREAKING-TIMES.md; `tool` is the tool class that breaks the
-- block faster than the hand.

block {
  id = "wanderlands:dirt", tool = "shovel", hardness = 0.5,
  texture = "wanderlands:block/dirt",
}

block {
  id = "wanderlands:grass_block", tool = "shovel", hardness = 0.6,
  drop = "wanderlands:dirt",
  texture = "wanderlands:block/grass_block",
  side = "wanderlands:block/grass_block_side",
  bottom = "wanderlands:block/dirt",
}

-- Made only with a hoe, so it is not placed from an item.
block {
  id = "wanderlands:tilled_dirt", tool = "shovel", hardness = 0.5,
  placeable = false, drop = "wanderlands:dirt",
  texture = "wanderlands:block/tilled_dirt",
  side = "wanderlands:block/dirt",
  bottom = "wanderlands:block/dirt",
}

block {
  id = "wanderlands:sand", tool = "shovel", hardness = 0.5, falls = true,
  texture = "wanderlands:block/sand",
}

block {
  id = "wanderlands:gravel", tool = "shovel", hardness = 0.6, falls = true,
  texture = "wanderlands:block/gravel",
}
